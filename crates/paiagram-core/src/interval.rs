use std::iter;

use super::{Interval, IntervalCache, Memo};
use crate::{Coord, CoordType, Distance};

impl Memo<Interval, IntervalCache> {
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
}
