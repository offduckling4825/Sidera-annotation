//! Minimal RFC 6455 server-side text-frame support for the loopback WPS bridge.
use std::io::{Read, Write};
use std::net::TcpStream;

use sha1::{Digest, Sha1};

pub const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

pub fn accept_key(key: &str) -> String {
    let mut digest = Sha1::new();
    digest.update(key.as_bytes());
    digest.update(GUID.as_bytes());
    base64(&digest.finalize())
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let value = (a << 16) | (b << 8) | c;
        out.push(TABLE[((value >> 18) & 63) as usize] as char);
        out.push(TABLE[((value >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((value >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(value & 63) as usize] as char } else { '=' });
    }
    out
}

pub fn handshake(stream: &mut TcpStream, key: &str) -> std::io::Result<()> {
    let accept = accept_key(key);
    stream.write_all(format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    ).as_bytes())?;
    stream.flush()
}

pub struct Frame {
    pub opcode: u8,
    pub payload: Vec<u8>,
}

/// A single slide event can include a percent-encoded presentation filename.
/// Permit the 16-bit length only for text. Control frames stay at 125 bytes.
pub fn read_frame(stream: &mut impl Read) -> std::io::Result<Frame> {
    let mut header = [0u8; 2];
    stream.read_exact(&mut header)?;
    if header[0] & 0xf0 != 0x80 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "expected a complete frame"));
    }
    let opcode = header[0] & 0x0f;
    let masked = header[1] & 0x80 != 0;
    if !masked { return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "unmasked client frame")); }
    let length = match header[1] & 0x7f {
        n @ 0..=125 => usize::from(n),
        126 if opcode == 1 => {
            let mut bytes = [0; 2];
            stream.read_exact(&mut bytes)?;
            let n = u16::from_be_bytes(bytes);
            if !(126..=4096).contains(&n) {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid text frame length"));
            }
            usize::from(n)
        }
        _ => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "unsupported frame length")),
    };
    let mut mask = [0u8; 4];
    stream.read_exact(&mut mask)?;
    let mut payload = vec![0u8; length];
    stream.read_exact(&mut payload)?;
    for (index, byte) in payload.iter_mut().enumerate() { *byte ^= mask[index % 4]; }
    Ok(Frame { opcode, payload })
}

pub fn write_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
    if payload.len() > 125 { return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "frame too large")); }
    stream.write_all(&[0x80 | opcode, payload.len() as u8])?;
    stream.write_all(payload)?;
    stream.flush()
}

pub fn write_text(stream: &mut TcpStream, text: &str) -> std::io::Result<()> {
    write_frame(stream, 0x1, text.as_bytes())
}

pub fn write_close(stream: &mut TcpStream) {
    let _ = write_frame(stream, 0x8, &[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshot_filename_fits_in_one_bounded_text_frame() {
        let event = format!("EVENT SlideShowBegin pos=1 file={}.pptx sid=show", "%E8%AF%BE".repeat(40));
        let mut bytes = vec![0x81, 0xfe];
        bytes.extend_from_slice(&(event.len() as u16).to_be_bytes());
        let mask = [4, 3, 2, 1];
        bytes.extend_from_slice(&mask);
        bytes.extend(event.bytes().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        assert_eq!(read_frame(&mut bytes.as_slice()).unwrap().payload, event.as_bytes());
        for header in [[0x89, 0xfe, 0, 126], [0x81, 0xfe, 0, 125], [0x81, 0xfe, 16, 1],
            [0x81, 0xff, 0, 0], [0x01, 0xfe, 0, 126], [0x81, 0x7e, 0, 126]] {
            assert!(matches!(read_frame(&mut header.as_slice()), Err(e) if e.kind() == std::io::ErrorKind::InvalidData));
        }
    }
    #[test]
    fn rfc_handshake_vector() {
        assert_eq!(accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }
    #[test]
    fn base64_padding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
    }
}
