use ecow::eco_vec;
use egui::*;
use paiagram_core::route::{RouteInterval, RouteIntervals, StationRecord};
use paiagram_core::{Coord, NodeKey, Route, World, XyPos};

use crate::App;
use crate::tiles::map::select_content::find_node_within_range;

/// Highlight the node selection.
///
/// Returns a new route definition if the user wishes to make a new route out of selected nodes.\
// TODO: handle intermediate nodes??
pub(super) fn highlight_node_selection(
    ui: &mut Ui,
    selected_nodes: &[NodeKey],
    coord_to_pos: impl Fn(Coord) -> Pos2 + Copy,
    world: &World,
) -> Option<Route> {
    let mut create_route = false;
    // SAFETY: we use vec1
    let &last = selected_nodes.last().unwrap();
    for (idx, node_key) in selected_nodes.iter().enumerate() {
        let Some(node) = world.graph.nodes().get(node_key) else {
            continue;
        };
        let pos = coord_to_pos(node.pos);
        ui.painter().circle(
            pos,
            5.0,
            Color32::RED.gamma_multiply(0.5),
            Stroke::new(1.5, Color32::RED),
        );
        let resp = ui.interact(
            Rect::from_pos(pos).expand(10.0),
            ui.scope_id().with(node_key).with("coordinate interaction"),
            Sense::drag(),
        );
        let coord_string = world.graph.coord_type.display(node.pos);
        Popup::from_response(&resp)
            .kind(PopupKind::Menu)
            .layout(Layout::top_down_justified(Align::Min))
            .show(|ui| {
                ui.add(WidgetAtom::new((
                    RichText::new(node.name.as_str()).strong().atom_grow(true),
                    coord_string.atom_align(Align2::RIGHT_CENTER),
                )));
                let can_create_route = idx != 0 && (idx + 1 == selected_nodes.len());
                // TODO: move this to translations
                let tooltip_text = "\
                - You may create a route once you selected multiple nodes from the map.\n\
                - You can only create a route from the last node you selected.\n\
                - Other selected nodes will have an order.";
                if can_create_route {
                    create_route |= ui
                        .button("Create route from selected nodes")
                        .on_hover_text(tooltip_text)
                        .clicked();
                } else {
                    ui.button((
                        "Position in new route:".atom_align(Align2::LEFT_CENTER).atom_grow(true),
                        idx.to_string().atom_align(Align2::RIGHT_CENTER),
                    ))
                    .on_hover_text(tooltip_text);
                }
            });
    }
    create_route.then(|| Route {
        name: "New Route".into(),
        intervals: RouteIntervals(
            selected_nodes
                .iter()
                .map(|&key| RouteInterval {
                    station_record: StationRecord::Some(eco_vec![key]),
                    milestone: None,
                    canvas_length: None,
                    nodes: eco_vec![],
                })
                .collect(),
        ),
    })
}

/// Allows the user to try to connect a node with another node. Returns the key of the node  that
/// will be connected with the current selected node.
pub(super) fn try_connect_node(
    ui: &mut Ui,
    map_response: &Response,
    selected: NodeKey,
    coord_to_pos: impl Fn(Coord) -> Pos2 + Copy,
    pos_to_xy: impl Fn(Pos2) -> XyPos + Copy,
    xy_to_pos: impl Fn(XyPos) -> Pos2 + Copy,
    app: &App,
    smoothed_node_id: Id,
) -> Option<NodeKey> {
    let node = app.graph.nodes().get(&selected)?;
    let pointer_pos = ui.pointer_hover_pos()?;
    let aabb = Rect::from_pos(pointer_pos).expand(200.0);
    let found = find_node_within_range(
        &app.spatial().nodes,
        pos_to_xy(aabb.left_top()),
        pos_to_xy(aabb.right_bottom()),
        pointer_pos,
        xy_to_pos,
    );
    let mut requires_repaint = false;
    let dt = ui.input(|input| input.stable_dt).at_most(0.1);
    let new_pos = found.map_or(pointer_pos, |n| xy_to_pos(n.xy));
    let smoothed_pos = ui.data_mut(|data| {
        let smoothed: &mut Pos2 = data.get_temp_mut_or(smoothed_node_id, new_pos);
        let t = emath::exponential_smooth_factor(0.9, 0.05, dt);
        *smoothed = smoothed.lerp(new_pos, t);
        if smoothed.distance_sq(new_pos) > 0.1 * 0.1 {
            requires_repaint = true;
        }
        *smoothed
    });
    if requires_repaint {
        ui.request_repaint();
    }
    ui.painter()
        .line_segment([coord_to_pos(node.pos), smoothed_pos], Stroke::new(2.0, Color32::RED));
    ui.painter().circle(
        smoothed_pos,
        4.0,
        Color32::RED.gamma_multiply(0.5),
        Stroke::new(1.0, Color32::RED),
    );
    let connected_node = found?.node_key;
    map_response.clicked().then_some(connected_node)
}
