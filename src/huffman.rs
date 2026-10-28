use crate::consts::{DISTANCE_BASE, LENGTH_BASE, MAX_BITS};
use std::{cmp::Reverse, collections::BinaryHeap, ops};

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

pub(crate) fn assign_canonical_codes(lengths: &[u8]) -> Vec<u16> {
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

pub(crate) trait HuffmanFreq: Ord + Copy + ops::Add<Output = Self> + Into<usize> {}

impl<T: Ord + Copy + ops::Add<Output = T> + Into<usize>> HuffmanFreq for T {}

#[derive(Debug, PartialEq, Eq)]
enum HuffmanNode<T> {
    Leaf {
        sym: usize,
        freq: T,
    },
    Internal {
        left_idx: usize,
        right_idx: usize,
        freq: T,
    },
}

impl<T: HuffmanFreq> HuffmanNode<T> {
    fn freq(&self) -> T {
        match *self {
            HuffmanNode::Leaf { freq, .. } => freq,
            HuffmanNode::Internal { freq, .. } => freq,
        }
    }
}

pub(crate) fn huffman_lengths<const N: usize, T: HuffmanFreq>(input: &[T; N]) -> [usize; N] {
    let mut nodes: Vec<_> = input
        .iter()
        .enumerate()
        .map(|(sym, &freq)| HuffmanNode::Leaf { sym, freq })
        .collect();

    let mut queue = BinaryHeap::new();
    for (idx, node) in nodes.iter().enumerate() {
        let freq = node.freq();
        if freq.into() == 0 {
            continue;
        }

        queue.push(Reverse((freq, idx)));
    }

    while queue.len() >= 2 {
        // SAFETY: we ensure that the queue has more than 2 items
        let Reverse(a) = queue.pop().unwrap();
        // SAFETY: we ensure that the queue has more than 2 items
        let Reverse(b) = queue.pop().unwrap();

        let freq = a.0 + b.0;
        let idx = nodes.len();
        nodes.push(HuffmanNode::Internal {
            left_idx: a.1,
            right_idx: b.1,
            freq,
        });
        queue.push(Reverse((freq, idx)));
    }

    fn dfs<T: HuffmanFreq>(
        nodes: &[HuffmanNode<T>],
        idx: usize,
        depth: usize,
        lengths: &mut [usize],
    ) {
        match nodes[idx] {
            HuffmanNode::Leaf { sym, .. } => {
                lengths[sym] = depth;
            }
            HuffmanNode::Internal {
                left_idx,
                right_idx,
                ..
            } => {
                dfs(nodes, left_idx, depth + 1, lengths);
                dfs(nodes, right_idx, depth + 1, lengths);
            }
        }
    }

    debug_assert!(queue.len() == 1);
    let mut lengths = [0; N];
    let Some(Reverse((_, root))) = queue.pop() else {
        return lengths;
    };

    match nodes[root] {
        HuffmanNode::Leaf { sym, .. } => {
            lengths[sym] = 1;
        }
        HuffmanNode::Internal { .. } => {
            dfs(&nodes, root, 0, &mut lengths);
        }
    }

    lengths
}
