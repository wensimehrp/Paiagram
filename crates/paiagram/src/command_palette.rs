use ecow::EcoString;
use egui::*;
use paiagram_core::{RouteKey, ServiceClassKey, StationKey, TripKey};
use paiagram_i18n::tr;

use super::UiTile;
use crate::App;
use crate::tiles::all_tiles::*;
use crate::widgets::search::build_matcher;

#[derive(Default)]
pub(crate) struct CommandPalette {
    pub visible: bool,
    query: String,
    matched: Vec<(EcoString, MatchedType)>,
    selected_alternative: usize,
}

#[derive(Clone, Copy)]
enum MatchedType {
    Route(RouteKey),
    Station(StationKey),
    Trip(TripKey),
    Tile(fn() -> UiTile),
    ServiceClass(ServiceClassKey),
    LoadOuDiaSecond,
}

impl CommandPalette {
    fn clear(&mut self) {
        self.visible = false;
        self.query.clear();
        self.matched.clear();
        self.selected_alternative = 0;
    }
    pub(crate) fn show(&mut self, ctx: &Context, app: &mut App) {
        puffin::profile_function!();
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P)) {
            self.visible.toggle();
        }
        if !self.visible {
            self.clear();
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.visible = false;
        }

        let screen_rect = ctx.content_rect();
        let width = 400.0.at_most(screen_rect.width());
        let max_height = 320.0.at_most(screen_rect.height());

        Window::new("Command Palette")
            .fixed_pos(screen_rect.center() - 0.5 * max_height * Vec2::Y)
            .fixed_size([width, max_height])
            .pivot(Align2::CENTER_TOP)
            .resizable(false)
            .scroll(false)
            .title_bar(false)
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                Frame::window(ui.style())
                    .inner_margin(4)
                    .corner_radius(ui.visuals().widgets.active.corner_radius + 4)
                    .show(ui, |ui| self.window_content_ui(ui, app));
                if self.visible
                    && let Some(Some(click_pos)) =
                        ui.input(|r| r.pointer.any_click().then_some(r.pointer.interact_pos()))
                    && !ui.min_rect().contains(click_pos)
                {
                    self.visible.toggle();
                };
            });
    }

    fn window_content_ui(&mut self, ui: &mut Ui, app: &mut App) {
        let enter_pressed = ui.input_mut(|i| i.consume_key(Default::default(), Key::Enter));
        let text_response = ui.add(
            TextEdit::singleline(&mut self.query)
                .desired_width(f32::INFINITY)
                .lock_focus(true)
                .hint_text("Perform an action..."),
        );
        text_response.request_focus();
        let scroll_to_selected_alternative = if text_response.changed() {
            self.selected_alternative = 0;
            true
        } else {
            false
        };

        #[rustfmt::skip]
        let panel_info: [(EcoString, MatchedType); 4] = [
            (tr!("tile-start").into(),       MatchedType::Tile(|| UiTile::Start(StartTile::default())),),
            (tr!("tile-config").into(),      MatchedType::Tile(|| UiTile::Config(ConfigTile)),),
            (tr!("tile-graph").into(),       MatchedType::Tile(|| UiTile::Map(MapTile::default()))),
            ("Load OuDiaSecond".into(),      MatchedType::LoadOuDiaSecond),
        ];

        #[rustfmt::skip]
        let candidates_iter = panel_info
            .into_iter()
            .chain(app.trips.iter().map(|(k, v)| (v.name.clone(), MatchedType::Trip(*k))))
            .chain(app.stations.iter().map(|(k, v)| (v.name.clone(), MatchedType::Station(*k))))
            .chain(app.routes.iter().map(|(k, v)| (v.name.clone(), MatchedType::Route(*k))))
            .chain(app.service_classes.iter().map(|(k, v)| (v.name.clone(), MatchedType::ServiceClass(*k))),);

        if text_response.changed() {
            self.matched.clear();
            let matcher = build_matcher(&self.query);
            let extender = candidates_iter.filter(|(n, _)| matcher.is_match(n.as_str())).take(100);
            self.matched.extend(extender)
        }

        let Some(item) = ScrollArea::vertical()
            .auto_shrink([false, true])
            .show(ui, |ui| self.alternatives_ui(ui, enter_pressed, scroll_to_selected_alternative))
            .inner
        else {
            return;
        };

        if let Some((tile, callback)) = match item {
            MatchedType::Route(k) => Some((UiTile::Marey(MareyTile::new(k)), None)),
            MatchedType::Station(_k) => None,
            MatchedType::Trip(k) => Some((UiTile::Trip(TripTile::new(k)), None)),
            MatchedType::Tile(f) => Some((f(), None)),
            MatchedType::ServiceClass(key) => Some((
                UiTile::ServiceClasses(ServiceClassesTile::default()),
                Some(Box::new(move |tile: &mut UiTile| {
                    let UiTile::ServiceClasses(tile) = tile else { return };
                    tile.selected_class = Some(key)
                }) as _),
            )),
            MatchedType::LoadOuDiaSecond => {
                // TODO
                None
            }
        } {
            app.open_or_focus(tile, None, callback);
        }
        self.clear();
    }

    fn alternatives_ui(
        &mut self,
        ui: &mut Ui,
        enter_pressed: bool,
        mut scroll_to_selected_alternative: bool,
    ) -> Option<MatchedType> {
        puffin::profile_function!();
        let mut ret: Option<MatchedType> = None;
        scroll_to_selected_alternative |=
            ui.input(|i| i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowDown));

        let item_height = 24.0;
        let mut num_alternatives: usize = 0;

        for (i, (name, matched_type)) in self.matched.iter().enumerate() {
            let selected = i == self.selected_alternative;
            let response = ui.add_sized(
                vec2(ui.available_width(), item_height),
                Button::new(name.as_str()).right_text(match matched_type {
                    MatchedType::Route(_) => "(Route)",
                    MatchedType::Station(_) => "(Station)",
                    MatchedType::Trip(_) => "(Trip)",
                    MatchedType::Tile(_) => "(Tile)",
                    _ => "(Action)",
                }),
            );
            if response.clicked() {
                ret = Some(*matched_type);
            }
            if selected {
                ui.painter().rect_filled(
                    response.rect.expand(1.0),
                    ui.visuals().widgets.active.corner_radius,
                    ui.visuals().selection.bg_fill.gamma_multiply(0.5),
                );

                if enter_pressed {
                    ret = Some(*matched_type);
                }

                if scroll_to_selected_alternative {
                    ui.scroll_to_rect(response.rect, None);
                }
            }
            num_alternatives += 1;
        }

        if num_alternatives == 0 {
            ui.weak("Nothing matched...");
        }

        self.selected_alternative = self.selected_alternative.saturating_sub(
            ui.input_mut(|i| i.count_and_consume_key(Default::default(), Key::ArrowUp)),
        );
        self.selected_alternative = self.selected_alternative.saturating_add(
            ui.input_mut(|i| i.count_and_consume_key(Default::default(), Key::ArrowDown)),
        );

        self.selected_alternative =
            self.selected_alternative.clamp(0, num_alternatives.saturating_sub(1));

        ret
    }
}
