// SPDX-License-Identifier: MPL-2.0
use smallvec::SmallVec;
use thin_vec::thin_vec;

use crate::graph::Graph;
use crate::route::{MareyCoord, MareyLines};
use crate::trip::{EstimateEntry, TEstimate, TripSchedule};
use crate::{NodeKey, NodeKeyHashMap};

struct TripAllEdges<'a> {
    /// Active edges that may be expanded.
    active: MareyLines,
    /// Finalized edges that are either invalidated because of an invalid estimate or finalized
    /// because it's impossible to extend the edge any more
    finalized: &'a mut MareyLines,
}

pub(super) fn make_trip_segments<'a>(
    curr_bucket: &'a mut MareyLines,
    schedule: &TripSchedule,
    graph: &Graph,
    node_lookup: &NodeKeyHashMap<SmallVec<MareyCoord, 1>>,
) {
    curr_bucket.clear();
    schedule.estimates(graph, |est| {
        let mut final_state = est.iter().fold(
            TripAllEdges { active: MareyLines::new(), finalized: curr_bucket },
            |all_edges, elem| {
                _make_trip_segments(all_edges, elem, |key| {
                    node_lookup.get(&key).map_or_default(SmallVec::as_ref)
                })
            },
        );
        final_state.finalized.extend(final_state.active.drain(..));
        final_state.finalized.retain(|v| v.len() >= 2);
        final_state.finalized.shrink_to_fit();
    });
}

/// Prepare the segments for a trip on a marey chart
fn _make_trip_segments<'a>(
    mut all_edges: TripAllEdges<'a>,
    (estimate, entry): &(Option<TEstimate>, EstimateEntry),
    mut node_lookup: impl FnMut(NodeKey) -> &'a [MareyCoord],
) -> TripAllEdges<'a> {
    let &Some(estimate) = estimate else {
        // invalid estimate invalidates the working set
        all_edges.finalized.extend(all_edges.active.drain(..));
        return all_edges;
    };

    let curr_coords = node_lookup(entry.node_key());
    let mut new_active = SmallVec::new();

    for &curr_coord in curr_coords {
        if let Some(pos) = all_edges.active.iter().position(|edge| {
            // SAFETY: edge contains at least 1 element
            // as it is from the later new_active.push(vec![..]);
            let (_, _, prev_coord) = edge.last().unwrap();
            prev_coord.station().abs_diff(curr_coord.station()) <= 1
        }) {
            let mut edge = all_edges.active.swap_remove(pos);
            edge.push((estimate, *entry, curr_coord));
            new_active.push(edge);
        } else {
            new_active.push(thin_vec![(estimate, *entry, curr_coord)]);
        }
    }

    all_edges.finalized.extend(all_edges.active.drain(..));
    all_edges.active = new_active;
    all_edges
}
