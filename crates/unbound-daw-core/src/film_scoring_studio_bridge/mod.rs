use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::film_hitpoint_solver::{
    CueSheetDocument, CueSheetEntry, CueUsageKind, FilmSolverError, HitPointImportance,
    HitPointMarker, MeterSignature, RightsShare, TempoConformCandidate, TempoConformRequest,
    export_cmx3600_edl, export_cue_sheet_csv, export_cue_sheet_markdown, solve_tempo_conform,
    validate_and_sort_hitpoints,
};
use crate::film_timecode::{
    FILM_SCORING_EXTENSION_KEY, FILM_SCORING_SCHEMA_VERSION, FilmFrameRate, FilmScoringSettings,
    FilmTimecodeError, SmpteTimecode, SubframeMode, decode_film_scoring_value,
    encode_film_scoring_value,
};
use crate::model::Project;

pub const FILM_STUDIO_PAYLOAD_KEY: &str = "studio_state_v1";
pub const FILM_STUDIO_CHECKSUM_KEY: &str = "checksum_fnv1a";
pub const DEFAULT_FILM_BPM_MIN: f64 = 72.0;
pub const DEFAULT_FILM_BPM_MAX: f64 = 160.0;
pub const DEFAULT_FILM_BPM_STEP: f64 = 0.5;
pub const DEFAULT_FILM_HIT_TOLERANCE_MS: f64 = 15.0;
pub const DEFAULT_FILM_STREAMER_MS: f64 = 2_000.0;
pub const DEFAULT_FILM_TWO_POP_HZ: f64 = 1_000.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilmScoringBridgeError {
    Timecode(String),
    Solver(String),
    InvalidParam(String),
    ChecksumMismatch { expected: u64, found: u64 },
    Serialization(String),
}

impl fmt::Display for FilmScoringBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timecode(msg) => write!(f, "film timecode error: {msg}"),
            Self::Solver(msg) => write!(f, "film solver error: {msg}"),
            Self::InvalidParam(msg) => write!(f, "invalid film scoring param: {msg}"),
            Self::ChecksumMismatch { expected, found } => {
                write!(
                    f,
                    "film scoring checksum mismatch: expected {expected:#018x}, found {found:#018x}"
                )
            }
            Self::Serialization(msg) => write!(f, "film scoring serialization error: {msg}"),
        }
    }
}

impl std::error::Error for FilmScoringBridgeError {}

impl From<FilmTimecodeError> for FilmScoringBridgeError {
    fn from(value: FilmTimecodeError) -> Self {
        Self::Timecode(value.to_string())
    }
}

impl From<FilmSolverError> for FilmScoringBridgeError {
    fn from(value: FilmSolverError) -> Self {
        Self::Solver(value.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilmScoringExtensionHealth {
    Absent,
    Valid {
        checksum_fnv1a: u64,
        hitpoint_count: usize,
        cue_count: usize,
    },
    Corrupted {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmScoringStudioState {
    pub schema_version: u32,
    pub settings: FilmScoringSettings,
    pub hitpoints: Vec<HitPointMarker>,
    pub cue_sheet: CueSheetDocument,
    pub bpm_min: f64,
    pub bpm_max: f64,
    pub bpm_step: f64,
    pub hit_tolerance_ms: f64,
    pub active_bpm: f64,
    pub active_meter: MeterSignature,
    pub streamer_enabled: bool,
    pub punch_enabled: bool,
    pub ltc_enabled: bool,
    pub click_enabled: bool,
    pub streamer_duration_ms: f64,
    pub two_pop_freq_hz: f64,
    pub ltc_gain: f32,
    pub cue_gain: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StudioExtensionPayload {
    hitpoints: Vec<HitPointMarker>,
    cue_sheet: CueSheetDocument,
    bpm_min: f64,
    bpm_max: f64,
    bpm_step: f64,
    hit_tolerance_ms: f64,
    active_bpm: f64,
    active_meter: MeterSignature,
    streamer_enabled: bool,
    punch_enabled: bool,
    ltc_enabled: bool,
    click_enabled: bool,
    streamer_duration_ms: f64,
    two_pop_freq_hz: f64,
    ltc_gain: f32,
    cue_gain: f32,
}

impl Default for FilmScoringStudioState {
    fn default() -> Self {
        showcase_film_scoring_studio_state()
    }
}

pub fn frame_rate_as_f64(rate: FilmFrameRate) -> f64 {
    rate.rate_numerator() as f64 / rate.rate_denominator() as f64
}

pub fn showcase_film_scoring_studio_state() -> FilmScoringStudioState {
    let rate = FilmFrameRate::Fps24;
    let fps = frame_rate_as_f64(rate);
    let settings = FilmScoringSettings::for_rate(rate, SubframeMode::Bit80);
    let meter = MeterSignature {
        numerator: 4,
        denominator: 4,
    };

    let hitpoints = vec![
        HitPointMarker {
            id: "hp_01".to_string(),
            title: "序幕切入".to_string(),
            time_seconds: 0.0,
            frame_index: 0,
            importance: HitPointImportance::Critical,
            weight_override: None,
            force_downbeat: true,
            locked: true,
            notes: "首帧落点".to_string(),
        },
        HitPointMarker {
            id: "hp_02".to_string(),
            title: "镜头切换".to_string(),
            time_seconds: 2.0,
            frame_index: 48,
            importance: HitPointImportance::Major,
            weight_override: None,
            force_downbeat: true,
            locked: true,
            notes: "第二小节强拍".to_string(),
        },
        HitPointMarker {
            id: "hp_03".to_string(),
            title: "情绪推进".to_string(),
            time_seconds: 4.0,
            frame_index: 96,
            importance: HitPointImportance::Major,
            weight_override: None,
            force_downbeat: true,
            locked: true,
            notes: "第三小节强拍".to_string(),
        },
        HitPointMarker {
            id: "hp_04".to_string(),
            title: "高潮爆点".to_string(),
            time_seconds: 6.0,
            frame_index: 144,
            importance: HitPointImportance::Critical,
            weight_override: None,
            force_downbeat: true,
            locked: true,
            notes: "第四小节强拍".to_string(),
        },
    ];

    let entries = vec![
        CueSheetEntry {
            cue_number: "1M1".to_string(),
            title: "序幕星海".to_string(),
            start_frame: 0,
            end_frame: 720,
            bpm: 120.0,
            meter,
            usage: CueUsageKind::MainTitle,
            composer: "林辰".to_string(),
            publisher: "无界影业音乐".to_string(),
            rights_owner: "无界影业".to_string(),
            rights_shares: vec![
                RightsShare {
                    name: "林辰".to_string(),
                    role: "作曲".to_string(),
                    pro_affiliation: "MCSC".to_string(),
                    share_percent: 50,
                },
                RightsShare {
                    name: "无界影业音乐".to_string(),
                    role: "版权方".to_string(),
                    pro_affiliation: "MCSC".to_string(),
                    share_percent: 50,
                },
            ],
            reel_name: "REEL01".to_string(),
            notes: "主标题主题".to_string(),
        },
        CueSheetEntry {
            cue_number: "1M2".to_string(),
            title: "夜航追逐".to_string(),
            start_frame: 960,
            end_frame: 2160,
            bpm: 120.0,
            meter,
            usage: CueUsageKind::BackgroundInstrumental,
            composer: "林辰".to_string(),
            publisher: "无界影业音乐".to_string(),
            rights_owner: "无界影业".to_string(),
            rights_shares: vec![
                RightsShare {
                    name: "林辰".to_string(),
                    role: "作曲".to_string(),
                    pro_affiliation: "MCSC".to_string(),
                    share_percent: 50,
                },
                RightsShare {
                    name: "无界影业音乐".to_string(),
                    role: "版权方".to_string(),
                    pro_affiliation: "MCSC".to_string(),
                    share_percent: 50,
                },
            ],
            reel_name: "REEL01".to_string(),
            notes: "切点强拍对齐".to_string(),
        },
    ];

    let cue_sheet = CueSheetDocument {
        production_title: "星海远征".to_string(),
        episode_or_reel: "第一卷".to_string(),
        frame_rate: fps,
        drop_frame: rate.is_drop_frame(),
        entries,
        metadata: BTreeMap::new(),
    };

    FilmScoringStudioState {
        schema_version: FILM_SCORING_SCHEMA_VERSION,
        settings,
        hitpoints,
        cue_sheet,
        bpm_min: DEFAULT_FILM_BPM_MIN,
        bpm_max: DEFAULT_FILM_BPM_MAX,
        bpm_step: DEFAULT_FILM_BPM_STEP,
        hit_tolerance_ms: DEFAULT_FILM_HIT_TOLERANCE_MS,
        active_bpm: 120.0,
        active_meter: meter,
        streamer_enabled: true,
        punch_enabled: true,
        ltc_enabled: true,
        click_enabled: true,
        streamer_duration_ms: DEFAULT_FILM_STREAMER_MS,
        two_pop_freq_hz: DEFAULT_FILM_TWO_POP_HZ,
        ltc_gain: 0.35,
        cue_gain: 0.55,
    }
}

pub fn validate_film_scoring_studio_state(
    state: &FilmScoringStudioState,
) -> Result<(), FilmScoringBridgeError> {
    if state.schema_version != FILM_SCORING_SCHEMA_VERSION {
        return Err(FilmScoringBridgeError::InvalidParam(format!(
            "unsupported schema_version {}",
            state.schema_version
        )));
    }
    state.settings.validate()?;
    if !state.hitpoints.is_empty() {
        let _ = validate_and_sort_hitpoints(&state.hitpoints)?;
    }
    state.cue_sheet.validate()?;
    if !state.bpm_min.is_finite()
        || !state.bpm_max.is_finite()
        || state.bpm_min < 20.0
        || state.bpm_max > 300.0
        || state.bpm_min > state.bpm_max
    {
        return Err(FilmScoringBridgeError::InvalidParam(
            "invalid bpm search range".to_string(),
        ));
    }
    if !state.bpm_step.is_finite() || state.bpm_step <= 0.0 || state.bpm_step > 20.0 {
        return Err(FilmScoringBridgeError::InvalidParam(
            "invalid bpm_step".to_string(),
        ));
    }
    if !state.hit_tolerance_ms.is_finite()
        || state.hit_tolerance_ms <= 0.0
        || state.hit_tolerance_ms > 500.0
    {
        return Err(FilmScoringBridgeError::InvalidParam(
            "invalid hit_tolerance_ms".to_string(),
        ));
    }
    if !state.active_bpm.is_finite() || state.active_bpm < 20.0 || state.active_bpm > 300.0 {
        return Err(FilmScoringBridgeError::InvalidParam(
            "invalid active_bpm".to_string(),
        ));
    }
    state.active_meter.validate()?;
    if !state.streamer_duration_ms.is_finite()
        || state.streamer_duration_ms < 200.0
        || state.streamer_duration_ms > 10_000.0
    {
        return Err(FilmScoringBridgeError::InvalidParam(
            "invalid streamer_duration_ms".to_string(),
        ));
    }
    if !state.two_pop_freq_hz.is_finite()
        || state.two_pop_freq_hz < 100.0
        || state.two_pop_freq_hz > 8_000.0
    {
        return Err(FilmScoringBridgeError::InvalidParam(
            "invalid two_pop_freq_hz".to_string(),
        ));
    }
    if !state.ltc_gain.is_finite() || !(0.0..=1.0).contains(&state.ltc_gain) {
        return Err(FilmScoringBridgeError::InvalidParam(
            "invalid ltc_gain".to_string(),
        ));
    }
    if !state.cue_gain.is_finite() || !(0.0..=1.0).contains(&state.cue_gain) {
        return Err(FilmScoringBridgeError::InvalidParam(
            "invalid cue_gain".to_string(),
        ));
    }
    Ok(())
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn canonicalize_value(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k, canonicalize_value(v));
            }
            let mut out = serde_json::Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(canonicalize_value).collect()),
        other => other,
    }
}

fn build_extension_payload(state: &FilmScoringStudioState) -> StudioExtensionPayload {
    StudioExtensionPayload {
        hitpoints: state.hitpoints.clone(),
        cue_sheet: state.cue_sheet.clone(),
        bpm_min: state.bpm_min,
        bpm_max: state.bpm_max,
        bpm_step: state.bpm_step,
        hit_tolerance_ms: state.hit_tolerance_ms,
        active_bpm: state.active_bpm,
        active_meter: state.active_meter,
        streamer_enabled: state.streamer_enabled,
        punch_enabled: state.punch_enabled,
        ltc_enabled: state.ltc_enabled,
        click_enabled: state.click_enabled,
        streamer_duration_ms: state.streamer_duration_ms,
        two_pop_freq_hz: state.two_pop_freq_hz,
        ltc_gain: state.ltc_gain,
        cue_gain: state.cue_gain,
    }
}

pub fn compute_film_scoring_fnv1a(
    state: &FilmScoringStudioState,
) -> Result<u64, FilmScoringBridgeError> {
    validate_film_scoring_studio_state(state)?;
    let mut base_settings = state.settings.clone();
    base_settings.extensions.remove(FILM_STUDIO_PAYLOAD_KEY);
    base_settings.extensions.remove(FILM_STUDIO_CHECKSUM_KEY);
    let payload = build_extension_payload(state);
    let combined = serde_json::json!({
        "settings": encode_film_scoring_value(&base_settings)?,
        "studio": payload,
    });
    let canonical = canonicalize_value(combined);
    let serialized = serde_json::to_string(&canonical)
        .map_err(|err| FilmScoringBridgeError::Serialization(err.to_string()))?;
    Ok(fnv1a_64(serialized.as_bytes()))
}

pub fn encode_film_scoring_studio_value(
    state: &FilmScoringStudioState,
) -> Result<Value, FilmScoringBridgeError> {
    validate_film_scoring_studio_state(state)?;
    let checksum = compute_film_scoring_fnv1a(state)?;
    let mut settings = state.settings.clone();
    let payload = build_extension_payload(state);
    let payload_val = serde_json::to_value(&payload)
        .map_err(|err| FilmScoringBridgeError::Serialization(err.to_string()))?;
    settings.extensions.insert(
        FILM_STUDIO_PAYLOAD_KEY.to_string(),
        canonicalize_value(payload_val),
    );
    settings.extensions.insert(
        FILM_STUDIO_CHECKSUM_KEY.to_string(),
        Value::String(format!("{checksum:016x}")),
    );
    encode_film_scoring_value(&settings).map_err(FilmScoringBridgeError::from)
}

pub fn decode_film_scoring_studio_value(
    raw: &Value,
) -> Result<FilmScoringStudioState, FilmScoringBridgeError> {
    let mut settings = decode_film_scoring_value(raw)?;
    let stored_checksum = settings
        .extensions
        .remove(FILM_STUDIO_CHECKSUM_KEY)
        .and_then(|v| v.as_str().and_then(|s| u64::from_str_radix(s, 16).ok()));
    let payload_val = settings.extensions.remove(FILM_STUDIO_PAYLOAD_KEY);

    let state = match payload_val {
        Some(val) => {
            let payload: StudioExtensionPayload = serde_json::from_value(val)
                .map_err(|err| FilmScoringBridgeError::Serialization(err.to_string()))?;
            FilmScoringStudioState {
                schema_version: FILM_SCORING_SCHEMA_VERSION,
                settings,
                hitpoints: payload.hitpoints,
                cue_sheet: payload.cue_sheet,
                bpm_min: payload.bpm_min,
                bpm_max: payload.bpm_max,
                bpm_step: payload.bpm_step,
                hit_tolerance_ms: payload.hit_tolerance_ms,
                active_bpm: payload.active_bpm,
                active_meter: payload.active_meter,
                streamer_enabled: payload.streamer_enabled,
                punch_enabled: payload.punch_enabled,
                ltc_enabled: payload.ltc_enabled,
                click_enabled: payload.click_enabled,
                streamer_duration_ms: payload.streamer_duration_ms,
                two_pop_freq_hz: payload.two_pop_freq_hz,
                ltc_gain: payload.ltc_gain,
                cue_gain: payload.cue_gain,
            }
        }
        None => {
            let mut fallback = showcase_film_scoring_studio_state();
            fallback.cue_sheet.frame_rate = frame_rate_as_f64(settings.frame_rate);
            fallback.cue_sheet.drop_frame = settings.frame_rate.is_drop_frame();
            fallback.settings = settings;
            fallback
        }
    };

    validate_film_scoring_studio_state(&state)?;
    if let Some(found) = stored_checksum {
        let expected = compute_film_scoring_fnv1a(&state)?;
        if expected != found {
            return Err(FilmScoringBridgeError::ChecksumMismatch { expected, found });
        }
    }
    Ok(state)
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, Value>,
) -> Result<Option<FilmScoringStudioState>, FilmScoringBridgeError> {
    let Some(raw) = extra_fields.get(FILM_SCORING_EXTENSION_KEY) else {
        return Ok(None);
    };
    decode_film_scoring_studio_value(raw).map(Some)
}

pub fn store_project_film_scoring_optional(
    project: &mut Project,
    state: Option<&FilmScoringStudioState>,
) -> Result<(), FilmScoringBridgeError> {
    match state {
        Some(studio_state) => {
            let value = encode_film_scoring_studio_value(studio_state)?;
            project
                .extra_fields
                .insert(FILM_SCORING_EXTENSION_KEY.to_string(), value);
        }
        None => {
            project.extra_fields.remove(FILM_SCORING_EXTENSION_KEY);
        }
    }
    Ok(())
}

pub fn film_scoring_health_check(project: &Project) -> FilmScoringExtensionHealth {
    let Some(raw) = project.extra_fields.get(FILM_SCORING_EXTENSION_KEY) else {
        return FilmScoringExtensionHealth::Absent;
    };
    match decode_film_scoring_studio_value(raw) {
        Ok(state) => match compute_film_scoring_fnv1a(&state) {
            Ok(checksum_fnv1a) => FilmScoringExtensionHealth::Valid {
                checksum_fnv1a,
                hitpoint_count: state.hitpoints.len(),
                cue_count: state.cue_sheet.entries.len(),
            },
            Err(err) => FilmScoringExtensionHealth::Corrupted {
                reason: err.to_string(),
            },
        },
        Err(err) => FilmScoringExtensionHealth::Corrupted {
            reason: err.to_string(),
        },
    }
}

pub fn solve_studio_tempo_candidates(
    state: &FilmScoringStudioState,
) -> Result<Vec<TempoConformCandidate>, FilmSolverError> {
    let req = TempoConformRequest {
        hitpoints: state.hitpoints.clone(),
        frame_rate: frame_rate_as_f64(state.settings.frame_rate),
        anchor_seconds: 0.0,
        bpm_min: state.bpm_min,
        bpm_max: state.bpm_max,
        bpm_step: state.bpm_step,
        candidate_meters: vec![
            MeterSignature {
                numerator: 4,
                denominator: 4,
            },
            MeterSignature {
                numerator: 3,
                denominator: 4,
            },
            MeterSignature {
                numerator: 6,
                denominator: 8,
            },
        ],
        downbeat_weight: 2.0,
        smoothness_weight: 0.1,
        reference_bpm: Some(state.active_bpm),
        hit_tolerance_ms: state.hit_tolerance_ms,
        top_k: 5,
    };
    solve_tempo_conform(&req)
}

pub fn export_studio_edl(state: &FilmScoringStudioState) -> Result<String, FilmSolverError> {
    export_cmx3600_edl(&state.cue_sheet)
}

pub fn export_studio_csv(state: &FilmScoringStudioState) -> Result<String, FilmSolverError> {
    export_cue_sheet_csv(&state.cue_sheet)
}

pub fn export_studio_markdown(state: &FilmScoringStudioState) -> Result<String, FilmSolverError> {
    export_cue_sheet_markdown(&state.cue_sheet)
}

pub fn set_studio_frame_rate(
    state: &mut FilmScoringStudioState,
    rate: FilmFrameRate,
) -> Result<(), FilmScoringBridgeError> {
    let subframe_mode = state.settings.subframe_mode;
    state.settings.frame_rate = rate;
    state.settings.session_start_tc = SmpteTimecode::zero(rate, subframe_mode);
    state.cue_sheet.frame_rate = frame_rate_as_f64(rate);
    state.cue_sheet.drop_frame = rate.is_drop_frame();
    validate_film_scoring_studio_state(state)
}
