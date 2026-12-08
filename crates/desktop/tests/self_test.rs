use std::process::Command;
#[test]
fn self_test_checks_version() {
    let app=env!("CARGO_BIN_EXE_ko-eng-desktop");
    assert!(Command::new(app).args(["--update-self-test",env!("CARGO_PKG_VERSION")]).status().unwrap().success());
    assert!(!Command::new(app).args(["--update-self-test","999.0.0"]).status().unwrap().success());
}
