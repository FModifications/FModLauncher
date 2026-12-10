use super::{cache, manifest::Manifest, paths, validation};
use std::collections::HashSet;
use std::path::Path;

pub fn prune(root: &Path, base: &Manifest, custom: &Manifest) -> Result<(), String> {
    let mut stages = HashSet::new();
    let mut objects = HashSet::new();
    for manifest in [base, custom] {
        stages.extend(manifest.files.iter().map(paths::staging_stem));
        objects.extend(manifest.chunks.keys().cloned());
    }

    let workspace = paths::workspace(root)?;
    for (folder, retained) in [("staging", stages), ("objects", objects)] {
        let directory = workspace.join(folder);
        cache::directory(&directory)?;
        for entry in std::fs::read_dir(directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            let stem = path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            let extension = path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            if stem.len() != 64
                || !stem.bytes().all(|byte| byte.is_ascii_hexdigit())
                || !["bin", "part"].contains(&extension)
            {
                continue;
            }

            if !retained.contains(stem) {
                cache::regular(&path)?;
                std::fs::remove_file(path).map_err(|error| error.to_string())?;
            }
        }
    }

    Ok(())
}

pub fn check_archives<'a>(
    root: &Path,
    base: &Manifest,
    custom: &Manifest,
    obsolete: impl Iterator<Item = &'a String>,
) -> Result<(), String> {
    let mut allowed: HashSet<_> = base
        .files
        .iter()
        .chain(&custom.files)
        .map(|file| file.path.to_lowercase())
        .collect();
    allowed.extend(obsolete.cloned());

    for folder in ["FortniteGame/Content/Paks", "FortniteGame/Content/FModPaks"] {
        let mut pending = vec![root.join(folder)];
        while let Some(directory) = pending.pop() {
            if !directory.exists() {
                continue;
            }

            cache::directory(&directory)?;
            for entry in std::fs::read_dir(directory).map_err(|error| error.to_string())? {
                let entry = entry.map_err(|error| error.to_string())?;
                let metadata =
                    std::fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
                if cache::linked(&metadata) {
                    return Err("Remove symbolic links from the game content folders.".into());
                }

                if metadata.is_dir() {
                    pending.push(entry.path());
                    continue;
                }

                let path = entry.path();
                let relative = path
                    .strip_prefix(root)
                    .map_err(|error| error.to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                validation::validate_path(&relative)?;
                let extension = path
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ["pak", "sig", "utoc", "ucas"].contains(&extension.as_str())
                    && !allowed.contains(&relative.to_lowercase())
                {
                    return Err(format!(
                        "Move the unrecognized game archive out of this installation: {}",
                        path.display()
                    ));
                }
            }
        }
    }

    Ok(())
}
