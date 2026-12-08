use ko_eng_update::{download::check, trial::host_target};
use semver::Version;
use std::process::ExitCode;

fn decode_key(raw: &str) -> Option<[u8;32]> {
    if raw.len()!=64 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let mut key=[0;32];
    for (i,b) in key.iter_mut().enumerate() { *b=u8::from_str_radix(&raw[i*2..i*2+2],16).ok()?; }
    Some(key)
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    #[cfg(all(debug_assertions, any(windows, target_os = "macos")))]
    if let [command, pid, version] = args.as_slice() {
        if command != "--handoff-probe" { return ExitCode::from(2); }
        let (Ok(pid), Ok(version)) = (pid.parse::<u32>(), Version::parse(version)) else { return ExitCode::from(2); };
        if version.to_string() != env!("CARGO_PKG_VERSION") { return ExitCode::from(2); }
        return match ko_eng_update::parent_ipc::ParentExit::open(pid)
            .and_then(|parent| ko_eng_update::standalone_install::probe_parent_handoff(parent, &version)) {
            Ok(_child) => ExitCode::SUCCESS,
            Err(e) => { eprintln!("Handoff probe failed: {e}"); ExitCode::from(2) }
        };
    }
    let [command, version] = args.as_slice() else { return ExitCode::from(2); };
    if command!="--check" { return ExitCode::from(2); }
    let Ok(installed)=Version::parse(version) else { return ExitCode::from(2); };
    // Build-time trusted key only. Never accept a key from arguments, files or network.
    let Some(key)=option_env!("KO_ENG_UPDATE_PUBLIC_KEY").and_then(decode_key) else {
        eprintln!("Release public key not configured.");
        return ExitCode::from(4);
    };
    match check(&key,&installed,&host_target()) {
        Ok(Some(version)) => { println!("Available: {version}"); ExitCode::from(1) }
        Ok(None) => { println!("No newer signed release."); ExitCode::SUCCESS }
        Err(error) => { eprintln!("Update check failed: {error:?}"); ExitCode::from(2) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn strict_key_format() {
        assert_eq!(decode_key(&"ab".repeat(32)),Some([0xab;32]));
        assert_eq!(decode_key("invalid"),None);
        assert_eq!(decode_key(&"zz".repeat(32)),None);
        assert_eq!(decode_key(&"+1".repeat(32)),None);
    }
}
