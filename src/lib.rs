use crate::bit_writer::BitWriter;
use std::io::{self, Write};

pub(crate) mod bit_writer;
pub mod gzip;

pub enum BType {
    NonCompressed,
    CompressedWithFixedHuffmanCodes,
    CompressedWithDynamicHuffmanCodes,
    Reserved,
}

impl From<&BType> for u8 {
    fn from(value: &BType) -> Self {
        match value {
            BType::NonCompressed => 0b00,
            BType::CompressedWithFixedHuffmanCodes => 0b01,
            BType::CompressedWithDynamicHuffmanCodes => 0b10,
            BType::Reserved => 0b11,
        }
    }
}

const fn fixed_literal_or_length_code_lengths() -> [u8; 288] {
    let mut lens = [0u8; 288];
    let mut i = 0;
    while i < 288 {
        lens[i] = if i < 144 {
            8
        } else if i < 256 {
            9
        } else if i < 280 {
            7
        } else {
            8
        };
        i += 1;
    }
    lens
}

const FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS: [u8; 288] = fixed_literal_or_length_code_lengths();
const MAX_BITS: usize = 15;

fn assign_canonical_codes(lengths: &[u8]) -> Vec<u16> {
    let mut bl_count = [0u16; MAX_BITS + 1];
    for &len in lengths {
        if len > 0 {
            bl_count[len as usize] += 1;
        }
    }

    let mut code = 0;
    let mut next_code = [0u16; MAX_BITS + 1];
    for bits in 1..=MAX_BITS {
        code = (code + bl_count[bits - 1]) << 1;
        next_code[bits] = code;
    }

    let mut codes = vec![0; lengths.len()];
    for (n, &len) in lengths.iter().enumerate() {
        if len != 0 {
            codes[n] = next_code[len as usize];
            next_code[len as usize] += 1;
        }
    }

    codes
}

pub fn encode<W: Write>(input: &[u8], output: &mut W, btype: BType) -> io::Result<()> {
    let mut bit_writer = BitWriter::new(output);

    match btype {
        BType::NonCompressed => {
            if input.is_empty() {
                bit_writer.write_bit(true)?;
                bit_writer.write_bits_lsb(u64::from(u8::from(&btype)), 2)?;
                bit_writer.align()?;

                let len = 0_u16;
                bit_writer.w.write_all(&len.to_le_bytes())?;
                bit_writer.w.write_all(&(!len).to_le_bytes())?;
            } else {
                let mut chunks = input.chunks((2_usize.pow(16)) - 1).peekable();
                while let Some(data) = chunks.next() {
                    bit_writer.write_bit(chunks.peek().is_none())?;
                    bit_writer.write_bits_lsb(u64::from(u8::from(&btype)), 2)?;

                    bit_writer.align()?;

                    // SAFETY: input is split into chunks of at most (2^16)-1 bytes, so LEN fits in a u16.
                    let len = u16::try_from(data.len()).unwrap();

                    bit_writer.w.write_all(&len.to_le_bytes())?;
                    bit_writer.w.write_all(&(!len).to_le_bytes())?;
                    bit_writer.w.write_all(data)?;
                }
            }
        }
        BType::CompressedWithFixedHuffmanCodes => {
            let btype = BType::CompressedWithFixedHuffmanCodes;

            bit_writer.write_bit(true)?;
            bit_writer.write_bits_lsb(u64::from(u8::from(&btype)), 2)?;

            let code = assign_canonical_codes(&FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS);

            for &b in input {
                bit_writer.write_bits_msb(
                    code[b as usize] as u64,
                    FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS[b as usize] as u32,
                )?;
            }
            bit_writer.write_bits_msb(
                code[256] as u64,
                FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS[256] as u32,
            )?;
        }
        BType::CompressedWithDynamicHuffmanCodes | BType::Reserved => {}
    }

    bit_writer.finish()
}
