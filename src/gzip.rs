use crate::{Level, encode};
use std::io::Write;

pub fn gzip<W: Write>(input: &[u8], output: &mut W, level: Level) -> Result<(), Box<dyn Error>> {
    output.write_all(&[
        0x1f, 0x8b, // gzip magic
        8,    // DEFLATE
        0,    // flags
        0, 0, 0, 0,   // mtime
        0,   // extra flags
        255, // OS unknown
    ])?;

    encode(input, output, level)?;

    output.write_all(&crc32(input).to_le_bytes())?;
    output.write_all(&(input.len() as u32).to_le_bytes())?;

    Ok(())
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;

    for &byte in data {
        crc ^= u32::from(byte);

        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }

    !crc
}
