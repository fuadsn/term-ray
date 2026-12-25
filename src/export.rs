use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use crate::render::Image;

pub fn write_ppm(out: &mut impl Write, image: &Image) -> io::Result<()> {
    write!(out, "P6\n{} {}\n255\n", image.width(), image.height())?;
    out.write_all(image.pixels().as_flattened())
}

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const BLOCK_SIZE: usize = u16::MAX as usize;
const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xedb8_8320
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

fn chunk(out: &mut impl Write, kind: &[u8; 4], bytes: &[u8]) -> io::Result<()> {
    let mut crc = u32::MAX;
    for &byte in kind.iter().chain(bytes) {
        crc = (crc >> 8) ^ CRC_TABLE[(crc as u8 ^ byte) as usize];
    }
    out.write_all(&(bytes.len() as u32).to_be_bytes())?;
    out.write_all(kind)?;
    out.write_all(bytes)?;
    out.write_all(&(!crc).to_be_bytes())
}

/// Writes RGB8 PNG with filter zero. Consecutive IDAT chunks share one zlib stream.
pub fn write_png(out: &mut impl Write, image: &Image) -> io::Result<()> {
    let too_large = || io::Error::new(io::ErrorKind::InvalidInput, "image is too large for PNG");
    let width = i32::try_from(image.width()).map_err(|_| too_large())?;
    let height = i32::try_from(image.height()).map_err(|_| too_large())?;
    let mut remaining = image
        .pixels()
        .len()
        .checked_mul(3)
        .and_then(|n| n.checked_add(image.height()))
        .ok_or_else(too_large)?;
    out.write_all(SIGNATURE)?;
    let mut ihdr = [0; 13];
    ihdr[..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bits per channel
    ihdr[9] = 2; // RGB
    chunk(out, b"IHDR", &ihdr)?;

    let mut filtered = image
        .pixels()
        .chunks_exact(image.width())
        .flat_map(|row| std::iter::once(0).chain(row.as_flattened().iter().copied()));
    let mut idat = Vec::with_capacity(BLOCK_SIZE.min(remaining) + 11);
    idat.extend_from_slice(&[0x78, 0x01]); // 32 KiB window, fastest compression, FCHECK
    let (mut a, mut b) = (1u32, 0u32);
    while remaining > 0 {
        let len = remaining.min(BLOCK_SIZE) as u16;
        remaining -= usize::from(len);
        idat.push(u8::from(remaining == 0)); // BFINAL and a byte-aligned stored block
        idat.extend_from_slice(&len.to_le_bytes());
        idat.extend_from_slice(&(!len).to_le_bytes());
        for byte in filtered.by_ref().take(usize::from(len)) {
            idat.push(byte);
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        if remaining == 0 {
            idat.extend_from_slice(&((b << 16) | a).to_be_bytes());
        }
        chunk(out, b"IDAT", &idat)?;
        idat.clear();
    }
    chunk(out, b"IEND", &[])
}

enum Format {
    Png,
    Ppm,
}

pub struct OutputFile {
    path: PathBuf,
    format: Format,
}

impl OutputFile {
    pub fn new(path: PathBuf) -> io::Result<Self> {
        let format = match path.extension().and_then(|s| s.to_str()) {
            Some(ext) if ext.eq_ignore_ascii_case("png") => Format::Png,
            Some(ext) if ext.eq_ignore_ascii_case("ppm") => Format::Ppm,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--out needs a .png or .ppm file",
                ))
            }
        };
        Ok(Self { path, format })
    }

    pub fn save(&self, image: &Image) -> io::Result<()> {
        let (temp, file) = temporary_sibling(&self.path).map_err(|e| self.path_error(e))?;
        let result = (|| {
            let mut out = BufWriter::new(file);
            match self.format {
                Format::Png => write_png(&mut out, image)?,
                Format::Ppm => write_ppm(&mut out, image)?,
            }
            out.flush()?;
            drop(out);
            fs::rename(&temp, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result.map_err(|e| self.path_error(e))
    }

    fn path_error(&self, error: io::Error) -> io::Error {
        io::Error::new(error.kind(), format!("{}: {error}", self.path.display()))
    }
}

fn temporary_sibling(path: &Path) -> io::Result<(PathBuf, File)> {
    static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
    loop {
        let n = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_file_name(format!(".term-ray-{}-{n}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ppm_has_p6_header_and_exactly_three_bytes_per_pixel() {
        let pixels = vec![[0, 10, 32], [255, 128, 13], [0, 1, 2], [3, 4, 5]];
        let image = Image::from_pixels(2, 2, pixels.clone());
        let mut bytes = Vec::new();
        write_ppm(&mut bytes, &image).unwrap();
        let header = b"P6\n2 2\n255\n";
        assert!(bytes.starts_with(header));
        assert_eq!(bytes.len(), header.len() + 2 * 2 * 3);
        assert_eq!(&bytes[header.len()..], pixels.as_flattened());
    }

    fn be32(bytes: &[u8]) -> u32 {
        u32::from_be_bytes(bytes[..4].try_into().unwrap())
    }

    // Bit-at-a-time reference independent of the encoder's CRC table.
    fn reference_crc(bytes: &[u8]) -> u32 {
        let mut crc = u32::MAX;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
            }
        }
        !crc
    }

    fn inspect_png(image: &Image) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_png(&mut bytes, image).unwrap();
        assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert_eq!(reference_crc(b"123456789"), 0xcbf4_3926);
        let mut rest = &bytes[8..];
        let mut chunks = Vec::new();
        let mut stream = Vec::new();
        while !rest.is_empty() {
            let len = be32(rest) as usize;
            let kind = &rest[4..8];
            let data = &rest[8..8 + len];
            assert_eq!(
                be32(&rest[8 + len..]),
                reference_crc(&rest[4..8 + len]),
                "{kind:?}"
            );
            match kind {
                b"IHDR" => {
                    assert_eq!(len, 13);
                    assert_eq!(be32(data) as usize, image.width());
                    assert_eq!(be32(&data[4..]) as usize, image.height());
                    assert_eq!(&data[8..], &[8, 2, 0, 0, 0]);
                }
                b"IDAT" => stream.extend_from_slice(data),
                b"IEND" => assert!(data.is_empty()),
                _ => panic!("unexpected chunk {kind:?}"),
            }
            chunks.push(kind);
            rest = &rest[12 + len..];
        }
        assert_eq!(chunks.first().copied(), Some(b"IHDR".as_slice()));
        assert_eq!(chunks.last().copied(), Some(b"IEND".as_slice()));
        assert!(
            chunks.len() >= 3
                && chunks[1..chunks.len() - 1]
                    .iter()
                    .all(|&kind| kind == b"IDAT")
        );
        stream
    }

    fn unpack_stored(stream: &[u8]) -> (Vec<u8>, Vec<usize>) {
        assert_eq!(stream[0] & 0x0f, 8);
        assert!(stream[0] >> 4 <= 7);
        assert_eq!(stream[1] & 0x20, 0); // no preset dictionary
        assert_eq!(u16::from_be_bytes([stream[0], stream[1]]) % 31, 0);
        let mut rest = &stream[2..];
        let mut raw = Vec::new();
        let mut lengths = Vec::new();
        loop {
            let flags = rest[0];
            assert_eq!(flags & !1, 0);
            let len = u16::from_le_bytes([rest[1], rest[2]]);
            assert_eq!(u16::from_le_bytes([rest[3], rest[4]]), !len);
            let len = usize::from(len);
            lengths.push(len);
            raw.extend_from_slice(&rest[5..5 + len]);
            rest = &rest[5 + len..];
            if flags == 1 {
                break;
            }
        }
        assert_eq!(rest.len(), 4);
        // Each byte contributes to every subsequent partial sum in Adler's B term.
        let a = (1 + raw.iter().map(|&v| u64::from(v)).sum::<u64>()) % 65521;
        let b = (raw.len() as u64
            + raw
                .iter()
                .enumerate()
                .map(|(i, &v)| (raw.len() - i) as u64 * u64::from(v))
                .sum::<u64>())
            % 65521;
        assert_eq!(be32(rest), ((b << 16) | a) as u32);
        (raw, lengths)
    }

    #[test]
    fn png_round_trip_checks_chunks_zlib_and_unfiltered_rgb_rows() {
        let image = Image::from_pixels(
            2,
            2,
            vec![[0, 1, 2], [3, 4, 5], [250, 251, 252], [253, 254, 255]],
        );
        let (raw, lengths) = unpack_stored(&inspect_png(&image));
        assert_eq!(lengths, [14]);
        assert_eq!(raw, [0, 0, 1, 2, 3, 4, 5, 0, 250, 251, 252, 253, 254, 255]);
    }

    #[test]
    fn png_stored_blocks_handle_exact_boundary_and_split_scanlines() {
        for (width, height, expected_lengths) in [
            (428, 51, vec![65535]),
            (256, 86, vec![65535, 599]),
            (1, 16384, vec![65535, 1]),
        ] {
            let image = Image::from_pixels(width, height, vec![[7, 22, 240]; width * height]);
            let (raw, lengths) = unpack_stored(&inspect_png(&image));
            let expected: Vec<u8> = image
                .pixels()
                .chunks_exact(width)
                .flat_map(|row| std::iter::once(0).chain(row.as_flattened().iter().copied()))
                .collect();
            assert_eq!(raw, expected);
            assert_eq!(lengths, expected_lengths);
        }
    }
}
