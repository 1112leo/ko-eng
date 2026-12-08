#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use std::process::ExitCode;

fn self_test() -> bool {
    ko_eng_core::to_korean("dkssudgktpdy") == "안녕하세요"
        && ko_eng_core::to_english("안녕하세요") == "dkssudgktpdy"
}

#[cfg(any(windows, target_os = "macos"))]
mod native {
    use std::{fs::{self, File, OpenOptions, TryLockError}, io, path::PathBuf,
        process::{Command, Stdio}, sync::atomic::{AtomicI32, Ordering}, thread};

    // -1 unknown/not yet checked, 0 current, 1 available, 2 failure, 3 busy, 4 unconfigured.
    static UPDATE: AtomicI32 = AtomicI32::new(-1);

    extern "C" {
        fn ko_native_run() -> i32;
        fn ko_native_autostart(action: i32) -> i32;
    }

    pub fn autostart(action: i32) -> i32 { unsafe { ko_native_autostart(action) } }

    fn data_dir() -> io::Result<PathBuf> {
        #[cfg(windows)]
        let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(target_os = "macos")]
        let root = std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"));
        let root = root.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "user data directory"))?;
        if !root.is_absolute() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "absolute data directory required")); }
        let dir = root.join("ko-eng");
        fs::create_dir_all(&dir)?;
        if !fs::symlink_metadata(&dir)?.file_type().is_dir() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "unsafe data directory"));
        }
        Ok(dir)
    }

    fn instance_lock() -> io::Result<Option<File>> {
        let path = data_dir()?.join("resident.lock");
        match fs::symlink_metadata(&path) {
            Ok(m) if !m.file_type().is_file() => return Err(io::Error::new(io::ErrorKind::InvalidInput, "unsafe lock")),
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(lock)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(e) => Err(io::Error::other(e)),
        }
    }

    pub fn run() -> io::Result<i32> {
        let Some(_lock) = instance_lock()? else { return Ok(0); };
        Ok(unsafe { ko_native_run() })
    }

    #[no_mangle]
    pub extern "C" fn ko_update_status() -> i32 { UPDATE.load(Ordering::Relaxed) }

    #[no_mangle]
    pub extern "C" fn ko_schedule() {
        if UPDATE.swap(3, Ordering::AcqRel) == 3 { return; }
        // Run only during explicit update checks; no persistent worker/thread.
        let result = thread::Builder::new().name("update-check".into()).spawn(|| {
            let status = (|| -> io::Result<i32> {
                let exe = std::env::current_exe()?;
                let worker = exe.with_file_name(if cfg!(windows) { "ko-eng-updater.exe" } else { "ko-eng-updater" });
                if !fs::symlink_metadata(&worker)?.file_type().is_file() {
                    return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid worker"));
                }
                let mut cmd = Command::new(worker);
                cmd.arg("--check").arg(env!("CARGO_PKG_VERSION"))
                    .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                #[cfg(windows)] {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                }
                Ok(cmd.status()?.code().unwrap_or(2))
            })().unwrap_or(2);
            UPDATE.store(match status { 0 | 1 | 4 => status, _ => 2 }, Ordering::Release);
        });
        if result.is_err() { UPDATE.store(2, Ordering::Release); }
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [a] if a == "--version" => { println!("ko-eng-desktop {}", env!("CARGO_PKG_VERSION")); ExitCode::SUCCESS }
        [a, v] if a == "--update-self-test" => {
            if v == env!("CARGO_PKG_VERSION") && self_test() { ExitCode::SUCCESS } else { ExitCode::from(1) }
        }
        #[cfg(any(windows, target_os = "macos"))]
        [a] if a == "--autostart-on" || a == "--autostart-off" || a == "--autostart-status" => {
            let action = if a == "--autostart-on" { 1 } else if a == "--autostart-off" { 0 } else { -1 };
            let status = native::autostart(action);
            if status < 0 { return ExitCode::from(2); }
            println!("autostart registration: {}", if status == 1 { "enabled" } else { "disabled" });
            ExitCode::SUCCESS
        }
        #[cfg(any(windows, target_os = "macos"))]
        [] => ExitCode::from(native::run().unwrap_or(2) as u8),
        #[cfg(any(windows, target_os = "macos"))]
        [a] if a == "--resident" => ExitCode::from(native::run().unwrap_or(2) as u8),
        _ => { eprintln!("Usage: ko-eng-desktop [--resident|--version|--autostart-on|--autostart-off|--autostart-status]"); ExitCode::from(2) }
    }
}
