use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

pub const GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION: u32 = 1;
pub const GRANULAR_CLOUD_PLANNER_STORAGE_KEY: &str = "granular_cloud_planner_v1";
pub const MAX_PLANNED_GRAINS: usize = 1024;
pub const MIN_GRAIN_DURATION_MS: f32 = 5.0;
pub const MAX_GRAIN_DURATION_MS: f32 = 2000.0;
pub const MIN_DENSITY_HZ: f32 = 0.0;
pub const MAX_DENSITY_HZ: f32 = 200.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MAX_PITCH_JITTER_SEMITONES: f32 = 24.0;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum GrainWindowShape {
    #[default]
    Hann,
    Hamming,
    Triangle,
    Tukey,
    Gaussian,
}

impl GrainWindowShape {
    pub const fn all() -> [Self; 5] {
        [
            Self::Hann,
            Self::Hamming,
            Self::Triangle,
            Self::Tukey,
            Self::Gaussian,
        ]
    }

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Hann => "hann",
            Self::Hamming => "hamming",
            Self::Triangle => "triangle",
            Self::Tukey => "tukey",
            Self::Gaussian => "gaussian",
        }
    }

    pub const fn label_zh(&self) -> &'static str {
        match self {
            Self::Hann => "汉宁窗",
            Self::Hamming => "汉明窗",
            Self::Triangle => "三角窗",
            Self::Tukey => "图基窗",
            Self::Gaussian => "高斯窗",
        }
    }

    pub fn parse_key(raw: &str) -> Result<Self, GranularCloudPlannerError> {
        match raw {
            "hann" => Ok(Self::Hann),
            "hamming" => Ok(Self::Hamming),
            "triangle" => Ok(Self::Triangle),
            "tukey" => Ok(Self::Tukey),
            "gaussian" => Ok(Self::Gaussian),
            _ => Err(GranularCloudPlannerError::UnknownWindowShape {
                value: raw.to_owned(),
            }),
        }
    }

    pub fn evaluate(&self, phase_norm: f32) -> f32 {
        let p = clamp_finite_f32(phase_norm, 0.0, 0.0, 1.0) as f64;
        let raw = match self {
            Self::Hann => 0.5 * (1.0 - (2.0 * PI * p).cos()),
            Self::Hamming => 0.54 - 0.46 * (2.0 * PI * p).cos(),
            Self::Triangle => 1.0 - (2.0 * p - 1.0).abs(),
            Self::Tukey => {
                let alpha = 0.5;
                if p < alpha * 0.5 {
                    0.5 * (1.0 + (PI * (2.0 * p / alpha - 1.0)).cos())
                } else if p <= 1.0 - alpha * 0.5 {
                    1.0
                } else {
                    0.5 * (1.0 + (PI * (2.0 * p / alpha - 2.0 / alpha + 1.0)).cos())
                }
            }
            Self::Gaussian => {
                let sigma = 0.4;
                let x = (p - 0.5) / (sigma * 0.5);
                (-0.5 * x * x).exp()
            }
        };
        clamp_finite_f32(raw as f32, 0.0, 0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GranularCloudPlannerError {
    UnsupportedSchemaVersion {
        found: u32,
        expected: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidWindowFrames {
        window_frames: u64,
    },
    NonFiniteValue {
        field: String,
    },
    OutOfRange {
        field: String,
        value: f32,
        min: f32,
        max: f32,
    },
    TooManyGrains {
        count: usize,
        max: usize,
    },
    InvalidGrainEvent {
        index: usize,
        reason: String,
    },
    UnknownWindowShape {
        value: String,
    },
    InvalidJson {
        reason: String,
    },
    InvalidProjectField {
        key: String,
    },
}

impl fmt::Display for GranularCloudPlannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(
                    f,
                    "不支持的颗粒云规划架构版本：当前为 {found}，需要 {expected}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出合法范围：{sample_rate_hz} Hz（允许闭区间 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}] Hz）"
                )
            }
            Self::InvalidWindowFrames { window_frames } => {
                write!(f, "规划窗口采样帧数无效：{window_frames}（必须大于 0）")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "参数存在非有限浮点值（NaN 或无穷大）：{field}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "参数超出合法闭区间：{field}={value}（允许区间 [{min}, {max}]）"
                )
            }
            Self::TooManyGrains { count, max } => {
                write!(f, "颗粒事件数量超出上限：当前 {count}，最大允许 {max}")
            }
            Self::InvalidGrainEvent { index, reason } => {
                write!(f, "第 {index} 个颗粒事件校验失败：{reason}")
            }
            Self::UnknownWindowShape { value } => {
                write!(f, "未知的颗粒窗函数类型：{value}")
            }
            Self::InvalidJson { reason } => {
                write!(f, "颗粒云规划 JSON 解析或校验失败：{reason}")
            }
            Self::InvalidProjectField { key } => {
                write!(f, "项目扩展字段键名不匹配：{key}")
            }
        }
    }
}

impl Error for GranularCloudPlannerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CloudPlannerConfig {
    pub seed: u64,
    pub density_hz: f32,
    pub grain_duration_ms: f32,
    pub position_norm: f32,
    pub position_spray: f32,
    pub pitch_jitter_semitones: f32,
    pub pan_spray: f32,
    pub window_shape: GrainWindowShape,
    pub frozen: bool,
}

impl Default for CloudPlannerConfig {
    fn default() -> Self {
        Self {
            seed: 0x51A7_C0DE_2026_0001,
            density_hz: 16.0,
            grain_duration_ms: 80.0,
            position_norm: 0.5,
            position_spray: 0.1,
            pitch_jitter_semitones: 0.0,
            pan_spray: 0.25,
            window_shape: GrainWindowShape::Hann,
            frozen: false,
        }
    }
}

impl CloudPlannerConfig {
    pub fn sanitized(&self) -> Self {
        let default = Self::default();
        Self {
            seed: self.seed,
            density_hz: clamp_finite_f32(
                self.density_hz,
                default.density_hz,
                MIN_DENSITY_HZ,
                MAX_DENSITY_HZ,
            ),
            grain_duration_ms: clamp_finite_f32(
                self.grain_duration_ms,
                default.grain_duration_ms,
                MIN_GRAIN_DURATION_MS,
                MAX_GRAIN_DURATION_MS,
            ),
            position_norm: clamp_finite_f32(self.position_norm, default.position_norm, 0.0, 1.0),
            position_spray: clamp_finite_f32(self.position_spray, default.position_spray, 0.0, 1.0),
            pitch_jitter_semitones: clamp_finite_f32(
                self.pitch_jitter_semitones,
                default.pitch_jitter_semitones,
                0.0,
                MAX_PITCH_JITTER_SEMITONES,
            ),
            pan_spray: clamp_finite_f32(self.pan_spray, default.pan_spray, 0.0, 1.0),
            window_shape: self.window_shape,
            frozen: self.frozen,
        }
    }

    pub fn validate(&self) -> Result<(), GranularCloudPlannerError> {
        validate_finite_in_range(
            "density_hz",
            self.density_hz,
            MIN_DENSITY_HZ,
            MAX_DENSITY_HZ,
        )?;
        validate_finite_in_range(
            "grain_duration_ms",
            self.grain_duration_ms,
            MIN_GRAIN_DURATION_MS,
            MAX_GRAIN_DURATION_MS,
        )?;
        validate_finite_in_range("position_norm", self.position_norm, 0.0, 1.0)?;
        validate_finite_in_range("position_spray", self.position_spray, 0.0, 1.0)?;
        validate_finite_in_range(
            "pitch_jitter_semitones",
            self.pitch_jitter_semitones,
            0.0,
            MAX_PITCH_JITTER_SEMITONES,
        )?;
        validate_finite_in_range("pan_spray", self.pan_spray, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlannedGrainEvent {
    pub index: u32,
    pub start_sample: u64,
    pub duration_samples: u32,
    pub read_position_norm: f32,
    pub playback_rate: f32,
    pub pan: f32,
    pub gain: f32,
    pub window_shape: GrainWindowShape,
}

impl PlannedGrainEvent {
    pub fn validate(&self, window_frames: u64) -> Result<(), GranularCloudPlannerError> {
        let idx = self.index as usize;
        if self.start_sample >= window_frames {
            return Err(GranularCloudPlannerError::InvalidGrainEvent {
                index: idx,
                reason: format!(
                    "起始采样点 {} 超出窗口长度 {}",
                    self.start_sample, window_frames
                ),
            });
        }
        if self.duration_samples == 0 {
            return Err(GranularCloudPlannerError::InvalidGrainEvent {
                index: idx,
                reason: "颗粒持续采样数必须大于 0".to_owned(),
            });
        }
        if !self.read_position_norm.is_finite()
            || self.read_position_norm < 0.0
            || self.read_position_norm > 1.0
        {
            return Err(GranularCloudPlannerError::InvalidGrainEvent {
                index: idx,
                reason: "读取位置超出 [0.0, 1.0] 或非有限值".to_owned(),
            });
        }
        if !self.playback_rate.is_finite() || self.playback_rate <= 0.0 {
            return Err(GranularCloudPlannerError::InvalidGrainEvent {
                index: idx,
                reason: "播放倍率必须为大于 0 的有限浮点数".to_owned(),
            });
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(GranularCloudPlannerError::InvalidGrainEvent {
                index: idx,
                reason: "立体声声像超出 [-1.0, 1.0] 或非有限值".to_owned(),
            });
        }
        if !self.gain.is_finite() || self.gain < 0.0 || self.gain > 1.0 {
            return Err(GranularCloudPlannerError::InvalidGrainEvent {
                index: idx,
                reason: "颗粒增益超出 [0.0, 1.0] 或非有限值".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GranularCloudPlan {
    pub schema_version: u32,
    pub sample_rate_hz: u32,
    pub window_frames: u64,
    pub config: CloudPlannerConfig,
    pub events: Vec<PlannedGrainEvent>,
    pub truncated_by_limit: bool,
}

impl GranularCloudPlan {
    pub fn plan_window(
        sample_rate_hz: u32,
        window_frames: u64,
        config: CloudPlannerConfig,
    ) -> Result<Self, GranularCloudPlannerError> {
        validate_sample_rate(sample_rate_hz)?;
        if window_frames == 0 {
            return Err(GranularCloudPlannerError::InvalidWindowFrames { window_frames });
        }
        config.validate()?;
        let normalized = config.sanitized();
        Ok(build_plan(sample_rate_hz, window_frames, normalized))
    }

    pub fn plan_window_sanitized(
        sample_rate_hz: u32,
        window_frames: u64,
        config: CloudPlannerConfig,
    ) -> Result<Self, GranularCloudPlannerError> {
        validate_sample_rate(sample_rate_hz)?;
        if window_frames == 0 {
            return Err(GranularCloudPlannerError::InvalidWindowFrames { window_frames });
        }
        let normalized = config.sanitized();
        Ok(build_plan(sample_rate_hz, window_frames, normalized))
    }

    pub fn validate(&self) -> Result<(), GranularCloudPlannerError> {
        if self.schema_version != GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION {
            return Err(GranularCloudPlannerError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION,
            });
        }
        validate_sample_rate(self.sample_rate_hz)?;
        if self.window_frames == 0 {
            return Err(GranularCloudPlannerError::InvalidWindowFrames {
                window_frames: self.window_frames,
            });
        }
        self.config.validate()?;
        if self.events.len() > MAX_PLANNED_GRAINS {
            return Err(GranularCloudPlannerError::TooManyGrains {
                count: self.events.len(),
                max: MAX_PLANNED_GRAINS,
            });
        }
        for (pos, event) in self.events.iter().enumerate() {
            if event.index as usize != pos {
                return Err(GranularCloudPlannerError::InvalidGrainEvent {
                    index: pos,
                    reason: format!("事件序号不连续：实际为 {}", event.index),
                });
            }
            event.validate(self.window_frames)?;
        }
        Ok(())
    }

    pub fn deterministic_digest_fnv1a64(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u32(self.schema_version);
        hasher.write_u32(self.sample_rate_hz);
        hasher.write_u64(self.window_frames);
        hasher.write_u64(self.config.seed);
        hasher.write_f32(self.config.density_hz);
        hasher.write_f32(self.config.grain_duration_ms);
        hasher.write_f32(self.config.position_norm);
        hasher.write_f32(self.config.position_spray);
        hasher.write_f32(self.config.pitch_jitter_semitones);
        hasher.write_f32(self.config.pan_spray);
        hasher.write_str(self.config.window_shape.as_str());
        hasher.write_bool(self.config.frozen);
        hasher.write_bool(self.truncated_by_limit);
        hasher.write_u64(self.events.len() as u64);
        for event in &self.events {
            hasher.write_u32(event.index);
            hasher.write_u64(event.start_sample);
            hasher.write_u32(event.duration_samples);
            hasher.write_f32(event.read_position_norm);
            hasher.write_f32(event.playback_rate);
            hasher.write_f32(event.pan);
            hasher.write_f32(event.gain);
            hasher.write_str(event.window_shape.as_str());
        }
        hasher.finish()
    }

    pub fn deterministic_digest_hex(&self) -> String {
        format!("{:016x}", self.deterministic_digest_fnv1a64())
    }

    pub fn to_json(&self) -> Result<String, GranularCloudPlannerError> {
        self.validate()?;
        let mut root = BTreeMap::new();
        root.insert(
            "config".to_owned(),
            JsonValue::Object(encode_config(&self.config)),
        );
        let mut encoded_events = Vec::with_capacity(self.events.len());
        for event in &self.events {
            encoded_events.push(JsonValue::Object(encode_event(event)));
        }
        root.insert("events".to_owned(), JsonValue::Array(encoded_events));
        root.insert(
            "sample_rate_hz".to_owned(),
            JsonValue::UInt(self.sample_rate_hz as u64),
        );
        root.insert(
            "schema_version".to_owned(),
            JsonValue::UInt(self.schema_version as u64),
        );
        root.insert(
            "truncated_by_limit".to_owned(),
            JsonValue::Bool(self.truncated_by_limit),
        );
        root.insert(
            "window_frames".to_owned(),
            JsonValue::UInt(self.window_frames),
        );
        let mut out = String::new();
        write_json_value(&JsonValue::Object(root), &mut out);
        Ok(out)
    }

    pub fn from_json(input: &str) -> Result<Self, GranularCloudPlannerError> {
        let mut parser = JsonParser::new(input);
        let value = parser.parse_root()?;
        let map = require_object(value, "根节点")?;
        check_exact_keys(
            &map,
            &[
                "config",
                "events",
                "sample_rate_hz",
                "schema_version",
                "truncated_by_limit",
                "window_frames",
            ],
            "根节点",
        )?;
        let schema_version = take_u32(&map, "schema_version")?;
        if schema_version != GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION {
            return Err(GranularCloudPlannerError::UnsupportedSchemaVersion {
                found: schema_version,
                expected: GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION,
            });
        }
        let sample_rate_hz = take_u32(&map, "sample_rate_hz")?;
        let window_frames = take_u64(&map, "window_frames")?;
        let truncated_by_limit = take_bool(&map, "truncated_by_limit")?;
        let config_val = get_required(&map, "config")?;
        let config = decode_config(config_val)?;
        let events_val = get_required(&map, "events")?;
        let events_arr = match events_val {
            JsonValue::Array(items) => items,
            _ => {
                return Err(GranularCloudPlannerError::InvalidJson {
                    reason: "字段 events 必须为数组".to_owned(),
                });
            }
        };
        if events_arr.len() > MAX_PLANNED_GRAINS {
            return Err(GranularCloudPlannerError::TooManyGrains {
                count: events_arr.len(),
                max: MAX_PLANNED_GRAINS,
            });
        }
        let mut events = Vec::with_capacity(events_arr.len());
        for (idx, item) in events_arr.iter().enumerate() {
            events.push(decode_event(item, idx)?);
        }
        let plan = Self {
            schema_version,
            sample_rate_hz,
            window_frames,
            config,
            events,
            truncated_by_limit,
        };
        plan.validate()?;
        Ok(plan)
    }

    pub fn store_into_extra_fields(
        &self,
        extra_fields: &mut BTreeMap<String, String>,
    ) -> Result<(), GranularCloudPlannerError> {
        let json = self.to_json()?;
        extra_fields.insert(GRANULAR_CLOUD_PLANNER_STORAGE_KEY.to_owned(), json);
        Ok(())
    }

    pub fn load_from_extra_fields(
        extra_fields: &BTreeMap<String, String>,
    ) -> Result<Option<Self>, GranularCloudPlannerError> {
        match extra_fields.get(GRANULAR_CLOUD_PLANNER_STORAGE_KEY) {
            Some(raw) => Ok(Some(Self::from_json(raw)?)),
            None => Ok(None),
        }
    }
}

pub fn canonical_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn clamp_finite_f32(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    let finite = if value.is_finite() { value } else { fallback };
    canonical_f32(finite.clamp(min, max))
}

pub fn semitones_to_playback_rate(semitones: f32) -> f32 {
    let clamped = clamp_finite_f32(
        semitones,
        0.0,
        -MAX_PITCH_JITTER_SEMITONES,
        MAX_PITCH_JITTER_SEMITONES,
    ) as f64;
    let rate = 2.0_f64.powf(clamped / 12.0);
    if rate.is_finite() && rate > 0.0 {
        canonical_f32(rate as f32)
    } else {
        1.0
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), GranularCloudPlannerError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(GranularCloudPlannerError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_finite_in_range(
    field: &str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), GranularCloudPlannerError> {
    if !value.is_finite() {
        return Err(GranularCloudPlannerError::NonFiniteValue {
            field: field.to_owned(),
        });
    }
    if value < min || value > max {
        return Err(GranularCloudPlannerError::OutOfRange {
            field: field.to_owned(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn build_plan(
    sample_rate_hz: u32,
    window_frames: u64,
    config: CloudPlannerConfig,
) -> GranularCloudPlan {
    if config.density_hz <= 0.0 {
        return GranularCloudPlan {
            schema_version: GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION,
            sample_rate_hz,
            window_frames,
            config,
            events: Vec::new(),
            truncated_by_limit: false,
        };
    }

    let sr = sample_rate_hz as f64;
    let spacing_frames = (sr / config.density_hz as f64).max(1.0);
    let duration_samples_f = (config.grain_duration_ms as f64 * 0.001 * sr).round();
    let duration_samples = duration_samples_f.clamp(1.0, u32::MAX as f64) as u32;
    let overlap_estimate =
        ((config.density_hz as f64) * (config.grain_duration_ms as f64) * 0.001).max(1.0);
    let gain = clamp_finite_f32((1.0 / overlap_estimate.sqrt()) as f32, 1.0, 0.05, 1.0);

    let mut rng = SplitMix64::new(config.seed);
    let mut events = Vec::new();
    let mut truncated_by_limit = false;
    let mut grain_idx = 0_usize;

    loop {
        let base_start = (grain_idx as f64) * spacing_frames;
        if base_start >= window_frames as f64 {
            break;
        }
        if events.len() >= MAX_PLANNED_GRAINS {
            truncated_by_limit = true;
            break;
        }

        let jitter_fraction = if config.frozen {
            0.0
        } else {
            rng.next_bipolar_f32() * 0.15
        };
        let shifted_start = (base_start + jitter_fraction as f64 * spacing_frames)
            .round()
            .clamp(0.0, (window_frames - 1) as f64) as u64;

        let pos_delta = if config.frozen {
            0.0
        } else {
            rng.next_bipolar_f32() * config.position_spray
        };
        let read_position_norm = clamp_finite_f32(
            config.position_norm + pos_delta,
            config.position_norm,
            0.0,
            1.0,
        );

        let pitch_delta = rng.next_bipolar_f32() * config.pitch_jitter_semitones;
        let playback_rate = semitones_to_playback_rate(pitch_delta);

        let pan = clamp_finite_f32(rng.next_bipolar_f32() * config.pan_spray, 0.0, -1.0, 1.0);

        events.push(PlannedGrainEvent {
            index: grain_idx as u32,
            start_sample: shifted_start,
            duration_samples,
            read_position_norm,
            playback_rate,
            pan,
            gain,
            window_shape: config.window_shape,
        });
        grain_idx += 1;
    }

    GranularCloudPlan {
        schema_version: GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION,
        sample_rate_hz,
        window_frames,
        config,
        events,
        truncated_by_limit,
    }
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        let initial = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state: initial }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit_f32(&mut self) -> f32 {
        let upper = (self.next_u64() >> 40) as u32;
        (upper as f32) * (1.0 / 16_777_216.0)
    }

    fn next_bipolar_f32(&mut self) -> f32 {
        canonical_f32(self.next_unit_f32() * 2.0 - 1.0)
    }
}

struct Fnv1a64 {
    hash: u64,
}

impl Fnv1a64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn new() -> Self {
        Self {
            hash: Self::OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.hash ^= byte as u64;
            self.hash = self.hash.wrapping_mul(Self::PRIME);
        }
    }

    fn write_bool(&mut self, value: bool) {
        self.write_bytes(&[u8::from(value)]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_f32(&mut self, value: f32) {
        self.write_bytes(&canonical_f32(value).to_bits().to_le_bytes());
    }

    fn write_str(&mut self, value: &str) {
        self.write_u32(value.len() as u32);
        self.write_bytes(value.as_bytes());
    }

    fn finish(self) -> u64 {
        self.hash
    }
}

#[derive(Debug, Clone)]
enum JsonValue {
    Null,
    Bool(bool),
    UInt(u64),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

fn encode_config(config: &CloudPlannerConfig) -> BTreeMap<String, JsonValue> {
    let mut map = BTreeMap::new();
    map.insert(
        "density_hz".to_owned(),
        JsonValue::Number(format_f32(config.density_hz)),
    );
    map.insert("frozen".to_owned(), JsonValue::Bool(config.frozen));
    map.insert(
        "grain_duration_ms".to_owned(),
        JsonValue::Number(format_f32(config.grain_duration_ms)),
    );
    map.insert(
        "pan_spray".to_owned(),
        JsonValue::Number(format_f32(config.pan_spray)),
    );
    map.insert(
        "pitch_jitter_semitones".to_owned(),
        JsonValue::Number(format_f32(config.pitch_jitter_semitones)),
    );
    map.insert(
        "position_norm".to_owned(),
        JsonValue::Number(format_f32(config.position_norm)),
    );
    map.insert(
        "position_spray".to_owned(),
        JsonValue::Number(format_f32(config.position_spray)),
    );
    map.insert("seed".to_owned(), JsonValue::UInt(config.seed));
    map.insert(
        "window_shape".to_owned(),
        JsonValue::String(config.window_shape.as_str().to_owned()),
    );
    map
}

fn encode_event(event: &PlannedGrainEvent) -> BTreeMap<String, JsonValue> {
    let mut map = BTreeMap::new();
    map.insert(
        "duration_samples".to_owned(),
        JsonValue::UInt(event.duration_samples as u64),
    );
    map.insert("gain".to_owned(), JsonValue::Number(format_f32(event.gain)));
    map.insert("index".to_owned(), JsonValue::UInt(event.index as u64));
    map.insert("pan".to_owned(), JsonValue::Number(format_f32(event.pan)));
    map.insert(
        "playback_rate".to_owned(),
        JsonValue::Number(format_f32(event.playback_rate)),
    );
    map.insert(
        "read_position_norm".to_owned(),
        JsonValue::Number(format_f32(event.read_position_norm)),
    );
    map.insert(
        "start_sample".to_owned(),
        JsonValue::UInt(event.start_sample),
    );
    map.insert(
        "window_shape".to_owned(),
        JsonValue::String(event.window_shape.as_str().to_owned()),
    );
    map
}

fn decode_config(value: &JsonValue) -> Result<CloudPlannerConfig, GranularCloudPlannerError> {
    let map = require_object_ref(value, "config")?;
    check_exact_keys(
        map,
        &[
            "density_hz",
            "frozen",
            "grain_duration_ms",
            "pan_spray",
            "pitch_jitter_semitones",
            "position_norm",
            "position_spray",
            "seed",
            "window_shape",
        ],
        "config",
    )?;
    Ok(CloudPlannerConfig {
        seed: take_u64(map, "seed")?,
        density_hz: take_f32(map, "density_hz")?,
        grain_duration_ms: take_f32(map, "grain_duration_ms")?,
        position_norm: take_f32(map, "position_norm")?,
        position_spray: take_f32(map, "position_spray")?,
        pitch_jitter_semitones: take_f32(map, "pitch_jitter_semitones")?,
        pan_spray: take_f32(map, "pan_spray")?,
        window_shape: GrainWindowShape::parse_key(take_str(map, "window_shape")?)?,
        frozen: take_bool(map, "frozen")?,
    })
}

fn decode_event(
    value: &JsonValue,
    idx: usize,
) -> Result<PlannedGrainEvent, GranularCloudPlannerError> {
    let ctx = format!("events[{idx}]");
    let map = require_object_ref(value, &ctx)?;
    check_exact_keys(
        map,
        &[
            "duration_samples",
            "gain",
            "index",
            "pan",
            "playback_rate",
            "read_position_norm",
            "start_sample",
            "window_shape",
        ],
        &ctx,
    )?;
    Ok(PlannedGrainEvent {
        index: take_u32(map, "index")?,
        start_sample: take_u64(map, "start_sample")?,
        duration_samples: take_u32(map, "duration_samples")?,
        read_position_norm: take_f32(map, "read_position_norm")?,
        playback_rate: take_f32(map, "playback_rate")?,
        pan: take_f32(map, "pan")?,
        gain: take_f32(map, "gain")?,
        window_shape: GrainWindowShape::parse_key(take_str(map, "window_shape")?)?,
    })
}

fn format_f32(value: f32) -> String {
    let v = canonical_f32(value);
    format!("{v}")
}

fn write_json_string(value: &str, out: &mut String) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_json_value(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::UInt(u) => out.push_str(&u.to_string()),
        JsonValue::Number(n) => out.push_str(n),
        JsonValue::String(s) => write_json_string(s, out),
        JsonValue::Array(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_json_value(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            out.push('{');
            for (idx, (k, v)) in map.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_json_string(k, out);
                out.push(':');
                write_json_value(v, out);
            }
            out.push('}');
        }
    }
}

fn require_object(
    value: JsonValue,
    ctx: &str,
) -> Result<BTreeMap<String, JsonValue>, GranularCloudPlannerError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(GranularCloudPlannerError::InvalidJson {
            reason: format!("{ctx} 必须为 JSON 对象"),
        }),
    }
}

fn require_object_ref<'a>(
    value: &'a JsonValue,
    ctx: &str,
) -> Result<&'a BTreeMap<String, JsonValue>, GranularCloudPlannerError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(GranularCloudPlannerError::InvalidJson {
            reason: format!("{ctx} 必须为 JSON 对象"),
        }),
    }
}

fn check_exact_keys(
    map: &BTreeMap<String, JsonValue>,
    required: &[&str],
    ctx: &str,
) -> Result<(), GranularCloudPlannerError> {
    for &key in required {
        if !map.contains_key(key) {
            return Err(GranularCloudPlannerError::InvalidJson {
                reason: format!("{ctx} 缺少必填字段：{key}"),
            });
        }
    }
    for key in map.keys() {
        if !required.contains(&key.as_str()) {
            return Err(GranularCloudPlannerError::InvalidJson {
                reason: format!("{ctx} 存在未知字段：{key}"),
            });
        }
    }
    Ok(())
}

fn get_required<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a JsonValue, GranularCloudPlannerError> {
    map.get(key)
        .ok_or_else(|| GranularCloudPlannerError::InvalidJson {
            reason: format!("缺少必填字段：{key}"),
        })
}

fn take_u64(
    map: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<u64, GranularCloudPlannerError> {
    match get_required(map, key)? {
        JsonValue::UInt(v) => Ok(*v),
        JsonValue::Number(raw) => {
            raw.parse::<u64>()
                .map_err(|_| GranularCloudPlannerError::InvalidJson {
                    reason: format!("字段 {key} 必须为无符号整数"),
                })
        }
        _ => Err(GranularCloudPlannerError::InvalidJson {
            reason: format!("字段 {key} 必须为整数"),
        }),
    }
}

fn take_u32(
    map: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<u32, GranularCloudPlannerError> {
    let v = take_u64(map, key)?;
    u32::try_from(v).map_err(|_| GranularCloudPlannerError::InvalidJson {
        reason: format!("字段 {key} 超出 32 位无符号整数范围"),
    })
}

fn take_bool(
    map: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<bool, GranularCloudPlannerError> {
    match get_required(map, key)? {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(GranularCloudPlannerError::InvalidJson {
            reason: format!("字段 {key} 必须为布尔值"),
        }),
    }
}

fn take_str<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a str, GranularCloudPlannerError> {
    match get_required(map, key)? {
        JsonValue::String(s) => Ok(s.as_str()),
        _ => Err(GranularCloudPlannerError::InvalidJson {
            reason: format!("字段 {key} 必须为字符串"),
        }),
    }
}

fn take_f32(
    map: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<f32, GranularCloudPlannerError> {
    let raw = match get_required(map, key)? {
        JsonValue::Number(s) => s.as_str(),
        JsonValue::UInt(u) => return Ok(*u as f32),
        _ => {
            return Err(GranularCloudPlannerError::InvalidJson {
                reason: format!("字段 {key} 必须为数字"),
            });
        }
    };
    let parsed = raw
        .parse::<f32>()
        .map_err(|_| GranularCloudPlannerError::InvalidJson {
            reason: format!("字段 {key} 浮点值解析失败：{raw}"),
        })?;
    if !parsed.is_finite() {
        return Err(GranularCloudPlannerError::NonFiniteValue {
            field: key.to_owned(),
        });
    }
    Ok(canonical_f32(parsed))
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn parse_root(&mut self) -> Result<JsonValue, GranularCloudPlannerError> {
        self.skip_ws();
        let value = self.parse_value(0)?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(GranularCloudPlannerError::InvalidJson {
                reason: format!("偏移 {} 处存在多余尾部字符", self.pos),
            });
        }
        Ok(value)
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Result<u8, GranularCloudPlannerError> {
        match self.bytes.get(self.pos).copied() {
            Some(b) => {
                self.pos += 1;
                Ok(b)
            }
            None => Err(GranularCloudPlannerError::InvalidJson {
                reason: "JSON 内容意外提前结束".to_owned(),
            }),
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, GranularCloudPlannerError> {
        if depth > 64 {
            return Err(GranularCloudPlannerError::InvalidJson {
                reason: "JSON 嵌套层级超出上限".to_owned(),
            });
        }
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => {
                self.consume_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.consume_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'n') => {
                self.consume_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(GranularCloudPlannerError::InvalidJson {
                reason: format!("偏移 {} 处出现非法字符", self.pos),
            }),
            None => Err(GranularCloudPlannerError::InvalidJson {
                reason: "JSON 内容为空或意外结束".to_owned(),
            }),
        }
    }

    fn consume_literal(&mut self, literal: &[u8]) -> Result<(), GranularCloudPlannerError> {
        for &ch in literal {
            if self.next_byte()? != ch {
                return Err(GranularCloudPlannerError::InvalidJson {
                    reason: "字面量关键字无效".to_owned(),
                });
            }
        }
        Ok(())
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, GranularCloudPlannerError> {
        self.next_byte()?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(GranularCloudPlannerError::InvalidJson {
                    reason: format!("偏移 {} 处对象键名必须为字符串", self.pos),
                });
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.next_byte()? != b':' {
                return Err(GranularCloudPlannerError::InvalidJson {
                    reason: format!("偏移 {} 处缺少冒号分隔符", self.pos),
                });
            }
            let value = self.parse_value(depth)?;
            if map.insert(key.clone(), value).is_some() {
                return Err(GranularCloudPlannerError::InvalidJson {
                    reason: format!("对象存在重复键名：{key}"),
                });
            }
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b'}' => return Ok(JsonValue::Object(map)),
                _ => {
                    return Err(GranularCloudPlannerError::InvalidJson {
                        reason: format!("偏移 {} 处对象分隔符无效", self.pos),
                    });
                }
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, GranularCloudPlannerError> {
        self.next_byte()?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let value = self.parse_value(depth)?;
            items.push(value);
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b']' => return Ok(JsonValue::Array(items)),
                _ => {
                    return Err(GranularCloudPlannerError::InvalidJson {
                        reason: format!("偏移 {} 处数组分隔符无效", self.pos),
                    });
                }
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, GranularCloudPlannerError> {
        if self.next_byte()? != b'"' {
            return Err(GranularCloudPlannerError::InvalidJson {
                reason: "字符串缺少起始双引号".to_owned(),
            });
        }
        let mut out = String::new();
        let mut buf = Vec::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'"' => {
                    flush_utf8(&mut buf, &mut out)?;
                    return Ok(out);
                }
                b'\\' => {
                    flush_utf8(&mut buf, &mut out)?;
                    let esc = self.next_byte()?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.next_byte()? != b'\\' || self.next_byte()? != b'u' {
                                    return Err(GranularCloudPlannerError::InvalidJson {
                                        reason: "Unicode 代理项缺少低位转义".to_owned(),
                                    });
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(GranularCloudPlannerError::InvalidJson {
                                        reason: "Unicode 低位代理项范围无效".to_owned(),
                                    });
                                }
                                let combined = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                let ch = char::from_u32(combined).ok_or_else(|| {
                                    GranularCloudPlannerError::InvalidJson {
                                        reason: "Unicode 码点无效".to_owned(),
                                    }
                                })?;
                                out.push(ch);
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err(GranularCloudPlannerError::InvalidJson {
                                    reason: "孤立的 Unicode 低位代理项无效".to_owned(),
                                });
                            } else {
                                let ch = char::from_u32(code as u32).ok_or_else(|| {
                                    GranularCloudPlannerError::InvalidJson {
                                        reason: "Unicode 码点无效".to_owned(),
                                    }
                                })?;
                                out.push(ch);
                            }
                        }
                        _ => {
                            return Err(GranularCloudPlannerError::InvalidJson {
                                reason: "字符串转义序列无效".to_owned(),
                            });
                        }
                    }
                }
                c if c < 0x20 => {
                    return Err(GranularCloudPlannerError::InvalidJson {
                        reason: "字符串包含未转义的控制字符".to_owned(),
                    });
                }
                c => buf.push(c),
            }
        }
        Err(GranularCloudPlannerError::InvalidJson {
            reason: "字符串缺少结束双引号".to_owned(),
        })
    }

    fn parse_hex4(&mut self) -> Result<u16, GranularCloudPlannerError> {
        let mut value = 0_u16;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => {
                    return Err(GranularCloudPlannerError::InvalidJson {
                        reason: "Unicode 转义包含非十六进制字符".to_owned(),
                    });
                }
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<JsonValue, GranularCloudPlannerError> {
        let start = self.pos;
        let mut is_negative = false;
        let mut has_frac_or_exp = false;
        if self.peek() == Some(b'-') {
            is_negative = true;
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(GranularCloudPlannerError::InvalidJson {
                    reason: format!("偏移 {} 处数字格式无效", self.pos),
                });
            }
        }
        if self.peek() == Some(b'.') {
            has_frac_or_exp = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(GranularCloudPlannerError::InvalidJson {
                    reason: "数字小数点后必须跟随数字".to_owned(),
                });
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            has_frac_or_exp = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(GranularCloudPlannerError::InvalidJson {
                    reason: "数字指数部分必须跟随数字".to_owned(),
                });
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| {
            GranularCloudPlannerError::InvalidJson {
                reason: "数字字段不是合法 UTF-8 文本".to_owned(),
            }
        })?;
        if !is_negative && !has_frac_or_exp {
            if let Ok(u) = slice.parse::<u64>() {
                return Ok(JsonValue::UInt(u));
            }
        }
        Ok(JsonValue::Number(slice.to_owned()))
    }
}

fn flush_utf8(buf: &mut Vec<u8>, out: &mut String) -> Result<(), GranularCloudPlannerError> {
    if !buf.is_empty() {
        let s = std::str::from_utf8(buf).map_err(|_| GranularCloudPlannerError::InvalidJson {
            reason: "字符串包含非法 UTF-8 字节序列".to_owned(),
        })?;
        out.push_str(s);
        buf.clear();
    }
    Ok(())
}

#[cfg(test)]
mod tests;
