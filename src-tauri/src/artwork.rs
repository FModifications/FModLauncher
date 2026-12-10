use crate::{auth::client::bounded_bytes, state::AppState};
use reqwest::{Client, Url};
use std::time::Duration;
use tauri::{http, AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Wry};
use tokio::sync::Semaphore;

pub struct Artwork {
    client: Client,
    slots: Semaphore,
}

impl Artwork {
    pub fn new() -> Result<Self, reqwest::Error> {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self {
            client,
            slots: Semaphore::new(4),
        })
    }
}

pub fn serve(
    context: UriSchemeContext<'_, Wry>,
    request: http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let url = Url::parse(&request.uri().to_string())
            .ok()
            .and_then(|query| {
                query
                    .query_pairs()
                    .find(|(key, _)| key == "url")
                    .and_then(|(_, value)| Url::parse(&value).ok())
            });
        let response = match url {
            Some(url) => load(&app, url).await,
            None => Err("Invalid artwork URL.".into()),
        };
        let response = response.unwrap_or_else(|_| {
            http::Response::builder()
                .status(404)
                .body(Vec::new())
                .expect("artwork error response")
        });
        responder.respond(response);
    });
}

async fn load(app: &AppHandle, url: Url) -> Result<http::Response<Vec<u8>>, String> {
    let backend = app.state::<AppState>().backend.url("/")?;
    let store = url.scheme() == backend.scheme()
        && url.host_str() == backend.host_str()
        && url.port() == backend.port()
        && url.path().starts_with("/fn/static/launcher/store/");
    let cdn = url.scheme() == "https"
        && url.port().is_none()
        && match url.host_str() {
            Some("cdn.discordapp.com") => {
                url.path().starts_with("/avatars/") || url.path().starts_with("/embed/avatars/")
            }
            Some("i.ytimg.com") => url.path().starts_with("/vi/"),
            Some("cdn.fmod.online") => url.path().starts_with("/shop/icons/"),
            Some("fortnite-api.com" | "cdn.fortnite-api.com") => true,
            _ => false,
        };

    if (!store && !cdn) || !url.username().is_empty() || url.password().is_some() {
        return Err("Unknown artwork source.".into());
    }

    let artwork = app.state::<Artwork>();
    let _slot = artwork
        .slots
        .acquire()
        .await
        .map_err(|error| error.to_string())?;
    let response = artwork
        .client
        .get(url)
        .send()
        .await
        .map_err(crate::auth::client::network_error)?;
    if !response.status().is_success() {
        return Err("Artwork unavailable.".into());
    }

    let bytes = bounded_bytes(response, 8 << 20).await?;
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return Err("Unsupported artwork format.".into());
    };

    http::Response::builder()
        .header("Content-Type", mime)
        .header("X-Content-Type-Options", "nosniff")
        .body(bytes)
        .map_err(|error| error.to_string())
}
