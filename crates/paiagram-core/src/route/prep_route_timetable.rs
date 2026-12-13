// SPDX-License-Identifier: MPL-2.0
use ecow::{EcoVec, eco_vec};
use serde::{Deserialize, Serialize};

use crate::TripKey;
use crate::route::sort_route_timetable::sort_timetable_columns;
use crate::route::{MareyCache, MareyPoint, RouteIntervals, SortMethod};
use crate::trip::{EstimateEntry, TEstimate};

/// An entry in the timetable grid
#[derive(Clone, Copy)]
pub enum TimetableCell {
    /// Trip is not in operation right now. Displayed as dots
    Inactive,
    /// Trip is active
    Active(TEstimate, EstimateEntry),
}

impl TimetableCell {
    // const MARK_END_OF_SCHEDULE: char = '▔';
    // TODO: update glyphs in timetable font
    pub const MARK_END_OF_SCHEDULE: &'static str = "=====";
    pub const MARK_BYPASS: char = '║';
    pub const MARK_INACTIVE: char = '‥';
    pub const MARK_NONSTOP: char = '⇂';

    /// Tells if the entry is inactive
    pub fn is_inactive(&self) -> bool {
        match self {
            Self::Inactive => true,
            Self::Active(..) => false,
        }
    }
    /// Tells if the entry is active
    pub fn is_active(&self) -> bool {
        match self {
            Self::Inactive => false,
            Self::Active(..) => true,
        }
    }
    /// Converts the active entry to an Option
    pub fn active(&self) -> Option<(&TEstimate, &EstimateEntry)> {
        match self {
            Self::Inactive => None,
            Self::Active(a, b) => Some((a, b)),
        }
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
    pub struct TimetableFlags: u8 {
        const ARRIVAL   = 1 << 0;
        const TRACK     = 1 << 1;
        const DEPARTURE = 1 << 2;
    }
}

impl Default for TimetableFlags {
    fn default() -> Self {
        Self::DEPARTURE
    }
}

/// A column in the timetable
pub type TimetableColumn = (TripKey, EcoVec<TimetableCell>);

/// The timetable to be displayed.
#[derive(Default, Clone)]
pub struct RouteTimetable {
    /// Outbound trips, going downwards in a diagram.
    pub outbound_cols: EcoVec<TimetableColumn>,
    /// Inbound trips, going upwards in a diagram.
    pub inbound_cols: EcoVec<TimetableColumn>,
}

impl RouteTimetable {
    pub fn new(cache: MareyCache, route_intervals: &RouteIntervals) -> Self {
        puffin::profile_function!();
        // Using Slice::chunk_by here because I am cool 😎
        let d = Self::default();
        let mut ret = cache.iter().fold(d, |Self { outbound_cols, inbound_cols }, (key, lines)| {
            Self {
                // Outbound trips travel towards the last station, i.e. curr idx greater than prev
                outbound_cols: lines
                    .iter()
                    .flat_map(|segment| segment.chunk_by(|prev, curr| prev.2 < curr.2))
                    .filter(|segment| segment.len() >= 2) // filter out invalid candidates
                    .fold(outbound_cols, |columns, segment| {
                        merge_or_push_columns(columns, segment, *key, route_intervals, false)
                    }),
                // Inbound trips travel towards the first station, i.e. curr idx smaller than prev
                inbound_cols: lines
                    .iter()
                    .flat_map(|segment| segment.chunk_by(|prev, curr| prev.2 > curr.2))
                    .filter(|segment| segment.len() >= 2)
                    .fold(inbound_cols, |columns, segment| {
                        merge_or_push_columns(columns, segment, *key, route_intervals, true)
                    }),
            }
        });
        // normalize return value
        for (_, col) in std::iter::chain(
            ret.inbound_cols.make_mut().iter_mut(),
            ret.outbound_cols.make_mut().iter_mut(),
        ) {
            let Some(last_row) = col.iter().rposition(TimetableCell::is_active) else {
                continue;
            };
            col.truncate(last_row + 1);
        }
        ret
    }
    pub fn sort(&mut self, methods: &[SortMethod]) {
        sort_timetable_columns(self.inbound_cols.make_mut(), methods);
        sort_timetable_columns(self.outbound_cols.make_mut(), methods);
    }
}

/// Populate the table given the previous state
fn merge_or_push_columns(
    mut columns: EcoVec<TimetableColumn>,
    new_segment: &[MareyPoint],
    trip_key: TripKey,
    intervals: &RouteIntervals,
    reverse: bool,
) -> EcoVec<TimetableColumn> {
    // Ignore entries that are not on station boundaries
    let new_segment = new_segment.iter().filter(|point| point.2.is_at_boundary());
    let Some(first_station) = new_segment.clone().next().map(|p| p.2.station() as usize) else {
        return columns;
    };
    // Columns are stored in travel order. Inbound trips start at the highest station index,
    // so their rows are counted from the end to keep row 0 as the first station visited.
    let first_row = if reverse {
        intervals.len().saturating_sub(1).saturating_sub(first_station)
    } else {
        first_station
    };
    // Merge the current column to the previous column iff...
    let curr_col = if let Some((last_key, col)) = columns.make_mut().last_mut() // table's not empty
        && *last_key == trip_key     // Previous column is the same trip as the current one
        && let Some(prev_last_row) = // New cells don't collide with previous populated cells
            col.iter().rposition(TimetableCell::is_active)
        && prev_last_row < first_row
    {
        col // don't place new rows above existing rows so only one check
    } else {
        columns.push((trip_key, eco_vec![TimetableCell::Inactive; intervals.len()]));
        &mut columns.make_mut().last_mut().unwrap().1
    };
    for (cell, &(estimate, estimate_entry, _)) in
        curr_col.make_mut()[first_row..].iter_mut().zip(new_segment)
    {
        *cell = TimetableCell::Active(estimate, estimate_entry)
    }
    columns
}
