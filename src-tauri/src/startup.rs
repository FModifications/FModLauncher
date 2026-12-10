use crate::auth::client::SESSION_EXPIRED;
use crate::auth::routes::Endpoint;
use crate::state::AppState;
use crate::updates::{self, UpdateState, UpdateStatus};
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{async_runtime, AppHandle, Emitter, Manager, State, WebviewWindow};
use tokio::{
    sync::{watch, Mutex},
    time::{timeout_at, Instant},
};

const SPLASH_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone)]
enum StartupStatus {
    Working(String),
    Complete(Value),
}

#[derive(Clone)]
struct StartupTask {
    deadline: Instant,
    status: watch::Receiver<StartupStatus>,
}

#[derive(Default)]
pub struct StartupState(Mutex<Option<StartupTask>>);

#[tauri::command]
pub async fn startup(
    app: AppHandle,
    state: State<'_, AppState>,
    window: WebviewWindow,
) -> Result<Value, String> {
    if cfg!(target_os = "macos") && !macos_development_test() {
        return Ok(json!({"platform": "macos", "unsupported": true}));
    }

    let task = {
        let mut task = state.startup.0.lock().await;
        task.get_or_insert_with(|| {
            let deadline = Instant::now() + SPLASH_TIMEOUT;
            let (sender, status) =
                watch::channel(StartupStatus::Working("Connecting to FMod…".into()));
            async_runtime::spawn(async move {
                let result = run(&app, &sender, deadline).await;
                sender.send_replace(StartupStatus::Complete(result));
            });
            StartupTask { deadline, status }
        })
        .clone()
    };

    let waiting = wait_for_startup(&window, task.status);
    let mut snapshot = if window.label() == "splash" {
        match timeout_at(task.deadline, waiting).await {
            Ok(result) => result?,
            Err(_) => return Ok(json!({"starting": true})),
        }
    } else {
        waiting.await?
    };

    snapshot["recoveryNotice"] = json!(state.recovery_notice);
    snapshot["account"] = json!(state.backend.account());
    snapshot["settings"] = json!(state.get_settings()?);
    Ok(snapshot)
}

async fn wait_for_startup(
    window: &WebviewWindow,
    mut status: watch::Receiver<StartupStatus>,
) -> Result<Value, String> {
    loop {
        let current = status.borrow_and_update().clone();
        match current {
            StartupStatus::Working(message) => {
                let _ = window.emit_to(
                    window.label(),
                    "startup-progress",
                    json!({"message": message}),
                );
            }
            StartupStatus::Complete(snapshot) => return Ok(snapshot),
        }

        status
            .changed()
            .await
            .map_err(|_| "Launcher startup stopped.")?;
    }
}

async fn run(app: &AppHandle, progress: &watch::Sender<StartupStatus>, deadline: Instant) -> Value {
    let state = app.state::<AppState>();
    let updates = app.state::<UpdateState>();
    let connection = async {
        if state.backend.account().is_some() {
            state
                .backend
                .get(Endpoint::Account.path(), true)
                .await
                .map(|_| ())
        } else {
            crate::auth::read_status(&state.backend).await.map(|_| ())
        }
    };
    progress.send_replace(StartupStatus::Working("Checking launcher updates…".into()));
    let (connection, update) = tokio::join!(
        timeout_at(deadline, connection),
        updates::check_at_startup(app, &updates, deadline)
    );
    let online = matches!(connection, Ok(Ok(())));
    let warning = match connection {
        Ok(Err(error)) if error == SESSION_EXPIRED => {
            Some("Your saved session expired. Sign in to continue.".into())
        }
        Ok(Err(error)) => Some(error),
        _ => None,
    };
    let mut update = update.unwrap_or_else(|message| UpdateStatus {
        status: "error".into(),
        version: None,
        message,
    });
    if update.status == "available" && Instant::now() < deadline {
        progress.send_replace(StartupStatus::Working("Updating the launcher…".into()));
        let installed = updates::install(app, &updates, |received, total| {
            if let Some(total) = total.filter(|total| *total > 0) {
                let percent = (received.min(total) * 100 / total) as u8;
                progress.send_replace(StartupStatus::Working(format!(
                    "Updating the launcher… {percent}%"
                )));
            }
        })
        .await;

        if let Err(message) = installed {
            update.message = message;
        }
    }
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "platform": std::env::consts::OS,
        "unsupported": false,
        "backendOnline": online,
        "update": update,
        "warning": warning,
    })
}

fn macos_development_test() -> bool {
    cfg!(debug_assertions)
        && std::env::var("MACOS_DEVELOPMENT_TEST")
            .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"))
}
