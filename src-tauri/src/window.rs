use tauri::{Manager, WebviewWindow};

pub fn open_url(value: &str) -> Result<(), String> {
    let url = reqwest::Url::parse(value).map_err(|_| "Invalid browser address.")?;

    let loopback = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    if url.scheme() != "https" && !(cfg!(debug_assertions) && url.scheme() == "http" && loopback) {
        return Err("This address cannot be opened.".into());
    }

    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("rundll32.exe");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "linux")]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(url.as_str())
        .spawn()
        .map_err(|_| "Could not open your browser.")?;
    Ok(())
}

const DEFAULT_WEBSITE_URL: &str = "https://fmod.online";

#[tauri::command]
pub fn open_external(target: String) -> Result<(), String> {
    if let Some(video) = target.strip_prefix("video:") {
        return open_url(&youtube_url(video)?);
    }

    if let Some(page) = target.strip_prefix("windows:") {
        return open_windows_page(page);
    }

    let website = option_env!("FMOD_WEBSITE_URL").unwrap_or(DEFAULT_WEBSITE_URL);
    let url = match target.as_str() {
        "discord" => option_env!("FMOD_DISCORD_URL")
            .filter(|url| !url.is_empty())
            .unwrap_or("https://discord.fmod.online"),
        "website" => website,
        "store" => {
            let base = reqwest::Url::parse(website).map_err(|_| "Invalid FMod website address.")?;
            let store = base
                .join("/store")
                .map_err(|_| "Invalid FMod Store address.")?;
            return open_url(store.as_str());
        }
        _ => return Err("Unknown link.".into()),
    };
    open_url(url)
}

fn youtube_url(video: &str) -> Result<String, String> {
    let valid = video.len() == 11
        && video
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if !valid {
        return Err("Unknown video.".into());
    }

    Ok(format!("https://www.youtube.com/watch?v={video}"))
}

fn open_windows_page(page: &str) -> Result<(), String> {
    let uri = match page {
        "coreisolation" => "windowsdefender://coreisolation",
        "recovery" => "ms-settings:recovery",
        _ => return Err("Unknown Windows page.".into()),
    };

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", uri])
            .spawn()
            .map_err(|_| "Could not open Windows Settings.")?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = uri;
        Err("These settings are only on Windows.".into())
    }
}

#[tauri::command]
pub fn window_action(action: String, window: WebviewWindow) -> Result<(), String> {
    let result = match action.as_str() {
        "minimize" => window.minimize(),
        "maximize" => {
            if window.is_maximized().map_err(|error| error.to_string())? {
                window.unmaximize()
            } else {
                window.maximize()
            }
        }
        "drag" => window.start_dragging(),
        "close" => {
            if window.label() == "splash" {
                window.app_handle().exit(0);
                return Ok(());
            }

            window.close()
        }
        _ => return Err("Unknown window action.".into()),
    };
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn finish_startup(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or("The launcher window is unavailable.")?;
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())?;

    if let Some(splash) = app.get_webview_window("splash") {
        splash.close().map_err(|error| error.to_string())?;
    }

    Ok(())
}
