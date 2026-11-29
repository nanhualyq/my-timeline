//! `adb` wrapper that answers one question the way `tauri android dev` needs it.
//!
//! cargo-mobile2's `Device::wait_device_boot` waits for
//! `adb shell getprop init.svc.bootanim` to print exactly `stopped`, and loops
//! forever otherwise. Emulator images with `debug.sf.nobootanimation=1` never
//! start that service, so the property reads empty and `tauri android dev` hangs
//! after the Gradle build, before `adb install`. See AGENTS.md.
//!
//! Installed by `scripts/android-sdk-shim.sh` as `adb.exe` inside a shadow SDK's
//! `platform-tools`, next to the real binary renamed `adb-real.exe`. Every other
//! invocation, including the stdout/stderr and exit code, is forwarded verbatim;
//! only an *empty* boot-animation reading is turned into `stopped`.

use std::process::{exit, Command};

const BOOTANIM_QUERY: [&str; 3] = ["shell", "getprop", "init.svc.bootanim"];

fn real_adb() -> std::path::PathBuf {
    // Resolved from our own path so the shim needs no configuration and no PATH.
    let mut path = std::env::current_exe().expect("adb-shim: cannot resolve own path");
    path.set_file_name("adb-real.exe");
    path
}

/// `adb [-s <serial>] shell getprop init.svc.bootanim`, i.e. the query with any
/// options the caller prefixed. Deliberately narrow: nothing else is intercepted.
fn is_bootanim_query(args: &[String]) -> bool {
    args.windows(BOOTANIM_QUERY.len())
        .any(|window| window.iter().map(String::as_str).eq(BOOTANIM_QUERY))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let real = real_adb();

    if is_bootanim_query(&args) {
        if let Ok(output) = Command::new(&real).args(&args).output() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if output.status.success() && stdout.trim().is_empty() {
                println!("stopped");
                exit(0);
            }
            print!("{stdout}");
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
            exit(output.status.code().unwrap_or(1));
        }
    }

    let status = Command::new(&real).args(&args).status().unwrap_or_else(|err| {
        eprintln!("adb-shim: cannot run {}: {err}", real.display());
        exit(127);
    });
    exit(status.code().unwrap_or(1));
}
