// SPDX-License-Identifier: MPL-2.0
use ecow::EcoVec;
use rayon::join;
use rstar::{AABB, Envelope, RTree, RTreeObject};

use crate::{Coord, CoordType, Interval, IntervalCache, IntervalKey, Memo, NodeKey, World, XyPos};

/// Spatial caches used for fast geographic lookups.
///
/// Every tree is derived from the rest of the world, so the cache is never
/// persisted. Instead it is rebuilt from scratch whenever the world changes.
///
/// The trees index projected positions ([`XyPos`]) rather than stored coordinates ([`Coord`]), so
/// they can be queried directly with positions obtained from the screen.
#[derive(Default, Clone, Debug)]
pub struct SpatialCache {
    pub intervals: IntervalsRTree,
    pub nodes: NodesRTree,
}

impl SpatialCache {
    pub fn build(world: &World) -> Self {
        puffin::profile_function!();
        let (intervals, nodes) = join(
            || IntervalsRTree::from_world(world.clone()),
            || NodesRTree::from_world(world.clone()),
        );
        Self { intervals, nodes }
    }
}

/// Normalise the two corners of a query and build the matching 2D envelope.
fn envelope_2d(xy_min: XyPos, xy_max: XyPos) -> AABB<[i64; 2]> {
    AABB::from_corners([xy_min.0.min(xy_max.0) as i64, xy_min.1.min(xy_max.1) as i64], [
        xy_min.0.max(xy_max.0) as i64,
        xy_min.1.max(xy_max.1) as i64,
    ])
}

#[derive(Clone, Debug)]
pub struct IntervalRTreeObject {
    pub interval_key: IntervalKey,
    pub projected_pts: EcoVec<(XyPos, f32)>,
}

impl RTreeObject for IntervalRTreeObject {
    type Envelope = AABB<[i64; 2]>;
    fn envelope(&self) -> Self::Envelope {
        self.projected_pts.iter().fold(AABB::new_empty(), |mut aabb, &(xy, _)| {
            aabb.merge(&AABB::from_point([i64::from(xy.0), i64::from(xy.1)]));
            aabb
        })
    }
}

/// Builds the progress and projected positions for an interval.
///
/// Distances are measured on the stored [`Coord`]s, since the projection may distort lengths;
/// the positions themselves are projected so the index can be queried with [`XyPos`].
fn build_progress(
    coord_type: &CoordType,
    interval: &Memo<Interval, IntervalCache>,
) -> EcoVec<(XyPos, f32)> {
    let mut positions = EcoVec::with_capacity(interval.positions().count());
    let mut prev: Option<Coord> = None;
    let mut total_distance = 0.0f32;
    for coord in interval.positions() {
        if let Some(prev) = prev {
            total_distance += coord_type.distances_meters(prev, coord) as f32;
        }
        prev = Some(coord);
        positions.push((coord_type.project(coord), total_distance));
    }
    // normalize the progresses
    for (_, progress) in positions.make_mut().iter_mut() {
        *progress /= total_distance
    }
    positions
}

#[derive(Clone, Debug, Copy)]
pub struct NodeRTreeObject {
    pub node_key: NodeKey,
    pub pos: XyPos,
}

impl RTreeObject for NodeRTreeObject {
    type Envelope = AABB<[i64; 2]>;
    fn envelope(&self) -> Self::Envelope {
        AABB::from_point([i64::from(self.pos.0), i64::from(self.pos.1)])
    }
}

#[derive(Default, Clone, Debug)]
pub struct IntervalsRTree(RTree<IntervalRTreeObject>);

impl IntervalsRTree {
    /// Build the tree from every interval in the world's graph.
    fn from_world(world: World) -> Self {
        puffin::profile_function!();
        let objects = world
            .graph
            .intervals
            .iter()
            .map(|(interval_key, interval)| IntervalRTreeObject {
                interval_key: *interval_key,
                projected_pts: build_progress(&world.graph.coord_type, interval),
            })
            .collect();
        Self(RTree::bulk_load(objects))
    }

    /// Get all interval entries whose geometry intersects the given box.
    pub fn get_intersecting(
        &self,
        xy_min: XyPos,
        xy_max: XyPos,
    ) -> impl Iterator<Item = &IntervalRTreeObject> {
        self.0.locate_in_envelope_intersecting(&envelope_2d(xy_min, xy_max))
    }
}

#[derive(Default, Clone, Debug)]
pub struct NodesRTree(RTree<NodeRTreeObject>);

impl NodesRTree {
    /// Build the tree from every node in the world's graph.
    fn from_world(world: World) -> Self {
        puffin::profile_function!();
        let objects = world
            .graph
            .nodes()
            .iter()
            .map(|(node_key, node)| NodeRTreeObject {
                node_key: *node_key,
                pos: world.graph.coord_type.project(node.coor),
            })
            .collect();
        Self(RTree::bulk_load(objects))
    }

    /// Get all node entries whose geometry intersects the given box.
    pub fn get_intersecting(
        &self,
        xy_min: XyPos,
        xy_max: XyPos,
    ) -> impl Iterator<Item = NodeRTreeObject> {
        self.0.locate_in_envelope_intersecting(&envelope_2d(xy_min, xy_max)).cloned()
    }
}
