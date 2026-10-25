use deflate_rs::gzip::compress_gzip;
use std::{env, fs, io};

fn main() -> io::Result<()> {
    let mut args = env::args();
    let program = args.next().unwrap();
    let show_usage = || panic!("Usage: {program} <input>");

    let input = args.next().unwrap_or_else(show_usage);

    let data = fs::read(&input)?;
    let compressed = compress_gzip(&data)?;
    fs::write(format!("{input}.gz"), compressed)?;

    Ok(())
}
