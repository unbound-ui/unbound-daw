use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
const DEFAULT_ENERGY_TOLERANCE: f64 = 1.0e-6;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const MIN_EXPONENT: f64 = 1.0;
const MAX_EXPONENT: f64 = 2.0;
const PI: f64 = core::f64::consts::PI;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedLayoutKind {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl BedLayoutKind {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Atmos914 => 14,
            Self::Atmos916 => 16,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Atmos712 => "全景声 7.1.2",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos914 => "全景声 9.1.4",
            Self::Atmos916 => "全景声 9.1.6",
        }
    }

    pub fn max_dynamic_objects(self) -> usize {
        MAX_ATMOS_TOTAL_CHANNELS.saturating_sub(self.channel_count())
    }

    pub fn speakers(self) -> Vec<SpeakerChannelId> {
        match self {
            Self::Stereo20 => vec![SpeakerChannelId::L, SpeakerChannelId::R],
            Self::Surround51 => vec![
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
            ],
            Self::Atmos712 => vec![
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
                SpeakerChannelId::Lrs,
                SpeakerChannelId::Rrs,
                SpeakerChannelId::Ltm,
                SpeakerChannelId::Rtm,
            ],
            Self::Atmos714 => vec![
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
                SpeakerChannelId::Lrs,
                SpeakerChannelId::Rrs,
                SpeakerChannelId::Ltf,
                SpeakerChannelId::Rtf,
                SpeakerChannelId::Ltr,
                SpeakerChannelId::Rtr,
            ],
            Self::Atmos914 => vec![
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
                SpeakerChannelId::Lrs,
                SpeakerChannelId::Rrs,
                SpeakerChannelId::Lw,
                SpeakerChannelId::Rw,
                SpeakerChannelId::Ltf,
                SpeakerChannelId::Rtf,
                SpeakerChannelId::Ltr,
                SpeakerChannelId::Rtr,
            ],
            Self::Atmos916 => vec![
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
                SpeakerChannelId::Lrs,
                SpeakerChannelId::Rrs,
                SpeakerChannelId::Lw,
                SpeakerChannelId::Rw,
                SpeakerChannelId::Ltf,
                SpeakerChannelId::Rtf,
                SpeakerChannelId::Ltm,
                SpeakerChannelId::Rtm,
                SpeakerChannelId::Ltr,
                SpeakerChannelId::Rtr,
            ],
        }
    }

    pub fn non_lfe_speakers(self) -> Vec<SpeakerChannelId> {
        self.speakers()
            .into_iter()
            .filter(|ch| !ch.is_lfe())
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerChannelId {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Lw,
    Rw,
    Ltf,
    Rtf,
    Ltm,
    Rtm,
    Ltr,
    Rtr,
}

impl SpeakerChannelId {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Lw => "Lw",
            Self::Rw => "Rw",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltm => "Ltm",
            Self::Rtm => "Rtm",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }

    pub fn placement(self) -> SpeakerPlacement {
        let (az_deg, el_deg) = match self {
            Self::L => (-30.0, 0.0),
            Self::R => (30.0, 0.0),
            Self::C => (0.0, 0.0),
            Self::Lfe => (0.0, 0.0),
            Self::Ls => (-90.0, 0.0),
            Self::Rs => (90.0, 0.0),
            Self::Lrs => (-135.0, 0.0),
            Self::Rrs => (135.0, 0.0),
            Self::Lw => (-60.0, 0.0),
            Self::Rw => (60.0, 0.0),
            Self::Ltf => (-45.0, 45.0),
            Self::Rtf => (45.0, 45.0),
            Self::Ltm => (-90.0, 45.0),
            Self::Rtm => (90.0, 45.0),
            Self::Ltr => (-135.0, 45.0),
            Self::Rtr => (135.0, 45.0),
        };
        let az = az_deg * PI / 180.0;
        let el = el_deg * PI / 180.0;
        let cos_el = el.cos();
        let x = normalize_zero(cos_el * az.sin());
        let y = normalize_zero(cos_el * az.cos());
        let z = normalize_zero(el.sin());
        SpeakerPlacement {
            channel: self,
            azimuth_deg: az_deg,
            elevation_deg: el_deg,
            direction: [x, y, z],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerPlacement {
    pub channel: SpeakerChannelId,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub direction: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Near => "近场",
            Self::Mid => "中场",
            Self::Far => "远场",
        }
    }

    pub fn externalization_weight(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.25,
            Self::Mid => 0.55,
            Self::Far => 0.85,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpreadLawKind {
    ConstantPower,
    LinearAmplitude,
    HybridPowerBlend,
    MaxReWeighted,
    BinauralSafeSpread,
}

impl SpreadLawKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConstantPower => "恒功率能量守恒律",
            Self::LinearAmplitude => "线性幅值守恒律",
            Self::HybridPowerBlend => "混合幂次能量律",
            Self::MaxReWeighted => "Max-rE 能量加权律",
            Self::BinauralSafeSpread => "双耳安全扩散律",
        }
    }

    pub fn effective_exponent(self, custom_p: f64) -> f64 {
        match self {
            Self::ConstantPower | Self::MaxReWeighted | Self::BinauralSafeSpread => 2.0,
            Self::LinearAmplitude => 1.0,
            Self::HybridPowerBlend => custom_p.clamp(MIN_EXPONENT, MAX_EXPONENT),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianPos {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl CartesianPos {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, DivergenceSpecError> {
        validate_finite("x", x)?;
        validate_finite("y", y)?;
        validate_finite("z", z)?;
        if !(-1.0..=1.0).contains(&x) {
            return Err(DivergenceSpecError::CoordinateOutOfRange {
                axis: "x",
                value: x,
                min: -1.0,
                max: 1.0,
            });
        }
        if !(-1.0..=1.0).contains(&y) {
            return Err(DivergenceSpecError::CoordinateOutOfRange {
                axis: "y",
                value: y,
                min: -1.0,
                max: 1.0,
            });
        }
        if !(0.0..=1.0).contains(&z) {
            return Err(DivergenceSpecError::CoordinateOutOfRange {
                axis: "z",
                value: z,
                min: 0.0,
                max: 1.0,
            });
        }
        Ok(Self {
            x: normalize_zero(x),
            y: normalize_zero(y),
            z: normalize_zero(z),
        })
    }

    pub fn unit_direction(self) -> [f64; 3] {
        let len_sq = self.x * self.x + self.y * self.y + self.z * self.z;
        if len_sq <= DENORMAL_FLOOR {
            return [0.0, 1.0, 0.0];
        }
        let inv = 1.0 / len_sq.sqrt();
        [
            normalize_zero(self.x * inv),
            normalize_zero(self.y * inv),
            normalize_zero(self.z * inv),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalPos {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub radius: f64,
}

impl SphericalPos {
    pub fn to_cartesian(self) -> Result<CartesianPos, DivergenceSpecError> {
        validate_finite("azimuth_deg", self.azimuth_deg)?;
        validate_finite("elevation_deg", self.elevation_deg)?;
        validate_finite("radius", self.radius)?;
        if !(0.0..=1.0).contains(&self.radius) {
            return Err(DivergenceSpecError::ParameterOutOfRange {
                field: "radius",
                value: self.radius,
                min: 0.0,
                max: 1.0,
            });
        }
        let az = self.azimuth_deg * PI / 180.0;
        let el = self.elevation_deg.clamp(0.0, 90.0) * PI / 180.0;
        let cos_el = el.cos();
        CartesianPos::new(
            (self.radius * cos_el * az.sin()).clamp(-1.0, 1.0),
            (self.radius * cos_el * az.cos()).clamp(-1.0, 1.0),
            (self.radius * el.sin()).clamp(0.0, 1.0),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DivergenceParams {
    pub front_back_divergence: f64,
    pub width_spread: f64,
    pub depth_spread: f64,
    pub height_spread: f64,
    pub focus: f64,
    pub size: f64,
    pub law: SpreadLawKind,
    pub p_exponent: f64,
    pub lfe_exclusion: bool,
}

impl Default for DivergenceParams {
    fn default() -> Self {
        Self {
            front_back_divergence: 0.0,
            width_spread: 0.0,
            depth_spread: 0.0,
            height_spread: 0.0,
            focus: 1.0,
            size: 0.0,
            law: SpreadLawKind::ConstantPower,
            p_exponent: 2.0,
            lfe_exclusion: true,
        }
    }
}

impl DivergenceParams {
    pub fn validate(self) -> Result<Self, DivergenceSpecError> {
        validate_unit_param("front_back_divergence", self.front_back_divergence)?;
        validate_unit_param("width_spread", self.width_spread)?;
        validate_unit_param("depth_spread", self.depth_spread)?;
        validate_unit_param("height_spread", self.height_spread)?;
        validate_unit_param("focus", self.focus)?;
        validate_unit_param("size", self.size)?;
        validate_finite("p_exponent", self.p_exponent)?;
        if !(MIN_EXPONENT..=MAX_EXPONENT).contains(&self.p_exponent) {
            return Err(DivergenceSpecError::ParameterOutOfRange {
                field: "p_exponent",
                value: self.p_exponent,
                min: MIN_EXPONENT,
                max: MAX_EXPONENT,
            });
        }
        Ok(self)
    }

    pub fn effective_spread_amount(self) -> f64 {
        let spatial_mix = (self.width_spread + self.depth_spread + self.height_spread) / 3.0;
        let combined = (0.55 * spatial_mix + 0.45 * self.size).clamp(0.0, 1.0);
        let focus_attenuation = 1.0 - 0.5 * self.focus;
        let amount = (combined * (0.5 + focus_attenuation)).clamp(0.0, 1.0);
        if matches!(self.law, SpreadLawKind::BinauralSafeSpread) {
            amount * 0.72
        } else {
            amount
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceRouteKind {
    BedDirect { channel: SpeakerChannelId },
    DynamicObject { object_id: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialSourceSpec {
    pub source_id: u32,
    pub label: String,
    pub route: SourceRouteKind,
    pub position: CartesianPos,
    pub divergence: DivergenceParams,
    pub gain_linear: f64,
    pub binaural_mode: BinauralDistanceMode,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DivergenceSceneSpec {
    pub layout: BedLayoutKind,
    pub sources: BTreeMap<u32, SpatialSourceSpec>,
    pub conservation_tolerance_linear: f64,
}

impl DivergenceSceneSpec {
    pub fn new(layout: BedLayoutKind) -> Self {
        Self {
            layout,
            sources: BTreeMap::new(),
            conservation_tolerance_linear: DEFAULT_ENERGY_TOLERANCE,
        }
    }

    pub fn add_source(&mut self, source: SpatialSourceSpec) -> Result<(), DivergenceSpecError> {
        validate_finite("gain_linear", source.gain_linear)?;
        if source.gain_linear < 0.0 {
            return Err(DivergenceSpecError::NegativeGain {
                source_id: source.source_id,
                value: source.gain_linear,
            });
        }
        source.divergence.validate()?;
        if let SourceRouteKind::BedDirect { channel } = source.route {
            let speakers = self.layout.speakers();
            if !speakers.contains(&channel) {
                return Err(DivergenceSpecError::UnsupportedBedChannel {
                    layout: self.layout,
                    channel,
                });
            }
        }
        let mut object_ids = BTreeSet::new();
        for existing in self.sources.values() {
            if let SourceRouteKind::DynamicObject { object_id } = existing.route {
                object_ids.insert(object_id);
            }
        }
        if let SourceRouteKind::DynamicObject { object_id } = source.route {
            object_ids.insert(object_id);
        }
        let total = self.layout.channel_count().saturating_add(object_ids.len());
        if total > MAX_ATMOS_TOTAL_CHANNELS {
            return Err(DivergenceSpecError::ChannelBudgetExceeded {
                requested: total,
                max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        self.sources.insert(source.source_id, source);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyConservationReport {
    pub layout: BedLayoutKind,
    pub law: SpreadLawKind,
    pub exponent: f64,
    pub target_gain_linear: f64,
    pub channel_gains: BTreeMap<SpeakerChannelId, f64>,
    pub l1_sum: f64,
    pub l2_energy: f64,
    pub lp_norm: f64,
    pub expected_value: f64,
    pub error_abs: f64,
    pub error_db: f64,
    pub peak_gain: f64,
    pub active_channel_count: usize,
    pub diffuse_ratio: f64,
    pub spatial_centroid: [f64; 3],
    pub lfe_gain: f64,
    pub is_conserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneEnergyAudit {
    pub layout: BedLayoutKind,
    pub total_bed_channels: usize,
    pub total_dynamic_objects: usize,
    pub evaluated_sources: usize,
    pub source_reports: BTreeMap<u32, EnergyConservationReport>,
    pub per_speaker_power_sum: BTreeMap<SpeakerChannelId, f64>,
    pub per_speaker_amplitude_sum: BTreeMap<SpeakerChannelId, f64>,
    pub total_input_energy: f64,
    pub total_output_energy: f64,
    pub total_energy_error_abs: f64,
    pub max_speaker_power: f64,
    pub lfe_leakage_detected: bool,
    pub all_sources_conserved: bool,
    pub deterministic_fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdmSpreadMetadata {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub divergence: f64,
    pub binaural_mode: BinauralDistanceMode,
    pub externalization_weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DivergenceSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    CoordinateOutOfRange {
        axis: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    ParameterOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    NegativeGain {
        source_id: u32,
        value: f64,
    },
    UnsupportedBedChannel {
        layout: BedLayoutKind,
        channel: SpeakerChannelId,
    },
    ChannelBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    ZeroEnergyNormalization {
        layout: BedLayoutKind,
    },
    InvalidTolerance {
        value: f64,
    },
}

impl DivergenceSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::CoordinateOutOfRange { .. } => "空间坐标超出规范允许范围",
            Self::ParameterOutOfRange { .. } => "散度或扩散参数超出规范允许范围",
            Self::NegativeGain { .. } => "声源线性增益不能为负数",
            Self::UnsupportedBedChannel { .. } => "当前床声道布局不支持指定的扬声器声道",
            Self::ChannelBudgetExceeded { .. } => "全景声床声道与动态对象总数超出 128 通道上限",
            Self::ZeroEnergyNormalization { .. } => "扩散能量归一化失败：有效声道权重总和为零",
            Self::InvalidTolerance { .. } => "能量守恒容差必须为有限非负数",
        }
    }
}

impl fmt::Display for DivergenceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for DivergenceSpecError {}

pub fn compute_spread_gains(
    layout: BedLayoutKind,
    position: CartesianPos,
    params: DivergenceParams,
    target_gain_linear: f64,
    tolerance: f64,
) -> Result<EnergyConservationReport, DivergenceSpecError> {
    params.validate()?;
    validate_finite("target_gain_linear", target_gain_linear)?;
    if target_gain_linear < 0.0 {
        return Err(DivergenceSpecError::NegativeGain {
            source_id: 0,
            value: target_gain_linear,
        });
    }
    validate_finite("tolerance", tolerance)?;
    if tolerance < 0.0 {
        return Err(DivergenceSpecError::InvalidTolerance { value: tolerance });
    }

    let all_speakers = layout.speakers();
    let active_speakers: Vec<SpeakerChannelId> = if params.lfe_exclusion {
        all_speakers
            .iter()
            .copied()
            .filter(|ch| !ch.is_lfe())
            .collect()
    } else {
        all_speakers.clone()
    };

    if active_speakers.is_empty() {
        return Err(DivergenceSpecError::ZeroEnergyNormalization { layout });
    }

    let src_dir = position.unit_direction();
    let spread = params.effective_spread_amount();
    let sharpness = compute_directional_sharpness(params);

    let mut raw_weights = BTreeMap::new();
    for ch in &active_speakers {
        let placement = ch.placement();
        let dot = dot3(src_dir, placement.direction).clamp(-1.0, 1.0);
        let cos_half = (0.5 * (dot + 1.0)).clamp(0.0, 1.0);
        let directional = cos_half.powf(sharpness);
        let height_penalty = if ch.is_height() {
            let height_mix = (0.5 * position.z + 0.5 * params.height_spread).clamp(0.0, 1.0);
            0.25 + 0.75 * height_mix
        } else {
            1.0
        };
        let depth_bias =
            compute_depth_bias(position.y, placement.direction[1], params.depth_spread);
        let width_floor = 0.08 * params.width_spread;
        let diffuse_floor = spread * 0.55 + width_floor;
        let weight =
            sanitize_non_negative(directional * height_penalty * depth_bias + diffuse_floor);
        raw_weights.insert(*ch, weight);
    }

    apply_front_back_divergence(&mut raw_weights, layout, params.front_back_divergence);

    if matches!(params.law, SpreadLawKind::MaxReWeighted) {
        apply_max_re_weighting(&mut raw_weights, src_dir, spread);
    }

    if matches!(params.law, SpreadLawKind::BinauralSafeSpread) {
        apply_binaural_safe_limit(&mut raw_weights);
    }

    let exponent = params.law.effective_exponent(params.p_exponent);
    let norm = compute_lp_norm_map(&raw_weights, exponent);
    if norm <= DENORMAL_FLOOR {
        return Err(DivergenceSpecError::ZeroEnergyNormalization { layout });
    }

    let mut channel_gains = BTreeMap::new();
    for ch in &all_speakers {
        if params.lfe_exclusion && ch.is_lfe() {
            channel_gains.insert(*ch, 0.0);
        } else {
            let w = match raw_weights.get(ch) {
                Some(v) => *v,
                None => 0.0,
            };
            let g = if target_gain_linear <= DENORMAL_FLOOR {
                0.0
            } else {
                sanitize_non_negative((w / norm) * target_gain_linear)
            };
            channel_gains.insert(*ch, g);
        }
    }

    Ok(build_report(
        layout,
        params.law,
        exponent,
        target_gain_linear,
        channel_gains,
        tolerance,
    ))
}

pub fn compute_bed_direct_gains(
    layout: BedLayoutKind,
    channel: SpeakerChannelId,
    params: DivergenceParams,
    target_gain_linear: f64,
    tolerance: f64,
) -> Result<EnergyConservationReport, DivergenceSpecError> {
    params.validate()?;
    validate_finite("target_gain_linear", target_gain_linear)?;
    if target_gain_linear < 0.0 {
        return Err(DivergenceSpecError::NegativeGain {
            source_id: 0,
            value: target_gain_linear,
        });
    }
    validate_finite("tolerance", tolerance)?;
    if tolerance < 0.0 {
        return Err(DivergenceSpecError::InvalidTolerance { value: tolerance });
    }

    let speakers = layout.speakers();
    if !speakers.contains(&channel) {
        return Err(DivergenceSpecError::UnsupportedBedChannel { layout, channel });
    }

    if channel.is_lfe() && !params.lfe_exclusion {
        let mut gains = BTreeMap::new();
        for ch in &speakers {
            if *ch == channel {
                gains.insert(*ch, sanitize_non_negative(target_gain_linear));
            } else {
                gains.insert(*ch, 0.0);
            }
        }
        let exp = params.law.effective_exponent(params.p_exponent);
        return Ok(build_report(
            layout,
            params.law,
            exp,
            target_gain_linear,
            gains,
            tolerance,
        ));
    }

    if params.front_back_divergence <= DENORMAL_FLOOR
        && params.effective_spread_amount() <= DENORMAL_FLOOR
    {
        let mut gains = BTreeMap::new();
        for ch in &speakers {
            if params.lfe_exclusion && ch.is_lfe() {
                gains.insert(*ch, 0.0);
            } else if *ch == channel {
                gains.insert(*ch, sanitize_non_negative(target_gain_linear));
            } else {
                gains.insert(*ch, 0.0);
            }
        }
        let exp = params.law.effective_exponent(params.p_exponent);
        return Ok(build_report(
            layout,
            params.law,
            exp,
            target_gain_linear,
            gains,
            tolerance,
        ));
    }

    let dir = channel.placement().direction;
    let pos = CartesianPos::new(
        dir[0].clamp(-1.0, 1.0),
        dir[1].clamp(-1.0, 1.0),
        dir[2].clamp(0.0, 1.0),
    )?;
    compute_spread_gains(layout, pos, params, target_gain_linear, tolerance)
}

pub fn evaluate_scene_energy(
    scene: &DivergenceSceneSpec,
) -> Result<SceneEnergyAudit, DivergenceSpecError> {
    validate_finite(
        "conservation_tolerance_linear",
        scene.conservation_tolerance_linear,
    )?;
    if scene.conservation_tolerance_linear < 0.0 {
        return Err(DivergenceSpecError::InvalidTolerance {
            value: scene.conservation_tolerance_linear,
        });
    }

    let all_speakers = scene.layout.speakers();
    let mut per_speaker_power_sum = BTreeMap::new();
    let mut per_speaker_amplitude_sum = BTreeMap::new();
    for ch in &all_speakers {
        per_speaker_power_sum.insert(*ch, 0.0);
        per_speaker_amplitude_sum.insert(*ch, 0.0);
    }

    let mut unique_objects = BTreeSet::new();
    let mut source_reports = BTreeMap::new();
    let mut total_input_energy = 0.0;
    let mut all_sources_conserved = true;
    let mut lfe_leakage_detected = false;

    for (source_id, source) in &scene.sources {
        if let SourceRouteKind::DynamicObject { object_id } = source.route {
            unique_objects.insert(object_id);
        }
        let total_channels = scene
            .layout
            .channel_count()
            .saturating_add(unique_objects.len());
        if total_channels > MAX_ATMOS_TOTAL_CHANNELS {
            return Err(DivergenceSpecError::ChannelBudgetExceeded {
                requested: total_channels,
                max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        if source.muted {
            continue;
        }
        let report = match source.route {
            SourceRouteKind::BedDirect { channel } => compute_bed_direct_gains(
                scene.layout,
                channel,
                source.divergence,
                source.gain_linear,
                scene.conservation_tolerance_linear,
            )?,
            SourceRouteKind::DynamicObject { .. } => compute_spread_gains(
                scene.layout,
                source.position,
                source.divergence,
                source.gain_linear,
                scene.conservation_tolerance_linear,
            )?,
        };

        if !report.is_conserved {
            all_sources_conserved = false;
        }
        if source.divergence.lfe_exclusion && report.lfe_gain > DENORMAL_FLOOR {
            lfe_leakage_detected = true;
        }
        total_input_energy += source.gain_linear * source.gain_linear;

        for (ch, gain) in &report.channel_gains {
            if let Some(p_entry) = per_speaker_power_sum.get_mut(ch) {
                *p_entry += gain * gain;
            }
            if let Some(a_entry) = per_speaker_amplitude_sum.get_mut(ch) {
                *a_entry += gain;
            }
        }
        source_reports.insert(*source_id, report);
    }

    let mut total_output_energy = 0.0;
    let mut max_speaker_power = 0.0;
    for power in per_speaker_power_sum.values() {
        total_output_energy += *power;
        if *power > max_speaker_power {
            max_speaker_power = *power;
        }
    }

    let total_energy_error_abs = (total_output_energy - total_input_energy).abs();
    let deterministic_fingerprint =
        compute_audit_fingerprint(scene.layout, &per_speaker_power_sum, &source_reports);

    Ok(SceneEnergyAudit {
        layout: scene.layout,
        total_bed_channels: scene.layout.channel_count(),
        total_dynamic_objects: unique_objects.len(),
        evaluated_sources: source_reports.len(),
        source_reports,
        per_speaker_power_sum,
        per_speaker_amplitude_sum,
        total_input_energy: sanitize_non_negative(total_input_energy),
        total_output_energy: sanitize_non_negative(total_output_energy),
        total_energy_error_abs: sanitize_non_negative(total_energy_error_abs),
        max_speaker_power: sanitize_non_negative(max_speaker_power),
        lfe_leakage_detected,
        all_sources_conserved,
        deterministic_fingerprint,
    })
}

pub fn interpolate_divergence_params(
    start: DivergenceParams,
    end: DivergenceParams,
    t: f64,
) -> Result<DivergenceParams, DivergenceSpecError> {
    start.validate()?;
    end.validate()?;
    validate_finite("t", t)?;
    let alpha = t.clamp(0.0, 1.0);
    let blended = DivergenceParams {
        front_back_divergence: lerp(
            start.front_back_divergence,
            end.front_back_divergence,
            alpha,
        ),
        width_spread: lerp(start.width_spread, end.width_spread, alpha),
        depth_spread: lerp(start.depth_spread, end.depth_spread, alpha),
        height_spread: lerp(start.height_spread, end.height_spread, alpha),
        focus: lerp(start.focus, end.focus, alpha),
        size: lerp(start.size, end.size, alpha),
        law: if alpha < 0.5 { start.law } else { end.law },
        p_exponent: lerp(start.p_exponent, end.p_exponent, alpha).clamp(MIN_EXPONENT, MAX_EXPONENT),
        lfe_exclusion: start.lfe_exclusion || end.lfe_exclusion,
    };
    blended.validate()
}

pub fn derive_adm_spread_metadata(
    params: DivergenceParams,
    binaural_mode: BinauralDistanceMode,
) -> Result<AdmSpreadMetadata, DivergenceSpecError> {
    params.validate()?;
    Ok(AdmSpreadMetadata {
        width: normalize_zero(params.width_spread.clamp(0.0, 1.0)),
        depth: normalize_zero(params.depth_spread.clamp(0.0, 1.0)),
        height: normalize_zero(params.height_spread.clamp(0.0, 1.0)),
        divergence: normalize_zero(params.front_back_divergence.clamp(0.0, 1.0)),
        binaural_mode,
        externalization_weight: binaural_mode.externalization_weight(),
    })
}

fn compute_directional_sharpness(params: DivergenceParams) -> f64 {
    let spread = params.effective_spread_amount();
    let base = 1.0 + 7.0 * params.focus;
    let relaxed = base * (1.0 - 0.85 * spread);
    relaxed.clamp(0.25, 8.0)
}

fn compute_depth_bias(source_y: f64, speaker_y: f64, depth_spread: f64) -> f64 {
    let alignment = 0.5 * (source_y * speaker_y + 1.0);
    let sharp_bias = 0.4 + 0.6 * alignment.clamp(0.0, 1.0);
    lerp(sharp_bias, 1.0, depth_spread.clamp(0.0, 1.0))
}

fn apply_front_back_divergence(
    weights: &mut BTreeMap<SpeakerChannelId, f64>,
    layout: BedLayoutKind,
    divergence: f64,
) {
    let div = divergence.clamp(0.0, 1.0);
    if div <= DENORMAL_FLOOR {
        return;
    }
    if matches!(layout, BedLayoutKind::Stereo20) {
        return;
    }

    let c_val = match weights.get(&SpeakerChannelId::C) {
        Some(v) => *v,
        None => 0.0,
    };
    if c_val > DENORMAL_FLOOR {
        let bleed = c_val * div * 0.5;
        let remain = c_val * (1.0 - div * 0.5);
        weights.insert(SpeakerChannelId::C, remain);
        if let Some(l) = weights.get_mut(&SpeakerChannelId::L) {
            *l += bleed;
        }
        if let Some(r) = weights.get_mut(&SpeakerChannelId::R) {
            *r += bleed;
        }
    }

    let l_val = match weights.get(&SpeakerChannelId::L) {
        Some(v) => *v,
        None => 0.0,
    };
    let r_val = match weights.get(&SpeakerChannelId::R) {
        Some(v) => *v,
        None => 0.0,
    };
    let ls_transfer = l_val * div * 0.25;
    let rs_transfer = r_val * div * 0.25;
    if let Some(ls) = weights.get_mut(&SpeakerChannelId::Ls) {
        *ls += ls_transfer;
    }
    if let Some(rs) = weights.get_mut(&SpeakerChannelId::Rs) {
        *rs += rs_transfer;
    }
}

fn apply_max_re_weighting(
    weights: &mut BTreeMap<SpeakerChannelId, f64>,
    src_dir: [f64; 3],
    spread: f64,
) {
    let blend = (0.35 + 0.55 * (1.0 - spread)).clamp(0.0, 1.0);
    for (ch, w) in weights.iter_mut() {
        let cos_angle = dot3(src_dir, ch.placement().direction).clamp(-1.0, 1.0);
        let factor = 0.5 + 0.5 * cos_angle;
        let weighted = lerp(1.0, factor.sqrt(), blend);
        *w = sanitize_non_negative(*w * weighted);
    }
}

fn apply_binaural_safe_limit(weights: &mut BTreeMap<SpeakerChannelId, f64>) {
    let mut max_w = 0.0;
    for w in weights.values() {
        if *w > max_w {
            max_w = *w;
        }
    }
    if max_w <= DENORMAL_FLOOR {
        return;
    }
    let floor = max_w * 0.03;
    for w in weights.values_mut() {
        if *w < floor {
            *w = 0.0;
        }
    }
}

fn build_report(
    layout: BedLayoutKind,
    law: SpreadLawKind,
    exponent: f64,
    target_gain_linear: f64,
    channel_gains: BTreeMap<SpeakerChannelId, f64>,
    tolerance: f64,
) -> EnergyConservationReport {
    let mut l1_sum = 0.0;
    let mut l2_energy = 0.0;
    let mut lp_sum = 0.0;
    let mut peak_gain = 0.0;
    let mut active_channel_count = 0usize;
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut cz = 0.0;
    let mut sum_sq_fourth = 0.0;

    for (ch, gain) in &channel_gains {
        let g = sanitize_non_negative(*gain);
        l1_sum += g;
        let sq = g * g;
        l2_energy += sq;
        sum_sq_fourth += sq * sq;
        lp_sum += g.powf(exponent);
        if g > peak_gain {
            peak_gain = g;
        }
        if g > DENORMAL_FLOOR {
            active_channel_count += 1;
            let dir = ch.placement().direction;
            cx += sq * dir[0];
            cy += sq * dir[1];
            cz += sq * dir[2];
        }
    }

    let lp_norm = if lp_sum <= DENORMAL_FLOOR {
        0.0
    } else {
        lp_sum.powf(1.0 / exponent)
    };
    let spatial_centroid = if l2_energy <= DENORMAL_FLOOR {
        [0.0, 0.0, 0.0]
    } else {
        [
            normalize_zero(cx / l2_energy),
            normalize_zero(cy / l2_energy),
            normalize_zero(cz / l2_energy),
        ]
    };

    let diffuse_ratio = if l2_energy <= DENORMAL_FLOOR || active_channel_count <= 1 {
        0.0
    } else {
        let hhi = sum_sq_fourth / (l2_energy * l2_energy);
        let n_eff = if hhi <= DENORMAL_FLOOR {
            1.0
        } else {
            1.0 / hhi
        };
        let denom = (active_channel_count as f64) - 1.0;
        ((n_eff - 1.0) / denom).clamp(0.0, 1.0)
    };

    let (expected_value, actual_value) = match law {
        SpreadLawKind::LinearAmplitude => (target_gain_linear, l1_sum),
        SpreadLawKind::HybridPowerBlend => (target_gain_linear, lp_norm),
        SpreadLawKind::ConstantPower
        | SpreadLawKind::MaxReWeighted
        | SpreadLawKind::BinauralSafeSpread => (target_gain_linear * target_gain_linear, l2_energy),
    };

    let error_abs = (actual_value - expected_value).abs();
    let error_db = if expected_value <= DENORMAL_FLOOR || actual_value <= DENORMAL_FLOOR {
        0.0
    } else {
        10.0 * (actual_value / expected_value).log10()
    };

    let lfe_gain = match channel_gains.get(&SpeakerChannelId::Lfe) {
        Some(v) => sanitize_non_negative(*v),
        None => 0.0,
    };

    let is_conserved = if target_gain_linear <= DENORMAL_FLOOR {
        actual_value <= tolerance
    } else {
        error_abs <= tolerance * (1.0 + expected_value)
    };

    EnergyConservationReport {
        layout,
        law,
        exponent,
        target_gain_linear,
        channel_gains,
        l1_sum: sanitize_non_negative(l1_sum),
        l2_energy: sanitize_non_negative(l2_energy),
        lp_norm: sanitize_non_negative(lp_norm),
        expected_value: sanitize_non_negative(expected_value),
        error_abs: sanitize_non_negative(error_abs),
        error_db: normalize_zero(error_db),
        peak_gain: sanitize_non_negative(peak_gain),
        active_channel_count,
        diffuse_ratio: normalize_zero(diffuse_ratio),
        spatial_centroid,
        lfe_gain,
        is_conserved,
    }
}

fn compute_lp_norm_map(weights: &BTreeMap<SpeakerChannelId, f64>, exponent: f64) -> f64 {
    let mut sum = 0.0;
    for w in weights.values() {
        let v = sanitize_non_negative(*w);
        sum += v.powf(exponent);
    }
    if sum <= DENORMAL_FLOOR {
        0.0
    } else {
        sum.powf(1.0 / exponent)
    }
}

fn compute_audit_fingerprint(
    layout: BedLayoutKind,
    power_sum: &BTreeMap<SpeakerChannelId, f64>,
    reports: &BTreeMap<u32, EnergyConservationReport>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_byte(hash, layout.channel_count() as u8);
    for (ch, power) in power_sum {
        for b in ch.code().as_bytes() {
            hash = fnv1a_byte(hash, *b);
        }
        for b in sanitize_non_negative(*power).to_bits().to_le_bytes() {
            hash = fnv1a_byte(hash, b);
        }
    }
    for (id, report) in reports {
        for b in id.to_le_bytes() {
            hash = fnv1a_byte(hash, b);
        }
        for b in report.l2_energy.to_bits().to_le_bytes() {
            hash = fnv1a_byte(hash, b);
        }
    }
    hash
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash = hash.wrapping_mul(FNV_PRIME);
    hash
}

fn validate_finite(field: &'static str, value: f64) -> Result<(), DivergenceSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(DivergenceSpecError::NonFiniteValue { field })
    }
}

fn validate_unit_param(field: &'static str, value: f64) -> Result<(), DivergenceSpecError> {
    validate_finite(field, value)?;
    if !(0.0..=1.0).contains(&value) {
        return Err(DivergenceSpecError::ParameterOutOfRange {
            field,
            value,
            min: 0.0,
            max: 1.0,
        });
    }
    Ok(())
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn sanitize_non_negative(v: f64) -> f64 {
    if !v.is_finite() || v <= DENORMAL_FLOOR {
        0.0
    } else {
        normalize_zero(v)
    }
}

#[cfg(test)]
mod tests;
