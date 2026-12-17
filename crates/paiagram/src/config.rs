// SPDX-License-Identifier: MPL-2.0
//! The settings for the app

use std::sync::Arc;

use egui::*;
use log::info;
use paiagram_core::time::TDuration;
use paiagram_i18n::AppLanguage;
use parking_lot::Mutex;

use crate::font::{FONT_DATABASE, load_default_font, load_font_to_egui};
use crate::widgets::DurationDragValue;
use crate::widgets::search::search;

pub(crate) struct Preferences {
    pub dev_mode: bool,
    pub theme_preference: ThemePreference,
    pub language: AppLanguage,
    pub font_name: Arc<Mutex<String>>,
}

impl Preferences {
    pub fn new(ctx: &Context) -> Self {
        paiagram_i18n::init().expect("failed to load translations");
        info!("Loaded translations");
        let font_name = Arc::new(Mutex::new(String::new()));
        let ret = Self {
            theme_preference: ThemePreference::default(),
            dev_mode: cfg!(debug_assertions),
            language: AppLanguage::default(),
            font_name: font_name.clone(),
        };
        #[cfg(target_arch = "wasm32")]
        set_browser_window_bg_color(ctx.theme().default_visuals().window_fill());
        load_default_font(ctx.clone(), font_name.clone());
        ret
    }
}

pub(crate) struct Settings {
    pub repeat_frequency: TDuration,
}

impl Default for Settings {
    fn default() -> Self {
        Self { repeat_frequency: TDuration::from_hms(24, 0, 0) }
    }
}

impl Widget for &mut Preferences {
    fn ui(self, ui: &mut Ui) -> Response {
        Grid::new("preferences grid")
            .min_row_height(24.0)
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Language");
                ComboBox::from_id_salt("language selection")
                    .selected_text(self.language.native_name())
                    .truncate()
                    .show_ui(ui, |ui| {
                        for lang in AppLanguage::ALL {
                            if ui
                                .selectable_value(&mut self.language, *lang, lang.native_name())
                                .changed()
                            {
                                if let Err(error) = paiagram_i18n::set_language(*lang) {
                                    log::error!("Failed to set language: {error}");
                                }
                            }
                        }
                    });
                ui.end_row();
                ui.weak("(Language code)");
                ui.label(if self.language == AppLanguage::Auto {
                    paiagram_i18n::current_language().to_string()
                } else {
                    self.language.lang_code().to_string()
                });
                ui.end_row();
                ui.label("Dark mode");
                ComboBox::from_id_salt("Dark mode")
                    .selected_text(match self.theme_preference {
                        ThemePreference::Dark => "Always dark",
                        ThemePreference::Light => "Always light",
                        ThemePreference::System => "System theme",
                    })
                    .truncate()
                    .show_ui(ui, |ui| {
                        let tp = &mut self.theme_preference;
                        use ThemePreference::*;
                        if ui.selectable_value(tp, Dark, "Always dark").changed()
                            || ui.selectable_value(tp, Light, "Always light").changed()
                            || ui.selectable_value(tp, System, "System theme").changed()
                        {
                            ui.set_theme(self.theme_preference);
                            #[cfg(target_arch = "wasm32")]
                            set_browser_window_bg_color(ui.theme().default_visuals().window_fill());
                        }
                    });
                ui.end_row();
                ui.label("Developer Mode");
                ui.checkbox(&mut self.dev_mode, "");
                ui.end_row();
                if cfg!(debug_assertions) && self.dev_mode {
                    ui.label(RichText::new("Trigger panic").color(Color32::RED));
                    if ui.button("Trigger").clicked() {
                        panic!("Manually triggered panic.");
                    }
                    ui.end_row();
                }
                ui.label("Font");
                ComboBox::from_id_salt("font selection")
                    .selected_text(
                        self.font_name.try_lock().map_or_else(|| "".to_string(), |s| s.clone()),
                    )
                    .height(300.0)
                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                    .show_ui(ui, |ui| {
                        let query_id = ui.scope_id().with("query text");
                        let candidate_id = ui.scope_id().with("query candidates");
                        let mut query: String =
                            ui.data_mut(|w| w.remove_temp(query_id)).unwrap_or_default();
                        let mut matches: Vec<usize> =
                            ui.data_mut(|w| w.remove_temp(candidate_id)).unwrap_or_default();
                        if ui.text_edit_singleline(&mut query).changed() {
                            matches.clear();
                            matches.extend(search(
                                &query,
                                FONT_DATABASE
                                    .read()
                                    .faces()
                                    .map(|face| face.post_script_name.as_str()),
                                100,
                            ));
                        }
                        ScrollArea::vertical().show(ui, |ui| {
                            for (idx, face) in FONT_DATABASE.read().faces().enumerate() {
                                if matches.binary_search(&idx).is_err() {
                                    continue;
                                }
                                let face_name = face.post_script_name.as_str();
                                if ui.button(face_name).clicked() {
                                    load_font_to_egui(
                                        face.id,
                                        ui.ctx().clone(),
                                        self.font_name.clone(),
                                        ui.fonts(|r| r.definitions().clone()),
                                    );
                                }
                            }
                        });
                        ui.data_mut(|w| w.insert_temp(query_id, query));
                        ui.data_mut(|w| w.insert_temp(candidate_id, matches));
                    });
                ui.end_row();
                ui.label("No. of threads");
                ui.label(rayon::current_num_threads().to_string());
            })
            .response
    }
}

/// Set the background colour to match the current theme
/// This is totally optional... I'm only doing so because this affects
/// one of my browser extensions: https://github.com/atbc-org/
#[cfg(target_arch = "wasm32")]
fn set_browser_window_bg_color(fill: Color32) -> Option<()> {
    let [r, g, b, a] = fill.to_array();
    #[cfg(target_arch = "wasm32")]
    web_sys::window()?
        .window()
        .document()?
        .query_selector("body")
        .ok()??
        .set_attribute(
            "style",
            &format!("background-color: #{r:02X}{g:02X}{b:02X}{a:02X} !important;"),
        )
        .ok()?;
    Some(())
}

impl Widget for &mut Settings {
    fn ui(self, ui: &mut Ui) -> Response {
        Grid::new("settings grid")
            .min_row_height(24.0)
            .num_columns(2)
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.label("Repeat Frequency");
                ui.add(DurationDragValue(&mut self.repeat_frequency));
                ui.end_row();
            })
            .response
    }
}
