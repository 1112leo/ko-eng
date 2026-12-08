use ed25519_dalek::{Signer, SigningKey};
use ko_eng_update::{download::{stage, StagedUpdate}, select, transaction::UpdateStore, trial::{host_target, prepare_and_probe, TrialError}};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

fn candidate(version: &Version, target: &str) -> StagedUpdate {
    let bytes = fs::read(env!("CARGO_BIN_EXE_ko-eng")).unwrap();
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let manifest = format!(r#"{{"schema":1,"version":"{version}","assets":[{{"target":"{target}","filename":"ko-eng.exe","bytes":{},"sha256":"{hash}"}}]}}"#, bytes.len());
    let key = SigningKey::from_bytes(&[7;32]); // TEST KEY ONLY; never a release key
    let sig = key.sign(manifest.as_bytes()).to_bytes();
    let asset = select(manifest.as_bytes(), &sig, &key.verifying_key().to_bytes(), &Version::new(0,0,0), target).unwrap().unwrap();
    stage(asset, bytes.as_slice()).unwrap()
}

fn fixture_policy(_: &Path) -> io::Result<()> {
    // Local Cargo-built fixture only. NOT a production signature verifier.
    Ok(())
}

#[test]
fn real_subprocess_probe_leaves_successful_candidate_pending() {
    let root = tempfile::tempdir().unwrap();
    let baseline = Version::new(0,0,0);
    let version = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let store = UpdateStore::open(root.path(), &baseline).unwrap();
    let mut staged = candidate(&version, &host_target());
    assert_eq!(prepare_and_probe(&store, &mut staged, fixture_policy).unwrap(), version);
    let status = store.status().unwrap();
    assert_eq!(status.active, baseline);
    assert_eq!(status.pending, Some(version));
}

#[test]
fn real_subprocess_wrong_version_recovers_old_state() {
    let root = tempfile::tempdir().unwrap();
    let baseline = Version::new(0,0,0);
    let version = Version::new(999,0,0);
    let store = UpdateStore::open(root.path(), &baseline).unwrap();
    let mut staged = candidate(&version, &host_target());
    assert_eq!(prepare_and_probe(&store, &mut staged, fixture_policy), Err(TrialError::Failed));
    let status = store.status().unwrap();
    assert_eq!(status.active, baseline);
    assert_eq!(status.pending, None);
}

#[test]
fn rejected_platform_policy_does_not_activate() {
    let root = tempfile::tempdir().unwrap();
    let baseline = Version::new(0,0,0);
    let version = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let store = UpdateStore::open(root.path(), &baseline).unwrap();
    let mut staged = candidate(&version, &host_target());
    assert_eq!(prepare_and_probe(&store, &mut staged, |_| Err(io::Error::new(io::ErrorKind::PermissionDenied, "fixture"))), Err(TrialError::PlatformRejected));
    assert_eq!(store.status().unwrap().pending, None);
}

#[test]
fn wrong_target_does_not_stage_or_execute() {
    let root = tempfile::tempdir().unwrap();
    let baseline = Version::new(0,0,0);
    let version = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let store = UpdateStore::open(root.path(), &baseline).unwrap();
    let mut staged = candidate(&version, "unsupported-target");
    assert_eq!(prepare_and_probe(&store, &mut staged, |_| panic!("must not execute verifier")), Err(TrialError::WrongTarget));
    assert_eq!(store.status().unwrap().pending, None);
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn installed_standalone_cli_is_replaced_and_reexecuted() {
    use ko_eng_update::standalone_install::install_stopped_cli;
    let root = tempfile::tempdir().unwrap();
    let baseline = Version::new(0,0,0);
    let version = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let app = root.path().join(ko_eng_update::standalone_install::APP);
    fs::write(&app, b"old installation fixture").unwrap();
    let store = UpdateStore::open(root.path(), &baseline).unwrap();
    let mut staged = candidate(&version, &host_target());
    assert_eq!(install_stopped_cli(&store, &mut staged, fixture_policy).unwrap(), version);
    assert_eq!(fs::read(&app).unwrap(), fs::read(env!("CARGO_BIN_EXE_ko-eng")).unwrap());
    assert_eq!(store.status().unwrap().active, version);
    assert_eq!(store.status().unwrap().pending, None);
    assert!(!root.path().join(ko_eng_update::standalone_install::BACKUP).exists());
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn rejected_installed_candidate_restores_previous_file() {
    use ko_eng_update::standalone_install::{install_stopped_cli, InstallError};
    use std::cell::Cell;
    let root = tempfile::tempdir().unwrap();
    let baseline = Version::new(0,0,0);
    let version = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let app = root.path().join(ko_eng_update::standalone_install::APP);
    let original = b"old installation fixture";
    fs::write(&app, original).unwrap();
    let store = UpdateStore::open(root.path(), &baseline).unwrap();
    let mut staged = candidate(&version, &host_target());
    let app_checks = Cell::new(0);
    let policy = |path: &Path| {
        if path.file_name().and_then(|n| n.to_str()) == Some(ko_eng_update::standalone_install::APP) {
            app_checks.set(app_checks.get() + 1);
            if app_checks.get() == 2 {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "injected post-replacement failure"));
            }
        }
        Ok(())
    };
    assert_eq!(install_stopped_cli(&store, &mut staged, policy), Err(InstallError::PlatformRejected));
    assert_eq!(fs::read(&app).unwrap().as_slice(), original);
    assert_eq!(store.status().unwrap().active, baseline);
    assert_eq!(store.status().unwrap().pending, None);
    assert!(!root.path().join(ko_eng_update::standalone_install::BACKUP).exists());
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn interrupted_replacement_recovers_from_backup() {
    use ko_eng_update::standalone_install::recover_interrupted;
    let root = tempfile::tempdir().unwrap();
    let baseline = Version::new(0,0,0);
    let version = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let store = UpdateStore::open(root.path(), &baseline).unwrap();
    store.prepare(&mut candidate(&version, &host_target())).unwrap();
    fs::write(root.path().join(ko_eng_update::standalone_install::BACKUP), b"old").unwrap();
    fs::write(root.path().join(ko_eng_update::standalone_install::APP), b"new").unwrap();
    drop(store);
    let store = UpdateStore::open(root.path(), &baseline).unwrap();
    assert!(recover_interrupted(&store).unwrap());
    assert_eq!(fs::read(root.path().join(ko_eng_update::standalone_install::APP)).unwrap(), b"old");
    assert_eq!(store.status().unwrap().active, baseline);
    assert_eq!(store.status().unwrap().pending, None);
    assert!(!recover_interrupted(&store).unwrap());
}
