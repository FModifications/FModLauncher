#[cfg(windows)]
mod anticheat;
pub(crate) mod installation;
pub(crate) mod integrity;
pub(crate) mod process;
#[cfg(windows)]
mod windows;

use crate::auth::routes::Endpoint;
use crate::state::AppState;
use installation::Installation;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub struct GameState {
    inner: Mutex<GameSession>,
}

#[derive(Default)]
struct GameSession {
    process: Option<process::ProcessGroup>,
    installation_lock: Option<crate::content::DirectoryLock>,
    preparing: bool,
    updating_launcher: bool,
    message: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStatus {
    state: &'static str,
    pid: Option<u32>,
    message: String,
}

#[derive(Deserialize)]
struct Exchange {
    account: String,
    code: String,
}

impl GameSession {
    fn status(&self) -> GameStatus {
        let state = if self.updating_launcher {
            "updating"
        } else if self.preparing {
            "preparing"
        } else if self.process.is_some() {
            "running"
        } else {
            "idle"
        };

        GameStatus {
            state,
            pid: self.process.as_ref().map(|process| process.game.id()),
            message: self.message.clone(),
        }
    }
}

pub fn log(app: &AppHandle, message: &str) {
    let _ = app.emit("game-log", message);
}

pub(crate) fn begin(state: &GameState) -> Result<(), String> {
    let mut session = state.inner.lock().map_err(|error| error.to_string())?;

    if session.updating_launcher {
        return Err("Wait for the launcher update to finish.".into());
    }

    if session.process.is_some() || session.preparing {
        return Err("The game is already running or its files are being checked.".into());
    }

    session.preparing = true;
    session.message = "Checking game files...".into();
    Ok(())
}

pub(crate) fn set_updating(app: &AppHandle, updating: bool) -> Result<(), String> {
    let game = app.state::<GameState>();
    let mut session = game.inner.lock().map_err(|error| error.to_string())?;
    if updating && (session.preparing || session.process.is_some()) {
        return Err(
            "Close the game and finish or pause file operations before updating the launcher."
                .into(),
        );
    }

    session.updating_launcher = updating;
    let _ = app.emit("game-status", session.status());
    Ok(())
}

fn finish(
    app: &AppHandle,
    game: &GameState,
    result: Result<(process::ProcessGroup, crate::content::DirectoryLock), String>,
) -> Result<GameStatus, String> {
    let mut session = game.inner.lock().map_err(|error| error.to_string())?;
    session.preparing = false;

    match result {
        Ok((process, lock)) => {
            session.process = Some(process);
            session.installation_lock = Some(lock);
            session.message = "Fortnite is running.".into();
        }
        Err(error) => {
            session.message = error.clone();
            let _ = app.emit("game-status", session.status());
            return Err(error);
        }
    }

    let status = session.status();
    let _ = app.emit("game-status", &status);
    Ok(status)
}

#[tauri::command]
pub async fn choose_game_folder(app: AppHandle) -> Result<Option<String>, String> {
    let folder = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Select Fortnite 8.51")
            .blocking_pick_folder()
    })
    .await
    .map_err(|error| error.to_string())?;

    folder
        .map(|path| {
            path.into_path()
                .map(|path| path.to_string_lossy().into_owned())
                .map_err(|error| error.to_string())
        })
        .transpose()
}

#[tauri::command]
pub fn validate_installation(path: String) -> Installation {
    installation::inspect(&path)
}

#[tauri::command]
pub fn game_status(game: State<'_, GameState>) -> Result<GameStatus, String> {
    status_snapshot(&game)
}

#[tauri::command]
pub async fn launch_game(
    app: AppHandle,
    state: State<'_, AppState>,
    game: State<'_, GameState>,
    downloads: State<'_, crate::content::DownloadState>,
) -> Result<GameStatus, String> {
    process::supported()?;
    process::ensure_game_closed()?;
    let settings = state
        .settings
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let root = installation::install_root(&settings.game_path, false)?;
    begin(&game)?;
    let status = status_snapshot(&game)?;
    let _ = app.emit("game-status", status);
    let result = async {
        let (lock, setup_hash) =
            crate::content::update_custom(&app, &state, &downloads, &root).await?;
        let check_folder = root.clone();
        tokio::task::spawn_blocking(move || {
            installation::check_stock(&check_folder)?;
            #[cfg(windows)]
            anticheat::ensure_installed(&check_folder, setup_hash.as_deref())?;
            #[cfg(not(windows))]
            let _ = setup_hash;
            Ok::<_, String>(())
        })
        .await
        .map_err(|error| error.to_string())??;

        log(&app, "Signing in to Fortnite...");
        let exchange = state
            .backend
            .post(Endpoint::Exchange.path(), None, true)
            .await?;
        let exchange: Exchange = serde_json::from_value(exchange)
            .map_err(|_| "The server returned an invalid game sign-in.")?;
        let process = tokio::task::spawn_blocking(move || {
            process::start(&root, &exchange.account, &exchange.code)
        })
        .await
        .map_err(|error| error.to_string())??;
        Ok((process, lock))
    }
    .await;
    let status = finish(&app, &game, result)?;

    if settings.minimize_on_launch {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.minimize();
        }
    }

    watch(app);
    Ok(status)
}

#[tauri::command]
pub fn stop_game(app: AppHandle, game: State<'_, GameState>) -> Result<GameStatus, String> {
    let mut session = game.inner.lock().map_err(|error| error.to_string())?;

    if session.preparing {
        return Err("Wait for the file check to finish.".into());
    }

    session.process.take();
    session.installation_lock.take();
    session.message = "Fortnite has stopped.".into();
    let status = session.status();
    let _ = app.emit("game-status", &status);
    Ok(status)
}

fn watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let game = app.state::<GameState>();
            let Ok(mut session) = game.inner.lock() else {
                return;
            };
            let Some(process) = session.process.as_mut() else {
                return;
            };

            match process.game.try_wait() {
                Ok(None) => continue,
                Ok(Some(_)) => session.message = "Fortnite has closed.".into(),
                Err(error) => session.message = format!("Could not monitor Fortnite: {error}"),
            }

            session.process.take();
            session.installation_lock.take();
            let _ = app.emit("game-status", session.status());
            return;
        }
    });
}

pub fn cleanup(game: &GameState) {
    if let Ok(mut session) = game.inner.lock() {
        session.process.take();
        session.installation_lock.take();
    }
}

pub(crate) fn status_snapshot(game: &GameState) -> Result<GameStatus, String> {
    game.inner
        .lock()
        .map(|session| session.status())
        .map_err(|error| error.to_string())
}

pub(crate) fn finish_preparation(app: &AppHandle, game: &GameState, result: &Result<(), String>) {
    if let Ok(mut session) = game.inner.lock() {
        session.preparing = false;
        session.message = match result {
            Ok(()) => "Game files are ready.".into(),
            Err(error) => error.clone(),
        };
        let _ = app.emit("game-status", session.status());
    }
}
