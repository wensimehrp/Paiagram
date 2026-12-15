// SPDX-License-Identifier: MPL-2.0
use std::sync::{OnceLock, mpsc};

use egui::*;

static MESSAGE_TX: OnceLock<mpsc::Sender<Message>> = OnceLock::new();

/// A message to display on screen and to display in the app's log.
pub struct Message {
    /// The message's content.
    inner: String,
    /// How long will it be displayed on screen?
    total_secs: f32,
    /// Remaining seconds to display the message
    rem_secs: f32,
    kind: MessageKind,
}

/// The kind of the message
pub enum MessageKind {
    Info,
    Warn,
    Error,
    Custom(Box<dyn CustomMessage>),
}

pub trait CustomMessage: Send + 'static {
    fn show_ui(&self, ui: &mut Ui);
}

impl Message {
    const MSG_LENGTH_SECS: f32 = 5.0;
    pub fn new(kind: MessageKind, msg: &impl ToString) -> Self {
        Self {
            inner: msg.to_string(),
            total_secs: Self::MSG_LENGTH_SECS,
            rem_secs: Self::MSG_LENGTH_SECS,
            kind,
        }
    }
    pub fn info(msg: &impl ToString) -> Self {
        Self::new(MessageKind::Info, msg)
    }
    pub fn warn(msg: &impl ToString) -> Self {
        Self::new(MessageKind::Warn, msg)
    }
    pub fn error(msg: &impl ToString) -> Self {
        Self::new(MessageKind::Error, msg)
    }
    pub fn custom(msg: &impl ToString, disp: impl CustomMessage) -> Self {
        Self::new(MessageKind::Custom(Box::new(disp)), msg)
    }
    #[must_use]
    pub fn with_dur_secs(self, dur: f32) -> Self {
        Self { total_secs: dur, rem_secs: dur, ..self }
    }
    /// Send the message; display it on screen.
    /// Silently drops the error message if the receiver is uninitialized (rare) or disconnected
    /// (which means the main thread died... which means there's no value in displaying such a
    /// message to the user).
    pub fn send(self) {
        MESSAGE_TX.get().map(|tx| tx.send(self));
    }
}

pub struct Notifications {
    message_rx: mpsc::Receiver<Message>,
    /// Remaining messages.
    messages: Vec<Message>,
}

impl Default for Notifications {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        MESSAGE_TX.set(tx).expect("Should only initialize once");
        Self { message_rx: rx, messages: Vec::with_capacity(10) }
    }
}

impl Notifications {
    /// Display the toast. Part of the implementation is from
    /// https://github.com/urholaukkarinen/egui-toast/blob/main/src/lib.rs
    pub fn show_ui(&mut self, ui: &mut Ui, dt: std::time::Duration) {
        self.messages.extend(self.message_rx.try_iter());
        if !self.messages.is_empty() {
            ui.request_repaint();
        }
        self.messages.iter_mut().enumerate().fold(42.0, |offset, (idx, msg)| {
            msg.rem_secs -= dt.as_secs_f32();
            let area = Area::new(ui.scope_id().with("notifications").with(idx))
                .anchor(Align2::RIGHT_TOP, [-10.0, offset])
                .order(Order::Foreground)
                .show(ui, |ui| {
                    let frame = Frame::window(ui.style()).inner_margin(10.0).show(ui, |ui| {
                        ui.set_width(200.0);
                        disp_msg(msg, ui);
                    });
                    let mut r = frame.response.rect;
                    r.set_top(r.bottom() - 2.0);
                    r.set_right(r.left() + r.width() * msg.rem_secs / msg.total_secs);
                    ui.painter().rect_filled(
                        r,
                        ui.visuals().window_corner_radius,
                        ui.visuals().text_color(),
                    );
                });
            offset + area.response.rect.height() + 10.0
        });
        self.messages.retain(|msg| msg.rem_secs >= 0.0);
    }
}

fn disp_msg(msg: &Message, ui: &mut Ui) {
    let (label, color) = match &msg.kind {
        MessageKind::Info => ("Info", Color32::LIGHT_BLUE),
        MessageKind::Warn => ("Warning", Color32::ORANGE),
        MessageKind::Error => ("Error", Color32::RED),
        MessageKind::Custom(disp) => {
            disp.show_ui(ui);
            return;
        }
    };

    ui.horizontal_top(|ui| {
        ui.label(RichText::new("●").color(color));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).color(color).strong());
            ui.add(Label::new(&msg.inner).wrap());
        });
    });
}
