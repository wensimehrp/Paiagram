use std::iter;

use egui::emath::inverse_lerp;
use egui::*;
use paiagram_core::spatial_index::{IntervalRTreeObject, NodeRTreeObject};
use paiagram_core::time::TimetableTime;
use paiagram_core::{TripIntervalCache, XyPos};
use walkers::Projector;

use crate::App;
use crate::font::TIMETABLE_FONT_ID;
use crate::tiles::map::gpu_draw::GraphCallback;
use crate::tiles::map::graph_intervals::graph_intervals::IntervalPoint;
use crate::tiles::map::graph_nodes::graph_nodes::NodePoint;
use crate::tiles::map::projection::XyProjection;

const ICON_HALF_SIZE: f32 = 18.0;

/// Decodes the embedded trip icon and uploads it as an egui texture. Every trip uses the same
/// texture for now, so egui batches all icon quads into one draw call.
pub fn load_trip_icon(ctx: &Context) -> TextureHandle {
    let decoded = image::load_from_memory(include_bytes!("../../../../../assets/raicho_485.png"))
        .expect("the embedded trip icon must be a valid PNG")
        .into_rgba8();

    // The icon is drawn from one square quad, so pad it with transparent pixels instead of
    // stretching it. This preserves the original aspect ratio.
    let side = decoded.width().max(decoded.height());
    let mut rgba = image::RgbaImage::new(side, side);
    let x = i64::from((side - decoded.width()) / 2);
    let y = i64::from((side - decoded.height()) / 2);
    image::imageops::overlay(&mut rgba, &decoded, x, y);

    let image = ColorImage::from_rgba_unmultiplied([side as usize, side as usize], rgba.as_raw());
    ctx.load_texture("graph_trip_icon", image, TextureOptions::LINEAR)
}

pub fn render_map_contents(
    app: &App,
    trip_icon: TextureId,
    ui: &mut Ui,
    response: &Response,
    projector: &Projector,
) {
    puffin::profile_function!();

    const DISPLAY_ZOOM_THRESHOLD: f64 = 8.0;
    const DISPLAY_ZOOM_HARD_THRESHOLD: f64 = 7.0;
    let strength = ui.animate_bool_responsive(
        ui.scope_id().with("text display animation"),
        projector.zoom() > DISPLAY_ZOOM_THRESHOLD,
    );
    let strength = if projector.zoom() > DISPLAY_ZOOM_HARD_THRESHOLD { strength } else { 0.0 };

    let pos_to_xy = |pos: Pos2| XyProjection::pos_to_xy(projector, pos);
    let xy_to_pos = |xy: XyPos| XyProjection::xy_to_pos(projector, xy);

    let xy_min = pos_to_xy(response.rect.left_top());
    let xy_max = pos_to_xy(response.rect.right_bottom());

    // Intervals
    let mut callback = GraphCallback::new();
    {
        puffin::profile_scope!("map_intervals");
        callback.populate_uniforms(response.rect);
        let curr_time = TimetableTime(app.timer.seconds().round() as i32);
        for IntervalRTreeObject { interval_key, projected_pts: nodes } in
            app.spatial().intervals.get_intersecting(xy_min, xy_max)
        {
            let Some(((last, _), rest)) = nodes.split_last() else {
                continue;
            };
            callback.interval_points.extend(
                rest.iter()
                    .copied()
                    .map(|(xy, _)| xy)
                    .map(xy_to_pos)
                    .map(|pos| IntervalPoint::new((pos - response.rect.left_top()).into(), 1)),
            );
            let pos = xy_to_pos(*last) - response.rect.left_top();
            callback.interval_points.push(IntervalPoint::new(pos.into(), 0));
        }
    }

    // Nodes
    ui.scope(|ui| {
        puffin::profile_scope!("draw_nodes");
        ui.set_opacity(strength);
        ui.visuals_mut().text_options.color_transfer_function =
            epaint::FontColorTransferFunction::Off;
        for NodeRTreeObject { node_key, pos: xy } in
            app.spatial().nodes.get_intersecting(xy_min, xy_max)
        {
            let Some(node) = app.graph.nodes().get(&node_key) else {
                continue;
            };
            let node_pos = xy_to_pos(xy);
            callback.node_points.push(NodePoint::new(
                (node_pos - response.rect.left_top()).into(),
                u32::from_le_bytes(Color32::GRAY.to_array()),
            ));
            if strength > 0.1 {
                let galley = ui.painter().layout(
                    node.name.to_string(),
                    FontId::proportional(13.0),
                    Color32::BLACK,
                    200.0,
                );
                let text_pos = node_pos + vec2(0.0, 4.0) - vec2(galley.size().x / 2.0, 0.0);
                ui.painter().rect_filled(
                    Rect::from_min_size(text_pos, galley.size()).expand(2.0),
                    2.0,
                    Color32::from_white_alpha(128),
                );
                ui.painter().galley(text_pos, galley, Color32::WHITE);
            };
        }
    });

    // Trip legs
    let trip_legs = app
        .spatial()
        .intervals
        .get_intersecting(xy_min, xy_max)
        .filter_map(|itv| app.graph.intervals().get(&itv.interval_key).zip(Some(itv)))
        .flat_map(|(itv, rtree_obj)| {
            iter::zip(
                itv.trips_at(TimetableTime(app.timer.seconds() as i32)),
                iter::repeat(rtree_obj),
            )
        })
        .filter_map(|(trip_info, rtree_obj)| {
            app.trips
                .get(&trip_info.key)
                .map(|trip| (trip, app.get_service_class_stroke_or_default(trip.service_class)))
                .zip(trip_leg_current_pos(trip_info, app.timer.seconds(), rtree_obj, xy_to_pos))
        });

    if strength > 0.1 {
        puffin::profile_scope!("draw_trip_legs");
        ui.painter().add(callback.paint_callback(response.rect));
        // simply use egui's image features
        ui.scope(|ui| {
            ui.set_opacity(strength);
            ui.visuals_mut().text_options.color_transfer_function =
                epaint::FontColorTransferFunction::Off;
            for ((trip, stroke), trip_pos) in trip_legs {
                ui.painter().image(
                    trip_icon,
                    Rect::from_center_size(trip_pos, Vec2::splat(ICON_HALF_SIZE * 2.0)),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                let galley = ui.painter().layout(
                    trip.name.to_string(),
                    TIMETABLE_FONT_ID.clone(),
                    stroke.color,
                    100.0,
                );
                let text_pos = trip_pos + Vec2::new(0.0, -ICON_HALF_SIZE)
                    - vec2(galley.size().x / 2.0, galley.size().y);
                ui.painter().rect_filled(
                    Rect::from_min_size(text_pos, galley.size()).expand(2.0),
                    2.0,
                    Color32::from_white_alpha(128),
                );
                ui.painter().galley(text_pos, galley, stroke.color);
            }
        });
    } else {
        puffin::profile_scope!("draw_trip_legs");
        for ((_, stroke), trip_pos) in trip_legs {
            callback.node_points.push(NodePoint::new(
                (trip_pos - response.rect.left_top()).into(),
                u32::from_le_bytes(stroke.color.to_array()),
            ));
        }
        ui.painter().add(callback.paint_callback(response.rect));
    }
}

pub fn trip_leg_current_pos(
    trip_info: &TripIntervalCache,
    current_secs: f64,
    rtree_obj: &IntervalRTreeObject,
    xy_to_pos: impl Fn(XyPos) -> Pos2 + Copy,
) -> Option<Pos2> {
    let curr_progress = {
        let t1 = trip_info.dep.seconds() as f64;
        let t2 = trip_info.arr.seconds() as f64;
        // curr arr time is simply out of range.
        // Just clamp the value so it stays at the station...
        // don't use .clamp here. See the next few lines for the reason
        inverse_lerp(t1..=t2, current_secs).unwrap_or(0.0).at_least(0.0) as f32
    };
    // current_secs is a float while t1 and t2 are i32
    // this leaves a ~1 in-app second gap that duplicates entries.
    // simply remove the entry when progress > 1.0.
    if curr_progress > 1.0 {
        return None;
    }
    let curr_progress = if trip_info.is_hi_to_lo() { curr_progress } else { 1.0 - curr_progress };
    // Simple O(n) find
    let prev_idx: usize = rtree_obj
        .projected_pts
        .iter()
        .enumerate()
        .find_map(|(idx, &(_, interval_progress))| {
            (curr_progress >= interval_progress).then_some(idx)
        })
        .unwrap_or(0);

    let (prev_xy, prev_progress) = rtree_obj.projected_pts[prev_idx];
    let (next_xy, next_progress) = rtree_obj.projected_pts[prev_idx + 1];
    let normalized_progress =
        inverse_lerp(prev_progress..=next_progress, curr_progress).unwrap_or(0.0);
    let prev_pos = xy_to_pos(prev_xy);
    let next_pos = xy_to_pos(next_xy);
    Some(prev_pos.lerp(next_pos, normalized_progress))
}
