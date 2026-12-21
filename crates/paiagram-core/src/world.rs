// SPDX-License-Identifier: MPL-2.0
//! This module contains the procedures required for updating the world's cache.
use std::cell::Cell;
use std::collections::BinaryHeap;

use imbl::ordmap::DiffItem;

use crate::{IntervalKey, NodeKey, StationKey, TripKey, VehicleKey, World};

/// What to update in this case?
/// Items will be processed in reversed definition order; i.e.,
/// the last defined item will be processed first.
#[repr(u32)]
#[derive(PartialEq, PartialOrd, Eq, Ord, Clone, Copy)]
enum UpdateItem {
    /// Update the spatial cache
    SpatialCache = 0,
    /// Calculate which intervals this trip traverse, and update them.
    /// A query failure in the new tree means deletion.
    TripTraversedIntervals(TripKey),
    /// Remove node from prev and add node to curr
    Station { prev: Option<StationKey>, curr: StationKey, node: NodeKey },
    /// Remove trip from prev and add trip to curr
    Vehicle { prev: Option<VehicleKey>, curr: Option<VehicleKey>, trip: TripKey },
    /// Update this interval's neighbor coordinates
    IntervalNeighbors(IntervalKey),
}

use UpdateItem as Itm;
type Queue = BinaryHeap<UpdateItem>;

thread_local! {
    /// Update queue buffer to be reused during calculation.
    static UPDATE_QUEUE_BUFFER: Cell<Queue> = const { Cell::new(BinaryHeap::new()) };
}

impl World {
    /// Mutates the world and updates its derived caches. Returns whether the spatial index needs
    /// to be rebuilt.
    pub(crate) fn update(&mut self, f: impl FnOnce(World) -> World) -> bool {
        puffin::profile_function!();
        let new_world = f(self.clone());
        let (updated, spatial_dirty) = self.update_diff(new_world);
        *self = updated;
        spatial_dirty
    }

    /// Given the new world, update the cache. Returns the updated world and
    /// whether its spatial data changed.
    /// The new world is applied as a diff against the old one.
    fn update_diff(&self, incoming: World) -> (World, bool) {
        let mut queue = UPDATE_QUEUE_BUFFER.take();
        queue.clear();
        let queue = init_update_queue(self, &incoming, queue);
        let (ret, queue) = update_cache(self.clone(), queue);
        UPDATE_QUEUE_BUFFER.set(queue);
        (ret, false)
    }
}

fn pushed(mut queue: Queue, itm: UpdateItem) -> Queue {
    queue.push(itm);
    queue
}

fn item_key<'a, K, V>(item: DiffItem<'a, 'a, K, V>) -> K
where
    K: Copy,
{
    match item {
        DiffItem::Add(k, _) | DiffItem::Remove(k, _) => *k,
        DiffItem::Update { old: _, new } => *new.0,
    }
}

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
    mut queue: BinaryHeap<UpdateItem>,
) -> BinaryHeap<UpdateItem> {
    // Slightly functional?
    use DiffItem::{Add, Remove, Update};
    queue.extend(trips.diff(trips_incoming).map(item_key).map(Itm::TripTraversedIntervals));
    // vehicles
    // stations
    // graph intervals
    graph.nodes.diff(&graph_incoming.nodes).for_each(|it| match it {
        Add(_, _) => todo!(),
        Update { old, new } => todo!(),
        Remove(_, _) => todo!(),
    });
    service_classes.diff(service_classes_incoming).for_each(|it| match it {
        Add(_, _) => todo!(),
        Update { old, new } => todo!(),
        Remove(_, _) => todo!(),
    });
    routes.diff(routes_incoming).for_each(|it| match it {
        Add(_, _) => todo!(),
        Update { old, new } => todo!(),
        Remove(_, _) => todo!(),
    });

    queue
}

fn update_cache(mut ret: World, mut queue: Queue) -> (World, Queue) {
    while let Some(it) = queue.pop() {
        queue.push(Itm::SpatialCache);
    }
    (ret, queue)
}
