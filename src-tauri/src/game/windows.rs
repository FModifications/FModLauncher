use super::installation::SHIPPING_EXE;
use super::process::ProcessGroup;
use std::mem::{size_of, zeroed};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};

fn last_error(action: &str) -> String {
    format!("{action}: {}", std::io::Error::last_os_error())
}

fn create_job() -> Result<OwnedHandle, String> {
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());

        if handle.is_null() {
            return Err(last_error("Could not create the game process group"));
        }

        let job = OwnedHandle::from_raw_handle(handle);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let configured = SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );

        if configured == 0 {
            return Err(last_error("Could not configure the game process group"));
        }

        Ok(job)
    }
}

fn attach(job: &OwnedHandle, process: HANDLE) -> Result<(), String> {
    let assigned = unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) };

    if assigned == 0 {
        return Err(last_error("Could not attach the game to the launcher"));
    }

    Ok(())
}

fn already_running() -> Result<bool, String> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);

        if snapshot == INVALID_HANDLE_VALUE {
            return Err(last_error("Could not check running games"));
        }

        let snapshot = OwnedHandle::from_raw_handle(snapshot);
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = Process32FirstW(snapshot.as_raw_handle(), &mut entry);

        while found != 0 {
            let length = entry
                .szExeFile
                .iter()
                .position(|character| *character == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..length]);

            if name.eq_ignore_ascii_case(SHIPPING_EXE) {
                return Ok(true);
            }

            found = Process32NextW(snapshot.as_raw_handle(), &mut entry);
        }

        Ok(false)
    }
}

pub fn terminate_job(job: &OwnedHandle) {
    unsafe {
        TerminateJobObject(job.as_raw_handle(), 0);
    }
}

pub fn ensure_game_closed() -> Result<(), String> {
    if already_running()? {
        return Err("Fortnite is already open. Close it before checking files or launching another session.".into());
    }

    Ok(())
}

pub fn start(root: &Path, account: &str, code: &str) -> Result<ProcessGroup, String> {
    ensure_game_closed()?;
    if !super::anticheat::available(root) {
        return Err(
            "Easy Anti-Cheat is missing. Use Verify & Repair on the Download tab, then launch again."
                .into(),
        );
    }

    let win64 = root.join(super::installation::WIN64_PATH);
    let job = create_job()?;
    let mut helpers = Vec::new();

    for name in [
        "FortniteLauncher.exe",
        "FortniteClient-Win64-Shipping_BE.exe",
        "FortniteClient-Win64-Shipping_EAC.exe",
    ] {
        let executable = win64.join(name);

        if !executable.is_file() {
            continue;
        }

        let mut helper = Command::new(executable)
            .current_dir(&win64)
            .creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW)
            .spawn()
            .map_err(|error| format!("Could not start {name}: {error}"))?;

        if let Err(error) = attach(&job, helper.as_raw_handle()) {
            let _ = helper.kill();
            let _ = helper.wait();
            return Err(error);
        }

        helpers.push(helper);
    }

    let mut command = Command::new(root.join(super::anticheat::BOOTSTRAPPER));
    command.current_dir(root);
    command.args([
        "-epicapp=Fortnite",
        "-epicenv=Prod",
        "-epiclocale=en-us",
        "-epicportal",
        "-skippatchcheck",
        "-nobe",
        "-noreuseconn",
        "-fromfl=eac",
        "-fltoken=3db3ba5dcbd2e16703f3978d",
        "-AUTH_TYPE=exchangecode",
    ]);
    command.arg(format!("-AUTH_LOGIN={account}"));
    command.arg(format!("-AUTH_PASSWORD={code}"));

    let mut game = command
        .spawn()
        .map_err(|error| format!("Could not start Fortnite: {error}"))?;

    if let Err(error) = attach(&job, game.as_raw_handle()) {
        let _ = game.kill();
        let _ = game.wait();
        return Err(error);
    }

    Ok(ProcessGroup { game, helpers, job })
}
