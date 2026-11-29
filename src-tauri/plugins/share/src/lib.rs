//! Handing the open entry to the platform's own sharing interface.
//!
//! This exists because Android's WebView does not implement `navigator.share` —
//! Chromium lists the share API among the interfaces it keeps out of WebView
//! (`android_webview/.../not-webview-exposed.txt`, crbug.com/765923) — so the
//! reading screen's share actions cannot be web API calls. Measured on the
//! emulator: `typeof navigator.share` and `typeof navigator.canShare` are both
//! `undefined` in this application's own webview (Chrome 145.0.0.0).
//!
//! The plugin carries one command and no policy: `text` arrives already
//! assembled by the frontend, where the two payload shapes (a link alone, an
//! article with its title and its URL) are stated and tested. All this side
//! knows is `Intent.ACTION_SEND` with a subject and a body.
//!
//! Android only. Every other target compiles the stub below, so `cargo test`,
//! `cargo build` and `npm run dev` are unaffected; the frontend asks
//! `isAndroid()` before offering the actions and never invokes the command
//! where the stub is what would answer.

use serde::Serialize;
use tauri::{
    plugin::{Builder, PluginApi, TauriPlugin},
    AppHandle, Manager, Runtime,
};

#[cfg(target_os = "android")]
use tauri::plugin::PluginHandle;

/// What one share carries.
///
/// `subject` is the title a target may show as the message's subject; `text` is
/// the whole body. Both are required: the frontend decides what a share says, so
/// there is nothing sensible for this side to fill in.
#[derive(Debug, Clone, Serialize)]
pub struct SharePayload {
    pub subject: String,
    pub text: String,
}

/// The platform call, as managed state.
///
/// On Android it holds the handle to the Kotlin plugin; everywhere else it holds
/// nothing and refuses, which is what makes the desktop build compile and keeps
/// an accidental call from doing something surprising.
#[cfg(target_os = "android")]
pub struct Share<R: Runtime>(PluginHandle<R>);

#[cfg(not(target_os = "android"))]
pub struct Share<R: Runtime>(std::marker::PhantomData<fn() -> R>);

impl<R: Runtime> Share<R> {
    /// Hand `payload` to the platform's sharing interface.
    ///
    /// Resolves as soon as the chooser has been started: whether the reader
    /// picks a target is the platform's business, and dismissing the sheet is a
    /// normal outcome rather than an error (see the `entry-sharing` spec).
    pub async fn share(&self, payload: SharePayload) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            self.0
                // `serde_json::Value` rather than `()`: the Kotlin side resolves
                // with no value, and a unit type would make the reply's exact
                // JSON shape load-bearing for no benefit.
                .run_mobile_plugin_async::<serde_json::Value>("shareText", payload)
                .await
                .map(|_| ())
                .map_err(|error| error.to_string())
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = payload;
            Err("sharing is not available on this platform".to_string())
        }
    }
}

/// The one command the frontend calls.
#[tauri::command]
async fn share_text<R: Runtime>(
    app: AppHandle<R>,
    subject: String,
    text: String,
) -> Result<(), String> {
    app.state::<Share<R>>()
        .share(SharePayload { subject, text })
        .await
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("share")
        .invoke_handler(tauri::generate_handler![share_text])
        .setup(|app, api| {
            app.manage(register(api)?);
            Ok(())
        })
        .build()
}

fn register<R: Runtime, C: serde::de::DeserializeOwned>(
    api: PluginApi<R, C>,
) -> Result<Share<R>, Box<dyn std::error::Error>> {
    #[cfg(target_os = "android")]
    {
        Ok(Share(
            api.register_android_plugin("com.mytimeline.share", "SharePlugin")?,
        ))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = api;
        Ok(Share(std::marker::PhantomData))
    }
}
