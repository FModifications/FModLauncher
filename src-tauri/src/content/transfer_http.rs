use super::progress::Control;
use reqwest::header::CONTENT_RANGE;
use reqwest::{Response, Url};
use std::future::Future;
use std::time::Duration;

#[derive(Debug)]
pub(super) enum Failure {
    Retry(String),
    Stop(String),
}

pub(super) fn validate_range(response: &Response, start: u64, total: u64) -> Result<(), Failure> {
    let expected = format!("bytes {start}-{}/{total}", total - 1);
    let actual = response
        .headers()
        .get(CONTENT_RANGE)
        .and_then(|value| value.to_str().ok());
    if actual != Some(expected.as_str()) {
        return Err(Failure::Stop(
            "The CDN returned an incorrect resumed chunk range.".into(),
        ));
    }

    Ok(())
}

pub(super) async fn controlled<F, T>(future: F, control: &Control) -> Result<T, Failure>
where
    F: Future<Output = Result<T, reqwest::Error>>,
{
    tokio::pin!(future);
    let deadline = tokio::time::sleep(Duration::from_secs(60));
    tokio::pin!(deadline);

    loop {
        control.check().map_err(Failure::Stop)?;
        tokio::select! {
            result = &mut future => return result.map_err(|error| Failure::Retry(error.without_url().to_string())),
            _ = &mut deadline => return Err(Failure::Retry("The chunk download stalled. Try again.".into())),
            _ = tokio::time::sleep(Duration::from_millis(100)) => {}
        }
    }
}

pub(super) fn secure_url(url: &Url) -> Result<(), String> {
    let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    let allowed =
        url.scheme() == "https" || (cfg!(debug_assertions) && url.scheme() == "http" && local);
    if !allowed
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("The CDN URL is invalid or insecure.".into());
    }

    Ok(())
}
