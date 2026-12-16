// SPDX-License-Identifier: Apache-2.0

use tauri::Runtime;
use tauri::plugin::{Builder, TauriPlugin};

#[cfg(target_os = "android")]
pub struct Scanner<R: Runtime>(tauri::plugin::PluginHandle<R>);

#[cfg(target_os = "android")]
#[derive(serde::Deserialize)]
pub struct Scan {
    pub text: Option<String>,
    pub device: String,
}

#[cfg(target_os = "android")]
impl<R: Runtime> Scanner<R> {
    /// Opens the local camera and returns a QR payload, or None if cancelled.
    ///
    /// # Errors
    /// Fails if the camera or scanner is unavailable.
    pub async fn scan(&self, prompt: &str) -> Result<Scan, String> {
        self.0
            .run_mobile_plugin_async("scan", serde_json::json!({ "prompt": prompt }))
            .await
            .map_err(|_| "Camera unavailable.".into())
    }
}

/// Registers the native Android scanner.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("meltemi-qr-scanner")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                app.manage(Scanner(api.register_android_plugin(
                    "dev.meltemi.qrscanner",
                    "ScannerPlugin",
                )?));
            }
            #[cfg(not(target_os = "android"))]
            let _ = (app, api);
            Ok(())
        })
        .build()
}
