use crate::compress;
use std::io;

pub fn compress_gzip(input: &[u8]) -> io::Result<Vec<u8>> {
    let deflated = compress(input)?;

    let mut output = vec![
        0x1f, 0x8b, // gzip magic
        8,    // DEFLATE
        0,    // flags
        0, 0, 0, 0,   // mtime
        0,   // extra flags
        255, // OS unknown
    ];

    output.extend(deflated);
    output.extend(crc32(input).to_le_bytes());
    output.extend((input.len() as u32).to_le_bytes());

    Ok(output)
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
