use super::manifest::Manifest;
use super::validation;
use crate::auth::client::{bounded_bytes, Backend};
use crate::auth::routes::Endpoint;
use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::Duration;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    build: String,
    base: Reference,
    custom: Reference,
}

pub async fn load(backend: &Backend) -> Result<(Manifest, Manifest), String> {
    let response = backend
        .client
        .get(backend.url(Endpoint::Build.path())?)
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .send()
        .await
        .map_err(|_| "Could not check the current game release. Please try again.")?;
    let response = response
        .error_for_status()
        .map_err(|error| error.without_url().to_string())?;
    let bytes = bounded_bytes(response, 64 << 10).await?;
    let catalog: Catalog = serde_json::from_slice(&bytes)
        .map_err(|_| "The server returned an unreadable game release.")?;
    if catalog.build != "8.51" {
        return Err("The server returned an unsupported game build.".into());
    }

    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::limited(3))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .timeout(Duration::from_secs(120))
        .user_agent(concat!("FModLauncher/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| error.to_string())?;
    let (base, custom) = tokio::try_join!(
        fetch_manifest(&client, &catalog.base, "base"),
        fetch_manifest(&client, &catalog.custom, "custom")
    )?;
    Ok((base, custom))
}

async fn fetch_manifest(
    client: &Client,
    reference: &Reference,
    channel: &str,
) -> Result<Manifest, String> {
    let url = validation::validate_url(&reference.url)?;
    if !validation::valid_hash(&reference.sha256) {
        return Err("The release has an invalid manifest checksum.".into());
    }

    let response = client
        .get(url)
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .send()
        .await
        .map_err(|_| format!("Could not download the {channel} manifest. Please try again."))?;
    let response = response
        .error_for_status()
        .map_err(|error| error.without_url().to_string())?;
    let bytes = bounded_bytes(response, 64 << 20).await?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != reference.sha256 {
        return Err(format!(
            "The {channel} manifest failed its integrity check."
        ));
    }

    let manifest: Manifest = serde_json::from_slice(&bytes)
        .map_err(|_| format!("The {channel} manifest could not be read."))?;
    validation::validate(&manifest, channel)?;
    Ok(manifest)
}
