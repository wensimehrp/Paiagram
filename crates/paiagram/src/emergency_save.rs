// SPDX-License-Identifier: MPL-2.0
use std::panic::{self, PanicHookInfo};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use log::error;
use paiagram_core::{SaveData, WORLD_BACKUP, World};

/// Set up the emergency save pipeline
pub fn setup_emergency_save() {
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        _setup_emergency_save(info);
        default_hook(info);
    }));
}

fn _setup_emergency_save(panic_info: &PanicHookInfo<'_>) {
    error!("An unexpected error occurred. The app has panicked and crashed.");
    error!("Panic info: {:?}", panic_info);

    let Some(world_guard) = WORLD_BACKUP.load_full() else {
        error!("Failed to create backup: no world stored in backup");
        #[cfg(target_arch = "wasm32")]
        show_panic_page(panic_info, "Failed to create emergency save: no world stored in backup");
        return;
    };

    let world: &World = &world_guard;
    error!("Attempting to create emergency save...");

    #[allow(unused_mut)]
    let mut save = SaveData::from(world.clone());

    #[cfg(target_arch = "wasm32")]
    {
        use paiagram_rw::ExportObject;
        let filename = format!(
            "paiagram-emergency-{}.{}",
            jiff::Timestamp::now().to_string().replace(':', "-"),
            save.extension(),
        );
        let save_result = match save.write_to_vec(save.default_buf()) {
            Ok(bytes) => match paiagram_rw::save::download_file(&filename, &bytes) {
                Ok(()) => {
                    error!("Emergency save downloaded as `{filename}`");
                    format!("Emergency save downloaded as `{filename}`")
                }
                Err(e) => {
                    error!("Failed to download emergency save: {e:?}");
                    format!("Failed to download emergency save: {e:?}")
                }
            },
            Err(e) => {
                error!("Failed to serialize emergency save: {e}");
                format!("Failed to serialize emergency save: {e}")
            }
        };
        show_panic_page(panic_info, &save_result);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        use paiagram_rw::{SaveCategory, WriteResult};
        let (tx, rx) = std::sync::mpsc::channel();

        SaveCategory::Emergency.save(save, tx);
        match rx.recv_timeout(std::time::Duration::from_secs(30)) {
            Ok(result) => match result {
                WriteResult::Aborted => error!("Write was aborted"),
                WriteResult::Error(e) => error!("Error while writing file: {}", e),
                WriteResult::Success(path) => {
                    error!("Successfully wrote to `{}`", path.display());
                    show_dialog(&path);
                }
            },
            Err(e) => {
                error!("Failed to save file: {}", e)
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn show_panic_page(panic_info: &PanicHookInfo<'_>, save_result: &str) -> Option<()> {
    web_sys::window()?.document()?.body()?.set_inner_html(&format!(
        "<div class=\"centered\"><p>The app has crashed.</p><p>{}</p><p>{}</p></div>",
        html_escape(&panic_info.to_string()),
        html_escape(save_result),
    ));
    Some(())
}

#[cfg(target_arch = "wasm32")]
fn html_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

#[cfg(not(target_arch = "wasm32"))]
fn show_dialog(path: &Path) {
    let desc =
        format!("The app has crashed. An emergency save at {} has been created.", path.display());
    rfd::MessageDialog::new()
        .set_title("Emergency Save")
        .set_description(desc)
        .set_level(rfd::MessageLevel::Error)
        .show();
}
