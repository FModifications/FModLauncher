mod cache;
mod catalog;
mod decode;
mod disk;
mod install;
mod ledger;
mod maintenance;
mod manifest;
mod paths;
mod plan;
mod progress;
mod transfer;
mod transfer_http;
mod validation;

use crate::{game, state::AppState};
use game::installation::{self, Installation};
pub use ledger::DirectoryLock;
pub use progress::DownloadState;
use progress::Progress;
use std::path::Path;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};

pub const EAC_SETUP: &str = "EasyAntiCheat/EasyAntiCheat_EOS_Setup.exe";

#[tauri::command]
pub fn download_status(downloads: State<'_, DownloadState>) -> Result<Progress, String> {
    downloads
        .snapshot
        .lock()
        .map(|value| value.clone())
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn pause_download(downloads: State<'_, DownloadState>) -> Result<(), String> {
    let control = downloads
        .control
        .lock()
        .map_err(|error| error.to_string())?;
    if let Some(control) = control.as_ref() {
        control.cancelled.store(true, Ordering::Relaxed);
        control.phase("verifying", "Pausing after the current file operation...");
    }

    Ok(())
}

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    state: State<'_, AppState>,
    game: State<'_, game::GameState>,
    downloads: State<'_, DownloadState>,
) -> Result<Installation, String> {
    run(app, &state, &game, &downloads, "install").await
}

#[tauri::command]
pub async fn verify_installation(
    app: AppHandle,
    state: State<'_, AppState>,
    game: State<'_, game::GameState>,
    downloads: State<'_, DownloadState>,
) -> Result<Installation, String> {
    run(app, &state, &game, &downloads, "repair").await
}

async fn run(
    app: AppHandle,
    state: &AppState,
    game: &game::GameState,
    downloads: &DownloadState,
    operation: &str,
) -> Result<Installation, String> {
    game::process::ensure_game_closed()?;
    let selected_path = state.get_settings()?.game_path;
    let root = installation::install_root(&selected_path, true)?;
    cache::directory(&root)?;
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    game::begin(game)?;
    let _ = app.emit("game-status", game::status_snapshot(game)?);
    let result = synchronize(&app, state, downloads, &root, operation).await;
    let status = result.as_ref().map(|_| ()).map_err(Clone::clone);
    game::finish_preparation(&app, game, &status);
    let (_lock, _) = result?;
    state.update_settings(|settings| {
        if settings.game_path == selected_path {
            settings.game_path = root.to_string_lossy().into_owned();
        }

        Ok(())
    })?;
    let mut result = installation::inspect(&root.to_string_lossy());
    result.message = "Game files are verified and ready.".into();
    Ok(result)
}

pub async fn update_custom(
    app: &AppHandle,
    state: &AppState,
    downloads: &DownloadState,
    root: &Path,
) -> Result<(DirectoryLock, Option<String>), String> {
    synchronize(app, state, downloads, root, "custom").await
}

async fn synchronize(
    app: &AppHandle,
    state: &AppState,
    downloads: &DownloadState,
    root: &Path,
    operation: &str,
) -> Result<(DirectoryLock, Option<String>), String> {
    let control = downloads.begin(app.clone(), operation)?;
    let result = async {
        let cancelled = async {
            loop {
                if control.check().is_err() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        };
        let (base, custom) = tokio::select! {
            result = catalog::load(&state.backend) => result?,
            _ = cancelled => return Err("Download paused.".into()),
        };
        control.check()?;
        let setup_hash = custom
            .files
            .iter()
            .chain(&base.files)
            .find(|file| file.path.eq_ignore_ascii_case(EAC_SETUP))
            .map(|file| file.sha256.clone());
        let lock = install::sync(
            root.to_path_buf(),
            base,
            custom,
            operation.into(),
            control.clone(),
        )
        .await?;
        Ok((lock, setup_hash))
    }
    .await;
    let status = result.as_ref().map(|_| ()).map_err(Clone::clone);
    downloads.finish(&status);
    result
}
