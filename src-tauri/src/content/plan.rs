use super::{
    cache, disk,
    ledger::Ledger,
    manifest::{Chunk, ContentFile, Manifest},
    paths,
    progress::Control,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Placement {
    pub path: PathBuf,
    pub offset: u64,
}

pub struct Job {
    pub key: String,
    pub base_url: String,
    pub chunk: Chunk,
    pub placements: Vec<Placement>,
}

pub struct Commit {
    pub target: PathBuf,
    pub staging: PathBuf,
    pub entry: ContentFile,
    verified: bool,
}

pub struct Plan {
    pub jobs: BTreeMap<String, Job>,
    pub commits: Vec<Commit>,
}

pub fn prepare(
    root: &Path,
    base: &Manifest,
    custom: &Manifest,
    ledger: &Ledger,
    operation: &str,
    control: &Control,
) -> Result<Plan, String> {
    let mut selected = BTreeMap::new();
    for file in &base.files {
        let key = file.path.to_lowercase();
        if operation != "custom" || ledger.files.contains_key(&key) {
            selected.insert(key, (file, base));
        }
    }

    for file in &custom.files {
        selected.insert(file.path.to_lowercase(), (file, custom));
    }

    for path in selected.keys() {
        let mut parent = path.as_str();
        while let Some((ancestor, _)) = parent.rsplit_once('/') {
            if selected.contains_key(ancestor) {
                return Err(
                    "The release contains conflicting base and custom destinations.".into(),
                );
            }

            parent = ancestor;
        }
    }

    let total = selected
        .values()
        .try_fold(0_u64, |sum, (file, _)| sum.checked_add(file.size))
        .ok_or("The release is too large.")?;
    control.total(total);
    control.start_checking(total);
    let mut plan = Plan {
        jobs: BTreeMap::new(),
        commits: Vec::new(),
    };
    let staging = paths::workspace(root)?.join("staging");
    cache::directory(&staging)?;
    for (file, manifest) in selected.values() {
        control.check()?;
        control.checking_file(&file.path, file.size);
        if operation == "custom" && manifest.channel == "custom" && ledger.unchanged(root, file)? {
            control.advance(file.size);
            control.checked_file();
            continue;
        }

        plan.file(root, &staging, file, manifest, control)?;
        control.checked_file();
    }

    Ok(plan)
}

impl Plan {
    fn file(
        &mut self,
        root: &Path,
        staging_root: &Path,
        entry: &ContentFile,
        manifest: &Manifest,
        control: &Control,
    ) -> Result<(), String> {
        let target = paths::prepare(root, &entry.path)?;
        let (complete, existing) = disk::inspect(&target, entry, manifest, control)?;
        if complete {
            control.advance(entry.size);
            return Ok(());
        }

        let stem = paths::staging_stem(entry);
        let staging = staging_root.join(format!("{stem}.part"));
        let mut ready = disk::inspect_chunks(&staging, entry, manifest, control)?;
        let message = format!("Preparing {}...", entry.path);
        control.phase("verifying", &message);
        let output = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&staging)
            .map_err(|error| error.to_string())?;
        output
            .set_len(entry.size)
            .map_err(|error| error.to_string())?;
        let mut offset = 0;
        for (index, key) in entry.chunks.iter().enumerate() {
            let chunk = &manifest.chunks[key];
            if !ready[index] && existing[index] {
                disk::copy_range(&target, &staging, offset, chunk.size, control)?;
                ready[index] = true;
            }

            if ready[index] {
                control.advance(chunk.size);
            } else {
                let job = self.jobs.entry(key.clone()).or_insert_with(|| Job {
                    key: key.clone(),
                    base_url: manifest.base_url.clone(),
                    chunk: chunk.clone(),
                    placements: Vec::new(),
                });
                if job.chunk.stored_size != chunk.stored_size
                    || job.chunk.sha256 != chunk.sha256
                    || job.chunk.size != chunk.size
                    || job.chunk.encoding != chunk.encoding
                {
                    return Err("The release contains conflicting chunk metadata.".into());
                }

                job.placements.push(Placement {
                    path: staging.clone(),
                    offset,
                });
            }

            offset += chunk.size;
        }

        output.sync_all().map_err(|error| error.to_string())?;
        self.commits.push(Commit {
            target,
            staging,
            entry: entry.clone(),
            verified: false,
        });
        Ok(())
    }

    pub fn commit(&self, root: &Path, control: &Control) -> Result<(), String> {
        if self.commits.iter().any(|commit| !commit.verified) {
            return Err("Game files must finish verification before installation.".into());
        }

        control.phase("verifying", "Finishing installation...");
        for commit in &self.commits {
            control.check()?;
            paths::prepare(root, &commit.entry.path)?;
            cache::regular(&commit.staging)?;
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(&commit.staging)
                .map_err(|error| error.to_string())?;
            file.sync_all().map_err(|error| error.to_string())?;
            drop(file);
            std::fs::rename(&commit.staging, &commit.target)
                .map_err(|error| format!("Could not install {}: {error}", commit.entry.path))?;
        }

        Ok(())
    }
}

impl Commit {
    pub fn verify(&mut self, control: &Control, total: u64) -> Result<(), String> {
        control.check()?;
        control.verifying(&self.entry.path, total);
        if !cache::matches_with_progress(
            &self.staging,
            &self.entry.sha256,
            self.entry.crc32.as_deref(),
            self.entry.size,
            control,
            |bytes| control.verified(bytes),
        )? {
            return Err(format!(
                "{} failed its final integrity check. Resume to repair it.",
                self.entry.path
            ));
        }

        self.verified = true;
        Ok(())
    }
}
