use super::{cache, manifest::Chunk, progress::Control};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

pub fn write_chunk(
    source: &Path,
    destination: &Path,
    offset: u64,
    chunk: &Chunk,
    control: &Control,
) -> Result<(), String> {
    control.check()?;
    let source_info = cache::regular(source)?.ok_or("The downloaded chunk is missing.")?;
    let destination_info =
        cache::regular(destination)?.ok_or("The installation staging file is missing.")?;
    let end = offset
        .checked_add(chunk.size)
        .ok_or("Invalid chunk offset.")?;

    if chunk.size == 0
        || chunk.size > 64 << 20
        || source_info.len() != chunk.stored_size
        || end > destination_info.len()
    {
        return Err("The downloaded chunk has invalid sizes or offsets.".into());
    }

    let file = File::open(source).map_err(|error| error.to_string())?;
    let input = BufReader::with_capacity(256 * 1024, file);
    let mut reader: Box<dyn Read> = match chunk.encoding.as_str() {
        "raw" => Box::new(input),
        "zstd" => {
            let mut decoder = zstd::stream::read::Decoder::with_buffer(input)
                .map_err(|error| format!("Could not decode the chunk: {error}"))?;
            decoder
                .window_log_max(26)
                .map_err(|error| error.to_string())?;
            Box::new(decoder)
        }
        _ => return Err("Unsupported chunk encoding.".into()),
    };
    let mut output = OpenOptions::new()
        .write(true)
        .open(destination)
        .map_err(|error| error.to_string())?;
    output
        .seek(SeekFrom::Start(offset))
        .map_err(|error| error.to_string())?;
    let mut output = BufWriter::with_capacity(256 * 1024, output);
    let mut hash = Sha256::new();
    let mut written = 0_u64;
    let mut buffer = vec![0_u8; 256 * 1024];

    loop {
        control.check()?;
        let remaining = chunk.size - written;
        let limit = buffer.len().min(remaining.saturating_add(1) as usize);
        let count = reader
            .read(&mut buffer[..limit])
            .map_err(|error| error.to_string())?;

        if count == 0 {
            break;
        }

        if count as u64 > remaining {
            return Err("The chunk exceeds its expected decompressed size.".into());
        }

        output
            .write_all(&buffer[..count])
            .map_err(|error| error.to_string())?;
        hash.update(&buffer[..count]);
        written += count as u64;
    }

    if written != chunk.size || format!("{:x}", hash.finalize()) != chunk.sha256 {
        return Err("The chunk failed its decompressed integrity check.".into());
    }

    output.flush().map_err(|error| error.to_string())
}
