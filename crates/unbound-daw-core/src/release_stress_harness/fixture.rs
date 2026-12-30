use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::release_stress_harness::error::ReleaseCertError;
use crate::release_stress_harness::sla::{
    CERT_ACTIVE_STUDIOS_COUNT, CERT_TARGET_TRACK_COUNT, RELEASE_CERT_SCHEMA_V1,
    StressScenarioProfile,
};

pub const MAX_STRESS_TRACK_COUNT: usize = 512;

const STUDIO_CATALOG_12: [(&str, &str, u16); CERT_ACTIVE_STUDIOS_COUNT] = [
    ("arrangement_timeline", "编曲时间线工作台", 180),
    ("mixer_console_128", "128 轨调音台工作台", 220),
    ("piano_roll_midi", "钢琴卷帘 MIDI 工作台", 160),
    ("automation_lanes", "多轨自动化曲线工作台", 150),
    ("spectral_dynamics", "频谱动态处理工作台", 140),
    ("convolution_reverb", "卷积混响空间工作台", 130),
    ("sampler_instrument", "多采样乐器制作工作台", 170),
    ("vocal_pitch_harmony", "人声音高和声工作台", 145),
    ("mastering_loudness", "母带响度计量工作台", 135),
    ("session_clip_launcher", "现场片段触发工作台", 155),
    ("control_room_monitor", "控制室监听路由工作台", 110),
    ("release_cert_telemetry", "商业发布压测认证工作台", 165),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StressTrackRole {
    Drums,
    Bass,
    Synth,
    Vocal,
    Guitar,
    Strings,
    Brass,
    FxBus,
}

impl StressTrackRole {
    const ALL: [Self; 8] = [
        Self::Drums,
        Self::Bass,
        Self::Synth,
        Self::Vocal,
        Self::Guitar,
        Self::Strings,
        Self::Brass,
        Self::FxBus,
    ];

    const fn prefix(self) -> &'static str {
        match self {
            Self::Drums => "DRM",
            Self::Bass => "BAS",
            Self::Synth => "SYN",
            Self::Vocal => "VOX",
            Self::Guitar => "GTR",
            Self::Strings => "STR",
            Self::Brass => "BRS",
            Self::FxBus => "FXB",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StressAutomationPoint {
    pub tick: u64,
    pub value_norm: f32,
    pub curve_tension: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StressAutomationLane {
    pub lane_index: u8,
    pub parameter_key: String,
    pub points: Vec<StressAutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StressTrackSpec {
    pub track_index: u16,
    pub name: String,
    pub role: StressTrackRole,
    pub bus_group_index: u8,
    pub gain_db: f32,
    pub pan: f32,
    pub plugin_slot_count: u8,
    pub clip_count: u16,
    pub automation_lanes: Vec<StressAutomationLane>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioActivationRecord {
    pub slot_index: u16,
    pub studio_id: String,
    pub display_name_zh: String,
    pub is_active: bool,
    pub estimated_primitives: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StressProjectFixture {
    pub schema_version: u32,
    pub profile: StressScenarioProfile,
    pub seed: u64,
    pub sample_rate_hz: u32,
    pub duration_seconds: u32,
    pub undo_redo_script_len: u32,
    pub tracks: Vec<StressTrackSpec>,
    pub active_studios: Vec<StudioActivationRecord>,
    pub studio_switch_sequence: Vec<u16>,
    pub automation_points_total: u32,
    pub fixture_fingerprint_u64: u64,
}

impl StressProjectFixture {
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn active_studios_count(&self) -> usize {
        self.active_studios.iter().filter(|s| s.is_active).count()
    }

    pub fn counted_automation_points(&self) -> u32 {
        self.tracks
            .iter()
            .flat_map(|track| track.automation_lanes.iter())
            .map(|lane| lane.points.len() as u32)
            .sum()
    }

    pub fn canonical_json_bytes(&self) -> Result<Vec<u8>, ReleaseCertError> {
        serde_json::to_vec(self).map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))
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

    fn next_unit_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) / ((1_u32 << 24) as f32)
    }
}

struct ProfileFixtureParams {
    track_count: usize,
    lanes_per_track: usize,
    points_per_lane: usize,
    duration_seconds: u32,
    undo_redo_script_len: u32,
    studio_switch_steps: usize,
}

const fn params_for_profile(profile: StressScenarioProfile) -> ProfileFixtureParams {
    match profile {
        StressScenarioProfile::Commercial128TrackFullStudio => ProfileFixtureParams {
            track_count: CERT_TARGET_TRACK_COUNT,
            lanes_per_track: 2,
            points_per_lane: 32,
            duration_seconds: 240,
            undo_redo_script_len: 128,
            studio_switch_steps: 24,
        },
        StressScenarioProfile::DenseAutomationStorm => ProfileFixtureParams {
            track_count: CERT_TARGET_TRACK_COUNT,
            lanes_per_track: 4,
            points_per_lane: 32,
            duration_seconds: 180,
            undo_redo_script_len: 64,
            studio_switch_steps: 12,
        },
        StressScenarioProfile::RapidUndoRedoThrash => ProfileFixtureParams {
            track_count: CERT_TARGET_TRACK_COUNT,
            lanes_per_track: 2,
            points_per_lane: 32,
            duration_seconds: 180,
            undo_redo_script_len: 1024,
            studio_switch_steps: 36,
        },
        StressScenarioProfile::MultiStudioSwitchTorture => ProfileFixtureParams {
            track_count: CERT_TARGET_TRACK_COUNT,
            lanes_per_track: 2,
            points_per_lane: 32,
            duration_seconds: 180,
            undo_redo_script_len: 256,
            studio_switch_steps: 240,
        },
        StressScenarioProfile::LongForm60MinMixdown => ProfileFixtureParams {
            track_count: CERT_TARGET_TRACK_COUNT,
            lanes_per_track: 2,
            points_per_lane: 36,
            duration_seconds: 3600,
            undo_redo_script_len: 96,
            studio_switch_steps: 24,
        },
    }
}

const LANE_PARAM_KEYS: [&str; 4] = [
    "mixer.gain_db",
    "mixer.pan",
    "filter.cutoff_hz",
    "send.reverb_level",
];

fn quantize_thousandth(raw: f32) -> f32 {
    (raw * 1000.0).round() / 1000.0
}

pub fn generate_deterministic_stress_fixture(
    profile: StressScenarioProfile,
    seed: u64,
) -> Result<StressProjectFixture, ReleaseCertError> {
    let params = params_for_profile(profile);
    generate_deterministic_stress_fixture_with_tracks(profile, seed, params.track_count)
}

pub fn generate_deterministic_stress_fixture_with_tracks(
    profile: StressScenarioProfile,
    seed: u64,
    track_count: usize,
) -> Result<StressProjectFixture, ReleaseCertError> {
    if track_count == 0 || track_count > MAX_STRESS_TRACK_COUNT {
        return Err(ReleaseCertError::InvalidTrackCount {
            track_count,
            max_tracks: MAX_STRESS_TRACK_COUNT,
        });
    }

    let params = params_for_profile(profile);
    let profile_tag = fnv1a_64(profile.stable_id().as_bytes());
    let mut rng = SplitMix64::new(seed ^ profile_tag);

    let total_ticks = u64::from(params.duration_seconds) * 960;
    let tick_step = (total_ticks / (params.points_per_lane.max(1) as u64)).max(1);

    let mut tracks = Vec::with_capacity(track_count);
    let mut automation_points_total: u32 = 0;

    for idx in 0..track_count {
        let role = StressTrackRole::ALL[idx % StressTrackRole::ALL.len()];
        let track_num = idx + 1;
        let name = format!("{}_{track_num:03}", role.prefix());
        let bus_group_index = (idx % 16) as u8;
        let gain_db = quantize_thousandth(-18.0 + rng.next_unit_f32() * 21.0);
        let pan = quantize_thousandth(-1.0 + rng.next_unit_f32() * 2.0);
        let plugin_slot_count = 2 + (rng.next_u64() % 5) as u8;
        let clip_count = 4 + (rng.next_u64() % 13) as u16;

        let mut automation_lanes = Vec::with_capacity(params.lanes_per_track);
        for lane_idx in 0..params.lanes_per_track {
            let parameter_key = LANE_PARAM_KEYS[lane_idx % LANE_PARAM_KEYS.len()].to_owned();
            let mut points = Vec::with_capacity(params.points_per_lane);
            for pt_idx in 0..params.points_per_lane {
                let tick = (pt_idx as u64) * tick_step;
                let value_norm = quantize_thousandth(rng.next_unit_f32());
                let curve_tension = quantize_thousandth(-0.5 + rng.next_unit_f32());
                points.push(StressAutomationPoint {
                    tick,
                    value_norm,
                    curve_tension,
                });
            }
            automation_points_total = automation_points_total.saturating_add(points.len() as u32);
            automation_lanes.push(StressAutomationLane {
                lane_index: lane_idx as u8,
                parameter_key,
                points,
            });
        }

        tracks.push(StressTrackSpec {
            track_index: idx as u16,
            name,
            role,
            bus_group_index,
            gain_db,
            pan,
            plugin_slot_count,
            clip_count,
            automation_lanes,
        });
    }

    let mut active_studios = Vec::with_capacity(CERT_ACTIVE_STUDIOS_COUNT);
    for (slot_idx, (studio_id, display_name_zh, estimated_primitives)) in
        STUDIO_CATALOG_12.iter().enumerate()
    {
        active_studios.push(StudioActivationRecord {
            slot_index: slot_idx as u16,
            studio_id: (*studio_id).to_owned(),
            display_name_zh: (*display_name_zh).to_owned(),
            is_active: true,
            estimated_primitives: *estimated_primitives,
        });
    }

    let mut studio_switch_sequence = Vec::with_capacity(params.studio_switch_steps);
    for step in 0..params.studio_switch_steps {
        let next_slot = ((rng.next_u64() as usize + step) % CERT_ACTIVE_STUDIOS_COUNT) as u16;
        studio_switch_sequence.push(next_slot);
    }

    let mut fixture = StressProjectFixture {
        schema_version: RELEASE_CERT_SCHEMA_V1,
        profile,
        seed,
        sample_rate_hz: 48_000,
        duration_seconds: params.duration_seconds,
        undo_redo_script_len: params.undo_redo_script_len,
        tracks,
        active_studios,
        studio_switch_sequence,
        automation_points_total,
        fixture_fingerprint_u64: 0,
    };

    let bytes = fixture.canonical_json_bytes()?;
    fixture.fixture_fingerprint_u64 = fnv1a_64(&bytes);
    Ok(fixture)
}
