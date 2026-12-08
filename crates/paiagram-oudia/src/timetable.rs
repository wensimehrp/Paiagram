// SPDX-License-Identifier: MPL-2.0
use std::num::ParseIntError;
use std::str::FromStr;

use ecow::EcoString;
use ecow::string::ToEcoString;
use either::Either;
use operation::*;
use thiserror::Error;

use crate::Time;
use crate::ast::Ast;
use crate::ir::macros::{ir, ir_enum};
use crate::ir::{ParseIrError, ParseIrErrorKind, first_bool, first_str, first_str_parse};
use crate::time::ParseTimeError;

mod op_field_type;
pub mod operation;
mod serialize;

ir_enum! {
    Direction;
    Outbound => "Kudari",
    Inbound  => "Nobori",
}

/// How a trip visits a station
#[derive(Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
            // 3 was used to represent the train uses other routes. Fallback to 0.
            3 => Ok(Self::NoOperation),
            val => Err(ParseServiceModeError::InvalidValue(val)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TimetableEntry {
    pub service_mode: ServiceMode,
    pub arrival_time: Option<Time>,
    pub departure_time: Option<Time>,
    pub track_index: Option<usize>,
    pub arrival_ops: Vec<ArrivalOp>,
    pub departure_ops: Vec<DepartureOp>,
}

#[derive(Error, Debug)]
pub enum ParseTimetableEntryError {
    #[error("Failed to parse integer: {0}")]
    ParseIntError(#[from] ParseIntError),
    #[error("Failed to parse time: {0}")]
    ParseTimeError(#[from] ParseTimeError),
    #[error("Failed to parse service mode: {0}")]
    ParseServiceModeError(#[from] ParseServiceModeError),
    #[error("Got invalid index when parsing operations. Timetable length: {0}, got {1}")]
    InvalidOperationIndex(usize, usize),
    #[error("Got invalid hierarchy `{0}` when parsing operations")]
    InvalidOperationHierarchy(EcoString),
    #[error("Failed to parse operation: {0}")]
    ParseOperationError(#[from] ParseOperationError),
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
                arrival_ops: Vec::new(),
                departure_ops: Vec::new(),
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
            arrival_ops: Vec::new(),
            departure_ops: Vec::new(),
        })
    }
}

fn parse_timetable_entries(ast: &[Ast]) -> Result<Vec<TimetableEntry>, ParseIrError> {
    let times = ast
        .iter()
        .filter_map(Ast::pair)
        .find_map(|(k, _, v)| (k == "EkiJikoku").then_some(v))
        .ok_or(ParseIrError {
            ir_struct: Some(std::any::type_name::<TimetableEntry>()),
            field: Some("timetable"),
            line_span: None,
            source: ParseIrErrorKind::MissingField("EkiJikoku"),
        })?;
    let times = times
        .split(',')
        .map(|s| TimetableEntry::from_str(s))
        .collect::<Result<Vec<_>, _>>()
        .map_err(ParseIrErrorKind::from)?;
    let mut operations = ast.iter().filter_map(Ast::pair).filter_map(|(k, span, v)| {
        if let Some(rest) = k.strip_prefix("Operation")
            && !v.is_empty()
            && !rest.starts_with("Number")
        {
            Some((rest, span, v))
        } else {
            None
        }
    });
    operations.try_fold(times, |mut times, (hierarchy, line_span, data)| {
        use ParseTimetableEntryError::InvalidOperationIndex as Ioi;
        let mut hierarchy = make_hierarchy(hierarchy);
        let result: Result<_, ParseTimetableEntryError> = (|| {
            // SAFETY: str::split always yield at least one element in the iterator
            let (entry_idx, op_type) = hierarchy.next().unwrap()?;
            let times_len = times.len();
            let entry = times.get_mut(entry_idx).ok_or(Ioi(times_len, entry_idx))?;
            let target = hierarchy.try_fold(
                if op_type == OpType::DepartureOp {
                    Either::Left(&mut entry.departure_ops)
                } else {
                    Either::Right(&mut entry.arrival_ops)
                },
                locate_hierarchy_target,
            )?;
            let datas = data.split(',');
            either::for_both!(target, inner => {
                *inner = datas.map(FromStr::from_str).collect::<Result<_, _>>()?
            });
            Ok(times)
        })();
        result.map_err(|source| ParseIrError {
            ir_struct: Some(std::any::type_name::<TimetableEntry>()),
            field: Some("Operation"),
            line_span,
            source: source.into(),
        })
    })
}

fn make_hierarchy(
    hierarchy: &str,
) -> impl Iterator<Item = Result<(usize, OpType), ParseTimetableEntryError>> {
    hierarchy.split('.').map(|crumb| {
        let str = crumb
            .strip_suffix(['A', 'B'])
            .ok_or(ParseTimetableEntryError::InvalidOperationHierarchy(crumb.to_eco_string()))?;
        let idx = str.parse::<usize>()?;
        Ok((idx, if crumb.ends_with('B') { OpType::DepartureOp } else { OpType::ArrivalOp }))
    })
}

fn locate_hierarchy_target<'ir>(
    target: Either<&'ir mut Vec<DepartureOp>, &'ir mut Vec<ArrivalOp>>,
    step: Result<(usize, OpType), ParseTimetableEntryError>,
) -> Result<Either<&'ir mut Vec<DepartureOp>, &'ir mut Vec<ArrivalOp>>, ParseTimetableEntryError> {
    use ParseTimetableEntryError::InvalidOperationIndex as Ioi;
    let (idx, op_type) = step?;
    either::for_both!(target, ops => {
        let len = ops.len();
        let inner = ops.get_mut(idx).ok_or(Ioi(len, idx))?;
        match op_type {
            OpType::DepartureOp if let Some(before_ops) = inner.couple_operations_mut() => {
                Ok(Either::Left(before_ops))
            }
            OpType::ArrivalOp if let Some(after_ops) = inner.decouple_operations_mut() => {
                Ok(Either::Right(after_ops))
            }
            _ => Err(ParseTimetableEntryError::InvalidOperationHierarchy(
                format!("{idx}{op_type}").into(),
            )),
        }
    })
}

ir! {
    Trip;
    direction:           Ident(Direction)  => Pair("Houkou", first_str_parse),
    /// Index into the trip's [`crate::ServiceClass`].
    service_class_idx:   Option(usize)     => Pair("Syubetsu", first_str_parse),
    /// Operational call sign. E.g. "M1123", "L357".
    call_sign:           Option(EcoString) => Pair("Ressyabangou", first_str),
    /// Name for passenger train. E.g. "Azusa", "Hikari", "Kodama".
    name:                Option(EcoString) => Pair("Ressyamei", first_str),
    /// Number for passenger train. E.g. "11", "22". Combine with the name to get "Azusa 11",
    /// "Hikari 3", "Kodama 56", etc..
    number:              Option(EcoString) => Pair("Gousuu", first_str),
    /// The trip's timetable. The timetable must align with its direction, and the length of the
    /// timetable must equal to the station count. E.g. for a simple railway system with stations
    /// A, B, C, and D, suppose the outbound direction (i.e. "Kudari") is A -> D, and the inbound
    /// direction (i.e. "Nobori") is D -> A. An outbound trip running from A to C
    /// would have the following timetable:
    /// ```ignore
    /// use paiagram_oudia::ServiceMode::*;
    /// vec![
    ///     TimetableEntry { service_mode: Stop, .. },        // A
    ///     TimetableEntry { service_mode: Pass, .. },        // B
    ///     TimetableEntry { service_mode: Pass, .. },        // C
    ///     TimetableEntry { service_mode: NoOperation, .. }, // D
    /// ];
    /// ```
    /// Even though the trip only runs from A to C, the last station must also be included in the
    /// timetable representation.
    ///
    /// Likewise, an inbound trip running from B to A would look like this:
    /// ```ignore
    /// use paiagram_oudia::ServiceMode::*;
    /// vec![
    ///     TimetableEntry { service_mode: NoOperation, .. }, // D
    ///     TimetableEntry { service_mode: NoOperation, .. }, // C
    ///     TimetableEntry { service_mode: Stop, .. },        // B
    ///     TimetableEntry { service_mode: Stop, .. },        // A
    /// ];
    /// ```
    timetable:           Ident(Vec<TimetableEntry>)
                      => Custom("EkiJikoku", "Operation", parse_timetable_entries),
    comment:             Option(EcoString) => Pair("Bikou", first_str),
    is_cancelled:  Default(bool, || false) => Pair("Canceled", first_bool),
}
