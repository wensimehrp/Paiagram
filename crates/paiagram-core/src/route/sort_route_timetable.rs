// SPDX-License-Identifier: MPL-2.0

use std::cmp::Ordering;

use RouteTimetableEntry::{Active, NotInOperation};

use crate::route::prep_route_timetable::{RouteTimetableEntry, TimetableColumn};

/// What gets sorted to the front
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SortPosition {
    /// Smaller first. E.g., entry with smaller station row gets sorted to the front
    SmallerFirst,
    /// Larger first. E.g., entry with larger earliest departure time gets sorted to the front
    LargerFirst,
}

pub fn sort_timetable_columns(col: &mut [TimetableColumn], methods: &[SortMethod]) {
    col.sort_unstable_by(|(a_key, a), (b_key, b)| {
        for method in methods {
            let res = method.cmp(a, b);
            if res != Ordering::Equal {
                return res;
            }
        }
        // tie breaker
        a_key.cmp(b_key)
    });
}

/// How to sort the columns
#[derive(Debug, Clone)]
pub enum SortMethod {
    /// Check the first row that's not [`NotInOperation`]
    FirstStationRow(SortPosition),
    /// Check the earliest departure time.
    EarliestDepartureTime(SortPosition),
    /// Check the time at an anchor station.
    DepartureTimeAtAnchor(usize, SortPosition),
}

impl SortMethod {
    fn cmp(&self, a: &[RouteTimetableEntry], b: &[RouteTimetableEntry]) -> Ordering {
        match self {
            Self::FirstStationRow(position) => {
                let pos = |s: &[_]| s.iter().position(|entry| !matches!(entry, NotInOperation));
                let ord = Ord::cmp(&pos(a), &pos(b));
                if matches!(position, SortPosition::SmallerFirst) { ord } else { ord.reverse() }
            }
            Self::EarliestDepartureTime(position) => {
                let dep = |s: &[_]| {
                    s.iter().find_map(|entry| match entry {
                        NotInOperation => None,
                        Active(estimate, _) => Some(estimate.dep),
                    })
                };
                let ord = Ord::cmp(&dep(a), &dep(b));
                if matches!(position, SortPosition::SmallerFirst) { ord } else { ord.reverse() }
            }
            &Self::DepartureTimeAtAnchor(idx, position) => {
                let dep = |s: &[_]| {
                    s.get(idx).and_then(|entry| match entry {
                        NotInOperation => None,
                        Active(estimate, _) => Some(estimate.dep),
                    })
                };
                let ord = Ord::cmp(&dep(a), &dep(b));
                if matches!(position, SortPosition::SmallerFirst) { ord } else { ord.reverse() }
            }
        }
    }
}
