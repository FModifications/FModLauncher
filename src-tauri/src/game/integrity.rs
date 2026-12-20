use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    vbs_status: i64,
    hvci_running: bool,
    hvci_configured: bool,
    hypervisor_present: bool,
    firmware_virtualization: bool,
    policy_vbs: Option<i64>,
    policy_hvci: Option<i64>,
    vbs_enabled: Option<i64>,
    hvci_enabled: Option<i64>,
    changed_this_boot: bool,
}

#[derive(Serialize)]
pub struct Diagnosis {
    cause: &'static str,
    #[serde(flatten)]
    facts: Facts,
}

fn cause(facts: &Facts) -> &'static str {
    if facts.vbs_status == 2 && facts.hvci_running {
        "running"
    } else if !facts.hypervisor_present && !facts.firmware_virtualization {
        "virtualization"
    } else if [facts.policy_vbs, facts.policy_hvci, facts.vbs_enabled].contains(&Some(0)) {
        "policy"
    } else if facts.hvci_enabled != Some(1) && !facts.hvci_configured {
        "off"
    } else if facts.changed_this_boot {
        "restart"
    } else if !facts.hypervisor_present {
        "hypervisor"
    } else {
        "driver"
    }
}

#[cfg(windows)]
fn read_facts() -> Result<Facts, String> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
    use windows_sys::Win32::UI::Shell::CSIDL_SYSTEM;

    let system = super::anticheat::system_folder(CSIDL_SYSTEM)?;
    let mut child = Command::new(system.join("WindowsPowerShell/v1.0/powershell.exe"))
        .current_dir(&system)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "& ([scriptblock]::Create([Console]::In.ReadToEnd()))",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|error| format!("Could not start the Memory Integrity check: {error}"))?;
    child
        .stdin
        .take()
        .ok_or("Could not start the Memory Integrity check.")?
        .write_all(include_bytes!("memory-integrity.ps1"))
        .map_err(|error| error.to_string())?;
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    serde_json::from_slice(&output.stdout).map_err(|_| {
        "Windows did not report the Memory Integrity state. Open Core isolation to check it.".into()
    })
}

#[cfg(not(windows))]
fn read_facts() -> Result<Facts, String> {
    Err("Memory Integrity is only on Windows.".into())
}

#[tauri::command]
pub async fn memory_integrity() -> Result<Diagnosis, String> {
    let facts = tokio::task::spawn_blocking(read_facts)
        .await
        .map_err(|error| error.to_string())??;
    Ok(Diagnosis {
        cause: cause(&facts),
        facts,
    })
}
