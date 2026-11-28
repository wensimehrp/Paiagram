use egui::*;
use itertools::Itertools;
use paiagram_core::XyPos;
use paiagram_core::spatial_index::{
    IntervalRTreeObject, IntervalsRTree, NodeRTreeObject, NodesRTree, SpatialCache,
    TripLegRTreeObject, TripLegsRTree,
};
use paiagram_core::time::TimetableTime;
use paiagram_selection::{SelectedItem, SelectedItems};
use walkers::Projector;

use crate::App;
use crate::distance_to_line::distance_sq_to_line;
use crate::tiles::map::map_content::trip_leg_current_pos;
use crate::tiles::map::projection::XyProjection;

const SELECTION_RADIUS: f32 = 10.0;
const SELECTION_RADIUS_SQ: f32 = SELECTION_RADIUS * SELECTION_RADIUS;

pub fn select_map_contents(app: &mut App, ui: &mut Ui, response: &Response, projector: &Projector) {
    puffin::profile_function!();

    let coord_type = app.graph.coord_type;
    let pos_to_xy = |pos: Pos2| XyProjection::pos_to_xy(projector, pos);
    let xy_to_pos = |xy: XyPos| XyProjection::xy_to_pos(projector, xy);

    if response.clicked()
        && let Some(pointer_pos) = response.interact_pointer_pos()
    {
        let area: Rect = Rect::from_pos(pointer_pos).expand(SELECTION_RADIUS);
        let xy_min = pos_to_xy(area.left_top());
        let xy_max = pos_to_xy(area.right_bottom());
        if ui.input(|r| r.modifiers.shift) {
            let SpatialCache { intervals, nodes, trip_legs } = app.spatial();
            if let Some(new_selected) = match app.selected_items {
                SelectedItems::Trips(_) => find_trip_within_range(
                    trip_legs,
                    xy_min,
                    xy_max,
                    pointer_pos,
                    app.timer.seconds(),
                    xy_to_pos,
                )
                .map(|trip| SelectedItem::Trip(trip.trip_key.into())),
                SelectedItems::Nodes(_) => {
                    find_node_within_range(nodes, xy_min, xy_max, pointer_pos, xy_to_pos)
                        .map(|n| SelectedItem::Node(n.node_key))
                }
                SelectedItems::Intervals(_) => {
                    find_interval_within_range(intervals, xy_min, xy_max, pointer_pos, xy_to_pos)
                        .map(|interval| SelectedItem::Interval(interval.interval_key))
                }
                _ => None,
            } {
                app.selected_items.merge(new_selected);
            }
        } else if let SelectedItems::None = app.selected_items.take() {
            let SpatialCache { intervals, nodes, trip_legs } = app.spatial();
            app.selected_items = find_trip_within_range(
                trip_legs,
                xy_min,
                xy_max,
                pointer_pos,
                app.timer.seconds(),
                xy_to_pos,
            )
            .map(|leg| SelectedItem::Trip(leg.trip_key.into()))
            .or_else(|| {
                find_node_within_range(nodes, xy_min, xy_max, pointer_pos, xy_to_pos)
                    .map(|n| SelectedItem::Node(n.node_key))
            })
            .or_else(|| {
                find_interval_within_range(intervals, xy_min, xy_max, pointer_pos, xy_to_pos)
                    .map(|interval| SelectedItem::Interval(interval.interval_key))
            })
            .map_or_else(
                || {
                    let coord =
                        coord_type.unproject(XyProjection::pos_to_xy(projector, pointer_pos));
                    SelectedItems::Coordinate((coord, String::new()))
                },
                SelectedItems::from,
            );
        }
    }
}

pub fn find_node_within_range(
    nodes: &NodesRTree,
    xy_min: XyPos,
    xy_max: XyPos,
    pointer_pos: Pos2,
    xy_to_pos: impl Fn(XyPos) -> Pos2 + Copy,
) -> Option<NodeRTreeObject> {
    nodes
        .get(xy_min, xy_max)
        .map(|node| (node, xy_to_pos(node.xy).distance_sq(pointer_pos)))
        .filter_map(|(node, dist_sq)| (dist_sq < SELECTION_RADIUS_SQ).then_some((node, dist_sq)))
        .min_by(|(_, d1), (_, d2)| f32::total_cmp(d1, d2))
        .map(|(n, _)| n)
}

pub fn find_interval_within_range(
    intervals: &IntervalsRTree,
    xy_min: XyPos,
    xy_max: XyPos,
    pointer_pos: Pos2,
    xy_to_pos: impl Fn(XyPos) -> Pos2 + Copy,
) -> Option<IntervalRTreeObject> {
    intervals
        .get(xy_min, xy_max)
        .flat_map(|interval| {
            interval
                .nodes
                .iter()
                .copied()
                .map(|(xy, _)| xy)
                .map(xy_to_pos.clone())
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

pub fn find_trip_within_range(
    trip_legs: &TripLegsRTree,
    xy_min: XyPos,
    xy_max: XyPos,
    pointer_pos: Pos2,
    current_secs: f64,
    xy_to_pos: impl Fn(XyPos) -> Pos2 + Copy,
) -> Option<TripLegRTreeObject> {
    trip_legs
        .get(xy_min, xy_max, TimetableTime(current_secs as i32))
        .filter_map(|leg| {
            trip_leg_current_pos(leg.clone(), current_secs, xy_to_pos).and_then(|pos| {
                let dist_sq = pos.distance_sq(pointer_pos);
                (dist_sq < SELECTION_RADIUS_SQ).then_some((leg, dist_sq))
            })
        })
        .min_by(|(_, d1), (_, d2)| f32::total_cmp(d1, d2))
        .map(|(leg, _)| leg)
}
