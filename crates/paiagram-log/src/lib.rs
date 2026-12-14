// SPDX-License-Identifier: MPL-2.0
#![doc = include_str!("../README.md")]

use log::kv::Key;
use log::{Level, LevelFilter, Log, Metadata, Record};
mod toast;
pub use toast::*;

/// The logger used in Paiagram. See crate README for more details.
struct Logger {
    #[cfg(not(target_arch = "wasm32"))]
    inner: env_logger::Logger,
    #[cfg(target_arch = "wasm32")]
    inner: eframe::WebLogger,
}

/// Initialize the logger.
/// # Panics
/// Panics if called twice.
pub fn init() {
    #[cfg(not(target_arch = "wasm32"))]
    let inner = env_logger::Builder::from_default_env().build();
    #[cfg(not(target_arch = "wasm32"))]
    let level = inner.filter().max(LevelFilter::Info);

    #[cfg(target_arch = "wasm32")]
    let inner = eframe::WebLogger::new(LevelFilter::Debug);
    #[cfg(target_arch = "wasm32")]
    let level = LevelFilter::Debug;

    log::set_boxed_logger(Box::new(Logger { inner }))
        .expect("logger should only be initialized once");
    log::set_max_level(level);
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.inner.enabled(metadata)
    }

    fn log(&self, record: &Record) {
        if self.inner.enabled(record.metadata()) {
            self.inner.log(record);
        }

        let kv = record.key_values();
        if let Some(val) = kv.get(Key::from_str_static("ui"))
            && val.to_bool() == Some(true)
        {
            let msg = record.args().to_string();
            let kind = match record.level() {
                Level::Error => MessageKind::Error,
                Level::Warn => MessageKind::Warn,
                Level::Info => MessageKind::Info,
                Level::Debug | Level::Trace => return,
            };
            Message::new(kind, &msg).send();
        }
    }

    fn flush(&self) {
        self.inner.flush();
    }
}
