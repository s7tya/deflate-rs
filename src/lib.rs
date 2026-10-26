use crate::{
    bit_writer::BitWriter,
    consts::{
        DISTANCE_BASE, DISTANCE_EXTRA_BITS, FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS, LENGTH_BASE,
        LENGTH_EXTRA_BITS, MAX_BITS,
    },
};
use std::io::{self, Write};

pub(crate) mod bit_writer;
pub(crate) mod consts;
pub mod gzip;

#[inline]
pub(crate) const fn encode_match_length(len: u16) -> (u16, u16) {
    let mut i = 0usize;
    while i + 1 < LENGTH_BASE.len() && LENGTH_BASE[i + 1] <= len {
        i += 1;
    }
    (257 + i as u16, len - LENGTH_BASE[i])
}

#[inline]
pub(crate) const fn encode_match_distance(dist: u16) -> (u16, u16) {
    let mut i = 0usize;
    while i + 1 < DISTANCE_BASE.len() && DISTANCE_BASE[i + 1] <= dist {
        i += 1;
    }
    (i as u16, dist - DISTANCE_BASE[i])
}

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

pub enum Level {
    NonCompressed,
    CompressedWithFixedHuffmanCodesWithoutLZ77,
    CompressedWithFixedHuffmanCodes,
    CompressedWithDynamicHuffmanCodes,
}

impl Level {
    fn btype(&self) -> BType {
        match self {
            Level::NonCompressed => BType::NonCompressed,
            Level::CompressedWithFixedHuffmanCodesWithoutLZ77 => {
                BType::CompressedWithFixedHuffmanCodes
            }
            Level::CompressedWithFixedHuffmanCodes => BType::CompressedWithFixedHuffmanCodes,
            Level::CompressedWithDynamicHuffmanCodes => BType::CompressedWithDynamicHuffmanCodes,
        }
    }
}

#[derive(Debug, Clone)]
enum Lz77Token {
    Literal(u8),
    Match { len: usize, dist: usize },
}

fn parse_lz77(input: &[u8]) -> Vec<Lz77Token> {
    let mut lz77_tokens = vec![];
    let mut i = 0;
    while i < input.len() {
        let mut longest: Option<(usize, usize)> = None;
        for d in 1..usize::min(i, 32 * 1024) {
            let len = input[i..]
                .iter()
                .zip(&input[i - d..])
                .take_while(|(a, b)| a == b)
                .count();
            if len >= 3 && longest.is_none_or(|(_, best)| len > best) {
                longest = Some((d, len));
            }
        }

        if let Some((dist, len)) = longest {
            lz77_tokens.push(Lz77Token::Match { len, dist });
            i += len;
        } else {
            lz77_tokens.push(Lz77Token::Literal(input[i]));
            i += 1;
        }
    }

    lz77_tokens
}

pub fn encode<W: Write>(input: &[u8], output: &mut W, level: Level) -> io::Result<()> {
    let mut bit_writer = BitWriter::new(output);

    match level {
        Level::NonCompressed => {
            if input.is_empty() {
                bit_writer.write_bit(true)?;
                bit_writer.write_bits_lsb(u64::from(u8::from(&level.btype())), 2)?;
                bit_writer.align()?;

                let len = 0_u16;
                bit_writer.w.write_all(&len.to_le_bytes())?;
                bit_writer.w.write_all(&(!len).to_le_bytes())?;
            } else {
                let mut chunks = input.chunks((2_usize.pow(16)) - 1).peekable();
                while let Some(data) = chunks.next() {
                    bit_writer.write_bit(chunks.peek().is_none())?;
                    bit_writer.write_bits_lsb(u64::from(u8::from(&level.btype())), 2)?;

                    bit_writer.align()?;

                    // SAFETY: input is split into chunks of at most (2^16)-1 bytes, so LEN fits in a u16.
                    let len = u16::try_from(data.len()).unwrap();

                    bit_writer.w.write_all(&len.to_le_bytes())?;
                    bit_writer.w.write_all(&(!len).to_le_bytes())?;
                    bit_writer.w.write_all(data)?;
                }
            }
        }
        Level::CompressedWithFixedHuffmanCodesWithoutLZ77 => {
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
        Level::CompressedWithFixedHuffmanCodes => {
            let btype = BType::CompressedWithFixedHuffmanCodes;

            bit_writer.write_bit(true)?;
            bit_writer.write_bits_lsb(u64::from(u8::from(&btype)), 2)?;

            let huffman_codes = assign_canonical_codes(&FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS);
            let lz77_tokens = parse_lz77(input);

            for token in lz77_tokens {
                match token {
                    Lz77Token::Literal(b) => {
                        bit_writer.write_bits_msb(
                            huffman_codes[b as usize] as u64,
                            FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS[b as usize] as u32,
                        )?;
                    }
                    Lz77Token::Match { len, dist } => {
                        {
                            let (sym, extra) = encode_match_length(len as u16);
                            bit_writer.write_bits_msb(
                                huffman_codes[sym as usize].into(),
                                FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS[sym as usize] as u32,
                            )?;
                            let extra_bits = LENGTH_EXTRA_BITS[(sym - 257) as usize];
                            if extra_bits > 0 {
                                bit_writer.write_bits_lsb(extra as u64, extra_bits as u32)?;
                            }
                        }

                        {
                            let (sym, extra) = encode_match_distance(dist as u16);
                            bit_writer.write_bits_msb(sym.into(), 5)?;
                            let extra_bits = DISTANCE_EXTRA_BITS[sym as usize];
                            if extra_bits > 0 {
                                bit_writer.write_bits_lsb(extra as u64, extra_bits as u32)?;
                            }
                        }
                    }
                }
            }

            bit_writer.write_bits_msb(
                huffman_codes[256] as u64,
                FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS[256] as u32,
            )?;
        }
        Level::CompressedWithDynamicHuffmanCodes => {}
    }

    bit_writer.finish()
}
