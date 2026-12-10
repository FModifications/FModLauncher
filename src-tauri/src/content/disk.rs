use super::{
    cache,
    manifest::{ContentFile, Manifest},
    progress::Control,
};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

pub fn inspect(
    path: &Path,
    entry: &ContentFile,
    manifest: &Manifest,
    control: &Control,
) -> Result<(bool, Vec<bool>), String> {
    let Some(metadata) = cache::regular(path)? else {
        return Ok((false, vec![false; entry.chunks.len()]));
    };

    let complete = cache::matches_with_progress(
        path,
        &entry.sha256,
        entry.crc32.as_deref(),
        entry.size,
        control,
        |bytes| control.checked(bytes),
    )?;
    if complete {
        return Ok((true, vec![true; entry.chunks.len()]));
    }

    let valid = inspect_chunks(path, entry, manifest, control)?;
    if metadata.len() == entry.size && valid.iter().all(|value| *value) {
        return Err(format!(
            "The manifest contains inconsistent file hashes for {}.",
            entry.path
        ));
    }

    Ok((false, valid))
}

pub fn inspect_chunks(
    path: &Path,
    entry: &ContentFile,
    manifest: &Manifest,
    control: &Control,
) -> Result<Vec<bool>, String> {
    let mut valid = vec![false; entry.chunks.len()];
    let metadata = cache::regular(path)?;
    let message = format!("Checking chunks in {}...", entry.path);
    control.checking_pass(&message);
    if metadata.is_none() {
        return Ok(valid);
    }

    let mut input = File::open(path).map_err(|error| error.to_string())?;
    let mut buffer = vec![0_u8; 256 * 1024];
    let mut offset = 0;
    for (index, key) in entry.chunks.iter().enumerate() {
        control.check()?;
        let chunk = &manifest.chunks[key];
        input
            .seek(SeekFrom::Start(offset))
            .map_err(|error| error.to_string())?;
        let mut remaining = chunk.size;
        let mut hash = Sha256::new();
        while remaining > 0 {
            control.check()?;
            let limit = buffer.len().min(remaining as usize);
            let count = input
                .read(&mut buffer[..limit])
                .map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }

            remaining -= count as u64;
            hash.update(&buffer[..count]);
            control.checked(count as u64);
        }

        valid[index] = remaining == 0 && format!("{:x}", hash.finalize()) == chunk.sha256;
        offset += chunk.size;
    }

    Ok(valid)
}

pub fn copy_range(
    source: &Path,
    target: &Path,
    offset: u64,
    size: u64,
    control: &Control,
) -> Result<(), String> {
    let mut input = File::open(source).map_err(|error| error.to_string())?;
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .open(target)
        .map_err(|error| error.to_string())?;
    input
        .seek(SeekFrom::Start(offset))
        .map_err(|error| error.to_string())?;
    output
        .seek(SeekFrom::Start(offset))
        .map_err(|error| error.to_string())?;
    let mut remaining = size;
    let mut buffer = vec![0_u8; 256 * 1024];
    while remaining > 0 {
        control.check()?;
        let limit = buffer.len().min(remaining as usize);
        input
            .read_exact(&mut buffer[..limit])
            .map_err(|error| error.to_string())?;
        output
            .write_all(&buffer[..limit])
            .map_err(|error| error.to_string())?;
        remaining -= limit as u64;
    }

    Ok(())
}
