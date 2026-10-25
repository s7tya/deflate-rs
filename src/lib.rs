use std::io::{self, Write};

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

    pub fn finish(mut self) -> io::Result<()> {
        self.align()
    }
}
