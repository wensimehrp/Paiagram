// SPDX-License-Identifier: MPL-2.0
#![doc = include_str!("route/README.md")]

use std::iter;

use ecow::EcoVec;
use itertools::Itertools;
use pathfinding::prelude::dijkstra;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

mod prep_marey;
mod prep_route_timetable;
mod sort_route_timetable;

pub use prep_route_timetable::{RouteTimetable, TimetableCell, TimetableFlags};
pub use sort_route_timetable::{SortMethod, SortOrder};
use thin_vec::ThinVec;

use crate::graph::Graph;
use crate::trip::{EstimateEntry, TEstimate, TripSchedule};
use crate::{
    CanvasLength, Distance, NodeCollection, NodeKey, NodeKeyHashMap, StationCollection, StationKey,
    TripKey, TripKeyHashMap, World,
};

/// What to account as a part of the station.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub enum StationRecord {
    /// All platforms and tracks.
    All(StationKey),
    /// A subset of the platforms and tracks. All node keys MUST have the same parent.
    Some(EcoVec<NodeKey>),
}

impl StationRecord {
    pub fn nodes<'a>(&'a self, stations: &'a StationCollection) -> &'a [NodeKey] {
        match *self {
            StationRecord::All(station_key) => {
                stations.get(&station_key).map_or_default(|wfc| wfc.cache.nodes.as_slice())
            }
            StationRecord::Some(ref nodes) => nodes.as_slice(),
        }
    }
    pub fn station_key<'a>(
        &'a self,
        node_collection: &'a NodeCollection,
    ) -> Option<&'a StationKey> {
        match self {
            StationRecord::All(station_key) => Some(station_key),
            StationRecord::Some(nodes) => {
                nodes.first().and_then(|key| node_collection.get(key)).map(|wfc| &wfc.parent)
            }
        }
    }
}

/// An interval on the route
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct RouteInterval {
    /// The station record of the starting station.
    pub source_station: StationRecord,
    /// How to display the station and the row on an outbound direction timetable.
    pub outbound_mode: TimetableFlags,
    /// How to display the station and the row on an inbound direction timetable.
    pub inbound_mode: TimetableFlags,
    /// Optional milestone to be displayed on the starting station.
    pub milestone: Option<Distance>,
    /// The length of the interval on the canvas.
    pub canvas_length: Option<CanvasLength>,
    /// What nodes are contained within this interval, excluding any nodes that
    /// belongs to the starting station and next interval's starting station.
    pub nodes: EcoVec<NodeKey>,
}

impl RouteInterval {
    pub fn new(source_station: StationRecord) -> Self {
        Self {
            source_station,
            outbound_mode: TimetableFlags::default(),
            inbound_mode: TimetableFlags::default(),
            milestone: None,
            canvas_length: None,
            nodes: EcoVec::new(),
        }
    }

    /// Generates the progresses of each node in the interval between the current station record and
    /// the next station record.
    fn progresses<'a>(
        &'a self,
        world: &'a World,
        next_stn_nodes: &'a [NodeKey],
    ) -> impl Iterator<Item = (NodeKey, Option<u16>)> + 'a {
        let curr_stn_nodes = self.source_station.nodes(&world.stations);
        iter::chain(curr_stn_nodes, &self.nodes)
            .map(|node_key| {
                (
                    *node_key,
                    gen_progress(
                        node_key,
                        &world.graph,
                        &self.nodes,
                        curr_stn_nodes,
                        next_stn_nodes,
                    ),
                )
            })
            .sorted_by_key(|(_, progress)| *progress)
    }
}

// suboptimal implementation to generate progress
fn gen_progress(
    current_node: &NodeKey,
    graph: &Graph,
    interval_nodes: &[NodeKey],
    curr_stn_nodes: &[NodeKey],
    next_stn_nodes: &[NodeKey],
) -> Option<u16> {
    let is_part_of_interval = |key: &NodeKey| {
        curr_stn_nodes.contains(key) || interval_nodes.contains(key) || next_stn_nodes.contains(key)
    };
    // roughly the same as the implementation in graph.rs
    let successors = |source: &NodeKey| {
        let source = *source;
        graph.outgoing_intervals(source).filter_map(move |(interval_key, interval)| {
            let target = interval_key.other(source);
            is_part_of_interval(&target).then_some((target, interval.length(graph.coord_type)))
        })
    };
    let distance_to_source = curr_stn_nodes
        .iter()
        .filter_map(|source| dijkstra(source, successors, |node| *node == *current_node))
        .map(|(_, distance)| distance)
        .min()?;
    if distance_to_source == Distance::ZERO {
        return Some(0);
    }
    let distance_to_target = next_stn_nodes
        .iter()
        .filter_map(|source| dijkstra(source, successors, |node| *node == *current_node))
        .map(|(_, distance)| distance)
        .min()?;
    let ratio = distance_to_source.0 as f64 / (distance_to_source + distance_to_target).0 as f64;
    let ratio = (ratio * u16::MAX as f64) as u16;
    Some(ratio.max(1)) // force intermediate nodes to have a progress of at least 1
}

/// A point on a Marey line.
pub type MareyPoint = (TEstimate, EstimateEntry, MareyCoord);
/// A set of Marey lines that resembles the trip's movement on a Marey chart.
pub type MareyLines = SmallVec<ThinVec<MareyPoint>, 2>;

/// A normalized position on a Marey chart, stored as a 16.16 fixed-point coordinate.
/// Intermediate nodes have a progress of at least 1. Start station nodes' progress is always 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MareyCoord(pub u32);

impl MareyCoord {
    /// Number of fixed-point subdivisions of one route interval.
    pub const SUBDIVISION_LEN: u32 = 1 << 16;

    /// The coordinate of the start of `station`.
    pub fn at_station(station: u32) -> Self {
        Self(station * Self::SUBDIVISION_LEN)
    }

    /// The coordinate `progress` through `interval`. `progress` is clamped; `1.0` maps to the
    /// start of the next interval.
    pub fn within(interval: u32, progress: u16) -> Self {
        Self(interval * Self::SUBDIVISION_LEN + progress as u32)
    }

    /// The station row of this coordinate for timetable purposes. Exact for station nodes, which
    /// sit on interval boundaries.
    pub fn station(self) -> u32 {
        self.0 / Self::SUBDIVISION_LEN
    }

    /// Checks if the progress is exactly on the station boundary
    pub fn is_at_boundary(self) -> bool {
        self.0.is_multiple_of(Self::SUBDIVISION_LEN)
    }

    /// Splits into `(interval, progress)` for height interpolation between station heights.
    pub fn interval_and_fraction(self) -> (u32, f32) {
        let interval = self.station();
        let fraction =
            (self.0 - interval * Self::SUBDIVISION_LEN) as f32 / Self::SUBDIVISION_LEN as f32;
        (interval, fraction)
    }
}

#[derive(Clone, Default, Debug, Serialize)]
pub struct MareyCache(TripKeyHashMap<MareyLines>);

impl std::ops::DerefMut for MareyCache {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl std::ops::Deref for MareyCache {
    type Target = TripKeyHashMap<MareyLines>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// The intervals that build up the route
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct RouteIntervals(EcoVec<RouteInterval>);

impl std::ops::DerefMut for RouteIntervals {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl std::ops::Deref for RouteIntervals {
    type Target = EcoVec<RouteInterval>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl RouteIntervals {
    /// Create a new set of route intervals
    pub fn new(eco_vec: EcoVec<RouteInterval>) -> Self {
        Self(eco_vec)
    }

    /// Returns an iterator that outputs the coordinates of all nodes in a station interval,
    /// including the starting nodes of an interval.
    fn progresses<'a>(
        &'a self,
        world: &'a World,
    ) -> impl Iterator<Item = impl Iterator<Item = (NodeKey, Option<MareyCoord>)> + 'a> + 'a {
        // `array_windows` only walks pairs of stations, so the last station is never the `curr`
        // station of a segment and would otherwise be missing from the lookup. Append it to the
        // final segment at the next station boundary.
        let last_window = self.len().checked_sub(2);
        self.array_windows().enumerate().map(move |(idx, [curr, next])| {
            let idx = idx as u32;
            let next_stn_nodes = next.source_station.nodes(&world.stations);
            let last_station_nodes = (last_window == Some(idx as usize)).then(move || {
                next_stn_nodes
                    .iter()
                    .map(move |&node| (node, Some(MareyCoord::at_station(idx + 1))))
            });
            curr.progresses(world, next_stn_nodes)
                .map(move |(node, progress)| {
                    (node, progress.map(|progress| MareyCoord::within(idx, progress)))
                })
                .chain(last_station_nodes.into_iter().flatten())
        })
    }

    /// Prepare a lookup for the coordinates of every route node.
    fn prepare_lookup(&self, world: &World) -> NodeKeyHashMap<SmallVec<MareyCoord, 4>> {
        puffin::profile_function!();
        self.progresses(world).flatten().filter_map(|(key, coord)| Some((key, coord?))).fold(
            NodeKeyHashMap::default(),
            |mut node_lookup, (key, coord)| {
                let coords = node_lookup.entry(key).or_default();
                if !coords.contains(&coord) {
                    coords.push(coord);
                }
                node_lookup
            },
        )
    }

    pub fn all_passing_trips(&self, world: &World) -> Vec<TripKey> {
        puffin::profile_function!();
        let mut trip_keys: Vec<TripKey> = self
            .iter()
            .flat_map(|route_interval| {
                iter::chain(
                    route_interval.source_station.nodes(&world.stations),
                    &route_interval.nodes,
                )
            })
            .flat_map(|node_key| world.graph.outgoing_intervals(*node_key))
            .flat_map(|(_, wfc)| &wfc.cache.trips)
            .map(|entry| &entry.key)
            .copied()
            .collect();
        trip_keys.sort_unstable();
        trip_keys.dedup();
        trip_keys
    }

    /// Populates trips into a Marey cache
    pub fn populate_trips(
        &self,
        world: &World,
        cache: &mut MareyCache,
        trips_to_rebuild: impl Iterator<Item = TripKey>,
    ) {
        puffin::profile_function!();
        let node_lookup = self.prepare_lookup(world);

        for trip_key in trips_to_rebuild {
            let Some(trip) = world.trips.get(&trip_key) else {
                continue;
            };
            let mut bucket = cache.remove(&trip_key).unwrap_or_default();
            prep_marey::make_trip_segments(&mut bucket, &trip.schedule, &world.graph, &node_lookup);
            if !bucket.is_empty() {
                cache.insert(trip_key, bucket);
            }
        }
    }

    /// Populates a single schedule into the Marey cache
    pub fn populate_schedule(&self, world: &World, schedule: &TripSchedule) -> Option<MareyLines> {
        let node_lookup = self.prepare_lookup(world);
        let mut bucket = MareyLines::new();
        prep_marey::make_trip_segments(&mut bucket, schedule, &world.graph, &node_lookup);
        Some(bucket)
    }

    pub fn populate_route_timetable(&self, world: &World) -> RouteTimetable {
        puffin::profile_function!();
        let mut marey_cache = MareyCache::default();
        self.populate_trips(world, &mut marey_cache, self.all_passing_trips(world).into_iter());
        RouteTimetable::new(marey_cache, self)
    }
}
