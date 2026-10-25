use std::io::{self, Write};

pub mod gzip;

pub struct BitWriter<W: Write> {
    pub w: W,
    bitpos: usize,
    buf: u8,
}

impl<W: Write> BitWriter<W> {
    pub fn new(w: W) -> Self {
        Self {
            w,
            bitpos: 0,
            buf: 0,
        }
    }

    pub fn write_bit(&mut self, bit: bool) -> io::Result<()> {
        self.buf |= u8::from(bit) << self.bitpos;
        self.bitpos += 1;

        if self.bitpos == 8 {
            self.w.write_all(&[self.buf])?;
            self.buf = 0;
            self.bitpos = 0;
        }

        Ok(())
    }

    pub fn write_bits_lsb(&mut self, value: u64, n: u32) -> io::Result<()> {
        for i in 0..n {
            self.write_bit(((value >> i) & 1) != 0)?;
        }
        Ok(())
    }

    pub fn write_bits_msb(&mut self, value: u64, n: u32) -> io::Result<()> {
        for i in (0..n).rev() {
            self.write_bit(((value >> i) & 1) != 0)?;
        }
        Ok(())
    }

    pub fn align(&mut self) -> io::Result<()> {
        if self.bitpos != 0 {
            self.w.write_all(&[self.buf])?;
            self.buf = 0;
            self.bitpos = 0;
        }

        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        self.align()?;
        Ok(self.w)
    }
}

pub struct Block<'input> {
    pub bfinal: bool,
    pub btype: BType<'input>,
}

impl<'input> Block<'input> {
    pub fn new(bfinal: bool, btype: BType<'input>) -> Self {
        Block { bfinal, btype }
    }
}

pub enum BType<'input> {
    NonCompressed { data: &'input [u8] },
    CompressedWithFixedHuffmanCodes,
    CompressedWithDynamicHuffmanCodes,
    Reserved,
}

impl<'input> From<&BType<'input>> for u8 {
    fn from(value: &BType) -> Self {
        match value {
            BType::NonCompressed { .. } => 0b00,
            BType::CompressedWithFixedHuffmanCodes => 0b01,
            BType::CompressedWithDynamicHuffmanCodes => 0b10,
            BType::Reserved => 0b11,
        }
    }
}

fn write_block<W: Write>(bit_writer: &mut BitWriter<W>, block: &Block) -> io::Result<()> {
    bit_writer.write_bit(block.bfinal)?;
    bit_writer.write_bits_lsb(u64::from(u8::from(&block.btype)), 2)?;

    match &block.btype {
        BType::NonCompressed { data } => {
            bit_writer.align()?;

            let len = u16::try_from(data.len())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "block too large"))?;
            bit_writer.w.write_all(&len.to_le_bytes())?;
            bit_writer.w.write_all(&(!len).to_le_bytes())?;
            bit_writer.w.write_all(data)?;
        }
        BType::CompressedWithFixedHuffmanCodes => {}
        BType::CompressedWithDynamicHuffmanCodes => {}
        BType::Reserved => {}
    }

    Ok(())
}

pub fn compress(input: &[u8]) -> io::Result<Vec<u8>> {
    let mut chunks = input.chunks((1 << 16) - 1);
    let mut blocks = vec![];

    while let Some(chunk) = chunks.next() {
        blocks.push(Block::new(
            chunks.len() == 0,
            BType::NonCompressed { data: chunk },
        ));
    }

    let mut bit_writer = BitWriter::new(vec![]);
    for block in blocks {
        write_block(&mut bit_writer, &block)?
    }

    bit_writer.finish()
}
