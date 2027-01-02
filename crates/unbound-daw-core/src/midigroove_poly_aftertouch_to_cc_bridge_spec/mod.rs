use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_CH: u8 = 15;
const MAX_U7: u8 = 127;
const MAX_U14: u16 = 16383;
const ONE_SEC_US: u64 = 1_000_000;

type E = PolyAftertouchBridgeError;
type Ev = MidiBridgeEvent;
type K = MidiBridgeEventKind;
pub type BridgeResult<T> = Result<T, E>;

#[derive(Debug, Clone, PartialEq)]
pub enum PolyAftertouchBridgeError {
    InvalidMidiField(&'static str, u16, u16),
    InvalidRange(&'static str, f64, f64, f64),
    InvalidDeadzone(f64, f64),
    InvalidCurve(&'static str),
    InvalidLookupTable(usize),
    InvalidLimit(&'static str, u64),
    InvalidNoteRange(u8, u8),
    DuplicateRouteId(u32),
    RouteNotFound(u32),
    InvalidTimestampRegression(u64, u64),
    InvalidCcPair(u8, u8),
    TargetCapabilityConflict(&'static str),
}
impl fmt::Display for PolyAftertouchBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            E::InvalidMidiField(k, v, m) => write!(f, "无效的{} {}，范围 0 至 {}", k, v, m),
            E::InvalidRange(k, a, b, v) => write!(f, "参数{}超出[{:.4},{:.4}]：{:.4}", k, a, b, v),
            E::InvalidDeadzone(a, b) => write!(f, "压力死区配置非法：{:.4} 须小于 {:.4}", a, b),
            E::InvalidCurve(s) => write!(f, "响应曲线配置非法：{}", s),
            E::InvalidLookupTable(i) => write!(f, "自定义响应查找表在索引 {} 处非法", i),
            E::InvalidLimit(k, v) => write!(f, "{}配置 {} 超出合法范围", k, v),
            E::InvalidNoteRange(a, b) => write!(f, "单音高键区范围非法：{} 至 {}", a, b),
            E::DuplicateRouteId(id) => write!(f, "存在重复的单音高路由规则编号 {}", id),
            E::RouteNotFound(id) => write!(f, "未找到编号为 {} 的单音高路由规则", id),
            E::InvalidTimestampRegression(p, c) => write!(f, "时间戳倒退：{} 至 {} 微秒", p, c),
            E::InvalidCcPair(m, l) => write!(f, "14 位控制器冲突：CC{} 与 CC{}", m, l),
            E::TargetCapabilityConflict(s) => write!(f, "目标合成器能力配置冲突：{}", s),
        }
    }
}
impl Error for PolyAftertouchBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BridgeDirection {
    PolyToChannelAndCc,
    ChannelAndCcToPoly,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PressureAggregationMode {
    Maximum,
    Average,
    LatestNote,
    HighestNote,
    LowestNote,
    WeightedAverage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReverseDispatchMode {
    AllActiveNotes,
    HighestActiveNoteOnly,
    LowestActiveNoteOnly,
    LatestActiveNoteOnly,
    WeightedByVelocity,
    ZoneScoped,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResponseCurveKind {
    Linear,
    Exponential(f64),
    Logarithmic(f64),
    SCurve(f64),
    Stepped(u8),
    CustomTable(Vec<(f64, f64)>),
}
impl ResponseCurveKind {
    pub fn validate(&self) -> BridgeResult<()> {
        match self {
            Self::Linear => Ok(()),
            Self::Exponential(v) | Self::SCurve(v) if v.is_finite() && (0.1..=10.0).contains(v) => {
                Ok(())
            }
            Self::Logarithmic(v) if v.is_finite() && (0.1..=20.0).contains(v) => Ok(()),
            Self::Stepped(n) if (2..=128).contains(n) => Ok(()),
            Self::CustomTable(ks) if ks.len() >= 2 => {
                let mut prev = -1.0_f64;
                for (i, &(x, y)) in ks.iter().enumerate() {
                    let ok_xy = x.is_finite() && y.is_finite() && x > prev;
                    if !(ok_xy && (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)) {
                        return Err(E::InvalidLookupTable(i));
                    }
                    prev = x;
                }
                Ok(())
            }
            Self::CustomTable(_) => Err(E::InvalidLookupTable(0)),
            _ => Err(E::InvalidCurve("曲线参数超出合法区间")),
        }
    }
    pub fn shape_unit(&self, x: f64) -> f64 {
        let c = x.clamp(0.0, 1.0);
        match self {
            Self::Linear => c,
            Self::Exponential(g) => c.powf(*g).clamp(0.0, 1.0),
            Self::Logarithmic(k) => {
                let d = (1.0 + *k).ln();
                if d <= f64::EPSILON {
                    c
                } else {
                    ((1.0 + *k * c).ln() / d).clamp(0.0, 1.0)
                }
            }
            Self::SCurve(_) if c <= 0.0 || c >= 1.0 => c,
            Self::SCurve(t) if c < 0.5 => (0.5 * (2.0 * c).powf(*t)).clamp(0.0, 1.0),
            Self::SCurve(t) => (1.0 - 0.5 * (2.0 * (1.0 - c)).powf(*t)).clamp(0.0, 1.0),
            Self::Stepped(n) => {
                let s = f64::from((*n).saturating_sub(1).max(1));
                ((c * s).round() / s).clamp(0.0, 1.0)
            }
            Self::CustomTable(ks) => interp(ks, c),
        }
    }
}
fn interp(ks: &[(f64, f64)], c: f64) -> f64 {
    let (Some(&first), Some(&last)) = (ks.first(), ks.last()) else {
        return c;
    };
    if c <= first.0 {
        return first.1.clamp(0.0, 1.0);
    }
    if c >= last.0 {
        return last.1.clamp(0.0, 1.0);
    }
    for w in ks.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if c >= x0 && c <= x1 {
            let span = x1 - x0;
            let y = if span <= f64::EPSILON {
                y1
            } else {
                y0 + ((c - x0) / span) * (y1 - y0)
            };
            return y.clamp(0.0, 1.0);
        }
    }
    c
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeadzoneAndCurveSpec {
    pub lower_threshold: f64,
    pub upper_ceiling: f64,
    pub output_min: f64,
    pub output_max: f64,
    pub invert: bool,
    pub curve: ResponseCurveKind,
}
impl Default for DeadzoneAndCurveSpec {
    fn default() -> Self {
        Self {
            lower_threshold: 0.04,
            upper_ceiling: 0.96,
            output_min: 0.0,
            output_max: 1.0,
            invert: false,
            curve: ResponseCurveKind::Linear,
        }
    }
}
impl DeadzoneAndCurveSpec {
    pub fn validate(&self) -> BridgeResult<()> {
        let (lo, hi) = (self.lower_threshold, self.upper_ceiling);
        if !lo.is_finite() || !hi.is_finite() || lo < 0.0 || hi > 1.0 || lo >= hi {
            return Err(PolyAftertouchBridgeError::InvalidDeadzone(lo, hi));
        }
        chk_range("输出下限", self.output_min, 0.0, 1.0)?;
        chk_range("输出上限", self.output_max, self.output_min, 1.0)?;
        self.curve.validate()
    }
    pub fn apply_normalized(&self, raw: f64) -> f64 {
        let (c, lo, hi) = (clamp_unit(raw), self.lower_threshold, self.upper_ceiling);
        let span = hi - lo;
        let act = if c <= lo || span <= f64::EPSILON {
            0.0
        } else {
            ((c - lo) / span).min(1.0)
        };
        let s = self.curve.shape_unit(act);
        let o = if self.invert { 1.0 - s } else { s };
        (self.output_min + o * (self.output_max - self.output_min)).clamp(0.0, 1.0)
    }
    pub fn evaluate_lut_128(&self) -> [u8; 128] {
        core::array::from_fn(|i| denormalize_u7(self.apply_normalized(normalize_u7(i as u8))))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeSmootherMode {
    Bypass,
    OnePoleExponential,
    LinearSlew,
    AsymmetricDualStage,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeSmootherSpec {
    pub mode: EnvelopeSmootherMode,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub note_off_decay_ms: f64,
    pub snap_epsilon: f64,
    pub sample_rate_hz: u32,
}
impl Default for EnvelopeSmootherSpec {
    fn default() -> Self {
        Self {
            mode: EnvelopeSmootherMode::OnePoleExponential,
            attack_ms: 8.0,
            release_ms: 28.0,
            note_off_decay_ms: 40.0,
            snap_epsilon: 0.0005,
            sample_rate_hz: 48000,
        }
    }
}
impl EnvelopeSmootherSpec {
    pub fn validate(&self) -> BridgeResult<()> {
        chk_range("起音平滑时间", self.attack_ms, 0.0, 10000.0)?;
        chk_range("释放平滑时间", self.release_ms, 0.0, 10000.0)?;
        chk_range("离键衰减时间", self.note_off_decay_ms, 0.0, 10000.0)?;
        chk_range("归零吸附阈值", self.snap_epsilon, 0.0, 0.05)?;
        chk_lim("采样率", u64::from(self.sample_rate_hz), 8000, 384000)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvelopeSmootherState {
    current_value: f64,
    stage_one_value: f64,
    last_timestamp_us: Option<u64>,
    in_note_off_decay: bool,
}
impl EnvelopeSmootherState {
    pub fn set_note_off_decay(&mut self, active: bool) {
        self.in_note_off_decay = active;
    }
    pub fn step(&mut self, target: f64, ts: u64, spec: &EnvelopeSmootherSpec) -> BridgeResult<f64> {
        use EnvelopeSmootherMode as M;
        let tgt = clamp_unit(target);
        let dt = match self.last_timestamp_us {
            Some(p) if ts < p => return Err(E::InvalidTimestampRegression(p, ts)),
            Some(p) => ts - p,
            None => 0,
        };
        self.last_timestamp_us = Some(ts);
        let cur = self.current_value;
        if spec.mode == M::Bypass || (dt == 0 && (tgt - cur).abs() <= spec.snap_epsilon) {
            (self.current_value, self.stage_one_value) = (tgt, tgt);
            return Ok(tgt);
        }
        if dt == 0 {
            return Ok(cur);
        }
        let ms = if tgt >= cur {
            spec.attack_ms
        } else if self.in_note_off_decay {
            spec.note_off_decay_ms
        } else {
            spec.release_ms
        };
        let dt_ms = dt as f64 / 1000.0;
        let alpha = |t: f64| {
            if t <= f64::EPSILON {
                1.0
            } else {
                (1.0 - (-dt_ms / t).exp()).clamp(0.0, 1.0)
            }
        };
        let next = match spec.mode {
            M::Bypass => tgt,
            M::OnePoleExponential => cur + alpha(ms) * (tgt - cur),
            M::LinearSlew => {
                let s = if ms <= f64::EPSILON {
                    1.0
                } else {
                    (dt_ms / ms).clamp(0.0, 1.0)
                };
                let d = tgt - cur;
                if d.abs() <= s {
                    tgt
                } else {
                    cur + d.signum() * s
                }
            }
            M::AsymmetricDualStage => {
                let a = alpha((ms * 0.5).max(0.0));
                self.stage_one_value += a * (tgt - self.stage_one_value);
                cur + a * (self.stage_one_value - cur)
            }
        };
        let snap = (tgt - next).abs() <= spec.snap_epsilon;
        self.current_value = if snap { tgt } else { next.clamp(0.0, 1.0) };
        if snap || spec.mode != M::AsymmetricDualStage {
            self.stage_one_value = self.current_value;
        }
        Ok(self.current_value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinningPolicySpec {
    pub enabled: bool,
    pub min_interval_us: u64,
    pub min_value_delta_u7: u8,
    pub min_value_delta_u14: u16,
    pub max_messages_per_second: u32,
    pub always_pass_extremes: bool,
    pub coalesce_pending: bool,
}
impl Default for ThinningPolicySpec {
    fn default() -> Self {
        Self {
            enabled: true,
            min_interval_us: 4000,
            min_value_delta_u7: 2,
            min_value_delta_u14: 64,
            max_messages_per_second: 250,
            always_pass_extremes: true,
            coalesce_pending: true,
        }
    }
}
impl ThinningPolicySpec {
    pub fn validate(&self) -> BridgeResult<()> {
        chk_lim("节流间隔", self.min_interval_us, 0, ONE_SEC_US)?;
        chk_u7("节流阈值", self.min_value_delta_u7)?;
        chk_max("14 位节流阈值", self.min_value_delta_u14, MAX_U14)?;
        chk_lim(
            "总线速率上限",
            u64::from(self.max_messages_per_second),
            1,
            4000,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningDecision {
    EmitImmediate,
    DroppedByDelta,
    CoalescedPending,
    DroppedByRateLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamKey {
    PolyAftertouch(u8, u8),
    ChannelAftertouch(u8),
    ControlChange7Bit(u8, u8),
    ControlChange14Bit(u8, u8, u8),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamThinningState {
    last_emitted_us: Option<u64>,
    last_emitted_value: Option<u16>,
    pending_value: Option<u16>,
    window_start_us: u64,
    window_emitted_count: u32,
}
impl StreamThinningState {
    pub fn evaluate(
        &mut self,
        ts: u64,
        val: u16,
        is_14: bool,
        spec: &ThinningPolicySpec,
        cap_hz: u32,
    ) -> ThinningDecision {
        use ThinningDecision as D;
        if !spec.enabled {
            self.record(ts, val);
            return D::EmitImmediate;
        }
        let max_v = if is_14 { MAX_U14 } else { u16::from(MAX_U7) };
        let extreme = spec.always_pass_extremes && (val == 0 || val >= max_v);
        if let Some(last) = self.last_emitted_value {
            let min_d = if is_14 {
                spec.min_value_delta_u14
            } else {
                u16::from(spec.min_value_delta_u7)
            };
            if last == val || (!extreme && last.abs_diff(val) < min_d) {
                return D::DroppedByDelta;
            }
        }
        if !extreme && !self.can_emit(ts, spec, cap_hz) {
            if spec.coalesce_pending {
                self.pending_value = Some(val);
                return D::CoalescedPending;
            }
            return D::DroppedByRateLimit;
        }
        self.record(ts, val);
        D::EmitImmediate
    }
    pub fn flush_due(&mut self, ts: u64, spec: &ThinningPolicySpec, cap_hz: u32) -> Option<u16> {
        let p = self.pending_value?;
        if !self.can_emit(ts, spec, cap_hz) {
            return None;
        }
        if self.last_emitted_value == Some(p) {
            self.pending_value = None;
            return None;
        }
        self.record(ts, p);
        Some(p)
    }
    fn can_emit(&mut self, ts: u64, spec: &ThinningPolicySpec, cap_hz: u32) -> bool {
        let too_soon = self
            .last_emitted_us
            .is_some_and(|l| ts.saturating_sub(l) < spec.min_interval_us);
        if too_soon {
            return false;
        }
        self.refresh_window(ts);
        self.window_emitted_count < spec.max_messages_per_second.min(cap_hz.max(1))
    }
    fn refresh_window(&mut self, ts: u64) {
        if self.last_emitted_us.is_none() || ts.saturating_sub(self.window_start_us) >= ONE_SEC_US {
            (self.window_start_us, self.window_emitted_count) = (ts, 0);
        }
    }
    fn record(&mut self, ts: u64, val: u16) {
        self.refresh_window(ts);
        (
            self.last_emitted_us,
            self.last_emitted_value,
            self.pending_value,
        ) = (Some(ts), Some(val), None);
        self.window_emitted_count = self.window_emitted_count.saturating_add(1);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SynthAftertouchCapability {
    pub synth_name: String,
    pub supports_poly_aftertouch: bool,
    pub supports_channel_aftertouch: bool,
    pub supports_high_res_cc14: bool,
    pub supports_mpe_per_note_channel: bool,
    pub supported_cc_numbers: BTreeSet<u8>,
    pub max_bus_messages_per_sec: u32,
}
impl Default for SynthAftertouchCapability {
    fn default() -> Self {
        Self {
            synth_name: String::from("通用多音色合成器"),
            supports_poly_aftertouch: true,
            supports_channel_aftertouch: true,
            supports_high_res_cc14: false,
            supports_mpe_per_note_channel: false,
            supported_cc_numbers: BTreeSet::from([1, 11, 33, 74]),
            max_bus_messages_per_sec: 500,
        }
    }
}
impl SynthAftertouchCapability {
    pub fn legacy_channel_only(name: &str) -> Self {
        Self {
            synth_name: name.into(),
            supports_poly_aftertouch: false,
            supported_cc_numbers: BTreeSet::from([1, 11]),
            max_bus_messages_per_sec: 200,
            ..Self::default()
        }
    }
    pub fn cc_only(name: &str, ccs: &[u8], hi: bool) -> Self {
        Self {
            synth_name: name.into(),
            supports_poly_aftertouch: false,
            supports_channel_aftertouch: false,
            supports_high_res_cc14: hi,
            supported_cc_numbers: ccs.iter().copied().collect(),
            max_bus_messages_per_sec: 250,
            ..Self::default()
        }
    }
    pub fn mpe_capable(name: &str) -> Self {
        Self {
            synth_name: name.into(),
            supports_poly_aftertouch: false,
            supports_mpe_per_note_channel: true,
            supported_cc_numbers: BTreeSet::from([74]),
            max_bus_messages_per_sec: 600,
            ..Self::default()
        }
    }
    pub fn validate(&self) -> BridgeResult<()> {
        for &cc in &self.supported_cc_numbers {
            chk_u7("MIDI 控制器", cc)?;
        }
        chk_lim(
            "合成器速率上限",
            u64::from(self.max_bus_messages_per_sec),
            1,
            4000,
        )?;
        if self.supports_mpe_per_note_channel && !self.supports_channel_aftertouch {
            return Err(E::TargetCapabilityConflict(
                "MPE 每音高通道触后需同时启用通道触后",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackTargetKind {
    PassThroughPolyAftertouch,
    MpeMemberChannelPressure(u8, u8),
    ChannelAftertouch,
    HighResCcPair(u8, u8),
    SingleCc(u8),
    MuteAndDrop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReasonCode {
    NativePolySupported,
    DegradedToMpePerNote,
    DegradedToChannelPressure,
    DegradedToHighResCc,
    DegradedToSingleCc,
    DegradedToAlternativeCc,
    DroppedUnsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackResolution {
    pub effective_target: FallbackTargetKind,
    pub degraded: bool,
    pub effective_aggregation: PressureAggregationMode,
    pub effective_rate_cap_hz: u32,
    pub reason_code: FallbackReasonCode,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackPolicySpec {
    pub preferred_fallback_cc: u8,
    pub preferred_lsb_cc: Option<u8>,
    pub prefer_mpe_when_available: bool,
    pub prefer_channel_pressure_before_cc: bool,
    pub allow_high_res_cc: bool,
    pub mpe_channel_range: (u8, u8),
    pub fallback_aggregation: PressureAggregationMode,
}
impl Default for FallbackPolicySpec {
    fn default() -> Self {
        Self {
            preferred_fallback_cc: 1,
            preferred_lsb_cc: Some(33),
            prefer_mpe_when_available: true,
            prefer_channel_pressure_before_cc: true,
            allow_high_res_cc: true,
            mpe_channel_range: (1, 15),
            fallback_aggregation: PressureAggregationMode::Maximum,
        }
    }
}
impl FallbackPolicySpec {
    pub fn validate(&self) -> BridgeResult<()> {
        chk_u7("首选降级控制器", self.preferred_fallback_cc)?;
        if let Some(lsb) = self.preferred_lsb_cc {
            chk_cc_pair(self.preferred_fallback_cc, lsb)?;
        }
        let (s, e) = self.mpe_channel_range;
        if s > e || e > MAX_CH {
            return Err(E::InvalidLimit("MPE 通道区间", u64::from(e)));
        }
        Ok(())
    }
    pub fn resolve_target(
        &self,
        cap: &SynthAftertouchCapability,
        primary: PressureAggregationMode,
    ) -> BridgeResult<FallbackResolution> {
        use FallbackReasonCode as R;
        use FallbackTargetKind as T;
        self.validate()?;
        cap.validate()?;
        let (msb, ccs, (ms, me)) = (
            self.preferred_fallback_cc,
            &cap.supported_cc_numbers,
            self.mpe_channel_range,
        );
        let hi_cc = self.allow_high_res_cc && cap.supports_high_res_cc14;
        let (target, reason) = if cap.supports_poly_aftertouch {
            (T::PassThroughPolyAftertouch, R::NativePolySupported)
        } else if self.prefer_mpe_when_available && cap.supports_mpe_per_note_channel {
            (T::MpeMemberChannelPressure(ms, me), R::DegradedToMpePerNote)
        } else if self.prefer_channel_pressure_before_cc && cap.supports_channel_aftertouch {
            (T::ChannelAftertouch, R::DegradedToChannelPressure)
        } else if hi_cc
            && let Some(lsb) = self.preferred_lsb_cc
            && ccs.contains(&msb)
            && ccs.contains(&lsb)
        {
            (T::HighResCcPair(msb, lsb), R::DegradedToHighResCc)
        } else if ccs.contains(&msb) {
            (T::SingleCc(msb), R::DegradedToSingleCc)
        } else if let Some(&alt) = ccs.iter().next() {
            (T::SingleCc(alt), R::DegradedToAlternativeCc)
        } else if cap.supports_channel_aftertouch {
            (T::ChannelAftertouch, R::DegradedToChannelPressure)
        } else {
            (T::MuteAndDrop, R::DroppedUnsupported)
        };
        let agg = if matches!(reason, R::NativePolySupported | R::DegradedToMpePerNote) {
            primary
        } else {
            self.fallback_aggregation
        };
        let desc = match reason {
            R::NativePolySupported => "原生复音触后直通",
            R::DegradedToMpePerNote => "降级至 MPE 成员通道触后",
            R::DegradedToChannelPressure => "降级为聚合通道触后",
            R::DegradedToHighResCc => "降级为 14 位高精度 CC",
            R::DegradedToSingleCc => "降级为首选 7 位 CC",
            R::DegradedToAlternativeCc => "降级为可用替代 CC",
            R::DroppedUnsupported => "无可用触后或 CC，已静默拦截",
        };
        Ok(FallbackResolution {
            effective_target: target,
            degraded: reason != R::NativePolySupported,
            effective_aggregation: agg,
            effective_rate_cap_hz: cap.max_bus_messages_per_sec,
            reason_code: reason,
            summary_zh: format!("合成器「{}」：{}", cap.synth_name, desc),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteOutputTarget {
    PolyAftertouch(u8, Option<u8>),
    ChannelAftertouch(u8),
    ControlChange7Bit(u8, u8),
    ControlChange14Bit(u8, u8, u8),
}
impl RouteOutputTarget {
    pub fn validate(&self) -> BridgeResult<()> {
        match *self {
            Self::PolyAftertouch(c, r) => {
                chk_ch(c).and_then(|_| r.map_or(Ok(()), |n| chk_u7("MIDI 音高", n)))
            }
            Self::ChannelAftertouch(c) => chk_ch(c),
            Self::ControlChange7Bit(c, cc) => chk_ch(c).and_then(|_| chk_u7("MIDI 控制器", cc)),
            Self::ControlChange14Bit(c, m, l) => chk_ch(c).and_then(|_| chk_cc_pair(m, l)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchRouteRule {
    pub route_id: u32,
    pub name: String,
    pub source_channel: Option<u8>,
    pub low_note: u8,
    pub high_note: u8,
    pub weight: f64,
    pub scale: f64,
    pub offset_normalized: f64,
    pub target: RouteOutputTarget,
    pub curve_override: Option<DeadzoneAndCurveSpec>,
    pub enabled: bool,
}
impl PitchRouteRule {
    pub fn validate(&self) -> BridgeResult<()> {
        if let Some(ch) = self.source_channel {
            chk_ch(ch)?;
        }
        if self.low_note > self.high_note || self.high_note > MAX_U7 {
            return Err(E::InvalidNoteRange(self.low_note, self.high_note));
        }
        chk_range("路由权重", self.weight, 0.0, 16.0)?;
        chk_range("路由缩放", self.scale, -4.0, 4.0)?;
        chk_range("路由偏移", self.offset_normalized, -1.0, 1.0)?;
        self.target.validate()?;
        self.curve_override
            .as_ref()
            .map_or(Ok(()), DeadzoneAndCurveSpec::validate)
    }
    pub fn matches(&self, ch: u8, note: u8) -> bool {
        let ch_ok = self.source_channel.is_none_or(|c| c == ch);
        self.enabled && ch_ok && (self.low_note..=self.high_note).contains(&note)
    }
    pub fn transform_pressure(&self, raw: f64, def: &DeadzoneAndCurveSpec) -> f64 {
        let m = self
            .curve_override
            .as_ref()
            .unwrap_or(def)
            .apply_normalized(raw);
        (m * self.scale + self.offset_normalized).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiBridgeEventKind {
    NoteOn(u8, u8),
    NoteOff(u8),
    PolyAftertouch(u8, u8),
    ChannelAftertouch(u8),
    ControlChange(u8, u8),
    ControlChange14Bit(u8, u8, u16),
    AllNotesOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiBridgeEvent {
    pub timestamp_us: u64,
    pub channel: u8,
    pub kind: MidiBridgeEventKind,
}
impl MidiBridgeEvent {
    pub fn new(timestamp_us: u64, channel: u8, kind: K) -> Self {
        Self {
            timestamp_us,
            channel,
            kind,
        }
    }
    pub fn validate(&self) -> BridgeResult<()> {
        chk_ch(self.channel)?;
        match self.kind {
            K::NoteOn(n, v) => chk_u7("MIDI 音高", n).and_then(|_| chk_u7("音符力度", v)),
            K::NoteOff(n) => chk_u7("MIDI 音高", n),
            K::PolyAftertouch(n, p) => chk_u7("MIDI 音高", n).and_then(|_| chk_u7("复音压力", p)),
            K::ChannelAftertouch(p) => chk_u7("通道压力", p),
            K::ControlChange(cc, v) => {
                chk_u7("MIDI 控制器", cc).and_then(|_| chk_u7("控制器数值", v))
            }
            K::ControlChange14Bit(m, l, v) => {
                chk_cc_pair(m, l).and_then(|_| chk_max("14 位数值", v, MAX_U14))
            }
            K::AllNotesOff => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveKeyState {
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub raw_pressure: u8,
    pub normalized_pressure: f64,
    pub note_on_order: u64,
    pub last_update_us: u64,
    pub mpe_assigned_channel: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BridgeTelemetry {
    pub poly_in_count: u64,
    pub channel_at_in_count: u64,
    pub cc_in_count: u64,
    pub poly_out_count: u64,
    pub channel_at_out_count: u64,
    pub cc_out_count: u64,
    pub thinned_drop_count: u64,
    pub thinned_coalesced_count: u64,
    pub fallback_redirect_count: u64,
    pub active_note_peak: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeConfigSpec {
    pub direction: BridgeDirection,
    pub aggregation_mode: PressureAggregationMode,
    pub reverse_dispatch_mode: ReverseDispatchMode,
    pub reverse_source_cc: Option<u8>,
    pub reverse_source_lsb_cc: Option<u8>,
    pub deadzone_and_curve: DeadzoneAndCurveSpec,
    pub smoother: EnvelopeSmootherSpec,
    pub thinning: ThinningPolicySpec,
    pub fallback: FallbackPolicySpec,
    pub capability: SynthAftertouchCapability,
    pub pitch_routes: Vec<PitchRouteRule>,
    pub emit_zero_on_all_notes_off: bool,
}
impl Default for BridgeConfigSpec {
    fn default() -> Self {
        Self {
            direction: BridgeDirection::Bidirectional,
            aggregation_mode: PressureAggregationMode::Maximum,
            reverse_dispatch_mode: ReverseDispatchMode::AllActiveNotes,
            reverse_source_cc: Some(1),
            reverse_source_lsb_cc: Some(33),
            deadzone_and_curve: DeadzoneAndCurveSpec::default(),
            smoother: EnvelopeSmootherSpec::default(),
            thinning: ThinningPolicySpec::default(),
            fallback: FallbackPolicySpec::default(),
            capability: SynthAftertouchCapability::default(),
            pitch_routes: Vec::new(),
            emit_zero_on_all_notes_off: true,
        }
    }
}
impl BridgeConfigSpec {
    pub fn validate(&self) -> BridgeResult<()> {
        if let Some(cc) = self.reverse_source_cc {
            chk_u7("反向控制器", cc)?;
            if let Some(lsb) = self.reverse_source_lsb_cc {
                chk_cc_pair(cc, lsb)?;
            }
        }
        self.deadzone_and_curve.validate()?;
        self.smoother.validate()?;
        self.thinning.validate()?;
        self.fallback.validate()?;
        self.capability.validate()?;
        let mut seen = BTreeSet::new();
        for r in &self.pitch_routes {
            r.validate()?;
            if !seen.insert(r.route_id) {
                return Err(PolyAftertouchBridgeError::DuplicateRouteId(r.route_id));
            }
        }
        Ok(())
    }
    pub fn resolve_fallback(&self) -> BridgeResult<FallbackResolution> {
        self.fallback
            .resolve_target(&self.capability, self.aggregation_mode)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeAuditReport {
    pub valid: bool,
    pub degraded_mode_active: bool,
    pub effective_target: FallbackTargetKind,
    pub estimated_max_bus_rate_hz: u32,
    pub pitch_coverage_count: usize,
    pub uncovered_note_count: usize,
    pub worst_case_attack_90pct_ms: f64,
    pub notes_zh: Vec<String>,
}

pub fn evaluate_bridge_spec_compliance(cfg: &BridgeConfigSpec) -> BridgeResult<BridgeAuditReport> {
    cfg.validate()?;
    let res = cfg.resolve_fallback()?;
    let (mut covered, mut routes_on) = (BTreeSet::new(), 0_u32);
    for r in cfg.pitch_routes.iter().filter(|r| r.enabled) {
        covered.extend(r.low_note..=r.high_note);
        routes_on += 1;
    }
    let cap = cfg
        .thinning
        .max_messages_per_second
        .min(res.effective_rate_cap_hz);
    let est = cap.saturating_mul(routes_on.max(1));
    let atk = match cfg.smoother.mode {
        EnvelopeSmootherMode::Bypass => 0.0,
        EnvelopeSmootherMode::OnePoleExponential => cfg.smoother.attack_ms * 2.302585,
        EnvelopeSmootherMode::LinearSlew => cfg.smoother.attack_ms * 0.9,
        EnvelopeSmootherMode::AsymmetricDualStage => cfg.smoother.attack_ms * 1.945,
    };
    let mut notes_zh = vec![res.summary_zh.clone()];
    if !cfg.thinning.enabled {
        notes_zh.push("防洪泛节流已关闭，高密度复音触后可能引发总线饱和".into());
    }
    if est > cfg.capability.max_bus_messages_per_sec {
        notes_zh.push(format!(
            "峰值速率 {} 高于上限 {}",
            est, cfg.capability.max_bus_messages_per_sec
        ));
    }
    Ok(BridgeAuditReport {
        valid: true,
        degraded_mode_active: res.degraded,
        effective_target: res.effective_target,
        estimated_max_bus_rate_hz: est,
        pitch_coverage_count: covered.len(),
        uncovered_note_count: 128_usize.saturating_sub(covered.len()),
        worst_case_attack_90pct_ms: atk,
        notes_zh,
    })
}

#[derive(Debug, Clone, Default)]
struct RuntimeState {
    active_keys: BTreeMap<(u8, u8), ActiveKeyState>,
    order_counter: u64,
    last_timestamp_us: Option<u64>,
    agg_smoother: EnvelopeSmootherState,
    route_smoothers: BTreeMap<u32, EnvelopeSmootherState>,
    note_smoothers: BTreeMap<(u8, u8), EnvelopeSmootherState>,
    thinning: BTreeMap<StreamKey, StreamThinningState>,
    mpe_usage: BTreeMap<u8, usize>,
    telemetry: BridgeTelemetry,
}

#[derive(Debug, Clone)]
pub struct PolyAftertouchBridgeEngine {
    config: BridgeConfigSpec,
    fallback: FallbackResolution,
    rt: RuntimeState,
}
impl PolyAftertouchBridgeEngine {
    pub fn new(config: BridgeConfigSpec) -> BridgeResult<Self> {
        config.validate()?;
        let fallback = config.resolve_fallback()?;
        Ok(Self {
            config,
            fallback,
            rt: RuntimeState::default(),
        })
    }
    pub fn fallback_resolution(&self) -> &FallbackResolution {
        &self.fallback
    }
    pub fn telemetry(&self) -> &BridgeTelemetry {
        &self.rt.telemetry
    }
    pub fn active_key_count(&self) -> usize {
        self.rt.active_keys.len()
    }
    pub fn reset_runtime_state(&mut self) {
        self.rt = RuntimeState::default();
    }
    pub fn update_capability(
        &mut self,
        cap: SynthAftertouchCapability,
    ) -> BridgeResult<FallbackResolution> {
        let res = self
            .config
            .fallback
            .resolve_target(&cap, self.config.aggregation_mode)?;
        self.config.capability = cap;
        self.fallback = res.clone();
        self.rt.mpe_usage.clear();
        for k in self.rt.active_keys.values_mut() {
            k.mpe_assigned_channel = None;
        }
        Ok(res)
    }
    pub fn remove_route(&mut self, id: u32) -> BridgeResult<PitchRouteRule> {
        let pos = self
            .config
            .pitch_routes
            .iter()
            .position(|r| r.route_id == id);
        let idx = pos.ok_or(E::RouteNotFound(id))?;
        self.rt.route_smoothers.remove(&id);
        Ok(self.config.pitch_routes.remove(idx))
    }
    pub fn process_batch(&mut self, events: &[Ev]) -> BridgeResult<Vec<Ev>> {
        let mut out = Vec::new();
        for ev in events {
            out.extend(self.process_event(ev)?);
        }
        Ok(out)
    }
    pub fn process_event(&mut self, ev: &Ev) -> BridgeResult<Vec<Ev>> {
        use BridgeDirection as D;
        ev.validate()?;
        let (ts, ch, dir) = (ev.timestamp_us, ev.channel, self.config.direction);
        self.advance_clock(ts)?;
        let mut out = Vec::new();
        let rev_ok = dir != D::PolyToChannelAndCc;
        match ev.kind {
            K::NoteOn(n, 0) | K::NoteOff(n) => self.handle_note_off(ts, ch, n, &mut out)?,
            K::NoteOn(n, v) => self.handle_note_on(ts, ch, n, v),
            K::AllNotesOff => self.handle_all_notes_off(ts, ch, &mut out)?,
            K::PolyAftertouch(n, p) => {
                self.rt.telemetry.poly_in_count += 1;
                if dir != D::ChannelAndCcToPoly {
                    self.handle_poly_at(ts, ch, n, p, &mut out)?;
                }
            }
            K::ChannelAftertouch(p) => {
                self.rt.telemetry.channel_at_in_count += 1;
                if rev_ok {
                    self.handle_reverse(ts, ch, normalize_u7(p), &mut out)?;
                }
            }
            K::ControlChange(cc, v) => {
                self.rt.telemetry.cc_in_count += 1;
                if rev_ok && self.config.reverse_source_cc == Some(cc) {
                    self.handle_reverse(ts, ch, normalize_u7(v), &mut out)?;
                }
            }
            K::ControlChange14Bit(m, l, v) => {
                self.rt.telemetry.cc_in_count += 1;
                let pair_ok = self.config.reverse_source_cc == Some(m)
                    && self.config.reverse_source_lsb_cc == Some(l);
                if rev_ok && pair_ok {
                    self.handle_reverse(ts, ch, normalize_u14(v), &mut out)?;
                }
            }
        }
        Ok(out)
    }
    pub fn flush_pending(&mut self, ts: u64) -> BridgeResult<Vec<Ev>> {
        self.advance_clock(ts)?;
        let keys: Vec<StreamKey> = self.rt.thinning.keys().copied().collect();
        let cap = self.fallback.effective_rate_cap_hz;
        let mut flushed = Vec::new();
        for key in keys {
            if let Some(st) = self.rt.thinning.get_mut(&key)
                && let Some(v) = st.flush_due(ts, &self.config.thinning, cap)
            {
                let ev = stream_key_to_event(key, ts, v);
                self.record_out(&ev);
                flushed.push(ev);
            }
        }
        Ok(flushed)
    }
    fn channel_keys(&self, ch: u8) -> Vec<&ActiveKeyState> {
        self.rt
            .active_keys
            .values()
            .filter(|k| k.channel == ch)
            .collect()
    }
    pub fn compute_aggregated_pressure(&self, ch: u8) -> f64 {
        use PressureAggregationMode as A;
        let ks = self.channel_keys(ch);
        if ks.is_empty() {
            return 0.0;
        }
        let np = |k: &&ActiveKeyState| k.normalized_pressure;
        match self.fallback.effective_aggregation {
            A::Maximum => ks.iter().map(np).fold(0.0_f64, f64::max),
            A::Average => (ks.iter().map(np).sum::<f64>() / ks.len() as f64).clamp(0.0, 1.0),
            A::LatestNote => ks
                .iter()
                .max_by_key(|k| (k.note_on_order, k.note))
                .map_or(0.0, np),
            A::HighestNote => ks.iter().max_by_key(|k| k.note).map_or(0.0, np),
            A::LowestNote => ks.iter().min_by_key(|k| k.note).map_or(0.0, np),
            A::WeightedAverage => {
                let (ws, wt) = ks.iter().fold((0.0, 0.0), |(s, t), k| {
                    let w = self.note_weight(k.channel, k.note);
                    (s + k.normalized_pressure * w, t + w)
                });
                if wt <= f64::EPSILON {
                    0.0
                } else {
                    (ws / wt).clamp(0.0, 1.0)
                }
            }
        }
    }
    fn advance_clock(&mut self, ts: u64) -> BridgeResult<()> {
        if let Some(prev) = self.rt.last_timestamp_us
            && ts < prev
        {
            return Err(E::InvalidTimestampRegression(prev, ts));
        }
        self.rt.last_timestamp_us = Some(ts);
        Ok(())
    }
    fn handle_note_on(&mut self, ts: u64, ch: u8, note: u8, velocity: u8) {
        self.rt.order_counter += 1;
        let mpe = match self.fallback.effective_target {
            FallbackTargetKind::MpeMemberChannelPressure(s, e) => Some(self.alloc_mpe(s, e)),
            _ => None,
        };
        if let Some(old) = self
            .rt
            .active_keys
            .get(&(ch, note))
            .and_then(|k| k.mpe_assigned_channel)
        {
            self.free_mpe(old);
        }
        let st = ActiveKeyState {
            channel: ch,
            note,
            velocity,
            raw_pressure: 0,
            normalized_pressure: 0.0,
            note_on_order: self.rt.order_counter,
            last_update_us: ts,
            mpe_assigned_channel: mpe,
        };
        self.rt.active_keys.insert((ch, note), st);
        self.rt.agg_smoother.set_note_off_decay(false);
        let peak = self
            .rt
            .telemetry
            .active_note_peak
            .max(self.rt.active_keys.len());
        self.rt.telemetry.active_note_peak = peak;
    }
    fn release_key(&mut self, key: (u8, u8)) -> Option<u8> {
        self.rt.note_smoothers.remove(&key);
        let mpe = self
            .rt
            .active_keys
            .remove(&key)
            .and_then(|k| k.mpe_assigned_channel);
        if let Some(c) = mpe {
            self.free_mpe(c);
        }
        mpe
    }
    fn handle_note_off(
        &mut self,
        ts: u64,
        ch: u8,
        note: u8,
        out: &mut Vec<Ev>,
    ) -> BridgeResult<()> {
        if let Some(mc) = self.release_key((ch, note)) {
            self.push(ts, mc, K::ChannelAftertouch(0), out);
        }
        if !self.rt.active_keys.values().any(|k| k.channel == ch) {
            self.rt.agg_smoother.set_note_off_decay(true);
        }
        if self.config.direction != BridgeDirection::ChannelAndCcToPoly {
            let agg = self.compute_aggregated_pressure(ch);
            let sm = self.rt.agg_smoother.step(agg, ts, &self.config.smoother)?;
            self.emit_fallback(ts, ch, sm, out);
        }
        Ok(())
    }
    fn handle_all_notes_off(&mut self, ts: u64, ch: u8, out: &mut Vec<Ev>) -> BridgeResult<()> {
        let keys: Vec<_> = self
            .rt
            .active_keys
            .keys()
            .copied()
            .filter(|(c, _)| *c == ch)
            .collect();
        for key in keys {
            let _ = self.release_key(key);
        }
        self.rt.agg_smoother.set_note_off_decay(true);
        let _ = self.rt.agg_smoother.step(0.0, ts, &self.config.smoother)?;
        if self.config.emit_zero_on_all_notes_off {
            self.emit_fallback(ts, ch, 0.0, out);
        }
        Ok(())
    }
    fn handle_poly_at(
        &mut self,
        ts: u64,
        ch: u8,
        note: u8,
        raw: u8,
        out: &mut Vec<Ev>,
    ) -> BridgeResult<()> {
        use FallbackTargetKind as T;
        let norm = normalize_u7(raw);
        let mapped = self.config.deadzone_and_curve.apply_normalized(norm);
        if !self.rt.active_keys.contains_key(&(ch, note)) {
            self.handle_note_on(ts, ch, note, 100);
        }
        if let Some(e) = self.rt.active_keys.get_mut(&(ch, note)) {
            (e.raw_pressure, e.normalized_pressure, e.last_update_us) = (raw, mapped, ts);
        }
        let routes: Vec<_> = self
            .config
            .pitch_routes
            .iter()
            .filter(|r| r.matches(ch, note))
            .cloned()
            .collect();
        if !routes.is_empty() {
            for r in routes {
                let tgt = r.transform_pressure(norm, &self.config.deadzone_and_curve);
                let sm = self
                    .rt
                    .route_smoothers
                    .entry(r.route_id)
                    .or_default()
                    .step(tgt, ts, &self.config.smoother)?;
                self.emit(build_route_event(&r, ts, note, sm), out);
            }
            return Ok(());
        }
        match self.fallback.effective_target {
            T::PassThroughPolyAftertouch => {
                let sm = self.step_note(ch, note, mapped, ts)?;
                self.push(ts, ch, K::PolyAftertouch(note, denormalize_u7(sm)), out);
            }
            T::MpeMemberChannelPressure(_, _) => {
                let mc = self
                    .rt
                    .active_keys
                    .get(&(ch, note))
                    .and_then(|k| k.mpe_assigned_channel)
                    .unwrap_or(ch);
                let sm = self.step_note(ch, note, mapped, ts)?;
                self.rt.telemetry.fallback_redirect_count += 1;
                self.push(ts, mc, K::ChannelAftertouch(denormalize_u7(sm)), out);
            }
            _ => {
                let agg = self.compute_aggregated_pressure(ch);
                self.rt.agg_smoother.set_note_off_decay(false);
                let sm = self.rt.agg_smoother.step(agg, ts, &self.config.smoother)?;
                self.rt.telemetry.fallback_redirect_count += 1;
                self.emit_fallback(ts, ch, sm, out);
            }
        }
        Ok(())
    }
    fn handle_reverse(
        &mut self,
        ts: u64,
        ch: u8,
        raw_norm: f64,
        out: &mut Vec<Ev>,
    ) -> BridgeResult<()> {
        let mapped = self.config.deadzone_and_curve.apply_normalized(raw_norm);
        for (note, scale) in self.reverse_targets(ch) {
            let sm = self.step_note(ch, note, (mapped * scale).clamp(0.0, 1.0), ts)?;
            let p = denormalize_u7(sm);
            if let Some(e) = self.rt.active_keys.get_mut(&(ch, note)) {
                (e.raw_pressure, e.normalized_pressure, e.last_update_us) = (p, sm, ts);
            }
            self.push(ts, ch, K::PolyAftertouch(note, p), out);
        }
        Ok(())
    }
    fn step_note(&mut self, ch: u8, note: u8, tgt: f64, ts: u64) -> BridgeResult<f64> {
        self.rt
            .note_smoothers
            .entry((ch, note))
            .or_default()
            .step(tgt, ts, &self.config.smoother)
    }
    fn reverse_targets(&self, ch: u8) -> Vec<(u8, f64)> {
        use ReverseDispatchMode as R;
        let act = self.channel_keys(ch);
        if act.is_empty() {
            return Vec::new();
        }
        let one = |k: Option<&&ActiveKeyState>| k.map(|x| vec![(x.note, 1.0)]).unwrap_or_default();
        match self.config.reverse_dispatch_mode {
            R::AllActiveNotes => act.iter().map(|k| (k.note, 1.0)).collect(),
            R::HighestActiveNoteOnly => one(act.iter().max_by_key(|k| k.note)),
            R::LowestActiveNoteOnly => one(act.iter().min_by_key(|k| k.note)),
            R::LatestActiveNoteOnly => one(act.iter().max_by_key(|k| (k.note_on_order, k.note))),
            R::WeightedByVelocity => act
                .iter()
                .map(|k| (k.note, normalize_u7(k.velocity).max(0.1)))
                .collect(),
            R::ZoneScoped => act
                .iter()
                .filter(|k| {
                    self.config
                        .pitch_routes
                        .iter()
                        .any(|r| r.matches(ch, k.note))
                })
                .map(|k| (k.note, self.note_weight(ch, k.note).clamp(0.1, 1.0)))
                .collect(),
        }
    }
    fn emit_fallback(&mut self, ts: u64, ch: u8, sm: f64, out: &mut Vec<Ev>) {
        use FallbackTargetKind as T;
        let kind = match self.fallback.effective_target {
            T::ChannelAftertouch => K::ChannelAftertouch(denormalize_u7(sm)),
            T::SingleCc(cc) => K::ControlChange(cc, denormalize_u7(sm)),
            T::HighResCcPair(m, l) => K::ControlChange14Bit(m, l, denormalize_u14(sm)),
            _ => return,
        };
        self.push(ts, ch, kind, out);
    }
    fn push(&mut self, ts: u64, ch: u8, kind: K, out: &mut Vec<Ev>) {
        self.emit(Ev::new(ts, ch, kind), out);
    }
    fn emit(&mut self, ev: Ev, out: &mut Vec<Ev>) {
        let Some((key, val, is_14)) = event_to_stream_key(&ev) else {
            return;
        };
        let cap = self.fallback.effective_rate_cap_hz;
        let st = self.rt.thinning.entry(key).or_default();
        match st.evaluate(ev.timestamp_us, val, is_14, &self.config.thinning, cap) {
            ThinningDecision::EmitImmediate => {
                self.record_out(&ev);
                out.push(ev);
            }
            ThinningDecision::DroppedByDelta | ThinningDecision::DroppedByRateLimit => {
                self.rt.telemetry.thinned_drop_count += 1;
            }
            ThinningDecision::CoalescedPending => self.rt.telemetry.thinned_coalesced_count += 1,
        }
    }
    fn record_out(&mut self, ev: &Ev) {
        let t = &mut self.rt.telemetry;
        match ev.kind {
            K::PolyAftertouch(_, _) => t.poly_out_count += 1,
            K::ChannelAftertouch(_) => t.channel_at_out_count += 1,
            K::ControlChange(_, _) | K::ControlChange14Bit(_, _, _) => t.cc_out_count += 1,
            _ => {}
        }
    }
    fn note_weight(&self, ch: u8, note: u8) -> f64 {
        let rs = &self.config.pitch_routes;
        rs.iter()
            .filter(|r| r.matches(ch, note))
            .map(|r| r.weight)
            .reduce(f64::max)
            .unwrap_or(1.0)
    }
    fn alloc_mpe(&mut self, s: u8, e: u8) -> u8 {
        let best = (s..=e)
            .min_by_key(|c| self.rt.mpe_usage.get(c).copied().unwrap_or(0))
            .unwrap_or(s);
        *self.rt.mpe_usage.entry(best).or_insert(0) += 1;
        best
    }
    fn free_mpe(&mut self, ch: u8) {
        if let Some(load) = self.rt.mpe_usage.get_mut(&ch) {
            *load = load.saturating_sub(1);
            if *load == 0 {
                self.rt.mpe_usage.remove(&ch);
            }
        }
    }
}

pub fn normalize_u7(v: u8) -> f64 {
    (f64::from(v.min(MAX_U7)) / f64::from(MAX_U7)).clamp(0.0, 1.0)
}
pub fn denormalize_u7(n: f64) -> u8 {
    (clamp_unit(n) * f64::from(MAX_U7)).round() as u8
}
pub fn normalize_u14(v: u16) -> f64 {
    (f64::from(v.min(MAX_U14)) / f64::from(MAX_U14)).clamp(0.0, 1.0)
}
pub fn denormalize_u14(n: f64) -> u16 {
    (clamp_unit(n) * f64::from(MAX_U14)).round() as u16
}
pub fn split_cc14(v: u16) -> (u8, u8) {
    let c = v.min(MAX_U14);
    (((c >> 7) & 0x7F) as u8, (c & 0x7F) as u8)
}

pub fn combine_cc14(msb: u8, lsb: u8) -> BridgeResult<u16> {
    chk_u7("高位字节", msb)?;
    chk_u7("低位字节", lsb)?;
    Ok((u16::from(msb) << 7) | u16::from(lsb))
}
fn clamp_unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
fn chk_ch(ch: u8) -> BridgeResult<()> {
    chk_max("MIDI 通道", u16::from(ch), u16::from(MAX_CH))
}
fn chk_u7(k: &'static str, v: u8) -> BridgeResult<()> {
    chk_max(k, u16::from(v), u16::from(MAX_U7))
}
fn chk_cc_pair(msb: u8, lsb: u8) -> BridgeResult<()> {
    chk_u7("高位控制器", msb)?;
    chk_u7("低位控制器", lsb)?;
    if msb == lsb {
        Err(E::InvalidCcPair(msb, lsb))
    } else {
        Ok(())
    }
}
fn chk_max(k: &'static str, v: u16, m: u16) -> BridgeResult<()> {
    if v > m {
        Err(E::InvalidMidiField(k, v, m))
    } else {
        Ok(())
    }
}
fn chk_lim(k: &'static str, v: u64, lo: u64, hi: u64) -> BridgeResult<()> {
    if !(lo..=hi).contains(&v) {
        Err(E::InvalidLimit(k, v))
    } else {
        Ok(())
    }
}
fn chk_range(k: &'static str, v: f64, lo: f64, hi: f64) -> BridgeResult<()> {
    if !v.is_finite() || v < lo || v > hi {
        Err(E::InvalidRange(k, lo, hi, v))
    } else {
        Ok(())
    }
}
fn build_route_event(r: &PitchRouteRule, ts: u64, note: u8, sm: f64) -> Ev {
    use RouteOutputTarget as T;
    let (ch, kind) = match r.target {
        T::PolyAftertouch(c, rm) => (c, K::PolyAftertouch(rm.unwrap_or(note), denormalize_u7(sm))),
        T::ChannelAftertouch(c) => (c, K::ChannelAftertouch(denormalize_u7(sm))),
        T::ControlChange7Bit(c, cc) => (c, K::ControlChange(cc, denormalize_u7(sm))),
        T::ControlChange14Bit(c, m, l) => (c, K::ControlChange14Bit(m, l, denormalize_u14(sm))),
    };
    Ev::new(ts, ch, kind)
}
fn event_to_stream_key(ev: &Ev) -> Option<(StreamKey, u16, bool)> {
    let ch = ev.channel;
    match ev.kind {
        K::PolyAftertouch(n, p) => Some((StreamKey::PolyAftertouch(ch, n), u16::from(p), false)),
        K::ChannelAftertouch(p) => Some((StreamKey::ChannelAftertouch(ch), u16::from(p), false)),
        K::ControlChange(cc, v) => {
            Some((StreamKey::ControlChange7Bit(ch, cc), u16::from(v), false))
        }
        K::ControlChange14Bit(m, l, v) => Some((StreamKey::ControlChange14Bit(ch, m, l), v, true)),
        _ => None,
    }
}
fn stream_key_to_event(key: StreamKey, ts: u64, value: u16) -> Ev {
    let v7 = value.min(u16::from(MAX_U7)) as u8;
    let (ch, kind) = match key {
        StreamKey::PolyAftertouch(c, n) => (c, K::PolyAftertouch(n, v7)),
        StreamKey::ChannelAftertouch(c) => (c, K::ChannelAftertouch(v7)),
        StreamKey::ControlChange7Bit(c, cc) => (c, K::ControlChange(cc, v7)),
        StreamKey::ControlChange14Bit(c, m, l) => {
            (c, K::ControlChange14Bit(m, l, value.min(MAX_U14)))
        }
    };
    Ev::new(ts, ch, kind)
}
