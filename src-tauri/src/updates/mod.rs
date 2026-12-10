mod download;

use crate::auth::{client::bounded_bytes, routes::Endpoint};
use crate::state::AppState;
use serde::Serialize;
use serde_json::json;
use std::time::Duration;
use tauri::async_runtime::{self, JoinHandle};
use tauri::{AppHandle, Emitter, Manager, State, Url};
use tauri_plugin_updater::{RemoteRelease, Update, UpdaterExt};
use tokio::{
    sync::Mutex,
    time::{timeout_at, Instant},
};

fn updater_url() -> Result<Url, String> {
    let feed = option_env!("FMOD_UPDATER_FEED")
        .filter(|url| !url.is_empty())
        .unwrap_or(
            "https://github.com/FModifications/FModLauncher/releases/latest/download/latest.json",
        );
    let url = Url::parse(feed).map_err(|_| "Invalid update feed URL.")?;
    if url.scheme() != "https" {
        return Err("The update feed must use HTTPS.".into());
    }

    Ok(url)
}

fn backend_feed(state: &AppState) -> Result<Url, String> {
    let target = if cfg!(target_os = "macos") {
        "darwin"
    } else {
        std::env::consts::OS
    };
    let path = format!(
        "{}/{}/{}/{}?platforms=all",
        Endpoint::Updates.path(),
        target,
        std::env::consts::ARCH,
        env!("CARGO_PKG_VERSION")
    );
    let Some(base) = option_env!("FMOD_UPDATER_URL").filter(|base| !base.trim().is_empty()) else {
        return state.backend.url(&path);
    };

    let base = Url::parse(base.trim()).map_err(|_| "FMOD_UPDATER_URL is invalid.")?;
    if base.scheme() != "https" {
        return Err("FMOD_UPDATER_URL must use HTTPS.".into());
    }

    base.join(&path).map_err(|error| error.to_string())
}

#[derive(Default)]
pub struct UpdateState {
    pending: Mutex<Option<Update>>,
    operation: Mutex<()>,
    startup_check: Mutex<Option<JoinHandle<Result<UpdateStatus, String>>>>,
}

#[derive(Clone, Serialize)]
pub struct UpdateStatus {
    pub status: String,
    pub version: Option<String>,
    pub message: String,
}

pub async fn check_at_startup(
    app: &AppHandle,
    updates: &UpdateState,
    deadline: Instant,
) -> Result<UpdateStatus, String> {
    let app = app.clone();
    let mut task = async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let updates = app.state::<UpdateState>();
        check(&app, &state, &updates).await
    });

    match timeout_at(deadline, &mut task).await {
        Ok(result) => result.map_err(|error| error.to_string())?,
        Err(_) => {
            *updates.startup_check.lock().await = Some(task);
            Ok(UpdateStatus {
                status: "deferred".into(),
                version: None,
                message: "Still checking for launcher updates…".into(),
            })
        }
    }
}

async fn check(
    app: &AppHandle,
    state: &AppState,
    updates: &UpdateState,
) -> Result<UpdateStatus, String> {
    let _operation = updates.operation.lock().await;
    *updates.pending.lock().await = None;
    let endpoint = updater_url()?;
    match check_endpoint(app, state, updates, endpoint).await {
        Ok(status) => Ok(status),
        Err(_) => {
            let fallback = backend_feed(state)?;
            check_endpoint(app, state, updates, fallback).await
        }
    }
}

async fn check_endpoint(
    app: &AppHandle,
    state: &AppState,
    updates: &UpdateState,
    endpoint: Url,
) -> Result<UpdateStatus, String> {
    let public_key = option_env!("FMOD_UPDATER_PUBLIC_KEY").filter(|key| !key.trim().is_empty());

    let Some(public_key) = public_key else {
        let response = state
            .backend
            .client
            .get(endpoint)
            .send()
            .await
            .map_err(|_| "Could not check for launcher updates. Please try again later.")?;
        let version = if response.status() == reqwest::StatusCode::NO_CONTENT {
            None
        } else {
            let response = response
                .error_for_status()
                .map_err(|_| "Could not fetch the latest release.")?;
            let bytes = bounded_bytes(response, 8 << 20).await?;
            let release: RemoteRelease =
                serde_json::from_slice(&bytes).map_err(|_| "Invalid launcher release metadata.")?;
            Some(release.version.to_string())
        };

        let message = match &version {
            Some(version) => {
                format!("Latest release: {version}. Automatic updates are disabled for this build.")
            }
            None => "No newer release was reported. Automatic updates are disabled for this build."
                .into(),
        };
        return Ok(UpdateStatus {
            status: "unconfigured".into(),
            version,
            message,
        });
    };

    let updater = app
        .updater_builder()
        .pubkey(public_key)
        .endpoints(vec![endpoint])
        .map_err(|error| error.to_string())?
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|error| error.to_string())?;
    let update = updater
        .check()
        .await
        .map_err(|_| "Could not check for launcher updates. Please try again later.")?;

    if let Some(update) = update {
        let status = UpdateStatus {
            status: "available".into(),
            version: Some(update.version.clone()),
            message: "A launcher update is ready to install.".into(),
        };
        *updates.pending.lock().await = Some(update);
        return Ok(status);
    }

    Ok(UpdateStatus {
        status: "current".into(),
        version: None,
        message: "The launcher is up to date.".into(),
    })
}

#[tauri::command]
pub async fn check_updates(
    app: AppHandle,
    state: State<'_, AppState>,
    updates: State<'_, UpdateState>,
) -> Result<UpdateStatus, String> {
    {
        let mut startup_check = updates.startup_check.lock().await;
        if let Some(task) = startup_check.as_mut() {
            let result = task.await;
            *startup_check = None;
            return result.map_err(|error| error.to_string())?;
        }
    }

    check(&app, &state, &updates).await
}

pub async fn install(
    app: &AppHandle,
    updates: &UpdateState,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    let _operation = updates.operation.lock().await;
    let mut update = updates
        .pending
        .lock()
        .await
        .clone()
        .ok_or("Check for launcher updates first.")?;
    crate::game::set_updating(app, true)?;
    let state = app.state::<AppState>();
    let installed = download::verified(&mut update, &state, &mut on_progress)
        .await
        .and_then(|bytes| update.install(bytes).map_err(|error| error.to_string()));
    if installed.is_err() {
        crate::game::set_updating(app, false)?;
        return Err("The launcher update could not be installed. Please try again.".into());
    }

    app.restart();
}

#[tauri::command]
pub async fn install_update(app: AppHandle, updates: State<'_, UpdateState>) -> Result<(), String> {
    install(&app, &updates, |received, total| {
        let _ = app.emit(
            "update-progress",
            json!({"received": received, "total": total}),
        );
    })
    .await
}
