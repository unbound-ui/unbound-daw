use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_LEVEL_MDB: i32 = -96_000;
const MAX_LEVEL_MDB: i32 = 12_000;
const MIN_TRIM_MDB: i32 = -60_000;
const MAX_TRIM_MDB: i32 = 12_000;
const MIN_DIM_MDB: i32 = -40_000;
const MAX_DIM_MDB: i32 = 0;
const MIN_CEILING_MDB: i32 = -24_000;
const MAX_CEILING_MDB: i32 = 0;
const MAX_BLEND_PERMILLE: u16 = 1_000;
const MAX_PAN_PERMILLE: i16 = 1_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS_CAP: usize = 1;
const MAX_CHANNELS_CAP: usize = 128;
const DENORMAL_THRESHOLD: f32 = 1.0e-30_f32;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const SQRT_HALF: f32 = core::f32::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueMonitorSource {
    CueOnly,
    MasterOnly,
    CueMasterBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueChannelMode {
    Stereo,
    MonoSum,
    LeftToBoth,
    RightToBoth,
    SideOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuePflTapPoint {
    PreFader,
    PostFader,
    PostPan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueSoloBehavior {
    Exclusive,
    Additive,
    Momentary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueOutputRouteState {
    Active,
    Muted,
    Dimmed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CuePrelistenError {
    InvalidBusId(String),
    InvalidChannelId(String),
    ChannelLimitExceeded {
        max_channels: usize,
    },
    GainOutOfRange {
        field: &'static str,
        value_mdb: i32,
        min_mdb: i32,
        max_mdb: i32,
    },
    BlendOutOfRange {
        value_permille: u16,
    },
    PanOutOfRange {
        channel_id: String,
        value_permille: i16,
    },
    DimAttenuationOutOfRange {
        value_mdb: i32,
    },
    SampleRateInvalid {
        sample_rate_hz: u32,
    },
    ChannelCapacityInvalid {
        max_channels: usize,
    },
    FrameMismatch {
        channel_id: String,
        expected: usize,
        actual: usize,
    },
    ChannelNotFound(String),
}

impl fmt::Display for CuePrelistenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBusId(id) => write!(f, "预听总线标识无效：{id}"),
            Self::InvalidChannelId(id) => write!(f, "预听通道标识无效：{id}"),
            Self::ChannelLimitExceeded { max_channels } => {
                write!(f, "预听通道数量超出上限：{max_channels}")
            }
            Self::GainOutOfRange {
                field,
                value_mdb,
                min_mdb,
                max_mdb,
            } => write!(
                f,
                "电平参数超出范围（{field}）：当前 {value_mdb} mdB，允许范围 [{min_mdb}, {max_mdb}] mdB"
            ),
            Self::BlendOutOfRange { value_permille } => {
                write!(
                    f,
                    "Cue/Master 混合比例超出范围：当前 {value_permille}‰，允许范围 [0, 1000]‰"
                )
            }
            Self::PanOutOfRange {
                channel_id,
                value_permille,
            } => write!(
                f,
                "通道声像参数超出范围（{channel_id}）：当前 {value_permille}‰，允许范围 [-1000, 1000]‰"
            ),
            Self::DimAttenuationOutOfRange { value_mdb } => {
                write!(
                    f,
                    "Dim 衰减量超出范围：当前 {value_mdb} mdB，允许范围 [-40000, 0] mdB"
                )
            }
            Self::SampleRateInvalid { sample_rate_hz } => {
                write!(f, "采样率超出支持范围：{sample_rate_hz} Hz")
            }
            Self::ChannelCapacityInvalid { max_channels } => {
                write!(f, "预听通道容量配置无效：{max_channels}，允许范围 [1, 128]")
            }
            Self::FrameMismatch {
                channel_id,
                expected,
                actual,
            } => write!(
                f,
                "音频帧长度不一致（{channel_id}）：期望 {expected} 帧，实际 {actual} 帧"
            ),
            Self::ChannelNotFound(id) => write!(f, "未找到指定的预听通道：{id}"),
        }
    }
}

impl std::error::Error for CuePrelistenError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

impl StereoFrame {
    pub fn silence() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn new(left: f32, right: f32) -> Self {
        Self { left, right }
    }

    pub fn sanitize(&self) -> (Self, usize) {
        let mut count = 0_usize;
        let left = sanitize_sample(self.left, &mut count);
        let right = sanitize_sample(self.right, &mut count);
        (Self { left, right }, count)
    }

    pub fn peak_abs(&self) -> f32 {
        let l = self.left.abs();
        let r = self.right.abs();
        if l >= r { l } else { r }
    }

    pub fn peak_mdb(&self) -> i32 {
        linear_to_mdb(self.peak_abs())
    }
}

fn sanitize_sample(sample: f32, count: &mut usize) -> f32 {
    if !sample.is_finite() || (sample != 0.0 && sample.abs() < DENORMAL_THRESHOLD) {
        *count += 1;
        0.0
    } else {
        sample
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueChannelTap {
    pub channel_id: String,
    pub enabled: bool,
    pub tap_point: CuePflTapPoint,
    pub gain_mdb: i32,
    pub pan_permille: i16,
    pub solo_armed: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueOutputConfig {
    pub bus_id: String,
    pub sample_rate_hz: u32,
    pub monitor_source: CueMonitorSource,
    pub channel_mode: CueChannelMode,
    pub solo_behavior: CueSoloBehavior,
    pub cue_level_mdb: i32,
    pub master_level_mdb: i32,
    pub cue_master_blend_permille: u16,
    pub headphone_trim_mdb: i32,
    pub dim_attenuation_mdb: i32,
    pub limiter_ceiling_mdb: i32,
    pub route_state: CueOutputRouteState,
    pub mono_auto_on_single_tap: bool,
    pub max_prelisten_channels: usize,
}

impl Default for CueOutputConfig {
    fn default() -> Self {
        Self {
            bus_id: String::from("cue-hp-main"),
            sample_rate_hz: 48_000,
            monitor_source: CueMonitorSource::CueMasterBlend,
            channel_mode: CueChannelMode::Stereo,
            solo_behavior: CueSoloBehavior::Exclusive,
            cue_level_mdb: 0,
            master_level_mdb: 0,
            cue_master_blend_permille: 500,
            headphone_trim_mdb: 0,
            dim_attenuation_mdb: -12_000,
            limiter_ceiling_mdb: -1_000,
            route_state: CueOutputRouteState::Active,
            mono_auto_on_single_tap: false,
            max_prelisten_channels: 32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CueBusTelemetry {
    pub effective_cue_gain_linear: f32,
    pub effective_master_gain_linear: f32,
    pub headphone_peak_mdb: i32,
    pub master_peak_mdb: i32,
    pub active_cue_channel_count: usize,
    pub mono_engaged: bool,
    pub dim_engaged: bool,
    pub limiter_reduction_mdb: i32,
    pub sanitized_non_finite_count: usize,
    pub route_state: CueOutputRouteState,
}

impl Default for CueBusTelemetry {
    fn default() -> Self {
        Self {
            effective_cue_gain_linear: 0.0,
            effective_master_gain_linear: 0.0,
            headphone_peak_mdb: MIN_LEVEL_MDB,
            master_peak_mdb: MIN_LEVEL_MDB,
            active_cue_channel_count: 0,
            mono_engaged: false,
            dim_engaged: false,
            limiter_reduction_mdb: 0,
            sanitized_non_finite_count: 0,
            route_state: CueOutputRouteState::Active,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CueMixResult {
    pub headphone: StereoFrame,
    pub master_passthrough: StereoFrame,
    pub telemetry: CueBusTelemetry,
}

pub fn mdb_to_linear(mdb: i32) -> f32 {
    if mdb <= MIN_LEVEL_MDB {
        return 0.0;
    }
    let db = (mdb as f32) * 0.001_f32;
    10.0_f32.powf(db * 0.05_f32)
}

pub fn linear_to_mdb(linear: f32) -> i32 {
    if !linear.is_finite() || linear <= 0.0 {
        return MIN_LEVEL_MDB;
    }
    let db = 20.0_f32 * linear.log10();
    let mdb = (db * 1_000.0_f32).round();
    if mdb <= MIN_LEVEL_MDB as f32 {
        MIN_LEVEL_MDB
    } else if mdb >= MAX_LEVEL_MDB as f32 {
        MAX_LEVEL_MDB
    } else {
        mdb as i32
    }
}

pub fn equal_power_blend_gains(blend_permille: u16) -> (f32, f32) {
    let clamped = if blend_permille > MAX_BLEND_PERMILLE {
        MAX_BLEND_PERMILLE
    } else {
        blend_permille
    };
    let ratio = (clamped as f32) / (MAX_BLEND_PERMILLE as f32);
    let angle = ratio * HALF_PI;
    (angle.cos(), angle.sin())
}

pub fn apply_channel_mode(frame: StereoFrame, mode: CueChannelMode) -> StereoFrame {
    match mode {
        CueChannelMode::Stereo => frame,
        CueChannelMode::MonoSum => {
            let sum = (frame.left + frame.right) * SQRT_HALF;
            StereoFrame::new(sum, sum)
        }
        CueChannelMode::LeftToBoth => StereoFrame::new(frame.left, frame.left),
        CueChannelMode::RightToBoth => StereoFrame::new(frame.right, frame.right),
        CueChannelMode::SideOnly => {
            let side = (frame.left - frame.right) * 0.5_f32;
            StereoFrame::new(side, -side)
        }
    }
}

pub fn apply_safety_limiter(frame: StereoFrame, ceiling_mdb: i32) -> (StereoFrame, i32) {
    let ceiling_linear = mdb_to_linear(ceiling_mdb);
    let peak = frame.peak_abs();
    if peak <= ceiling_linear || ceiling_linear <= 0.0 {
        return (frame, 0);
    }
    let scale = ceiling_linear / peak;
    let reduction_mdb = linear_to_mdb(scale);
    (
        StereoFrame::new(frame.left * scale, frame.right * scale),
        reduction_mdb,
    )
}

fn validate_gain_range(
    field: &'static str,
    value_mdb: i32,
    min_mdb: i32,
    max_mdb: i32,
) -> Result<(), CuePrelistenError> {
    if value_mdb < min_mdb || value_mdb > max_mdb {
        return Err(CuePrelistenError::GainOutOfRange {
            field,
            value_mdb,
            min_mdb,
            max_mdb,
        });
    }
    Ok(())
}

fn is_valid_id(raw: &str) -> bool {
    !raw.is_empty() && raw.chars().all(|c| !c.is_whitespace())
}

fn pan_gains(pan_permille: i16) -> (f32, f32) {
    let clamped = pan_permille.clamp(-MAX_PAN_PERMILLE, MAX_PAN_PERMILLE);
    let normalized = ((clamped as f32) + (MAX_PAN_PERMILLE as f32)) / 2_000.0_f32;
    let angle = normalized * HALF_PI;
    (angle.cos(), angle.sin())
}

#[derive(Debug, Clone)]
pub struct CuePrelistenBus {
    config: CueOutputConfig,
    channels: BTreeMap<String, CueChannelTap>,
    solo_order: BTreeSet<String>,
    last_telemetry: CueBusTelemetry,
}

impl CuePrelistenBus {
    pub fn validate_config(config: &CueOutputConfig) -> Result<(), CuePrelistenError> {
        if !is_valid_id(&config.bus_id) {
            return Err(CuePrelistenError::InvalidBusId(config.bus_id.clone()));
        }
        if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CuePrelistenError::SampleRateInvalid {
                sample_rate_hz: config.sample_rate_hz,
            });
        }
        if config.max_prelisten_channels < MIN_CHANNELS_CAP
            || config.max_prelisten_channels > MAX_CHANNELS_CAP
        {
            return Err(CuePrelistenError::ChannelCapacityInvalid {
                max_channels: config.max_prelisten_channels,
            });
        }
        validate_gain_range(
            "cue_level_mdb",
            config.cue_level_mdb,
            MIN_LEVEL_MDB,
            MAX_LEVEL_MDB,
        )?;
        validate_gain_range(
            "master_level_mdb",
            config.master_level_mdb,
            MIN_LEVEL_MDB,
            MAX_LEVEL_MDB,
        )?;
        validate_gain_range(
            "headphone_trim_mdb",
            config.headphone_trim_mdb,
            MIN_TRIM_MDB,
            MAX_TRIM_MDB,
        )?;
        validate_gain_range(
            "limiter_ceiling_mdb",
            config.limiter_ceiling_mdb,
            MIN_CEILING_MDB,
            MAX_CEILING_MDB,
        )?;
        if config.cue_master_blend_permille > MAX_BLEND_PERMILLE {
            return Err(CuePrelistenError::BlendOutOfRange {
                value_permille: config.cue_master_blend_permille,
            });
        }
        if config.dim_attenuation_mdb < MIN_DIM_MDB || config.dim_attenuation_mdb > MAX_DIM_MDB {
            return Err(CuePrelistenError::DimAttenuationOutOfRange {
                value_mdb: config.dim_attenuation_mdb,
            });
        }
        Ok(())
    }

    pub fn new(config: CueOutputConfig) -> Result<Self, CuePrelistenError> {
        Self::validate_config(&config)?;
        let route_state = config.route_state;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            solo_order: BTreeSet::new(),
            last_telemetry: CueBusTelemetry {
                route_state,
                ..CueBusTelemetry::default()
            },
        })
    }

    pub fn config(&self) -> &CueOutputConfig {
        &self.config
    }

    pub fn channels(&self) -> &BTreeMap<String, CueChannelTap> {
        &self.channels
    }

    pub fn active_channel_ids(&self) -> BTreeSet<String> {
        let has_solo = !self.solo_order.is_empty();
        self.channels
            .iter()
            .filter(|(id, tap)| tap.enabled && (!has_solo || self.solo_order.contains(*id)))
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn last_telemetry(&self) -> &CueBusTelemetry {
        &self.last_telemetry
    }

    pub fn is_master_isolated_from_cue(&self) -> bool {
        true
    }

    pub fn upsert_channel(&mut self, tap: CueChannelTap) -> Result<(), CuePrelistenError> {
        if !is_valid_id(&tap.channel_id) {
            return Err(CuePrelistenError::InvalidChannelId(tap.channel_id));
        }
        if !self.channels.contains_key(&tap.channel_id)
            && self.channels.len() >= self.config.max_prelisten_channels
        {
            return Err(CuePrelistenError::ChannelLimitExceeded {
                max_channels: self.config.max_prelisten_channels,
            });
        }
        validate_gain_range(
            "channel_gain_mdb",
            tap.gain_mdb,
            MIN_LEVEL_MDB,
            MAX_LEVEL_MDB,
        )?;
        if tap.pan_permille < -MAX_PAN_PERMILLE || tap.pan_permille > MAX_PAN_PERMILLE {
            return Err(CuePrelistenError::PanOutOfRange {
                channel_id: tap.channel_id,
                value_permille: tap.pan_permille,
            });
        }
        let id = tap.channel_id.clone();
        let solo_armed = tap.solo_armed;
        self.channels.insert(id.clone(), tap);
        if solo_armed {
            self.apply_solo_insert(&id);
        } else {
            self.solo_order.remove(&id);
        }
        Ok(())
    }

    pub fn remove_channel(&mut self, channel_id: &str) -> Result<CueChannelTap, CuePrelistenError> {
        self.solo_order.remove(channel_id);
        self.channels
            .remove(channel_id)
            .ok_or_else(|| CuePrelistenError::ChannelNotFound(channel_id.to_owned()))
    }

    pub fn set_channel_enabled(
        &mut self,
        channel_id: &str,
        enabled: bool,
    ) -> Result<(), CuePrelistenError> {
        let tap = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| CuePrelistenError::ChannelNotFound(channel_id.to_owned()))?;
        tap.enabled = enabled;
        Ok(())
    }

    pub fn set_channel_solo(
        &mut self,
        channel_id: &str,
        solo: bool,
    ) -> Result<(), CuePrelistenError> {
        if !self.channels.contains_key(channel_id) {
            return Err(CuePrelistenError::ChannelNotFound(channel_id.to_owned()));
        }
        if solo {
            self.apply_solo_insert(channel_id);
        } else {
            self.solo_order.remove(channel_id);
            if let Some(tap) = self.channels.get_mut(channel_id) {
                tap.solo_armed = false;
            }
        }
        Ok(())
    }

    fn apply_solo_insert(&mut self, channel_id: &str) {
        if self.config.solo_behavior == CueSoloBehavior::Exclusive {
            let previous: Vec<String> = self.solo_order.iter().cloned().collect();
            for prev_id in previous {
                if prev_id != channel_id {
                    self.solo_order.remove(&prev_id);
                    if let Some(prev_tap) = self.channels.get_mut(&prev_id) {
                        prev_tap.solo_armed = false;
                    }
                }
            }
        }
        self.solo_order.insert(channel_id.to_owned());
        if let Some(tap) = self.channels.get_mut(channel_id) {
            tap.solo_armed = true;
        }
    }

    pub fn clear_all_solo(&mut self) {
        self.solo_order.clear();
        for tap in self.channels.values_mut() {
            tap.solo_armed = false;
        }
    }

    pub fn set_monitor_source(&mut self, source: CueMonitorSource) {
        self.config.monitor_source = source;
    }

    pub fn set_channel_mode(&mut self, mode: CueChannelMode) {
        self.config.channel_mode = mode;
    }

    pub fn toggle_mono(&mut self) {
        self.config.channel_mode = match self.config.channel_mode {
            CueChannelMode::MonoSum => CueChannelMode::Stereo,
            CueChannelMode::Stereo
            | CueChannelMode::LeftToBoth
            | CueChannelMode::RightToBoth
            | CueChannelMode::SideOnly => CueChannelMode::MonoSum,
        };
    }

    pub fn set_cue_level_mdb(&mut self, level_mdb: i32) -> Result<(), CuePrelistenError> {
        validate_gain_range("cue_level_mdb", level_mdb, MIN_LEVEL_MDB, MAX_LEVEL_MDB)?;
        self.config.cue_level_mdb = level_mdb;
        Ok(())
    }

    pub fn set_master_level_mdb(&mut self, level_mdb: i32) -> Result<(), CuePrelistenError> {
        validate_gain_range("master_level_mdb", level_mdb, MIN_LEVEL_MDB, MAX_LEVEL_MDB)?;
        self.config.master_level_mdb = level_mdb;
        Ok(())
    }

    pub fn set_blend_permille(&mut self, blend_permille: u16) -> Result<(), CuePrelistenError> {
        if blend_permille > MAX_BLEND_PERMILLE {
            return Err(CuePrelistenError::BlendOutOfRange {
                value_permille: blend_permille,
            });
        }
        self.config.cue_master_blend_permille = blend_permille;
        Ok(())
    }

    pub fn set_headphone_trim_mdb(&mut self, trim_mdb: i32) -> Result<(), CuePrelistenError> {
        validate_gain_range("headphone_trim_mdb", trim_mdb, MIN_TRIM_MDB, MAX_TRIM_MDB)?;
        self.config.headphone_trim_mdb = trim_mdb;
        Ok(())
    }

    pub fn set_dim_attenuation_mdb(&mut self, dim_mdb: i32) -> Result<(), CuePrelistenError> {
        if dim_mdb < MIN_DIM_MDB || dim_mdb > MAX_DIM_MDB {
            return Err(CuePrelistenError::DimAttenuationOutOfRange { value_mdb: dim_mdb });
        }
        self.config.dim_attenuation_mdb = dim_mdb;
        Ok(())
    }

    pub fn set_route_state(&mut self, state: CueOutputRouteState) {
        self.config.route_state = state;
    }

    pub fn mix_frame(
        &mut self,
        master_in: StereoFrame,
        cue_inputs: &BTreeMap<String, StereoFrame>,
    ) -> Result<CueMixResult, CuePrelistenError> {
        let (clean_master, mut sanitized_count) = master_in.sanitize();
        let active_ids = self.active_channel_ids();
        let active_count = active_ids.len();

        let mut cue_sum_left = 0.0_f32;
        let mut cue_sum_right = 0.0_f32;
        for id in &active_ids {
            if let (Some(tap), Some(raw_frame)) = (self.channels.get(id), cue_inputs.get(id)) {
                let (clean_ch, ch_sanitized) = raw_frame.sanitize();
                sanitized_count += ch_sanitized;
                let ch_gain = mdb_to_linear(tap.gain_mdb);
                let (pan_l, pan_r) = pan_gains(tap.pan_permille);
                cue_sum_left += clean_ch.left * ch_gain * pan_l;
                cue_sum_right += clean_ch.right * ch_gain * pan_r;
            }
        }

        let (blend_master, blend_cue) = match self.config.monitor_source {
            CueMonitorSource::CueOnly => (0.0_f32, 1.0_f32),
            CueMonitorSource::MasterOnly => (1.0_f32, 0.0_f32),
            CueMonitorSource::CueMasterBlend => {
                equal_power_blend_gains(self.config.cue_master_blend_permille)
            }
        };

        let dim_engaged = self.config.route_state == CueOutputRouteState::Dimmed;
        let dim_gain = if dim_engaged {
            mdb_to_linear(self.config.dim_attenuation_mdb)
        } else {
            1.0_f32
        };
        let trim_gain = mdb_to_linear(self.config.headphone_trim_mdb);

        let (eff_master_gain, eff_cue_gain) = if self.config.route_state
            == CueOutputRouteState::Muted
        {
            (0.0_f32, 0.0_f32)
        } else {
            (
                mdb_to_linear(self.config.master_level_mdb) * blend_master * trim_gain * dim_gain,
                mdb_to_linear(self.config.cue_level_mdb) * blend_cue * trim_gain * dim_gain,
            )
        };

        let raw_hp = StereoFrame::new(
            clean_master.left * eff_master_gain + cue_sum_left * eff_cue_gain,
            clean_master.right * eff_master_gain + cue_sum_right * eff_cue_gain,
        );

        let effective_mode = if self.config.mono_auto_on_single_tap && active_count == 1 {
            CueChannelMode::MonoSum
        } else {
            self.config.channel_mode
        };
        let mono_engaged = effective_mode == CueChannelMode::MonoSum;
        let mode_hp = apply_channel_mode(raw_hp, effective_mode);
        let (limited_hp, limiter_reduction_mdb) =
            apply_safety_limiter(mode_hp, self.config.limiter_ceiling_mdb);
        let (final_hp, hp_sanitized) = limited_hp.sanitize();
        sanitized_count += hp_sanitized;

        let telemetry = CueBusTelemetry {
            effective_cue_gain_linear: eff_cue_gain,
            effective_master_gain_linear: eff_master_gain,
            headphone_peak_mdb: final_hp.peak_mdb(),
            master_peak_mdb: clean_master.peak_mdb(),
            active_cue_channel_count: active_count,
            mono_engaged,
            dim_engaged,
            limiter_reduction_mdb,
            sanitized_non_finite_count: sanitized_count,
            route_state: self.config.route_state,
        };
        self.last_telemetry = telemetry;

        Ok(CueMixResult {
            headphone: final_hp,
            master_passthrough: clean_master,
            telemetry,
        })
    }

    pub fn mix_block(
        &mut self,
        master_block: &[StereoFrame],
        cue_blocks: &BTreeMap<String, Vec<StereoFrame>>,
    ) -> Result<Vec<CueMixResult>, CuePrelistenError> {
        let frame_count = master_block.len();
        for (id, block) in cue_blocks {
            if block.len() != frame_count {
                return Err(CuePrelistenError::FrameMismatch {
                    channel_id: id.clone(),
                    expected: frame_count,
                    actual: block.len(),
                });
            }
        }
        let mut results = Vec::with_capacity(frame_count);
        let mut frame_inputs = BTreeMap::new();
        for (idx, master_frame) in master_block.iter().enumerate() {
            frame_inputs.clear();
            for (id, block) in cue_blocks {
                frame_inputs.insert(id.clone(), block[idx]);
            }
            let mixed = self.mix_frame(*master_frame, &frame_inputs)?;
            results.push(mixed);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests;
