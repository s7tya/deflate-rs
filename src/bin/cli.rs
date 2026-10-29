use clap::Parser;
use deflate_rs::{Level, gzip::gzip};
use std::{
    error::Error,
    fs,
    io::{self, Write},
};

#[derive(Parser)]
struct Args {
    #[arg(short = 'l', long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=3))]
    level: u8,
    input: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let level = match args.level {
        0 => Level::NonCompressed,
        1 => Level::CompressedWithFixedHuffmanCodesWithoutLZ77,
        2 => Level::CompressedWithFixedHuffmanCodes,
        3 => Level::CompressedWithDynamicHuffmanCodes,
        _ => unreachable!(),
    };
    let data = fs::read(&args.input)?;
    let mut output = vec![];
    gzip(&data, &mut output, level)?;
    io::stdout().write_all(&output)?;

    Ok(())
}
