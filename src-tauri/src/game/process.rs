use std::path::Path;
use std::process::Child;

pub struct ProcessGroup {
    pub game: Child,
    pub helpers: Vec<Child>,
    #[cfg(windows)]
    pub job: std::os::windows::io::OwnedHandle,
}

impl ProcessGroup {
    pub fn stop(&mut self) {
        #[cfg(windows)]
        super::windows::terminate_job(&self.job);

        let _ = self.game.kill();
        let _ = self.game.wait();

        for child in &mut self.helpers {
            let _ = child.kill();
            let _ = child.wait();
        }

        self.helpers.clear();
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn supported() -> Result<(), String> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        return Ok(());
    }

    Err("Fortnite 8.51 can only be launched from the Windows x64 launcher.".into())
}

pub fn ensure_game_closed() -> Result<(), String> {
    #[cfg(windows)]
    {
        super::windows::ensure_game_closed()
    }

    #[cfg(not(windows))]
    {
        Ok(())
    }
}

pub fn start(root: &Path, account: &str, code: &str) -> Result<ProcessGroup, String> {
    #[cfg(windows)]
    {
        super::windows::start(root, account, code)
    }

    #[cfg(not(windows))]
    {
        let _ = (root, account, code);
        Err("Fortnite 8.51 can only be launched on Windows.".into())
    }
}
