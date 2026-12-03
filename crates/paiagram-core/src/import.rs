//! # Import
//! Handles foreign formats such as GTFS Schedule, qETRC/pyETRC, and OuDiaSecond.

use std::io;

use crate::World;
// use crate::import::oudia::OudFileType;
use crate::time::TimetableDuration;
use crate::units::time::TimetableTime;

mod gtfs;
// mod oudia;
mod pyetgr;

fn normalize_times<'a>(mut time_iter: impl Iterator<Item = &'a mut TimetableTime> + 'a) {
    let Some(mut previous_time) = time_iter.next().copied() else {
        return;
    };
    for time in time_iter {
        while *time < previous_time {
            *time += TimetableDuration(86400);
        }
        previous_time = *time;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImportMode {
    /// Keep the current world and add the imported entities to it.
    Merge,
    /// Discard the current world and replace it with the imported one.
    Replace,
}

#[derive(Clone, Copy)]
pub enum ImportType {
    /// qETRC and pyETRC JSON
    Pyetgr,
    /// OuDia in Shift-JIS
    OuDia,
    /// OuDiaSecond in UTF8
    OuDiaSecond,
    /// GTFS Zip
    Gtfs,
    /// Paiagram's .paia
    PaiagramPaia,
    /// Paiagram's debug RON format
    PaiagramRon,
    /// For debugging
    #[cfg(debug_assertions)]
    BuiltinOud2,
}

impl ImportType {
    pub fn file_extensions(&self) -> &[&'static str] {
        match self {
            Self::Pyetgr => &["json", "pyetgr"],
            Self::OuDia => &["oud"],
            Self::OuDiaSecond => &["oud2"],
            Self::Gtfs => &["zip"],
            Self::PaiagramPaia => &["paia"],
            Self::PaiagramRon => &["ron"],
            #[cfg(debug_assertions)]
            Self::BuiltinOud2 => &[],
        }
    }
}

pub fn make_world(
    data: &[u8],
    import_content: ImportType,
) -> Result<World, Box<dyn std::error::Error>> {
    puffin::profile_function!();
    match import_content {
        ImportType::Pyetgr => {
            pyetgr::parse_pyetgr(data).ok_or(Box::new(io::Error::other("Failed!")))
        }
        // ImportType::OuDia => oudia::parse_oudia(OudFileType::OuDia(data)),
        ImportType::OuDia => todo!(),
        // ImportType::OuDiaSecond => {
        //     oudia::parse_oudia(OudFileType::OuDiaSecond(&str::from_utf8(data)?))
        // }
        ImportType::OuDiaSecond => todo!(),
        ImportType::Gtfs => gtfs::parse_gtfs(data),
        ImportType::PaiagramPaia => {
            Ok(crate::SaveData::from_reader(data).map_err(io::Error::other)?.into_world())
        }
        ImportType::PaiagramRon => todo!(),
        #[cfg(debug_assertions)]
        // ImportType::BuiltinOud2 => oudia::parse_oudia(OudFileType::OuDiaSecond(include_str!(
        //     "../../paiagram-oudia/test/sample.oud2"
        // ))),
        ImportType::BuiltinOud2 => todo!(),
    }
}
