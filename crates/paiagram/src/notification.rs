// SPDX-License-Identifier: MPL-2.0
//! Notification module for Paiagram

use std::sync::{OnceLock, mpsc};

use egui::*;
use log::{error, info, warn};

static MESSAGE_TX: OnceLock<mpsc::Sender<Message>> = OnceLock::new();

/// A message to display on screen and to display in the app's log.
pub struct Message {
    /// The message's content.
    inner: String,
    /// Remaining seconds to display the message
    rem_secs: f32,
    kind: MessageKind,
}

/// The kind of the message
enum MessageKind {
    Info,
    Warning,
    Error,
    Success,
    Custom(Box<dyn CustomMessage>),
}

pub trait CustomMessage: Send + 'static {
    fn show_ui(&self, ui: &mut Ui);
}

impl Message {
    const MSG_LENGTH_SECS: f32 = 5.0;
    pub fn info(msg: impl ToString) -> Self {
        Self { inner: msg.to_string(), rem_secs: Self::MSG_LENGTH_SECS, kind: MessageKind::Info }
    }
    pub fn warning(msg: impl ToString) -> Self {
        Self { inner: msg.to_string(), rem_secs: Self::MSG_LENGTH_SECS, kind: MessageKind::Warning }
    }
    pub fn error(msg: impl ToString) -> Self {
        Self { inner: msg.to_string(), rem_secs: Self::MSG_LENGTH_SECS, kind: MessageKind::Error }
    }
    pub fn success(msg: impl ToString) -> Self {
        Self { inner: msg.to_string(), rem_secs: Self::MSG_LENGTH_SECS, kind: MessageKind::Success }
    }
    pub fn custom(msg: impl ToString, disp: impl CustomMessage) -> Self {
        Self {
            inner: msg.to_string(),
            rem_secs: Self::MSG_LENGTH_SECS,
            kind: MessageKind::Custom(Box::new(disp)),
        }
    }
    pub fn with_dur_secs(self, dur: f32) -> Self {
        Self { rem_secs: dur, ..self }
    }
    /// Send the message, display it on screen, and log to console.
    /// Silently drops the error message if the receiver is uninitialized (rare) or disconnected
    /// (which means the main thread died... which means there's no value in displaying such a
    /// message to the user).
    pub fn send(self) {
        // FIXME: perhaps factor this to a message macro? Info, warn, and error are called here,
        //        so they don't log the true call site.
        match &self.kind {
            MessageKind::Info | MessageKind::Success | MessageKind::Custom(_) => {
                info!("{}", &self.inner);
            }
            MessageKind::Warning => {
                warn!("{}", &self.inner);
            }
            MessageKind::Error => {
                error!("{}", &self.inner);
            }
        }
        MESSAGE_TX.get().map(|tx| tx.send(self));
    }
}

pub(super) struct Notifications {
    message_rx: mpsc::Receiver<Message>,
    /// Remaining messages.
    messages: Vec<Message>,
}

impl Notifications {
    /// Initialize the struct and setup the message senders
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        MESSAGE_TX.set(tx).expect("Should only initialize once");
        Self { message_rx: rx, messages: Vec::with_capacity(10) }
    }
    pub fn show_ui(&mut self, ui: &mut Ui, dt: f64) {
        self.messages.extend(self.message_rx.try_iter());
        if !self.messages.is_empty() {
            ui.request_repaint();
        }
        self.messages.iter_mut().enumerate().fold(42.0, |offset, (idx, msg)| {
            msg.rem_secs -= dt as f32;
            let area = Area::new(ui.scope_id().with("notifications").with(idx))
                .anchor(Align2::RIGHT_TOP, [-10.0, offset])
                .order(Order::Foreground)
                .show(ui, |ui| {
                    Frame::window(ui.style()).inner_margin(10.0).show(ui, |ui| {
                        ui.set_width(200.0);
                        disp_msg(msg, ui);
                    });
                });
            offset + area.response.rect.height() + 10.0
        });
        self.messages.retain(|msg| msg.rem_secs >= 0.0);
    }
}

fn disp_msg(msg: &Message, ui: &mut Ui) {
    match &msg.kind {
        MessageKind::Info => {
            ui.label(WidgetText::from("Info:").color(Color32::LIGHT_BLUE));
            ui.label(&msg.inner);
        }
        MessageKind::Warning => {
            ui.label(WidgetText::from("Warning:").color(Color32::ORANGE));
            ui.label(&msg.inner);
        }
        MessageKind::Error => {
            ui.label(WidgetText::from("Error:").color(Color32::RED));
            ui.label(&msg.inner);
        }
        MessageKind::Success => {
            ui.label(WidgetText::from("Success:").color(Color32::GREEN));
            ui.label(&msg.inner);
        }
        MessageKind::Custom(disp) => {
            disp.show_ui(ui);
        }
    }
}
