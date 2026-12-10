use super::backend_feed;
use crate::state::AppState;
use std::time::Duration;
use tauri_plugin_updater::{Error, Update};

async fn from_url(
    update: &Update,
    on_progress: &mut impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, Error> {
    let mut received = 0;
    update
        .download(
            |length, total| {
                received += length as u64;
                on_progress(received, total);
            },
            || {},
        )
        .await
}

pub(super) async fn verified(
    update: &mut Update,
    state: &AppState,
    on_progress: &mut impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, String> {
    update.timeout = Some(Duration::from_secs(120));
    match from_url(update, on_progress).await {
        Ok(bytes) => Ok(bytes),
        Err(Error::Network(_) | Error::Reqwest(_)) => {
            let filename = update
                .download_url
                .path_segments()
                .and_then(|mut segments| segments.next_back())
                .ok_or("Missing launcher installer filename.")?;
            if filename.is_empty()
                || !filename
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b".-+_".contains(&byte))
            {
                return Err("Invalid launcher installer filename.".into());
            }

            let backend = backend_feed(state)?;
            let path = format!("/fn/static/launcher/tauri/{filename}");
            let mirror = backend.join(&path).map_err(|error| error.to_string())?;
            if mirror == update.download_url {
                return Err("The launcher installer is unavailable.".into());
            }

            update.download_url = mirror;
            on_progress(0, None);
            from_url(update, on_progress)
                .await
                .map_err(|error| error.to_string())
        }
        Err(error) => Err(error.to_string()),
    }
}
