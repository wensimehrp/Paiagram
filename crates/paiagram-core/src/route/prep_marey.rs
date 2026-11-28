use smallvec::SmallVec;

use crate::graph::Graph;
use crate::route::TripBucket;
use crate::trip::{EstimateEntry, TEstimate, TripSchedule};
use crate::{NodeKey, NodeKeyHashMap};

struct TripAllEdges<'a> {
    /// Active edges that may be expanded.
    active: TripBucket,
    /// Finalized edges that are either invalidated because of an invalid estimate or finalized
    /// because it's impossible to extend the edge any more
    finalized: &'a mut TripBucket,
}

pub(super) fn make_trip_segments<'a>(
    curr_bucket: &'a mut TripBucket,
    schedule: &TripSchedule,
    graph: &Graph,
    node_lookup: &NodeKeyHashMap<SmallVec<[(u32, f32); 1]>>,
) {
    curr_bucket.clear();
    schedule.estimates(graph, |est| {
        let mut final_state = est.iter().fold(
            TripAllEdges { active: TripBucket::new(), finalized: curr_bucket },
            |all_edges, elem| {
                _make_trip_segments(all_edges, elem, |key| {
                    node_lookup.get(&key).map_or_default(SmallVec::as_slice)
                })
            },
        );
        final_state.finalized.extend(final_state.active.drain(..));
    });
}

/// Prepare the segments for a trip on a marey chart
fn _make_trip_segments<'a>(
    mut all_edges: TripAllEdges<'a>,
    (estimate, entry): &(Option<TEstimate>, EstimateEntry),
    mut node_lookup: impl FnMut(NodeKey) -> &'a [(u32, f32)],
) -> TripAllEdges<'a> {
    let &Some(estimate) = estimate else {
        // invalid estimate invalidates the working set
        all_edges.finalized.extend(all_edges.active.drain(..));
        return all_edges;
    };

    let curr_idxs = node_lookup(entry.node_key());
    let mut new_active = SmallVec::new();

    for &(curr_idx, curr_progress) in curr_idxs {
        if let Some(pos) = all_edges.active.iter().position(|edge| {
            let (_estimate, _node, station_idx, _progress) = edge.last().unwrap();
            station_idx.abs_diff(curr_idx) <= 1
        }) {
            let mut edge = all_edges.active.swap_remove(pos);
            edge.push((estimate, *entry, curr_idx, curr_progress));
            new_active.push(edge);
        } else {
            new_active.push(vec![(estimate, *entry, curr_idx, curr_progress)]);
        }
    }

    all_edges.finalized.extend(all_edges.active.drain(..));
    all_edges.active = new_active;
    all_edges
}
