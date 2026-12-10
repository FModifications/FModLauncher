use serde::Serialize;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

pub const SHIPPING_EXE: &str = "FortniteClient-Win64-Shipping.exe";
pub const WIN64_PATH: &str = "FortniteGame/Binaries/Win64";
const GAME_CONTENT_PATH: &str = "FortniteGame/Content";
const STOCK_PAKS: &[&str] = &[
    "pakchunk0",
    "pakchunk1",
    "pakchunk2",
    "pakchunk5",
    "pakchunk7",
    "pakchunk8",
    "pakchunk9",
    "pakchunk10",
    "pakchunk10_s1",
    "pakchunk10_s2",
    "pakchunk10_s3",
    "pakchunk10_s4",
    "pakchunk10_s5",
    "pakchunk10_s6",
    "pakchunk10_s7",
    "pakchunk10_s8",
    "pakchunk11",
    "pakchunk11_s1",
    "pakchunk1000",
    "pakchunk1001",
    "pakchunk1002",
    "pakchunk1003",
    "pakchunk1004",
    "pakchunk1005",
    "pakchunk1006",
    "pakchunk1007",
    "pakchunk1008",
    "pakchunk1009",
];

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    pub path: String,
    pub executable: Option<String>,
    pub valid: bool,
    pub message: String,
}

pub fn install_root(selected: &str, allow_missing_executable: bool) -> Result<PathBuf, String> {
    if selected.trim().is_empty() {
        return Err("Choose your Fortnite 8.51 installation first.".into());
    }

    let selected = Path::new(selected);
    if !selected.is_absolute()
        || selected
            .components()
            .any(|part| part == Component::ParentDir)
    {
        return Err("Choose a full installation folder path.".into());
    }

    let layout = Path::new(WIN64_PATH);
    let existing = selected
        .ancestors()
        .take(layout.components().count() + 1)
        .find_map(|root| {
            let suffix = selected
                .strip_prefix(root)
                .expect("selected folder ancestor");
            let matches_layout =
                suffix
                    .components()
                    .zip(layout.components())
                    .all(|(actual, expected)| {
                        actual
                            .as_os_str()
                            .eq_ignore_ascii_case(expected.as_os_str())
                    });
            if !matches_layout {
                return None;
            }

            let win64 = root.join(layout);
            if win64.join(SHIPPING_EXE).is_file() {
                return Some(root.canonicalize().map_err(|error| error.to_string()));
            }

            let repairable = allow_missing_executable
                && (win64.parent().is_some_and(Path::is_dir)
                    || root.join(GAME_CONTENT_PATH).is_dir());
            repairable.then(|| Ok(root.to_path_buf()))
        });

    let root = if let Some(root) = existing {
        root?
    } else {
        let misplaced_executable = ["", "Win64", "Binaries/Win64"]
            .iter()
            .any(|folder| selected.join(folder).join(SHIPPING_EXE).is_file());
        if misplaced_executable || !allow_missing_executable {
            return Err(format!(
                "Choose an installation containing {WIN64_PATH}/{SHIPPING_EXE}."
            ));
        }

        selected.to_path_buf()
    };

    if root.parent().is_none() {
        let drive = root.to_string_lossy();
        return Err(format!(
            "The game cannot be installed directly in {}. Choose or create a folder, such as C:\\FMod, and move any existing game folders into it.",
            drive.trim_start_matches("\\\\?\\")
        ));
    }

    Ok(root)
}

pub fn inspect(path: &str) -> Installation {
    match install_root(path, false) {
        Ok(root) => Installation {
            path: path.into(),
            executable: Some(
                root.join(WIN64_PATH)
                    .join(SHIPPING_EXE)
                    .to_string_lossy()
                    .into_owned(),
            ),
            valid: true,
            message: String::new(),
        },
        Err(message) => Installation {
            path: path.into(),
            executable: None,
            valid: false,
            message,
        },
    }
}

pub fn stock_names() -> HashSet<String> {
    STOCK_PAKS
        .iter()
        .flat_map(|name| {
            [
                format!("{name}-WindowsClient.pak"),
                format!("{name}-WindowsClient.sig"),
            ]
        })
        .map(|name| name.to_ascii_lowercase())
        .collect()
}

pub fn check_stock(root: &Path) -> Result<(), String> {
    let folder = root.join(GAME_CONTENT_PATH).join("Paks");
    let names = stock_names();
    let mut missing: Vec<_> = names
        .iter()
        .filter(|name| {
            !folder
                .join(name.replace("-windowsclient", "-WindowsClient"))
                .is_file()
        })
        .cloned()
        .collect();
    missing.sort();

    if !missing.is_empty() {
        let examples = missing
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "The 8.51 installation is incomplete. Missing: {examples}"
        ));
    }

    Ok(())
}
