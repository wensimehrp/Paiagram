// SPDX-License-Identifier: MPL-2.0

use std::str::FromStr;

use crate::ast::{Ast, Str};
use crate::timetable::{Color, Direction, ServiceMode, TimetableEntry, parse_timetable_entries};

pub(crate) mod error;
pub(crate) mod macros;
use either::Either;
pub use error::{ParseIrError, ParseIrErrorDisplay, ParseIrErrorKind, Result};
use macros::{AstAccessMode, IrFieldMode, ir, ir_enum};

/// Extract the first string slice
fn first_str<'a>(strs: &[Str<'a>]) -> Result<Str<'a>> {
    strs.first().cloned().ok_or(ParseIrErrorKind::MissingData.into())
}

/// Extract the first string slice and run [`str::parse`] on the string value.
fn first_str_parse<'a, T>(strs: &[Str<'a>]) -> Result<T>
where
    T: FromStr,
    <T as FromStr>::Err: Into<ParseIrErrorKind>,
{
    let s = first_str(strs)?;
    s.parse::<T>().map_err(Into::into).map_err(Into::into)
}

/// Extract the first string and parse it as a boolean. Treats any nonzero values as true.
fn first_bool(strs: &[Str]) -> Result<bool> {
    Ok(first_str(strs).map_or(false, |s| s != "0"))
}

ir! {
    Root<'a>;
    file_type: Ident(Str<'a>)   => Pair("FileType", first_str),
    route:     Ident(Route<'a>) => Object("Rosen", Route::try_from),
    comment:   Option(Str<'a>)  => Pair("FileTypeAppComment", first_str),
}

ir! {
    Route<'a>;
    name:            Ident(Str<'a>)        => Pair("Rosenmei", first_str),
    stations:        Vec(Station<'a>)      => Object("Eki", Station::try_from),
    service_classes: Vec(ServiceClass<'a>) => Object("Ressyasyubetsu", ServiceClass::try_from),
    diagrams:        Vec(Diagram<'a>)      => Object("Dia", Diagram::try_from),
    comment:         Option(Str<'a>)       => Pair("Comment", first_str),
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
    Station<'a>;
    name:           Ident(Str<'a>)              => Pair("Ekimei", first_str),
    scale:          Ident(StationSize)          => Pair("Ekikibo", first_str_parse),
    timetable_mode: Ident(StationTimetableMode) => Pair("Ekijikokukeisiki", first_str_parse),
}

ir_enum! {
    DiagramLineStyle;
    Solid    => "SenStyle_Jissen",
    Dashed   => "SenStyle_Hasen",
    Dotted   => "SenStyle_Tensen",
    DashDot => "SenStyle_Ittensasen",
}

ir! {
    ServiceClass<'a>;
    name:                 Ident(Str<'a>)          => Pair("Syubetsumei", first_str),
    short_name:           Option(Str<'a>)         => Pair("Ryakusyou", first_str),
    timetable_text_color: Ident(Color)            => Pair("JikokuhyouMojiColor", first_str_parse),
    diagram_line_color:   Ident(Color)            => Pair("DiagramSenColor", first_str_parse),
    diagram_line_style:   Ident(DiagramLineStyle) => Pair("DiagramSenStyle", first_str_parse),
    is_hidden:            Default(bool, || false) => Pair("Hidden", first_bool)
}

ir! {
    Diagram<'a>;
    name:           Ident(Str<'a>) => Pair("DiaName", first_str),
    outbound_trips: Vec(Trip<'a>)  => ObjectHierarchy(&["Kudari", "Ressya"], Trip::try_from),
    inbound_trips:  Vec(Trip<'a>)  => ObjectHierarchy(&["Nobori", "Ressya"], Trip::try_from),
}

impl<'dia> Diagram<'dia> {
    /// Given the list of stations, return an iterator that produces (&[`Trip`], iterator of
    /// (&[`Station`], &[`TimetableEntry`]))
    ///
    /// Each item in the iterator is the schedule from the trip's view. Timetable entries with
    /// [`ServiceMode::NoOperation`] are skipped.
    pub fn trip_views<'stn>(
        &'dia self,
        stations: &'stn [Station],
    ) -> impl Iterator<
        Item = (
            &'dia Trip<'dia>,
            impl Iterator<Item = (&'stn Station<'stn>, &'dia TimetableEntry)>,
        ),
    >
    where
        'dia: 'stn,
    {
        fn is_in_operation((_stn, entry): &(&Station, &TimetableEntry)) -> bool {
            !matches!(entry.service_mode, ServiceMode::NoOperation)
        }
        std::iter::chain(
            self.outbound_trips.iter().map(|trip| {
                let iter = stations.iter().zip(trip.timetable.iter()).filter(is_in_operation);
                (trip, Either::Left(iter))
            }),
            self.inbound_trips.iter().map(|trip| {
                let iter = stations.iter().rev().zip(trip.timetable.iter()).filter(is_in_operation);
                (trip, Either::Right(iter))
            }),
        )
    }
}

ir! {
    Trip<'a>;
    direction: Ident(Direction)           => Pair("Houkou", first_str_parse),
    call_sign: Option(Str<'a>)            => Pair("Ressyabangou", first_str),
    series:    Option(Str<'a>)            => Pair("Ressyamei", first_str),
    series_num: Option(Str<'a>)           => Pair("Gousuu", first_str),
    service_class_index: Option(usize)    => Pair("Syubetsu", first_str_parse),
    comment:   Option(Str<'a>)            => Pair("Bikou", first_str),
    timetable: Ident(Vec<TimetableEntry>) => Custom(parse_timetable_entries),
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::ast::ObjectBody;
    #[test]
    fn one() {
        let f = include_str!("../test/sample.oud2");
        let ast = ObjectBody::try_from(f).unwrap();
        match Root::try_from(ast.as_slice()) {
            Ok(root) => {
                // dbg!(root);
                dbg!(root.route.stations);
            }
            Err(e) => panic!("{}", e.display(f)),
        }
    }
}
