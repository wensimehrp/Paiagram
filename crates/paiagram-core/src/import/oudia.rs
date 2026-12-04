use std::num::NonZeroU32;

use ecow::EcoVec;
use egui::Color32;
use itertools::Itertools;
use paiagram_oudia::ir::StationTimetableMode;
use paiagram_oudia::timetable::ServiceMode;
use paiagram_oudia::{Time as OudTime, parse_shift_jis, parse_utf8};
use rustc_hash::FxHashMap;
use smallvec::SmallVec;

use crate::route::{RouteInterval, RouteIntervals, StationRecord};
use crate::time::TimetableTime;
use crate::trip::{TEntry, TEntryId, TravelMode, TripSchedule};
use crate::{
    Coord, Interval, IntervalDirection, IntervalKey, Node, NodeKey, Route, RouteKey, ServiceClass,
    ServiceClassKey, Station, StationKey, StrokeStyle, Trip, TripKey, Wfc, World,
};

pub(super) enum OudFileType<'a> {
    OuDiaSecond(&'a str),
    OuDia(&'a [u8]),
}

impl From<OudTime> for TimetableTime {
    fn from(value: OudTime) -> Self {
        Self(value.seconds())
    }
}

pub(crate) fn parse_oudia(stream: OudFileType) -> Result<World, Box<dyn std::error::Error>> {
    puffin::profile_function!();
    let mut world = World::default();

    let mut root = match stream {
        OudFileType::OuDiaSecond(s) => parse_utf8(s),
        OudFileType::OuDia(buf) => parse_shift_jis(buf),
    }?;

    // TODO: parse more than one diagram
    let Some(diagram) = root.route.diagrams.drain(..).next() else { return Ok(world) };
    let station_lookup = make_station_lookup(&mut world, &root);
    connect_intervals(&mut world, &root, &station_lookup);
    let service_class_lookup = make_service_class_lookup(&mut world, &root);

    let route = &root.route;
    let stations = &route.stations;

    // insert route
    world.routes.insert(
        RouteKey::new(),
        Wfc::new(Route {
            name: route.name.clone(),
            intervals: RouteIntervals(
                stations
                    .iter()
                    .map(|stn| RouteInterval {
                        station_record: StationRecord::All(
                            station_lookup.get(stn.name.as_str()).unwrap().1,
                        ),
                        milestone: None,
                        canvas_length: None,
                        nodes: EcoVec::new(),
                    })
                    .collect(),
            ),
        }),
    );

    // insert trips
    for (trip, schedule) in diagram.trip_views(stations) {
        let schedule: EcoVec<TEntry> = schedule
            .map(|(stn, entry)| {
                // SAFETY: the station must exist in the station lookup
                let &(key, _) = station_lookup.get(&stn.name.as_str()).unwrap();
                use TravelMode::*;
                use ServiceMode::*;
                let (arr_or_pass, dep) = match (
                    entry.service_mode.clone(), entry.arrival_time, entry.departure_time
                ) {
                    (Pass, Some(arr), _) => (At(arr.into()), None),
                    (Pass, None, _) => (Flexible, None),
                    (Stop, Some(arr), Some(dep)) if arr == dep => (At(arr.into()), Some(Flexible)),
                    (Stop, Some(arr), Some(dep)) => (At(arr.into()), Some(At(dep.into()))),
                    (Stop, Some(arr), None) => (At(arr.into()), Some(Flexible)),
                    (Stop, None, Some(dep)) => (Flexible, Some(At(dep.into()))),
                    (Stop, None, None) => (Flexible, Some(Flexible)),
                    (NoOperation, ..) => {
                        unreachable!("`trip_views` must not return any entries with no operation service mode");
                    }
                };
                TEntry { node: key, arr_or_pass, dep, id: TEntryId::new() }
            })
            .collect();
        world.trips.insert(
            TripKey::new(),
            Wfc::new(Trip {
                name: trip.call_sign.as_ref().cloned().unwrap_or_default(),
                schedule: TripSchedule::new(schedule),
                service_class: trip
                    .service_class_index
                    .and_then(|idx| service_class_lookup.get(idx).copied()),
                vehicles: SmallVec::new(),
            }),
        );
    }
    Ok(world)
}

fn make_service_class_lookup(
    world: &mut World,
    root: &paiagram_oudia::Root,
) -> Vec<ServiceClassKey> {
    root.route
        .service_classes
        .iter()
        .map(|cls| {
            let key = ServiceClassKey::new();
            let c = cls.diagram_line_color.0;
            world.service_classes.insert(
                key,
                Wfc::new(ServiceClass {
                    name: cls.name.clone(),
                    style: StrokeStyle { color: Color32::from_rgb(c[0], c[1], c[2]), width: 1 },
                }),
            );
            key
        })
        .collect()
}

fn connect_intervals(
    world: &mut World,
    root: &paiagram_oudia::Root,
    station_lookup: &FxHashMap<&str, (NodeKey, StationKey)>,
) {
    root.route
        .stations
        .iter()
        .map(|stn| (stn, station_lookup.get(stn.name.as_str()).unwrap()))
        .tuple_windows()
        .for_each(|((prev_stn, (prev_node, _)), (next_stn, (next_node, _)))| {
            // Don't connect intervals if two stations are logically disconnected.
            if let (StationTimetableMode::OutboundArr, StationTimetableMode::InboundArr) =
                (prev_stn.timetable_mode, next_stn.timetable_mode)
            {
                return;
            }
            world.graph.insert_interval(
                IntervalKey::new(*prev_node, *next_node),
                Wfc::new(Interval {
                    intermediate_nodes: EcoVec::new(),
                    length: NonZeroU32::new(1000),
                    direction: IntervalDirection::Both,
                }),
            )
        });
}

fn make_station_lookup<'oudia>(
    world: &mut World,
    root: &'oudia paiagram_oudia::Root,
) -> FxHashMap<&'oudia str, (NodeKey, StationKey)> {
    let mut map = FxHashMap::default();
    for stn in &root.route.stations {
        map.entry(stn.name.as_str()).or_insert_with(|| {
            let node_key = NodeKey::new();
            let stn_key = StationKey::new();
            world.graph.nodes.insert(
                node_key,
                Wfc::new(Node { name: stn.name.clone(), parent: stn_key, pos: Coord::ZERO }),
            );
            world
                .stations
                .insert(stn_key, Wfc::new(Station { name: stn.name.clone(), pos: Coord::ZERO }));
            (node_key, stn_key)
        });
    }
    map
}

#[cfg(test)]
mod test {
    use super::*;
    type V = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn test_generate() -> V {
        let test_str = include_str!("../../../paiagram-oudia/test/sample.oud2");
        let imported = parse_oudia(OudFileType::OuDiaSecond(test_str))?;
        dbg!(imported);
        Ok(())
    }

    #[test]
    fn sample_applies_cleanly() -> V {
        let test_str = include_str!("../../../paiagram-oudia/test/sample.oud2");
        let imported = parse_oudia(OudFileType::OuDiaSecond(test_str))?;
        assert!(!imported.trips.is_empty(), "sample should contain trips");
        // Applying the imported world is what runs `update_diff`, which looks up the
        // interval between each pair of consecutive trip entries.
        let mut world = crate::World::default();
        world.update(|_| imported.clone());
        Ok(())
    }
}
