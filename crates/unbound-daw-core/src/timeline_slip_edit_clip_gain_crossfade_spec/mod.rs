use core::f64::consts::{FRAC_PI_2, PI};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_DB: f64 = -96.0;
const MAX_NODE_DB: f64 = 24.0;
const MIN_XFADE_MS: f64 = 2.0;
const MAX_XFADE_MS: f64 = 2_000.0;
const MIN_RAMP_MS: f64 = 0.5;
const MAX_RAMP_MS: f64 = 50.0;

pub type SpecResult<T> = Result<T, SlipGainCrossfadeError>;

pub fn spec_schema_id() -> &'static str {
    "timeline_slip_edit_clip_gain_crossfade_spec_v1"
}

pub fn default_gain_db_bounds() -> (f64, f64) {
    (MIN_DB, MAX_NODE_DB)
}

pub fn default_crossfade_ms_bounds() -> (f64, f64) {
    (MIN_XFADE_MS, MAX_XFADE_MS)
}

pub fn default_loop_ramp_ms_bounds() -> (f64, f64) {
    (MIN_RAMP_MS, MAX_RAMP_MS)
}

macro_rules! id_type {
    ($($name:ident),* $(,)?) => {
        $(#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)] pub struct $name(pub u64);)*
    };
}

macro_rules! zh_enum {
    ($name:ident { $($var:ident => $label:expr),* $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($var,)* }
        impl $name {
            pub fn label_zh(self) -> &'static str {
                match self { $(Self::$var => $label,)* }
            }
        }
    };
}

id_type!(
    TimelineClipId,
    TrackLaneId,
    SourceMediaId,
    EnvelopeNodeId,
    CrossfadeSeamId
);

zh_enum!(SlipEditClampMode {
    ClampToSourceBounds => "源边界钳制",
    RejectOutOfBounds => "越界拒绝",
    WrapWithinLoopRegion => "循环区回绕",
});

zh_enum!(SlipEnvelopeFollowMode {
    FollowAudioContent => "包络跟随音频内容",
    LockToTimelineWindow => "包络锁定时间线窗口",
    ScaleProportionalToWindow => "包络按窗口比例缩放",
});

zh_enum!(GainSegmentCurve {
    LinearDb => "分贝线性",
    LinearAmplitude => "振幅线性",
    SmoothSCurve => "平滑S曲线",
    HoldStep => "阶跃保持",
});

zh_enum!(CrossfadeAlignment {
    CenteredOnSeam => "接缝居中",
    PreSeam => "接缝前倾",
    PostSeam => "接缝后倾",
    OverlapExact => "严格匹配重叠区",
});

zh_enum!(LoopRampShape {
    Linear => "线性斜坡",
    RaisedCosine => "升余弦斜坡",
    EqualPowerHalf => "半周期等功率斜坡",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurveLaw {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    EqualPowerSCurve,
}

impl CrossfadeCurveLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率曲线",
            Self::Linear => "线性曲线",
            Self::SCurve => "S形余弦曲线",
            Self::EqualPowerSCurve => "等功率S曲线",
        }
    }

    pub fn is_equal_power(self) -> bool {
        matches!(self, Self::EqualPower | Self::EqualPowerSCurve)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlipGainCrossfadeError {
    InvalidParameter(&'static str),
    EntityError(&'static str, &'static str, u64),
    BoundsViolation(TimelineClipId, &'static str, u64, u64),
    ClipLocked(TimelineClipId),
    SlipOffsetOutOfBounds {
        clip_id: TimelineClipId,
        requested_offset: i128,
        min_offset: u64,
        max_offset: u64,
    },
    TrackSampleRateMismatch(TrackLaneId, u32, u32),
}

impl fmt::Display for SlipGainCrossfadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter(m) => write!(f, "参数无效：{}", m),
            Self::EntityError(a, k, id) => write!(f, "{}（{} {}）", a, k, id),
            Self::BoundsViolation(id, k, v, lim) => {
                write!(f, "片段 {} {}（{}）越界（上限 {}）", id.0, k, v, lim)
            }
            Self::ClipLocked(id) => write!(f, "片段 {} 已锁定，无法修改", id.0),
            Self::SlipOffsetOutOfBounds {
                clip_id,
                requested_offset,
                min_offset,
                max_offset,
            } => {
                write!(
                    f,
                    "片段 {} 滑动偏移 {} 越界 [{}..={}]",
                    clip_id.0, requested_offset, min_offset, max_offset
                )
            }
            Self::TrackSampleRateMismatch(t, a, b) => {
                write!(f, "轨道 {} 采样率冲突：{} vs {}", t.0, a, b)
            }
        }
    }
}

impl std::error::Error for SlipGainCrossfadeError {}

use SlipGainCrossfadeError as ErrKind;

fn ensure(ok: bool, msg: &'static str) -> SpecResult<()> {
    if ok {
        Ok(())
    } else {
        Err(ErrKind::InvalidParameter(msg))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMediaExtent {
    pub media_id: SourceMediaId,
    pub total_source_samples: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u8,
    pub loopable: bool,
}

impl SourceMediaExtent {
    pub fn new(
        media_id: SourceMediaId,
        total_source_samples: u64,
        sample_rate_hz: u32,
        channel_count: u8,
        loopable: bool,
    ) -> SpecResult<Self> {
        ensure((8_000..=384_000).contains(&sample_rate_hz), "采样率越界")?;
        ensure((1..=64).contains(&channel_count), "声道数越界")?;
        ensure(total_source_samples > 0, "源素材长度必须大于零")?;
        Ok(Self {
            media_id,
            total_source_samples,
            sample_rate_hz,
            channel_count,
            loopable,
        })
    }

    pub fn duration_ms(&self) -> f64 {
        samples_to_ms(self.total_source_samples, self.sample_rate_hz)
    }
}

pub fn ms_to_samples(ms: f64, sr: u32) -> SpecResult<u64> {
    ensure((8_000..=384_000).contains(&sr), "采样率越界")?;
    ensure(ms.is_finite() && ms >= 0.0, "毫秒时长无效")?;
    let raw = (ms * f64::from(sr) / 1000.0).round();
    ensure(
        raw.is_finite() && raw >= 0.0 && raw <= u64::MAX as f64,
        "采样数溢出",
    )?;
    Ok(raw as u64)
}

pub fn samples_to_ms(samples: u64, sr: u32) -> f64 {
    if sr == 0 {
        0.0
    } else {
        (samples as f64) * 1000.0 / f64::from(sr)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        MIN_DB
    } else {
        (20.0 * linear.log10()).max(MIN_DB)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipGainNode {
    pub node_id: EnvelopeNodeId,
    pub offset_samples: u64,
    pub gain_db: f64,
    pub curve_to_next: GainSegmentCurve,
}

impl ClipGainNode {
    pub fn new(
        node_id: EnvelopeNodeId,
        offset_samples: u64,
        gain_db: f64,
        curve_to_next: GainSegmentCurve,
    ) -> SpecResult<Self> {
        validate_gain_db(gain_db)?;
        Ok(Self {
            node_id,
            offset_samples,
            gain_db,
            curve_to_next,
        })
    }
}

fn validate_gain_db(db: f64) -> SpecResult<()> {
    ensure(
        db.is_finite() && (MIN_DB..=MAX_NODE_DB).contains(&db),
        "增益分贝无效或越界",
    )
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClipGainEnvelope {
    pub static_trim_db: f64,
    pub bypassed: bool,
    pub nodes: BTreeMap<u64, ClipGainNode>,
}

impl ClipGainEnvelope {
    pub fn validate(&self, id: TimelineClipId, dur: u64) -> SpecResult<()> {
        validate_gain_db(self.static_trim_db)?;
        ensure(self.nodes.len() <= 512, "单片段包络节点数超限")?;
        for (&off, n) in &self.nodes {
            validate_gain_db(n.gain_db)?;
            if off != n.offset_samples || off > dur {
                return Err(ErrKind::BoundsViolation(
                    id,
                    "包络节点",
                    n.offset_samples,
                    dur,
                ));
            }
        }
        Ok(())
    }

    pub fn upsert_node(&mut self, id: TimelineClipId, n: ClipGainNode, dur: u64) -> SpecResult<()> {
        validate_gain_db(n.gain_db)?;
        if n.offset_samples > dur {
            return Err(ErrKind::BoundsViolation(
                id,
                "包络节点",
                n.offset_samples,
                dur,
            ));
        }
        ensure(
            self.nodes.contains_key(&n.offset_samples) || self.nodes.len() < 512,
            "包络节点数超限",
        )?;
        self.nodes.insert(n.offset_samples, n);
        Ok(())
    }

    pub fn remove_node_at(&mut self, offset: u64) -> Option<ClipGainNode> {
        self.nodes.remove(&offset)
    }

    pub fn evaluate_envelope_only_db(&self, pos: u64) -> f64 {
        if let Some(n) = self.nodes.get(&pos) {
            return n.gain_db;
        }
        let l = self.nodes.range(..pos).next_back().map(|(_, n)| *n);
        let r = self.nodes.range(pos..).next().map(|(_, n)| *n);
        match (l, r) {
            (None, Some(r)) => r.gain_db,
            (Some(l), None) => l.gain_db,
            (None, None) => 0.0,
            (Some(l), Some(r)) => {
                if r.offset_samples <= l.offset_samples {
                    return l.gain_db;
                }
                let t = ((pos - l.offset_samples) as f64
                    / (r.offset_samples - l.offset_samples) as f64)
                    .clamp(0.0, 1.0);
                match l.curve_to_next {
                    GainSegmentCurve::LinearDb => l.gain_db + (r.gain_db - l.gain_db) * t,
                    GainSegmentCurve::LinearAmplitude => {
                        let (a0, a1) = (db_to_linear(l.gain_db), db_to_linear(r.gain_db));
                        linear_to_db(a0 + (a1 - a0) * t)
                    }
                    GainSegmentCurve::SmoothSCurve => {
                        l.gain_db + (r.gain_db - l.gain_db) * (t * t * (3.0 - 2.0 * t))
                    }
                    GainSegmentCurve::HoldStep => l.gain_db,
                }
            }
        }
    }

    pub fn evaluate_gain_db(&self, pos: u64) -> f64 {
        if self.bypassed {
            0.0
        } else {
            (self.static_trim_db + self.evaluate_envelope_only_db(pos)).clamp(MIN_DB, 36.0)
        }
    }

    pub fn evaluate_linear_gain(&self, pos: u64) -> f64 {
        db_to_linear(self.evaluate_gain_db(pos))
    }

    fn extremum_db(&self, hi: bool) -> f64 {
        if self.bypassed {
            return 0.0;
        }
        let env = self.nodes.values().fold(None, |a: Option<f64>, n| {
            Some(a.map_or(n.gain_db, |m| {
                if hi {
                    m.max(n.gain_db)
                } else {
                    m.min(n.gain_db)
                }
            }))
        });
        (self.static_trim_db + env.map_or(0.0, |v| v)).clamp(MIN_DB, 36.0)
    }

    pub fn peak_gain_db(&self) -> f64 {
        self.extremum_db(true)
    }
    pub fn min_gain_db(&self) -> f64 {
        self.extremum_db(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipEdgeFadeSpec {
    pub duration_samples: u64,
    pub curve: CrossfadeCurveLaw,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineClipSpan {
    pub clip_id: TimelineClipId,
    pub track_id: TrackLaneId,
    pub media_id: SourceMediaId,
    pub timeline_start_samples: u64,
    pub timeline_duration_samples: u64,
    pub source_offset_samples: u64,
    pub playback_rate_ppm: u32,
    pub loop_enabled: bool,
    pub loop_start_source_samples: u64,
    pub loop_length_source_samples: u64,
    pub locked: bool,
    pub muted: bool,
    pub gain_envelope: ClipGainEnvelope,
    pub fade_in: ClipEdgeFadeSpec,
    pub fade_out: ClipEdgeFadeSpec,
}

impl TimelineClipSpan {
    pub fn new(
        clip_id: TimelineClipId,
        track_id: TrackLaneId,
        media_id: SourceMediaId,
        timeline_start_samples: u64,
        timeline_duration_samples: u64,
        source_offset_samples: u64,
    ) -> Self {
        Self {
            clip_id,
            track_id,
            media_id,
            timeline_start_samples,
            timeline_duration_samples,
            source_offset_samples,
            playback_rate_ppm: 1_000_000,
            loop_enabled: false,
            loop_start_source_samples: 0,
            loop_length_source_samples: 0,
            locked: false,
            muted: false,
            gain_envelope: ClipGainEnvelope::default(),
            fade_in: ClipEdgeFadeSpec::default(),
            fade_out: ClipEdgeFadeSpec::default(),
        }
    }

    pub fn timeline_end_samples(&self) -> SpecResult<u64> {
        self.timeline_start_samples
            .checked_add(self.timeline_duration_samples)
            .ok_or(ErrKind::InvalidParameter("时间线区间溢出"))
    }

    pub fn consumed_source_samples(&self) -> SpecResult<u64> {
        ensure(
            (250_000..=4_000_000).contains(&self.playback_rate_ppm),
            "播放速率越界",
        )?;
        let n = u128::from(self.timeline_duration_samples)
            .saturating_mul(u128::from(self.playback_rate_ppm));
        u64::try_from(n.div_ceil(1_000_000_u128))
            .map_err(|_| ErrKind::InvalidParameter("源消耗采样数溢出"))
    }

    pub fn validate_against_media(&self, media: &SourceMediaExtent) -> SpecResult<()> {
        let (dur, tot) = (self.timeline_duration_samples, media.total_source_samples);
        ensure(dur > 0, "片段时长必须大于零")?;
        let (_, consumed) = (
            self.timeline_end_samples()?,
            self.consumed_source_samples()?,
        );
        if self.loop_enabled {
            let (ls, ll) = (
                self.loop_start_source_samples,
                self.loop_length_source_samples,
            );
            ensure(
                media.loopable && ll > 0 && ls.checked_add(ll).is_some_and(|e| e <= tot),
                "循环区无效",
            )?;
            if !(ls..(ls + ll)).contains(&self.source_offset_samples) {
                return Err(ErrKind::SlipOffsetOutOfBounds {
                    clip_id: self.clip_id,
                    requested_offset: i128::from(self.source_offset_samples),
                    min_offset: ls,
                    max_offset: ls + ll - 1,
                });
            }
        } else {
            let req = self
                .source_offset_samples
                .checked_add(consumed)
                .ok_or(ErrKind::InvalidParameter("源偏移溢出"))?;
            if req > tot {
                return Err(ErrKind::BoundsViolation(
                    self.clip_id,
                    "源偏移尾端",
                    req,
                    tot,
                ));
            }
        }
        for f in [
            self.fade_in.duration_samples,
            self.fade_out.duration_samples,
        ] {
            if f > dur {
                return Err(ErrKind::BoundsViolation(self.clip_id, "边缘淡化", f, dur));
            }
        }
        self.gain_envelope.validate(self.clip_id, dur)
    }

    pub fn available_handles(&self, media: &SourceMediaExtent) -> SpecResult<(u64, u64)> {
        if self.loop_enabled {
            return Ok((
                self.loop_length_source_samples,
                self.loop_length_source_samples,
            ));
        }
        let end = self
            .source_offset_samples
            .saturating_add(self.consumed_source_samples()?);
        Ok((
            self.source_offset_samples,
            media.total_source_samples.saturating_sub(end),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipEditRequest {
    pub clip_id: TimelineClipId,
    pub requested_delta_samples: i64,
    pub clamp_mode: SlipEditClampMode,
    pub envelope_mode: SlipEnvelopeFollowMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvelopeShiftSummary {
    pub preserved_nodes: usize,
    pub clipped_left_nodes: usize,
    pub clipped_right_nodes: usize,
    pub synthesized_boundary_nodes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlipEditOutcome {
    pub clip_id: TimelineClipId,
    pub previous_source_offset_samples: u64,
    pub next_source_offset_samples: u64,
    pub applied_delta_samples: i64,
    pub clamped: bool,
    pub wrapped: bool,
    pub remaining_left_handle_samples: u64,
    pub remaining_right_handle_samples: u64,
    pub envelope_shift: EnvelopeShiftSummary,
}

pub fn resolve_slip_offset(
    clip: &TimelineClipSpan,
    media: &SourceMediaExtent,
    delta: i64,
    mode: SlipEditClampMode,
) -> SpecResult<(u64, i64, bool, bool)> {
    if clip.locked {
        return Err(ErrKind::ClipLocked(clip.clip_id));
    }
    let base = i128::from(clip.source_offset_samples);
    let target = base
        .checked_add(i128::from(delta))
        .ok_or(ErrKind::InvalidParameter("滑动增量溢出"))?;
    if mode == SlipEditClampMode::WrapWithinLoopRegion {
        let ll = clip.loop_length_source_samples;
        ensure(clip.loop_enabled && ll > 0, "未启用循环，无法回绕偏移")?;
        let (ls_i, ll_i) = (i128::from(clip.loop_start_source_samples), i128::from(ll));
        let next = (ls_i + (target - ls_i).rem_euclid(ll_i)) as u64;
        let app = i64::try_from(i128::from(next) - base)
            .map_err(|_| ErrKind::InvalidParameter("滑动回绕溢出"))?;
        return Ok((next, app, false, target < ls_i || target >= ls_i + ll_i));
    }
    let (lo, hi) = if clip.loop_enabled {
        let ls = clip.loop_start_source_samples;
        (
            ls,
            ls.saturating_add(clip.loop_length_source_samples)
                .saturating_sub(1),
        )
    } else {
        (
            0,
            media
                .total_source_samples
                .saturating_sub(clip.consumed_source_samples()?),
        )
    };
    let (lo_i, hi_i) = (i128::from(lo), i128::from(hi));
    if target < lo_i || target > hi_i {
        if mode == SlipEditClampMode::RejectOutOfBounds {
            return Err(ErrKind::SlipOffsetOutOfBounds {
                clip_id: clip.clip_id,
                requested_offset: target,
                min_offset: lo,
                max_offset: hi,
            });
        }
        let clamped = target.clamp(lo_i, hi_i) as u64;
        let app = i64::try_from(i128::from(clamped) - base)
            .map_err(|_| ErrKind::InvalidParameter("滑动钳制溢出"))?;
        return Ok((clamped, app, true, false));
    }
    Ok((target as u64, delta, false, false))
}

pub fn shift_envelope_for_slip(
    env: &ClipGainEnvelope,
    dur: u64,
    src_delta: i64,
    rate_ppm: u32,
    mode: SlipEnvelopeFollowMode,
    synth_base: u64,
) -> (ClipGainEnvelope, EnvelopeShiftSummary) {
    let mut sum = EnvelopeShiftSummary {
        preserved_nodes: env.nodes.len(),
        clipped_left_nodes: 0,
        clipped_right_nodes: 0,
        synthesized_boundary_nodes: 0,
    };
    if mode != SlipEnvelopeFollowMode::FollowAudioContent || src_delta == 0 || env.nodes.is_empty()
    {
        return (env.clone(), sum);
    }
    let shift = (-(src_delta as f64) / (f64::from(rate_ppm) / 1_000_000.0_f64)).round() as i128;
    let dur_i = i128::from(dur);
    let mut nodes = BTreeMap::new();
    sum.preserved_nodes = 0;
    for n in env.nodes.values() {
        let pos = i128::from(n.offset_samples) + shift;
        if pos < 0 {
            sum.clipped_left_nodes += 1;
        } else if pos > dur_i {
            sum.clipped_right_nodes += 1;
        } else {
            let mut m = *n;
            m.offset_samples = pos as u64;
            nodes.insert(m.offset_samples, m);
            sum.preserved_nodes += 1;
        }
    }
    let mut cur = synth_base;
    for (need, edge, old) in [
        (
            sum.clipped_left_nodes > 0,
            0_u64,
            (-shift).clamp(0, dur_i) as u64,
        ),
        (
            sum.clipped_right_nodes > 0,
            dur,
            (dur_i - shift).clamp(0, dur_i) as u64,
        ),
    ] {
        if need && !nodes.contains_key(&edge) {
            nodes.insert(
                edge,
                ClipGainNode {
                    node_id: EnvelopeNodeId(cur),
                    offset_samples: edge,
                    gain_db: env.evaluate_envelope_only_db(old),
                    curve_to_next: GainSegmentCurve::LinearDb,
                },
            );
            cur = cur.saturating_add(1);
            sum.synthesized_boundary_nodes += 1;
        }
    }
    (
        ClipGainEnvelope {
            static_trim_db: env.static_trim_db,
            bypassed: env.bypassed,
            nodes,
        },
        sum,
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub outgoing_gain: f64,
    pub incoming_gain: f64,
    pub power_sum: f64,
    pub voltage_sum: f64,
}

pub fn evaluate_crossfade_pair(curve: CrossfadeCurveLaw, p: f64) -> SpecResult<CrossfadeGainPair> {
    ensure(
        p.is_finite() && (0.0..=1.0).contains(&p),
        "淡化进度无效或越界",
    )?;
    let (og, ig) = match curve {
        CrossfadeCurveLaw::EqualPower => ((p * FRAC_PI_2).cos(), (p * FRAC_PI_2).sin()),
        CrossfadeCurveLaw::Linear => (1.0 - p, p),
        CrossfadeCurveLaw::SCurve => {
            let inc = 0.5 * (1.0 - (PI * p).cos());
            (1.0 - inc, inc)
        }
        CrossfadeCurveLaw::EqualPowerSCurve => {
            let a = p * p * (3.0 - 2.0 * p) * FRAC_PI_2;
            (a.cos(), a.sin())
        }
    };
    Ok(CrossfadeGainPair {
        outgoing_gain: og,
        incoming_gain: ig,
        power_sum: og * og + ig * ig,
        voltage_sum: og + ig,
    })
}

pub fn measure_equal_power_max_deviation(curve: CrossfadeCurveLaw, steps: usize) -> f64 {
    if !curve.is_equal_power() || steps == 0 {
        return 0.0;
    }
    (0..=steps)
        .filter_map(|s| evaluate_crossfade_pair(curve, s as f64 / steps as f64).ok())
        .fold(0.0_f64, |acc, pair| acc.max((pair.power_sum - 1.0).abs()))
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadePolicyConfig {
    pub default_curve: CrossfadeCurveLaw,
    pub alignment: CrossfadeAlignment,
    pub default_duration_ms: f64,
    pub min_crossfade_ms: f64,
    pub max_crossfade_ms: f64,
    pub max_clip_ratio: f64,
    pub enforce_handle_availability: bool,
    pub auto_crossfade_touching_seams: bool,
}

impl Default for CrossfadePolicyConfig {
    fn default() -> Self {
        Self {
            default_curve: CrossfadeCurveLaw::EqualPower,
            alignment: CrossfadeAlignment::OverlapExact,
            default_duration_ms: 10.0,
            min_crossfade_ms: MIN_XFADE_MS,
            max_crossfade_ms: MAX_XFADE_MS,
            max_clip_ratio: 0.5,
            enforce_handle_availability: true,
            auto_crossfade_touching_seams: true,
        }
    }
}

impl CrossfadePolicyConfig {
    pub fn validate(&self) -> SpecResult<()> {
        let (lo, hi, d, r) = (
            self.min_crossfade_ms,
            self.max_crossfade_ms,
            self.default_duration_ms,
            self.max_clip_ratio,
        );
        let ok = [lo, hi, d, r].iter().all(|v| v.is_finite())
            && lo >= MIN_XFADE_MS
            && hi <= MAX_XFADE_MS
            && lo <= hi
            && (lo..=hi).contains(&d);
        ensure(
            ok && (0.05..=0.5).contains(&r),
            "交叉淡化配置参数超出合法范围",
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeSeamPlan {
    pub seam_id: CrossfadeSeamId,
    pub track_id: TrackLaneId,
    pub outgoing_clip_id: TimelineClipId,
    pub incoming_clip_id: TimelineClipId,
    pub start_samples: u64,
    pub end_samples: u64,
    pub duration_samples: u64,
    pub curve: CrossfadeCurveLaw,
    pub alignment: CrossfadeAlignment,
    pub clamped_by_clip_ratio: bool,
    pub clamped_by_source_handle: bool,
    pub clamped_by_neighbor_collision: bool,
    pub equal_power_max_deviation: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackCrossfadeRecomputeReport {
    pub track_id: TrackLaneId,
    pub sample_rate_hz: u32,
    pub seams: BTreeMap<CrossfadeSeamId, CrossfadeSeamPlan>,
    pub skipped_gap_pairs: usize,
    pub handle_clamped_count: usize,
    pub ratio_clamped_count: usize,
    pub collision_clamped_count: usize,
}

pub fn recompute_track_crossfades(
    track_id: TrackLaneId,
    clips: &[&TimelineClipSpan],
    media_table: &BTreeMap<SourceMediaId, SourceMediaExtent>,
    policy: &CrossfadePolicyConfig,
    seed: u64,
) -> SpecResult<TrackCrossfadeRecomputeReport> {
    policy.validate()?;
    let get_m = |id: SourceMediaId| {
        media_table
            .get(&id)
            .ok_or(ErrKind::EntityError("找不到", "源素材", id.0))
    };
    let mut ordered = clips.to_vec();
    ordered.sort_by_key(|c| (c.timeline_start_samples, c.clip_id));
    let mut base_sr: Option<u32> = None;
    for c in &ordered {
        let sr = get_m(c.media_id)?.sample_rate_hz;
        if let Some(prev) = base_sr {
            if prev != sr {
                return Err(ErrKind::TrackSampleRateMismatch(track_id, prev, sr));
            }
        } else {
            base_sr = Some(sr);
        }
    }
    let sr = base_sr.map_or(48_000, |r| r);
    let def_s = ms_to_samples(policy.default_duration_ms, sr)?;
    let min_s = ms_to_samples(policy.min_crossfade_ms, sr)?;
    let max_s = ms_to_samples(policy.max_crossfade_ms, sr)?;
    let mut rep = TrackCrossfadeRecomputeReport {
        track_id,
        sample_rate_hz: sr,
        seams: BTreeMap::new(),
        skipped_gap_pairs: 0,
        handle_clamped_count: 0,
        ratio_clamped_count: 0,
        collision_clamped_count: 0,
    };
    let mut prev_end = 0_u64;
    for idx in 0..ordered.len().saturating_sub(1) {
        let (l, r) = (ordered[idx], ordered[idx + 1]);
        let (le, re) = (l.timeline_end_samples()?, r.timeline_end_samples()?);
        let rs = r.timeline_start_samples;
        let is_ov = rs < le;
        if rs > le || (!is_ov && !policy.auto_crossfade_touching_seams) {
            rep.skipped_gap_pairs += 1;
            continue;
        }
        let (_, l_post) = l.available_handles(get_m(l.media_id)?)?;
        let (r_pre, _) = r.available_handles(get_m(r.media_id)?)?;
        let cap = ((l.timeline_duration_samples.min(r.timeline_duration_samples) as f64)
            * policy.max_clip_ratio)
            .floor() as u64;
        let (mut by_ratio, mut by_handle, mut by_coll) = (false, false, false);
        let ov_e = le.min(re);
        let ov_len = ov_e.saturating_sub(rs);
        let raw_want = if is_ov {
            ov_len.clamp(min_s.min(ov_len), max_s)
        } else {
            def_s.clamp(min_s, max_s)
        };
        let want = if raw_want > cap && cap > 0 {
            by_ratio = true;
            cap
        } else {
            raw_want
        };
        let (mut s, e) = if is_ov {
            match policy.alignment {
                CrossfadeAlignment::OverlapExact | CrossfadeAlignment::PostSeam => {
                    (rs, rs.saturating_add(want).min(ov_e))
                }
                CrossfadeAlignment::CenteredOnSeam => {
                    let st = (rs + ov_len / 2)
                        .saturating_sub(want / 2)
                        .max(l.timeline_start_samples);
                    (st, st.saturating_add(want).min(ov_e))
                }
                CrossfadeAlignment::PreSeam => (ov_e.saturating_sub(want).max(rs), ov_e),
            }
        } else {
            let (rp, rq) = match policy.alignment {
                CrossfadeAlignment::CenteredOnSeam | CrossfadeAlignment::OverlapExact => {
                    (want / 2, want - want / 2)
                }
                CrossfadeAlignment::PreSeam => (want, 0),
                CrossfadeAlignment::PostSeam => (0, want),
            };
            let mut pre = rp.min(l.timeline_duration_samples);
            let mut post = rq.min(r.timeline_duration_samples);
            if policy.enforce_handle_availability {
                if pre > r_pre {
                    pre = r_pre;
                    by_handle = true;
                }
                if post > l_post {
                    post = l_post;
                    by_handle = true;
                }
            }
            (le.saturating_sub(pre), le.saturating_add(post))
        };
        if s < prev_end {
            s = prev_end;
            by_coll = true;
        }
        if e <= s {
            rep.skipped_gap_pairs += 1;
            continue;
        }
        rep.ratio_clamped_count += usize::from(by_ratio);
        rep.handle_clamped_count += usize::from(by_handle);
        rep.collision_clamped_count += usize::from(by_coll);
        let seam_id = CrossfadeSeamId(seed.saturating_add(idx as u64 + 1));
        rep.seams.insert(
            seam_id,
            CrossfadeSeamPlan {
                seam_id,
                track_id,
                outgoing_clip_id: l.clip_id,
                incoming_clip_id: r.clip_id,
                start_samples: s,
                end_samples: e,
                duration_samples: e - s,
                curve: policy.default_curve,
                alignment: policy.alignment,
                clamped_by_clip_ratio: by_ratio,
                clamped_by_source_handle: by_handle,
                clamped_by_neighbor_collision: by_coll,
                equal_power_max_deviation: measure_equal_power_max_deviation(
                    policy.default_curve,
                    64,
                ),
            },
        );
        prev_end = e;
    }
    Ok(rep)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopAntiClickConfig {
    pub enabled: bool,
    pub ramp_duration_ms: f64,
    pub max_loop_fraction: f64,
    pub shape: LoopRampShape,
    pub dc_discontinuity_threshold_linear: f64,
}

impl Default for LoopAntiClickConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ramp_duration_ms: 3.0,
            max_loop_fraction: 0.25,
            shape: LoopRampShape::RaisedCosine,
            dc_discontinuity_threshold_linear: 0.005,
        }
    }
}

impl LoopAntiClickConfig {
    pub fn validate(&self) -> SpecResult<()> {
        let m = self.ramp_duration_ms;
        let (f, d) = (
            self.max_loop_fraction,
            self.dc_discontinuity_threshold_linear,
        );
        let ok = m.is_finite()
            && f.is_finite()
            && d.is_finite()
            && (MIN_RAMP_MS..=MAX_RAMP_MS).contains(&m)
            && (0.01..=0.5).contains(&f)
            && (0.0..=1.0).contains(&d);
        ensure(ok, "循环防爆音斜坡参数越界或非有限")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopBoundaryRampPlan {
    pub clip_id: TimelineClipId,
    pub loop_start_source_samples: u64,
    pub loop_length_source_samples: u64,
    pub ramp_samples: u64,
    pub clamped_by_loop_fraction: bool,
    pub shape: LoopRampShape,
    pub crossing_timeline_positions: Vec<u64>,
    pub requires_declick_for_step: bool,
}

pub fn evaluate_loop_ramp_gain(dist: u64, ramp_samples: u64, shape: LoopRampShape) -> f64 {
    if ramp_samples == 0 || dist >= ramp_samples {
        return 1.0;
    }
    let t = dist as f64 / ramp_samples as f64;
    match shape {
        LoopRampShape::Linear => t,
        LoopRampShape::RaisedCosine => 0.5 * (1.0 - (PI * t).cos()),
        LoopRampShape::EqualPowerHalf => (t * FRAC_PI_2).sin(),
    }
}

pub fn build_loop_boundary_ramp_plan(
    clip: &TimelineClipSpan,
    media: &SourceMediaExtent,
    cfg: &LoopAntiClickConfig,
    wrap_step: f64,
) -> SpecResult<Option<LoopBoundaryRampPlan>> {
    cfg.validate()?;
    let ll = clip.loop_length_source_samples;
    if !cfg.enabled || !clip.loop_enabled || ll == 0 {
        return Ok(None);
    }
    let req = ms_to_samples(cfg.ramp_duration_ms, media.sample_rate_hz)?;
    let max_r = ((ll as f64) * cfg.max_loop_fraction).floor() as u64;
    let consumed = clip.consumed_source_samples()?;
    let rel = clip
        .source_offset_samples
        .saturating_sub(clip.loop_start_source_samples);
    let mut crossings = Vec::new();
    let mut wrap = match ll.saturating_sub(rel) {
        0 => ll,
        v => v,
    };
    let rate = f64::from(clip.playback_rate_ppm) / 1_000_000.0_f64;
    while wrap < consumed {
        let local = ((wrap as f64) / rate).round() as u64;
        if local > 0 && local < clip.timeline_duration_samples {
            if let Some(abs) = clip.timeline_start_samples.checked_add(local) {
                crossings.push(abs);
            }
        }
        match wrap.checked_add(ll) {
            Some(v) => wrap = v,
            None => break,
        }
    }
    let step = if wrap_step.is_finite() {
        wrap_step.abs()
    } else {
        0.0
    };
    Ok(Some(LoopBoundaryRampPlan {
        clip_id: clip.clip_id,
        loop_start_source_samples: clip.loop_start_source_samples,
        loop_length_source_samples: ll,
        ramp_samples: req.min(max_r),
        clamped_by_loop_fraction: req > max_r,
        shape: cfg.shape,
        requires_declick_for_step: !crossings.is_empty()
            && step >= cfg.dc_discontinuity_threshold_linear,
        crossing_timeline_positions: crossings,
    }))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompositeSampleGain {
    pub clip_id: TimelineClipId,
    pub timeline_sample: u64,
    pub clip_gain_linear: f64,
    pub edge_fade_linear: f64,
    pub crossfade_linear: f64,
    pub loop_ramp_linear: f64,
    pub total_linear_gain: f64,
    pub total_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlipEditCommitReceipt {
    pub revision: u64,
    pub slip_outcome: SlipEditOutcome,
    pub crossfade_report: TrackCrossfadeRecomputeReport,
    pub loop_ramp_plan: Option<LoopBoundaryRampPlan>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackInvariantAuditReport {
    pub track_id: TrackLaneId,
    pub clip_count: usize,
    pub seam_count: usize,
    pub looped_clip_count: usize,
    pub all_source_bounds_valid: bool,
    pub all_envelopes_valid: bool,
    pub all_crossfades_non_colliding: bool,
    pub max_equal_power_deviation: f64,
    pub passed: bool,
    pub violation_messages_zh: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SlipGainCrossfadeSpecEngine {
    media: BTreeMap<SourceMediaId, SourceMediaExtent>,
    clips: BTreeMap<TimelineClipId, TimelineClipSpan>,
    track_clips: BTreeMap<TrackLaneId, BTreeSet<TimelineClipId>>,
    seams: BTreeMap<TrackLaneId, BTreeMap<CrossfadeSeamId, CrossfadeSeamPlan>>,
    ramps: BTreeMap<TimelineClipId, LoopBoundaryRampPlan>,
    xfade_cfg: CrossfadePolicyConfig,
    loop_cfg: LoopAntiClickConfig,
    rev: u64,
    synth_seq: u64,
    seam_seq: u64,
}

impl SlipGainCrossfadeSpecEngine {
    pub fn revision(&self) -> u64 {
        self.rev
    }
    pub fn crossfade_policy(&self) -> &CrossfadePolicyConfig {
        &self.xfade_cfg
    }
    pub fn loop_config(&self) -> &LoopAntiClickConfig {
        &self.loop_cfg
    }
    pub fn clip(&self, id: TimelineClipId) -> Option<&TimelineClipSpan> {
        self.clips.get(&id)
    }
    pub fn track_seams(
        &self,
        id: TrackLaneId,
    ) -> Option<&BTreeMap<CrossfadeSeamId, CrossfadeSeamPlan>> {
        self.seams.get(&id)
    }
    pub fn loop_ramp_plan(&self, id: TimelineClipId) -> Option<&LoopBoundaryRampPlan> {
        self.ramps.get(&id)
    }

    fn clip_ref(&self, id: TimelineClipId) -> SpecResult<&TimelineClipSpan> {
        self.clips
            .get(&id)
            .ok_or(ErrKind::EntityError("找不到", "时间线片段", id.0))
    }

    fn media_ref(&self, id: SourceMediaId) -> SpecResult<&SourceMediaExtent> {
        self.media
            .get(&id)
            .ok_or(ErrKind::EntityError("找不到", "源素材", id.0))
    }

    fn clip_mut_unlocked(&mut self, id: TimelineClipId) -> SpecResult<&mut TimelineClipSpan> {
        let c =
            self.clips
                .get_mut(&id)
                .ok_or(ErrKind::EntityError("找不到", "时间线片段", id.0))?;
        if c.locked {
            return Err(ErrKind::ClipLocked(id));
        }
        Ok(c)
    }

    pub fn set_crossfade_policy(&mut self, policy: CrossfadePolicyConfig) -> SpecResult<()> {
        policy.validate()?;
        self.xfade_cfg = policy;
        for tid in self.track_clips.keys().copied().collect::<Vec<_>>() {
            let _ = self.recompute_seams(tid)?;
        }
        self.rev = self.rev.saturating_add(1);
        Ok(())
    }

    pub fn set_loop_config(&mut self, cfg: LoopAntiClickConfig) -> SpecResult<()> {
        cfg.validate()?;
        self.loop_cfg = cfg;
        for cid in self.clips.keys().copied().collect::<Vec<_>>() {
            let _ = self.recompute_ramp(cid, 0.02)?;
        }
        self.rev = self.rev.saturating_add(1);
        Ok(())
    }

    pub fn register_media(&mut self, media: SourceMediaExtent) -> SpecResult<()> {
        if self.media.contains_key(&media.media_id) {
            return Err(ErrKind::EntityError(
                "禁止重复注册",
                "源素材",
                media.media_id.0,
            ));
        }
        self.media.insert(media.media_id, media);
        self.rev = self.rev.saturating_add(1);
        Ok(())
    }

    pub fn insert_clip(
        &mut self,
        clip: TimelineClipSpan,
    ) -> SpecResult<TrackCrossfadeRecomputeReport> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(ErrKind::EntityError(
                "禁止重复插入",
                "时间线片段",
                clip.clip_id.0,
            ));
        }
        clip.validate_against_media(self.media_ref(clip.media_id)?)?;
        ensure(
            self.track_clips
                .get(&clip.track_id)
                .map_or(0, BTreeSet::len)
                < 2_048,
            "轨道片段超限",
        )?;
        let (cid, tid) = (clip.clip_id, clip.track_id);
        self.clips.insert(cid, clip);
        self.track_clips.entry(tid).or_default().insert(cid);
        let rep = self.recompute_seams(tid)?;
        let _ = self.recompute_ramp(cid, 0.02)?;
        self.rev = self.rev.saturating_add(1);
        Ok(rep)
    }

    pub fn remove_clip(
        &mut self,
        cid: TimelineClipId,
    ) -> SpecResult<TrackCrossfadeRecomputeReport> {
        let rem =
            self.clips
                .remove(&cid)
                .ok_or(ErrKind::EntityError("找不到", "时间线片段", cid.0))?;
        if let Some(set) = self.track_clips.get_mut(&rem.track_id) {
            set.remove(&cid);
        }
        self.ramps.remove(&cid);
        let rep = self.recompute_seams(rem.track_id)?;
        self.rev = self.rev.saturating_add(1);
        Ok(rep)
    }

    pub fn upsert_clip_gain_node(
        &mut self,
        cid: TimelineClipId,
        n: ClipGainNode,
    ) -> SpecResult<()> {
        let c = self.clip_mut_unlocked(cid)?;
        let dur = c.timeline_duration_samples;
        c.gain_envelope.upsert_node(cid, n, dur)?;
        self.rev = self.rev.saturating_add(1);
        Ok(())
    }

    pub fn remove_clip_gain_node(
        &mut self,
        cid: TimelineClipId,
        off: u64,
    ) -> SpecResult<Option<ClipGainNode>> {
        let rem = self
            .clip_mut_unlocked(cid)?
            .gain_envelope
            .remove_node_at(off);
        self.rev = self.rev.saturating_add(1);
        Ok(rem)
    }

    pub fn set_clip_static_trim_db(&mut self, cid: TimelineClipId, db: f64) -> SpecResult<()> {
        validate_gain_db(db)?;
        self.clip_mut_unlocked(cid)?.gain_envelope.static_trim_db = db;
        self.rev = self.rev.saturating_add(1);
        Ok(())
    }

    pub fn apply_slip_edit(&mut self, req: SlipEditRequest) -> SpecResult<SlipEditCommitReceipt> {
        let snap = self.clip_ref(req.clip_id)?.clone();
        let media = self.media_ref(snap.media_id)?.clone();
        let (next_off, applied, clamped, wrapped) =
            resolve_slip_offset(&snap, &media, req.requested_delta_samples, req.clamp_mode)?;
        let (next_env, shift) = shift_envelope_for_slip(
            &snap.gain_envelope,
            snap.timeline_duration_samples,
            applied,
            snap.playback_rate_ppm,
            req.envelope_mode,
            1_000_000_u64.saturating_add(self.synth_seq),
        );
        self.synth_seq = self
            .synth_seq
            .saturating_add(shift.synthesized_boundary_nodes as u64 + 1);
        let mut updated = snap.clone();
        updated.source_offset_samples = next_off;
        updated.gain_envelope = next_env;
        updated.validate_against_media(&media)?;
        let (lh, rh) = updated.available_handles(&media)?;
        let tid = updated.track_id;
        self.clips.insert(req.clip_id, updated);
        let crossfade_report = self.recompute_seams(tid)?;
        let loop_ramp_plan = self.recompute_ramp(req.clip_id, 0.02)?;
        self.rev = self.rev.saturating_add(1);
        Ok(SlipEditCommitReceipt {
            revision: self.rev,
            slip_outcome: SlipEditOutcome {
                clip_id: req.clip_id,
                previous_source_offset_samples: snap.source_offset_samples,
                next_source_offset_samples: next_off,
                applied_delta_samples: applied,
                clamped,
                wrapped,
                remaining_left_handle_samples: lh,
                remaining_right_handle_samples: rh,
                envelope_shift: shift,
            },
            crossfade_report,
            loop_ramp_plan,
        })
    }

    pub fn evaluate_composite_gain_at(
        &self,
        cid: TimelineClipId,
        pos: u64,
    ) -> SpecResult<CompositeSampleGain> {
        let c = self.clip_ref(cid)?;
        let end = c.timeline_end_samples()?;
        if pos < c.timeline_start_samples || pos >= end {
            return Err(ErrKind::BoundsViolation(cid, "时刻位置", pos, end));
        }
        let (mut cg, mut ef, mut xf, mut lr) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        if !c.muted {
            let local = pos - c.timeline_start_samples;
            cg = c.gain_envelope.evaluate_linear_gain(local);
            ef = 1.0;
            let (fi, fo) = (c.fade_in.duration_samples, c.fade_out.duration_samples);
            if fi > 0 && local < fi {
                ef *= evaluate_crossfade_pair(c.fade_in.curve, local as f64 / fi as f64)?
                    .incoming_gain;
            }
            let fo_s = c.timeline_duration_samples.saturating_sub(fo);
            if fo > 0 && local >= fo_s {
                ef *= evaluate_crossfade_pair(c.fade_out.curve, (local - fo_s) as f64 / fo as f64)?
                    .outgoing_gain;
            }
            xf = 1.0;
            if let Some(seams) = self.seams.get(&c.track_id) {
                for s in seams.values().filter(|s| {
                    pos >= s.start_samples && pos < s.end_samples && s.duration_samples > 0
                }) {
                    let pair = evaluate_crossfade_pair(
                        s.curve,
                        (pos - s.start_samples) as f64 / s.duration_samples as f64,
                    )?;
                    if s.outgoing_clip_id == cid {
                        xf *= pair.outgoing_gain;
                    } else if s.incoming_clip_id == cid {
                        xf *= pair.incoming_gain;
                    }
                }
            }
            lr = 1.0;
            if let Some(plan) = self.ramps.get(&cid).filter(|p| p.ramp_samples > 0) {
                for &x in &plan.crossing_timeline_positions {
                    let d = pos.abs_diff(x);
                    if d < plan.ramp_samples {
                        lr = lr.min(evaluate_loop_ramp_gain(d, plan.ramp_samples, plan.shape));
                    }
                }
            }
        }
        let total = cg * ef * xf * lr;
        Ok(CompositeSampleGain {
            clip_id: cid,
            timeline_sample: pos,
            clip_gain_linear: cg,
            edge_fade_linear: ef,
            crossfade_linear: xf,
            loop_ramp_linear: lr,
            total_linear_gain: total,
            total_gain_db: linear_to_db(total),
        })
    }

    pub fn audit_track_invariants(&self, tid: TrackLaneId) -> TrackInvariantAuditReport {
        let (mut msgs, mut b_ok, mut e_ok, mut nc_ok) = (Vec::new(), true, true, true);
        let (mut looped_n, mut max_dev) = (0_usize, 0.0_f64);
        let cids: Vec<TimelineClipId> = self
            .track_clips
            .get(&tid)
            .map_or_else(Vec::new, |s| s.iter().copied().collect());
        for &cid in &cids {
            if let Some(c) = self.clips.get(&cid) {
                looped_n += usize::from(c.loop_enabled);
                let mres = self
                    .media
                    .get(&c.media_id)
                    .ok_or(ErrKind::EntityError("找不到", "源素材", c.media_id.0))
                    .and_then(|m| c.validate_against_media(m));
                if let Err(e) = mres {
                    b_ok = false;
                    msgs.push(format!("片段 {} 边界校验失败：{}", cid.0, e));
                }
                if let Err(e) = c.gain_envelope.validate(cid, c.timeline_duration_samples) {
                    e_ok = false;
                    msgs.push(format!("片段 {} 包络校验失败：{}", cid.0, e));
                }
            }
        }
        let mut s_list: Vec<&CrossfadeSeamPlan> = self
            .seams
            .get(&tid)
            .map_or_else(Vec::new, |m| m.values().collect());
        s_list.sort_by_key(|s| (s.start_samples, s.seam_id));
        let mut prev_e = 0_u64;
        for s in &s_list {
            if s.start_samples < prev_e {
                nc_ok = false;
                msgs.push(format!("接缝 {} 重叠冲突", s.seam_id.0));
            }
            max_dev = max_dev.max(s.equal_power_max_deviation);
            if s.curve.is_equal_power() && s.equal_power_max_deviation > 1e-5 {
                msgs.push(format!("接缝 {} 等功率偏差超容差", s.seam_id.0));
            }
            prev_e = s.end_samples;
        }
        TrackInvariantAuditReport {
            track_id: tid,
            clip_count: cids.len(),
            seam_count: s_list.len(),
            looped_clip_count: looped_n,
            all_source_bounds_valid: b_ok,
            all_envelopes_valid: e_ok,
            all_crossfades_non_colliding: nc_ok,
            max_equal_power_deviation: max_dev,
            passed: msgs.is_empty(),
            violation_messages_zh: msgs,
        }
    }

    fn recompute_seams(&mut self, tid: TrackLaneId) -> SpecResult<TrackCrossfadeRecomputeReport> {
        let refs: Vec<&TimelineClipSpan> =
            self.track_clips.get(&tid).map_or_else(Vec::new, |ids| {
                ids.iter().filter_map(|i| self.clips.get(i)).collect()
            });
        let rep =
            recompute_track_crossfades(tid, &refs, &self.media, &self.xfade_cfg, self.seam_seq)?;
        self.seam_seq = self.seam_seq.saturating_add(rep.seams.len() as u64 + 1);
        self.seams.insert(tid, rep.seams.clone());
        Ok(rep)
    }

    fn recompute_ramp(
        &mut self,
        cid: TimelineClipId,
        step: f64,
    ) -> SpecResult<Option<LoopBoundaryRampPlan>> {
        let c = self.clip_ref(cid)?;
        let plan =
            build_loop_boundary_ramp_plan(c, self.media_ref(c.media_id)?, &self.loop_cfg, step)?;
        if let Some(p) = &plan {
            self.ramps.insert(cid, p.clone());
        } else {
            self.ramps.remove(&cid);
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests;
