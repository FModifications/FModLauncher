use super::progress::Control;
use sha2::{Digest, Sha256};
use std::fs::{File, Metadata};
use std::io::Read;
use std::path::Path;

pub fn directory(path: &Path) -> Result<(), String> {
    for ancestor in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if ancestor.as_os_str().is_empty() {
            continue;
        }

        let metadata = match std::fs::symlink_metadata(ancestor) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if let Err(error) = std::fs::create_dir(ancestor) {
                    if error.kind() != std::io::ErrorKind::AlreadyExists {
                        return Err(error.to_string());
                    }
                }

                std::fs::symlink_metadata(ancestor).map_err(|error| error.to_string())?
            }
            Err(error) => return Err(error.to_string()),
        };

        if linked(&metadata) || !metadata.is_dir() {
            return Err(format!("Unsafe download directory: {}", ancestor.display()));
        }
    }

    Ok(())
}

pub fn regular(path: &Path) -> Result<Option<Metadata>, String> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => {
            if linked(&metadata) || !metadata.is_file() {
                return Err(format!("Unsafe download file: {}", path.display()));
            }

            Ok(Some(metadata))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub fn prefix(path: &Path, control: &Control) -> Result<(Sha256, u64), String> {
    let mut hash = Sha256::new();
    let size = read_file(path, control, |bytes| hash.update(bytes))?.unwrap_or(0);
    Ok((hash, size))
}

pub fn read_file(
    path: &Path,
    control: &Control,
    mut on_read: impl FnMut(&[u8]),
) -> Result<Option<u64>, String> {
    let Some(before) = regular(path)? else {
        return Ok(None);
    };
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut size = 0_u64;
    let mut buffer = vec![0_u8; 256 * 1024];

    loop {
        control.check()?;
        let count = file.read(&mut buffer).map_err(|error| error.to_string())?;

        if count == 0 {
            break;
        }

        size += count as u64;
        on_read(&buffer[..count]);
    }

    if size != before.len() {
        return Err("A download file changed while it was being checked.".into());
    }

    Ok(Some(size))
}

pub fn matches(path: &Path, expected: &str, size: u64, control: &Control) -> Result<bool, String> {
    matches_with_progress(path, expected, None, size, control, |_| {})
}

pub fn matches_with_progress(
    path: &Path,
    expected: &str,
    expected_crc32: Option<&str>,
    size: u64,
    control: &Control,
    mut on_read: impl FnMut(u64),
) -> Result<bool, String> {
    if !regular(path)?.is_some_and(|metadata| metadata.len() == size) {
        return Ok(false);
    }

    let mut hash = Sha256::new();
    let mut crc32 = expected_crc32.map(|_| crc32fast::Hasher::new());
    let actual_size = read_file(path, control, |bytes| {
        hash.update(bytes);
        if let Some(crc32) = &mut crc32 {
            crc32.update(bytes);
        }

        on_read(bytes.len() as u64);
    })?;
    let crc32_matches = match (expected_crc32, crc32) {
        (Some(expected), Some(hash)) => format!("{:08x}", hash.finalize()) == expected,
        _ => true,
    };
    Ok(actual_size == Some(size) && format!("{:x}", hash.finalize()) == expected && crc32_matches)
}

pub fn linked(metadata: &Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}
