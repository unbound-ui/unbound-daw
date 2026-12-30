use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::release_stress_harness::error::ReleaseCertError;
use crate::release_stress_harness::sla::StressScenarioProfile;
use crate::release_stress_harness::{
    CERT_ACTIVE_STUDIO_COUNT, CERT_MIN_AUTOMATION_POINTS, CERT_TARGET_TRACK_COUNT,
    RELEASE_CERT_SCHEMA_V1,
};

pub const CERT_DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const CERT_TICKS_PER_BAR: u64 = 3840;

const CANONICAL_TWELVE_STUDIOS: [&str; CERT_ACTIVE_STUDIO_COUNT] = [
    "spatial_reverb_studio",
    "modular_studio",
    "tape_console_studio",
    "polyrhythm_studio",
    "granular_morph_studio",
    "spectral_dynamics_studio",
    "physical_model_studio",
    "modfx_studio",
    "fm_additive_studio",
    "vocal_pitch_harmony_studio",
    "drum_trigger_studio",
    "dj_stem_studio",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StressAutomationCurveKind {
    Step,
    Linear,
    Exponential,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StressTrackSpec {
    pub track_index: u16,
    pub name: String,
    pub bus_group: u8,
    pub gain_db_milli: i32,
    pub pan_milli: i16,
    pub muted: bool,
    pub solo: bool,
    pub frozen: bool,
    pub clip_count: u16,
    pub fx_slot_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StressAutomationPointSpec {
    pub tick: u64,
    pub value_milli: i32,
    pub curve_kind: StressAutomationCurveKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StressAutomationLaneSpec {
    pub lane_index: u16,
    pub track_index: u16,
    pub parameter_name: String,
    pub points: Vec<StressAutomationPointSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StressStudioActivation {
    pub studio_id: String,
    pub docked_pane: u8,
    pub active: bool,
    pub assigned_track_start: u16,
    pub assigned_track_count: u16,
    pub parameter_snapshot_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StressProjectFixture {
    pub schema_version: u32,
    pub profile: StressScenarioProfile,
    pub seed: u64,
    pub project_name: String,
    pub sample_rate_hz: u32,
    pub duration_bars: u32,
    pub bpm_milli: u32,
    pub tracks: Vec<StressTrackSpec>,
    pub automation_lanes: Vec<StressAutomationLaneSpec>,
    pub active_studios: Vec<StressStudioActivation>,
    pub undo_redo_operations: u32,
    pub studio_switch_sequence: Vec<String>,
    pub total_automation_points: u32,
    pub deterministic_digest_u64: u64,
}

#[derive(Serialize)]
struct FixtureDigestPayload<'a> {
    schema_version: u32,
    profile: StressScenarioProfile,
    seed: u64,
    project_name: &'a str,
    sample_rate_hz: u32,
    duration_bars: u32,
    bpm_milli: u32,
    tracks: &'a [StressTrackSpec],
    automation_lanes: &'a [StressAutomationLaneSpec],
    active_studios: &'a [StressStudioActivation],
    undo_redo_operations: u32,
    studio_switch_sequence: &'a [String],
    total_automation_points: u32,
}

impl StressProjectFixture {
    pub fn compute_digest(&self) -> Result<u64, ReleaseCertError> {
        let payload = FixtureDigestPayload {
            schema_version: self.schema_version,
            profile: self.profile,
            seed: self.seed,
            project_name: &self.project_name,
            sample_rate_hz: self.sample_rate_hz,
            duration_bars: self.duration_bars,
            bpm_milli: self.bpm_milli,
            tracks: &self.tracks,
            automation_lanes: &self.automation_lanes,
            active_studios: &self.active_studios,
            undo_redo_operations: self.undo_redo_operations,
            studio_switch_sequence: &self.studio_switch_sequence,
            total_automation_points: self.total_automation_points,
        };
        let bytes = serde_json::to_vec(&payload)
            .map_err(|err| ReleaseCertError::Serialization(err.to_string()))?;
        Ok(fnv1a_64(&bytes))
    }

    pub fn verify_digest(&self) -> Result<bool, ReleaseCertError> {
        let computed = self.compute_digest()?;
        Ok(computed == self.deterministic_digest_u64)
    }

    pub fn to_canonical_json_bytes(&self) -> Result<Vec<u8>, ReleaseCertError> {
        serde_json::to_vec(self).map_err(|err| ReleaseCertError::Serialization(err.to_string()))
    }
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_range_u64(&mut self, upper_exclusive: u64) -> u64 {
        if upper_exclusive <= 1 {
            return 0;
        }
        self.next_u64() % upper_exclusive
    }
}

struct ScenarioShape {
    points_per_lane: usize,
    duration_bars: u32,
    bpm_milli: u32,
    undo_redo_operations: u32,
    studio_switch_steps: usize,
}

const fn shape_for_profile(profile: StressScenarioProfile) -> ScenarioShape {
    match profile {
        StressScenarioProfile::Commercial128TrackFullStudio => ScenarioShape {
            points_per_lane: 64,
            duration_bars: 64,
            bpm_milli: 120_000,
            undo_redo_operations: 128,
            studio_switch_steps: 12,
        },
        StressScenarioProfile::DenseAutomationStorm => ScenarioShape {
            points_per_lane: 128,
            duration_bars: 64,
            bpm_milli: 128_000,
            undo_redo_operations: 64,
            studio_switch_steps: 12,
        },
        StressScenarioProfile::RapidUndoRedoThrash => ScenarioShape {
            points_per_lane: 64,
            duration_bars: 32,
            bpm_milli: 120_000,
            undo_redo_operations: 1024,
            studio_switch_steps: 24,
        },
        StressScenarioProfile::MultiStudioSwitchTorture => ScenarioShape {
            points_per_lane: 64,
            duration_bars: 64,
            bpm_milli: 124_000,
            undo_redo_operations: 256,
            studio_switch_steps: 96,
        },
        StressScenarioProfile::LongForm60MinMixdown => ScenarioShape {
            points_per_lane: 96,
            duration_bars: 1800,
            bpm_milli: 120_000,
            undo_redo_operations: 128,
            studio_switch_steps: 12,
        },
    }
}

const fn curve_kind_from_u64(raw: u64) -> StressAutomationCurveKind {
    match raw % 3 {
        0 => StressAutomationCurveKind::Step,
        1 => StressAutomationCurveKind::Linear,
        _ => StressAutomationCurveKind::Exponential,
    }
}

const fn parameter_name_for_lane(lane_index: usize) -> &'static str {
    match lane_index % 4 {
        0 => "track_gain_db",
        1 => "track_pan",
        2 => "filter_cutoff_hz",
        _ => "send_reverb_level",
    }
}

pub fn generate_deterministic_stress_fixture(
    profile: StressScenarioProfile,
    seed: u64,
) -> Result<StressProjectFixture, ReleaseCertError> {
    let shape = shape_for_profile(profile);
    let combined_seed = seed
        ^ profile
            .discriminant_u64()
            .wrapping_mul(0xD1B5_4A32_D192_ED03);
    let mut rng = SplitMix64::new(combined_seed);

    let mut tracks = Vec::with_capacity(CERT_TARGET_TRACK_COUNT);
    for idx in 0..CERT_TARGET_TRACK_COUNT {
        let track_index =
            u16::try_from(idx).map_err(|_| ReleaseCertError::InvalidFixtureInvariant {
                reason: "轨道索引超出 u16 范围".to_owned(),
            })?;
        let bus_group = u8::try_from(idx % 8).unwrap_or(0);
        let gain_offset = i32::try_from(rng.next_range_u64(18_001)).unwrap_or(0);
        let gain_db_milli = -15_000 + gain_offset;
        let pan_offset = i16::try_from(rng.next_range_u64(2001)).unwrap_or(0);
        let pan_milli = -1000 + pan_offset;
        let clip_count = u16::try_from(4 + rng.next_range_u64(13)).unwrap_or(4);
        let fx_slot_count = u8::try_from(2 + rng.next_range_u64(5)).unwrap_or(2);
        let frozen = idx >= 96 && (rng.next_u64() & 1) == 0;

        tracks.push(StressTrackSpec {
            track_index,
            name: format!("轨道 {:03}", idx + 1),
            bus_group,
            gain_db_milli,
            pan_milli,
            muted: false,
            solo: false,
            frozen,
            clip_count,
            fx_slot_count,
        });
    }

    let total_ticks = u64::from(shape.duration_bars).saturating_mul(CERT_TICKS_PER_BAR);
    let step_ticks = (total_ticks / u64::try_from(shape.points_per_lane).unwrap_or(1)).max(1);

    let mut automation_lanes = Vec::with_capacity(CERT_TARGET_TRACK_COUNT);
    let mut total_automation_points: u32 = 0;

    for idx in 0..CERT_TARGET_TRACK_COUNT {
        let lane_index =
            u16::try_from(idx).map_err(|_| ReleaseCertError::InvalidFixtureInvariant {
                reason: "自动化通道索引超出 u16 范围".to_owned(),
            })?;
        let mut points = Vec::with_capacity(shape.points_per_lane);
        let mut cursor_tick: u64 = 0;
        for pt in 0..shape.points_per_lane {
            let jitter_bound = (step_ticks / 4).max(1);
            let jitter = rng.next_range_u64(jitter_bound);
            let target_tick = if pt == 0 {
                0
            } else {
                let nominal = u64::try_from(pt)
                    .unwrap_or(0)
                    .saturating_mul(step_ticks)
                    .saturating_add(jitter);
                nominal.max(cursor_tick.saturating_add(1))
            };
            cursor_tick = target_tick;
            let value_milli = i32::try_from(rng.next_range_u64(1001)).unwrap_or(0);
            let curve_kind = curve_kind_from_u64(rng.next_u64());
            points.push(StressAutomationPointSpec {
                tick: target_tick,
                value_milli,
                curve_kind,
            });
        }
        let lane_points_u32 =
            u32::try_from(points.len()).map_err(|_| ReleaseCertError::InvalidFixtureInvariant {
                reason: "自动化关键点数量超出 u32 范围".to_owned(),
            })?;
        total_automation_points = total_automation_points.saturating_add(lane_points_u32);
        automation_lanes.push(StressAutomationLaneSpec {
            lane_index,
            track_index: lane_index,
            parameter_name: parameter_name_for_lane(idx).to_owned(),
            points,
        });
    }

    let mut active_studios = Vec::with_capacity(CERT_ACTIVE_STUDIO_COUNT);
    let base_tracks_per_studio = CERT_TARGET_TRACK_COUNT / CERT_ACTIVE_STUDIO_COUNT;
    let remainder_tracks = CERT_TARGET_TRACK_COUNT % CERT_ACTIVE_STUDIO_COUNT;
    let mut track_cursor: usize = 0;

    for (studio_idx, studio_id) in CANONICAL_TWELVE_STUDIOS.iter().enumerate() {
        let count = base_tracks_per_studio + usize::from(studio_idx < remainder_tracks);
        let assigned_track_start = u16::try_from(track_cursor).unwrap_or(0);
        let assigned_track_count = u16::try_from(count).unwrap_or(0);
        track_cursor = track_cursor.saturating_add(count);
        let docked_pane = u8::try_from(studio_idx % 4).unwrap_or(0);
        active_studios.push(StressStudioActivation {
            studio_id: (*studio_id).to_owned(),
            docked_pane,
            active: true,
            assigned_track_start,
            assigned_track_count,
            parameter_snapshot_hash: rng.next_u64(),
        });
    }

    let mut studio_switch_sequence = Vec::with_capacity(shape.studio_switch_steps);
    for step in 0..shape.studio_switch_steps {
        let studio_idx = if step < CERT_ACTIVE_STUDIO_COUNT {
            step
        } else {
            usize::try_from(
                rng.next_range_u64(u64::try_from(CERT_ACTIVE_STUDIO_COUNT).unwrap_or(1)),
            )
            .unwrap_or(0)
        };
        studio_switch_sequence.push(CANONICAL_TWELVE_STUDIOS[studio_idx].to_owned());
    }

    if tracks.len() != CERT_TARGET_TRACK_COUNT {
        return Err(ReleaseCertError::InvalidFixtureInvariant {
            reason: format!("轨道数不符合 128 轨基准: 实际 {}", tracks.len()),
        });
    }
    if usize::try_from(total_automation_points).unwrap_or(0) < CERT_MIN_AUTOMATION_POINTS {
        return Err(ReleaseCertError::InvalidFixtureInvariant {
            reason: format!(
                "自动化关键点总数不足 {CERT_MIN_AUTOMATION_POINTS}: 实际 {total_automation_points}"
            ),
        });
    }
    if active_studios.len() != CERT_ACTIVE_STUDIO_COUNT {
        return Err(ReleaseCertError::InvalidFixtureInvariant {
            reason: format!(
                "激活工作台数量不符合 {CERT_ACTIVE_STUDIO_COUNT} 组基准: 实际 {}",
                active_studios.len()
            ),
        });
    }

    let mut fixture = StressProjectFixture {
        schema_version: RELEASE_CERT_SCHEMA_V1,
        profile,
        seed,
        project_name: format!("{} [种子 {seed:#018x}]", profile.display_name_zh()),
        sample_rate_hz: CERT_DEFAULT_SAMPLE_RATE_HZ,
        duration_bars: shape.duration_bars,
        bpm_milli: shape.bpm_milli,
        tracks,
        automation_lanes,
        active_studios,
        undo_redo_operations: shape.undo_redo_operations,
        studio_switch_sequence,
        total_automation_points,
        deterministic_digest_u64: 0,
    };
    fixture.deterministic_digest_u64 = fixture.compute_digest()?;
    Ok(fixture)
}
