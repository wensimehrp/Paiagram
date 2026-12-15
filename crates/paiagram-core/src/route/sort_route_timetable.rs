// SPDX-License-Identifier: MPL-2.0

use std::cmp::Ordering;

use crate::route::prep_route_timetable::{TimetableCell, TimetableColumn};
use crate::time::{TDuration, TTime, TimetableTime};

/// What gets sorted to the front
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SortOrder {
    /// Smaller first. E.g., entry with smaller station row gets sorted to the front
    SmallerFirst,
    /// Larger first. E.g., entry with larger earliest departure time gets sorted to the front
    LargerFirst,
}

pub fn sort_timetable_columns(cols: &mut [TimetableColumn], methods: &[SortMethod]) {
    let busyness = gen_busyness(cols);
    let avg_run_time = gen_avg_run_time(cols);
    cols.sort_unstable_by(|(a_key, a), (b_key, b)| {
        for method in methods {
            let res = method.cmp(a, b, &busyness, &avg_run_time);
            if res != Ordering::Equal {
                return res;
            }
        }
        // tie breaker
        a_key.cmp(b_key)
    });
}

fn gen_busyness(cols: &[TimetableColumn]) -> Vec<(usize, usize)> {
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
    busyness
}

/// Generate the average run time for each interval
fn gen_avg_run_time(cols: &[TimetableColumn]) -> Vec<TDuration> {
    let mut cols: Vec<_> = cols.iter().map(|(_, col)| col.array_windows::<2>().fuse()).collect();
    use TimetableCell::Active;
    std::iter::from_fn(|| {
        let (dur, total_trips) = cols.iter_mut().fold(None, |total_dur, col| {
            let Some([prev, curr]) = col.next() else { return total_dur };
            let (Active(prev, _), Active(curr, _)) = (prev, curr) else {
                return total_dur.or(Some((TDuration::ZERO, 0)));
            };
            let dur = curr.dep - prev.dep;
            match total_dur {
                None => Some((dur, 1)),
                Some((acc, count)) => Some((acc + dur, count + 1)),
            }
        })?;
        if total_trips == 0 { Some(TDuration::from_hms(0, 5, 0)) } else { Some(dur / total_trips) }
    })
    .collect()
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
    /// Compare trips' departure time at the nth busiest anchor. If the trip doesn't have a
    /// departure time at the anchor station, interpolate one.
    InterpDepTimeAtNthBusiestAnchor(usize, SortOrder),
}

impl SortMethod {
    fn cmp(
        &self,
        a: &[TimetableCell],
        b: &[TimetableCell],
        busyness: &[(usize, usize)],
        avg_run_time: &[TDuration],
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
            &Self::InterpDepTimeAtNthBusiestAnchor(n, position)
                if let Some(&(idx, _)) = busyness.get(n) =>
            {
                let a = interp_time(avg_run_time, a, idx);
                let b = interp_time(avg_run_time, b, idx);
                let ord = Ord::cmp(&a, &b);
                if matches!(position, SortOrder::SmallerFirst) { ord } else { ord.reverse() }
            }
            &Self::InterpDepTimeAtNthBusiestAnchor(_, _) => Ordering::Equal,
        }
    }
}

/// Interpolate the time at a specific station. Returns None if fails to interpolate.
fn interp_time(
    avg_run_time: &[TDuration],
    cells: &[TimetableCell],
    curr_idx: usize,
) -> Option<TTime> {
    if let Some((entry, _)) = cells.get(curr_idx).and_then(TimetableCell::active) {
        return Some(entry.dep);
    }

    let expected_dur = |start: usize, end: usize| -> TDuration {
        avg_run_time.get(start..end).unwrap_or(&[]).iter().copied().sum()
    };

    let prev = (0..curr_idx)
        .rev()
        .find_map(|i| cells.get(i).and_then(TimetableCell::active).map(|(e, _)| (i, e.dep)));

    let next = ((curr_idx + 1)..cells.len())
        .find_map(|i| cells.get(i).and_then(TimetableCell::active).map(|(e, _)| (i, e.dep)));

    match (prev, next) {
        (Some((prev_idx, prev_dep)), Some((next_idx, next_dep))) => {
            let total_expected = expected_dur(prev_idx, next_idx);
            let actual_dur = next_dep - prev_dep;
            if total_expected == TDuration::ZERO {
                Some(prev_dep + actual_dur / 2)
            } else {
                let part_expected = expected_dur(prev_idx, curr_idx);
                let ratio = part_expected.0 as f64 / total_expected.0 as f64;
                let t = prev_dep.0 as f64 + actual_dur.0 as f64 * ratio;
                Some(TimetableTime(t as i32))
            }
        }
        (None, Some((next_idx, next_dep))) => Some(next_dep - expected_dur(curr_idx, next_idx)),
        (Some((prev_idx, prev_dep)), None) => Some(prev_dep + expected_dur(prev_idx, curr_idx)),
        (None, None) => None,
    }
}
