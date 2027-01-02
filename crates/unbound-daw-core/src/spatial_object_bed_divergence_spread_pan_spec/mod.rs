use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpatialLayoutKind {
    Stereo2_0,
    Surround5_1,
    Surround7_1,
    Bed7_1_4,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    Left,
    Right,
    Center,
    LeftSideSurround,
    RightSideSurround,
    LeftRearSurround,
    RightRearSurround,
    LeftTopFront,
    RightTopFront,
    LeftTopRear,
    RightTopRear,
    Custom(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerSpec {
    pub channel: ChannelRole,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub is_height: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanLawKind {
    ConstantPower,
    ConstantAmplitude,
    CompensatedCenter3Db,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DivergenceSourceKind {
    PointObject,
    DivergentBed,
    HybridObjectBed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DivergenceConfig {
    pub layout: SpatialLayoutKind,
    pub pan_law: PanLawKind,
    pub source_kind: DivergenceSourceKind,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub divergence: f64,
    pub horizontal_spread_deg: f64,
    pub vertical_spread_deg: f64,
    pub focus_exponent: f64,
    pub energy_tolerance: f64,
    pub bed_bleed_ratio: f64,
    pub custom_speakers: Vec<SpeakerSpec>,
}

impl Default for DivergenceConfig {
    fn default() -> Self {
        Self {
            layout: SpatialLayoutKind::Surround7_1,
            pan_law: PanLawKind::ConstantPower,
            source_kind: DivergenceSourceKind::HybridObjectBed,
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            divergence: 0.25,
            horizontal_spread_deg: 120.0,
            vertical_spread_deg: 60.0,
            focus_exponent: 2.0,
            energy_tolerance: 1e-6,
            bed_bleed_ratio: 0.15,
            custom_speakers: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelWeight {
    pub channel: ChannelRole,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub raw_weight: f64,
    pub normalized_gain: f64,
    pub power_share: f64,
    pub gain_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DivergencePanReport {
    pub layout: SpatialLayoutKind,
    pub pan_law: PanLawKind,
    pub effective_horizontal_spread_deg: f64,
    pub effective_vertical_spread_deg: f64,
    pub total_power: f64,
    pub total_amplitude: f64,
    pub energy_drift: f64,
    pub center_bias_error_deg: f64,
    pub spatial_entropy: f64,
    pub active_channel_count: usize,
    pub is_energy_conserved: bool,
    pub weights: BTreeMap<ChannelRole, ChannelWeight>,
    pub summary_warnings: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DivergenceSpecError {
    InvalidAzimuth(String),
    InvalidElevation(String),
    InvalidDivergence(String),
    InvalidSpread(String),
    InvalidFocusExponent(String),
    InvalidTolerance(String),
    InvalidBedBleedRatio(String),
    EmptySpeakerLayout(String),
    DuplicateChannel(String),
    NonFiniteValue(String),
    ZeroEnergyState(String),
    InvalidBlendRatio(String),
    InvalidSweepSteps(String),
}

impl fmt::Display for DivergenceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAzimuth(msg)
            | Self::InvalidElevation(msg)
            | Self::InvalidDivergence(msg)
            | Self::InvalidSpread(msg)
            | Self::InvalidFocusExponent(msg)
            | Self::InvalidTolerance(msg)
            | Self::InvalidBedBleedRatio(msg)
            | Self::EmptySpeakerLayout(msg)
            | Self::DuplicateChannel(msg)
            | Self::NonFiniteValue(msg)
            | Self::ZeroEnergyState(msg)
            | Self::InvalidBlendRatio(msg)
            | Self::InvalidSweepSteps(msg) => f.write_str(msg),
        }
    }
}

impl Error for DivergenceSpecError {}

pub fn default_speakers_for_layout(layout: SpatialLayoutKind) -> Vec<SpeakerSpec> {
    match layout {
        SpatialLayoutKind::Stereo2_0 => vec![
            SpeakerSpec {
                channel: ChannelRole::Left,
                azimuth_deg: -30.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::Right,
                azimuth_deg: 30.0,
                elevation_deg: 0.0,
                is_height: false,
            },
        ],
        SpatialLayoutKind::Surround5_1 => vec![
            SpeakerSpec {
                channel: ChannelRole::Left,
                azimuth_deg: -30.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::Right,
                azimuth_deg: 30.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::Center,
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::LeftSideSurround,
                azimuth_deg: -110.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::RightSideSurround,
                azimuth_deg: 110.0,
                elevation_deg: 0.0,
                is_height: false,
            },
        ],
        SpatialLayoutKind::Surround7_1 => vec![
            SpeakerSpec {
                channel: ChannelRole::Left,
                azimuth_deg: -30.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::Right,
                azimuth_deg: 30.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::Center,
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::LeftSideSurround,
                azimuth_deg: -90.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::RightSideSurround,
                azimuth_deg: 90.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::LeftRearSurround,
                azimuth_deg: -145.0,
                elevation_deg: 0.0,
                is_height: false,
            },
            SpeakerSpec {
                channel: ChannelRole::RightRearSurround,
                azimuth_deg: 145.0,
                elevation_deg: 0.0,
                is_height: false,
            },
        ],
        SpatialLayoutKind::Bed7_1_4 => {
            let mut speakers = default_speakers_for_layout(SpatialLayoutKind::Surround7_1);
            speakers.extend(vec![
                SpeakerSpec {
                    channel: ChannelRole::LeftTopFront,
                    azimuth_deg: -45.0,
                    elevation_deg: 45.0,
                    is_height: true,
                },
                SpeakerSpec {
                    channel: ChannelRole::RightTopFront,
                    azimuth_deg: 45.0,
                    elevation_deg: 45.0,
                    is_height: true,
                },
                SpeakerSpec {
                    channel: ChannelRole::LeftTopRear,
                    azimuth_deg: -135.0,
                    elevation_deg: 45.0,
                    is_height: true,
                },
                SpeakerSpec {
                    channel: ChannelRole::RightTopRear,
                    azimuth_deg: 135.0,
                    elevation_deg: 45.0,
                    is_height: true,
                },
            ]);
            speakers
        }
        SpatialLayoutKind::Custom => Vec::new(),
    }
}

pub fn normalize_azimuth_deg(angle_deg: f64) -> f64 {
    let mut wrapped = (angle_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -180.0 && angle_deg > 0.0 {
        wrapped = 180.0;
    }
    wrapped
}

fn direction_unit_vector(azimuth_deg: f64, elevation_deg: f64) -> (f64, f64, f64) {
    let az = azimuth_deg.to_radians();
    let el = elevation_deg.to_radians();
    let cos_el = el.cos();
    (cos_el * az.sin(), cos_el * az.cos(), el.sin())
}

pub fn angular_distance_deg(az1_deg: f64, el1_deg: f64, az2_deg: f64, el2_deg: f64) -> f64 {
    let (x1, y1, z1) = direction_unit_vector(az1_deg, el1_deg);
    let (x2, y2, z2) = direction_unit_vector(az2_deg, el2_deg);
    let dot = (x1 * x2 + y1 * y2 + z1 * z2).clamp(-1.0, 1.0);
    dot.acos().to_degrees()
}

pub fn validate_divergence_config(
    config: &DivergenceConfig,
) -> Result<Vec<SpeakerSpec>, DivergenceSpecError> {
    if !config.azimuth_deg.is_finite()
        || !config.elevation_deg.is_finite()
        || !config.divergence.is_finite()
        || !config.horizontal_spread_deg.is_finite()
        || !config.vertical_spread_deg.is_finite()
        || !config.focus_exponent.is_finite()
        || !config.energy_tolerance.is_finite()
        || !config.bed_bleed_ratio.is_finite()
    {
        return Err(DivergenceSpecError::NonFiniteValue(
            "空间发散配置包含非有限数值（NaN 或无穷大）".to_string(),
        ));
    }

    if !(-180.0..=180.0).contains(&config.azimuth_deg) {
        return Err(DivergenceSpecError::InvalidAzimuth(
            "声源方位角必须位于 -180.0 至 180.0 度之间".to_string(),
        ));
    }

    if !(-90.0..=90.0).contains(&config.elevation_deg) {
        return Err(DivergenceSpecError::InvalidElevation(
            "声源仰角必须位于 -90.0 至 90.0 度之间".to_string(),
        ));
    }

    if !(0.0..=1.0).contains(&config.divergence) {
        return Err(DivergenceSpecError::InvalidDivergence(
            "发散度系数必须位于 0.0 至 1.0 之间".to_string(),
        ));
    }

    if !(0.0..=360.0).contains(&config.horizontal_spread_deg) {
        return Err(DivergenceSpecError::InvalidSpread(
            "水平扩散角必须位于 0.0 至 360.0 度之间".to_string(),
        ));
    }

    if !(0.0..=180.0).contains(&config.vertical_spread_deg) {
        return Err(DivergenceSpecError::InvalidSpread(
            "垂直扩散角必须位于 0.0 至 180.0 度之间".to_string(),
        ));
    }

    if !(0.25..=8.0).contains(&config.focus_exponent) {
        return Err(DivergenceSpecError::InvalidFocusExponent(
            "聚焦指数必须位于 0.25 至 8.0 之间".to_string(),
        ));
    }

    if !(1e-12..=1e-1).contains(&config.energy_tolerance) {
        return Err(DivergenceSpecError::InvalidTolerance(
            "能量守恒容差必须位于 1e-12 至 1e-1 之间".to_string(),
        ));
    }

    if !(0.0..=1.0).contains(&config.bed_bleed_ratio) {
        return Err(DivergenceSpecError::InvalidBedBleedRatio(
            "声床渗透比例必须位于 0.0 至 1.0 之间".to_string(),
        ));
    }

    let speakers = if config.layout == SpatialLayoutKind::Custom {
        config.custom_speakers.clone()
    } else if !config.custom_speakers.is_empty() {
        config.custom_speakers.clone()
    } else {
        default_speakers_for_layout(config.layout)
    };

    if speakers.is_empty() {
        return Err(DivergenceSpecError::EmptySpeakerLayout(
            "扬声器布局不能为空".to_string(),
        ));
    }

    let mut seen_channels = BTreeSet::new();
    for speaker in &speakers {
        if !speaker.azimuth_deg.is_finite() || !speaker.elevation_deg.is_finite() {
            return Err(DivergenceSpecError::NonFiniteValue(
                "扬声器坐标包含非有限数值（NaN 或无穷大）".to_string(),
            ));
        }
        if !(-180.0..=180.0).contains(&speaker.azimuth_deg) {
            return Err(DivergenceSpecError::InvalidAzimuth(
                "扬声器方位角必须位于 -180.0 至 180.0 度之间".to_string(),
            ));
        }
        if !(-90.0..=90.0).contains(&speaker.elevation_deg) {
            return Err(DivergenceSpecError::InvalidElevation(
                "扬声器仰角必须位于 -90.0 至 90.0 度之间".to_string(),
            ));
        }
        if !seen_channels.insert(speaker.channel.clone()) {
            return Err(DivergenceSpecError::DuplicateChannel(
                "扬声器布局存在重复声道定义".to_string(),
            ));
        }
    }

    Ok(speakers)
}

pub fn compute_effective_spread(config: &DivergenceConfig) -> (f64, f64) {
    let source_scale = match config.source_kind {
        DivergenceSourceKind::PointObject => 0.75,
        DivergenceSourceKind::DivergentBed => 1.0,
        DivergenceSourceKind::HybridObjectBed => 0.85 + 0.15 * config.bed_bleed_ratio,
    };
    let h_spread =
        (config.horizontal_spread_deg * config.divergence * source_scale).clamp(0.0, 360.0);
    let v_spread =
        (config.vertical_spread_deg * config.divergence * source_scale).clamp(0.0, 180.0);
    (h_spread, v_spread)
}

fn compute_channel_raw_weight(
    source_az: f64,
    source_el: f64,
    speaker: &SpeakerSpec,
    eff_h_spread_deg: f64,
    eff_v_spread_deg: f64,
    divergence: f64,
    focus_exponent: f64,
    bed_bleed_ratio: f64,
    source_kind: DivergenceSourceKind,
) -> f64 {
    let az_diff = normalize_azimuth_deg(speaker.azimuth_deg - source_az).abs();
    let el_diff = (speaker.elevation_deg - source_el).abs();
    let total_ang_dist = angular_distance_deg(
        source_az,
        source_el,
        speaker.azimuth_deg,
        speaker.elevation_deg,
    );

    let h_sigma = (eff_h_spread_deg * 0.5).max(12.0);
    let v_sigma = (eff_v_spread_deg * 0.5).max(15.0);

    let directional_focus = {
        let cos_angle = total_ang_dist.to_radians().cos().max(0.0);
        let sharpness = focus_exponent * (1.0 - 0.85 * divergence).max(0.15);
        cos_angle.powf(sharpness)
    };

    let h_kernel = (-0.5 * (az_diff / h_sigma).powi(2)).exp();
    let v_kernel = (-0.5 * (el_diff / v_sigma).powi(2)).exp();
    let spread_envelope = h_kernel * v_kernel;

    let bed_floor = match source_kind {
        DivergenceSourceKind::PointObject => divergence * 0.05,
        DivergenceSourceKind::DivergentBed => 0.15 + 0.85 * divergence,
        DivergenceSourceKind::HybridObjectBed => divergence * (0.1 + 0.7 * bed_bleed_ratio),
    };

    let combined =
        (1.0 - divergence) * directional_focus + divergence * spread_envelope + bed_floor;
    let height_factor = if speaker.is_height && source_el < 10.0 && eff_v_spread_deg < 20.0 {
        0.2 + 0.8 * divergence
    } else {
        1.0
    };

    (combined * height_factor).max(0.0)
}

pub fn apply_pan_law_normalization(
    raw_weights: &[(SpeakerSpec, f64)],
    pan_law: PanLawKind,
) -> Result<Vec<f64>, DivergenceSpecError> {
    if raw_weights.is_empty() {
        return Err(DivergenceSpecError::EmptySpeakerLayout(
            "归一化权重列表不能为空".to_string(),
        ));
    }

    let mut adjusted = Vec::with_capacity(raw_weights.len());
    for (speaker, raw) in raw_weights {
        if !raw.is_finite() || *raw < 0.0 {
            return Err(DivergenceSpecError::NonFiniteValue(
                "原始通道权重包含非有限或负数值".to_string(),
            ));
        }
        let compensation = match pan_law {
            PanLawKind::CompensatedCenter3Db if speaker.channel == ChannelRole::Center => {
                core::f64::consts::FRAC_1_SQRT_2
            }
            _ => 1.0,
        };
        adjusted.push(raw * compensation);
    }

    let norm = match pan_law {
        PanLawKind::ConstantPower | PanLawKind::CompensatedCenter3Db => {
            let sum_sq: f64 = adjusted.iter().map(|v| v * v).sum();
            sum_sq.sqrt()
        }
        PanLawKind::ConstantAmplitude => adjusted.iter().copied().sum(),
    };

    if !norm.is_finite() || norm <= 1e-12 {
        return Err(DivergenceSpecError::ZeroEnergyState(
            "归一化能量为零，无法建立有效声像权重".to_string(),
        ));
    }

    Ok(adjusted.into_iter().map(|v| v / norm).collect())
}

fn gain_to_db(gain: f64) -> f64 {
    if gain <= 1e-12 {
        -120.0
    } else {
        20.0 * gain.log10()
    }
}

fn build_report_from_weights(
    layout: SpatialLayoutKind,
    pan_law: PanLawKind,
    target_az_deg: f64,
    target_el_deg: f64,
    eff_h_spread_deg: f64,
    eff_v_spread_deg: f64,
    energy_tolerance: f64,
    raw_weights: &[(SpeakerSpec, f64)],
    gains: &[f64],
) -> DivergencePanReport {
    let total_power: f64 = gains.iter().map(|g| g * g).sum();
    let total_amplitude: f64 = gains.iter().map(|g| g.abs()).sum();

    let energy_drift = match pan_law {
        PanLawKind::ConstantPower | PanLawKind::CompensatedCenter3Db => (total_power - 1.0).abs(),
        PanLawKind::ConstantAmplitude => (total_amplitude - 1.0).abs(),
    };
    let is_energy_conserved = energy_drift <= energy_tolerance;

    let mut weights = BTreeMap::new();
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;
    let mut sum_z = 0.0;
    let mut spatial_entropy = 0.0;
    let mut active_channel_count = 0usize;

    for ((speaker, raw), &gain) in raw_weights.iter().zip(gains.iter()) {
        let power_share = if total_power > 1e-12 {
            (gain * gain) / total_power
        } else {
            0.0
        };
        if gain > 1e-4 {
            active_channel_count += 1;
        }
        if power_share > 1e-12 {
            spatial_entropy -= power_share * power_share.ln();
        }
        let (dx, dy, dz) = direction_unit_vector(speaker.azimuth_deg, speaker.elevation_deg);
        sum_x += dx * power_share;
        sum_y += dy * power_share;
        sum_z += dz * power_share;

        weights.insert(
            speaker.channel.clone(),
            ChannelWeight {
                channel: speaker.channel.clone(),
                azimuth_deg: speaker.azimuth_deg,
                elevation_deg: speaker.elevation_deg,
                raw_weight: *raw,
                normalized_gain: gain,
                power_share,
                gain_db: gain_to_db(gain),
            },
        );
    }

    let vec_len = (sum_x * sum_x + sum_y * sum_y + sum_z * sum_z).sqrt();
    let center_bias_error_deg = if vec_len > 1e-6 {
        let (tx, ty, tz) = direction_unit_vector(target_az_deg, target_el_deg);
        let dot = ((sum_x * tx + sum_y * ty + sum_z * tz) / vec_len).clamp(-1.0, 1.0);
        dot.acos().to_degrees()
    } else {
        0.0
    };

    let mut summary_warnings = BTreeSet::new();
    if !is_energy_conserved {
        summary_warnings.insert("总能量漂移超出容差阈值".to_string());
    }
    if active_channel_count == 1 && raw_weights.len() > 1 {
        summary_warnings.insert("能量高度集中于单一声道".to_string());
    }

    DivergencePanReport {
        layout,
        pan_law,
        effective_horizontal_spread_deg: eff_h_spread_deg,
        effective_vertical_spread_deg: eff_v_spread_deg,
        total_power,
        total_amplitude,
        energy_drift,
        center_bias_error_deg,
        spatial_entropy,
        active_channel_count,
        is_energy_conserved,
        weights,
        summary_warnings,
    }
}

pub fn compute_divergence_pan_report(
    config: &DivergenceConfig,
) -> Result<DivergencePanReport, DivergenceSpecError> {
    let speakers = validate_divergence_config(config)?;
    let (eff_h_spread_deg, eff_v_spread_deg) = compute_effective_spread(config);

    let mut raw_weights = Vec::with_capacity(speakers.len());
    for speaker in speakers {
        let raw = compute_channel_raw_weight(
            config.azimuth_deg,
            config.elevation_deg,
            &speaker,
            eff_h_spread_deg,
            eff_v_spread_deg,
            config.divergence,
            config.focus_exponent,
            config.bed_bleed_ratio,
            config.source_kind,
        );
        raw_weights.push((speaker, raw));
    }

    let gains = apply_pan_law_normalization(&raw_weights, config.pan_law)?;
    Ok(build_report_from_weights(
        config.layout,
        config.pan_law,
        config.azimuth_deg,
        config.elevation_deg,
        eff_h_spread_deg,
        eff_v_spread_deg,
        config.energy_tolerance,
        &raw_weights,
        &gains,
    ))
}

pub fn compare_divergence_spread_sweep(
    base_config: &DivergenceConfig,
    steps: usize,
) -> Result<Vec<DivergencePanReport>, DivergenceSpecError> {
    if steps < 2 {
        return Err(DivergenceSpecError::InvalidSweepSteps(
            "发散度扫描步数至少需要 2 步".to_string(),
        ));
    }
    let mut reports = Vec::with_capacity(steps);
    let denom = (steps - 1) as f64;
    for index in 0..steps {
        let mut cfg = base_config.clone();
        cfg.divergence = (index as f64) / denom;
        reports.push(compute_divergence_pan_report(&cfg)?);
    }
    Ok(reports)
}

pub fn blend_object_and_bed_reports(
    object_report: &DivergencePanReport,
    bed_report: &DivergencePanReport,
    bed_mix: f64,
    pan_law: PanLawKind,
) -> Result<DivergencePanReport, DivergenceSpecError> {
    if !bed_mix.is_finite() || !(0.0..=1.0).contains(&bed_mix) {
        return Err(DivergenceSpecError::InvalidBlendRatio(
            "对象与声床混合比例必须位于 0.0 至 1.0 之间".to_string(),
        ));
    }

    let mut channels = BTreeSet::new();
    for key in object_report.weights.keys() {
        channels.insert(key.clone());
    }
    for key in bed_report.weights.keys() {
        channels.insert(key.clone());
    }
    if channels.is_empty() {
        return Err(DivergenceSpecError::EmptySpeakerLayout(
            "混合报告不包含任何有效声道".to_string(),
        ));
    }

    let mut raw_weights = Vec::with_capacity(channels.len());
    for channel in channels {
        let obj_item = object_report.weights.get(&channel);
        let bed_item = bed_report.weights.get(&channel);
        let obj_gain = obj_item.map(|w| w.normalized_gain).unwrap_or(0.0);
        let bed_gain = bed_item.map(|w| w.normalized_gain).unwrap_or(0.0);
        let az = obj_item.or(bed_item).map(|w| w.azimuth_deg).unwrap_or(0.0);
        let el = obj_item
            .or(bed_item)
            .map(|w| w.elevation_deg)
            .unwrap_or(0.0);
        let is_height = el.abs() > 15.0;

        let blended = ((1.0 - bed_mix) * obj_gain * obj_gain + bed_mix * bed_gain * bed_gain)
            .max(0.0)
            .sqrt();
        raw_weights.push((
            SpeakerSpec {
                channel,
                azimuth_deg: az,
                elevation_deg: el,
                is_height,
            },
            blended,
        ));
    }

    let gains = apply_pan_law_normalization(&raw_weights, pan_law)?;
    let eff_h = (1.0 - bed_mix) * object_report.effective_horizontal_spread_deg
        + bed_mix * bed_report.effective_horizontal_spread_deg;
    let eff_v = (1.0 - bed_mix) * object_report.effective_vertical_spread_deg
        + bed_mix * bed_report.effective_vertical_spread_deg;

    Ok(build_report_from_weights(
        object_report.layout,
        pan_law,
        0.0,
        0.0,
        eff_h,
        eff_v,
        1e-6,
        &raw_weights,
        &gains,
    ))
}

#[cfg(test)]
mod tests;
