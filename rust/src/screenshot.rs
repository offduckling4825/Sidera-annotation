//! Screenshot destination captured once, before starting an asynchronous capture.
use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::{App, Rt, WpsBridge};

const BOARD: &str = "白板下截图";
const SHOW: &str = "PPT放映时截图";
const OTHER: &str = "其他截图";

pub(crate) struct Target {
    pub folder: &'static str,
    pub stem: String,
}

impl Target {
    pub fn at_click(rt: &Rt, app: &App, wps: Option<&WpsBridge>) -> Self {
        let stamp = local_timestamp();
        if app.whiteboard {
            return Self::new(&stamp, BOARD, None, app.current_slide);
        }
        let foreground = rt.wps_foreground();
        if foreground != Some(false) {
            if let Some(bridge) = wps.filter(|w| app.wps_debug && w.connected()) {
                if let Some((file, page)) = bridge.screenshot_slide() {
                    return Self::new(&stamp, SHOW, file.as_deref(), page);
                }
            } else if foreground == Some(true) && rt.is_fullscreen() {
                // Without the add-in we can recognize a show but not its page.
                return Self::new(&stamp, SHOW, None, -1);
            }
        }
        Self::new(&stamp, OTHER, None, -1)
    }

    fn new(stamp: &str, folder: &'static str, file: Option<&str>, page: i32) -> Self {
        let mut label = match folder {
            BOARD => "白板".to_owned(),
            SHOW => match file.and_then(deck_name) {
                Some(name) if page > 0 => format!("{name}_"),
                Some(name) => name,
                None if page > 0 => "PPT".to_owned(),
                None => "PPT放映".to_owned(),
            },
            _ => "屏幕截图".to_owned(),
        };
        if page > 0 { label.push_str(&format!("第{page}页")); }
        Self { folder, stem: format!("{stamp}_{label}") }
    }

    pub fn save_and_clipboard(&self, image: image::RgbaImage) -> bool {
        let result = pictures_dir().and_then(|dir| self.save(&dir, &image));
        match &result {
            Ok(path) => log::info!("截图已保存：{}", path.display()),
            Err(error) => log::warn!("截图保存失败：{error}"),
        }
        let (w, h) = image.dimensions();
        crate::clipboard::copy_image(image.into_raw(), w, h);
        result.is_ok()
    }

    fn save(&self, pictures: &Path, image: &image::RgbaImage) -> io::Result<PathBuf> {
        let root = pictures.join("Sidera截图");
        for folder in [BOARD, SHOW, OTHER] {
            if let Err(err) = fs::create_dir_all(root.join(folder)) {
                if folder == self.folder { return Err(err); }
                log::warn!("无法创建截图目录 {folder}：{err}");
            }
        }
        let dir = root.join(self.folder);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut path = dir.join(format!("{}.png", self.stem));
        let mut number = 1;
        let file = loop {
            match options.open(&path) {
                Ok(file) => break file,
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    number += 1;
                    path = dir.join(format!("{}_{number:02}.png", self.stem));
                }
                Err(err) => return Err(err),
            }
        };
        let mut writer = BufWriter::new(file);
        let result = image.write_to(&mut writer, image::ImageFormat::Png)
            .map_err(io::Error::other).and_then(|()| writer.flush());
        drop(writer);
        if let Err(err) = result {
            let _ = fs::remove_file(&path);
            return Err(err);
        }
        Ok(path)
    }
}

fn pictures_dir() -> io::Result<PathBuf> {
    if let Some(dir) = dirs::picture_dir() { return Ok(dir); }
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("找不到图片目录"))?;
    let local = home.join("图片");
    let english = home.join("Pictures");
    Ok(if !local.is_dir() && english.is_dir() { english } else { local })
}

fn deck_name(file: &str) -> Option<String> {
    // Treat the add-in's field as text, never as a path or a file extension.
    let leaf = file.rsplit(['/', '\\']).next()?.trim();
    let title = match leaf.rsplit_once('.') {
        Some((stem, ext)) if matches!(ext.to_ascii_lowercase().as_str(),
            "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "ppsm" | "pot" | "potx" | "potm" |
            "dps" | "dpt" | "odp") => stem,
        _ => leaf,
    };
    let mut name = String::new();
    for c in title.chars() {
        if name.len() + c.len_utf8() > 160 { break; }
        if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' |
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            name.push('_');
        } else {
            name.push(c);
        }
    }
    let name = name.trim_matches(|c: char| c.is_whitespace() || c == '.');
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(unix)]
fn local_timestamp() -> String {
    // Use the wall clock, not the monotonic timer used for gesture deadlines.
    let mut local = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: localtime_r writes a complete tm on success into our own buffer.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        if libc::localtime_r(&now, local.as_mut_ptr()).is_null() {
            return now.to_string();
        }
        local.assume_init()
    };
    format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1,
        tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
}

#[cfg(windows)]
fn local_timestamp() -> String {
    let mut tm = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: GetLocalTime initializes the caller-owned SYSTEMTIME structure.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut tm); }
    format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", tm.wYear, tm.wMonth, tm.wDay,
        tm.wHour, tm.wMinute, tm.wSecond)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHEN: &str = "2026-12-26_10-18-05";

    #[test]
    fn screenshot_names_preserve_the_lesson_but_never_a_directory() {
        let name = |file, page| Target::new(WHEN, SHOW, file, page).stem;
        assert_eq!(name(Some("/home/private/一次函数.PPTX"), 12), format!("{WHEN}_一次函数_第12页"));
        assert_eq!(name(Some(r"C:\private\例 2.3.dps"), -1), format!("{WHEN}_例 2.3"));
        assert_eq!(name(Some("10% + 5:3?\n.ppt"), 2), format!("{WHEN}_10% + 5_3___第2页"));
        assert_eq!(name(Some("未保存的课件"), -1), format!("{WHEN}_未保存的课件"));
        assert_eq!(name(None, 7), format!("{WHEN}_PPT第7页"));
        assert_eq!(name(Some("../.."), -1), format!("{WHEN}_PPT放映"));
        assert_eq!(name(None, -1), format!("{WHEN}_PPT放映"));
        let long = name(Some(&"课件".repeat(100)), 123);
        assert!(long.len() <= 210 && long.ends_with("_第123页"));
        assert_eq!(local_timestamp().len(), WHEN.len());
    }

    #[test]
    fn screenshot_first_save_creates_all_folders_and_never_replaces_a_file() {
        let pictures = std::env::temp_dir().join(format!("sidera-shots-{}-{}", std::process::id(), crate::app::now_ms()));
        fs::create_dir(&pictures).unwrap();
        let root = pictures.join("Sidera截图");
        let old = pictures.join("sidera_123.png");
        fs::write(&old, b"old").unwrap();
        let image = image::RgbaImage::from_pixel(2, 3, image::Rgba([12, 34, 56, 255]));
        let board = Target::new(WHEN, BOARD, None, 3);
        let first = board.save(&pictures, &image).unwrap();
        assert_eq!(first, root.join("白板下截图/2026-12-26_10-18-05_白板第3页.png"));
        assert!(root.join("PPT放映时截图").is_dir() && root.join("其他截图").is_dir());
        let next = image::RgbaImage::new(5, 6);
        for i in 2..=3 {
            let file = board.save(&pictures, &next).unwrap();
            assert_eq!(file, root.join(BOARD).join(format!("{WHEN}_白板第3页_{i:02}.png")));
            assert_eq!(image::open(file).unwrap().into_rgba8(), next);
        }
        assert_eq!(image::open(first).unwrap().into_rgba8(), image);
        let ppt = Target::new(WHEN, SHOW, Some("一次函数.pptx"), 12);
        assert_eq!(ppt.save(&pictures, &image).unwrap(), root.join(SHOW).join(format!("{WHEN}_一次函数_第12页.png")));
        let other = Target::new(WHEN, OTHER, None, -1);
        assert_eq!(other.save(&pictures, &image).unwrap(), root.join(OTHER).join(format!("{WHEN}_屏幕截图.png")));
        assert!(other.save(&old, &image).is_err());
        assert_eq!(fs::read(old).unwrap(), b"old");
        fs::remove_dir_all(pictures).unwrap();
    }
}
