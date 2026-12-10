use super::client::{self, INVALID_LOGIN, SIGN_IN_CANCELLED};
use super::routes::Endpoint;
use crate::{state::AppState, window};
use reqwest::{Method, Url};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{State, WebviewWindow};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{interval, timeout};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginRequest {
    request_id: String,
    verifier: String,
    state: String,
    login_url: String,
    registration_url: String,
}

struct Callback {
    code: String,
    state: String,
}

#[tauri::command]
pub async fn login_browser(
    intent: String,
    state: State<'_, AppState>,
    window: WebviewWindow,
) -> Result<Value, String> {
    if !matches!(intent.as_str(), "login" | "register") {
        return Err("Unknown sign-in action.".into());
    }

    let generation = state.login_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|_| "Could not open the local sign-in callback.")?;
    let port = listener
        .local_addr()
        .map_err(|_| "Could not read the local sign-in address.")?
        .port();
    let body = json!({"port": port});
    let response = state
        .backend
        .post(Endpoint::Login.path(), Some(&body), false)
        .await?;
    let login: LoginRequest = serde_json::from_value(response).map_err(|_| INVALID_LOGIN)?;
    let completion = complete_login(&listener, &login, &intent, &state, generation);
    let result = tokio::select! {
        result = timeout(Duration::from_secs(600), completion) => {
            result.unwrap_or_else(|_| Err("Sign-in timed out. Please try again.".into()))
        }
        _ = wait_cancelled(&state, generation) => Err(SIGN_IN_CANCELLED.into()),
    };
    let result = match result {
        Ok(token) => state
            .backend
            .accept_session(token, &state.login_generation, generation)
            .await
            .map(|account| json!({"account": account})),
        Err(error) => Err(error),
    };

    if result.is_ok() {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    } else {
        let body = json!({"requestId": login.request_id, "verifier": login.verifier});
        let cleanup =
            state
                .backend
                .request(Method::DELETE, Endpoint::Login.path(), Some(&body), false);
        let _ = timeout(Duration::from_secs(3), cleanup).await;
    }

    result
}

async fn complete_login(
    listener: &TcpListener,
    login: &LoginRequest,
    intent: &str,
    state: &AppState,
    generation: u64,
) -> Result<String, String> {
    if ![&login.request_id, &login.verifier, &login.state]
        .into_iter()
        .all(|value| valid_secret(value))
    {
        return Err(INVALID_LOGIN.into());
    }

    let website = if intent == "register" {
        &login.registration_url
    } else {
        &login.login_url
    };
    let url = website_url(website)?;

    if state.login_generation.load(Ordering::SeqCst) != generation {
        return Err(SIGN_IN_CANCELLED.into());
    }

    window::open_url(url.as_str())?;
    loop {
        let (mut stream, peer) = listener
            .accept()
            .await
            .map_err(|_| "The sign-in callback was interrupted.")?;

        if !peer.ip().is_loopback() {
            continue;
        }

        let request = timeout(Duration::from_secs(2), read_callback(&mut stream)).await;
        let Ok(Some(callback)) = request else {
            continue;
        };

        if callback.state != login.state || !valid_secret(&callback.code) {
            let _ = timeout(
                Duration::from_secs(2),
                respond(&mut stream, "Finish signing in on the FMod website."),
            )
            .await;
            continue;
        }

        let result = exchange_code(&callback.code, login, state, generation).await;
        let message = if matches!(&result, Ok(Some(_))) {
            "Sign-in approved. You can close this tab and return to FMod Launcher."
        } else {
            "This sign-in could not be completed. Return to the FMod website and try again."
        };
        let _ = timeout(Duration::from_secs(2), respond(&mut stream, message)).await;

        if let Some(token) = result? {
            return Ok(token);
        }
    }
}

async fn wait_cancelled(state: &AppState, generation: u64) {
    let mut cancellation = interval(Duration::from_millis(200));

    while state.login_generation.load(Ordering::SeqCst) == generation {
        cancellation.tick().await;
    }
}

async fn exchange_code(
    code: &str,
    login: &LoginRequest,
    state: &AppState,
    generation: u64,
) -> Result<Option<String>, String> {
    if state.login_generation.load(Ordering::SeqCst) != generation {
        return Err(SIGN_IN_CANCELLED.into());
    }

    let body = json!({"requestId": login.request_id, "verifier": login.verifier, "code": code});
    let response = state
        .backend
        .client
        .post(state.backend.url(Endpoint::LoginExchange.path())?)
        .json(&body)
        .send()
        .await
        .map_err(client::network_error)?;

    if response.status() == reqwest::StatusCode::BAD_REQUEST {
        return Ok(None);
    }

    let response = client::decode(response).await?;
    let token = response
        .get("token")
        .and_then(Value::as_str)
        .ok_or(INVALID_LOGIN)?;
    Ok(Some(token.to_string()))
}

fn website_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|_| "The sign-in website is not configured correctly.")?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    let secure =
        url.scheme() == "https" || (cfg!(debug_assertions) && url.scheme() == "http" && loopback);

    if !secure || url.host_str().is_none() || !url.username().is_empty() || url.password().is_some()
    {
        return Err("Sign-in requires a secure FMod website.".into());
    }

    Ok(url)
}

fn valid_secret(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 512
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

async fn read_callback(stream: &mut TcpStream) -> Option<Callback> {
    let mut bytes = Vec::with_capacity(2048);
    let mut buffer = [0u8; 1024];

    while bytes.len() < 4096 {
        let count = stream.read(&mut buffer).await.ok()?;

        if count == 0 {
            break;
        }

        bytes.extend_from_slice(&buffer[..count]);

        if bytes.windows(2).any(|pair| pair == b"\r\n") {
            break;
        }
    }

    let request = std::str::from_utf8(&bytes).ok()?;
    let (line, _) = request.split_once("\r\n")?;
    let mut parts = line.split_whitespace();

    if parts.next() != Some("GET") {
        return None;
    }

    let path = parts.next()?;
    let version = parts.next();

    if !path.starts_with("/callback?")
        || !matches!(version, Some("HTTP/1.0" | "HTTP/1.1"))
        || parts.next().is_some()
    {
        return None;
    }

    let url = Url::parse(&format!("http://127.0.0.1{path}")).ok()?;

    if url.path() != "/callback" || url.fragment().is_some() {
        return None;
    }

    let mut code = None;
    let mut state = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" if code.is_none() => code = Some(value.into_owned()),
            "state" if state.is_none() => state = Some(value.into_owned()),
            _ => return None,
        }
    }

    Some(Callback {
        code: code?,
        state: state?,
    })
}

async fn respond(stream: &mut TcpStream, message: &str) -> Result<(), std::io::Error> {
    let body = format!(
        concat!(
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\">",
            "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">",
            "<title>FMod Launcher</title><body style=\"background:#111827;color:#e2e8f0;",
            "font:16px system-ui;padding:12vh 8vw\"><h1>FMod Launcher</h1><p>{}</p></body></html>"
        ),
        message
    );
    let headers = concat!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n",
        "Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n",
        "Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n",
        "X-Content-Type-Options: nosniff\r\nConnection: close\r\n"
    );
    let response = format!("{headers}Content-Length: {}\r\n\r\n{body}", body.len());
    stream.write_all(response.as_bytes()).await
}
