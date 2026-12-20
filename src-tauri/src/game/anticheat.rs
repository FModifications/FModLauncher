use std::ffi::OsString;
use std::io::Write;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Threading::{WaitForSingleObject, CREATE_NO_WINDOW};
use windows_sys::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_PROGRAM_FILESX86, CSIDL_SYSTEM};

pub const BOOTSTRAPPER: &str = "start_protected_game.exe";
const PRODUCT_ID: &str = "01ebe30c9e644ff1870eef91d20e6c1d";

pub fn available(root: &Path) -> bool {
    root.join(BOOTSTRAPPER).is_file() && root.join("EasyAntiCheat/Settings.json").is_file()
}

pub(super) fn system_folder(folder: u32) -> Result<PathBuf, String> {
    let mut path = [0u16; 260];
    let status = unsafe {
        SHGetFolderPathW(
            std::ptr::null_mut(),
            folder as i32,
            std::ptr::null_mut(),
            0,
            path.as_mut_ptr(),
        )
    };
    if status < 0 {
        return Err("Windows could not locate the system folder.".into());
    }

    let end = path
        .iter()
        .position(|value| *value == 0)
        .ok_or("Invalid Windows folder path.")?;
    Ok(OsString::from_wide(&path[..end]).into())
}

fn run(exe: &Path, operation: &str) -> Result<bool, String> {
    let directory = exe.parent().ok_or("Invalid Easy Anti-Cheat folder.")?;
    let mut child = Command::new(exe)
        .current_dir(directory)
        .args([operation, PRODUCT_ID])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|error| format!("Could not start Easy Anti-Cheat: {error}"))?;
    if unsafe { WaitForSingleObject(child.as_raw_handle(), 120_000) } != WAIT_OBJECT_0 {
        return Err(
            "Easy Anti-Cheat setup did not finish. Close the setup prompt and try again.".into(),
        );
    }

    child
        .wait()
        .map(|code| code.success())
        .map_err(|error| error.to_string())
}

pub fn ensure_installed(root: &Path, expected: Option<&str>) -> Result<(), String> {
    let service =
        system_folder(CSIDL_PROGRAM_FILESX86)?.join("EasyAntiCheat_EOS/EasyAntiCheat_EOS.exe");
    if service.is_file() && run(&service, "verify-installation")? {
        return Ok(());
    }

    let expected = expected.ok_or("The game release is missing the Easy Anti-Cheat installer.")?;
    let setup = root.join(crate::content::EAC_SETUP);
    let system = system_folder(CSIDL_SYSTEM)?;
    let shell = system.join("WindowsPowerShell/v1.0/powershell.exe");
    let mut child = Command::new(shell)
        .current_dir(system)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "& ([scriptblock]::Create([Console]::In.ReadToEnd())); exit $LASTEXITCODE",
        ])
        .env("FMOD_EAC_FILE", setup)
        .env("FMOD_EAC_DIGEST", expected)
        .env("FMOD_EAC_PRODUCT", PRODUCT_ID)
        .stdin(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|error| format!("Could not start Easy Anti-Cheat verification: {error}"))?;
    child
        .stdin
        .take()
        .ok_or("Could not start setup verification.")?
        .write_all(include_bytes!("register-eac.ps1"))
        .map_err(|error| error.to_string())?;
    let status = child.wait().map_err(|error| error.to_string())?;
    match status.code() {
        Some(0) if run(&service, "verify-installation")? => Ok(()),
        Some(2) => Err("Easy Anti-Cheat setup failed verification. Repair the game files and try again.".into()),
        Some(3) => Err("Easy Anti-Cheat installation was cancelled.".into()),
        _ => Err("Easy Anti-Cheat could not register FMod. Check the Windows installation prompt and try again.".into()),
    }
}
