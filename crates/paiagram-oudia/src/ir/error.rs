use std::num::ParseIntError;

use logos::Span;
use thiserror::Error;

use crate::timetable::{ParseServiceModeError, ParseTimetableEntryError};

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
            && let Some(slice) = self.src.get(span.clone())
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
    #[error("Failed to parse AST: {0}")]
    ParseAstError(String),
    #[error("Failed to parse enum: expected one of {0:?}, got {1}")]
    ParseEnumError(&'static [&'static str], String),
}

impl From<ParseIrErrorKind> for ParseIrError {
    fn from(source: ParseIrErrorKind) -> Self {
        Self { ir_struct: None, field: None, span: None, source }
    }
}

pub type Result<T> = std::result::Result<T, ParseIrError>;
