use super::{cache, manifest::Manifest, paths, progress::Control};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Owned {
    pub path: String,
    pub hashes: Vec<String>,
    pub stamp: Option<Stamp>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Stamp {
    hash: String,
    size: u64,
    seconds: u64,
    nanos: u32,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Ledger {
    #[serde(default)]
    pub repair_pending: bool,
    pub files: BTreeMap<String, Owned>,
}

impl Ledger {
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = paths::workspace(root)?.join("custom.json");
        let Some(metadata) = cache::regular(&path)? else {
            return Ok(Self::default());
        };
        if metadata.len() > 64 << 20 {
            return Err("The saved custom file list is too large.".into());
        }

        let data = std::fs::read(path).map_err(|error| error.to_string())?;
        let message = "The saved custom file list is invalid. Move .fmod-download/custom.json aside to recover.";
        let ledger: Self = serde_json::from_slice(&data).map_err(|_| message)?;
        for (key, owned) in &ledger.files {
            paths::safe(root, &owned.path)?;
            if key != &owned.path.to_lowercase() {
                return Err("The saved custom file list has conflicting paths.".into());
            }
        }

        Ok(ledger)
    }

    pub fn save(&self, root: &Path) -> Result<(), String> {
        let directory = paths::workspace(root)?;
        let target = directory.join("custom.json");
        let temporary = directory.join("custom.json.part");
        cache::regular(&target)?;
        cache::regular(&temporary)?;
        let data = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        let mut file = std::fs::File::create(&temporary).map_err(|error| error.to_string())?;
        std::io::Write::write_all(&mut file, &data).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        std::fs::rename(temporary, target).map_err(|error| error.to_string())
    }

    pub fn remember(&mut self, manifest: &Manifest) {
        for entry in &manifest.files {
            let owned = self.files.entry(entry.path.to_lowercase()).or_default();
            owned.path = entry.path.clone();
            if !owned.hashes.contains(&entry.sha256) {
                owned.hashes.push(entry.sha256.clone());
            }
        }
    }

    pub fn unchanged(
        &self,
        root: &Path,
        entry: &super::manifest::ContentFile,
    ) -> Result<bool, String> {
        let Some(stamp) = self
            .files
            .get(&entry.path.to_lowercase())
            .and_then(|owned| owned.stamp.as_ref())
        else {
            return Ok(false);
        };
        let destination = paths::safe(root, &entry.path)?;
        let Some(metadata) = cache::regular(&destination)? else {
            return Ok(false);
        };
        let modified = metadata
            .modified()
            .map_err(|error| error.to_string())?
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?;
        Ok(stamp.hash == entry.sha256
            && stamp.size == entry.size
            && metadata.len() == stamp.size
            && modified.as_secs() == stamp.seconds
            && modified.subsec_nanos() == stamp.nanos)
    }

    pub fn check_obsolete(
        &self,
        root: &Path,
        base: &Manifest,
        custom: &Manifest,
        control: &Control,
    ) -> Result<BTreeMap<String, String>, String> {
        let current: BTreeSet<_> = base
            .files
            .iter()
            .chain(&custom.files)
            .map(|entry| entry.path.to_lowercase())
            .collect();
        let mut obsolete = BTreeMap::new();
        for (key, owned) in &self.files {
            control.check()?;
            if current.contains(key) {
                continue;
            }

            let path = paths::safe(root, &owned.path)?;
            let Some(hash) = obsolete_hash(&path, control)? else {
                continue;
            };
            if !owned.hashes.contains(&hash) {
                return Err(modified_obsolete(&path));
            }

            obsolete.insert(key.clone(), hash);
        }

        Ok(obsolete)
    }

    pub fn finish(
        &mut self,
        root: &Path,
        custom: &Manifest,
        obsolete: BTreeMap<String, String>,
        control: &Control,
    ) -> Result<(), String> {
        for (key, expected_hash) in obsolete {
            control.check()?;
            let path = paths::safe(root, &self.files[&key].path)?;
            let Some(hash) = obsolete_hash(&path, control)? else {
                continue;
            };
            if hash != expected_hash {
                return Err(modified_obsolete(&path));
            }

            std::fs::remove_file(&path).map_err(|error| error.to_string())?;
        }

        let current: BTreeSet<_> = custom
            .files
            .iter()
            .map(|entry| entry.path.to_lowercase())
            .collect();
        self.files.retain(|key, _| current.contains(key));

        for entry in &custom.files {
            let path = paths::safe(root, &entry.path)?;
            let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
            let modified = metadata
                .modified()
                .map_err(|error| error.to_string())?
                .duration_since(UNIX_EPOCH)
                .map_err(|error| error.to_string())?;
            if let Some(owned) = self.files.get_mut(&entry.path.to_lowercase()) {
                owned.stamp = Some(Stamp {
                    hash: entry.sha256.clone(),
                    size: metadata.len(),
                    seconds: modified.as_secs(),
                    nanos: modified.subsec_nanos(),
                });
            }
        }

        self.save(root)
    }
}

fn obsolete_hash(path: &Path, control: &Control) -> Result<Option<String>, String> {
    let mut hash = Sha256::new();
    let size = cache::read_file(path, control, |bytes| hash.update(bytes))?;
    Ok(size.map(|_| format!("{:x}", hash.finalize())))
}

fn modified_obsolete(path: &Path) -> String {
    format!(
        "Move the modified obsolete custom file out of the installation: {}",
        path.display()
    )
}

pub struct DirectoryLock {
    _file: std::fs::File,
}

impl DirectoryLock {
    pub fn acquire(root: &Path) -> Result<Self, String> {
        let path = paths::workspace(root)?.join("install.lock");
        cache::regular(&path)?;
        // An OS lock is released on crashes, unlike a lock-file presence check.
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|error| error.to_string())?;
        file.try_lock()
            .map_err(|_| "Another launcher is using this installation.")?;
        Ok(Self { _file: file })
    }
}
