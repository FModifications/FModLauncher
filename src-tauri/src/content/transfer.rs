use super::transfer_http::{controlled, secure_url, validate_range, Failure};
use super::{cache, manifest::Chunk, progress::Control, validation};
use reqwest::header::{ACCEPT_ENCODING, CONTENT_ENCODING, RANGE};
use reqwest::{Client, Response, StatusCode, Url};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncSeekExt, AsyncWriteExt, BufWriter};

pub async fn fetch(
    client: &Client,
    base_url: &str,
    key: &str,
    chunk: &Chunk,
    folder: &Path,
    control: Arc<Control>,
) -> Result<PathBuf, String> {
    control.check()?;
    if !validation::valid_hash(key) {
        return Err("The chunk has an invalid object hash.".into());
    }

    if chunk.stored_size == 0 || chunk.stored_size > 64 << 20 {
        return Err("The chunk has an invalid download size.".into());
    }

    cache::directory(folder)?;
    let destination = folder.join(format!("{key}.bin"));
    let partial = folder.join(format!("{key}.part"));
    cache::regular(&partial)?;
    let check_path = destination.clone();
    let check_key = key.to_owned();
    let check_control = control.clone();
    let size = chunk.stored_size;
    let valid = tokio::task::spawn_blocking(move || {
        cache::matches(&check_path, &check_key, size, &check_control)
    })
    .await
    .map_err(|error| error.to_string())??;

    if valid {
        return Ok(destination);
    }

    let object = format!(
        "{}/objects/sha256/{}/{}.bin",
        base_url.trim_end_matches('/'),
        &key[..2],
        key
    );
    let url = Url::parse(&object).map_err(|error| error.to_string())?;
    secure_url(&url)?;

    for attempt in 0..3 {
        control.check()?;
        match receive(client, &url, key, chunk, &partial, control.clone()).await {
            Ok(()) => {
                cache::regular(&destination)?;
                tokio::fs::rename(&partial, &destination)
                    .await
                    .map_err(|error| error.to_string())?;
                return Ok(destination);
            }
            Err(Failure::Stop(message)) => return Err(message),
            Err(Failure::Retry(message)) if attempt == 2 => return Err(message),
            Err(Failure::Retry(_)) => {
                tokio::time::sleep(Duration::from_millis(300 * (attempt + 1))).await;
            }
        }
    }

    Err("The chunk could not be downloaded.".into())
}

async fn receive(
    client: &Client,
    url: &Url,
    key: &str,
    chunk: &Chunk,
    partial: &Path,
    control: Arc<Control>,
) -> Result<(), Failure> {
    let prefix_path = partial.to_path_buf();
    let prefix_control = control.clone();
    let (mut hash, mut received) =
        tokio::task::spawn_blocking(move || cache::prefix(&prefix_path, &prefix_control))
            .await
            .map_err(|error| Failure::Stop(error.to_string()))?
            .map_err(Failure::Stop)?;

    if received == chunk.stored_size && format!("{:x}", hash.clone().finalize()) == key {
        return Ok(());
    }

    if received >= chunk.stored_size {
        reset(partial).await?;
        hash = Sha256::new();
        received = 0;
    }

    let mut request = client.get(url.clone()).header(ACCEPT_ENCODING, "identity");
    if received > 0 {
        request = request.header(RANGE, format!("bytes={received}-"));
    }

    let mut response = controlled(request.send(), &control).await?;
    secure_url(response.url()).map_err(Failure::Stop)?;
    if url.scheme() == "https" && response.url().scheme() != "https" {
        return Err(Failure::Stop(
            "The CDN redirected to an insecure connection.".into(),
        ));
    }

    let status = response.status();
    if status == StatusCode::RANGE_NOT_SATISFIABLE {
        reset(partial).await?;
        return Err(Failure::Retry(
            "The CDN rejected the saved download range.".into(),
        ));
    }

    if status == StatusCode::TOO_MANY_REQUESTS
        || status == StatusCode::REQUEST_TIMEOUT
        || status.is_server_error()
    {
        return Err(Failure::Retry(format!(
            "The CDN returned {status}. Try again."
        )));
    }

    if !status.is_success() {
        return Err(Failure::Stop(format!(
            "The CDN returned {status} for a game chunk."
        )));
    }

    let encoding = response
        .headers()
        .get(CONTENT_ENCODING)
        .and_then(|value| value.to_str().ok());
    if encoding.is_some_and(|value| !value.eq_ignore_ascii_case("identity")) {
        return Err(Failure::Stop(
            "The CDN transformed a game chunk. Content-Encoding must be unset.".into(),
        ));
    }

    if status == StatusCode::OK {
        received = 0;
        hash = Sha256::new();
    } else if status == StatusCode::PARTIAL_CONTENT {
        validate_range(&response, received, chunk.stored_size)?;
    } else {
        return Err(Failure::Stop(
            "The CDN returned an unsupported download response.".into(),
        ));
    }

    if response
        .content_length()
        .is_some_and(|length| length != chunk.stored_size - received)
    {
        return Err(Failure::Retry(
            "The CDN returned an unexpected chunk length.".into(),
        ));
    }

    cache::regular(partial).map_err(Failure::Stop)?;
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(partial)
        .await
        .map_err(|error| Failure::Stop(error.to_string()))?;
    file.set_len(received)
        .await
        .map_err(|error| Failure::Stop(error.to_string()))?;
    file.seek(std::io::SeekFrom::Start(received))
        .await
        .map_err(|error| Failure::Stop(error.to_string()))?;
    let mut output = BufWriter::with_capacity(256 * 1024, file);
    let result = receive_body(
        &mut response,
        &mut output,
        &mut hash,
        &mut received,
        chunk.stored_size,
        &control,
    )
    .await;
    output
        .flush()
        .await
        .map_err(|error| Failure::Stop(error.to_string()))?;
    result?;

    if received != chunk.stored_size {
        return Err(Failure::Retry(
            "The chunk download ended early; resuming.".into(),
        ));
    }

    if format!("{:x}", hash.finalize()) != key {
        drop(output);
        reset(partial).await?;
        return Err(Failure::Retry(
            "A downloaded chunk failed its integrity check; retrying.".into(),
        ));
    }

    output
        .get_ref()
        .sync_all()
        .await
        .map_err(|error| Failure::Stop(error.to_string()))
}

async fn receive_body(
    response: &mut Response,
    output: &mut BufWriter<tokio::fs::File>,
    hash: &mut Sha256,
    received: &mut u64,
    expected: u64,
    control: &Control,
) -> Result<(), Failure> {
    loop {
        let Some(bytes) = controlled(response.chunk(), control).await? else {
            return Ok(());
        };
        if bytes.len() as u64 > expected - *received {
            return Err(Failure::Stop(
                "A downloaded chunk exceeds its expected size.".into(),
            ));
        }

        output
            .write_all(&bytes)
            .await
            .map_err(|error| Failure::Stop(error.to_string()))?;
        hash.update(&bytes);
        *received += bytes.len() as u64;
        control.received(bytes.len() as u64);
    }
}

async fn reset(path: &Path) -> Result<(), Failure> {
    cache::regular(path).map_err(Failure::Stop)?;
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Failure::Stop(error.to_string())),
    }
}
