use ecow::EcoVec;

use crate::graph::Graph;
use crate::trip::TripSchedule;
use crate::{IntervalKey, MemoMapExt, Trip, World};

#[cfg(test)]
mod tests;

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
    fn update_diff(&self, new: World) -> (World, bool) {
        // The new world is only a source of changed values. Caches are derived from the old
        // world and patched incrementally; anything only present in the new world's cache is
        // discarded.
        use imbl::ordmap::DiffItem::{Add, Remove, Update};
        let mut ret = self.clone();
        let mut spatial_dirty = false;

        for diff in self.vehicles.diff(&new.vehicles) {
            match diff {
                Add(key, vehicle) => {
                    ret.vehicles.insert_new(*key, vehicle.data.clone());
                }
                Remove(key, _) => {
                    ret.vehicles.remove(key);
                }
                Update { old: (key, _), new: (_, new_vehicle) } => {
                    if let Some(vehicle) = ret.vehicles.get_mut(key) {
                        vehicle.data = new_vehicle.data.clone();
                    }
                }
            }
        }

        for diff in self.stations.diff(&new.stations) {
            match diff {
                Add(key, station) => {
                    ret.stations.insert_new(*key, station.data.clone());
                }
                Remove(key, _) => {
                    ret.stations.remove(key);
                }
                Update { old: (key, _), new: (_, new_station) } => {
                    if let Some(station) = ret.stations.get_mut(key) {
                        station.data = new_station.data.clone();
                    }
                }
            }
        }

        for diff in self.graph.nodes.diff(&new.graph.nodes) {
            spatial_dirty = true;
            match diff {
                Add(node_key, node) => {
                    let node_key = *node_key;
                    if let Some(station) = ret.stations.get_mut(&node.parent) {
                        insert_sorted(&mut station.cache.nodes, node_key);
                    }
                    ret.graph.nodes.insert_new(node_key, node.data.clone());
                }
                Remove(node_key, node) => {
                    let node_key = *node_key;
                    if let Some(station) = ret.stations.get_mut(&node.parent) {
                        remove_sorted(&mut station.cache.nodes, &node_key);
                    }
                    ret.graph.nodes.remove(&node_key);
                }
                Update { old: (node_key, old_node), new: (_, new_node) } => {
                    let node_key = *node_key;
                    if old_node.parent != new_node.parent {
                        if let Some(station) = ret.stations.get_mut(&old_node.parent) {
                            remove_sorted(&mut station.cache.nodes, &node_key);
                        }
                        if let Some(station) = ret.stations.get_mut(&new_node.parent) {
                            insert_sorted(&mut station.cache.nodes, node_key);
                        }
                    }
                    if let Some(node) = ret.graph.nodes.get_mut(&node_key) {
                        node.data = new_node.data.clone();
                    }
                }
            }
        }

        for diff in self.graph.intervals.diff(&new.graph.intervals) {
            spatial_dirty = true;
            match diff {
                Add(key, interval) => {
                    ret.graph.insert_interval(*key, interval.data.clone());
                }
                Remove(key, _) => {
                    ret.graph.remove_interval(key);
                }
                Update { old: (key, _), new: (_, new_interval) } => {
                    if let Some(interval) = ret.graph.intervals.get_mut(key) {
                        interval.data = new_interval.data.clone();
                    }
                }
            }
        }

        for diff in self.trips.diff(&new.trips) {
            spatial_dirty = true;
            match diff {
                Add(key, trip) => {
                    add_trip_to_caches(&mut ret, *key, trip, &new.graph);
                    ret.trips.insert_new(*key, trip.data.clone());
                }
                Remove(key, trip) => {
                    remove_trip_from_caches(&mut ret, *key, trip, &self.graph);
                    ret.trips.remove(key);
                }
                Update { old: (key, old_trip), new: (_, new_trip) } => {
                    remove_trip_from_caches(&mut ret, *key, old_trip, &self.graph);
                    add_trip_to_caches(&mut ret, *key, new_trip, &new.graph);
                    if let Some(trip) = ret.trips.get_mut(key) {
                        trip.data = new_trip.data.clone();
                    }
                }
            }
        }

        for diff in self.service_classes.diff(&new.service_classes) {
            match diff {
                Add(key, class) => {
                    ret.service_classes.insert_new(*key, class.data.clone());
                }
                Remove(key, _) => {
                    ret.service_classes.remove(key);
                }
                Update { old: (key, _), new: (_, new_class) } => {
                    if let Some(class) = ret.service_classes.get_mut(key) {
                        class.data = new_class.data.clone();
                    }
                }
            }
        }

        for diff in self.routes.diff(&new.routes) {
            match diff {
                Add(key, route) => {
                    ret.routes.insert_new(*key, route.data.clone());
                }
                Remove(key, _) => {
                    ret.routes.remove(key);
                }
                Update { old: (key, _), new: (_, new_route) } => {
                    if let Some(route) = ret.routes.get_mut(key) {
                        route.data = new_route.data.clone();
                    }
                }
            }
        }

        // Changing the coordinate type reinterprets every stored coordinate, so the spatial
        // caches have to be rebuilt as well.
        if self.graph.coord_type != new.graph.coord_type {
            spatial_dirty = true;
        }
        ret.graph.coord_type = new.graph.coord_type;

        if spatial_dirty {
            ret.graph.populate_interval_neighbors();
        }

        (ret, spatial_dirty)
    }
}

fn add_trip_to_caches(ret: &mut World, trip_key: crate::TripKey, trip: &Trip, graph: &Graph) {
    for_each_trip_interval(&trip.schedule, graph, |interval_key| {
        if let Some(interval) = ret.graph.intervals.get_mut(&interval_key) {
            insert_sorted(&mut interval.cache.trips, trip_key);
        }
    });
    for vehicle_key in &trip.vehicles {
        if let Some(vehicle) = ret.vehicles.get_mut(vehicle_key) {
            insert_sorted(&mut vehicle.cache.trips, trip_key);
        }
    }
}

fn remove_trip_from_caches(ret: &mut World, trip_key: crate::TripKey, trip: &Trip, graph: &Graph) {
    for_each_trip_interval(&trip.schedule, graph, |interval_key| {
        if let Some(interval) = ret.graph.intervals.get_mut(&interval_key) {
            remove_sorted(&mut interval.cache.trips, &trip_key);
        }
    });
    for vehicle_key in &trip.vehicles {
        if let Some(vehicle) = ret.vehicles.get_mut(vehicle_key) {
            remove_sorted(&mut vehicle.cache.trips, &trip_key);
        }
    }
}

fn for_each_trip_interval(schedule: &TripSchedule, graph: &Graph, mut f: impl FnMut(IntervalKey)) {
    schedule.estimates(graph, |estimates| {
        for [(_, curr), (_, next)] in estimates.array_windows() {
            if curr.node_key() == next.node_key() {
                continue;
            }
            f(IntervalKey::new(curr.node_key(), next.node_key()));
        }
    });
}

fn insert_sorted<T: Ord + Clone>(values: &mut EcoVec<T>, value: T) {
    if let Err(index) = values.binary_search(&value) {
        values.insert(index, value);
    }
}

fn remove_sorted<T: Ord + Clone>(values: &mut EcoVec<T>, value: &T) {
    if let Ok(index) = values.binary_search(value) {
        values.remove(index);
    }
}
