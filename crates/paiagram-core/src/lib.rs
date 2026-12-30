// SPDX-License-Identifier: MPL-2.0
//! The core of the Paiagram application. This crate contains the systems used in the runtime and
//! the types.

pub mod colors;
mod graph;
mod interval;
mod key_gen;
mod make_type;
pub mod problems;
pub mod route;
mod save;
pub mod spatial_index;
pub mod trip;
pub mod units;
mod world;

use std::num::NonZeroU32;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, mpsc};

use arc_swap::ArcSwapOption;
use ecow::{EcoString, EcoVec};
pub use egui::Color32;
pub use graph::IntervalDirection;
pub use interval::TripIntervalCache;
pub use key_gen::Key;
use make_type::make_type;
use nohash_hasher::BuildNoHashHasher;
use route::RouteIntervals;
pub use save::SaveData;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use spatial_index::SpatialCache;
pub use units::*;

use crate::trip::TripSchedule;
use crate::world::UpdateItem;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImportMode {
    /// Keep the current world and add the imported entities to it.
    Merge,
    /// Discard the current world and replace it with the imported one.
    Replace,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Memo<D, C> {
    #[serde(flatten)]
    data: D,
    #[serde(skip)]
    pub cache: C,
}

#[cfg(debug_assertions)]
impl<D: PartialEq, C: PartialEq> Memo<D, C> {
    /// Compare both data and cache. Use this for verification
    pub(crate) fn data_cache_eq(&self, other: &Self) -> bool {
        self.data.eq(&other.data) && self.cache.eq(&other.cache)
    }
}

pub trait MemoMapExt<K, D, C> {
    fn insert_new(&mut self, key: K, data: D) -> Option<Memo<D, C>>;
}

impl<D: PartialEq, C> PartialEq for Memo<D, C> {
    fn eq(&self, other: &Self) -> bool {
        self.data.eq(&other.data)
    }
}

impl<D, C> Deref for Memo<D, C> {
    type Target = D;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl<D, C> DerefMut for Memo<D, C> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}

// The `make_type` macro generates a field in the `World` struct. The macro automatically generates
// the necessary types, including the field's key, debug impl, serde impl, data, and cache
make_type! {
    // The field's name. In this case it's `Trip`, so the macro generates `TripKey`,
    // `TripCollection`, related counter methods, etc.
    Trip,
    // What and how to print when debugging a TripKey
    get_name = |world: &World, key| world.trips.get(key).map(|wfc| wfc.name.clone()),
    // The data section. Only data would be serialized when creating a save.
    data {
        name: EcoString,
        schedule: TripSchedule,
        service_class: Option<ServiceClassKey>,
        /// The vehicles that serve this trip. Most trips have a single vehicle.
        vehicles: SmallVec<VehicleKey, 1>,
    }
    // The cache section. Cache is derived from data and other cache fields.
    cache {
        // See the next `make_type` block for how to manage cache fields.
    }
}

make_type! {
    Vehicle,
    get_name = |world: &World, key| world.vehicles.get(key).map(|wfc| wfc.name.clone()),
    data {
        name: EcoString,
    }
    // Each cache field is defined in the form of
    // `field_name: FieldType => FieldUpdateVariant`
    //
    // Cache is derived from data and other cache fields. Each cache field must
    // correspond to a `world::UpdateItem` variant, which is defined in `world.rs`.
    // `world.rs` contains the code for updating cache.
    cache {
        /// The trips served by this vehicle.
        trips: EcoVec<TripKey> => UpdateItem::TripVehicles(..),
    }
}

make_type! {
    Station,
    get_name = |world: &World, key| world.stations.get(key).map(|wfc| wfc.name.clone()),
    data {
        name: EcoString,
        coor: Coord,
    }
    cache {
        /// Nodes that belong to this station. Sorted and deduplicated
        nodes: EcoVec<NodeKey> => UpdateItem::StationNodes(..),
    }
}

// better make some type-level guarantee that this
make_type! {
    /// A node in the network. A node can be either of two types:
    /// A _platform_, which represents a position where the vehicle can stop,
    /// or pass, or a _switch_, which is a railway switch or traffic junction.
    Node,
    get_name = |world: &World, key| world.graph.nodes.get(key).map(|wfc| wfc.name.clone()),
    data {
        /// The position of the node
        name: EcoString,
        parent: StationKey,
        coor: Coord,
    }
    cache { }
}

make_type! {
    /// The service class of the vehicle
    ServiceClass,
    get_name = |world: &World, key| world.service_classes.get(key).map(|wfc| wfc.name.clone()),
    data {
        /// The name of the service class
        name: EcoString,
        /// The stroke style displayed on the diagram.
        style: StrokeStyle,
    }
    cache { }
}

make_type! {
    /// The route.
    Route,
    get_name = |world: &World, key| world.routes.get(key).map(|wfc| wfc.name.clone()),
    data {
        /// The name of the route.
        name: EcoString,
        /// Intervals the route contains
        intervals: RouteIntervals,
    }
    cache {
        /// Signals the marey tile to update the route.
        marey_generation: u8 => UpdateItem::MareyGeneration(..),
    }
}

make_type! {
    /// An interval is a directed edge, so the ordered pair of
    /// its endpoints, [`IntervalKey`], uniquely identifiy it. Parallel edges are not allowed.
    Interval,
    key = graph::SortedKey,
    get_name = |world: &World, key: &IntervalKey| {
        world.graph.nodes
            .get(&key.hi).zip(world.graph.nodes.get(&key.lo))
            .map(|(n1, n2)| format!("{} <-> {}", n1.name, n2.name))
    },
    data {
        /// The nodes between the two nodes this interval connects.
        /// Stored in high -> low order
        intermediate_nodes: EcoVec<Coord>,
        /// The length of the interval. If the length is None, then it is calculated from
        /// the intermediate nodes and the endpoint node positions.
        length: Option<NonZeroU32>,
        direction: graph::IntervalDirection,
    }
    cache {
        /// The coordinate of the higher keyed node
        hi_coor: Coord => UpdateItem::IntervalNeighbors(..),
        /// The coordinate of the lower keyed node
        lo_coor: Coord => UpdateItem::IntervalNeighbors(..),
        /// Trips passing this interval
        trips: EcoVec<TripIntervalCache> => UpdateItem::TripRoute(..),
    }
}

/// The style of a stroke
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct StrokeStyle {
    pub color: Color32,
    pub width: u8,
}

impl StrokeStyle {
    pub fn to_egui_stroke(self) -> egui::Stroke {
        egui::Stroke::new(self.width as f32, self.color)
    }
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self { color: Color32::GRAY, width: 1 }
    }
}

/// The source of everything in the app.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct World {
    pub trips: TripCollection,
    pub vehicles: VehicleCollection,
    pub stations: StationCollection,
    pub graph: graph::Graph,
    pub service_classes: ServiceClassCollection,
    pub routes: RouteCollection,
}

/// A backup for the current world. This can be used to implement emergency save
pub static WORLD_BACKUP: ArcSwapOption<World> = ArcSwapOption::const_empty();

impl World {
    /// Insert every entity from `other`, keeping the entities already present in `self`.
    fn union(self, other: Self) -> Self {
        puffin::profile_function!();
        let Self {
            trips: trips_curr,
            vehicles: vehicles_curr,
            stations: stations_curr,
            graph: graph_curr,
            service_classes: service_classes_curr,
            routes: routes_curr,
        } = self;
        let Self {
            trips: trips_incoming,
            vehicles: vehicles_incoming,
            stations: stations_incoming,
            graph: graph_incoming,
            service_classes: service_classes_incoming,
            routes: routes_incoming,
        } = other;
        use rayon::join;
        // stupid blob of stuff
        #[rustfmt::skip]
        let (((trips, vehicles), (stations, graph)), (service_classes, routes)) = join(
            || join(
                || join(
                    || trips_curr.union(trips_incoming),
                    || vehicles_curr.union(vehicles_incoming)),
                || join(
                    || stations_curr.union(stations_incoming),
                    || graph_curr.union(graph_incoming))),
            || join(
                || service_classes_curr.union(service_classes_incoming),
                || routes_curr.union(routes_incoming),
        ));
        Self { trips, vehicles, stations, graph, service_classes, routes }
    }

    /// Get the serivce class stroke style of a trip, or return the default style
    pub fn get_service_class_stroke_or_default(
        &self,
        service_class_key: Option<ServiceClassKey>,
    ) -> egui::Stroke {
        service_class_key
            .and_then(|key| self.service_classes.get(&key))
            .map_or_default(|wfc| wfc.style)
            .to_egui_stroke()
    }
}

/// The truth of the application. This structure holds a write-only log and a set of undos and
/// redos, as well as the current world.
///
/// The source is not clonable, and should not be cloned anyways.
pub struct Source {
    /// The current world
    world: World,
    history: Vec<World>,
    /// the amount of redos available at this point
    redo_len: usize,
    revision: u64,
    spatial: SpatialCache,
    spatial_tx: mpsc::Sender<(u64, SpatialCache)>,
    spatial_rx: mpsc::Receiver<(u64, SpatialCache)>,
}

impl Deref for Source {
    type Target = World;
    fn deref(&self) -> &Self::Target {
        &self.world
    }
}

impl Source {
    pub fn new() -> Self {
        let (spatial_tx, spatial_rx) = mpsc::channel();
        Self {
            world: World::default(),
            history: Vec::new(),
            redo_len: 0,
            revision: 0,
            spatial: SpatialCache::default(),
            spatial_tx,
            spatial_rx,
        }
    }
    /// Changes after every successful command, undo, and redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// The source's spatial cache for intervals and nodes
    pub fn spatial(&self) -> &SpatialCache {
        &self.spatial
    }
    /// Available history
    pub fn history(&self) -> &[World] {
        &self.history
    }
    /// The underlying world
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Update the source for this frame.
    /// - Update the world backup
    /// - Update the spatial caches
    pub fn begin_frame(&mut self) {
        puffin::profile_function!();
        WORLD_BACKUP.store(Some(Arc::new(self.world.clone())));
        if let Ok((build_idx, new_spatial)) = self.spatial_rx.try_recv() {
            if build_idx == self.revision() {
                self.spatial = new_spatial;
            } else {
                self.spawn_spatial_build();
            }
        }
    }

    /// Mutate the world and make a backup
    // TODO: wrap mutate in a custom function in crate `paiagram`
    pub fn mutate(&mut self, f: impl FnOnce(World) -> Result<World, String>) -> Result<(), String> {
        puffin::profile_function!();
        let new = f(self.world.clone())?;
        let (new_with_cache, update_spatial_cache) = World::populate_cache(self, new);

        if update_spatial_cache {
            self.spawn_spatial_build();
        }

        if self.redo_len > 0 {
            let active_len = self.history.len() - self.redo_len;
            self.history.truncate(active_len);
            self.redo_len = 0;
        }

        // Replace the current world with the new world + push the current world into the undo stack
        self.history.push(std::mem::replace(&mut self.world, new_with_cache));
        self.revision += 1;
        Ok(())
    }

    /// Build the spatial cache on the rayon pool.
    fn spawn_spatial_build(&self) {
        let revision = self.revision;
        let world = self.world.clone();
        let sender = self.spatial_tx.clone();
        rayon::spawn(move || {
            puffin::profile_scope!("spatial_cache_build");
            let cache = SpatialCache::build(&world);
            let _ = sender.send((revision, cache));
        });
    }

    /// Applies an imported world, either on top of the current one or replacing it.
    pub fn import(&mut self, world: World, mode: ImportMode) -> Result<(), String> {
        puffin::profile_function!();
        self.mutate(move |existing| {
            Ok(match mode {
                ImportMode::Merge => existing.union(world),
                ImportMode::Replace => world,
            })
        })
    }

    pub fn undoable(&self) -> bool {
        self.history.len() > self.redo_len
    }
    pub fn redoable(&self) -> bool {
        self.redo_len > 0
    }

    pub fn undo(&mut self) -> Result<(), String> {
        puffin::profile_function!();
        if !self.undoable() {
            return Err("No undos available".into());
        }
        let target_idx = self.history.len() - 1 - self.redo_len;
        std::mem::swap(&mut self.world, &mut self.history[target_idx]);
        self.redo_len += 1;
        self.revision += 1;
        self.spawn_spatial_build();
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), String> {
        puffin::profile_function!();
        if !self.redoable() {
            return Err("No redos available".into());
        }
        self.redo_len -= 1;
        let target_idx = self.history.len() - 1 - self.redo_len;
        std::mem::swap(&mut self.world, &mut self.history[target_idx]);
        self.revision += 1;
        self.spawn_spatial_build();
        Ok(())
    }
}

impl Default for Source {
    fn default() -> Self {
        Self::new()
    }
}
