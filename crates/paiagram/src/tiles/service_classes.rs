use std::collections::HashMap;

use egui::*;
use paiagram_core::trip::TravelMode;
use paiagram_core::{
    Key, Memo, MemoMapExt, ServiceClass, ServiceClassCache, ServiceClassKey, StrokeStyle,
};
use serde::{Deserialize, Serialize};

use super::Tile;
use crate::App;
use crate::tiles::trip::TripTile;

#[derive(Default, Clone, Serialize, Deserialize)]
pub(crate) struct ServiceClassesTile {
    #[serde(skip)]
    pub selected: Option<ServiceClassKey>,
    #[serde(skip)]
    edit_buf: Option<String>,
}

impl PartialEq for ServiceClassesTile {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Tile for ServiceClassesTile {
    const NAME: &'static str = "Service Classes";
    fn main_display(&mut self, app: &mut App, ui: &mut Ui) {
        puffin::profile_function!();
        let class_trip_count = app.trips.iter().fold(
            HashMap::with_capacity(app.service_classes.len()),
            |mut map, (_, trip)| {
                *map.entry(trip.service_class).or_insert(0) += 1;
                map
            },
        );

        Panel::left("service classes left panel").show(ui, |ui| {
            puffin::profile_scope!("service_class_list");
            let spacing = ui.spacing().interact_size.y;
            let rows = app.service_classes.len() + 1;
            let scroll_area = ScrollArea::vertical().auto_shrink(false);
            ui.with_layout(Layout::top_down_justified(Align::Center), |ui| {
                if let Some(new_class_buf) = self.edit_buf.as_mut() {
                    ui.text_edit_singleline(new_class_buf);
                    let resp = ui.button("Finish");
                    if !resp.clicked() {
                        return;
                    }
                    if new_class_buf.is_empty() {
                        self.edit_buf = None;
                        return;
                    }
                    let _ = app.mutate(|mut world| {
                        world.service_classes.insert_new(
                            ServiceClassKey::new(),
                            ServiceClass {
                                name: new_class_buf.clone().into(),
                                style: StrokeStyle::default(),
                            },
                        );
                        Ok(world)
                    });
                    self.edit_buf = None;
                } else if ui.button("New Service Class").clicked() {
                    self.edit_buf = Some(String::with_capacity(20));
                }
            });
            scroll_area.show_rows(ui, spacing, rows, |ui, row_range| {
                let entries =
                    app.service_classes.iter().skip(row_range.start).take(row_range.count());
                ui.with_layout(Layout::top_down_justified(egui::Align::Min), |ui| {
                    self.selected = entries.fold(self.selected, |state, (&key, service_class)| {
                        let (stroke_atom, name_atom) = service_class_button_atoms(service_class);
                        Button::selectable(
                            state == Some(key),
                            (
                                stroke_atom,
                                name_atom.atom_grow(true).atom_shrink(true),
                                class_trip_count
                                    .get(&Some(key))
                                    .copied()
                                    .unwrap_or(0)
                                    .to_string()
                                    .atom_align(Align2::RIGHT_CENTER),
                            ),
                        )
                        .truncate()
                        .atom_ui(ui)
                        .clicked()
                        .then_some(key)
                        .or(state)
                    })
                });
            });
        });

        CentralPanel::default_margins().show(ui, |ui| {
            puffin::profile_scope!("service_class_details");
            let Some(selected_class_key) = self.selected else {
                ui.centered_and_justified(|ui| ui.heading("Nothing focused"));
                return;
            };
            let Some(selected_class) = app.service_classes.get(&selected_class_key) else {
                ui.centered_and_justified(|ui| ui.heading("Service class does not exist"));
                return;
            };
            ui.heading(selected_class.name.as_str());
            Grid::new(selected_class.name.as_str()).num_columns(2).show(ui, |ui| {
                ui.label("Creation time");
                let time_string = jiff::ZonedDateTime::try_from(selected_class_key.creation_time())
                    .map_or("Unknown".into(), |zoned| format!("{}", zoned.strftime("%F %T %:z")));
                ui.label(time_string);
                ui.end_row();
            });
            let mut class_trips: Vec<_> = app
                .trips
                .iter()
                .filter(|(_, trip)| trip.service_class == Some(selected_class_key))
                .filter_map(|(&trip_key, trip)| {
                    if let Some(entry) = trip.schedule.entries().first()
                        && let Some(t) = match (entry.arr_or_pass, entry.dep) {
                            (TravelMode::At(t), _) => Some(t),
                            (_, Some(TravelMode::At(t))) => Some(t),
                            _ => None,
                        }
                    {
                        Some((trip_key, trip.name.as_str(), t))
                    } else {
                        None
                    }
                })
                .collect();
            class_trips.sort_unstable_by_key(|(_, _, t)| *t);

            // ugly solution, but interesting
            let scroll_area = ScrollArea::vertical().show(ui, |ui| {
                let chunks = class_trips.chunk_by(|(_, _, a), (_, _, b)| a.hour() == b.hour());
                chunks.fold(None, |acc, chunk| {
                    let Some(first) = chunk.first() else {
                        return acc;
                    };
                    ui.horizontal(|ui| {
                        ui.label(format!("{}:00", first.2.hour()));
                        ui.add(Separator::default().horizontal());
                    });
                    ui.horizontal_wrapped(|ui| {
                        chunk.iter().fold(acc, |acc, &(trip_key, name, _time)| {
                            let resp = ui.button(name).clicked();
                            acc.or(resp.then(|| TripTile::new(trip_key)))
                        })
                    })
                    .inner
                })
            });
            if let Some(tile) = scroll_area.inner {
                app.open_or_focus(tile, None, None);
            }
        });
    }
}

pub fn service_class_button_atoms<'a>(
    service_class: &'a Memo<ServiceClass, ServiceClassCache>,
) -> (Atom<'a>, Atom<'a>) {
    let service_class_str = service_class.name.as_str();
    let stroke_atom = Atom::paint([35.0, 15.0], |ui, args| {
        let rect = args.rect;
        let stroke = Stroke::new(service_class.style.width as f32 * 1.0, service_class.style.color);
        ui.painter().line_segment([rect.left_center(), rect.right_center()], stroke);
        let stroke = Stroke::new(2.0, service_class.style.color);
        ui.painter().line_segment([rect.left_top(), rect.left_bottom()], stroke);
    })
    .atom_grow(false)
    .atom_shrink(false)
    .atom_align(Align2::LEFT_CENTER);
    let class_name_atom = Atom::from(service_class_str)
        .atom_grow(true)
        .atom_shrink(true)
        .atom_align(Align2::LEFT_CENTER);
    (stroke_atom, class_name_atom)
}
