use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FollowerLinkId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterTargetId {
    pub track_id: u64,
    pub slot_id: u32,
    pub param_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioTapPoint {
    TrackPreFader,
    TrackPostFader,
    BusOutput,
    ExternalSidechain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelTapMode {
    StereoSum,
    StereoMax,
    LeftOnly,
    RightOnly,
    MidOnly,
    SideOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioSourceTap {
    pub tap_point: AudioTapPoint,
    pub source_id: u64,
    pub channel_mode: ChannelTapMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DetectorMode {
    Peak,
    Rms,
    TruePeakApprox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransferCurveKind {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    GateThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityMode {
    Positive,
    Negative,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFollowerConfig {
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub detector_mode: DetectorMode,
    pub pre_gain_db: f64,
    pub noise_floor_db: f64,
    pub bandpass_low_hz: Option<f64>,
    pub bandpass_high_hz: Option<f64>,
    pub sample_rate_hz: f64,
}

impl Default for EnvelopeFollowerConfig {
    fn default() -> Self {
        Self {
            attack_ms: 8.0,
            release_ms: 120.0,
            hold_ms: 0.0,
            detector_mode: DetectorMode::Rms,
            pre_gain_db: 0.0,
            noise_floor_db: -60.0,
            bandpass_low_hz: None,
            bandpass_high_hz: None,
            sample_rate_hz: 48_000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkMappingConfig {
    pub curve: TransferCurveKind,
    pub curve_shape: f64,
    pub polarity: PolarityMode,
    pub depth: f64,
    pub offset: f64,
    pub min_output: f64,
    pub max_output: f64,
    pub threshold_norm: f64,
    pub invert_target: bool,
    pub smoothing_ms: f64,
    pub hysteresis_norm: f64,
}

impl Default for LinkMappingConfig {
    fn default() -> Self {
        Self {
            curve: TransferCurveKind::Linear,
            curve_shape: 1.0,
            polarity: PolarityMode::Positive,
            depth: 0.5,
            offset: 0.0,
            min_output: 0.0,
            max_output: 1.0,
            threshold_norm: 0.25,
            invert_target: false,
            smoothing_ms: 5.0,
            hysteresis_norm: 0.02,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioFollowerLink {
    pub id: FollowerLinkId,
    pub label: String,
    pub source: AudioSourceTap,
    pub target: ParameterTargetId,
    pub follower: EnvelopeFollowerConfig,
    pub mapping: LinkMappingConfig,
    pub bypassed: bool,
    pub priority: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FollowerEnvelopeState {
    pub envelope_norm: f64,
    pub hold_remaining_samples: u64,
    pub smoothed_output: f64,
    pub last_gate_open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowerTelemetrySnapshot {
    pub link_count: usize,
    pub active_count: usize,
    pub bypassed_count: usize,
    pub unique_sources: usize,
    pub unique_targets: usize,
    pub has_feedback_cycle: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowerLinkError {
    EmptyLabel,
    LabelTooLong { length: usize },
    NonFiniteValue { field: &'static str },
    OutOfRange { field: &'static str },
    InvalidBandpassOrder,
    InvalidOutputBounds,
    DuplicateLinkId(FollowerLinkId),
    DuplicateSourceTargetBinding { source_id: u64, track_id: u64 },
    LinkNotFound(FollowerLinkId),
    InvalidSampleInput,
}

impl fmt::Display for FollowerLinkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => formatter.write_str("联动映射标签不能为空"),
            Self::LabelTooLong { length } => {
                write!(formatter, "联动映射标签长度 {length} 超出上限 64 个字符")
            }
            Self::NonFiniteValue { field } => {
                write!(formatter, "字段 {field} 必须为有限数值")
            }
            Self::OutOfRange { field } => {
                write!(formatter, "字段 {field} 超出有效范围")
            }
            Self::InvalidBandpassOrder => {
                formatter.write_str("侧链带通滤波器下限频率必须严格小于上限频率")
            }
            Self::InvalidOutputBounds => formatter.write_str("输出映射下限必须小于或等于上限"),
            Self::DuplicateLinkId(id) => {
                write!(formatter, "联动映射编号 {} 已存在", id.0)
            }
            Self::DuplicateSourceTargetBinding {
                source_id,
                track_id,
            } => {
                write!(
                    formatter,
                    "音频源 {source_id} 到目标轨道 {track_id} 的相同参数联动已存在"
                )
            }
            Self::LinkNotFound(id) => {
                write!(formatter, "未找到编号为 {} 的联动映射", id.0)
            }
            Self::InvalidSampleInput => formatter.write_str("输入音频采样值必须为有限数值"),
        }
    }
}

impl Error for FollowerLinkError {}

fn ensure_finite_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<f64, FollowerLinkError> {
    if !value.is_finite() {
        return Err(FollowerLinkError::NonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(FollowerLinkError::OutOfRange { field });
    }
    Ok(value)
}

pub fn db_to_linear(db: f64) -> Result<f64, FollowerLinkError> {
    if !db.is_finite() {
        return Err(FollowerLinkError::NonFiniteValue { field: "db" });
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> Result<f64, FollowerLinkError> {
    if !linear.is_finite() {
        return Err(FollowerLinkError::NonFiniteValue { field: "linear" });
    }
    let clamped = linear.abs().max(1.0e-12);
    Ok(20.0 * clamped.log10())
}

pub fn validate_follower_config(config: &EnvelopeFollowerConfig) -> Result<(), FollowerLinkError> {
    ensure_finite_range(config.attack_ms, 0.1, 500.0, "attack_ms")?;
    ensure_finite_range(config.release_ms, 1.0, 5_000.0, "release_ms")?;
    ensure_finite_range(config.hold_ms, 0.0, 1_000.0, "hold_ms")?;
    ensure_finite_range(config.pre_gain_db, -36.0, 36.0, "pre_gain_db")?;
    ensure_finite_range(config.noise_floor_db, -120.0, 0.0, "noise_floor_db")?;
    ensure_finite_range(config.sample_rate_hz, 8_000.0, 384_000.0, "sample_rate_hz")?;

    if let Some(low_hz) = config.bandpass_low_hz {
        ensure_finite_range(low_hz, 20.0, 24_000.0, "bandpass_low_hz")?;
    }
    if let Some(high_hz) = config.bandpass_high_hz {
        ensure_finite_range(high_hz, 20.0, 24_000.0, "bandpass_high_hz")?;
    }
    if let (Some(low_hz), Some(high_hz)) = (config.bandpass_low_hz, config.bandpass_high_hz)
        && low_hz >= high_hz
    {
        return Err(FollowerLinkError::InvalidBandpassOrder);
    }
    Ok(())
}

pub fn validate_mapping_config(config: &LinkMappingConfig) -> Result<(), FollowerLinkError> {
    ensure_finite_range(config.curve_shape, 0.25, 4.0, "curve_shape")?;
    ensure_finite_range(config.depth, 0.0, 1.0, "depth")?;
    ensure_finite_range(config.offset, -1.0, 1.0, "offset")?;
    let min_out = ensure_finite_range(config.min_output, 0.0, 1.0, "min_output")?;
    let max_out = ensure_finite_range(config.max_output, 0.0, 1.0, "max_output")?;
    if min_out > max_out {
        return Err(FollowerLinkError::InvalidOutputBounds);
    }
    ensure_finite_range(config.threshold_norm, 0.0, 1.0, "threshold_norm")?;
    ensure_finite_range(config.smoothing_ms, 0.0, 500.0, "smoothing_ms")?;
    ensure_finite_range(config.hysteresis_norm, 0.0, 0.25, "hysteresis_norm")?;
    Ok(())
}

pub fn validate_link(link: &AudioFollowerLink) -> Result<(), FollowerLinkError> {
    let trimmed_len = link.label.trim().chars().count();
    if trimmed_len == 0 {
        return Err(FollowerLinkError::EmptyLabel);
    }
    if trimmed_len > 64 {
        return Err(FollowerLinkError::LabelTooLong {
            length: trimmed_len,
        });
    }
    validate_follower_config(&link.follower)?;
    validate_mapping_config(&link.mapping)?;
    Ok(())
}

pub fn extract_tap_level(
    left: f64,
    right: f64,
    channel_mode: ChannelTapMode,
    detector_mode: DetectorMode,
) -> Result<f64, FollowerLinkError> {
    if !left.is_finite() || !right.is_finite() {
        return Err(FollowerLinkError::InvalidSampleInput);
    }
    let raw = match channel_mode {
        ChannelTapMode::StereoSum => 0.5 * (left.abs() + right.abs()),
        ChannelTapMode::StereoMax => left.abs().max(right.abs()),
        ChannelTapMode::LeftOnly => left.abs(),
        ChannelTapMode::RightOnly => right.abs(),
        ChannelTapMode::MidOnly => (0.5 * (left + right)).abs(),
        ChannelTapMode::SideOnly => (0.5 * (left - right)).abs(),
    };
    let detected = match detector_mode {
        DetectorMode::Peak => raw,
        DetectorMode::Rms => (0.5 * (raw * raw + raw * raw)).sqrt(),
        DetectorMode::TruePeakApprox => (raw * 1.05).min(4.0),
    };
    Ok(detected)
}

pub fn attack_release_coeff(time_ms: f64, sample_rate_hz: f64) -> Result<f64, FollowerLinkError> {
    ensure_finite_range(time_ms, 0.0, 5_000.0, "time_ms")?;
    ensure_finite_range(sample_rate_hz, 8_000.0, 384_000.0, "sample_rate_hz")?;
    if time_ms <= f64::EPSILON {
        return Ok(0.0);
    }
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    Ok((-1.0 / tau_samples).exp().clamp(0.0, 1.0))
}

pub fn normalize_detector_level(
    linear_level: f64,
    pre_gain_db: f64,
    noise_floor_db: f64,
) -> Result<f64, FollowerLinkError> {
    if !linear_level.is_finite() {
        return Err(FollowerLinkError::InvalidSampleInput);
    }
    ensure_finite_range(pre_gain_db, -36.0, 36.0, "pre_gain_db")?;
    ensure_finite_range(noise_floor_db, -120.0, 0.0, "noise_floor_db")?;

    let gained = linear_level.abs() * db_to_linear(pre_gain_db)?;
    let level_db = linear_to_db(gained)?;
    if level_db <= noise_floor_db {
        return Ok(0.0);
    }
    let span = (0.0 - noise_floor_db).max(1.0);
    Ok(((level_db - noise_floor_db) / span).clamp(0.0, 1.0))
}

pub fn apply_transfer_curve(
    input_norm: f64,
    curve: TransferCurveKind,
    curve_shape: f64,
    threshold_norm: f64,
) -> Result<f64, FollowerLinkError> {
    let x = ensure_finite_range(input_norm, 0.0, 1.0, "input_norm")?;
    let shape = ensure_finite_range(curve_shape, 0.25, 4.0, "curve_shape")?;
    let threshold = ensure_finite_range(threshold_norm, 0.0, 1.0, "threshold_norm")?;

    let shaped = match curve {
        TransferCurveKind::Linear => x,
        TransferCurveKind::Exponential => x.powf(shape),
        TransferCurveKind::Logarithmic => 1.0 - (1.0 - x).powf(shape),
        TransferCurveKind::SCurve => {
            let smooth = x * x * (3.0 - 2.0 * x);
            smooth.powf(shape)
        }
        TransferCurveKind::GateThreshold => {
            if x >= threshold {
                1.0
            } else {
                0.0
            }
        }
    };
    Ok(shaped.clamp(0.0, 1.0))
}

pub fn map_envelope_to_parameter(
    envelope_norm: f64,
    base_value: f64,
    mapping: &LinkMappingConfig,
) -> Result<f64, FollowerLinkError> {
    let env = ensure_finite_range(envelope_norm, 0.0, 1.0, "envelope_norm")?;
    let base = ensure_finite_range(base_value, 0.0, 1.0, "base_value")?;
    validate_mapping_config(mapping)?;

    let curved = apply_transfer_curve(
        env,
        mapping.curve,
        mapping.curve_shape,
        mapping.threshold_norm,
    )?;
    let directed = if mapping.invert_target {
        1.0 - curved
    } else {
        curved
    };
    let delta = match mapping.polarity {
        PolarityMode::Positive => directed * mapping.depth,
        PolarityMode::Negative => -directed * mapping.depth,
        PolarityMode::Bipolar => (directed * 2.0 - 1.0) * mapping.depth,
    };
    let shifted = (base + delta + mapping.offset).clamp(0.0, 1.0);
    Ok(shifted.clamp(mapping.min_output, mapping.max_output))
}

pub fn step_envelope_state(
    state: &mut FollowerEnvelopeState,
    raw_left: f64,
    raw_right: f64,
    source: &AudioSourceTap,
    follower: &EnvelopeFollowerConfig,
    mapping: &LinkMappingConfig,
) -> Result<f64, FollowerLinkError> {
    validate_follower_config(follower)?;
    validate_mapping_config(mapping)?;

    let tap_level = extract_tap_level(
        raw_left,
        raw_right,
        source.channel_mode,
        follower.detector_mode,
    )?;
    let target_norm =
        normalize_detector_level(tap_level, follower.pre_gain_db, follower.noise_floor_db)?;

    let hold_samples = ((follower.hold_ms * 0.001) * follower.sample_rate_hz)
        .round()
        .max(0.0) as u64;
    let attack_coeff = attack_release_coeff(follower.attack_ms, follower.sample_rate_hz)?;
    let release_coeff = attack_release_coeff(follower.release_ms, follower.sample_rate_hz)?;

    let next_env = if target_norm >= state.envelope_norm {
        state.hold_remaining_samples = hold_samples;
        attack_coeff * state.envelope_norm + (1.0 - attack_coeff) * target_norm
    } else if state.hold_remaining_samples > 0 {
        state.hold_remaining_samples = state.hold_remaining_samples.saturating_sub(1);
        state.envelope_norm
    } else {
        release_coeff * state.envelope_norm + (1.0 - release_coeff) * target_norm
    };
    state.envelope_norm = next_env.clamp(0.0, 1.0);

    let effective_env = if mapping.curve == TransferCurveKind::GateThreshold {
        let open_thresh = mapping.threshold_norm;
        let close_thresh = (mapping.threshold_norm - mapping.hysteresis_norm).max(0.0);
        if state.last_gate_open {
            if state.envelope_norm < close_thresh {
                state.last_gate_open = false;
            }
        } else if state.envelope_norm >= open_thresh {
            state.last_gate_open = true;
        }
        if state.last_gate_open { 1.0 } else { 0.0 }
    } else {
        state.envelope_norm
    };

    let smooth_coeff = attack_release_coeff(mapping.smoothing_ms, follower.sample_rate_hz)?;
    state.smoothed_output = (smooth_coeff * state.smoothed_output
        + (1.0 - smooth_coeff) * effective_env)
        .clamp(0.0, 1.0);
    Ok(state.smoothed_output)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioFollowerRegistry {
    links: BTreeMap<FollowerLinkId, AudioFollowerLink>,
    source_target_index: BTreeMap<(AudioSourceTap, ParameterTargetId), FollowerLinkId>,
}

impl AudioFollowerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.links.len()
    }

    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    pub fn get(&self, id: FollowerLinkId) -> Option<&AudioFollowerLink> {
        self.links.get(&id)
    }

    pub fn register(&mut self, link: AudioFollowerLink) -> Result<(), FollowerLinkError> {
        validate_link(&link)?;
        if self.links.contains_key(&link.id) {
            return Err(FollowerLinkError::DuplicateLinkId(link.id));
        }
        let key = (link.source, link.target);
        if self.source_target_index.contains_key(&key) {
            return Err(FollowerLinkError::DuplicateSourceTargetBinding {
                source_id: link.source.source_id,
                track_id: link.target.track_id,
            });
        }
        let id = link.id;
        self.links.insert(id, link);
        self.source_target_index.insert(key, id);
        Ok(())
    }

    pub fn remove(&mut self, id: FollowerLinkId) -> Result<AudioFollowerLink, FollowerLinkError> {
        let removed = self
            .links
            .remove(&id)
            .ok_or(FollowerLinkError::LinkNotFound(id))?;
        self.source_target_index
            .remove(&(removed.source, removed.target));
        Ok(removed)
    }

    pub fn set_bypassed(
        &mut self,
        id: FollowerLinkId,
        bypassed: bool,
    ) -> Result<(), FollowerLinkError> {
        let link = self
            .links
            .get_mut(&id)
            .ok_or(FollowerLinkError::LinkNotFound(id))?;
        link.bypassed = bypassed;
        Ok(())
    }

    pub fn links_for_target(&self, target: ParameterTargetId) -> Vec<&AudioFollowerLink> {
        let mut matched: Vec<&AudioFollowerLink> = self
            .links
            .values()
            .filter(|link| link.target == target)
            .collect();
        matched.sort_by_key(|link| (link.priority, link.id));
        matched
    }

    pub fn links_for_source_track(&self, source_id: u64) -> Vec<&AudioFollowerLink> {
        let mut matched: Vec<&AudioFollowerLink> = self
            .links
            .values()
            .filter(|link| link.source.source_id == source_id)
            .collect();
        matched.sort_by_key(|link| (link.priority, link.id));
        matched
    }

    pub fn evaluate_target_modulation(
        &self,
        target: ParameterTargetId,
        base_value: f64,
        envelope_by_link: &BTreeMap<FollowerLinkId, f64>,
    ) -> Result<f64, FollowerLinkError> {
        let mut value = ensure_finite_range(base_value, 0.0, 1.0, "base_value")?;
        for link in self.links_for_target(target) {
            if link.bypassed {
                continue;
            }
            if let Some(&env) = envelope_by_link.get(&link.id) {
                value = map_envelope_to_parameter(env, value, &link.mapping)?;
            }
        }
        Ok(value.clamp(0.0, 1.0))
    }

    pub fn has_track_feedback_cycle(&self) -> bool {
        let mut adjacency: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
        for link in self.links.values() {
            if link.bypassed {
                continue;
            }
            if matches!(
                link.source.tap_point,
                AudioTapPoint::TrackPreFader | AudioTapPoint::TrackPostFader
            ) {
                adjacency
                    .entry(link.source.source_id)
                    .or_default()
                    .insert(link.target.track_id);
            }
        }

        let mut visited: BTreeSet<u64> = BTreeSet::new();
        let mut active_stack: BTreeSet<u64> = BTreeSet::new();
        let nodes: Vec<u64> = adjacency.keys().copied().collect();

        for start in nodes {
            if visited.contains(&start) {
                continue;
            }
            let mut frames: Vec<(u64, Vec<u64>, usize)> = vec![(
                start,
                adjacency
                    .get(&start)
                    .map(|set| set.iter().copied().collect())
                    .unwrap_or_default(),
                0,
            )];
            active_stack.insert(start);
            visited.insert(start);

            while let Some((node, neighbors, next_idx)) = frames.last_mut() {
                if *next_idx >= neighbors.len() {
                    active_stack.remove(node);
                    frames.pop();
                    continue;
                }
                let neighbor = neighbors[*next_idx];
                *next_idx += 1;
                if active_stack.contains(&neighbor) {
                    return true;
                }
                if visited.insert(neighbor) {
                    active_stack.insert(neighbor);
                    let next_neighbors = adjacency
                        .get(&neighbor)
                        .map(|set| set.iter().copied().collect())
                        .unwrap_or_default();
                    frames.push((neighbor, next_neighbors, 0));
                }
            }
        }
        false
    }

    pub fn telemetry_snapshot(&self) -> FollowerTelemetrySnapshot {
        let mut active_count = 0usize;
        let mut bypassed_count = 0usize;
        let mut sources: BTreeSet<AudioSourceTap> = BTreeSet::new();
        let mut targets: BTreeSet<ParameterTargetId> = BTreeSet::new();

        for link in self.links.values() {
            if link.bypassed {
                bypassed_count += 1;
            } else {
                active_count += 1;
            }
            sources.insert(link.source);
            targets.insert(link.target);
        }

        FollowerTelemetrySnapshot {
            link_count: self.links.len(),
            active_count,
            bypassed_count,
            unique_sources: sources.len(),
            unique_targets: targets.len(),
            has_feedback_cycle: self.has_track_feedback_cycle(),
        }
    }
}

#[cfg(test)]
mod tests;
