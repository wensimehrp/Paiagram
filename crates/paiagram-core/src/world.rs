// SPDX-License-Identifier: MPL-2.0
//! # Caches
//!
//! The reason why we need caches because caches speed up certain calculations. For example, in a
//! complicated network, it would be expensive to know which trips traverse which intervals, which
//! trips traverse which nodes, and which service classes contain which trips. Usually, obtaining
//! such information would be Ω(n). Paiagram implements a cache layer parallel to the data layer,
//! therefore reducing the complexity to O(1).
//!
//! From the cache maintainer's perspective, however, the story is much more complicated.
//!
//! ## Tracking Dependencies
//!
//! Each cache field has certain dependencies. For example, the struct `IntervalCache` has the
//! fields `hi_coord` and `lo_coord`, which are the nodes connected by the interval's coordinates.
//! The dependencies for `hi_coord` can be illustrated as follows:
//!
//! ``` IntervalCache.hi_coord -> IntervalKey.hi -> Node.coord ```
//! 
//! In this case, changing anything on the string would trigger a refresh of `IntervalCache.hi_coord`.
//!
//! Caches may depend on caches, so some caches must be constructed before other caches. Paiagram use a
//! `BinaryHeap` to maintain priority queue. All tasks would be collected into the queue, and the cache
//! will be reconstructed based on available items. Cache fields that are dependencies of other cache
//! fields will be constructed first, and vise versa.
//!
//! ## Taking the Difference
//!
//! `imbl::OrdMap` conveniently provides the `OrdMap::diff` API, which takes two `OrdMap`s and output
//! their differences.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use imbl::ordmap::DiffItem;

use crate::{IntervalKey, NodeKey, RouteKey, StationKey, TripKey, VehicleKey, World};

/// What to update in this case?
/// Items will be processed in reversed definition order; i.e.,
/// the last defined item will be processed first.
// Ideally, make one enum variant for each cache field.
#[derive(PartialEq, PartialOrd, Eq, Ord, Clone, Copy)]
enum UpdateItem {
    /// Update the node and interval spatial cache.
    SpatialCache,
    /// Update the route generation for this route.
    RouteGeneration(RouteKey),
    /// Trips traverse intervals. Update the intervals traversed by this trip's cache.
    TripRoute(TripKey),
    /// Trips traverse intervals, but the network has changed. Update all interval's cache.
    AllTripRoutes,
    /// Intervals store their neighbours' coordinates. Update this interval's cached coordinates.
    IntervalNeighourCoors(IntervalKey),
    /// Vehicles cache
    TripVehicles(TripKey),
    Node(NodeKey),
}

type Itm = UpdateItem;
type Queue = BinaryHeap<UpdateItem>;

impl World {
    /// Given the source world and the incoming new world, compare their difference,
    /// update the new world's cache,
    /// and return the new world with its cache updated.
    /// Returns (_, true) if the spatial cache requires updating.
    pub(crate) fn populate_cache(source: &World, incoming: World) -> (World, bool) {
        puffin::profile_function!();
        let queue = init_update_queue(source, &incoming);
        update_cache(source, incoming, queue)
    }
}

// Slightly functional?
fn init_update_queue(
    World { trips, vehicles: _, stations: _, graph, service_classes: _, routes }: &World,
    World {
        trips: trips_incoming,
        vehicles: _vehicles_incoming,
        stations: _stations_incoming,
        graph: graph_incoming,
        service_classes: _service_classes_incoming,
        routes: routes_incoming,
    }: &World,
) -> Queue {
    use imbl::ordmap::DiffItem::{Add, Remove, Update};
    // trips
    let queue = trips.diff(trips_incoming).fold(BinaryHeap::new(), |mut queue, it| match it {
        Add(key, _) | Remove(key, _) => {
            queue.push(Itm::TripRoute(*key));
            queue.push(Itm::TripVehicles(*key));
            queue
        }
        Update { old: (key, old), new: (_, new) } => {
            if old.schedule != new.schedule {
                queue.push(Itm::TripRoute(*key))
            }
            if old.vehicles != new.vehicles {
                queue.push(Itm::TripVehicles(*key))
            }
            queue
        }
    });
    // Intervals
    let itvs_incoming = &graph_incoming.intervals;
    let mut queue = graph.intervals.diff(itvs_incoming).fold(queue, |mut queue, it| match it {
        Add(key, _) => {
            queue.push(Itm::AllTripRoutes);
            queue.push(Itm::IntervalNeighourCoors(*key));
            queue
        }
        Update { old: (_, old), new: (_, new) } => {
            match new.length(graph_incoming.coord_type).cmp(&old.length(graph.coord_type)) {
                Ordering::Less => queue.push(Itm::AllTripRoutes),
                Ordering::Equal => (),
                Ordering::Greater => queue.extend(old.trips().map(Itm::TripRoute)),
            }
            queue
        }
        Remove(_, val) => {
            queue.extend(val.trips().map(Itm::TripRoute));
            queue
        }
    });
    // Nodes
    queue.extend(graph.nodes.diff(&graph_incoming.nodes).map(|it| match it {
        Add(key, _) | Update { old: (key, _), new: _ } | Remove(key, _) => Itm::Node(*key),
    }));
    // Routes
    let iter = routes.diff(routes_incoming).filter_map(|it| match it {
        Add(_, _) | Remove(_, _) => None,
        Update { old: (key, old), new: (_, n) } => (n.intervals != old.intervals).then_some(*key),
    });
    queue.extend(iter.map(Itm::RouteGeneration));
    // }
    queue
}

/// Given the world and a key,
/// return a new world with all the key's trip's occurrences in interval caches removed.
fn remove_interval_cache_of(mut world: World, key: &TripKey) -> World {
    let Some(trip) = world.trips.get(key) else { return world };
    let graph = world.graph.clone();
    trip.schedule.estimates(&graph, |entries| {
        for [(prev_est, prev), (curr_est, curr)] in entries.array_windows() {
            if prev_est.is_none() || curr_est.is_none() {
                continue;
            }
            let itv_key = IntervalKey::new(prev.node_key(), curr.node_key());
            let Some(itv) = world.graph.intervals.get_mut(&itv_key) else { continue };
            itv.cache.remove_trip(*key);
        }
    });
    world
}

/// Given the world and a key,
/// return a new world with all the key's trip's occurrences in interval caches added.
fn build_interval_cache_of(mut world: World, key: &TripKey) -> World {
    let Some(trip) = world.trips.get(key) else { return world };
    let graph = world.graph.clone();
    trip.schedule.estimates(&graph, |entries| {
        for [(prev_est, prev), (curr_est, curr)] in entries.array_windows() {
            let Some(prev_est) = prev_est else { continue };
            let Some(curr_est) = curr_est else { continue };
            let itv_key = IntervalKey::new(prev.node_key(), curr.node_key());
            let Some(itv) = world.graph.intervals.get_mut(&itv_key) else { continue };
            itv.cache.push_trip(
                prev_est.dep,
                curr_est.arr,
                curr_est.dep,
                prev.node_key() == itv_key.hi,
                *key,
            );
        }
    });
    world
}

fn update_cache(source: &World, mut ret: World, mut queue: Queue) -> (World, bool) {
    puffin::profile_function!();
    let mut processed_all_trip_routes = false;
    let mut spawn_spatial = false;
    let mut trip_route_recalc_queue = Vec::with_capacity(100);
    while let Some(it) = queue.pop() {
        // don't process duplicates
        if Some(&it) == queue.peek() {
            continue;
        };
        match it {
            Itm::SpatialCache => spawn_spatial = true,
            Itm::RouteGeneration(route_key) => {
                ret.routes
                    .get_mut(&route_key)
                    .map(|route| route.cache.generation = route.cache.generation.wrapping_add(1));
            }
            Itm::TripRoute(trip_key) if !processed_all_trip_routes => {
                trip_route_recalc_queue.push(trip_key);
            }
            Itm::AllTripRoutes => {
                processed_all_trip_routes = true;
            }
            Itm::IntervalNeighourCoors(sorted_key) => {}
            Itm::TripVehicles(trip_key) => {
                for vehicle_key in
                    source.trips.get(&trip_key).iter().flat_map(|trip| &trip.vehicles)
                {
                    if let Some(vehicle) = ret.vehicles.get_mut(vehicle_key)
                        && let Some(idx) = vehicle.cache.trips.iter().position(|&k| k == trip_key)
                    {
                        vehicle.cache.trips.remove(idx);
                    }
                }
            }
            Itm::Node(node_key) => {
                // busted...
            }
            _ => {}
        }
    }
    let ret = if processed_all_trip_routes {
        // This could cause a memory spike, but who cares about the extra 3-5 mebibytes...
        for (_, interval) in ret.graph.intervals.iter_mut() {
            interval.cache.trips.clear();
        }
        trip_route_recalc_queue.iter().fold(ret, build_interval_cache_of)
    } else {
        let ret = trip_route_recalc_queue.iter().fold(ret, remove_interval_cache_of);
        trip_route_recalc_queue.iter().fold(ret, build_interval_cache_of)
    };
    (ret, spawn_spatial)
}
