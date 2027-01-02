use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfaderBus {
    Bypass,
    BusA,
    BusB,
}

impl CrossfaderBus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "直通绕过",
            Self::BusA => "A 组推子",
            Self::BusB => "B 组推子",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfaderCurveKind {
    EqualPower,
    Linear,
    SharpCut,
    SmoothDip,
    ConstantPowerS,
    MorphBlend,
}

impl CrossfaderCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率曲线",
            Self::Linear => "线性交叉",
            Self::SharpCut => "快速切入",
            Self::SmoothDip => "中点衰减",
            Self::ConstantPowerS => "S 型等功率",
            Self::MorphBlend => "混合变形曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HotSwitchMode {
    Immediate,
    QuantizedBeat,
    RampCrossfade,
}

impl HotSwitchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即切换",
            Self::QuantizedBeat => "拍点量化切换",
            Self::RampCrossfade => "平滑斜坡热切",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfaderMorphConfig {
    pub position: f64,
    pub primary_curve: CrossfaderCurveKind,
    pub secondary_curve: CrossfaderCurveKind,
    pub morph_alpha: f64,
    pub cut_threshold: f64,
    pub center_dip_db: f64,
    pub steepness: f64,
    pub reverse_polarity: bool,
    pub max_ramp_ms: f64,
    pub sample_rate_hz: u32,
}

impl CrossfaderMorphConfig {
    pub fn default_live() -> Self {
        Self {
            position: 0.5,
            primary_curve: CrossfaderCurveKind::EqualPower,
            secondary_curve: CrossfaderCurveKind::SharpCut,
            morph_alpha: 0.0,
            cut_threshold: 0.08,
            center_dip_db: 6.0,
            steepness: 1.5,
            reverse_polarity: false,
            max_ramp_ms: 250.0,
            sample_rate_hz: 48_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfaderGains {
    pub gain_a: f64,
    pub gain_b: f64,
    pub bypass_gain: f64,
    pub energy_sum: f64,
    pub linear_sum: f64,
    pub peak_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAssignRecord {
    pub channel_id: u32,
    pub assigned_bus: CrossfaderBus,
    pub previous_bus: CrossfaderBus,
    pub pending_bus: Option<CrossfaderBus>,
    pub pending_remaining_samples: u64,
    pub active_ramp_total_samples: u64,
    pub active_ramp_elapsed_samples: u64,
    pub transition_active: bool,
    pub locked: bool,
    pub gain_a: f64,
    pub gain_b: f64,
    pub bypass_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotSwitchRequest {
    pub channel_id: u32,
    pub target_bus: CrossfaderBus,
    pub mode: HotSwitchMode,
    pub ramp_ms: f64,
    pub quantize_samples: u64,
    pub force_unlock: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotSwitchPlan {
    pub channel_id: u32,
    pub from_bus: CrossfaderBus,
    pub to_bus: CrossfaderBus,
    pub mode: HotSwitchMode,
    pub delay_samples: u64,
    pub ramp_samples: u64,
    pub estimated_click_risk_db: f64,
    pub immediate_apply: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfaderAssignAuditEntry {
    pub sequence: u64,
    pub channel_id: u32,
    pub from_bus: CrossfaderBus,
    pub to_bus: CrossfaderBus,
    pub mode: HotSwitchMode,
    pub ramp_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfaderSpecSummary {
    pub channel_count: usize,
    pub bus_a_count: usize,
    pub bus_b_count: usize,
    pub bypass_count: usize,
    pub locked_count: usize,
    pub transitioning_count: usize,
    pub effective_gains: CrossfaderGains,
    pub active_curve_label: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CrossfaderSpecError {
    InvalidPosition(f64),
    NonFiniteParameter(&'static str),
    InvalidMorphAlpha(f64),
    InvalidCutThreshold(f64),
    InvalidCenterDipDb(f64),
    InvalidSteepness(f64),
    InvalidSampleRate(u32),
    InvalidRampMs { value: f64, max_ms: f64 },
    InvalidQuantizeSamples(u64),
    ChannelNotFound(u32),
    DuplicateChannel(u32),
    ChannelLimitExceeded { limit: usize },
    ChannelLocked(u32),
}

impl fmt::Display for CrossfaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPosition(v) => {
                write!(f, "交叉推子位置超出范围 [0.0, 1.0]：{}", v)
            }
            Self::NonFiniteParameter(name) => {
                write!(f, "参数 {} 必须为有限数值", name)
            }
            Self::InvalidMorphAlpha(v) => {
                write!(f, "曲线变形系数超出范围 [0.0, 1.0]：{}", v)
            }
            Self::InvalidCutThreshold(v) => {
                write!(f, "切入阈值超出范围 (0.0, 0.45]：{}", v)
            }
            Self::InvalidCenterDipDb(v) => {
                write!(f, "中点衰减分贝超出范围 [0.0, 24.0]：{}", v)
            }
            Self::InvalidSteepness(v) => {
                write!(f, "曲线陡峭度超出范围 [0.25, 8.0]：{}", v)
            }
            Self::InvalidSampleRate(sr) => {
                write!(f, "采样率必须大于 0 Hz 且不超过 384000 Hz：{}", sr)
            }
            Self::InvalidRampMs { value, max_ms } => {
                write!(
                    f,
                    "热切换斜坡时长超出范围 [0.0, {}] 毫秒：{}",
                    max_ms, value
                )
            }
            Self::InvalidQuantizeSamples(n) => {
                write!(f, "量化延迟采样数必须大于 0：{}", n)
            }
            Self::ChannelNotFound(id) => {
                write!(f, "未找到指定通道编号：{}", id)
            }
            Self::DuplicateChannel(id) => {
                write!(f, "通道编号已存在，禁止重复注册：{}", id)
            }
            Self::ChannelLimitExceeded { limit } => {
                write!(f, "已超出通道注册上限：{}", limit)
            }
            Self::ChannelLocked(id) => {
                write!(f, "通道 {} 已锁定，禁止变更分配", id)
            }
        }
    }
}

impl std::error::Error for CrossfaderSpecError {}

fn default_max_channels() -> usize {
    256
}

fn default_max_audit_entries() -> usize {
    512
}

fn clamp_unit(v: f64) -> f64 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn validate_unit_param(name: &'static str, v: f64) -> Result<f64, CrossfaderSpecError> {
    if !v.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteParameter(name));
    }
    if !(0.0..=1.0).contains(&v) {
        return match name {
            "position" => Err(CrossfaderSpecError::InvalidPosition(v)),
            _ => Err(CrossfaderSpecError::InvalidMorphAlpha(v)),
        };
    }
    Ok(v)
}

pub fn validate_config(config: &CrossfaderMorphConfig) -> Result<(), CrossfaderSpecError> {
    validate_unit_param("position", config.position)?;
    validate_unit_param("morph_alpha", config.morph_alpha)?;

    if !config.cut_threshold.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteParameter("cut_threshold"));
    }
    if config.cut_threshold <= 0.0 || config.cut_threshold > 0.45 {
        return Err(CrossfaderSpecError::InvalidCutThreshold(
            config.cut_threshold,
        ));
    }

    if !config.center_dip_db.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteParameter("center_dip_db"));
    }
    if !(0.0..=24.0).contains(&config.center_dip_db) {
        return Err(CrossfaderSpecError::InvalidCenterDipDb(
            config.center_dip_db,
        ));
    }

    if !config.steepness.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteParameter("steepness"));
    }
    if !(0.25..=8.0).contains(&config.steepness) {
        return Err(CrossfaderSpecError::InvalidSteepness(config.steepness));
    }

    if !config.max_ramp_ms.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteParameter("max_ramp_ms"));
    }
    if config.max_ramp_ms <= 0.0 || config.max_ramp_ms > 5_000.0 {
        return Err(CrossfaderSpecError::InvalidRampMs {
            value: config.max_ramp_ms,
            max_ms: 5_000.0,
        });
    }

    if config.sample_rate_hz == 0 || config.sample_rate_hz > 384_000 {
        return Err(CrossfaderSpecError::InvalidSampleRate(
            config.sample_rate_hz,
        ));
    }

    Ok(())
}

pub fn evaluate_single_curve(
    position: f64,
    curve: CrossfaderCurveKind,
    cut_threshold: f64,
    center_dip_db: f64,
    steepness: f64,
) -> Result<(f64, f64), CrossfaderSpecError> {
    let t = validate_unit_param("position", position)?;
    if !cut_threshold.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteParameter("cut_threshold"));
    }
    if cut_threshold <= 0.0 || cut_threshold > 0.45 {
        return Err(CrossfaderSpecError::InvalidCutThreshold(cut_threshold));
    }
    if !center_dip_db.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteParameter("center_dip_db"));
    }
    if !(0.0..=24.0).contains(&center_dip_db) {
        return Err(CrossfaderSpecError::InvalidCenterDipDb(center_dip_db));
    }
    if !steepness.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteParameter("steepness"));
    }
    if !(0.25..=8.0).contains(&steepness) {
        return Err(CrossfaderSpecError::InvalidSteepness(steepness));
    }

    let (ga, gb) = match curve {
        CrossfaderCurveKind::EqualPower | CrossfaderCurveKind::MorphBlend => {
            let theta = t * FRAC_PI_2;
            (theta.cos(), theta.sin())
        }
        CrossfaderCurveKind::Linear => (1.0 - t, t),
        CrossfaderCurveKind::SharpCut => {
            let ga = if t >= 1.0 - cut_threshold {
                let u = (1.0 - t) / cut_threshold;
                clamp_unit(u.powf(1.0 / steepness))
            } else {
                1.0
            };
            let gb = if t <= cut_threshold {
                let u = t / cut_threshold;
                clamp_unit(u.powf(1.0 / steepness))
            } else {
                1.0
            };
            (ga, gb)
        }
        CrossfaderCurveKind::SmoothDip => {
            let theta = t * FRAC_PI_2;
            let dip_min = db_to_linear(-center_dip_db);
            let center_bell = (4.0 * t * (1.0 - t)).clamp(0.0, 1.0);
            let atten = 1.0 - center_bell * (1.0 - dip_min);
            (theta.cos() * atten, theta.sin() * atten)
        }
        CrossfaderCurveKind::ConstantPowerS => {
            let shaped = t * t * (3.0 - 2.0 * t);
            let theta = shaped * FRAC_PI_2;
            (theta.cos(), theta.sin())
        }
    };

    Ok((clamp_unit(ga), clamp_unit(gb)))
}

pub fn evaluate_crossfader_gains(
    config: &CrossfaderMorphConfig,
) -> Result<CrossfaderGains, CrossfaderSpecError> {
    validate_config(config)?;
    let effective_pos = if config.reverse_polarity {
        1.0 - config.position
    } else {
        config.position
    };

    let (ga, gb) =
        if config.primary_curve == CrossfaderCurveKind::MorphBlend || config.morph_alpha > 0.0 {
            let base_curve = if config.primary_curve == CrossfaderCurveKind::MorphBlend {
                CrossfaderCurveKind::EqualPower
            } else {
                config.primary_curve
            };
            let (a1, b1) = evaluate_single_curve(
                effective_pos,
                base_curve,
                config.cut_threshold,
                config.center_dip_db,
                config.steepness,
            )?;
            let (a2, b2) = evaluate_single_curve(
                effective_pos,
                config.secondary_curve,
                config.cut_threshold,
                config.center_dip_db,
                config.steepness,
            )?;
            let alpha = config.morph_alpha;
            let inv = 1.0 - alpha;
            (
                clamp_unit(a1 * inv + a2 * alpha),
                clamp_unit(b1 * inv + b2 * alpha),
            )
        } else {
            evaluate_single_curve(
                effective_pos,
                config.primary_curve,
                config.cut_threshold,
                config.center_dip_db,
                config.steepness,
            )?
        };

    let energy_sum = ga * ga + gb * gb;
    let linear_sum = ga + gb;
    let peak_gain = ga.max(gb);

    Ok(CrossfaderGains {
        gain_a: ga,
        gain_b: gb,
        bypass_gain: 1.0,
        energy_sum,
        linear_sum,
        peak_gain,
    })
}

fn bus_weights(bus: CrossfaderBus) -> (f64, f64, f64) {
    match bus {
        CrossfaderBus::Bypass => (0.0, 0.0, 1.0),
        CrossfaderBus::BusA => (1.0, 0.0, 0.0),
        CrossfaderBus::BusB => (0.0, 1.0, 0.0),
    }
}

fn ms_to_samples(ramp_ms: f64, sample_rate_hz: u32) -> u64 {
    let raw = (ramp_ms * f64::from(sample_rate_hz)) / 1_000.0;
    if raw <= 0.0 { 0 } else { raw.round() as u64 }
}

pub struct LiveCrossfaderRegistry {
    config: CrossfaderMorphConfig,
    channels: BTreeMap<u32, ChannelAssignRecord>,
    locked_channels: BTreeSet<u32>,
    audit_log: Vec<CrossfaderAssignAuditEntry>,
    next_sequence: u64,
    max_channels: usize,
    max_audit_entries: usize,
}

impl LiveCrossfaderRegistry {
    pub fn new(config: CrossfaderMorphConfig) -> Result<Self, CrossfaderSpecError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            locked_channels: BTreeSet::new(),
            audit_log: Vec::new(),
            next_sequence: 1,
            max_channels: default_max_channels(),
            max_audit_entries: default_max_audit_entries(),
        })
    }

    pub fn config(&self) -> &CrossfaderMorphConfig {
        &self.config
    }

    pub fn channel(&self, channel_id: u32) -> Option<&ChannelAssignRecord> {
        self.channels.get(&channel_id)
    }

    pub fn audit_log(&self) -> &[CrossfaderAssignAuditEntry] {
        &self.audit_log
    }

    pub fn register_channel(
        &mut self,
        channel_id: u32,
        initial_bus: CrossfaderBus,
    ) -> Result<(), CrossfaderSpecError> {
        if self.channels.contains_key(&channel_id) {
            return Err(CrossfaderSpecError::DuplicateChannel(channel_id));
        }
        if self.channels.len() >= self.max_channels {
            return Err(CrossfaderSpecError::ChannelLimitExceeded {
                limit: self.max_channels,
            });
        }
        let (ga, gb, bp) = bus_weights(initial_bus);
        let record = ChannelAssignRecord {
            channel_id,
            assigned_bus: initial_bus,
            previous_bus: initial_bus,
            pending_bus: None,
            pending_remaining_samples: 0,
            active_ramp_total_samples: 0,
            active_ramp_elapsed_samples: 0,
            transition_active: false,
            locked: false,
            gain_a: ga,
            gain_b: gb,
            bypass_gain: bp,
        };
        self.channels.insert(channel_id, record);
        Ok(())
    }

    pub fn unregister_channel(&mut self, channel_id: u32) -> Result<(), CrossfaderSpecError> {
        if self.locked_channels.contains(&channel_id) {
            return Err(CrossfaderSpecError::ChannelLocked(channel_id));
        }
        if self.channels.remove(&channel_id).is_none() {
            return Err(CrossfaderSpecError::ChannelNotFound(channel_id));
        }
        Ok(())
    }

    pub fn set_channel_lock(
        &mut self,
        channel_id: u32,
        locked: bool,
    ) -> Result<(), CrossfaderSpecError> {
        let Some(rec) = self.channels.get_mut(&channel_id) else {
            return Err(CrossfaderSpecError::ChannelNotFound(channel_id));
        };
        rec.locked = locked;
        if locked {
            self.locked_channels.insert(channel_id);
        } else {
            self.locked_channels.remove(&channel_id);
        }
        Ok(())
    }

    pub fn set_position(&mut self, position: f64) -> Result<CrossfaderGains, CrossfaderSpecError> {
        let mut next_cfg = self.config.clone();
        next_cfg.position = position;
        let gains = evaluate_crossfader_gains(&next_cfg)?;
        self.config = next_cfg;
        Ok(gains)
    }

    pub fn set_morph(
        &mut self,
        primary: CrossfaderCurveKind,
        secondary: CrossfaderCurveKind,
        morph_alpha: f64,
    ) -> Result<CrossfaderGains, CrossfaderSpecError> {
        let mut next_cfg = self.config.clone();
        next_cfg.primary_curve = primary;
        next_cfg.secondary_curve = secondary;
        next_cfg.morph_alpha = morph_alpha;
        let gains = evaluate_crossfader_gains(&next_cfg)?;
        self.config = next_cfg;
        Ok(gains)
    }

    pub fn plan_hot_switch(
        &self,
        req: &HotSwitchRequest,
    ) -> Result<HotSwitchPlan, CrossfaderSpecError> {
        let Some(rec) = self.channels.get(&req.channel_id) else {
            return Err(CrossfaderSpecError::ChannelNotFound(req.channel_id));
        };
        if rec.locked && !req.force_unlock {
            return Err(CrossfaderSpecError::ChannelLocked(req.channel_id));
        }
        if !req.ramp_ms.is_finite() {
            return Err(CrossfaderSpecError::NonFiniteParameter("ramp_ms"));
        }
        if req.ramp_ms < 0.0 || req.ramp_ms > self.config.max_ramp_ms {
            return Err(CrossfaderSpecError::InvalidRampMs {
                value: req.ramp_ms,
                max_ms: self.config.max_ramp_ms,
            });
        }
        if req.mode == HotSwitchMode::QuantizedBeat && req.quantize_samples == 0 {
            return Err(CrossfaderSpecError::InvalidQuantizeSamples(
                req.quantize_samples,
            ));
        }

        let (delay_samples, ramp_samples, immediate_apply, estimated_click_risk_db) = match req.mode
        {
            HotSwitchMode::Immediate => (0, 0, true, -18.0),
            HotSwitchMode::QuantizedBeat => {
                let ramp = ms_to_samples(req.ramp_ms, self.config.sample_rate_hz);
                let risk = if ramp >= 128 { -72.0 } else { -36.0 };
                (req.quantize_samples, ramp, false, risk)
            }
            HotSwitchMode::RampCrossfade => {
                let ramp = ms_to_samples(req.ramp_ms, self.config.sample_rate_hz);
                let risk = if ramp >= 256 {
                    -84.0
                } else if ramp >= 64 {
                    -60.0
                } else {
                    -24.0
                };
                (0, ramp, ramp == 0, risk)
            }
        };

        Ok(HotSwitchPlan {
            channel_id: req.channel_id,
            from_bus: rec.assigned_bus,
            to_bus: req.target_bus,
            mode: req.mode,
            delay_samples,
            ramp_samples,
            estimated_click_risk_db,
            immediate_apply,
        })
    }

    pub fn apply_hot_switch(
        &mut self,
        req: &HotSwitchRequest,
    ) -> Result<HotSwitchPlan, CrossfaderSpecError> {
        let plan = self.plan_hot_switch(req)?;
        let Some(rec) = self.channels.get_mut(&req.channel_id) else {
            return Err(CrossfaderSpecError::ChannelNotFound(req.channel_id));
        };

        if req.force_unlock && rec.locked {
            rec.locked = false;
            self.locked_channels.remove(&req.channel_id);
        }

        match req.mode {
            HotSwitchMode::Immediate => {
                let (ga, gb, bp) = bus_weights(plan.to_bus);
                rec.previous_bus = rec.assigned_bus;
                rec.assigned_bus = plan.to_bus;
                rec.pending_bus = None;
                rec.pending_remaining_samples = 0;
                rec.active_ramp_total_samples = 0;
                rec.active_ramp_elapsed_samples = 0;
                rec.transition_active = false;
                rec.gain_a = ga;
                rec.gain_b = gb;
                rec.bypass_gain = bp;
            }
            HotSwitchMode::QuantizedBeat => {
                rec.pending_bus = Some(plan.to_bus);
                rec.pending_remaining_samples = plan.delay_samples;
                rec.active_ramp_total_samples = plan.ramp_samples;
                rec.active_ramp_elapsed_samples = 0;
                rec.transition_active = false;
            }
            HotSwitchMode::RampCrossfade => {
                rec.pending_bus = None;
                rec.pending_remaining_samples = 0;
                if plan.ramp_samples == 0 {
                    let (ga, gb, bp) = bus_weights(plan.to_bus);
                    rec.previous_bus = rec.assigned_bus;
                    rec.assigned_bus = plan.to_bus;
                    rec.active_ramp_total_samples = 0;
                    rec.active_ramp_elapsed_samples = 0;
                    rec.transition_active = false;
                    rec.gain_a = ga;
                    rec.gain_b = gb;
                    rec.bypass_gain = bp;
                } else {
                    rec.previous_bus = rec.assigned_bus;
                    rec.assigned_bus = plan.to_bus;
                    rec.active_ramp_total_samples = plan.ramp_samples;
                    rec.active_ramp_elapsed_samples = 0;
                    rec.transition_active = true;
                }
            }
        }

        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(CrossfaderAssignAuditEntry {
            sequence: self.next_sequence,
            channel_id: plan.channel_id,
            from_bus: plan.from_bus,
            to_bus: plan.to_bus,
            mode: plan.mode,
            ramp_samples: plan.ramp_samples,
        });
        self.next_sequence = self.next_sequence.saturating_add(1);

        Ok(plan)
    }

    pub fn advance_samples(&mut self, frames: u64) -> Result<Vec<u32>, CrossfaderSpecError> {
        let mut completed = Vec::new();
        for (&id, rec) in &mut self.channels {
            let mut remaining = frames;
            if let Some(target_bus) = rec.pending_bus {
                if remaining >= rec.pending_remaining_samples {
                    remaining -= rec.pending_remaining_samples;
                    rec.pending_remaining_samples = 0;
                    rec.pending_bus = None;
                    rec.previous_bus = rec.assigned_bus;
                    rec.assigned_bus = target_bus;
                    if rec.active_ramp_total_samples == 0 {
                        let (ga, gb, bp) = bus_weights(target_bus);
                        rec.gain_a = ga;
                        rec.gain_b = gb;
                        rec.bypass_gain = bp;
                        rec.transition_active = false;
                        rec.active_ramp_elapsed_samples = 0;
                        completed.push(id);
                    } else {
                        rec.active_ramp_elapsed_samples = 0;
                        rec.transition_active = true;
                    }
                } else {
                    rec.pending_remaining_samples -= remaining;
                    continue;
                }
            }

            if rec.transition_active {
                let total = rec.active_ramp_total_samples;
                if total == 0 {
                    let (ga, gb, bp) = bus_weights(rec.assigned_bus);
                    rec.gain_a = ga;
                    rec.gain_b = gb;
                    rec.bypass_gain = bp;
                    rec.transition_active = false;
                    rec.active_ramp_elapsed_samples = 0;
                    completed.push(id);
                    continue;
                }
                let next_elapsed = rec
                    .active_ramp_elapsed_samples
                    .saturating_add(remaining)
                    .min(total);
                rec.active_ramp_elapsed_samples = next_elapsed;
                let progress = (next_elapsed as f64) / (total as f64);
                let theta = progress * FRAC_PI_2;
                let fade_out = theta.cos();
                let fade_in = theta.sin();
                let (fa, fb, fp) = bus_weights(rec.previous_bus);
                let (ta, tb, tp) = bus_weights(rec.assigned_bus);
                rec.gain_a = clamp_unit(fa * fade_out + ta * fade_in);
                rec.gain_b = clamp_unit(fb * fade_out + tb * fade_in);
                rec.bypass_gain = clamp_unit(fp * fade_out + tp * fade_in);
                if next_elapsed >= total {
                    let (ga, gb, bp) = bus_weights(rec.assigned_bus);
                    rec.gain_a = ga;
                    rec.gain_b = gb;
                    rec.bypass_gain = bp;
                    rec.transition_active = false;
                    rec.active_ramp_total_samples = 0;
                    rec.active_ramp_elapsed_samples = 0;
                    completed.push(id);
                }
            }
        }
        Ok(completed)
    }

    pub fn channel_effective_gain(&self, channel_id: u32) -> Result<f64, CrossfaderSpecError> {
        let Some(rec) = self.channels.get(&channel_id) else {
            return Err(CrossfaderSpecError::ChannelNotFound(channel_id));
        };
        let gains = evaluate_crossfader_gains(&self.config)?;
        let raw = rec.gain_a * gains.gain_a
            + rec.gain_b * gains.gain_b
            + rec.bypass_gain * gains.bypass_gain;
        Ok(clamp_unit(raw))
    }

    pub fn reset_all_to_bypass(&mut self, ramp_ms: f64) -> Result<usize, CrossfaderSpecError> {
        let ids: Vec<u32> = self.channels.keys().copied().collect();
        let mut count = 0usize;
        for id in ids {
            let Some(rec) = self.channels.get(&id) else {
                continue;
            };
            if rec.locked || rec.assigned_bus == CrossfaderBus::Bypass {
                continue;
            }
            let req = HotSwitchRequest {
                channel_id: id,
                target_bus: CrossfaderBus::Bypass,
                mode: if ramp_ms > 0.0 {
                    HotSwitchMode::RampCrossfade
                } else {
                    HotSwitchMode::Immediate
                },
                ramp_ms,
                quantize_samples: 0,
                force_unlock: false,
            };
            self.apply_hot_switch(&req)?;
            count += 1;
        }
        Ok(count)
    }

    pub fn summary(&self) -> Result<CrossfaderSpecSummary, CrossfaderSpecError> {
        let effective_gains = evaluate_crossfader_gains(&self.config)?;
        let mut bus_a_count = 0usize;
        let mut bus_b_count = 0usize;
        let mut bypass_count = 0usize;
        let mut locked_count = 0usize;
        let mut transitioning_count = 0usize;

        for rec in self.channels.values() {
            match rec.assigned_bus {
                CrossfaderBus::BusA => bus_a_count += 1,
                CrossfaderBus::BusB => bus_b_count += 1,
                CrossfaderBus::Bypass => bypass_count += 1,
            }
            if rec.locked {
                locked_count += 1;
            }
            if rec.transition_active || rec.pending_bus.is_some() {
                transitioning_count += 1;
            }
        }

        let active_curve_label = if self.config.morph_alpha > 0.0 {
            CrossfaderCurveKind::MorphBlend.label_zh()
        } else {
            self.config.primary_curve.label_zh()
        };

        Ok(CrossfaderSpecSummary {
            channel_count: self.channels.len(),
            bus_a_count,
            bus_b_count,
            bypass_count,
            locked_count,
            transitioning_count,
            effective_gains,
            active_curve_label,
        })
    }
}

#[cfg(test)]
mod tests;
