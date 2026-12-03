// SPDX-License-Identifier: MPL-2.0
use std::num::ParseIntError;
use std::str::FromStr;

use crate::ast::{Ast, Str};
use crate::timetable::{
    Color, Direction, ParseDirectionError, ParseServiceModeError, ParseTimetableEntryError,
    ServiceMode, TimetableEntry, parse_timetable_entries,
};

mod macros;
use either::Either;
use logos::{Source, Span};
use macros::{AstAccessMode, IrFieldMode, ir};
use thiserror::Error;

#[derive(Error, Debug)]
#[error(
    "Failed to parse `{}.{}`: {source}",
    ir_struct.unwrap_or("UNKNOWN"),
    field.unwrap_or("UNKNOWN")
)]
pub struct ParseIrError {
    pub ir_struct: Option<&'static str>,
    pub field: Option<&'static str>,
    pub span: Option<Span>,
    pub source: ParseIrErrorKind,
}

impl ParseIrError {
    /// Populate missing data as we propagate the error.
    pub(crate) fn populate<T>(self, field: &'static str, span: Option<Span>) -> Self {
        Self {
            ir_struct: self.ir_struct.or(Some(std::any::type_name::<T>())),
            field: self.field.or(Some(field)),
            span: self.span.or(span),
            source: self.source,
        }
    }
    /// Display the error
    pub fn display<'src, 'err>(&'err self, src: &'src str) -> ParseIrErrorDisplay<'src, 'err> {
        ParseIrErrorDisplay { src, err: &self }
    }
}

/// Struct for displaying [`ParseIrError`].
pub struct ParseIrErrorDisplay<'src, 'err> {
    pub(crate) src: &'src str,
    pub(crate) err: &'err ParseIrError,
}

impl<'src, 'err> std::fmt::Display for ParseIrErrorDisplay<'src, 'err> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(span) = self.err.span.clone()
            && let Some(slice) = self.src.slice(span.clone())
        {
            let line = self.src[..span.start].matches('\n').count() + 1;
            writeln!(f, "Error: {}\nOn line {line} in input:\n{slice}", self.err)
        } else {
            writeln!(f, "Error: {}", self.err)
        }
    }
}

#[derive(Error, Debug)]
pub enum ParseIrErrorKind {
    #[error("Failed to parse service mode: {0}")]
    ParseServiceModeError(#[from] ParseServiceModeError),
    #[error("Field is missing")]
    MissingField,
    #[error("The field exists, but it is missing data")]
    MissingData,
    #[error("Failed to parse integer: {0}")]
    ParseIntError(#[from] ParseIntError),
    #[error("Failed to parse timetable entry: {0}")]
    ParseTimetableEntryError(#[from] ParseTimetableEntryError),
    #[error("Failed to parse direction: {0}")]
    ParseDirectionError(#[from] ParseDirectionError),
    #[error("Failed to parse AST: {0}")] // TODO: do not discard the error
    ParseAstError(String),
}

impl From<ParseIrErrorKind> for ParseIrError {
    fn from(source: ParseIrErrorKind) -> Self {
        Self { ir_struct: None, field: None, span: None, source }
    }
}

pub type Result<T> = std::result::Result<T, ParseIrError>;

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
    name:               Ident(Str<'a>) => Pair("Syubetsumei", first_str),
    diagram_line_color: Ident(Color)   => Pair("DiagramSenColor", first_str_parse::<Color>),
}

ir! {
    Diagram<'a>;
    name:           Ident(Str<'a>) => Pair("DiaName", first_str),
    outbound_trips: Vec(Trip<'a>)  => ObjectObject(&["Kudari", "Ressya"], Trip::try_from),
    inbound_trips:  Vec(Trip<'a>)  => ObjectObject(&["Nobori", "Ressya"], Trip::try_from),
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
    name:      Option(Str<'a>)            => Pair("Ressyabangou", first_str),
    direction: Ident(Direction)           => Pair("Houkou", first_str_parse::<Direction>),
    service_class_index: Option(usize)    => Pair("Syubetsu", first_str_parse::<usize>),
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
                dbg!(root);
            }
            Err(e) => panic!("{}", e.display(f)),
        }
    }
}
