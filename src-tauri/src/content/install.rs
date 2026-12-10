use super::{
    cache, decode,
    ledger::{DirectoryLock, Ledger},
    manifest::Manifest,
    paths,
    plan::{self, Commit, Job, Plan},
    progress::Control,
    transfer,
};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::task::JoinSet;

enum Finished {
    Downloaded(Vec<PathBuf>),
    Verified(Commit),
}

pub async fn sync(
    root: PathBuf,
    base: Manifest,
    custom: Manifest,
    operation: String,
    control: Arc<Control>,
) -> Result<DirectoryLock, String> {
    cache::directory(&root)?;
    let lock = DirectoryLock::acquire(&root)?;
    super::maintenance::prune(&root, &base, &custom)?;
    let folder = paths::workspace(&root)?.join("objects");
    cache::directory(&folder)?;
    let worker_root = root.clone();
    let worker_control = control.clone();
    let (mut plan, mut ledger, base, custom) = tokio::task::spawn_blocking(move || {
        let mut ledger = Ledger::load(&worker_root)?;
        let operation = if ledger.repair_pending {
            "repair"
        } else {
            &operation
        };
        let plan = plan::prepare(
            &worker_root,
            &base,
            &custom,
            &ledger,
            operation,
            &worker_control,
        )?;
        ledger.repair_pending = operation != "custom";
        ledger.remember(&custom);
        ledger.save(&worker_root)?;
        Ok::<_, String>((plan, ledger, base, custom))
    })
    .await
    .map_err(|error| error.to_string())??;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(8)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || attempt.url().scheme() != "https" {
                return attempt.error("Unsafe download redirect");
            }

            attempt.follow()
        }))
        .build()
        .map_err(|error| error.to_string())?;
    download(&mut plan, client, folder, control.clone()).await?;
    control.check()?;
    tokio::task::spawn_blocking(move || {
        let obsolete = ledger.check_obsolete(&root, &base, &custom, &control)?;
        super::maintenance::check_archives(&root, &base, &custom, obsolete.keys())?;
        plan.commit(&root, &control)?;
        ledger.repair_pending = false;
        ledger.finish(&root, &custom, obsolete, &control)?;
        super::maintenance::check_archives(&root, &base, &custom, std::iter::empty())
    })
    .await
    .map_err(|error| error.to_string())??;
    Ok(lock)
}

async fn download(
    plan: &mut Plan,
    client: reqwest::Client,
    folder: PathBuf,
    control: Arc<Control>,
) -> Result<(), String> {
    let mut jobs: Vec<_> = std::mem::take(&mut plan.jobs).into_values().collect();
    jobs.sort_by_key(|job| (job.placements[0].path.clone(), job.placements[0].offset));
    let mut remaining = BTreeMap::new();
    for job in &jobs {
        for placement in &job.placements {
            *remaining.entry(placement.path.clone()).or_insert(0_usize) += 1;
        }
    }

    let total = plan.commits.iter().map(|commit| commit.entry.size).sum();
    let mut ready = VecDeque::new();
    let mut waiting = BTreeMap::new();
    for commit in std::mem::take(&mut plan.commits) {
        if remaining.contains_key(&commit.staging) {
            waiting.insert(commit.staging.clone(), commit);
        } else {
            ready.push_back(commit);
        }
    }

    let mut downloading = !jobs.is_empty();
    control.start_verification(total, downloading);
    let mut pending = jobs.into_iter();
    let mut downloads = 0;
    let mut verifying = false;
    let mut tasks = JoinSet::new();
    let mut failure = None;
    loop {
        if failure.is_none() {
            failure = control.check().err();
        }

        while downloads < 8 && failure.is_none() {
            let Some(job) = pending.next() else { break };
            let client = client.clone();
            let folder = folder.clone();
            let control = control.clone();
            tasks.spawn(async move {
                run_job(client, folder, job, control)
                    .await
                    .map(Finished::Downloaded)
            });
            downloads += 1;
        }

        if !verifying && failure.is_none() {
            if let Some(mut commit) = ready.pop_front() {
                let control = control.clone();
                tasks.spawn_blocking(move || {
                    commit.verify(&control, total)?;
                    Ok(Finished::Verified(commit))
                });
                verifying = true;
            }
        }

        if downloading && downloads == 0 && failure.is_none() {
            downloading = false;
            control.downloads_finished();
        }

        let Some(result) = tasks.join_next().await else {
            break;
        };
        let result = result
            .map_err(|error| error.to_string())
            .and_then(|result| result);
        match result {
            Ok(Finished::Downloaded(paths)) => {
                downloads -= 1;
                for path in paths {
                    let count = remaining.get_mut(&path).expect("planned chunk placement");
                    *count -= 1;
                    if *count == 0 {
                        ready.push_back(waiting.remove(&path).expect("pending file"));
                    }
                }
            }
            Ok(Finished::Verified(commit)) => {
                verifying = false;
                plan.commits.push(commit);
            }
            Err(error) if failure.is_none() => {
                failure = Some(error);
                control.cancelled.store(true, Ordering::Relaxed);
            }
            Err(_) => {}
        }
    }

    if let Some(error) = failure {
        return Err(error);
    }

    control.check()
}

async fn run_job(
    client: reqwest::Client,
    folder: PathBuf,
    job: Job,
    control: Arc<Control>,
) -> Result<Vec<PathBuf>, String> {
    let object = transfer::fetch(
        &client,
        &job.base_url,
        &job.key,
        &job.chunk,
        &folder,
        control.clone(),
    )
    .await?;
    tokio::task::spawn_blocking(move || {
        let mut finished = Vec::with_capacity(job.placements.len());
        for placement in job.placements {
            control.check()?;
            decode::write_chunk(
                &object,
                &placement.path,
                placement.offset,
                &job.chunk,
                &control,
            )?;
            control.advance(job.chunk.size);
            finished.push(placement.path);
        }

        remove_cached(&object)?;
        Ok(finished)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn remove_cached(path: &Path) -> Result<(), String> {
    cache::regular(path)?;
    std::fs::remove_file(path).map_err(|error| error.to_string())
}
