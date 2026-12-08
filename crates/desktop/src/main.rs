#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use std::process::ExitCode;

fn self_test() -> bool {
    ko_eng_core::to_korean("dkssudgktpdy") == "안녕하세요"
        && ko_eng_core::to_english("안녕하세요") == "dkssudgktpdy"
}

#[cfg(any(windows, target_os = "macos"))]
mod native {
    use std::{fs::{self, File, OpenOptions, TryLockError}, io, path::PathBuf,
        process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, AtomicI32, Ordering}, mpsc, Mutex},
        thread::{self, JoinHandle}, time::{Duration, Instant}};

    // -1 unknown/not yet checked, 0 current, 1 available, 2 failure, 3 busy, 4 unconfigured.
    static READY_MODE: AtomicBool = AtomicBool::new(false);
    static READY_SENT: AtomicBool = AtomicBool::new(false);

    static UPDATE: AtomicI32 = AtomicI32::new(-1);

    struct Worker {
        cancel: mpsc::Sender<()>,
        join: JoinHandle<()>,
    }
    static WORKER: Mutex<Option<Worker>> = Mutex::new(None);
    const CHECK_LIMIT: Duration = Duration::from_secs(150);

    fn configured() -> bool {
        option_env!("KO_ENG_UPDATE_PUBLIC_KEY")
            .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    }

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
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true).mode(0o700).create(&dir)?;
            let m = fs::symlink_metadata(&dir)?;
            if !m.file_type().is_dir() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "unsafe data directory"));
            }
            // Existing user-owned application directories may have been created
            // with a permissive default umask. Do not leave shared write access.
            if m.permissions().mode() & 0o077 != 0 {
                fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
            }
        }
        #[cfg(windows)]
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

    pub fn run(ready: bool) -> io::Result<i32> {
        let Some(_lock) = instance_lock()? else { return Ok(if ready { 2 } else { 0 }); };
        READY_MODE.store(ready, Ordering::Release);
        READY_SENT.store(false, Ordering::Release);
        let result = unsafe { ko_native_run() };
        ko_shutdown();
        Ok(result)
    }

    fn write_ready(mut out: impl io::Write, version: &str) -> io::Result<()> {
        writeln!(out, "KO-ENG READY {version}")?;
        out.flush()
    }

    // Called by the native event loop after the tray/status item is usable.
    // Normal startup performs no IPC or output. A failed handshake exits.
    #[no_mangle]
    pub extern "C" fn ko_resident_ready() -> i32 {
        if !READY_MODE.load(Ordering::Acquire) { return 1; }
        if READY_SENT.swap(true, Ordering::AcqRel) { return 1; }
        i32::from(write_ready(io::stdout().lock(), env!("CARGO_PKG_VERSION")).is_ok())
    }

    #[no_mangle]
    pub extern "C" fn ko_updates_configured() -> i32 { i32::from(configured()) }

    #[no_mangle]
    pub extern "C" fn ko_update_status() -> i32 {
        if !configured() { 4 } else { UPDATE.load(Ordering::Acquire) }
    }

    fn stop_child(child: &mut Child) {
        if child.kill().is_ok() {
            let _ = child.wait();
        } else {
            let _ = child.try_wait();
        }
    }

    // The only short-interval wait is while a real worker is running.
    // Cancellation wakes it immediately; no idle thread or periodic polling.
    fn wait_worker(mut child: Child, cancel: mpsc::Receiver<()>, limit: Duration) -> i32 {
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return status.code().unwrap_or(2),
                Ok(None) => (),
                Err(_) => { stop_child(&mut child); return 2; }
            }
            if start.elapsed() >= limit {
                stop_child(&mut child);
                return 2;
            }
            match cancel.recv_timeout(Duration::from_millis(250)) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    stop_child(&mut child);
                    return 2;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
        }
    }

    fn spawn_worker() -> io::Result<Child> {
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
        cmd.spawn()
    }

    #[no_mangle]
    pub extern "C" fn ko_schedule() {
        if !configured() || READY_MODE.load(Ordering::Acquire) && !READY_SENT.load(Ordering::Acquire) { return; }
        let Ok(mut slot) = WORKER.lock() else { return; };
        if slot.as_ref().is_some_and(|w| !w.join.is_finished()) { return; }
        if let Some(worker) = slot.take() { let _ = worker.join.join(); }
        let (cancel, receiver) = mpsc::channel();
        UPDATE.store(3, Ordering::Release);
        let result = thread::Builder::new().name("update-check".into()).spawn(move || {
            let status = spawn_worker().map(|child| wait_worker(child, receiver, CHECK_LIMIT)).unwrap_or(2);
            UPDATE.store(match status { 0 | 1 | 4 => status, _ => 2 }, Ordering::Release);
        });
        match result {
            Ok(join) => *slot = Some(Worker { cancel, join }),
            Err(_) => UPDATE.store(2, Ordering::Release),
        }
    }

    #[no_mangle]
    pub extern "C" fn ko_shutdown() {
        if let Ok(mut slot) = WORKER.lock() {
            if let Some(worker) = slot.take() {
                let _ = worker.cancel.send(());
                let _ = worker.join.join();
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn ready_protocol_is_exact() {
            let mut output = Vec::new();
            write_ready(&mut output, "0.0.2").unwrap();
            assert_eq!(output, b"KO-ENG READY 0.0.2\n");
        }

        #[test]
        fn configuration_without_key_does_not_spawn() {
            if configured() { return; }
            ko_schedule();
            assert_eq!(ko_update_status(), 4);
            assert!(WORKER.lock().unwrap().is_none());
        }

        #[test]
        fn child_status_is_reaped() {
            let child = Command::new(std::env::current_exe().unwrap())
                .arg("--list").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
            let (_sender, receiver) = mpsc::channel();
            assert_eq!(wait_worker(child, receiver, Duration::from_secs(10)), 0);
        }

        #[test]
        #[ignore = "only used as a subprocess fixture"]
        fn cancellation_fixture() {
            thread::sleep(Duration::from_secs(15));
        }

        #[test]
        fn active_child_is_cancelled() {
            let child = Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "native::tests::cancellation_fixture"])
                .stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
            let (sender, receiver) = mpsc::channel();
            sender.send(()).unwrap();
            assert_eq!(wait_worker(child, receiver, Duration::from_secs(10)), 2);
        }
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
        [] => ExitCode::from(native::run(false).unwrap_or(2) as u8),
        #[cfg(any(windows, target_os = "macos"))]
        [a] if a == "--resident" => ExitCode::from(native::run(false).unwrap_or(2) as u8),
        #[cfg(any(windows, target_os = "macos"))]
        [a, v] if a == "--resident-ready" => {
            if v != env!("CARGO_PKG_VERSION") || !self_test() { return ExitCode::from(2); }
            ExitCode::from(native::run(true).unwrap_or(2) as u8)
        },
        _ => { eprintln!("Usage: ko-eng-desktop [--resident|--version|--autostart-on|--autostart-off|--autostart-status]"); ExitCode::from(2) }
    }
}
