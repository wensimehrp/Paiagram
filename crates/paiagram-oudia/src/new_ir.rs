use std::borrow::Cow;
use std::fmt::Display;
use std::num::ParseIntError;
use std::str::FromStr;

use crate::Time;
use crate::new_ast::{Ast, QueryOud, Str};

mod macros;
use macros::{Error, Result, ir};

/// Extract the first string slice
fn first_str<'a>(strs: &'a [Str<'a>]) -> Result<Str<'a>> {
    strs.first().map(|s| Cow::Borrowed(s.as_ref())).ok_or("Entry is empty".into())
}

fn first_str_parse<'a, T>(strs: &'a [Str<'a>]) -> Result<T>
where
    T: FromStr,
    <T as FromStr>::Err: Display,
{
    first_str(strs).and_then(|s| {
        s.parse::<T>().map_err(|err| {
            format!("failed to parse `{s}` to `{}`: {err}", std::any::type_name::<T>())
        })
    })
}

ir! {
    Root<'a>;
    file_type: Ident(Str<'a>)   => Pair("FileType", first_str),
    comment:   Option(Str<'a>)  => Pair("FileTypeAppComment", first_str),
    route:     Ident(Route<'a>) => Object("Rosen", Route::try_from),
}

ir! {
    Route<'a>;
    name:            Ident(Str<'a>)        => Pair("Rosenmei", first_str),
    stations:        Vec(Station<'a>)      => Object("Eki", Station::try_from),
    service_classes: Vec(ServiceClass<'a>) => Object("Ressyasyubetsu", ServiceClass::try_from),
    diagrams:        Vec(Diagram<'a>)      => Object("Dia", Diagram::try_from),
}

ir! {
    Station<'a>;
    name: Ident(Str<'a>) => Pair("Ekimei", first_str),
}

ir! {
    ServiceClass<'a>;
    name: Ident(Str<'a>) => Pair("Syubetsumei", first_str),
}

ir! {
    Diagram<'a>;
    name:           Ident(Str<'a>) => Pair("DiaName", first_str),
    outbound_trips: Vec(Trip<'a>)  => ObjectObject(&["Kudari", "Ressya"], Trip::try_from),
    inbound_trips:  Vec(Trip<'a>)  => ObjectObject(&["Nobori", "Ressya"], Trip::try_from),
    service_class_index: Option(usize) => Pair("Syubetsu", first_str_parse::<usize>),
}

ir! {
    Trip<'a>;
    name: Option(Str<'a>) => Pair("Ressyabangou", first_str),
    timetable: Ident(Vec<TimetableEntry>) => Custom(parse_timetable_entries)
}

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

impl FromStr for ServiceMode {
    type Err = ParseIntError;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        s.parse::<u32>().and_then(|num| match num {
            0 => Ok(Self::NoOperation),
            1 => Ok(Self::Stop),
            2 => Ok(Self::Pass),
            _ => "invalid".parse::<u32>().map(|_| Self::NoOperation),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimetableEntry {
    pub service_mode: ServiceMode,
    pub arrival_time: Option<Time>,
    pub departure_time: Option<Time>,
    pub track_index: Option<usize>,
}

impl FromStr for TimetableEntry {
    type Err = ParseIntError;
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

fn parse_timetable_entries(ast: &[Ast]) -> Result<Vec<TimetableEntry>> {
    let times = ast
        .iter()
        .filter_map(Ast::pair)
        .filter_map(|(k, v)| (k == "EkiJikoku").then_some(v))
        .next()
        .ok_or("Missing field `EkiJikoku` while parsing timetable")?;
    #[allow(unused_mut)]
    let mut times = times
        .iter()
        .map(|s| TimetableEntry::from_str(s))
        .collect::<std::result::Result<_, _>>()
        .map_err(|e: ParseIntError| format!("Failed to parse number: {e}"))?;
    Ok(times)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::new_ast::ObjectBody;
    #[test]
    fn one() {
        let f = include_str!("../test/sample.oud2");
        let ast = ObjectBody::try_from(f).unwrap();
        let root = Root::try_from(ast.as_slice()).unwrap();
        dbg!(root);
    }
}
