pub(crate) const MAX_BITS: usize = 15;

pub(crate) const LENGTH_EXTRA_BITS: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, // 257–264
    1, 1, 1, 1, // 265–268
    2, 2, 2, 2, // 269–272
    3, 3, 3, 3, // 273–276
    4, 4, 4, 4, // 277–280
    5, 5, 5, 5, // 281–284
    0, // 285
];

pub(crate) const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];

pub(crate) const DISTANCE_EXTRA_BITS: [u8; 30] = [
    0, 0, 0, 0, // 0–3
    1, 1, // 4–5
    2, 2, // 6–7
    3, 3, // 8–9
    4, 4, // 10–11
    5, 5, // 12–13
    6, 6, // 14–15
    7, 7, // 16–17
    8, 8, // 18–19
    9, 9, // 20–21
    10, 10, // 22–23
    11, 11, // 24–25
    12, 12, // 26–27
    13, 13, // 28–29
];

pub(crate) const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

#[inline]
const fn fixed_literal_or_length_code_length(sym: u16) -> u8 {
    match sym {
        0..=143 => 8,
        144..=255 => 9,
        256..=279 => 7,
        280..=287 => 8,
        _ => panic!(),
    }
}

pub(crate) const FIXED_LITERAL_OR_LENGTH_CODE_LENGTHS: [u8; 288] = {
    let mut lens = [0u8; 288];
    let mut i = 0;
    while i < 288 {
        // i < 288, so it fits in u16.
        #[allow(clippy::cast_possible_truncation)]
        let i_u16 = i as u16;
        lens[i] = fixed_literal_or_length_code_length(i_u16);
        i += 1;
    }
    lens
};
