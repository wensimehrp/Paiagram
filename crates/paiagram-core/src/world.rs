// SPDX-License-Identifier: MPL-2.0
//! # Cache Implementation
//!
//! Caches speed up certain calculations. For example, in a complicated network, it would be
//! expensive to know which trips traverse which intervals, which trips traverse which nodes, and
//! which service classes contain which trips. Obtaining such information would be Ω(number of
//! elements we're interested in the world), which is usually slow. Paiagram implements a cache
//! layer parallel to the data layer, therefore reducing the complexity to obtain such information
//! to O(1) amortized.
//!
//! ## Tracking Dependencies
//!
//! Each cache field has certain dependencies. For example, the struct `IntervalCache` has the
//! fields `hi_coord` and `lo_coord`, which are nodes connected by the interval's coordinates.
//! The dependencies for `hi_coord` can be illustrated as follows:
//!
//! ```text
//! IntervalCache.hi_coord -> IntervalKey.hi -> Node.coord
//! ```
//!
//! In this case, changing anything on the string would refresh `IntervalCache.hi_coord`.
//!
//! Caches may depend on caches, so some caches must be constructed before other caches. Paiagram
//! maintains a priority queue with [`BinaryHeap`]. All tasks would be collected into the queue,
//! and the cache will be reconstructed based on available items in the queue. Cache fields that are
//! dependencies of other cache fields will be constructed first, and vice versa.
//!
//! Dependencies' relationships must form a directed acylicic graph.
//!
//! ## Reconstruction Heuristic
//!
//! Rebuilding all caches for every single change is expensive. Paiagram uses the difference between
//! two maps generated with [`imbl::OrdMap::diff`] to skip unchanged fields and speed up
//! calculation.
//!
//! In principle, the program should generate semantically identical results regardless of the
//! presence of the diff heuristic. The only exception is generational counters, as they depend on
//! previous cache states and yielding identical results for different rebuilds makes it
//! meaningless.

use std::collections::BinaryHeap;

use crate::UpdateItem::TripRoute;
use crate::graph::Graph;
use crate::{
    IntervalKey, Memo, NodeKey, RouteKey, StationKey, Trip, TripCache, TripKey, VehicleKey, World,
};

/// What to update?
/// Items will be processed in reversed definition order; i.e.,
/// the last defined item will be processed first.
#[derive(PartialEq, PartialOrd, Eq, Ord, Clone, Copy)]
pub(super) enum UpdateItem {
    /// Update the node and interval spatial cache.
    SpatialCache,
    /// Trips traverse intervals. Update the intervals traversed by this trip's cache.
    TripRoute(TripKey),
    /// Trips traverse intervals, but the network has changed. Update all interval's cache. This is
    /// a superset of [`Self::TripRoute`].
    AllTripRoutes,
    /// Intervals store their neighbours' coordinates. Update this node's connected intervals'
    /// cached coordinates.
    IntervalNeighbors(NodeKey),
    /// All nodes that belongs to a station
    StationNodes(StationKey, NodeKey),
    /// Vehicles cache
    TripVehicles(VehicleKey, TripKey),
    /// The generation of the Marey tile
    MareyGeneration(RouteKey),
    // Update the node and stuff related with the node
    Node(NodeKey),
}

type Queue = BinaryHeap<UpdateItem>;

impl World {
    /// Given the source world and the incoming new world, compare their difference,
    /// update the new world's cache,
    /// and return the new world with its cache updated.
    /// Returns (_, true) if the spatial cache requires updating.
    pub(crate) fn populate_cache(source: &World, incoming: World) -> (World, bool) {
        puffin::profile_function!();
        let queue = init_update_queue(source, &incoming);
        make_world_with_cache(source, incoming, queue)
    }
}

// Slightly functional?
/// Initialize the update queue based on the difference between the previous and current (updated)
/// world.
fn init_update_queue(
    World { trips, vehicles, stations, graph, service_classes, routes }: &World,
    World {
        trips: trips_incoming,
        vehicles: vehicles_incoming,
        stations: stations_incoming,
        graph: graph_incoming,
        service_classes: service_classes_incoming,
        routes: routes_incoming,
    }: &World,
) -> Queue {
    use imbl::ordmap::DiffItem::{Add, Remove, Update};
    let queue = Queue::with_capacity(100);
    queue
}

fn make_world_with_cache(source: &World, mut ret: World, mut queue: Queue) -> (World, bool) {
    let mut refresh_cache = false;
    let mut intervals_to_normalize = Vec::new();
    while let Some(it) = queue.pop() {
        // skip identical items
        if Some(&it) == queue.peek() {
            continue;
        };
        match it {
            UpdateItem::SpatialCache => refresh_cache = true,
            UpdateItem::TripRoute(key) if let Some(trip) = ret.trips.get(&key) => {
                ret.graph = remove_interval_cache_of(ret.graph, (&key, trip));
                ret.graph = insert_interval_cache_of(
                    ret.graph,
                    (&key, trip),
                    Some(&mut intervals_to_normalize),
                );
            }
            UpdateItem::AllTripRoutes => {
                // AllTripRoutes is a superset of TripRoute,
                // Therefore drain all `TripRoute`s in the queue
                while matches!(queue.peek(), Some(TripRoute(..))) {
                    queue.pop();
                }
                for (_, itv) in ret.graph.intervals.iter_mut() {
                    itv.cache.trips.clear();
                }
                let insert_interval_cache_of = |a, b| insert_interval_cache_of(a, b, None);
                ret.graph = ret.trips.iter().fold(ret.graph, insert_interval_cache_of);
                for (_, itv) in ret.graph.intervals.iter_mut() {
                    itv.cache.normalize_passing_trips();
                }
            }
            UpdateItem::IntervalNeighbors(node_key) => {}
            UpdateItem::StationNodes(station_key, node_key)
                if let Some(station) = ret.stations.get_mut(&station_key) =>
            {
                // slow implementation. But we can get around this later.
                let mut v = station.cache.nodes.to_vec();
                if ret.graph.nodes().contains_key(&node_key) {
                    // The node exists in the world; Add to the station's cache
                    v.push(node_key);
                    v.sort_unstable();
                    v.dedup();
                } else {
                    // The node does not exist in the world. Remove from the station's cache
                    v.retain(|&it| it != node_key);
                }
                station.cache.nodes = v.into()
            }
            UpdateItem::TripVehicles(vehicle_key, trip_key)
                if let Some(vehicle) = ret.vehicles.get_mut(&vehicle_key) =>
            {
                let mut v = vehicle.cache.trips.to_vec();
                if ret.trips.contains_key(&trip_key) {
                    // The trip exists in the world; Add to the vehicle's cache
                    v.push(trip_key);
                    v.sort_unstable();
                    v.dedup();
                } else {
                    // The trip does not exist in the world. Remove from the vehicle's cache
                    v.retain(|&it| it != trip_key);
                }
                vehicle.cache.trips = v.into()
            }
            UpdateItem::MareyGeneration(key) if let Some(route) = ret.routes.get_mut(&key) => {
                route.cache.marey_generation = route.cache.marey_generation.wrapping_add(1);
            }
            UpdateItem::Node(node_key) => {}
            _ => {
                // Somehow there's an invalid reference? This branch is unlikely to execute
            }
        }
    }
    // Normalize changed intervals
    for key in &intervals_to_normalize {
        ret.graph.intervals.get_mut(key).map(|itv| itv.cache.normalize_passing_trips());
    }
    (ret, refresh_cache)
}

/// Given the graph and the trip's info,
/// return a new graph with all the trip's occurrences in interval caches removed.
fn remove_interval_cache_of(
    mut graph: Graph,
    (key, trip): (&TripKey, &Memo<Trip, TripCache>),
) -> Graph {
    let pathfinding_graph = graph.clone();
    trip.schedule.estimates(&pathfinding_graph, |entries| {
        for [(prev_est, prev), (curr_est, curr)] in entries.array_windows() {
            if prev_est.is_none() || curr_est.is_none() {
                continue;
            }
            let itv_key = IntervalKey::new(prev.node_key(), curr.node_key());
            let Some(itv) = graph.intervals.get_mut(&itv_key) else { continue };
            itv.cache.remove_trip(*key);
        }
    });
    graph
}

/// Given the graph and the trip's info,
/// return a new graph with all the trip's occurrences in interval caches added.
fn insert_interval_cache_of(
    mut graph: Graph,
    (key, trip): (&TripKey, &Memo<Trip, TripCache>),
    // In theory this shouldn't be declared mutable, but somehow rust is not having a good day.
    mut to_normalize: Option<&mut Vec<IntervalKey>>,
) -> Graph {
    // inserting trip keys into intervals doesn't affect pathfinding
    let pathfinding_graph = graph.clone();
    trip.schedule.estimates(&pathfinding_graph, |entries| {
        for [(prev_est, prev), (curr_est, curr)] in entries.array_windows() {
            let Some(prev_est) = prev_est else { continue };
            let Some(curr_est) = curr_est else { continue };
            let itv_key = IntervalKey::new(prev.node_key(), curr.node_key());
            let Some(itv) = graph.intervals.get_mut(&itv_key) else { continue };
            itv.cache.push_trip(
                prev_est.dep,
                curr_est.arr,
                curr_est.dep,
                prev.node_key() == itv_key.hi,
                *key,
            );
            if let Some(to_normalize) = to_normalize.as_deref_mut() {
                to_normalize.push(itv_key);
                to_normalize.sort_unstable();
                to_normalize.dedup();
            }
        }
    });
    graph
}
