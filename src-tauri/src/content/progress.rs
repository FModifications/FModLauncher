use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub state: String,
    pub operation: String,
    pub message: String,
    pub completed_bytes: u64,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed_bytes_per_second: u64,
    pub verification: Option<Verification>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    phase: &'static str,
    message: String,
    completed_bytes: u64,
    total_bytes: u64,
}

#[derive(Default)]
struct CheckingFile {
    size: u64,
    checked: u64,
    position: u64,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            state: "idle".into(),
            operation: "install".into(),
            message: String::new(),
            completed_bytes: 0,
            total_bytes: 0,
            downloaded_bytes: 0,
            speed_bytes_per_second: 0,
            verification: None,
        }
    }
}

#[derive(Default)]
pub struct DownloadState {
    pub active: AtomicBool,
    pub control: Mutex<Option<Arc<Control>>>,
    pub snapshot: Arc<Mutex<Progress>>,
}

pub struct Control {
    pub cancelled: AtomicBool,
    downloaded: AtomicU64,
    completed: AtomicU64,
    checking: Mutex<CheckingFile>,
    started: Instant,
    last_emit: Mutex<Instant>,
    snapshot: Arc<Mutex<Progress>>,
    app: AppHandle,
}

impl DownloadState {
    pub fn begin(&self, app: AppHandle, operation: &str) -> Result<Arc<Control>, String> {
        if self.active.swap(true, Ordering::SeqCst) {
            return Err("Another download or file check is already running.".into());
        }

        let control = Arc::new(Control {
            cancelled: AtomicBool::new(false),
            downloaded: AtomicU64::new(0),
            completed: AtomicU64::new(0),
            checking: Mutex::new(CheckingFile::default()),
            started: Instant::now(),
            last_emit: Mutex::new(Instant::now()),
            snapshot: Arc::clone(&self.snapshot),
            app,
        });
        if let Ok(mut snapshot) = self.snapshot.lock() {
            *snapshot = Progress {
                operation: operation.into(),
                ..Progress::default()
            };
        }

        *self.control.lock().map_err(|error| error.to_string())? = Some(Arc::clone(&control));
        control.phase("verifying", "Checking the published build...");
        Ok(control)
    }

    pub fn finish(&self, result: &Result<(), String>) {
        if let Ok(mut slot) = self.control.lock() {
            if let Some(control) = slot.take() {
                match result {
                    Ok(()) => control.phase("complete", "Game files are ready."),
                    Err(message) if message == "Download paused." => {
                        control.phase("paused", message)
                    }
                    Err(message) => control.phase("error", message),
                }
            }
        }

        self.active.store(false, Ordering::SeqCst);
    }
}

impl Control {
    pub fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Relaxed) {
            return Err("Download paused.".into());
        }

        Ok(())
    }

    pub fn received(&self, bytes: u64) {
        self.downloaded.fetch_add(bytes, Ordering::Relaxed);
        self.emit(false);
    }

    pub fn advance(&self, bytes: u64) {
        self.completed.fetch_add(bytes, Ordering::Relaxed);
        self.emit(false);
    }

    pub fn total(&self, bytes: u64) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            snapshot.total_bytes = bytes;
        }

        self.emit(true);
    }

    pub fn start_checking(&self, total_bytes: u64) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            snapshot.state = "verifying".into();
            snapshot.message = "Checking game files...".into();
            snapshot.verification = Some(Verification {
                phase: "checking",
                message: String::new(),
                completed_bytes: 0,
                total_bytes,
            });
        }

        self.emit(true);
    }

    pub fn checking_file(&self, path: &str, size: u64) {
        if let Ok(mut file) = self.checking.lock() {
            *file = CheckingFile {
                size,
                ..CheckingFile::default()
            };
        }

        let message = format!("Checking {path}...");
        self.phase("verifying", &message);
    }

    pub fn checking_pass(&self, message: &str) {
        if let Ok(mut file) = self.checking.lock() {
            file.position = 0;
        }

        self.phase("verifying", message);
    }

    pub fn checked(&self, bytes: u64) {
        let Ok(mut file) = self.checking.lock() else {
            return;
        };
        file.position = file.position.saturating_add(bytes).min(file.size);
        let advance = file.position.saturating_sub(file.checked);
        file.checked = file.checked.max(file.position);
        drop(file);
        self.verified(advance);
    }

    pub fn checked_file(&self) {
        let Ok(mut file) = self.checking.lock() else {
            return;
        };
        let advance = file.size.saturating_sub(file.checked);
        file.checked = file.size;
        drop(file);
        self.verified(advance);
    }

    pub fn start_verification(&self, total_bytes: u64, downloading: bool) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            snapshot.verification = Some(Verification {
                phase: "verifying",
                message: "Waiting for completed files...".into(),
                completed_bytes: 0,
                total_bytes,
            });
        }

        if downloading {
            self.phase("downloading", "Downloading game content...");
        } else {
            self.phase("verifying", "Verifying completed files...");
        }
    }

    pub fn verifying(&self, path: &str, total_bytes: u64) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            let message = format!("Verifying {path}...");
            if snapshot.state != "downloading" {
                snapshot.message = message.clone();
            }

            let verification = snapshot.verification.get_or_insert(Verification {
                phase: "verifying",
                message: String::new(),
                completed_bytes: 0,
                total_bytes,
            });
            verification.message = message;
        }

        self.emit(true);
    }

    pub fn downloads_finished(&self) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            snapshot.state = "verifying".into();
            snapshot.message = snapshot
                .verification
                .as_ref()
                .map(|verification| verification.message.clone())
                .unwrap_or_else(|| "Finishing file verification...".into());
        }

        self.emit(true);
    }

    pub fn verified(&self, bytes: u64) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            if let Some(verification) = &mut snapshot.verification {
                verification.completed_bytes = verification
                    .completed_bytes
                    .saturating_add(bytes)
                    .min(verification.total_bytes);
            }
        }

        self.emit(false);
    }

    pub fn phase(&self, state: &str, message: &str) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            if state == "complete" {
                snapshot.verification = None;
            }

            snapshot.state = state.into();
            snapshot.message = message.into();
        }

        self.emit(true);
    }

    fn emit(&self, force: bool) {
        let Ok(mut last) = self.last_emit.lock() else {
            return;
        };
        if !force && last.elapsed() < Duration::from_millis(200) {
            return;
        }

        *last = Instant::now();
        let Ok(mut snapshot) = self.snapshot.lock() else {
            return;
        };
        snapshot.completed_bytes = self
            .completed
            .load(Ordering::Relaxed)
            .min(snapshot.total_bytes);
        snapshot.downloaded_bytes = self.downloaded.load(Ordering::Relaxed);
        snapshot.speed_bytes_per_second = (snapshot.downloaded_bytes as f64
            / self.started.elapsed().as_secs_f64().max(0.1))
            as u64;
        let _ = self.app.emit("download-progress", &*snapshot);
    }
}
