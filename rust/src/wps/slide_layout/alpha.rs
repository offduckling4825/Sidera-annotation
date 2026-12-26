//! Optional alpha coverage for exported pictures. Only the 512-byte mask survives a read.
#[cfg(target_os = "linux")]
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    os::{fd::AsRawFd, unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt}},
    sync::atomic::{AtomicU8, Ordering},
};

#[derive(Debug)]
pub(super) struct Mask([u64; 64]);

impl Mask {
    /// Half-open rectangle in image coordinates. Include partially covered cells.
    pub(super) fn intersects(&self, area: [f64; 4]) -> bool {
        if !area.iter().all(|n| n.is_finite()) { return false; }
        let [l, t, r, b] = area.map(|v| v.clamp(0.0, 1.0) * 64.0);
        if l >= r || t >= b { return false; }
        let cols = (u64::MAX << l as usize) & (u64::MAX >> (64 - r.ceil() as usize));
        self.0[t as usize..b.ceil() as usize].iter().any(|row| row & cols != 0)
    }

    #[cfg(target_os = "linux")]
    fn decode(bytes: &[u8]) -> Option<Self> {
        use image::{codecs::png::PngDecoder, ColorType, ImageDecoder, Limits};
        use std::io::Cursor;

        // WPS may export at the original resolution even when given a small target.
        let mut limits = Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(8 * 1024 * 1024);
        let decoder = PngDecoder::with_limits(Cursor::new(bytes), limits).ok()?;
        let (width, height) = decoder.dimensions();
        if width == 0 || height == 0 || width * height > 2048 * 2048 || decoder.is_apng().ok()? {
            return None;
        }
        let (width, height) = (width as usize, height as usize);
        let color = decoder.color_type();
        let stride = color.bytes_per_pixel() as usize;
        // At most 32 MiB, including for RGBA16. Do not round faint alpha down to zero.
        let mut data = vec![0; width * height * stride];
        decoder.read_image(&mut data).ok()?;
        let alpha = match color {
            ColorType::La8 | ColorType::Rgba8 => 1,
            ColorType::La16 | ColorType::Rgba16 => 2,
            _ => return Some(Self([u64::MAX; 64])),
        };
        let mut rows = [0; 64];
        for (y, row) in rows.iter_mut().enumerate() {
            let band = y * height / 64..((y + 1) * height).div_ceil(64);
            for x in 0..64 {
                let left = x * width / 64;
                let right = ((x + 1) * width).div_ceil(64);
                if band.clone().any(|j| {
                    let start = (j * width + left) * stride;
                    let end = (j * width + right) * stride;
                    data[start..end].chunks_exact(stride)
                        .any(|px| px[stride - alpha..].iter().any(|&v| v != 0))
                }) {
                    *row |= 1 << x;
                }
            }
        }
        Some(Self(rows))
    }
}

pub(super) struct Scratch {
    token: String,
    #[cfg(target_os = "linux")]
    dir: File,
    #[cfg(target_os = "linux")]
    taken: AtomicU8,
}

impl Scratch {
    pub(super) fn token(&self) -> &str { &self.token }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn new() -> Option<Self> { None }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn detach(&self, _slot: usize) -> Option<std::fs::File> { None }
}

#[cfg(target_os = "linux")]
impl Scratch {
    pub(super) fn new() -> Option<Self> {
        if !std::path::Path::new("/proc/self/fd").is_dir() { return None; }
        let mut nonce = [0; 16];
        File::open("/dev/urandom").ok()?.read_exact(&mut nonce).ok()?;
        let token = format!("{:032x}", u128::from_be_bytes(nonce));
        let path = format!("/dev/shm/sidera-layout-{token}");
        fs::DirBuilder::new().mode(0o700).create(&path).ok()?;
        let dir = OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&path).ok().filter(|dir| {
                dir.metadata().is_ok_and(|m| m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o777 == 0o700)
            });
        if dir.is_none() { let _ = fs::remove_dir(path); }
        Some(Self { token, dir: dir?, taken: AtomicU8::new(0) })
    }

    // Resolve fixed numeric names relative to the pinned directory, never a path
    // supplied by the add-in. A rename must not redirect either reads or cleanup.
    fn slot(&self, slot: usize) -> String {
        format!("/proc/self/fd/{}/{}.png", self.dir.as_raw_fd(), slot)
    }

    pub(super) fn detach(&self, slot: usize) -> Option<File> {
        if slot >= 4 || self.taken.fetch_or(1 << slot, Ordering::Relaxed) & (1 << slot) != 0 {
            return None;
        }
        let path = self.slot(slot);
        // O_PATH pins the inode without opening devices or blocking on FIFOs.
        // Unlink before reading, then require that there are no other hard links.
        let handle = OpenOptions::new().read(true).custom_flags(libc::O_PATH | libc::O_NOFOLLOW)
            .open(&path).ok()?;
        fs::remove_file(path).ok()?;
        let meta = handle.metadata().ok()?;
        if !meta.is_file() || meta.nlink() != 0 || meta.uid() != unsafe { libc::geteuid() }
            || meta.len() == 0 || meta.len() > MAX_BYTES {
            return None;
        }
        File::open(format!("/proc/self/fd/{}", handle.as_raw_fd())).ok()
    }

    #[cfg(test)]
    fn take(&self, slot: usize) -> Option<Mask> {
        self.detach(slot).and_then(Mask::from_file)
    }
}

#[cfg(target_os = "linux")]
const MAX_BYTES: u64 = 4 * 1024 * 1024;

impl Mask {
    #[cfg(not(target_os = "linux"))]
    pub(super) fn from_file(_file: std::fs::File) -> Option<Self> { None }

    #[cfg(target_os = "linux")]
    pub(super) fn from_file(file: File) -> Option<Self> {
        let meta = file.metadata().ok()?;
        if meta.len() > MAX_BYTES { return None; }
        let mut bytes = Vec::with_capacity(meta.len() as usize + 1);
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 != meta.len() { return None; }
        Mask::decode(&bytes)
    }
}

#[cfg(target_os = "linux")]
impl Drop for Scratch {
    fn drop(&mut self) {
        for slot in 0..4 { let _ = fs::remove_file(self.slot(slot)); }
        let path = format!("/dev/shm/sidera-layout-{}", self.token);
        if let (Ok(dir), Ok(named)) = (self.dir.metadata(), fs::symlink_metadata(&path)) {
            if (dir.dev(), dir.ino()) == (named.dev(), named.ino()) {
                let _ = fs::remove_dir(path);
            }
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use std::{os::unix::fs::symlink, path::PathBuf};

    fn directory(scratch: &Scratch) -> PathBuf {
        PathBuf::from(format!("/dev/shm/sidera-layout-{}", scratch.token()))
    }

    #[test]
    fn private_exports_are_consumed_once_and_removed_on_drop() {
        let scratch = Scratch::new().unwrap();
        assert_eq!(scratch.token().len(), 32);
        assert!(scratch.token().bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        let path = directory(&scratch);
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o700);
        let slot = path.join("0.png");
        let image = RgbaImage::from_pixel(1, 1, Rgba([20, 40, 90, 0]));
        image.save(&slot).unwrap();
        assert!(!scratch.take(0).unwrap().intersects([0.0, 0.0, 1.0, 1.0]));
        assert!(!slot.exists());
        image.save(&slot).unwrap();
        assert!(scratch.take(0).is_none());
        assert!(scratch.take(4).is_none());
        drop(scratch);
        assert!(!path.exists());
    }

    #[test]
    fn a_faint_pixel_counts_in_every_cell_it_touches() {
        let scratch = Scratch::new().unwrap();
        let mut image = RgbaImage::new(65, 64);
        image.put_pixel(1, 63, Rgba([0, 0, 0, 1]));
        image.put_pixel(64, 0, Rgba([0, 0, 0, 255]));
        image.save(scratch.slot(3)).unwrap();
        let mask = scratch.take(3).unwrap();
        let unit = 1.0 / 64.0;
        assert!(mask.intersects([0.0, 1.0 - unit, unit, 1.0]));
        assert!(mask.intersects([unit, 1.0 - unit, 2.0 * unit, 1.0]));
        assert!(mask.intersects([1.0 - unit, 0.0, 1.0, unit]));
        assert!(!mask.intersects([2.0 * unit, unit, 1.0, 1.0]));
        assert!(!mask.intersects([0.0, 0.0, 1.0 - unit, 1.0 - unit]));
        assert!(!mask.intersects([0.0, 0.0, 0.0, 1.0]));
        assert!(!mask.intersects([0.0, f64::NAN, 1.0, 1.0]));
    }

    #[test]
    fn linked_exports_are_rejected_without_touching_the_target() {
        let target = Scratch::new().unwrap();
        let file = directory(&target).join("0.png");
        RgbaImage::new(1, 1).save(&file).unwrap();
        let scratch = Scratch::new().unwrap();
        symlink(&file, scratch.slot(0)).unwrap();
        fs::hard_link(&file, scratch.slot(1)).unwrap();
        assert!(scratch.take(0).is_none());
        assert!(scratch.take(1).is_none());
        assert!(target.take(0).is_some());
    }

    #[test]
    fn failed_and_oversized_exports_leave_no_files() {
        let scratch = Scratch::new().unwrap();
        fs::write(scratch.slot(0), b"not a PNG").unwrap();
        File::create(scratch.slot(1)).unwrap().set_len(4 * 1024 * 1024 + 1).unwrap();
        RgbaImage::new(4097, 1).save(scratch.slot(2)).unwrap();
        for slot in 0..4 { assert!(scratch.take(slot).is_none()); }
        assert_eq!(fs::read_dir(directory(&scratch)).unwrap().count(), 0);
    }
}
