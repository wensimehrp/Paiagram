// SPDX-License-Identifier: MPL-2.0
use std::num::ParseIntError;
use std::str::FromStr;

use thiserror::Error;

use crate::Time;
use crate::ast::{Ast, SerializeToOud};
use crate::ir::macros::ir_enum;
use crate::ir::{ParseIrError, ParseIrErrorKind};
use crate::time::ParseTimeError;

/// Color in RGB
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub [u8; 3]);

impl SerializeToOud for Color {
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        write!(buf, "00{:02X}{:02X}{:02X}", self.0[2], self.0[1], self.0[0])
    }
}

impl FromStr for Color {
    type Err = ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bgr = u32::from_str_radix(s, 16)?;
        let r = (bgr >> 00 & 0xff) as u8;
        let g = (bgr >> 08 & 0xff) as u8;
        let b = (bgr >> 16 & 0xff) as u8;
        Ok(Color([r, g, b]))
    }
}

ir_enum! {
    Direction;
    Outbound => "Kudari",
    Inbound  => "Nobori",
}

/// Service mode of each entry
#[derive(Clone, Debug, PartialEq, Default)]
#[repr(u32)]
pub enum ServiceMode {
    /// The trip does not visit the station
    #[default]
    NoOperation = 0,
    /// The trip visits the station and stops
    Stop = 1,
    /// The trip visits the station but does not stop
    Pass = 2,
}

#[derive(Error, Debug)]
pub enum ParseServiceModeError {
    #[error("Failed to parse integer: {0}")]
    ParseIntError(#[from] ParseIntError),
    #[error("Invalid value. Expected 0, 1, 2, or 3, got {0}")]
    InvalidValue(u32),
}

impl FromStr for ServiceMode {
    type Err = ParseServiceModeError;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        let num: u32 = s.parse()?;
        match num {
            0 => Ok(Self::NoOperation),
            1 => Ok(Self::Stop),
            2 => Ok(Self::Pass),
            3 => Ok(Self::NoOperation),
            val => Err(ParseServiceModeError::InvalidValue(val)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimetableEntry {
    pub service_mode: ServiceMode,
    pub arrival_time: Option<Time>,
    pub departure_time: Option<Time>,
    pub track_index: Option<usize>,
}

#[derive(Error, Debug)]
pub enum ParseTimetableEntryError {
    #[error("Failed to parse integer: {0}")]
    ParseIntError(#[from] ParseIntError),
    #[error("Failed to parse time: {0}")]
    ParseTimeError(#[from] ParseTimeError),
    #[error("Failed to parse service mode: {0}")]
    ParseServiceModeError(#[from] ParseServiceModeError),
}

impl FromStr for TimetableEntry {
    type Err = ParseTimetableEntryError;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        if s.is_empty() {
            return Ok(Self {
                service_mode: ServiceMode::NoOperation,
                arrival_time: None,
                departure_time: None,
                track_index: None,
            });
        }
        let service_mode;
        let mut arrival_time = None;
        let mut departure_time = None;
        let mut track_index = None;

        let head = match s.split_once('$') {
            Some((h, track)) => {
                track_index = Some(track);
                h
            }
            None => s,
        };

        match head.split_once(';') {
            Some((mode, times)) => {
                service_mode = Some(mode);
                match times.split_once('/') {
                    Some((arr, dep)) => {
                        arrival_time = Some(arr);
                        departure_time = Some(dep);
                    }
                    None => {
                        departure_time = Some(times);
                    }
                }
            }
            None => {
                service_mode = Some(head);
            }
        }
        use FromStr as F;
        fn sanitize(s: Option<&str>) -> Option<&str> {
            s.and_then(|u| (!u.is_empty()).then_some(u))
        }
        Ok(TimetableEntry {
            track_index: sanitize(track_index).map(F::from_str).transpose()?,
            service_mode: sanitize(service_mode).map(F::from_str).transpose()?.unwrap_or_default(),
            arrival_time: sanitize(arrival_time).map(F::from_str).transpose()?,
            departure_time: sanitize(departure_time).map(F::from_str).transpose()?,
        })
    }
}

pub fn parse_timetable_entries(ast: &[Ast]) -> Result<Vec<TimetableEntry>, ParseIrError> {
    let times = ast
        .iter()
        .filter_map(Ast::pair)
        .filter_map(|(k, v)| (k == "EkiJikoku").then_some(v))
        .next()
        .ok_or(ParseIrError {
            ir_struct: Some(std::any::type_name::<TimetableEntry>()),
            field: Some("arrival_time"),
            line_span: None,
            source: ParseIrErrorKind::MissingField,
        })?;
    #[allow(unused_mut)]
    let mut times = times
        .split(',')
        .map(|s| TimetableEntry::from_str(s))
        .collect::<std::result::Result<_, _>>()
        .map_err(ParseIrErrorKind::from)?;
    // for (hierarchy, data) in ast
    //     .iter()
    //     .filter_map(Ast::pair)
    //     .filter_map(|(k, v)| k.strip_prefix("Operation").zip(Some(v.as_ref())))
    // {
    //     let hierarchy = hierarchy.split('.').map(|crumb| {
    //         let is_before = crumb.ends_with('B');
    //         crumb.trim_suffix(['B', 'A']).parse::<usize>().map(|idx| (idx, is_before))
    //     });
    // }
    Ok(times)
}

impl SerializeToOud for &Vec<TimetableEntry> {
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        let Some((first, rest)) = self.split_first() else { return Ok(()) };
        buf.write_all(b"EkiJikoku=")?;
        first.serialize_oud_to(buf)?;
        for it in rest {
            buf.write_all(b",")?;
            it.serialize_oud_to(buf)?;
        }
        buf.write_all(b"\n")
    }
}

impl SerializeToOud for TimetableEntry {
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        let Self { service_mode, arrival_time, departure_time, track_index } = self;

        // If it's a default NoOperation with no times or track, serialize as empty
        if *service_mode == ServiceMode::NoOperation
            && arrival_time.is_none()
            && departure_time.is_none()
            && track_index.is_none()
        {
            return Ok(());
        }

        write!(buf, "{}", service_mode.clone() as u32)?;

        match (arrival_time, departure_time) {
            (Some(arr), Some(dep)) => {
                buf.write_all(b";")?;
                arr.serialize_oud_to(buf)?;
                buf.write_all(b"/")?;
                dep.serialize_oud_to(buf)?;
            }
            (Some(arr), None) => {
                buf.write_all(b";")?;
                arr.serialize_oud_to(buf)?;
                buf.write_all(b"/")?;
            }
            (None, Some(dep)) => {
                buf.write_all(b";")?;
                dep.serialize_oud_to(buf)?;
            }
            (None, None) => {}
        }

        if let Some(track) = track_index {
            write!(buf, "${}", track)?;
        }

        Ok(())
    }
}
