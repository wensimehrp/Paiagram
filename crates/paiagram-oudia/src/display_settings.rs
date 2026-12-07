// SPDX-License-Identifier: MPL-2.0
// long and nasty definitions

use std::num::NonZeroUsize;
use std::str::FromStr;

use ecow::EcoString;

use crate::ast::SerializeToOud;
use crate::ir::macros::{ir, ir_enum};
use crate::ir::{Color, ParseIrErrorKind, first_bool, first_str_parse};

/// A font definition in a `DispProp` block.
#[derive(Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Font {
    pub point_text_height: Option<NonZeroUsize>,
    pub logical_unit_text_height: Option<NonZeroUsize>,
    pub logical_unit_cell_height: Option<NonZeroUsize>,
    pub name: EcoString,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike_out: bool,
    pub escapement: Option<NonZeroUsize>,
}

impl SerializeToOud for Font {
    #[rustfmt::skip]
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        // The face name is always written.
                                                              write!(buf, "Facename={}", self.name)?;
        if let Some(height) = self.point_text_height        { write!(buf, ";PointTextHeight={height}")?; }
        if let Some(height) = self.logical_unit_text_height { write!(buf, ";LogicalunitTextHeight={height}")?; }
        if let Some(height) = self.logical_unit_cell_height { write!(buf, ";LogicalunitCellHeight={height}")?; }
        if self.bold                                        { write!(buf, ";Bold=1")?; }
        if self.italic                                      { write!(buf, ";Itaric=1")?; }
        if self.underline                                   { write!(buf, ";Underline=1")?; }
        if self.strike_out                                  { write!(buf, ";StrikeOut=1")?; }
        if let Some(escapement) = self.escapement           { write!(buf, ";Escapement={escapement}")?; }
        Ok(())
    }
}

impl FromStr for Font {
    type Err = ParseIrErrorKind;

    #[rustfmt::skip]
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        let mut font = Self::default();
        let mut has_facename = false;
        for (key, val) in s.split(';').filter_map(|crumb| crumb.split_once('=')) {
            if val.is_empty() {
                continue;
            }
            use NonZeroUsize as Nzu;
            match key {
                "PointTextHeight"       => font.point_text_height        = Nzu::new(val.parse()?),
                "LogicalunitTextHeight" => font.logical_unit_text_height = Nzu::new(val.parse()?),
                "LogicalunitCellHeight" => font.logical_unit_cell_height = Nzu::new(val.parse()?),
                "Facename"              => { font.name = val.into(); has_facename = true; }
                "Bold"                  => font.bold       = val != "0",
                "Itaric"                => font.italic     = val != "0",
                "Underline"             => font.underline  = val != "0",
                "StrikeOut"             => font.strike_out = val != "0",
                "Escapement"            => font.escapement = Nzu::new(val.parse()?),
                _ => {}
            }
        }
        if !has_facename {
            return Err(ParseIrErrorKind::MissingField("Facename"));
        }
        Ok(font)
    }
}

ir_enum! {
    ExternalStationDisplay;
    InitialAndNumber => "0",
    InitialOnly      => "1",
    NumberOnly       => "2",
    None             => "3",
}

ir_enum! {
    SecondRounding;
    Down    => "0",
    Nearest => "1",
    Up      => "2",
}

use ExternalStationDisplay as Esd;
use NonZeroUsize as Nzu;
use SecondRounding as ScR;

ir! {
    DisplaySettings;
    timetable_fonts:               Vec(Font)     => Pair("JikokuhyouFont", first_str_parse),
    timetable_vertical_font:       Option(Font)  => Pair("JikokuhyouVFont", first_str_parse),
    diagram_station_font:          Option(Font)  => Pair("DiaEkimeiFont", first_str_parse),
    diagram_time_font:             Option(Font)  => Pair("DiaJikokuFont", first_str_parse),
    diagram_trip_font:             Option(Font)  => Pair("DiaRessyaFont", first_str_parse),
    block_table_font:              Option(Font)  => Pair("OperationTableFont", first_str_parse),
    block_table_time_font:         Option(Font)  => Pair("AllOperationTableJikokuFont", first_str_parse),
    comment_font:                  Option(Font)  => Pair("CommentFont", first_str_parse),
    diagram_text_color:            Option(Color) => Pair("DiaMojiColor", first_str_parse),
    diagram_background_colors:     Vec(Color)    => Pair("DiaBackColor", first_str_parse),
    diagram_trip_color:            Option(Color) => Pair("DiaRessyaColor", first_str_parse),
    diagram_axis_color:            Option(Color) => Pair("DiaJikuColor", first_str_parse),
    timetable_background_colors:   Vec(Color)    => Pair("JikokuhyouBackColor", first_str_parse),
    standard_time_too_early_color: Option(Color) => Pair("StdOpeTimeLowerColor", first_str_parse),
    standard_time_too_late_color:  Option(Color) => Pair("StdOpeTimeHigherColor", first_str_parse),
    standard_time_undefined_color: Option(Color) => Pair("StdOpeTimeUndefColor", first_str_parse),
    standard_time_illegal_color:   Option(Color) => Pair("StdOpeTimeIllegalColor", first_str_parse),
    block_text_color:              Option(Color) => Pair("OperationStringColor", first_str_parse),
    block_grid_color:              Option(Color) => Pair("OperationGridColor", first_str_parse),
    station_name_width:                     Default(Nzu,  || Nzu::new(6).unwrap())  => Pair("EkimeiLength", first_str_parse),
    timetable_trip_width:                   Default(Nzu,  || Nzu::new(5).unwrap())  => Pair("JikokuhyouRessyaWidth", first_str_parse),
    arbitrary_second_inc_dec_1:             Default(i32,  || 5)                     => Pair("AnySecondIncDec1", first_str_parse),
    arbitrary_second_inc_dec_2:             Default(i32,  || 15)                    => Pair("AnySecondIncDec2", first_str_parse),
    display_trip_names:                     Default(bool, || true)                  => Pair("DisplayRessyamei", first_bool),
    display_external_station_origin_side:   Default(bool, || false)                 => Pair("DisplayOuterTerminalEkimeiOriginSide", first_bool),
    display_external_station_terminal_side: Default(bool, || false)                 => Pair("DisplayOuterTerminalEkimeiTerminalSide", first_bool),
    external_station_display:               Default(Esd,  || Esd::InitialAndNumber) => Pair("DiagramDisplayOuterTerminal", first_str_parse),
    arrival_second_rounding:                Default(ScR,  || ScR::Down)             => Pair("SecondRoundChaku", first_str_parse),
    departure_second_rounding:              Default(ScR,  || ScR::Down)             => Pair("SecondRoundHatsu", first_str_parse),
    display_2400:                           Default(bool, || false)                 => Pair("Display2400", first_bool),
    operation_number_rows:                  Default(Nzu,  || Nzu::new(1).unwrap())  => Pair("OperationNumberRows", first_str_parse),
    display_in_out_link_code:               Default(bool, || false)                 => Pair("DisplayInOutLinkCode", first_bool),
}

impl Default for DisplaySettings {
    #[rustfmt::skip]
    fn default() -> Self {
        let font = |point_text_height, name: &str| Font {
            point_text_height: NonZeroUsize::new(point_text_height),
            name: name.into(),
            ..Font::default()
        };
        Self {
            timetable_fonts: vec![
                font(9, "Meiryo UI"),
                Font { bold: true, ..font(9, "Meiryo UI") },
                Font { italic: true, ..font(9, "Meiryo UI") },
                Font { bold: true, italic: true, ..font(9, "Meiryo UI") },
                font(9, "Meiryo UI"),
                font(9, "Meiryo UI"),
                font(9, "Meiryo UI"),
                font(9, "Meiryo UI"),
            ],
            timetable_vertical_font:                Some(font(9, "@Meiryo UI")),
            diagram_station_font:                   Some(font(9, "Meiryo UI")),
            diagram_time_font:                      Some(font(9, "Meiryo UI")),
            diagram_trip_font:                      Some(font(9, "Meiryo UI")),
            block_table_font:                       Some(font(9, "Meiryo UI")),
            block_table_time_font:                  Some(font(8, "Meiryo UI")),
            comment_font:                           Some(font(9, "Meiryo UI")),
            diagram_text_color:                     Some(Color([0, 0, 0])),
            diagram_background_colors:              vec![Color([255, 255, 255]); 5],
            diagram_trip_color:                     Some(Color([0, 0, 0])),
            diagram_axis_color:                     Some(Color([192, 192, 192])),
            timetable_background_colors:            vec![
                                                        Color([255, 255, 255]),
                                                        Color([240, 240, 240]),
                                                        Color([255, 255, 255]),
                                                        Color([255, 255, 255]),
                                                    ],
            standard_time_too_early_color:          Some(Color([255, 224, 224])),
            standard_time_too_late_color:           Some(Color([224, 255, 255])),
            standard_time_undefined_color:          Some(Color([255, 255, 128])),
            standard_time_illegal_color:            Some(Color([160, 160, 160])),
            block_text_color:                       Some(Color([0, 0, 0])),
            block_grid_color:                       Some(Color([0, 0, 0])),
            station_name_width:                     NonZeroUsize::new(6).unwrap(),
            timetable_trip_width:                   NonZeroUsize::new(5).unwrap(),
            arbitrary_second_inc_dec_1:             5,
            arbitrary_second_inc_dec_2:             15,
            display_trip_names:                     true,
            display_external_station_origin_side:   false,
            display_external_station_terminal_side: false,
            external_station_display:               ExternalStationDisplay::InitialAndNumber,
            arrival_second_rounding:                SecondRounding::Down,
            departure_second_rounding:              SecondRounding::Down,
            display_2400:                           false,
            operation_number_rows:                  NonZeroUsize::new(1).unwrap(),
            display_in_out_link_code:               false,
        }
    }
}
