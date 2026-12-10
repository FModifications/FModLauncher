use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    pub build: String,
    pub revision: String,
    pub channel: String,
    pub base_url: String,
    pub chunk_size: u64,
    pub hash: String,
    pub files: Vec<ContentFile>,
    pub chunks: BTreeMap<String, Chunk>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContentFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crc32: Option<String>,
    pub chunks: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chunk {
    pub sha256: String,
    pub size: u64,
    pub stored_size: u64,
    pub encoding: String,
}
