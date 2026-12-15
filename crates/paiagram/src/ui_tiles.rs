use egui::*;
use egui_tiles::{
    Behavior, ContainerKind, SimplificationOptions, TabState, Tile as EguiTile, TileId, Tiles,
    Tree, UiResponse,
};
use serde::{Deserialize, Serialize};

use crate::tiles::Tile;
use crate::tiles::all_tiles::*;
use crate::{App, UiTile, for_all_tiles};

#[derive(Serialize, Deserialize)]
pub struct UiTiles {
    pub tree: Tree<UiTile>,
    pub maximized: Option<TileId>,
}

impl UiTiles {
    pub fn open_or_focus(
        &mut self,
        mut tile: UiTile,
        open_in: Option<TileId>,
        callback: Option<Box<dyn FnOnce(&mut UiTile)>>,
    ) {
        let _tile_id = if let Some(tile_id) = self.tree.tiles.find_pane(&tile) {
            // Tile already exists -> focus the tile.
            self.tree.make_active(|id, _| id == tile_id);
            self.tree.set_visible(tile_id, true);
            if let Some(callback) = callback
                && let Some(EguiTile::Pane(pane)) = self.tree.tiles.get_mut(tile_id)
            {
                callback(pane);
            }
            tile_id
        } else if let Some(container_id) = open_in
            && let Some(EguiTile::Container(container)) = self.tree.tiles.get(container_id)
            && container.kind() == ContainerKind::Tabs
        {
            // Tile does not exist -> Add the tile to the specified tab group.
            if let Some(callback) = callback {
                callback(&mut tile);
            }
            let new_id = self.tree.tiles.insert_pane(tile);
            if let Some(EguiTile::Container(container)) = self.tree.tiles.get_mut(container_id) {
                container.add_child(new_id);
            }
            self.tree.make_active(|id, _| id == new_id);
            new_id
        } else {
            // Tile does not exist; didn't specify a tab group -> Add tile to current focused group.
            if let Some(callback) = callback {
                callback(&mut tile);
            }
            self.push_to_focused_leaf(tile)
        };
    }
    fn push_to_focused_leaf(&mut self, new_pane: UiTile) -> TileId {
        let new_id = self.tree.tiles.insert_pane(new_pane);

        // Try to add it to the same container that is currently focused
        if let Some(&active_id) = self.tree.active_tiles().last()
            && let Some(parent_id) = self.tree.tiles.parent_of(active_id)
            && let Some(EguiTile::Container(container)) = self.tree.tiles.get_mut(parent_id)
            && container.kind() == ContainerKind::Tabs
        {
            container.add_child(new_id);
            self.tree.make_active(|id, _| id == new_id);
            return new_id;
        }

        // Fallback: create a new top-level container
        let old_root = self.tree.root;
        let tiles_id = if let Some(old_root) = old_root {
            self.tree.tiles.insert_tab_tile(vec![old_root, new_id])
        } else {
            self.tree.tiles.insert_tab_tile(vec![new_id])
        };
        self.tree.root = Some(tiles_id);
        self.tree.make_active(|id, _| id == new_id);
        new_id
    }
}

impl Default for UiTiles {
    fn default() -> Self {
        Self {
            tree: Tree::new_tabs(Id::unique("main"), vec![
                UiTile::Start(StartTile::default()),
                UiTile::Config(ConfigTile),
            ]),
            maximized: None,
        }
    }
}

pub struct TileViewer<'a> {
    pub app: &'a mut App,
}

impl<'w> Behavior<UiTile> for TileViewer<'w> {
    fn tab_title_for_pane(&mut self, pane: &UiTile) -> egui::WidgetText {
        for_all_tiles!(pane, p, p.title(self.app))
    }
    fn pane_ui(&mut self, ui: &mut Ui, _tile_id: TileId, tile: &mut UiTile) -> UiResponse {
        for_all_tiles!(tile, t, t.main_display(self.app, ui));
        UiResponse::None
    }

    fn resize_stroke(&self, ui: &Ui, resize_id: Id, resize_state: HighlightState) -> Stroke {
        ui.resize_line_stroke(resize_id, resize_state, ui.visuals().noninteractive().bg_stroke)
    }

    fn tab_ui(
        &mut self,
        tiles: &mut Tiles<UiTile>,
        ui: &mut Ui,
        id: Id,
        tile_id: TileId,
        state: &TabState,
    ) -> Response {
        let text = self.tab_title_for_tile(tiles, tile_id);
        let close_btn_size = Vec2::splat(self.close_button_outer_size());
        let close_btn_left_padding = 4.0;
        let font_id = TextStyle::Button.resolve(ui.style());
        const TAB_MIN_WIDTH: f32 = 85.0;

        // measure the sizes...
        let galley = text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font_id);

        let x_margin = 15.0;

        let button_width = galley.size().x
            + 2.0 * x_margin
            + f32::from(state.closable) * (close_btn_left_padding + close_btn_size.x);
        let button_width = button_width.at_least(TAB_MIN_WIDTH);
        let (_, tab_rect) = ui.allocate_space(vec2(button_width, ui.available_height()));

        let tab_response =
            ui.interact(tab_rect, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab);

        // A bare `Ui::interact` reports nothing about itself, so without this a tab is an unnamed
        // blob to screen readers, and cannot be found by name from `egui_kittest`.
        //
        // Deliberately outside the `is_rect_visible` check below: a tab scrolled out of the tab
        // bar is still a tab.
        tab_response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), state.active, galley.text())
        });

        let stroke = ui.visuals().noninteractive().bg_stroke;
        let bg_color = self.tab_bg_color(ui.visuals(), tiles, tile_id, state);
        ui.painter().rect_filled(tab_rect, 0.0, bg_color);
        ui.painter().vline(tab_rect.right() - stroke.width / 2.0, tab_rect.y_range(), stroke);
        if !state.active {
            let y = tab_rect.bottom() - stroke.width / 2.0;
            ui.painter().hline(tab_rect.x_range(), y, stroke);
        }

        // Show a gap when dragged
        if ui.is_rect_visible(tab_rect) && !state.is_being_dragged {
            // Prepare title's text for rendering
            let text_color = self.tab_text_color(ui.visuals(), tiles, tile_id, state);
            let text_position = egui::Align2::LEFT_CENTER
                .align_size_within_rect(galley.size(), tab_rect.shrink(x_margin))
                .min;

            // Render the title
            ui.painter().galley(text_position, galley, text_color);

            // Conditionally render the close button
            if state.closable {
                let close_btn_rect = egui::Align2::RIGHT_CENTER
                    .align_size_within_rect(close_btn_size, tab_rect.shrink(x_margin));

                // Allocate
                let close_btn_id = ui.auto_id_with("tab_close_btn");
                let close_btn_response = ui
                    .interact(close_btn_rect, close_btn_id, Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::Default);

                close_btn_response
                    .widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Close"));

                let visuals = ui.style().interact(&close_btn_response);

                // Scale based on the interaction visuals
                let rect = close_btn_rect
                    .shrink(self.close_button_inner_margin())
                    .expand(visuals.expansion);
                let stroke = visuals.fg_stroke;

                // paint the crossed lines
                ui.painter() // paints \
                    .line_segment([rect.left_top(), rect.right_bottom()], stroke);
                ui.painter() // paints /
                    .line_segment([rect.right_top(), rect.left_bottom()], stroke);

                if close_btn_response.clicked()
                    || tab_response.clicked_by(egui::PointerButton::Middle)
                {
                    tiles.remove(tile_id);
                }
            }
        }

        tab_response
    }
    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            prune_empty_tabs: true,
            prune_empty_containers: true,
            prune_single_child_tabs: false,
            prune_single_child_containers: true,
            all_panes_must_have_tabs: true,
            join_nested_linear_containers: true,
            flatten_tabs_in_tabs: true,
        }
    }
    fn is_tab_closable(&self, tiles: &Tiles<UiTile>, tile_id: TileId) -> bool {
        match tiles.get(tile_id) {
            None => false,
            Some(EguiTile::Container(_)) => false,
            Some(EguiTile::Pane(UiTile::Start(_))) => false,
            Some(EguiTile::Pane(_)) => true,
        }
    }
    fn tab_bar_trailing_ui(
        &mut self,
        _tiles: &Tiles<UiTile>,
        ui: &mut Ui,
        tile_id: TileId,
        _tabs: &egui_tiles::Tabs,
    ) {
        let stroke = ui.visuals().noninteractive().bg_stroke;
        let y = ui.available_rect_before_wrap().bottom();
        ui.painter().hline(
            ui.available_rect_before_wrap().x_range(),
            y - stroke.width / 2.0,
            stroke,
        );
        ui.add_space(5.0);
        ui.spacing_mut().button_padding = Vec2::ZERO;
        let resp = ui.add_sized(
            Vec2::splat(20.0),
            Button::new(Atom::paint(Vec2::splat(10.0), |ui, args| {
                let fill = ui.visuals().text_color();
                let stroke = Stroke::new(1.2, fill);
                let rect = args.rect;
                ui.painter().line_segment([rect.left_center(), rect.right_center()], stroke);
                ui.painter().line_segment([rect.center_top(), rect.center_bottom()], stroke);
            })),
        );
        Popup::menu(&resp).show(|ui| {
            ScrollArea::vertical().show(ui, |ui| {
                self.trailing_button_inner(ui, tile_id);
            })
        });
    }
    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        28.0
    }
}

impl<'a> TileViewer<'a> {
    fn trailing_button_inner(&mut self, ui: &mut Ui, open_in: TileId) {
        #[rustfmt::skip]
        let tiles: [(_, fn() -> UiTile); 6] = [
            ("Intervals",       || IntervalsTile::default().into()),
            ("Service Classes", || ServiceClassesTile::default().into()),
            ("Map",             || MapTile::default().into()),
            ("Extension",       || ExtensionTile::default().into()),
            ("Config",          || ConfigTile.into()),
            ("Trip",            || TripTile::default().into()),
        ];
        for (text, tile) in tiles {
            if ui.button(text).clicked() {
                self.app.open_or_focus(tile(), Some(open_in), None);
            }
        }
        if self.app.preferences.dev_mode && ui.button("Profiler").clicked() {
            self.app.open_or_focus(ProfilerTile, Some(open_in), None);
        }
        ScrollArea::vertical().show_rows(
            ui,
            ui.spacing().interact_size.y,
            self.app.routes.len(),
            |ui, range| {
                for (route_key, info) in &self.app.routes.skip(range.start).take(range.count()) {
                    ui.menu_button(info.name.as_str(), |ui| {
                        if ui.button("Graph").clicked() {
                            self.app.open_or_focus(MareyTile::new(*route_key), Some(open_in), None);
                        }
                        if ui.button("Route Timetable").clicked() {
                            self.app.open_or_focus(
                                RouteTimetableTile::new(*route_key),
                                Some(open_in),
                                None,
                            );
                        }
                    });
                }
            },
        );
    }
}
