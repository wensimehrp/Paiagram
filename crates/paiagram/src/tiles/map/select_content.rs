use std::iter;

use egui::*;
use itertools::Itertools;
use paiagram_core::spatial_index::{
    IntervalRTreeObject, IntervalsRTree, NodeRTreeObject, NodesRTree, SpatialCache,
};
use paiagram_core::time::TimetableTime;
use paiagram_core::{TripIntervalCache, World, XyPos};
use paiagram_selection::{SelectedItem, SelectedItems};
use walkers::Projector;

use crate::App;
use crate::distance_to_line::distance_sq_to_line;
use crate::tiles::map::map_content::trip_leg_current_pos;
use crate::tiles::map::projection::XyProjection;

/// The capturing radius. When the user clicks, anything within this radius may be selected.
const SELECTION_RADIUS: f32 = 10.0;
/// [`SELECTION_RADIUS`] squared for faster calculation.
const SELECTION_RADIUS_SQ: f32 = SELECTION_RADIUS * SELECTION_RADIUS;

/// Replace the selected item in the app with an item from the map, if there's user interaction.
/// This requires the current selected items as input as the user may want to select more items.
pub fn select_map_contents(
    app: &mut App,
    ctx: &Context,
    response: &Response,
    projector: &Projector,
) {
    puffin::profile_function!();

    let coord_type = app.graph.coord_type;
    let pos_to_xy = |pos: Pos2| XyProjection::pos_to_xy(projector, pos);
    let xy_to_pos = |xy: XyPos| XyProjection::xy_to_pos(projector, xy);

    if !response.clicked() {
        return;
    };
    let Some(pointer_pos) = response.interact_pointer_pos() else {
        return;
    };

    let area: Rect = Rect::from_pos(pointer_pos).expand(SELECTION_RADIUS);
    let xy_range = (pos_to_xy(area.left_top()), pos_to_xy(area.right_bottom()));

    // Take the selected item
    let mut curr_selected = app.selected_items.take();
    let SpatialCache { intervals, nodes } = app.spatial();

    let find_trip = || {
        find_trip_in_range(app, intervals, xy_range, pointer_pos, app.timer.seconds(), xy_to_pos)
            .map(|trip| SelectedItem::Trip(trip.key.into()))
    };
    let find_node = || {
        find_node_in_range(nodes, xy_range, pointer_pos, xy_to_pos)
            .map(|n| SelectedItem::Node(n.node_key))
    };
    let find_interval = || {
        find_interval_in_range(intervals, xy_range, pointer_pos, xy_to_pos)
            .map(|interval| SelectedItem::Interval(interval.interval_key))
    };
    let find_coord = || {
        let coord = coord_type.unproject(XyProjection::pos_to_xy(projector, pointer_pos));
        SelectedItems::Coordinate((coord, String::new()))
    };

    // Try to merge items if the shift modifier is active.
    // When the modifier is active, only look for the same group of items.
    if ctx.input(|r| r.modifiers.shift) {
        if let Some(new_selected) = match app.selected_items {
            SelectedItems::Trips(_) => find_trip(),
            SelectedItems::Nodes(_) => find_node(),
            SelectedItems::Intervals(_) => find_interval(),
            _ => None,
        } {
            curr_selected.merge(new_selected);
            app.selected_items = curr_selected;
        }
    } else if let SelectedItems::None = curr_selected {
        app.selected_items = find_trip()
            .or_else(find_node)
            .or_else(find_interval)
            .map_or_else(find_coord, SelectedItems::from);
    }
}

pub fn find_node_in_range(
    nodes: &NodesRTree,
    (xy_min, xy_max): (XyPos, XyPos),
    pointer_pos: Pos2,
    xy_to_pos: impl Fn(XyPos) -> Pos2 + Copy,
) -> Option<NodeRTreeObject> {
    nodes
        .get_intersecting(xy_min, xy_max)
        .map(|node| (node, xy_to_pos(node.pos).distance_sq(pointer_pos)))
        .filter_map(|(node, dist_sq)| (dist_sq < SELECTION_RADIUS_SQ).then_some((node, dist_sq)))
        .min_by(|(_, d1), (_, d2)| f32::total_cmp(d1, d2))
        .map(|(n, _)| n)
}

pub fn find_interval_in_range(
    intervals: &IntervalsRTree,
    (xy_min, xy_max): (XyPos, XyPos),
    pointer_pos: Pos2,
    xy_to_pos: impl Fn(XyPos) -> Pos2 + Copy,
) -> Option<IntervalRTreeObject> {
    intervals
        .get_intersecting(xy_min, xy_max)
        .flat_map(|interval| {
            interval
                .projected_pts
                .iter()
                .copied()
                .map(|(xy, _)| xy)
                .map(xy_to_pos)
                .tuple_windows()
                .zip(std::iter::repeat(interval))
        })
        .map(|((prev, curr), interval)| (interval, distance_sq_to_line((prev, curr), pointer_pos)))
        .filter_map(|(interval, dist_sq)| {
            (dist_sq < SELECTION_RADIUS_SQ).then_some((interval, dist_sq))
        })
        .min_by(|(_, d1), (_, d2)| f32::total_cmp(d1, d2))
        .map(|(interval, _)| interval.clone())
}

pub fn find_trip_in_range(
    world: &World,
    intervals: &IntervalsRTree,
    (xy_min, xy_max): (XyPos, XyPos),
    pointer_pos: Pos2,
    current_secs: f64,
    xy_to_pos: impl Fn(XyPos) -> Pos2 + Copy,
) -> Option<TripIntervalCache> {
    let curr_time = TimetableTime(current_secs as i32);
    intervals
        .get_intersecting(xy_min, xy_max)
        .filter_map(|obj| world.graph.intervals().get(&obj.interval_key).zip(Some(obj)))
        .flat_map(|(itv, obj)| iter::zip(itv.trips_at(curr_time), iter::repeat(obj)))
        .filter_map(|(trip_info, obj)| {
            trip_leg_current_pos(trip_info, current_secs, obj, xy_to_pos).and_then(|pos| {
                let dist_sq = pos.distance_sq(pointer_pos);
                (dist_sq < SELECTION_RADIUS_SQ).then_some((*trip_info, dist_sq))
            })
        })
        .min_by(|(_, d1), (_, d2)| f32::total_cmp(d1, d2))
        .map(|(leg, _)| leg)
}
