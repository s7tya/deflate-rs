use crate::{
    bit_writer::BitWriter,
    consts::{DISTANCE_EXTRA_BITS, FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS, LENGTH_EXTRA_BITS},
    huffman::{
        assign_canonical_codes, encode_match_distance, encode_match_length, huffman_lengths,
    },
};
use std::io::{self, Write};

pub(crate) mod bit_writer;
pub(crate) mod consts;
pub mod gzip;
pub(crate) mod huffman;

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
        for d in 1..=usize::min(i, 32 * 1024) {
            let len = input[i..]
                .iter()
                .zip(&input[i - d..])
                .take(258)
                .take_while(|(a, b)| a == b)
                .count();
            if len >= 3 && longest.is_none_or(|(_, best)| len > best) {
                longest = Some((d, len));
            }
        }

        if let Some((dist, len)) = longest {
            debug_assert!((3..=258).contains(&len));
            debug_assert!((1..=(32 * 1024)).contains(&dist));

            lz77_tokens.push(Lz77Token::Match { len, dist });
            i += len;
        } else {
            lz77_tokens.push(Lz77Token::Literal(input[i]));
            i += 1;
        }
    }

    lz77_tokens
}

impl<W: Write> BitWriter<W> {
    fn write_lz77_tokens_using_huffman_codes(
        &mut self,
        tokens: &[Lz77Token],
        litlen_len: &[u8],
        litlen_codes: &[u16],
        dist_len: &[u8],
        dist_codes: &[u16],
    ) -> io::Result<()> {
        for token in tokens {
            match *token {
                Lz77Token::Literal(b) => {
                    self.write_bits_msb(
                        litlen_codes[b as usize] as u64,
                        litlen_len[b as usize] as u32,
                    )?;
                }
                Lz77Token::Match { len, dist } => {
                    {
                        let (sym, extra) = encode_match_length(len as u16);
                        self.write_bits_msb(
                            litlen_codes[sym as usize].into(),
                            litlen_len[sym as usize] as u32,
                        )?;
                        let extra_bits = LENGTH_EXTRA_BITS[(sym - 257) as usize];
                        if extra_bits > 0 {
                            self.write_bits_lsb(extra as u64, extra_bits as u32)?;
                        }
                    }

                    {
                        let (sym, extra) = encode_match_distance(dist as u16);
                        self.write_bits_msb(
                            dist_codes[sym as usize].into(),
                            dist_len[sym as usize].into(),
                        )?;
                        let extra_bits = DISTANCE_EXTRA_BITS[sym as usize];
                        if extra_bits > 0 {
                            self.write_bits_lsb(extra as u64, extra_bits as u32)?;
                        }
                    }
                }
            }
        }

        Ok(())
    }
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

            let tokens = parse_lz77(input);

            let litlen_len = &FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS;
            let litlen_codes = assign_canonical_codes(litlen_len);
            let dist_len = [5u8; 32];
            let dist_codes: [u16; 32] = std::array::from_fn(|i| i as u16);

            bit_writer.write_lz77_tokens_using_huffman_codes(
                &tokens,
                litlen_len,
                &litlen_codes,
                &dist_len,
                &dist_codes,
            )?;
            bit_writer.write_bits_msb(litlen_codes[256] as u64, litlen_len[256] as u32)?;
        }
        Level::CompressedWithDynamicHuffmanCodes => {
            let btype = BType::CompressedWithDynamicHuffmanCodes;

            bit_writer.write_bit(true)?;
            bit_writer.write_bits_lsb(u64::from(u8::from(&btype)), 2)?;

            let tokens = parse_lz77(input);
            let (mut litlen_freq, dist_freq) = tokens.iter().fold(
                ([0_usize; 286], [0_usize; 30]),
                |(mut litlen_freq, mut dist_freq), token| {
                    match *token {
                        Lz77Token::Literal(b) => {
                            litlen_freq[b as usize] += 1;
                        }
                        Lz77Token::Match { len, dist } => {
                            let (len_sym, _) = encode_match_length(len as u16);
                            let (dist_sym, _) = encode_match_distance(dist as u16);
                            litlen_freq[len_sym as usize] += 1;
                            dist_freq[dist_sym as usize] += 1;
                        }
                    }

                    (litlen_freq, dist_freq)
                },
            );
            litlen_freq[256] += 1;

            let litlen_len = huffman_lengths(&litlen_freq);
            let dist_len = huffman_lengths(&dist_freq);

            let litlen_n = litlen_len
                .iter()
                .rposition(|&x| x != 0)
                .map(|i| i + 1)
                .unwrap_or(0)
                .max(257);
            let dist_n = dist_len
                .iter()
                .rposition(|&x| x != 0)
                .map(|i| i + 1)
                .unwrap_or(0)
                .max(1);
            let hlit = litlen_n - 257;
            let hdist = dist_n - 1;

            bit_writer.write_bits_lsb(hlit as u64, 5)?;
            bit_writer.write_bits_lsb(hdist as u64, 5)?;

            let lengths: Vec<_> = litlen_len[..litlen_n]
                .iter()
                .copied()
                .chain(dist_len[..dist_n].iter().copied())
                .map(|x| x as u8)
                .collect();

            let rle_tokens = rle(lengths.as_slice());
            let mut freq_cl = [0usize; 19];
            for &(code, _) in &rle_tokens {
                freq_cl[code as usize] += 1;
            }

            let cl_len = huffman_lengths(&freq_cl);

            const CL_ORDER: [usize; 19] = [
                16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
            ];

            let cl_n = CL_ORDER
                .iter()
                .rposition(|&s| cl_len[s] != 0)
                .map(|i| i + 1)
                .unwrap_or(0)
                .max(4);
            let hclen = cl_n - 4;

            bit_writer.write_bits_lsb(hclen as u64, 4)?;

            for &sym in &CL_ORDER[..cl_n] {
                bit_writer.write_bits_lsb(cl_len[sym] as u64, 3)?;
            }

            let cl_len: Vec<_> = cl_len.into_iter().map(|x| x as u8).collect();
            let huffman_codes = assign_canonical_codes(&cl_len);

            for (code, extra) in rle_tokens {
                bit_writer.write_bits_msb(
                    huffman_codes[code as usize] as u64,
                    cl_len[code as usize] as u32,
                )?;
                if let Some((extra, bits)) = extra {
                    bit_writer.write_bits_lsb(extra as u64, bits as u32)?;
                }
            }

            let litlen_len: Vec<_> = litlen_len.iter().map(|&x| x as u8).collect();
            let dist_len: Vec<_> = dist_len.iter().map(|&x| x as u8).collect();
            let litlen_codes = assign_canonical_codes(&litlen_len);
            let dist_codes = assign_canonical_codes(&dist_len);

            bit_writer.write_lz77_tokens_using_huffman_codes(
                &tokens,
                &litlen_len,
                &litlen_codes,
                &dist_len,
                &dist_codes,
            )?;

            bit_writer.write_bits_msb(litlen_codes[256].into(), litlen_len[256].into())?;
        }
    }

    bit_writer.finish()
}

fn rle(input: &[u8]) -> Vec<(u8, Option<(u8, u8)>)> {
    let mut output = vec![];
    let mut prev = None;
    let mut i = 0;
    while i < input.len() {
        let v = input[i];
        let mut run = 1;
        while i + run < input.len() && input[i + run] == v {
            run += 1;
        }
        i += run;

        if v == 0 {
            while run > 0 {
                if run >= 11 {
                    let r = usize::min(run, 138);
                    output.push((18, Some(((r - 11) as u8, 7))));
                    run -= r;
                } else if run >= 3 {
                    output.push((17, Some(((run - 3) as u8, 3))));
                    run = 0;
                } else {
                    output.push((0, None));
                    run -= 1;
                }
            }
            prev = Some(0);
        } else {
            while run > 0 {
                if prev == Some(v) && run >= 3 {
                    let r = usize::min(run, 6);
                    output.push((16, Some(((r - 3) as u8, 2))));
                    run -= r;
                } else {
                    output.push((v, None));
                    prev = Some(v);
                    run -= 1;
                }
            }
        }
    }

    output
}
