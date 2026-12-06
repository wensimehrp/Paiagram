// SPDX-License-Identifier: MPL-2.0
use ecow::EcoString;
use either::Either;

use crate::ast::{Ast, QueryOud, SerializeToOud};
use crate::ir::macros::ir;
use crate::ir::{Result, Station, first_str};
use crate::timetable::{Direction, ServiceMode, TimetableEntry, Trip};

/// Parse and extract all trips in fields `Nobori` and `Kudari`.
fn parse_trips<'a>(ast: &[Ast<'a>]) -> Result<Vec<Trip>> {
    ast.iter()
        .filter(|node| matches!(node.key(), "Nobori" | "Kudari"))
        .query_all("Ressya")
        .filter_map(Ast::object)
        .filter(|(.., v)| !v.is_empty()) // Empty Ressya are allowed. We filter them out
        .map(|(_, line_span, v)| {
            Trip::try_from(v.as_slice()).map_err(|e| e.populate::<Trip>("", line_span))
        })
        .collect::<Result<_>>()
}

impl SerializeToOud for &Vec<Trip> {
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        buf.write_all(b"Kudari.\n")?;
        for trip in self.iter().filter(|trip| trip.direction == Direction::Outbound) {
            buf.write_all(b"Ressya.\n")?;
            SerializeToOud::serialize_oud_to(trip, buf)?;
            buf.write_all(b".\n")?;
        }
        buf.write_all(b".\n")?;
        buf.write_all(b"Nobori.\n")?;
        for trip in self.iter().filter(|trip| trip.direction == Direction::Inbound) {
            buf.write_all(b"Ressya.\n")?;
            SerializeToOud::serialize_oud_to(trip, buf)?;
            buf.write_all(b".\n")?
        }
        buf.write_all(b".\n")
    }
}

ir! {
    Diagram;
    name:  Ident(EcoString) => Pair("DiaName", first_str),
    trips: Ident(Vec<Trip>) => Custom(parse_trips),
}

impl<'dia> Diagram {
    /// Given the list of stations, return an iterator that produces the schedule from the trip's
    /// view, i.e. (&[`Trip`], iterator of (&[`Station`], &[`TimetableEntry`])). Timetable entries
    /// with [`ServiceMode::NoOperation`] are skipped.
    pub fn trip_views<'stn>(
        &'dia self,
        stations: &'stn [Station],
    ) -> impl Iterator<Item = (&'dia Trip, impl Iterator<Item = (&'stn Station, &'dia TimetableEntry)>)>
    where
        'dia: 'stn,
    {
        self.trips.iter().map(|trip| {
            let stations = if trip.direction == Direction::Outbound {
                Either::Left(stations.iter())
            } else {
                Either::Right(stations.iter().rev())
            };
            (
                trip,
                stations
                    .zip(trip.timetable.iter())
                    .filter(|(_, entry)| entry.service_mode != ServiceMode::NoOperation),
            )
        })
    }
    /// Given the list of stations, return an iterator that produces each block and their "path"
    /// through trips.
    pub fn block_views<'stn>(
        &'dia self,
        stations: &'stn [Station],
    ) -> impl Iterator<
        Item = impl Iterator<Item = (Option<EcoString>, &'stn Station, &'dia TimetableEntry)>,
    > {
        let mut move_map: Vec<_> = stations
            .iter()
            .flat_map(|stn| {
                stn.tracks.iter().map(move |trk| {
                    (stn, trk, Vec::<Option<bool>>::new(), Vec::<Option<bool>>::new())
                })
            })
            .collect();
        for trip in &self.trips {}
        unimplemented!();
        vec![std::iter::empty()].into_iter()
    }
}
