use super::routes::Endpoint;
use super::storage;
use reqwest::{header::AUTHORIZATION, Client, Method, Response, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::Emitter;

pub const SIGN_IN_CANCELLED: &str = "Sign-in cancelled.";
pub const INVALID_LOGIN: &str = "The server returned an invalid login.";
pub const SESSION_EXPIRED: &str = "Your session has expired. Please sign in again.";

#[derive(Clone, Deserialize, Serialize)]
struct Session {
    account: String,
    token: String,
}

pub struct Backend {
    pub client: Client,
    base_url: &'static str,
    session_file: PathBuf,
    session: Mutex<Option<Session>>,
    app: tauri::AppHandle,
}

impl Backend {
    pub fn new(session_file: PathBuf, app: tauri::AppHandle) -> Result<Self, String> {
        let base_url = option_env!("FMOD_BACKEND_URL")
            .unwrap_or("https://api.fmod.online")
            .trim_end_matches('/');
        let url = Url::parse(base_url).map_err(|_| "FMOD_BACKEND_URL is invalid.")?;
        let loopback = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        if url.scheme() != "https"
            && !(cfg!(debug_assertions) && url.scheme() == "http" && loopback)
        {
            #[cfg(debug_assertions)]
            let message = "FMOD_BACKEND_URL must use HTTPS, except for a local development server.";
            #[cfg(not(debug_assertions))]
            let message = "FMOD_BACKEND_URL must use HTTPS.";
            return Err(message.into());
        }

        let client = Client::builder()
            .https_only(!cfg!(debug_assertions))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("FModLauncher/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| error.to_string())?;
        let session = std::fs::read(&session_file)
            .ok()
            .and_then(|bytes| storage::unprotect(&bytes).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());

        Ok(Self {
            client,
            base_url,
            session_file,
            session: Mutex::new(session),
            app,
        })
    }

    pub fn url(&self, path: &str) -> Result<Url, String> {
        let base = Url::parse(&format!("{}/", self.base_url)).map_err(|error| error.to_string())?;
        base.join(path).map_err(|error| error.to_string())
    }

    pub fn account(&self) -> Option<String> {
        self.session
            .lock()
            .ok()?
            .as_ref()
            .map(|session| session.account.clone())
    }

    pub fn clear_session(&self) -> Result<(), String> {
        let mut session = self
            .session
            .lock()
            .map_err(|_| "The session is unavailable.")?;
        match std::fs::remove_file(&self.session_file) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }

        *session = None;
        Ok(())
    }

    pub async fn accept_session(
        &self,
        token: String,
        generation: &AtomicU64,
        expected: u64,
    ) -> Result<String, String> {
        if token.is_empty() || token.len() > 16384 {
            return Err(INVALID_LOGIN.into());
        }

        let response = self
            .client
            .get(self.url(Endpoint::Account.path())?)
            .header(AUTHORIZATION, authorization_header(&token))
            .send()
            .await
            .map_err(network_error)?;
        let profile = decode(response).await?;
        let account = profile
            .get("account")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .ok_or("The server returned an invalid account.")?;
        let session = Session {
            account: account.to_string(),
            token,
        };
        let bytes = serde_json::to_vec(&session).map_err(|error| error.to_string())?;
        let protected = storage::protect(&bytes)?;
        let mut current = self
            .session
            .lock()
            .map_err(|_| "The session is unavailable.")?;
        if generation.load(Ordering::SeqCst) != expected {
            return Err(SIGN_IN_CANCELLED.into());
        }

        storage::write_private(&self.session_file, &protected)?;
        *current = Some(session);
        Ok(account.to_string())
    }

    pub async fn get(&self, path: &str, authorized: bool) -> Result<Value, String> {
        self.request(Method::GET, path, None, authorized).await
    }

    pub async fn post(
        &self,
        path: &str,
        body: Option<&Value>,
        authorized: bool,
    ) -> Result<Value, String> {
        self.request(Method::POST, path, body, authorized).await
    }

    pub async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        authorized: bool,
    ) -> Result<Value, String> {
        let mut request = self.client.request(method, self.url(path)?);

        let token = if authorized {
            let saved_token = self
                .session
                .lock()
                .map_err(|_| "The session is unavailable.")?
                .as_ref()
                .map(|session| session.token.clone());
            Some(saved_token.ok_or(SESSION_EXPIRED)?)
        } else {
            None
        };

        if let Some(token) = &token {
            request = request.header(AUTHORIZATION, authorization_header(token));
        }

        if let Some(body) = body {
            request = request.json(body);
        }

        let response = request.send().await.map_err(network_error)?;
        let result = decode(response).await;

        if result.as_ref().is_err_and(|error| error == SESSION_EXPIRED) {
            let mut session = self
                .session
                .lock()
                .map_err(|_| "The session is unavailable.")?;
            let current_token = session.as_ref().map(|session| &session.token);

            if token.is_some() && current_token == token.as_ref() {
                *session = None;
                let removal = std::fs::remove_file(&self.session_file);
                let _ = self.app.emit("session-expired", ());

                if let Err(error) = removal {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        return Err(error.to_string());
                    }
                }
            }
        }

        result
    }
}

pub fn network_error(error: reqwest::Error) -> String {
    if error.is_timeout() {
        return "The server took too long to respond. Please try again.".into();
    }

    "Could not reach the FMod server. Check your connection and try again.".into()
}

fn authorization_header(token: &str) -> String {
    format!("bearer {token}")
}

pub async fn decode(response: Response) -> Result<Value, String> {
    let status = response.status();

    if status == reqwest::StatusCode::NO_CONTENT {
        return Ok(Value::Null);
    }

    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(SESSION_EXPIRED.into());
    }

    let bytes = bounded_bytes(response, 8 << 20).await?;
    let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let authentication_failed = value.get("errorCode").and_then(Value::as_str)
        == Some("errors.com.epicgames.common.authentication.authentication_failed");

    if authentication_failed {
        return Err(SESSION_EXPIRED.into());
    }

    if !status.is_success() {
        let message = ["errorMessage", "error_description", "error"]
            .into_iter()
            .filter_map(|key| value.get(key).and_then(Value::as_str))
            .find(|text| !text.is_empty() && text.len() < 512);
        return Err(message.map(str::to_string).unwrap_or_else(|| {
            format!(
                "The server could not complete the request ({}).",
                status.as_u16()
            )
        }));
    }

    if value.is_null() && !bytes.is_empty() {
        return Err("The server returned an unreadable response.".into());
    }

    Ok(value)
}

pub async fn bounded_bytes(mut response: Response, maximum: usize) -> Result<Vec<u8>, String> {
    if response
        .content_length()
        .is_some_and(|size| size > maximum as u64)
    {
        return Err("The server response exceeds its size limit.".into());
    }

    let mut bytes = Vec::new();
    while let Some(part) = response.chunk().await.map_err(network_error)? {
        if part.len() > maximum - bytes.len() {
            return Err("The server response exceeds its size limit.".into());
        }

        bytes.extend_from_slice(&part);
    }

    Ok(bytes)
}
