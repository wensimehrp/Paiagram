use paiagram_core::route::RouteTimetableEntry;
use paiagram_core::time::TimetableTime;
use paiagram_core::trip::EstimateEntry;
use paiagram_core::{Color32, RouteCache, RouteKey, ServiceClassKey, TripKey, Wfc, World};
use paiagram_oudia::*;

pub struct ExportOuDia {
    pub world: World,
    pub route: RouteKey,
    pub is_oudia_second: bool,
}

impl paiagram_rw::ExportObject for ExportOuDia {
    fn extension(&self) -> &str {
        if self.is_oudia_second { "oud2" } else { "oud" }
    }
    fn default_filename(&self) -> &str {
        "exported"
    }
    fn write_to_vec(&mut self, _buf: Vec<u8>) -> std::io::Result<Vec<u8>> {
        let route = self
            .world
            .routes
            .get(&self.route)
            .ok_or(std::io::Error::other("Route does not exist in world"))?;
        let root = make_root(self.is_oudia_second, &self.world, route);
        if self.is_oudia_second {
            root.to_oud_string().map(|s| s.into_bytes())
        } else {
            root.to_shift_jis_string()
        }
    }
}

fn make_root(
    is_oudia_second: bool,
    world: &World,
    route: &Wfc<paiagram_core::Route, RouteCache>,
) -> Root {
    let timetable = route.intervals.populate_route_timetable(world);
    let mut stations: Vec<Station> = route
        .intervals
        .iter()
        .map(|stn| Station {
            name: stn
                .source_station
                .station_key(world.graph.nodes())
                .and_then(|key| world.stations.get(key))
                .map_or(EcoString::new(), |stn| stn.name.clone()),
            timetable_short_name: None,
            diagram_short_name: None,
            scale: StationSize::Normal,
            outbound_default_track_idx: None,
            inbound_default_track_idx: None,
            tracks: Vec::new(),
            timetable_mode: StationTimetableMode::DepOnly,
        })
        .collect();
    stations.first_mut().map(|stn| stn.timetable_mode = StationTimetableMode::InboundArr);
    stations.last_mut().map(|stn| stn.timetable_mode = StationTimetableMode::OutboundArr);
    let to_color = |c: Color32| Color([c.r(), c.g(), c.b()]);
    let service_classes: Vec<(_, _)> = world
        .service_classes
        .iter()
        .map(|(key, cls)| {
            (key.clone(), ServiceClass {
                name: cls.name.clone(),
                short_name: None,
                timetable_text_color: to_color(cls.style.color),
                timetable_font_idx: None,
                diagram_line_color: to_color(cls.style.color),
                diagram_line_style: DiagramLineStyle::Solid,
                diagram_line_is_bold: false,
                stop_mark_draw_mode: StopMarkDrawMode::DrawOnStop,
                parent_service_class_idx: None,
                is_hidden: false,
            })
        })
        .collect();
    let diagram = Diagram {
        name: "Default Diagram".into(),
        trips: std::iter::chain(
            timetable.inbound_cols.iter().map(|(key, entries)| {
                make_trip(key, entries, Direction::Inbound, world, &service_classes)
            }),
            timetable.outbound_cols.iter().map(|(key, entries)| {
                make_trip(key, entries, Direction::Outbound, world, &service_classes)
            }),
        )
        .collect(),
    };
    Root {
        file_format: if is_oudia_second {
            FileFormat::OuDiaSecond1_16
        } else {
            FileFormat::OuDia1_02
        },
        route: Route {
            name: route.name.clone(),
            outbound_short_name: None,
            inbound_short_name: None,
            diagram_start_time: Time::from_seconds(0),
            stations,
            diagrams: vec![diagram],
            service_classes: service_classes.into_iter().map(|(_, cls)| cls).collect(),
            comment: None,
        },
        display_settings: DisplaySettings::default(),
        windows: None,
        comment: Some(concat!("Exported by Paiagram ", env!("CARGO_PKG_VERSION")).into()),
    }
}

fn make_trip(
    key: &TripKey,
    entries: &[RouteTimetableEntry],
    direction: Direction,
    world: &World,
    service_classes: &[(ServiceClassKey, ServiceClass)],
) -> Trip {
    let to_time = |c: TimetableTime| Time::from_seconds(c.seconds() % 86400);
    let trip = world.trips.get(key).unwrap();
    Trip {
        direction,
        service_class_idx: trip
            .service_class
            .and_then(|key| service_classes.iter().position(|(k, _)| *k == key)),
        call_sign: Some(trip.name.clone()),
        name: None,
        number: None,
        timetable: entries
            .iter()
            .map(|ent| match ent {
                RouteTimetableEntry::NotInOperation => TimetableEntry {
                    service_mode: ServiceMode::NoOperation,
                    arrival_time: None,
                    departure_time: None,
                    track_index: None,
                    arrival_ops: Vec::new(),
                    departure_ops: Vec::new(),
                },
                RouteTimetableEntry::Active(time, entry) => TimetableEntry {
                    service_mode: match entry {
                        EstimateEntry::Derived(_) => ServiceMode::Pass,
                        EstimateEntry::Pinned(entry) if entry.dep.is_some() => ServiceMode::Stop,
                        EstimateEntry::Pinned(entry) if entry.dep.is_none() => ServiceMode::Pass,
                        _ => unreachable!(),
                    },
                    arrival_time: Some(to_time(time.arr)),
                    departure_time: Some(to_time(time.dep)),
                    track_index: None,
                    arrival_ops: Vec::new(),
                    departure_ops: Vec::new(),
                },
            })
            .collect(),
        comment: None,
        is_cancelled: false,
    }
}
