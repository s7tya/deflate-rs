use deflate_rs::{BType, gzip::gzip};
use std::{
    env, fs,
    io::{self, Write},
};

fn main() -> io::Result<()> {
    let mut args = env::args();
    let program = args.next().unwrap();
    let show_usage = || panic!("Usage: {program} <input>");

    let input = args.next().unwrap_or_else(show_usage);

    let data = fs::read(&input)?;
    let mut output = vec![];
    gzip(&data, &mut output, BType::CompressedWithFixedHuffmanCodes)?;
    io::stdout().write_all(&output)?;

    Ok(())
}
