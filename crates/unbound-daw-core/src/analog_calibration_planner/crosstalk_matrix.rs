use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    CalibrationError, canonicalize_f64, db_to_linear, linear_to_db, round_deterministic,
    sanitize_clamped,
};

pub const MIN_ADJACENT_CROSSTALK_DB: f64 = -58.0;
pub const MAX_ADJACENT_CROSSTALK_DB: f64 = -36.0;
pub const DEFAULT_ADJACENT_CROSSTALK_DB: f64 = -48.0;
pub const MIN_SECONDARY_ATTENUATION_DB: f64 = 18.0;
pub const MAX_SECONDARY_ATTENUATION_DB: f64 = 48.0;
pub const DEFAULT_SECONDARY_ATTENUATION_DB: f64 = 20.0;
pub const STRICT_ROW_SUM_CEILING: f64 = 0.15;
pub const DEFAULT_MAX_ROW_SUM: f64 = 0.145;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ChannelPolarity {
    Mono,
    StereoLeft,
    StereoRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CrosstalkRelation {
    AdjacentSlot,
    SecondarySlot,
    StereoPair,
    SameGroupAdjacent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackSlotSpec {
    pub track_id: u32,
    pub slot_index: usize,
    pub group_bus_id: Option<u8>,
    pub polarity: ChannelPolarity,
    pub stereo_pair_id: Option<u32>,
}

impl TrackSlotSpec {
    pub fn mono(track_id: u32, slot_index: usize, group_bus_id: Option<u8>) -> Self {
        Self {
            track_id,
            slot_index,
            group_bus_id: group_bus_id.map(|g| g.min(7)),
            polarity: ChannelPolarity::Mono,
            stereo_pair_id: None,
        }
    }

    pub fn stereo_left(
        track_id: u32,
        slot_index: usize,
        group_bus_id: Option<u8>,
        stereo_pair_id: u32,
    ) -> Self {
        Self {
            track_id,
            slot_index,
            group_bus_id: group_bus_id.map(|g| g.min(7)),
            polarity: ChannelPolarity::StereoLeft,
            stereo_pair_id: Some(stereo_pair_id),
        }
    }

    pub fn stereo_right(
        track_id: u32,
        slot_index: usize,
        group_bus_id: Option<u8>,
        stereo_pair_id: u32,
    ) -> Self {
        Self {
            track_id,
            slot_index,
            group_bus_id: group_bus_id.map(|g| g.min(7)),
            polarity: ChannelPolarity::StereoRight,
            stereo_pair_id: Some(stereo_pair_id),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrosstalkConfig {
    pub enabled: bool,
    pub adjacent_crosstalk_db: f64,
    pub secondary_attenuation_db: f64,
    pub stereo_pair_bonus_db: f64,
    pub same_group_bonus_db: f64,
    pub max_row_sum: f64,
}

impl Default for CrosstalkConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            adjacent_crosstalk_db: DEFAULT_ADJACENT_CROSSTALK_DB,
            secondary_attenuation_db: DEFAULT_SECONDARY_ATTENUATION_DB,
            stereo_pair_bonus_db: 3.0,
            same_group_bonus_db: 1.5,
            max_row_sum: DEFAULT_MAX_ROW_SUM,
        }
    }
}

impl CrosstalkConfig {
    pub fn sanitized(&self) -> Self {
        Self {
            enabled: self.enabled,
            adjacent_crosstalk_db: sanitize_clamped(
                self.adjacent_crosstalk_db,
                MIN_ADJACENT_CROSSTALK_DB,
                MAX_ADJACENT_CROSSTALK_DB,
                DEFAULT_ADJACENT_CROSSTALK_DB,
            ),
            secondary_attenuation_db: sanitize_clamped(
                self.secondary_attenuation_db,
                MIN_SECONDARY_ATTENUATION_DB,
                MAX_SECONDARY_ATTENUATION_DB,
                DEFAULT_SECONDARY_ATTENUATION_DB,
            ),
            stereo_pair_bonus_db: sanitize_clamped(self.stereo_pair_bonus_db, 0.0, 6.0, 3.0),
            same_group_bonus_db: sanitize_clamped(self.same_group_bonus_db, 0.0, 3.0, 1.5),
            max_row_sum: sanitize_clamped(self.max_row_sum, 0.001, 0.149, DEFAULT_MAX_ROW_SUM),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrosstalkEdge {
    pub from_track_id: u32,
    pub to_track_id: u32,
    pub coupling_linear: f64,
    pub coupling_db: f64,
    pub relation: CrosstalkRelation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrosstalkMatrix {
    pub track_order: Vec<u32>,
    pub edges: BTreeMap<(u32, u32), CrosstalkEdge>,
    pub row_sums: BTreeMap<u32, f64>,
    pub max_row_sum: f64,
    pub max_edge_db: f64,
    pub energy_conserved: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrosstalkSummary {
    pub track_count: usize,
    pub edge_count: usize,
    pub max_row_sum: f64,
    pub max_edge_db: f64,
    pub energy_conserved: bool,
}

fn is_stereo_pair(a: &TrackSlotSpec, b: &TrackSlotSpec) -> bool {
    match (a.stereo_pair_id, b.stereo_pair_id, a.polarity, b.polarity) {
        (Some(pa), Some(pb), ChannelPolarity::StereoLeft, ChannelPolarity::StereoRight)
        | (Some(pa), Some(pb), ChannelPolarity::StereoRight, ChannelPolarity::StereoLeft) => {
            pa == pb && a.group_bus_id == b.group_bus_id
        }
        _ => false,
    }
}

fn same_group(a: &TrackSlotSpec, b: &TrackSlotSpec) -> bool {
    matches!((a.group_bus_id, b.group_bus_id), (Some(ga), Some(gb)) if ga == gb)
}

pub fn build_crosstalk_matrix(
    slots: &[TrackSlotSpec],
    config: &CrosstalkConfig,
) -> CrosstalkMatrix {
    let clean_cfg = config.sanitized();
    let mut dedup: BTreeMap<u32, TrackSlotSpec> = BTreeMap::new();
    for slot in slots {
        dedup.entry(slot.track_id).or_insert_with(|| TrackSlotSpec {
            track_id: slot.track_id,
            slot_index: slot.slot_index,
            group_bus_id: slot.group_bus_id.map(|g| g.min(7)),
            polarity: slot.polarity,
            stereo_pair_id: slot.stereo_pair_id,
        });
    }

    let mut ordered: Vec<TrackSlotSpec> = dedup.into_values().collect();
    ordered.sort_by_key(|s| (s.slot_index, s.track_id));
    let track_order: Vec<u32> = ordered.iter().map(|s| s.track_id).collect();

    let mut row_sums: BTreeMap<u32, f64> = BTreeMap::new();
    for &tid in &track_order {
        row_sums.insert(tid, 0.0);
    }

    if !clean_cfg.enabled || ordered.len() < 2 {
        return CrosstalkMatrix {
            track_order,
            edges: BTreeMap::new(),
            row_sums,
            max_row_sum: 0.0,
            max_edge_db: -160.0,
            energy_conserved: true,
        };
    }

    let mut pair_weights: BTreeMap<(u32, u32), (f64, CrosstalkRelation)> = BTreeMap::new();

    for i in 0..ordered.len() {
        for j in (i + 1)..ordered.len() {
            let a = &ordered[i];
            let b = &ordered[j];
            let slot_distance = j - i;
            let stereo = is_stereo_pair(a, b);
            let grouped = same_group(a, b);

            let maybe_coupling = if stereo {
                let db = (clean_cfg.adjacent_crosstalk_db + clean_cfg.stereo_pair_bonus_db)
                    .min(MAX_ADJACENT_CROSSTALK_DB);
                Some((db_to_linear(db), CrosstalkRelation::StereoPair))
            } else if slot_distance == 1 {
                let bonus = if grouped {
                    clean_cfg.same_group_bonus_db
                } else {
                    0.0
                };
                let db = (clean_cfg.adjacent_crosstalk_db + bonus).min(MAX_ADJACENT_CROSSTALK_DB);
                let rel = if grouped {
                    CrosstalkRelation::SameGroupAdjacent
                } else {
                    CrosstalkRelation::AdjacentSlot
                };
                Some((db_to_linear(db), rel))
            } else if slot_distance == 2 {
                let db = clean_cfg.adjacent_crosstalk_db - clean_cfg.secondary_attenuation_db;
                Some((db_to_linear(db), CrosstalkRelation::SecondarySlot))
            } else {
                None
            };

            if let Some((linear, relation)) = maybe_coupling {
                let key = if a.track_id < b.track_id {
                    (a.track_id, b.track_id)
                } else {
                    (b.track_id, a.track_id)
                };
                pair_weights.insert(key, (linear, relation));
            }
        }
    }

    let mut raw_row_sums: BTreeMap<u32, f64> = BTreeMap::new();
    for &tid in &track_order {
        raw_row_sums.insert(tid, 0.0);
    }
    for (&(u, v), &(w, _)) in &pair_weights {
        if let Some(s) = raw_row_sums.get_mut(&u) {
            *s += w;
        }
        if let Some(s) = raw_row_sums.get_mut(&v) {
            *s += w;
        }
    }

    let raw_max_row_sum = raw_row_sums.values().copied().fold(0.0_f64, f64::max);
    let cap = clean_cfg.max_row_sum.min(STRICT_ROW_SUM_CEILING - 0.001);
    let scale = if raw_max_row_sum > cap && raw_max_row_sum > 0.0 {
        cap / raw_max_row_sum
    } else {
        1.0
    };

    let mut edges: BTreeMap<(u32, u32), CrosstalkEdge> = BTreeMap::new();
    let mut final_row_sums: BTreeMap<u32, f64> = BTreeMap::new();
    for &tid in &track_order {
        final_row_sums.insert(tid, 0.0);
    }
    let mut max_edge_db = -160.0_f64;

    for (&(u, v), &(raw_w, relation)) in &pair_weights {
        let w = canonicalize_f64(raw_w * scale);
        if w <= 0.0 {
            continue;
        }
        let db = round_deterministic(linear_to_db(w), 1_000_000.0);
        if db > max_edge_db {
            max_edge_db = db;
        }
        edges.insert(
            (u, v),
            CrosstalkEdge {
                from_track_id: u,
                to_track_id: v,
                coupling_linear: w,
                coupling_db: db,
                relation,
            },
        );
        edges.insert(
            (v, u),
            CrosstalkEdge {
                from_track_id: v,
                to_track_id: u,
                coupling_linear: w,
                coupling_db: db,
                relation,
            },
        );
        if let Some(s) = final_row_sums.get_mut(&u) {
            *s += w;
        }
        if let Some(s) = final_row_sums.get_mut(&v) {
            *s += w;
        }
    }

    for sum in final_row_sums.values_mut() {
        *sum = canonicalize_f64(*sum);
    }
    let max_row_sum = final_row_sums.values().copied().fold(0.0_f64, f64::max);

    CrosstalkMatrix {
        track_order,
        edges,
        row_sums: final_row_sums,
        max_row_sum,
        max_edge_db,
        energy_conserved: max_row_sum < STRICT_ROW_SUM_CEILING,
    }
}

pub fn validate_crosstalk_matrix(matrix: &CrosstalkMatrix) -> Result<(), CalibrationError> {
    let mut computed_rows: BTreeMap<u32, f64> = BTreeMap::new();
    for &tid in &matrix.track_order {
        computed_rows.insert(tid, 0.0);
    }

    for (&(u, v), edge) in &matrix.edges {
        if u == v || edge.from_track_id != u || edge.to_track_id != v {
            return Err(CalibrationError::CrosstalkInvariantViolation(format!(
                "invalid edge endpoints ({u}, {v})"
            )));
        }
        if !edge.coupling_linear.is_finite() || edge.coupling_linear < 0.0 {
            return Err(CalibrationError::CrosstalkInvariantViolation(format!(
                "non-finite or negative coupling on edge ({u}, {v})"
            )));
        }
        let Some(mirror) = matrix.edges.get(&(v, u)) else {
            return Err(CalibrationError::CrosstalkInvariantViolation(format!(
                "missing symmetric edge ({v}, {u})"
            )));
        };
        if (edge.coupling_linear - mirror.coupling_linear).abs() > 1e-12 {
            return Err(CalibrationError::CrosstalkInvariantViolation(format!(
                "asymmetric coupling between ({u}, {v}) and ({v}, {u})"
            )));
        }
        *computed_rows.entry(u).or_insert(0.0) += edge.coupling_linear;
    }

    for (tid, sum) in computed_rows {
        if !sum.is_finite() || sum < 0.0 || sum >= STRICT_ROW_SUM_CEILING {
            return Err(CalibrationError::CrosstalkInvariantViolation(format!(
                "row sum {sum} for track {tid} violates < {STRICT_ROW_SUM_CEILING}"
            )));
        }
    }

    Ok(())
}

pub fn summarize_crosstalk_matrix(matrix: &CrosstalkMatrix) -> CrosstalkSummary {
    CrosstalkSummary {
        track_count: matrix.track_order.len(),
        edge_count: matrix.edges.len(),
        max_row_sum: matrix.max_row_sum,
        max_edge_db: matrix.max_edge_db,
        energy_conserved: matrix.energy_conserved,
    }
}
