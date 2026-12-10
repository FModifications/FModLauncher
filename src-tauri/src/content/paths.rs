use super::{cache, manifest::ContentFile, validation};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub fn safe(root: &Path, relative: &str) -> Result<PathBuf, String> {
    validation::validate_path(relative)?;
    let destination = root.join(relative);
    let mut current = root.to_path_buf();
    for component in relative.split('/') {
        current.push(component);
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) if cache::linked(&metadata) => {
                return Err(format!(
                    "Remove the symbolic link or junction at {}.",
                    current.display()
                ));
            }
            Ok(metadata) if current != destination && !metadata.is_dir() => {
                return Err(format!(
                    "A file blocks the installation path {}.",
                    current.display()
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }

    cache::regular(&destination)?;
    Ok(destination)
}

pub fn prepare(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let destination = safe(root, relative)?;
    let parent = destination.parent().ok_or("Invalid installation path.")?;
    cache::directory(parent)?;
    Ok(destination)
}

pub fn workspace(root: &Path) -> Result<PathBuf, String> {
    let directory = root.join(".fmod-download");
    cache::directory(&directory)?;
    Ok(directory)
}

pub fn staging_stem(file: &ContentFile) -> String {
    // Keep the name stable so interrupted installs can reuse staged data.
    let identity = format!("{}:{}", file.path.to_lowercase(), file.sha256);
    format!("{:x}", Sha256::digest(identity.as_bytes()))
}
