// SPDX-License-Identifier: MPL-2.0
use std::iter;

use super::{Interval, IntervalCache, Memo};
use crate::time::TimetableTime;
use crate::{Coord, CoordType, Distance, TripKey};

/// Interval cache entry. Entries are sorted by departure time.
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Debug)]
pub struct TripIntervalCache {
    /// Dep. time at one end of the interval.
    pub dep: TimetableTime,
    /// Arr. time at the other end of the interval.
    pub arr: TimetableTime,
    /// Departure time at the other end of the interval.
    pub next_dep: TimetableTime,
    /// The key of the trip.
    pub key: TripKey,
    /// Running max arrival time and the trip's direction.
    running_max_arr_and_direction: u32,
}

const _INTERVAL_CACHE_SIZE_GUARD: () = assert!(size_of::<TripIntervalCache>() == 24);

impl TripIntervalCache {
    /// Returns true if the trip runs from the higher keyed node to the lower keyed node.
    pub fn is_hi_to_lo(&self) -> bool {
        (self.running_max_arr_and_direction & 1) != 0
    }
    fn running_max(&self) -> TimetableTime {
        TimetableTime((self.running_max_arr_and_direction & !1u32).cast_signed())
    }
    fn set_running_max(&mut self, time: TimetableTime) {
        let mask = !1u32;
        self.running_max_arr_and_direction &= mask;
        self.running_max_arr_and_direction |= time.0.cast_unsigned() & mask
    }
}

impl Memo<Interval, IntervalCache> {
    /// Return the coordinates of the interval; includes the starting and ending nodes' coordinates.
    pub fn positions(&self) -> impl DoubleEndedIterator<Item = Coord> {
        iter::once(self.cache.hi_coor)
            .chain(self.intermediate_nodes.iter().copied())
            .chain(iter::once(self.cache.lo_coor))
    }
    /// The length of the interval in metres.
    ///
    /// Uses the explicitly-stored length when present; otherwise sums the distances between
    /// consecutive points of [`Interval::positions`] according to the graph's coordinate type.
    pub fn length(&self, coord_type: CoordType) -> Distance {
        if let Some(d) = self.length {
            return Distance(d.get() as i32);
        };
        // SAFETY: we have at least two elements in the iterator
        let sum = coord_type.polyline_distance_meters(self.positions()).unwrap();
        Distance(sum.round() as i32)
    }
    /// Returns trips running on the interval at a certain time.
    pub fn trips_at(&self, at: TimetableTime) -> impl Iterator<Item = &TripIntervalCache> {
        let trips = self.cache.trips.as_ref();
        let end = trips.partition_point(|entry| entry.dep >= at);
        let start = trips.partition_point(|entry| entry.running_max() >= at);
        trips[start..end].iter().filter(move |entry| (entry.arr..entry.dep).contains(&at))
    }
    /// Returns all trips passing through the interval
    pub fn trips(&self) -> impl Iterator<Item = TripKey> {
        self.cache.trips.iter().map(|entry| entry.key)
    }
}

impl IntervalCache {
    /// Slow O(n) remove trip implementation because trips are unfortunately sorted by time.
    ///
    /// Note on impl: It's fine to remove the trip once instead of setting up a while loop
    /// because if a trip occurs multiple times in the interval we must be able to calculate the
    /// same amount of occurrences with [`crate::TripSchedule::estimates`].
    pub(crate) fn remove_trip(&mut self, key: TripKey) -> Option<TripIntervalCache> {
        self.trips.iter().position(|it| it.key == key).map(|idx| self.trips.remove(idx))
    }
    /// Push a new trip to the interval cache
    pub(crate) fn push_trip(
        &mut self,
        dep: TimetableTime,
        arr: TimetableTime,
        next_dep: TimetableTime,
        is_hi_to_lo: bool,
        key: TripKey,
    ) {
        self.trips.push(TripIntervalCache {
            dep,
            arr,
            next_dep,
            key,
            running_max_arr_and_direction: is_hi_to_lo as u32,
        });
    }
    /// Normalize this interval's passing trips. Sort the trips by departure time and update the
    /// running max times.
    pub(crate) fn normalize_passing_trips(&mut self) {
        let trips = self.trips.make_mut();
        trips.sort_unstable();
        let Some(first) = trips.first().map(|it| it.arr) else { return };
        trips.iter_mut().fold(first, |max, item| {
            let max = max.max(item.arr);
            item.set_running_max(max);
            max
        });
    }
}
