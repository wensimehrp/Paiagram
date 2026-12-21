// SPDX-License-Identifier: MPL-2.0

use std::num::ParseIntError;
use std::str::FromStr;

use crate::Time;
use crate::ast::SerializeToOud;
use crate::diagram::Diagram;
use crate::display_settings::DisplaySettings;
use crate::macros::new_ir;

pub(crate) mod error;
pub(crate) mod macros;
use ecow::EcoString;
use ecow::string::ToEcoString;
use error::Result;
pub use error::{ParseIrError, ParseIrErrorDisplay, ParseIrErrorKind};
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
    Ok(s != "0" && !s.is_empty())
}

/// Color in RGB
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Color(pub [u8; 3]);

impl SerializeToOud for Color {
    fn serialize_oud_to(&self, buf: &mut impl std::io::Write) -> std::io::Result<()> {
        write!(buf, "00{:02X}{:02X}{:02X}", self.0[2], self.0[1], self.0[0])
    }
}

impl FromStr for Color {
    type Err = ParseIntError;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        let bgr = u32::from_str_radix(s, 16)?;
        let r = (bgr & 0xff) as u8;
        let g = (bgr >> 08 & 0xff) as u8;
        let b = (bgr >> 16 & 0xff) as u8;
        Ok(Color([r, g, b]))
    }
}

ir_enum! {
    /// Supported list of file formats.
    #[derive(PartialOrd)]
    FileFormat;
    OuDia1_01 => "OuDia.1.01",
    OuDia1_02 => "OuDia.1.02",
    OuDiaSecond1_10 => "OuDiaSecond.1.10",
    OuDiaSecond1_11 => "OuDiaSecond.1.11",
    OuDiaSecond1_12 => "OuDiaSecond.1.12",
    OuDiaSecond1_13 => "OuDiaSecond.1.13",
    OuDiaSecond1_14 => "OuDiaSecond.1.14",
    OuDiaSecond1_15 => "OuDiaSecond.1.15",
    OuDiaSecond1_16 => "OuDiaSecond.1.16",
    OuDiaSecond1_17 => "OuDiaSecond.1.17",
    OuDiaSecond1_18 => "OuDiaSecond.1.18",
}

impl FileFormat {
    pub fn is_oudia(&self) -> bool {
        self <= &Self::OuDia1_02
    }
    pub fn is_oudiasecond(&self) -> bool {
        self >= &Self::OuDiaSecond1_10
    }
}

use crate::versions::*;

new_ir! {
    /// The root of the OuDia file format.
    NewRoot;
    @[O102..=S118] file_format:      Ident(FileFormat)      => Pair("FileType"; first_str_parse),
    @[O102..=S118] route:            Ident(Route)           => Object("Rosen"; Route::try_from),
    @[O102..=S118] display_settings: Ident(DisplaySettings) => Object("DispProp"; DisplaySettings::try_from),
    @[O102..=S118] windows:          Ident(Windows)         => Object("WindowPlacement"; Windows::try_from),
    @[O102..=S118] comment:          Ident(EcoString)       => Pair("FileTypeAppComment"; first_str),
}

ir! {
    /// The root of the OuDia file format.
    Root;
    file_format:      Ident(FileFormat)      => Pair("FileType", first_str_parse),
    route:            Ident(Route)           => Object("Rosen", Route::try_from),
    display_settings: Ident(DisplaySettings) => Object("DispProp", DisplaySettings::try_from),
    windows:          Option(Windows)        => Object("WindowPlacement", Windows::try_from),
    comment:          Option(EcoString)      => Pair("FileTypeAppComment", first_str),
    @extra_serde_methods {
        /// Serialize the content to a String.
        /// The string will use `\n` line delimiter and contains a [BOM].
        ///
        /// [BOM]: https://en.wikipedia.org/wiki/Byte_order_mark
        fn to_oud_string(&self) -> std::io::Result<String> {
            use std::io::Write;
            // 1 MiB buffer. Should be enough for most files.
            let mut buf = Vec::with_capacity(1024 * 1024);
            write!(buf, "\u{feff}")?;
            self.serialize_oud_to(&mut buf)?;
            // FIXME: we never write non-utf8 sequences, so maybe use
            // String::from_utf8_unchecked in this case?
            String::from_utf8(buf).map_err(std::io::Error::other)
        }
        /// Serialize the content to a Shift-JIS encoded `Vec<u8>` vector.
        /// The string will use `\n` line delimiter.
        fn to_shift_jis_string(&self) -> std::io::Result<Vec<u8>> {
            // 1 MiB buffer. Should be enough for most files.
            let mut buf = Vec::with_capacity(1024 * 1024);
            self.serialize_oud_to(&mut buf)?;
            let slice = str::from_utf8(&buf).map_err(std::io::Error::other)?;
            let (s, _, _) = encoding_rs::SHIFT_JIS.encode(slice);
            Ok(s.to_vec())
        }
    }
}

ir! {
    Route;
    name:                Ident(EcoString)  => Pair("Rosenmei", first_str),
    outbound_short_name: Option(EcoString) => Pair("KudariDiaAlias", first_str),
    inbound_short_name:  Option(EcoString) => Pair("NoboriDiaAlias", first_str),
    diagram_start_time:  Default(Time, || Time::from_seconds(0)) => Pair("KitenJikoku", first_str_parse),
    stations:            Vec(Station)      => Object("Eki", Station::try_from),
    service_classes:     Vec(ServiceClass) => Object("Ressyasyubetsu", ServiceClass::try_from),
    diagrams:            Vec(Diagram)      => Object("Dia", Diagram::try_from),
    comment:             Option(EcoString) => Pair("Comment", first_str),
}

impl Route {
    /// Create a new, empty route
    pub fn new(name: EcoString) -> Self {
        Self {
            name,
            outbound_short_name: None,
            inbound_short_name: None,
            diagram_start_time: Time::from_seconds(0),
            stations: Vec::new(),
            service_classes: Vec::new(),
            diagrams: Vec::new(),
            comment: None,
        }
    }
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
    name:                       Ident(EcoString)   => Pair("Ekimei", first_str),
    timetable_short_name:       Option(EcoString)  => Pair("EkimeiJikokuRyaku", first_str),
    diagram_short_name:         Option(EcoString)  => Pair("EkimeiDiaRyaku", first_str),
    scale:                      Ident(StationSize) => Pair("Ekikibo", first_str_parse),
    /// The default track's index used by outbound trips if the outbound trip doesn't specify one.
    outbound_default_track_idx: Option(usize)      => Pair("DownMain", first_str_parse),
    /// The default track's index used by inbound trips if the inbound trip doesn't specify one.
    inbound_default_track_idx:  Option(usize)      => Pair("UpMain", first_str_parse),
    /// A station may contain multiple tracks. A track may also optionally be a part of a platform.
    tracks:         Vec(Track) => Object("EkiTrack2Cont", "EkiTrack2", Track::try_from),
    /// How the station is displayed on a Japanese style timetable.
    timetable_mode: Ident(StationTimetableMode)    => Pair("Ekijikokukeisiki", first_str_parse),
}

ir! {
    Track;
    name:               Ident(EcoString)  => Pair("TrackName", first_str),
    short_name:         Ident(EcoString)  => Pair("TrackRyakusyou", first_str),
    inbound_short_name: Option(EcoString) => Pair("TrackNoboriRyakusyou", first_str),
}

ir_enum! {
    DiagramLineStyle;
    Solid   => "SenStyle_Jissen",
    Dashed  => "SenStyle_Hasen",
    Dotted  => "SenStyle_Tensen",
    DashDot => "SenStyle_Ittensasen",
}

ir_enum! {
    StopMarkDrawMode;
    DrawOnStop => "EStopMarkDrawType_DrawOnStop",
    Nothing    => "EStopMarkDrawType_Nothing",
    DrawOnPass => "EStopMarkDrawType_DrawOnPass",
}

ir! {
    ServiceClass;
    name:                 Ident(EcoString)        => Pair("Syubetsumei", first_str),
    short_name:           Option(EcoString)       => Pair("Ryakusyou", first_str),
    timetable_text_color: Ident(Color)            => Pair("JikokuhyouMojiColor", first_str_parse),
    timetable_font_idx:   Option(usize)           => Pair("JikokuhyouFontIndex", first_str_parse),
    diagram_line_color:   Ident(Color)            => Pair("DiagramSenColor", first_str_parse),
    diagram_line_style:   Ident(DiagramLineStyle) => Pair("DiagramSenStyle", first_str_parse),
    diagram_line_is_bold: Default(bool, || false) => Pair("DiagramSenIsBold", first_bool),
    stop_mark_draw_mode:  Default(StopMarkDrawMode, || StopMarkDrawMode::DrawOnStop)
                       => Pair("StopMarkDrawType", first_str_parse),
    parent_service_class_idx: Option(usize) => Pair("ParentSyubetsuIndex", first_str_parse),
    is_hidden:            Default(bool, || false) => Pair("Hidden", first_bool)
}

ir! {
    Windows;
    route_view_width: Option(usize) => Pair("RosenViewWidth", first_str_parse),
    windows:          Vec(Window)   => Object("ChildWindow", Window::try_from),
}

ir_enum! {
    WindowType;
    OutboundTimetable       => "0",
    InboundTimetable        => "1",
    Diagram                 => "2",
    OutboundCustomTimetable => "3",
    InboundCustomTimetable  => "4",
    Blocks                  => "5",
    BlocksBoxDiagram        => "6",
}

ir! {
    Window;
    window_type: Ident(WindowType) => Pair("WindowType", first_str_parse),
    diagram_idx: Ident(usize)      => Pair("DiaIndex", first_str_parse),
    pos_x:       Ident(usize)      => Pair("XPos", first_str_parse),
    pos_y:       Ident(usize)      => Pair("YPos", first_str_parse),
    width:       Ident(usize)      => Pair("XSize", first_str_parse),
    height:      Ident(usize)      => Pair("YSize", first_str_parse),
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

    #[cfg(feature = "serde")]
    #[test]
    fn serialize() {
        let root = Root {
            file_format: FileFormat::OuDiaSecond1_18,
            route: Route::new("bar".into()),
            display_settings: DisplaySettings::default(),
            windows: None,
            comment: None,
        };
        serde_json::to_string(&root).unwrap();
    }
}
