use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::tape_formula::{TapeFormula, TapeSpeedIps};
use super::{
    MAX_UNIT_AMOUNT, MIN_UNIT_AMOUNT, TapeConsoleModelError, TapeConsoleStudioState,
    normalize_signed_zero, sanitize_f32_clamped, validate_f32_range,
};

pub const GROUP_LINK_SLOT_COUNT: usize = 8;
pub const MIN_GROUP_DRIVE_TRIM_DB: f32 = -12.0;
pub const MAX_GROUP_DRIVE_TRIM_DB: f32 = 12.0;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum ConsoleTopology {
    #[default]
    BritishVca,
    AmericanDiscrete,
    TubeBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConsoleTopologyProfile {
    pub even_harmonic_ratio: f32,
    pub odd_harmonic_ratio: f32,
    pub transformer_saturation: f32,
    pub default_crosstalk_db: f32,
    pub low_end_contour_db: f32,
    pub high_shelf_silk_hz: f32,
}

impl ConsoleTopology {
    pub const ALL: [Self; 3] = [Self::BritishVca, Self::AmericanDiscrete, Self::TubeBus];

    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::BritishVca => 0,
            Self::AmericanDiscrete => 1,
            Self::TubeBus => 2,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::BritishVca => "英式 VCA 控台",
            Self::AmericanDiscrete => "美式离散 A 类",
            Self::TubeBus => "电子管母线",
        }
    }

    #[must_use]
    pub const fn profile(self) -> ConsoleTopologyProfile {
        match self {
            Self::BritishVca => ConsoleTopologyProfile {
                even_harmonic_ratio: 0.28,
                odd_harmonic_ratio: 0.72,
                transformer_saturation: 0.35,
                default_crosstalk_db: -54.0,
                low_end_contour_db: -0.6,
                high_shelf_silk_hz: 16500.0,
            },
            Self::AmericanDiscrete => ConsoleTopologyProfile {
                even_harmonic_ratio: 0.64,
                odd_harmonic_ratio: 0.36,
                transformer_saturation: 0.58,
                default_crosstalk_db: -46.0,
                low_end_contour_db: 1.1,
                high_shelf_silk_hz: 14800.0,
            },
            Self::TubeBus => ConsoleTopologyProfile {
                even_harmonic_ratio: 0.82,
                odd_harmonic_ratio: 0.18,
                transformer_saturation: 0.76,
                default_crosstalk_db: -40.0,
                low_end_contour_db: 0.8,
                high_shelf_silk_hz: 12800.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct GroupLinkSlot(usize);

impl GroupLinkSlot {
    pub const ALL: [Self; GROUP_LINK_SLOT_COUNT] = [
        Self(0),
        Self(1),
        Self(2),
        Self(3),
        Self(4),
        Self(5),
        Self(6),
        Self(7),
    ];

    pub const fn new(index: usize) -> Result<Self, TapeConsoleModelError> {
        if index >= GROUP_LINK_SLOT_COUNT {
            return Err(TapeConsoleModelError::InvalidGroupSlot {
                index,
                max_slots: GROUP_LINK_SLOT_COUNT,
            });
        }
        Ok(Self(index))
    }

    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupLinkConfig {
    pub enabled: bool,
    pub label_zh: String,
    pub linked_tape_formula: Option<TapeFormula>,
    pub linked_speed: Option<TapeSpeedIps>,
    pub linked_topology: Option<ConsoleTopology>,
    pub drive_trim_db: f32,
    pub crosstalk_amount: f32,
    pub noise_enabled: bool,
    pub member_tracks: BTreeSet<u32>,
}

impl Default for GroupLinkConfig {
    fn default() -> Self {
        Self::default_for_slot(0)
    }
}

impl GroupLinkConfig {
    #[must_use]
    pub fn default_for_slot(slot_idx: usize) -> Self {
        let number = slot_idx.saturating_add(1);
        Self {
            enabled: false,
            label_zh: format!("编组 {number}"),
            linked_tape_formula: None,
            linked_speed: None,
            linked_topology: None,
            drive_trim_db: 0.0,
            crosstalk_amount: 0.25,
            noise_enabled: false,
            member_tracks: BTreeSet::new(),
        }
    }

    pub fn add_member(&mut self, track_id: u32) -> bool {
        self.member_tracks.insert(track_id)
    }

    pub fn remove_member(&mut self, track_id: u32) -> bool {
        self.member_tracks.remove(&track_id)
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut next = self.clone();
        next.sanitize_in_place();
        next
    }

    pub fn sanitize_in_place(&mut self) {
        self.drive_trim_db = sanitize_f32_clamped(
            self.drive_trim_db,
            MIN_GROUP_DRIVE_TRIM_DB,
            MAX_GROUP_DRIVE_TRIM_DB,
            0.0,
        );
        self.crosstalk_amount = sanitize_f32_clamped(
            self.crosstalk_amount,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
            0.25,
        );
    }

    pub fn validate(&self) -> Result<(), TapeConsoleModelError> {
        validate_f32_range(
            "group.drive_trim_db",
            self.drive_trim_db,
            MIN_GROUP_DRIVE_TRIM_DB,
            MAX_GROUP_DRIVE_TRIM_DB,
        )?;
        validate_f32_range(
            "group.crosstalk_amount",
            self.crosstalk_amount,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackTapeConsoleOverride {
    pub tape_formula: TapeFormula,
    pub tape_speed: TapeSpeedIps,
    pub console_topology: ConsoleTopology,
    pub drive_trim_db: f32,
    pub crosstalk_amount: f32,
    pub noise_enabled: bool,
}

impl TrackTapeConsoleOverride {
    #[must_use]
    pub fn from_state_defaults(state: &TapeConsoleStudioState) -> Self {
        Self {
            tape_formula: state.tape_formula,
            tape_speed: state.tape_speed,
            console_topology: state.console_topology,
            drive_trim_db: 0.0,
            crosstalk_amount: state.crosstalk_amount,
            noise_enabled: state.noise_enabled,
        }
    }

    pub fn sanitize_in_place(&mut self) {
        self.drive_trim_db = sanitize_f32_clamped(
            self.drive_trim_db,
            MIN_GROUP_DRIVE_TRIM_DB,
            MAX_GROUP_DRIVE_TRIM_DB,
            0.0,
        );
        self.crosstalk_amount = sanitize_f32_clamped(
            self.crosstalk_amount,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
            0.25,
        );
    }

    pub fn validate(&self) -> Result<(), TapeConsoleModelError> {
        validate_f32_range(
            "track_override.drive_trim_db",
            self.drive_trim_db,
            MIN_GROUP_DRIVE_TRIM_DB,
            MAX_GROUP_DRIVE_TRIM_DB,
        )?;
        validate_f32_range(
            "track_override.crosstalk_amount",
            self.crosstalk_amount,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupLinkDelta {
    pub drive_trim_delta_db: f32,
    pub crosstalk_delta: f32,
    pub linked_tape_formula: Option<TapeFormula>,
    pub linked_speed: Option<TapeSpeedIps>,
    pub linked_topology: Option<ConsoleTopology>,
    pub noise_enabled: Option<bool>,
}

fn finite_delta_or_zero(value: f32) -> f32 {
    if value.is_finite() {
        normalize_signed_zero(value)
    } else {
        0.0
    }
}

pub fn assign_track_to_group(
    state: &mut TapeConsoleStudioState,
    group_idx: usize,
    track_id: u32,
) -> Result<bool, TapeConsoleModelError> {
    let slot = GroupLinkSlot::new(group_idx)?;
    for (idx, group) in state.groups.iter_mut().enumerate() {
        if idx != slot.index() {
            group.remove_member(track_id);
        }
    }
    Ok(state.groups[slot.index()].add_member(track_id))
}

pub fn remove_track_from_group(
    state: &mut TapeConsoleStudioState,
    group_idx: usize,
    track_id: u32,
) -> Result<bool, TapeConsoleModelError> {
    let slot = GroupLinkSlot::new(group_idx)?;
    Ok(state.groups[slot.index()].remove_member(track_id))
}

pub fn propagate_group_delta(
    state: &mut TapeConsoleStudioState,
    group_idx: usize,
    delta: &GroupLinkDelta,
) -> Result<usize, TapeConsoleModelError> {
    let slot = GroupLinkSlot::new(group_idx)?;
    let idx = slot.index();
    if !state.groups[idx].enabled {
        return Ok(0);
    }

    let drive_delta = finite_delta_or_zero(delta.drive_trim_delta_db);
    let crosstalk_delta = finite_delta_or_zero(delta.crosstalk_delta);

    let defaults = TrackTapeConsoleOverride {
        tape_formula: state.tape_formula,
        tape_speed: state.tape_speed,
        console_topology: state.console_topology,
        drive_trim_db: 0.0,
        crosstalk_amount: state.crosstalk_amount,
        noise_enabled: state.noise_enabled,
    };

    let group = &mut state.groups[idx];
    group.drive_trim_db = sanitize_f32_clamped(
        group.drive_trim_db + drive_delta,
        MIN_GROUP_DRIVE_TRIM_DB,
        MAX_GROUP_DRIVE_TRIM_DB,
        0.0,
    );
    group.crosstalk_amount = sanitize_f32_clamped(
        group.crosstalk_amount + crosstalk_delta,
        MIN_UNIT_AMOUNT,
        MAX_UNIT_AMOUNT,
        0.25,
    );
    if let Some(formula) = delta.linked_tape_formula {
        group.linked_tape_formula = Some(formula);
    }
    if let Some(speed) = delta.linked_speed {
        group.linked_speed = Some(speed);
    }
    if let Some(topology) = delta.linked_topology {
        group.linked_topology = Some(topology);
    }
    if let Some(noise_enabled) = delta.noise_enabled {
        group.noise_enabled = noise_enabled;
    }

    let members: Vec<u32> = group.member_tracks.iter().copied().collect();
    let updated_formula = delta.linked_tape_formula;
    let updated_speed = delta.linked_speed;
    let updated_topology = delta.linked_topology;
    let updated_noise = delta.noise_enabled;

    for track_id in &members {
        let entry = state
            .track_overrides
            .entry(*track_id)
            .or_insert_with(|| defaults.clone());
        entry.drive_trim_db = sanitize_f32_clamped(
            entry.drive_trim_db + drive_delta,
            MIN_GROUP_DRIVE_TRIM_DB,
            MAX_GROUP_DRIVE_TRIM_DB,
            0.0,
        );
        entry.crosstalk_amount = sanitize_f32_clamped(
            entry.crosstalk_amount + crosstalk_delta,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
            0.25,
        );
        if let Some(formula) = updated_formula {
            entry.tape_formula = formula;
        }
        if let Some(speed) = updated_speed {
            entry.tape_speed = speed;
        }
        if let Some(topology) = updated_topology {
            entry.console_topology = topology;
        }
        if let Some(noise_enabled) = updated_noise {
            entry.noise_enabled = noise_enabled;
        }
    }

    Ok(members.len())
}
