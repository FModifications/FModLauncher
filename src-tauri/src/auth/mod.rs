pub mod browser;
pub mod client;
pub mod routes;
pub mod storage;

use crate::state::AppState;
use reqwest::Method;
use routes::Endpoint;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::Ordering;
use tauri::State;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginStatus {
    pub enabled: bool,
}

pub async fn read_status(backend: &client::Backend) -> Result<LoginStatus, String> {
    let response = backend.get(Endpoint::Status.path(), false).await?;
    serde_json::from_value(response)
        .map_err(|_| "The server returned an invalid launcher status.".into())
}

#[tauri::command]
pub async fn get_status(state: State<'_, AppState>) -> Result<LoginStatus, String> {
    read_status(&state.backend).await
}

#[tauri::command]
pub fn logout(state: State<'_, AppState>) -> Result<(), String> {
    state.login_generation.fetch_add(1, Ordering::SeqCst);
    state.backend.clear_session()
}

#[tauri::command]
pub fn cancel_login(state: State<'_, AppState>) {
    state.login_generation.fetch_add(1, Ordering::SeqCst);
}

#[tauri::command]
pub async fn get_account(state: State<'_, AppState>) -> Result<Value, String> {
    state.backend.get(Endpoint::Account.path(), true).await
}

#[tauri::command]
pub async fn get_shop(state: State<'_, AppState>) -> Result<Value, String> {
    state.backend.get(Endpoint::Shop.path(), true).await
}

#[tauri::command]
pub async fn get_store(state: State<'_, AppState>) -> Result<Value, String> {
    state.backend.get(Endpoint::Store.path(), true).await
}

#[tauri::command]
pub async fn start_checkout(offer: String, state: State<'_, AppState>) -> Result<Value, String> {
    if offer.is_empty() || offer.len() > 64 {
        return Err("Choose an offer.".into());
    }

    let body = serde_json::json!({ "offer": offer });
    state
        .backend
        .post(Endpoint::StoreCheckout.path(), Some(&body), true)
        .await
}

#[tauri::command]
pub async fn get_checkout(session: String, state: State<'_, AppState>) -> Result<Value, String> {
    let url = checkout_url(Endpoint::StoreCheckout.path(), &session, &state)?;
    let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
    state.backend.get(&path, true).await
}

// The browser only ever opens the backend's own checkout redirect, never an address the page chose.
#[tauri::command]
pub fn open_checkout(session: String, state: State<'_, AppState>) -> Result<(), String> {
    let url = checkout_url(Endpoint::PurchaseExternal.path(), &session, &state)?;
    crate::window::open_url(url.as_str())
}

fn checkout_url(prefix: &str, session: &str, state: &AppState) -> Result<reqwest::Url, String> {
    let valid = session.starts_with("cs_")
        && session.len() <= 255
        && session
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if !valid {
        return Err("Invalid checkout.".into());
    }

    let mut url = state.backend.url(prefix)?;
    url.query_pairs_mut().append_pair("session", session);
    Ok(url)
}

#[tauri::command]
pub async fn get_quests(state: State<'_, AppState>) -> Result<Value, String> {
    state.backend.get(Endpoint::Quests.path(), true).await
}

#[tauri::command]
pub async fn get_leaderboard(
    period: String,
    sort: String,
    state: State<'_, AppState>,
) -> Result<Value, String> {
    let mut url = state.backend.url(Endpoint::Leaderboard.path())?;
    url.query_pairs_mut()
        .append_pair("period", &period)
        .append_pair("sort", &sort);
    let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
    let entries = state.backend.get(&path, true).await?;
    if !entries.is_array() {
        return Err("The server returned an invalid leaderboard.".into());
    }

    Ok(entries)
}

#[tauri::command]
pub async fn get_arena_leaderboard(state: State<'_, AppState>) -> Result<Value, String> {
    state
        .backend
        .get(Endpoint::ArenaLeaderboard.path(), true)
        .await
}

#[tauri::command]
pub async fn get_friends(state: State<'_, AppState>) -> Result<Value, String> {
    state.backend.get(Endpoint::Friends.path(), true).await
}

#[tauri::command]
pub async fn update_friend(
    name: String,
    action: String,
    state: State<'_, AppState>,
) -> Result<Value, String> {
    let method = match action.as_str() {
        "add" => Method::POST,
        "remove" => Method::DELETE,
        _ => return Err("Unknown friend action.".into()),
    };
    let path = name_path(Endpoint::Friends.path(), &name, &state)?;
    state.backend.request(method, &path, None, true).await
}

#[tauri::command]
pub async fn send_presence(state: State<'_, AppState>) -> Result<Value, String> {
    state
        .backend
        .post(Endpoint::Presence.path(), None, true)
        .await
}

#[tauri::command]
pub async fn get_news(state: State<'_, AppState>) -> Result<Value, String> {
    state.backend.get(Endpoint::News.path(), false).await
}

#[tauri::command]
pub async fn get_servers(state: State<'_, AppState>) -> Result<Value, String> {
    let servers = state.backend.get(Endpoint::Servers.path(), false).await?;
    if !servers.is_array() {
        return Err("The server returned an invalid server list.".into());
    }

    Ok(servers)
}

fn name_path(prefix: &str, name: &str, state: &AppState) -> Result<String, String> {
    if name.is_empty() || name.len() > 128 {
        return Err("Enter a valid player name.".into());
    }

    let mut url = state.backend.url(prefix)?;
    url.path_segments_mut()
        .map_err(|_| "Invalid backend address.")?
        .pop_if_empty()
        .push(name);
    Ok(url.path().to_string())
}
