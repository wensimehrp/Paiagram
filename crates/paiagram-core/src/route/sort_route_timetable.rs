// SPDX-License-Identifier: MPL-2.0

use std::cmp::Ordering;

use crate::route::prep_route_timetable::{TimetableCell, TimetableColumn};

/// What gets sorted to the front
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SortOrder {
    /// Smaller first. E.g., entry with smaller station row gets sorted to the front
    SmallerFirst,
    /// Larger first. E.g., entry with larger earliest departure time gets sorted to the front
    LargerFirst,
}

pub fn sort_timetable_columns(cols: &mut [TimetableColumn], methods: &[SortMethod]) {
    let mut busyness =
        cols.iter().fold(Vec::from_fn(50, |idx| (idx, 0usize)), |mut acc, (_, col)| {
            for (idx, _) in col.iter().enumerate().filter(|(_, cell)| cell.is_active()) {
                if acc.len() <= idx {
                    acc.extend((acc.len()..=idx).map(|idx| (idx, 0)));
                }
                acc[idx].1 += 1;
            }
            acc
        });
    busyness.sort_unstable_by_key(|&(_, count)| std::cmp::Reverse(count));
    cols.sort_unstable_by(|(a_key, a), (b_key, b)| {
        for method in methods {
            let res = method.cmp(a, b, &busyness);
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
    /// Check the first row that's not [`Inactive`]
    FirstStationRow(SortOrder),
    /// Check the earliest departure time.
    EarliestDepTime(SortOrder),
    /// Check the time at an anchor station.
    DepTimeAtAnchor(usize, SortOrder),
    /// Check the time at a popular anchor station.
    DepTimeAtNthBusiestAnchor(usize, SortOrder),
    // InterpDepTimeAtNthBusiestAnchor(usize, SortOrder),
}

impl SortMethod {
    fn cmp(
        &self,
        a: &[TimetableCell],
        b: &[TimetableCell],
        busyness: &[(usize, usize)],
    ) -> Ordering {
        match self {
            Self::FirstStationRow(position) => {
                let pos = |s: &[_]| s.iter().position(TimetableCell::is_active);
                let ord = Ord::cmp(&pos(a), &pos(b));
                if matches!(position, SortOrder::SmallerFirst) { ord } else { ord.reverse() }
            }
            Self::EarliestDepTime(position) => {
                let dep = |s: &[_]| s.iter().find_map(TimetableCell::active).map(|(e, _)| e.dep);
                let ord = Ord::cmp(&dep(a), &dep(b));
                if matches!(position, SortOrder::SmallerFirst) { ord } else { ord.reverse() }
            }
            &Self::DepTimeAtAnchor(idx, position) => {
                let dep = |s: &[_]| s.get(idx).and_then(TimetableCell::active).map(|(e, _)| e.dep);
                let ord = Ord::cmp(&dep(a), &dep(b));
                if matches!(position, SortOrder::SmallerFirst) { ord } else { ord.reverse() }
            }
            &Self::DepTimeAtNthBusiestAnchor(n, position)
                if let Some(&(idx, _)) = busyness.get(n) =>
            {
                let dep = |s: &[_]| s.get(idx).and_then(TimetableCell::active).map(|(e, _)| e.dep);
                let ord = Ord::cmp(&dep(a), &dep(b));
                if matches!(position, SortOrder::SmallerFirst) { ord } else { ord.reverse() }
            }
            &Self::DepTimeAtNthBusiestAnchor(_, _) => Ordering::Equal,
        }
    }
}
