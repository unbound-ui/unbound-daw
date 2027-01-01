use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_VOICE_CHANNEL: u8 = 15;
const MIN_PITCH_BEND_SEMITONES: u8 = 1;
const MAX_PITCH_BEND_SEMITONES: u8 = 96;
const PITCH_BEND_14_MAX: u16 = 16_383;
const PITCH_BEND_14_CENTER: u16 = 8_192;
const CC74_MAX: u8 = 127;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_SLEW_MS: f64 = 10_000.0;
const MAX_CURVE_NODES: usize = 65_536;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum MpeSlidePitchError {
    NonFiniteValue {
        field: &'static str,
    },
    InvalidVoiceChannel {
        channel: u8,
    },
    InvalidPitchBendRange {
        semitones: u8,
    },
    InvalidPitchBend14 {
        raw: u16,
    },
    InvalidCc74 {
        raw: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidSlewTime {
        slew_ms: f64,
    },
    InvalidTension {
        tension: f64,
    },
    InvalidDeadzoneRadius {
        radius: f64,
    },
    InvalidSnapStrength {
        strength: f64,
    },
    InvalidSnapStep {
        step: f64,
    },
    InvalidNodeOrder {
        previous_tick: u64,
        current_tick: u64,
    },
    TooManyNodes {
        count: usize,
        limit: usize,
    },
    EmptyLane,
    ValueOutOfBounds {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidCompressionTolerance {
        field: &'static str,
        value: f64,
    },
    VoiceNotRegistered {
        channel: u8,
    },
}

impl MpeSlidePitchError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteValue { field } => {
                format!("字段“{field}”包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidVoiceChannel { channel } => {
                format!("MPE 声部通道 {channel} 越界，合法范围为 0..={MAX_VOICE_CHANNEL}")
            }
            Self::InvalidPitchBendRange { semitones } => format!(
                "弯音范围 {semitones} 半音越界，合法范围为 {MIN_PITCH_BEND_SEMITONES}..={MAX_PITCH_BEND_SEMITONES}"
            ),
            Self::InvalidPitchBend14 { raw } => {
                format!("14 位弯音值 {raw} 越界，合法范围为 0..={PITCH_BEND_14_MAX}")
            }
            Self::InvalidCc74 { raw } => {
                format!("CC74 滑奏值 {raw} 越界，合法范围为 0..={CC74_MAX}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => format!(
                "采样率 {sample_rate_hz:.1} Hz 越界，合法范围为 {MIN_SAMPLE_RATE_HZ:.0}..={MAX_SAMPLE_RATE_HZ:.0} Hz"
            ),
            Self::InvalidSlewTime { slew_ms } => {
                format!("滞后平滑时间 {slew_ms:.3} ms 越界，合法范围为 0.0..={MAX_SLEW_MS:.0} ms")
            }
            Self::InvalidTension { tension } => {
                format!("曲线张力系数 {tension:.4} 越界，合法范围为 -1.0..=1.0")
            }
            Self::InvalidDeadzoneRadius { radius } => {
                format!("死区半径 {radius:.6} 越界，合法范围为 0.0..=0.5")
            }
            Self::InvalidSnapStrength { strength } => {
                format!("吸附强度 {strength:.4} 越界，合法范围为 0.0..=1.0")
            }
            Self::InvalidSnapStep { step } => {
                format!("量化吸附步进 {step:.6} 必须严格大于 0.0")
            }
            Self::InvalidNodeOrder {
                previous_tick,
                current_tick,
            } => format!(
                "自动化节点时刻未严格递增：前一点 {previous_tick} tick，当前点 {current_tick} tick"
            ),
            Self::TooManyNodes { count, limit } => {
                format!("自动化节点数量 {count} 超过上限 {limit}")
            }
            Self::EmptyLane => "自动化曲线车道为空，无法执行采样或压缩".to_string(),
            Self::ValueOutOfBounds {
                field,
                value,
                min,
                max,
            } => {
                format!("字段“{field}”数值 {value:.6} 越界，合法范围为 {min:.6}..={max:.6}")
            }
            Self::InvalidCompressionTolerance { field, value } => {
                format!("压缩容差字段“{field}”数值 {value:.6} 非法，必须为非负有限值")
            }
            Self::VoiceNotRegistered { channel } => {
                format!("声部通道 {channel} 尚未在平滑器银行中注册")
            }
        }
    }
}

impl fmt::Display for MpeSlidePitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for MpeSlidePitchError {}

fn require_finite(field: &'static str, value: f64) -> Result<f64, MpeSlidePitchError> {
    if value.is_finite() {
        Ok(if value == 0.0 { 0.0 } else { value })
    } else {
        Err(MpeSlidePitchError::NonFiniteValue { field })
    }
}

fn require_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, MpeSlidePitchError> {
    let clean = require_finite(field, value)?;
    if clean < min || clean > max {
        Err(MpeSlidePitchError::ValueOutOfBounds {
            field,
            value: clean,
            min,
            max,
        })
    } else {
        Ok(clean)
    }
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let norm = if value == 0.0 { 0.0 } else { value };
    fnv1a_bytes(hash, &norm.to_bits().to_le_bytes());
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveSegmentShape {
    Linear,
    Hold,
    EaseIn,
    EaseOut,
    SCurve,
    ExponentialTension { tension: f64 },
}

impl CurveSegmentShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Hold => "阶梯保持",
            Self::EaseIn => "缓入",
            Self::EaseOut => "缓出",
            Self::SCurve => "S 型平滑",
            Self::ExponentialTension { .. } => "张力指数",
        }
    }

    pub fn validate(self) -> Result<(), MpeSlidePitchError> {
        if let Self::ExponentialTension { tension } = self {
            let clean = require_finite("曲线张力系数", tension)?;
            if !(-1.0..=1.0).contains(&clean) {
                return Err(MpeSlidePitchError::InvalidTension { tension: clean });
            }
        }
        Ok(())
    }

    fn shape_code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Hold => 1,
            Self::EaseIn => 2,
            Self::EaseOut => 3,
            Self::SCurve => 4,
            Self::ExponentialTension { .. } => 5,
        }
    }

    pub fn evaluate_progress(self, t: f64) -> Result<f64, MpeSlidePitchError> {
        self.validate()?;
        let clamped = require_range("分段插值进度", t, 0.0, 1.0)?;
        let out = match self {
            Self::Linear => clamped,
            Self::Hold => {
                if clamped >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::EaseIn => clamped * clamped,
            Self::EaseOut => 1.0 - (1.0 - clamped) * (1.0 - clamped),
            Self::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
            Self::ExponentialTension { tension } => {
                let power = 1.0 + tension.abs() * 3.0;
                if tension >= 0.0 {
                    clamped.powf(power)
                } else {
                    1.0 - (1.0 - clamped).powf(power)
                }
            }
        };
        Ok(out.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchBendRange {
    semitones: u8,
}

impl PitchBendRange {
    pub fn new(semitones: u8) -> Result<Self, MpeSlidePitchError> {
        if !(MIN_PITCH_BEND_SEMITONES..=MAX_PITCH_BEND_SEMITONES).contains(&semitones) {
            return Err(MpeSlidePitchError::InvalidPitchBendRange { semitones });
        }
        Ok(Self { semitones })
    }

    pub fn mpe_default() -> Self {
        Self { semitones: 48 }
    }

    pub fn semitones(self) -> u8 {
        self.semitones
    }

    pub fn semitones_to_normalized(self, semitones: f64) -> Result<f64, MpeSlidePitchError> {
        let max_st = f64::from(self.semitones);
        let value = require_finite("半音偏移", semitones)?;
        Ok((value / max_st).clamp(-1.0, 1.0))
    }

    pub fn normalized_to_semitones(self, normalized: f64) -> Result<f64, MpeSlidePitchError> {
        let norm = require_range("归一化弯音值", normalized, -1.0, 1.0)?;
        Ok(norm * f64::from(self.semitones))
    }

    pub fn semitones_to_cents(self, semitones: f64) -> Result<f64, MpeSlidePitchError> {
        let clamped = require_finite("半音偏移", semitones)?;
        let max_st = f64::from(self.semitones);
        Ok(clamped.clamp(-max_st, max_st) * 100.0)
    }

    pub fn normalized_to_bend14(self, normalized: f64) -> Result<u16, MpeSlidePitchError> {
        let norm = require_range("归一化弯音值", normalized, -1.0, 1.0)?;
        let raw = if norm >= 0.0 {
            f64::from(PITCH_BEND_14_CENTER)
                + norm * f64::from(PITCH_BEND_14_MAX - PITCH_BEND_14_CENTER)
        } else {
            f64::from(PITCH_BEND_14_CENTER) + norm * f64::from(PITCH_BEND_14_CENTER)
        };
        Ok(raw.round().clamp(0.0, f64::from(PITCH_BEND_14_MAX)) as u16)
    }

    pub fn bend14_to_normalized(self, raw: u16) -> Result<f64, MpeSlidePitchError> {
        if raw > PITCH_BEND_14_MAX {
            return Err(MpeSlidePitchError::InvalidPitchBend14 { raw });
        }
        let norm = if raw >= PITCH_BEND_14_CENTER {
            f64::from(raw - PITCH_BEND_14_CENTER)
                / f64::from(PITCH_BEND_14_MAX - PITCH_BEND_14_CENTER)
        } else {
            -f64::from(PITCH_BEND_14_CENTER - raw) / f64::from(PITCH_BEND_14_CENTER)
        };
        Ok(norm.clamp(-1.0, 1.0))
    }

    pub fn bend14_to_semitones(self, raw: u16) -> Result<f64, MpeSlidePitchError> {
        let norm = self.bend14_to_normalized(raw)?;
        self.normalized_to_semitones(norm)
    }

    pub fn semitones_to_bend14(self, semitones: f64) -> Result<u16, MpeSlidePitchError> {
        let norm = self.semitones_to_normalized(semitones)?;
        self.normalized_to_bend14(norm)
    }
}

pub fn cc74_to_normalized(raw: u8) -> Result<f64, MpeSlidePitchError> {
    if raw > CC74_MAX {
        return Err(MpeSlidePitchError::InvalidCc74 { raw });
    }
    Ok(f64::from(raw) / f64::from(CC74_MAX))
}

pub fn normalized_to_cc74(normalized: f64) -> Result<u8, MpeSlidePitchError> {
    let norm = require_range("归一化滑奏值", normalized, 0.0, 1.0)?;
    Ok((norm * f64::from(CC74_MAX))
        .round()
        .clamp(0.0, f64::from(CC74_MAX)) as u8)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadzoneSnapSpec {
    center_value: f64,
    deadzone_radius: f64,
    snap_strength: f64,
    semitone_snap_step: Option<f64>,
}

impl DeadzoneSnapSpec {
    pub fn new(
        center_value: f64,
        deadzone_radius: f64,
        snap_strength: f64,
        semitone_snap_step: Option<f64>,
    ) -> Result<Self, MpeSlidePitchError> {
        let center = require_range("死区中心值", center_value, -1.0, 1.0)?;
        let radius = require_finite("死区半径", deadzone_radius)?;
        if !(0.0..=0.5).contains(&radius) {
            return Err(MpeSlidePitchError::InvalidDeadzoneRadius { radius });
        }
        let strength = require_finite("吸附强度", snap_strength)?;
        if !(0.0..=1.0).contains(&strength) {
            return Err(MpeSlidePitchError::InvalidSnapStrength { strength });
        }
        let step = match semitone_snap_step {
            Some(s) => {
                let clean = require_finite("量化吸附步进", s)?;
                if clean <= 0.0 {
                    return Err(MpeSlidePitchError::InvalidSnapStep { step: clean });
                }
                Some(clean)
            }
            None => None,
        };
        Ok(Self {
            center_value: center,
            deadzone_radius: radius,
            snap_strength: strength,
            semitone_snap_step: step,
        })
    }

    pub fn pitch_center_default() -> Self {
        Self {
            center_value: 0.0,
            deadzone_radius: 0.02,
            snap_strength: 0.0,
            semitone_snap_step: None,
        }
    }

    pub fn apply_normalized(self, value: f64) -> Result<f64, MpeSlidePitchError> {
        let clean = require_range("待吸附归一化值", value, -1.0, 1.0)?;
        let delta = clean - self.center_value;
        let abs_delta = delta.abs();
        let after_deadzone = if abs_delta <= self.deadzone_radius {
            self.center_value
        } else if delta > 0.0 {
            let span = (1.0 - self.center_value - self.deadzone_radius).max(1e-9);
            let t = (delta - self.deadzone_radius) / span;
            self.center_value + t * (1.0 - self.center_value)
        } else {
            let span = (self.center_value - (-1.0) - self.deadzone_radius).max(1e-9);
            let t = (abs_delta - self.deadzone_radius) / span;
            self.center_value - t * (self.center_value + 1.0)
        };
        Ok(after_deadzone.clamp(-1.0, 1.0))
    }

    pub fn apply_semitone_snap(
        self,
        semitones: f64,
        range: PitchBendRange,
    ) -> Result<f64, MpeSlidePitchError> {
        let max_st = f64::from(range.semitones());
        let clean = require_range("待吸附半音值", semitones, -max_st, max_st)?;
        let norm = range.semitones_to_normalized(clean)?;
        let deadzoned_norm = self.apply_normalized(norm)?;
        let deadzoned_st = range.normalized_to_semitones(deadzoned_norm)?;
        let snapped = match self.semitone_snap_step {
            Some(step) if self.snap_strength > 0.0 => {
                let target = (deadzoned_st / step).round() * step;
                deadzoned_st + (target - deadzoned_st) * self.snap_strength
            }
            _ => deadzoned_st,
        };
        Ok(snapped.clamp(-max_st, max_st))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationNode {
    pub tick: u64,
    pub value: f64,
    pub shape_to_next: CurveSegmentShape,
}

impl AutomationNode {
    pub fn new(
        tick: u64,
        value: f64,
        shape_to_next: CurveSegmentShape,
        min_value: f64,
        max_value: f64,
    ) -> Result<Self, MpeSlidePitchError> {
        shape_to_next.validate()?;
        let clean = require_range("自动化节点值", value, min_value, max_value)?;
        Ok(Self {
            tick,
            value: clean,
            shape_to_next,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneKind {
    SlideCc74,
    PitchBendNormalized,
}

impl LaneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SlideCc74 => "滑奏（CC74）",
            Self::PitchBendNormalized => "多维弯音",
        }
    }

    pub fn bounds(self) -> (f64, f64) {
        match self {
            Self::SlideCc74 => (0.0, 1.0),
            Self::PitchBendNormalized => (-1.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeCurveLane {
    voice_channel: u8,
    kind: LaneKind,
    nodes: Vec<AutomationNode>,
}

impl MpeCurveLane {
    pub fn new(
        voice_channel: u8,
        kind: LaneKind,
        nodes: Vec<AutomationNode>,
    ) -> Result<Self, MpeSlidePitchError> {
        if voice_channel > MAX_VOICE_CHANNEL {
            return Err(MpeSlidePitchError::InvalidVoiceChannel {
                channel: voice_channel,
            });
        }
        if nodes.is_empty() {
            return Err(MpeSlidePitchError::EmptyLane);
        }
        if nodes.len() > MAX_CURVE_NODES {
            return Err(MpeSlidePitchError::TooManyNodes {
                count: nodes.len(),
                limit: MAX_CURVE_NODES,
            });
        }
        let (min_val, max_val) = kind.bounds();
        let mut prev_tick: Option<u64> = None;
        for node in &nodes {
            node.shape_to_next.validate()?;
            let _ = require_range("自动化节点值", node.value, min_val, max_val)?;
            if let Some(previous) = prev_tick {
                if node.tick <= previous {
                    return Err(MpeSlidePitchError::InvalidNodeOrder {
                        previous_tick: previous,
                        current_tick: node.tick,
                    });
                }
            }
            prev_tick = Some(node.tick);
        }
        Ok(Self {
            voice_channel,
            kind,
            nodes,
        })
    }

    pub fn voice_channel(&self) -> u8 {
        self.voice_channel
    }

    pub fn kind(&self) -> LaneKind {
        self.kind
    }

    pub fn nodes(&self) -> &[AutomationNode] {
        &self.nodes
    }

    pub fn sample_at(&self, tick: u64) -> Result<f64, MpeSlidePitchError> {
        let Some(first) = self.nodes.first() else {
            return Err(MpeSlidePitchError::EmptyLane);
        };
        if tick <= first.tick {
            return Ok(first.value);
        }
        let Some(last) = self.nodes.last() else {
            return Err(MpeSlidePitchError::EmptyLane);
        };
        if tick >= last.tick {
            return Ok(last.value);
        }
        let idx = match self.nodes.binary_search_by_key(&tick, |node| node.tick) {
            Ok(exact) => return Ok(self.nodes[exact].value),
            Err(insert_pos) => insert_pos.saturating_sub(1),
        };
        let left = self.nodes[idx];
        let right = self.nodes[idx + 1];
        let span = (right.tick - left.tick) as f64;
        let t = ((tick - left.tick) as f64 / span).clamp(0.0, 1.0);
        let shaped = left.shape_to_next.evaluate_progress(t)?;
        Ok(left.value + (right.value - left.value) * shaped)
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_bytes(&mut hash, &[self.voice_channel]);
        let kind_code = match self.kind {
            LaneKind::SlideCc74 => 0u8,
            LaneKind::PitchBendNormalized => 1u8,
        };
        fnv1a_bytes(&mut hash, &[kind_code]);
        fnv1a_bytes(&mut hash, &(self.nodes.len() as u64).to_le_bytes());
        for node in &self.nodes {
            fnv1a_bytes(&mut hash, &node.tick.to_le_bytes());
            fnv1a_f64(&mut hash, node.value);
            fnv1a_bytes(&mut hash, &[node.shape_to_next.shape_code()]);
            if let CurveSegmentShape::ExponentialTension { tension } = node.shape_to_next {
                fnv1a_f64(&mut hash, tension);
            }
        }
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressionSpec {
    pub value_tolerance: f64,
    pub min_tick_spacing: u64,
    pub preserve_hold_nodes: bool,
}

impl CompressionSpec {
    pub fn new(
        value_tolerance: f64,
        min_tick_spacing: u64,
        preserve_hold_nodes: bool,
    ) -> Result<Self, MpeSlidePitchError> {
        let clean = require_finite("值误差容差", value_tolerance)?;
        if clean < 0.0 {
            return Err(MpeSlidePitchError::InvalidCompressionTolerance {
                field: "值误差容差",
                value: clean,
            });
        }
        Ok(Self {
            value_tolerance: clean,
            min_tick_spacing,
            preserve_hold_nodes,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompressionReport {
    pub lane: MpeCurveLane,
    pub original_count: usize,
    pub compressed_count: usize,
    pub removed_count: usize,
    pub compression_ratio: f64,
    pub max_error: f64,
    pub digest_fnv1a64: u64,
}

fn rdp_mark_range(
    nodes: &[AutomationNode],
    start: usize,
    end: usize,
    tolerance: f64,
    keep: &mut [bool],
) {
    if end <= start + 1 {
        return;
    }
    let a = nodes[start];
    let b = nodes[end];
    let span = (b.tick - a.tick) as f64;
    let mut best_idx = None;
    let mut best_err = tolerance;
    let mut idx = start + 1;
    while idx < end {
        let mid = nodes[idx];
        let t = if span > 0.0 {
            ((mid.tick - a.tick) as f64 / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let interp = a.value + (b.value - a.value) * t;
        let err = (mid.value - interp).abs();
        if err > best_err {
            best_err = err;
            best_idx = Some(idx);
        }
        idx += 1;
    }
    if let Some(split) = best_idx {
        keep[split] = true;
        rdp_mark_range(nodes, start, split, tolerance, keep);
        rdp_mark_range(nodes, split, end, tolerance, keep);
    }
}

pub fn compress_lane(
    lane: &MpeCurveLane,
    spec: CompressionSpec,
) -> Result<CompressionReport, MpeSlidePitchError> {
    let nodes = lane.nodes();
    let original_count = nodes.len();
    if original_count == 0 {
        return Err(MpeSlidePitchError::EmptyLane);
    }
    let _ = CompressionSpec::new(
        spec.value_tolerance,
        spec.min_tick_spacing,
        spec.preserve_hold_nodes,
    )?;
    if original_count <= 2 {
        let digest = lane.digest_fnv1a64();
        return Ok(CompressionReport {
            lane: lane.clone(),
            original_count,
            compressed_count: original_count,
            removed_count: 0,
            compression_ratio: 1.0,
            max_error: 0.0,
            digest_fnv1a64: digest,
        });
    }

    let mut anchors: BTreeSet<usize> = BTreeSet::new();
    anchors.insert(0);
    anchors.insert(original_count - 1);
    for (idx, node) in nodes.iter().enumerate() {
        let is_non_linear = !matches!(node.shape_to_next, CurveSegmentShape::Linear);
        let prev_non_linear =
            idx > 0 && !matches!(nodes[idx - 1].shape_to_next, CurveSegmentShape::Linear);
        if spec.preserve_hold_nodes
            && (matches!(node.shape_to_next, CurveSegmentShape::Hold)
                || (idx > 0 && matches!(nodes[idx - 1].shape_to_next, CurveSegmentShape::Hold)))
        {
            anchors.insert(idx);
        } else if is_non_linear || prev_non_linear {
            anchors.insert(idx);
        }
    }

    let mut keep = vec![false; original_count];
    let anchor_list: Vec<usize> = anchors.into_iter().collect();
    for &a in &anchor_list {
        keep[a] = true;
    }
    for pair in anchor_list.windows(2) {
        let start = pair[0];
        let end = pair[1];
        if matches!(nodes[start].shape_to_next, CurveSegmentShape::Linear) {
            rdp_mark_range(nodes, start, end, spec.value_tolerance, &mut keep);
        } else {
            let mut k = start + 1;
            while k < end {
                keep[k] = true;
                k += 1;
            }
        }
    }

    let mut reduced: Vec<AutomationNode> = Vec::new();
    for (idx, &flag) in keep.iter().enumerate() {
        if !flag {
            continue;
        }
        let is_endpoint = idx == 0 || idx == original_count - 1;
        if !is_endpoint
            && spec.min_tick_spacing > 0
            && let Some(prev) = reduced.last()
            && nodes[idx].tick - prev.tick < spec.min_tick_spacing
        {
            continue;
        }
        reduced.push(nodes[idx]);
    }

    if reduced.last().map(|n| n.tick) != Some(nodes[original_count - 1].tick) {
        reduced.push(nodes[original_count - 1]);
    }

    let compressed_lane = MpeCurveLane::new(lane.voice_channel(), lane.kind(), reduced)?;
    let mut max_error = 0.0f64;
    for node in nodes {
        let approx = compressed_lane.sample_at(node.tick)?;
        let err = (node.value - approx).abs();
        if err > max_error {
            max_error = err;
        }
    }

    let compressed_count = compressed_lane.nodes().len();
    let removed_count = original_count.saturating_sub(compressed_count);
    let compression_ratio = compressed_count as f64 / original_count as f64;
    let digest = compressed_lane.digest_fnv1a64();

    Ok(CompressionReport {
        lane: compressed_lane,
        original_count,
        compressed_count,
        removed_count,
        compression_ratio,
        max_error,
        digest_fnv1a64: digest,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceSlewConfig {
    pub sample_rate_hz: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub deadzone_snap: DeadzoneSnapSpec,
}

impl VoiceSlewConfig {
    pub fn new(
        sample_rate_hz: f64,
        attack_ms: f64,
        release_ms: f64,
        deadzone_snap: DeadzoneSnapSpec,
    ) -> Result<Self, MpeSlidePitchError> {
        let sr = require_finite("采样率", sample_rate_hz)?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(MpeSlidePitchError::InvalidSampleRate { sample_rate_hz: sr });
        }
        let atk = require_finite("上升滞后时间", attack_ms)?;
        if !(0.0..=MAX_SLEW_MS).contains(&atk) {
            return Err(MpeSlidePitchError::InvalidSlewTime { slew_ms: atk });
        }
        let rel = require_finite("下降滞后时间", release_ms)?;
        if !(0.0..=MAX_SLEW_MS).contains(&rel) {
            return Err(MpeSlidePitchError::InvalidSlewTime { slew_ms: rel });
        }
        Ok(Self {
            sample_rate_hz: sr,
            attack_ms: atk,
            release_ms: rel,
            deadzone_snap,
        })
    }

    fn coeff_for_ms(self, slew_ms: f64) -> f64 {
        if slew_ms <= 0.0 {
            return 1.0;
        }
        let tau_samples = (slew_ms * 0.001) * self.sample_rate_hz;
        1.0 - (-1.0 / tau_samples.max(1e-9)).exp()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceSlewState {
    config: VoiceSlewConfig,
    current_value: f64,
}

impl VoiceSlewState {
    pub fn new(config: VoiceSlewConfig, initial_value: f64) -> Result<Self, MpeSlidePitchError> {
        let clean = require_range("声部初始值", initial_value, -1.0, 1.0)?;
        Ok(Self {
            config,
            current_value: clean,
        })
    }

    pub fn current_value(&self) -> f64 {
        self.current_value
    }

    pub fn config(&self) -> VoiceSlewConfig {
        self.config
    }

    pub fn set_config(&mut self, config: VoiceSlewConfig) {
        self.config = config;
    }

    pub fn reset(&mut self, value: f64) -> Result<(), MpeSlidePitchError> {
        self.current_value = require_range("声部复位值", value, -1.0, 1.0)?;
        Ok(())
    }

    pub fn step(&mut self, target: f64) -> Result<f64, MpeSlidePitchError> {
        let snapped_target = self.config.deadzone_snap.apply_normalized(target)?;
        let slew_ms = if snapped_target >= self.current_value {
            self.config.attack_ms
        } else {
            self.config.release_ms
        };
        let coeff = self.config.coeff_for_ms(slew_ms);
        self.current_value += (snapped_target - self.current_value) * coeff;
        self.current_value = self.current_value.clamp(-1.0, 1.0);
        if (snapped_target - self.current_value).abs() < 1e-12 {
            self.current_value = snapped_target;
        }
        Ok(self.current_value)
    }
}

#[derive(Debug, Clone, Default)]
pub struct MultiVoiceSlewBank {
    voices: BTreeMap<u8, VoiceSlewState>,
}

impl MultiVoiceSlewBank {
    pub fn new() -> Self {
        Self {
            voices: BTreeMap::new(),
        }
    }

    pub fn register_voice(
        &mut self,
        channel: u8,
        config: VoiceSlewConfig,
        initial_value: f64,
    ) -> Result<(), MpeSlidePitchError> {
        if channel > MAX_VOICE_CHANNEL {
            return Err(MpeSlidePitchError::InvalidVoiceChannel { channel });
        }
        let state = VoiceSlewState::new(config, initial_value)?;
        self.voices.insert(channel, state);
        Ok(())
    }

    pub fn step_voice(&mut self, channel: u8, target: f64) -> Result<f64, MpeSlidePitchError> {
        if channel > MAX_VOICE_CHANNEL {
            return Err(MpeSlidePitchError::InvalidVoiceChannel { channel });
        }
        let Some(state) = self.voices.get_mut(&channel) else {
            return Err(MpeSlidePitchError::VoiceNotRegistered { channel });
        };
        state.step(target)
    }

    pub fn voice_value(&self, channel: u8) -> Result<f64, MpeSlidePitchError> {
        if channel > MAX_VOICE_CHANNEL {
            return Err(MpeSlidePitchError::InvalidVoiceChannel { channel });
        }
        let Some(state) = self.voices.get(&channel) else {
            return Err(MpeSlidePitchError::VoiceNotRegistered { channel });
        };
        Ok(state.current_value())
    }

    pub fn reset_all(&mut self, value: f64) -> Result<(), MpeSlidePitchError> {
        let clean = require_range("批量复位值", value, -1.0, 1.0)?;
        for state in self.voices.values_mut() {
            state.reset(clean)?;
        }
        Ok(())
    }

    pub fn voice_count(&self) -> usize {
        self.voices.len()
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_bytes(&mut hash, &(self.voices.len() as u64).to_le_bytes());
        for (&channel, state) in &self.voices {
            fnv1a_bytes(&mut hash, &[channel]);
            fnv1a_f64(&mut hash, state.current_value());
            fnv1a_f64(&mut hash, state.config().attack_ms);
            fnv1a_f64(&mut hash, state.config().release_ms);
        }
        hash
    }
}

#[cfg(test)]
mod tests;
