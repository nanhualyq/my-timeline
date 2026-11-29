const COMMANDS: &[&str] = &["share_text"];

fn main() {
    // The Android path is the only native side this plugin has: the platform
    // call it wraps (`Intent.ACTION_SEND`) does not exist elsewhere, and the
    // desktop build compiles the stub in `src/lib.rs` instead.
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
