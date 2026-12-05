// SPDX-License-Identifier: MPL-2.0

use std::str::FromStr;

use crate::ast::{Ast, QueryOud, SerializeToOud};
use crate::timetable::{Color, Direction, ServiceMode, TimetableEntry, Trip};

pub(crate) mod error;
pub(crate) mod macros;
use ecow::EcoString;
use ecow::string::ToEcoString;
use either::Either;
pub use error::{ParseIrError, ParseIrErrorDisplay, ParseIrErrorKind, Result};
use macros::{ir, ir_enum};

/// Extract the first string slice
pub(crate) fn first_str(s: &str) -> Result<EcoString> {
    Ok(s.to_eco_string())
}

/// Extract the first string slice and run [`str::parse`] on the string value.
pub(crate) fn first_str_parse<T>(s: &str) -> Result<T>
where
    T: FromStr,
    <T as FromStr>::Err: Into<ParseIrErrorKind>,
{
    s.parse::<T>().map_err(Into::into).map_err(Into::into)
}

/// Extract the string and parse it as a boolean. Treats any nonzero values as `true`.
/// Empty values are treated as `false`.
pub(crate) fn first_bool(s: &str) -> Result<bool> {
    Ok(s != "0" && s != "")
}

ir! {
    Root;
    file_type: Ident(EcoString)  => Pair("FileType", first_str),
    route:     Ident(Route)      => Object("Rosen", Route::try_from),
    comment:   Option(EcoString) => Pair("FileTypeAppComment", first_str),
}

ir! {
    Route;
    name:            Ident(EcoString)  => Pair("Rosenmei", first_str),
    stations:        Vec(Station)      => Object("Eki", Station::try_from),
    service_classes: Vec(ServiceClass) => Object("Ressyasyubetsu", ServiceClass::try_from),
    diagrams:        Vec(Diagram)      => Object("Dia", Diagram::try_from),
    comment:         Option(EcoString) => Pair("Comment", first_str),
}

ir_enum! {
    StationSize;
    Normal => "Ekikibo_Ippan",
    Major  => "Ekikibo_Syuyou",
}

ir_enum! {
    StationTimetableMode;
    DepOnly        => "Jikokukeisiki_Hatsu",
    DepAndArr      => "Jikokukeisiki_Hatsuchaku",
    OutboundArr    => "Jikokukeisiki_KudariChaku",
    InboundArr     => "Jikokukeisiki_NoboriChaku",
    OutboundDepArr => "Jikokukeisiki_KudariHatsuchaku",
    InboundDepArr  => "Jikokukeisiki_NoboriHatsuchaku",
}

ir! {
    Station;
    name:           Ident(EcoString)            => Pair("Ekimei", first_str),
    scale:          Ident(StationSize)          => Pair("Ekikibo", first_str_parse),
    timetable_mode: Ident(StationTimetableMode) => Pair("Ekijikokukeisiki", first_str_parse),
}

ir_enum! {
    DiagramLineStyle;
    Solid   => "SenStyle_Jissen",
    Dashed  => "SenStyle_Hasen",
    Dotted  => "SenStyle_Tensen",
    DashDot => "SenStyle_Ittensasen",
}

ir! {
    ServiceClass;
    name:                 Ident(EcoString)        => Pair("Syubetsumei", first_str),
    short_name:           Option(EcoString)       => Pair("Ryakusyou", first_str),
    timetable_text_color: Ident(Color)            => Pair("JikokuhyouMojiColor", first_str_parse),
    diagram_line_color:   Ident(Color)            => Pair("DiagramSenColor", first_str_parse),
    diagram_line_style:   Ident(DiagramLineStyle) => Pair("DiagramSenStyle", first_str_parse),
    is_hidden:            Default(bool, || false) => Pair("Hidden", first_bool)
}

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
    // /// Given the list of stations, return an iterator that produces each block and their "path"
    // /// through trips.
    // pub fn block_views<'stn>(
    //     &'dia self,
    //    _stations: &'stn [Station],
    // ) -> impl Iterator<
    //     Item = impl Iterator<Item = (Option<EcoString>, &'stn Station, &'dia TimetableEntry)>,
    // > { unimplemented!(); vec![std::iter::empty()].into_iter()
    // }
}

#[cfg(test)]
mod test {
    use std::path::PathBuf;

    use rstest::rstest;

    use super::*;
    use crate::ast::ObjectBody;

    #[rstest]
    fn round_trip_oud2(#[files("test/**/*.oud2")] path: PathBuf) {
        let f = std::fs::read_to_string(&path).unwrap();
        let ast = ObjectBody::try_from(f.as_ref()).unwrap_or_else(|e| panic!("{}", e.display(&f)));
        let root1 = Root::try_from(ast.as_ref()).unwrap_or_else(|e| panic!("{}", e.display(&f)));
        let f = root1.to_oud_string().unwrap();
        let ast = ObjectBody::try_from(f.as_ref()).unwrap_or_else(|e| panic!("{}", e.display(&f)));
        let root2 = Root::try_from(ast.as_ref()).unwrap_or_else(|e| panic!("{}", e.display(&f)));
        pretty_assertions::assert_eq!(
            root1.to_oud_string().unwrap(),
            root2.to_oud_string().unwrap()
        );
        pretty_assertions::assert_eq!(root1, root2)
    }

    #[rstest]
    fn round_trip_oud(#[files("test/**/*.oud")] path: PathBuf) {
        let f = std::fs::read(&path).unwrap();
        let (f, ..) = encoding_rs::SHIFT_JIS.decode(&f);
        let ast = ObjectBody::try_from(f.as_ref()).unwrap_or_else(|e| panic!("{}", e.display(&f)));
        let root1 = Root::try_from(ast.as_ref()).unwrap_or_else(|e| panic!("{}", e.display(&f)));
        let f = root1.to_oud_string().unwrap();
        let ast = ObjectBody::try_from(f.as_ref()).unwrap_or_else(|e| panic!("{}", e.display(&f)));
        let root2 = Root::try_from(ast.as_ref()).unwrap_or_else(|e| panic!("{}", e.display(&f)));
        assert_eq!(root1, root2)
    }
}
