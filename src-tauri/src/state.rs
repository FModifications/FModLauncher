use crate::auth::{client::Backend, storage};
use crate::startup::StartupState;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;

const SETTINGS_UNAVAILABLE: &str = "Settings are unavailable.";

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub game_path: String,
    pub minimize_on_launch: bool,
    pub reduced_motion: Option<bool>,
}

pub struct AppState {
    pub backend: Backend,
    pub recovery_notice: Option<String>,
    pub settings: Mutex<Settings>,
    settings_file: PathBuf,
    pub login_generation: AtomicU64,
    pub startup: StartupState,
}

pub fn lock_instance(directory: &Path) -> io::Result<Option<File>> {
    std::fs::create_dir_all(directory)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("launcher.lock"))?;

    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn load_settings(path: &Path) -> io::Result<(Settings, Option<String>)> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok((Settings::default(), None))
        }
        Err(error) => return Err(error),
    };

    if let Ok(settings) = serde_json::from_slice(&bytes) {
        return Ok((settings, None));
    }

    let mut index = 1u64;
    loop {
        let backup = path.with_extension(format!("invalid-{index}.json"));
        if backup.try_exists()? {
            index += 1;
            continue;
        }

        std::fs::rename(path, &backup)?;
        let message = format!(
            "Settings were reset. Your unreadable settings were saved at {}.",
            backup.display()
        );
        return Ok((Settings::default(), Some(message)));
    }
}

impl AppState {
    pub fn new(data_dir: PathBuf, app: tauri::AppHandle) -> Result<Self, String> {
        let settings_file = data_dir.join("settings.json");
        let (settings, recovery_notice) =
            load_settings(&settings_file).map_err(|error| error.to_string())?;
        let backend = Backend::new(data_dir.join("session.dat"), app)?;

        Ok(Self {
            backend,
            recovery_notice,
            settings: Mutex::new(settings),
            settings_file,
            login_generation: AtomicU64::new(0),
            startup: StartupState::default(),
        })
    }

    pub fn get_settings(&self) -> Result<Settings, String> {
        self.settings
            .lock()
            .map(|settings| settings.clone())
            .map_err(|_| SETTINGS_UNAVAILABLE.to_string())
    }

    pub fn update_settings(
        &self,
        update: impl FnOnce(&mut Settings) -> Result<(), String>,
    ) -> Result<Settings, String> {
        let mut current = self.settings.lock().map_err(|_| SETTINGS_UNAVAILABLE)?;
        let mut settings = current.clone();
        update(&mut settings)?;

        if settings == *current {
            return Ok(settings);
        }

        if settings.game_path != current.game_path && settings.game_path.len() > 4096 {
            return Err("The game folder path is too long.".into());
        }

        let bytes = serde_json::to_vec_pretty(&settings).map_err(|error| error.to_string())?;
        storage::write_private(&self.settings_file, &bytes)?;
        *current = settings.clone();
        Ok(settings)
    }
}

#[tauri::command]
pub fn get_settings(state: tauri::State<'_, AppState>) -> Result<Settings, String> {
    state.get_settings()
}

#[tauri::command]
pub fn save_settings(
    changes: Map<String, Value>,
    state: tauri::State<'_, AppState>,
) -> Result<Settings, String> {
    state.update_settings(|settings| {
        let mut saved = serde_json::to_value(&*settings).map_err(|error| error.to_string())?;
        saved
            .as_object_mut()
            .ok_or(SETTINGS_UNAVAILABLE)?
            .extend(changes);

        *settings = serde_json::from_value(saved).map_err(|error| error.to_string())?;
        Ok(())
    })
}
