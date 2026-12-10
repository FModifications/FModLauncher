use super::manifest::{Chunk, Manifest};
use reqwest::Url;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub fn validate(manifest: &Manifest, channel: &str) -> Result<(), String> {
    if !matches!(manifest.schema, 1 | 2) || manifest.hash != "sha256" || manifest.build != "8.51" {
        return Err("This game manifest uses an unsupported format or build.".into());
    }

    if manifest.channel != channel || !matches!(channel, "base" | "custom") {
        return Err("The server returned the wrong game content channel.".into());
    }

    if manifest.revision.is_empty() || manifest.revision.len() > 80 {
        return Err("The game manifest has an invalid revision.".into());
    }

    if !(1 << 20..=64 << 20).contains(&manifest.chunk_size) {
        return Err("The game manifest has an unsupported chunk size.".into());
    }

    validate_url(&manifest.base_url)?;
    for (key, chunk) in &manifest.chunks {
        validate_chunk(key, chunk, manifest.chunk_size)?;
    }

    let mut paths = BTreeSet::new();
    let mut used = BTreeSet::new();
    let mut total_size = 0_u64;
    let empty_hash = format!("{:x}", Sha256::digest([]));
    for file in &manifest.files {
        validate_path(&file.path)?;
        let normalized = file.path.to_lowercase();
        if !paths.insert(normalized) || !valid_hash(&file.sha256) {
            return Err("The game manifest contains a duplicate path or invalid file hash.".into());
        }

        if file.size == 0 && file.sha256 != empty_hash {
            return Err(format!("Invalid checksum for empty file: {}", file.path));
        }

        if manifest.schema == 2 && file.crc32.is_none() {
            return Err(format!("Missing CRC32 for {}.", file.path));
        }

        if let Some(crc32) = &file.crc32 {
            if !valid_hex(crc32, 8) || (file.size == 0 && crc32 != "00000000") {
                return Err(format!("Invalid CRC32 for {}.", file.path));
            }
        }

        let mut size = 0_u64;
        for (index, key) in file.chunks.iter().enumerate() {
            let chunk = manifest
                .chunks
                .get(key)
                .ok_or("A game file references a missing chunk.")?;
            size = size
                .checked_add(chunk.size)
                .ok_or("Game file is too large.")?;
            if index + 1 < file.chunks.len() && chunk.size != manifest.chunk_size {
                return Err(format!("Invalid chunk layout for {}.", file.path));
            }

            used.insert(key);
        }

        if size != file.size {
            return Err(format!("Chunk sizes do not match {}.", file.path));
        }

        total_size = total_size
            .checked_add(file.size)
            .ok_or("The game manifest is too large.")?;
    }

    for path in &paths {
        let mut parent = path.as_str();
        while let Some((directory, _)) = parent.rsplit_once('/') {
            if paths.contains(directory) {
                return Err("The game manifest contains conflicting file and folder paths.".into());
            }

            parent = directory;
        }
    }

    if used.len() != manifest.chunks.len() {
        return Err("The game manifest contains unused chunks.".into());
    }

    Ok(())
}

fn validate_chunk(key: &str, chunk: &Chunk, maximum: u64) -> Result<(), String> {
    let invalid_size = chunk.size == 0
        || chunk.size > maximum
        || chunk.stored_size == 0
        || chunk.stored_size > chunk.size;
    if invalid_size || !valid_hash(key) || !valid_hash(&chunk.sha256) {
        return Err("The game manifest contains invalid chunk metadata.".into());
    }

    match chunk.encoding.as_str() {
        "raw" if chunk.size == chunk.stored_size && key == chunk.sha256 => Ok(()),
        "zstd" => Ok(()),
        _ => Err("The game manifest contains an unsupported chunk encoding.".into()),
    }
}

pub fn valid_hash(value: &str) -> bool {
    valid_hex(value, 64)
}

fn valid_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn validate_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|_| "The server returned an invalid content URL.")?;
    let invalid = url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some();
    if invalid {
        return Err(
            "Game content must use an HTTPS URL without credentials, query, or fragment.".into(),
        );
    }

    Ok(url)
}

pub fn validate_path(value: &str) -> Result<(), String> {
    let invalid = value.is_empty()
        || value.len() > 4096
        || value
            .chars()
            .any(|character| character.is_control() || "\\:*?\"<>|".contains(character));
    if invalid {
        return Err("The game manifest contains an unsafe destination path.".into());
    }

    for (index, part) in value.split('/').enumerate() {
        let unsafe_component = part.is_empty()
            || matches!(part, "." | "..")
            || part.ends_with(['.', ' '])
            || (index == 0 && part.eq_ignore_ascii_case(".fmod-download"));
        if unsafe_component {
            return Err(format!("Unsafe game destination: {value}"));
        }

        let name = part
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end_matches(' ')
            .to_uppercase();
        let reserved = matches!(
            name.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        );
        let device = name
            .strip_prefix("COM")
            .or_else(|| name.strip_prefix("LPT"));
        let numbered_device = device.is_some_and(|suffix| {
            suffix.chars().count() == 1
                && suffix.contains(['1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³'])
        });
        if reserved || numbered_device {
            return Err(format!("Reserved Windows destination: {value}"));
        }
    }

    Ok(())
}
