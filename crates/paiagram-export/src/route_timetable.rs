// SPDX-License-Identifier: MPL-2.0

use std::fmt::Write;
use std::io;

use csv::Writer;
use paiagram_core::route::{RouteInterval, RouteTimetable, RouteTimetableEntry};
use paiagram_core::{RouteKey, World};
use paiagram_rw::ExportObject;

/// How to export the route timetable
pub struct ExportRouteTimetable {
    pub route_key: RouteKey,
    pub world: World,
    pub is_outbound: bool,
}

impl ExportObject for ExportRouteTimetable {
    fn extension(&self) -> &str {
        "csv"
    }
    fn default_filename(&self) -> &str {
        "exported"
    }
    fn write_to_vec(&mut self, mut buf: Vec<u8>) -> io::Result<Vec<u8>> {
        let Self { route_key: route, world, is_outbound } = self;
        let route = world.routes.get(route).ok_or(io::Error::other("Route does not exist"))?;
        let RouteTimetable { outbound_cols, inbound_cols } =
            route.intervals.populate_route_timetable(world);
        let mut writer = Writer::from_writer(&mut buf);
        let mut time_buf = String::with_capacity(8);
        let row_length = route.intervals.len();

        writer.write_field("Trips")?;
        let cols;
        if *is_outbound {
            writer.write_record(route.intervals.iter().map(|i| get_name(i, world)))?;
            cols = outbound_cols;
        } else {
            writer.write_record(route.intervals.iter().rev().map(|i| get_name(i, world)))?;
            cols = inbound_cols;
        }

        for (trip, entries) in cols {
            writer.write_field(world.trips.get(&trip).map_or("Unknown", |trip| &trip.name))?;
            for entry in entries.iter().map(Some).chain(std::iter::repeat(None)).take(row_length) {
                let cell = match entry {
                    None | Some(RouteTimetableEntry::NotInOperation) => "",
                    Some(RouteTimetableEntry::Active(estimate, _)) => {
                        time_buf.clear();
                        write!(time_buf, "{}", estimate.dep).map_err(io::Error::other)?;
                        &time_buf
                    }
                };
                writer.write_field(cell)?;
            }
            writer.write_record(None::<&[u8]>)?;
        }

        writer.flush()?;
        drop(writer);
        Ok(buf)
    }
}

fn get_name<'w>(interval: &RouteInterval, world: &'w World) -> &'w str {
    interval
        .source_station
        .station_key(world.graph.nodes())
        .and_then(|key| world.stations.get(key))
        .map_or("Unknown", |stn| &stn.name)
}
