use CrossfadeAlignment as A;
use CrossfadeCurve as C;
use InputMonitorMode as M;
use MonitorSource as S;
use OverdubMode as O;
use PunchSessionEvent as Ev;
use PunchSpecError as E;
use TransportPhase as P;
use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SR: u32 = 8_000;
const MAX_SR: u32 = 384_000;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MAX_ROLL_BARS: u16 = 64;
const MAX_COUNT_IN_BARS: u16 = 16;
const MAX_CHANNELS: u16 = 64;
const DEFAULT_PPQ: u32 = 960;

#[derive(Debug, Clone, PartialEq)]
pub enum PunchSpecError {
    InvalidSampleRate(u32),
    InvalidTempoBpm(f64),
    InvalidTimeSignature(u8, u8),
    InvalidPpq(u32),
    InvalidPunchRange(u64, u64),
    PunchRangeTooShort(u64, u64),
    PunchRangeExceedsProject(u64, u64),
    InvalidLoopRange(u64, u64),
    PunchOutsideLoopRange(u64, u64, u64, u64),
    InvalidLoopMaxPasses(u32),
    InvalidRollBars(&'static str, u16, u16),
    InvalidPreRecordCapacity(usize),
    InvalidChannelCount(u16),
    InvalidCrossfadeWindow(u64, u64, u64),
    NoArmedTrack,
    TrackLockedOrFrozen(u32),
    TrackNotFound(u32),
    DuplicateTrackId(u32),
    TakeNotFound(u32, u64),
    InvalidTransition(String, &'static str),
    BufferSampleMismatch(usize, usize),
    EmptyTakeHistory,
}

impl fmt::Display for PunchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            E::InvalidSampleRate(v) => format!("采样率 {v} Hz 超出 {MIN_SR}..={MAX_SR} Hz"),
            E::InvalidTempoBpm(v) => {
                format!("工程速度 {v:.2} BPM 超出 {MIN_BPM:.1}..={MAX_BPM:.1}")
            }
            E::InvalidTimeSignature(n, d) => {
                format!("拍号 {n}/{d} 无效（分子 1..=32，分母为 2 的幂）")
            }
            E::InvalidPpq(v) => format!("PPQ={v} 无效，必须大于 0"),
            E::InvalidPunchRange(a, b) => format!("穿插区间无效：入点 {a} 须小于出点 {b}"),
            E::PunchRangeTooShort(a, m) => format!("穿插长度 {a} 过短，最小要求 {m} 采样点"),
            E::PunchRangeExceedsProject(o, e) => format!("穿插出点 {o} 超出工程终点 {e}"),
            E::InvalidLoopRange(s, e) => format!("循环区间无效：起点 {s} 须小于终点 {e}"),
            E::PunchOutsideLoopRange(a, b, s, e) => format!("穿插 [{a},{b}] 超出循环 [{s},{e}]"),
            E::InvalidLoopMaxPasses(p) => format!("循环轮次 {p} 无效，至少为 1"),
            E::InvalidRollBars(k, b, m) => format!("{k}小节数 {b} 超出上限 {m}"),
            E::InvalidPreRecordCapacity(c) => format!("预录缓冲容量 {c} 无效，启用须大于 0"),
            E::InvalidChannelCount(c) => format!("通道数 {c} 无效（允许 1..={MAX_CHANNELS}）"),
            E::InvalidCrossfadeWindow(i, o, l) => format!("交叉淡化 ({i}+{o}) 超过穿插长度 {l}"),
            E::NoArmedTrack => String::from("无武装录音音轨，无法启动自动穿插录音"),
            E::TrackLockedOrFrozen(id) => format!("音轨 {id} 已锁定或冻结，禁止武装录音"),
            E::TrackNotFound(id) => format!("未找到编号为 {id} 的音轨"),
            E::DuplicateTrackId(id) => format!("音轨编号 {id} 重复注册"),
            E::TakeNotFound(t, k) => format!("音轨 {t} 中不存在编号为 {k} 的叠录切片"),
            E::InvalidTransition(p, a) => format!("阶段（{p}）不允许：{a}"),
            E::BufferSampleMismatch(e, a) => format!("音频块长度不匹配：期望 {e}，实际 {a}"),
            E::EmptyTakeHistory => String::from("尚无已提交叠录切片，无法回滚"),
        };
        f.write_str(&msg)
    }
}

impl std::error::Error for PunchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, E> {
        if !(1..=32).contains(&numerator) || !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(E::InvalidTimeSignature(numerator, denominator));
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn quarter_notes_per_bar(&self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoMapSpec {
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub time_signature: TimeSignature,
    pub ppq: u32,
}

impl TempoMapSpec {
    pub fn new(
        sample_rate_hz: u32,
        tempo_bpm: f64,
        time_signature: TimeSignature,
    ) -> Result<Self, E> {
        let s = Self {
            sample_rate_hz,
            tempo_bpm,
            time_signature,
            ppq: DEFAULT_PPQ,
        };
        s.validate()?;
        Ok(s)
    }

    pub fn with_ppq(mut self, ppq: u32) -> Result<Self, E> {
        if ppq == 0 {
            return Err(E::InvalidPpq(0));
        }
        self.ppq = ppq;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), E> {
        if !(MIN_SR..=MAX_SR).contains(&self.sample_rate_hz) {
            return Err(E::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.tempo_bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&self.tempo_bpm) {
            return Err(E::InvalidTempoBpm(self.tempo_bpm));
        }
        let _ = TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        (self.ppq != 0).then_some(()).ok_or(E::InvalidPpq(0))
    }

    pub fn samples_per_beat(&self) -> f64 {
        (f64::from(self.sample_rate_hz) * 60.0 / self.tempo_bpm)
            * (4.0 / f64::from(self.time_signature.denominator))
    }

    pub fn samples_per_bar(&self) -> u64 {
        ((f64::from(self.sample_rate_hz) * 60.0 / self.tempo_bpm)
            * self.time_signature.quarter_notes_per_bar())
        .round()
        .max(1.0) as u64
    }

    pub fn bars_to_samples(&self, bars: u16) -> u64 {
        u64::from(bars).saturating_mul(self.samples_per_bar())
    }

    pub fn ms_to_samples(&self, ms: f64) -> u64 {
        if !ms.is_finite() || ms <= 0.0 {
            0
        } else {
            ((ms / 1000.0) * f64::from(self.sample_rate_hz)).round() as u64
        }
    }

    pub fn samples_to_bar_beat_tick(&self, pos: u64) -> BarBeatTick {
        let bar_s = self.samples_per_bar().max(1);
        let beat_s = self.samples_per_beat().round().max(1.0) as u64;
        let rem_bar = pos % bar_s;
        let max_b = u16::from(self.time_signature.numerator.saturating_sub(1));
        let b_idx = ((rem_bar / beat_s) as u16).min(max_b);
        let rem_beat = rem_bar.saturating_sub(u64::from(b_idx) * beat_s);
        let tick = ((rem_beat as f64 / beat_s as f64) * f64::from(self.ppq))
            .floor()
            .min(f64::from(self.ppq.saturating_sub(1))) as u32;
        BarBeatTick {
            bar: ((pos / bar_s) as u32).saturating_add(1),
            beat: b_idx.saturating_add(1),
            tick,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u32,
    pub beat: u16,
    pub tick: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollMeasureSpec {
    pub pre_roll_bars: u16,
    pub post_roll_bars: u16,
    pub count_in_bars: u16,
    pub count_in_metronome_enabled: bool,
    pub pre_roll_metronome_enabled: bool,
}

impl RollMeasureSpec {
    pub fn validate(&self) -> Result<(), E> {
        for (label, val, max) in [
            ("预卷", self.pre_roll_bars, MAX_ROLL_BARS),
            ("后卷", self.post_roll_bars, MAX_ROLL_BARS),
            ("预备拍", self.count_in_bars, MAX_COUNT_IN_BARS),
        ] {
            if val > max {
                return Err(E::InvalidRollBars(label, val, max));
            }
        }
        Ok(())
    }

    pub fn compute_transport_bounds(
        &self,
        punch: &PunchRangeSpec,
        tempo: &TempoMapSpec,
    ) -> TransportBounds {
        let (pre, post) = (
            tempo.bars_to_samples(self.pre_roll_bars),
            tempo.bars_to_samples(self.post_roll_bars),
        );
        let start = punch.punch_in_sample.saturating_sub(pre);
        let raw_end = punch.punch_out_sample.saturating_add(post);
        let end = raw_end.min(punch.project_end_sample);
        TransportBounds {
            transport_start_sample: start,
            punch_in_sample: punch.punch_in_sample,
            punch_out_sample: punch.punch_out_sample,
            transport_end_sample: end,
            effective_pre_roll_samples: punch.punch_in_sample.saturating_sub(start),
            effective_post_roll_samples: end.saturating_sub(punch.punch_out_sample),
            pre_roll_clamped_at_zero: punch.punch_in_sample < pre,
            post_roll_clamped_at_project_end: raw_end > punch.project_end_sample,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportBounds {
    pub transport_start_sample: u64,
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub transport_end_sample: u64,
    pub effective_pre_roll_samples: u64,
    pub effective_post_roll_samples: u64,
    pub pre_roll_clamped_at_zero: bool,
    pub post_roll_clamped_at_project_end: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportPhase {
    Stopped,
    CountIn,
    PreRoll,
    RecordingPunchIn,
    PunchOutPostRoll,
    LoopWrapAround,
    Completed,
}

impl TransportPhase {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::CountIn => "预备拍倒计时",
            Self::PreRoll => "预卷走带",
            Self::RecordingPunchIn => "自动穿插录音中",
            Self::PunchOutPostRoll => "出点后卷走带",
            Self::LoopWrapAround => "循环叠录回绕",
            Self::Completed => "录音已完成",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CountdownReadout {
    pub phase: TransportPhase,
    pub remaining_bars: u16,
    pub remaining_beats: u16,
    pub remaining_samples: u64,
    pub metronome_active: bool,
    pub progress_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchRangeSpec {
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub min_punch_samples: u64,
    pub project_end_sample: u64,
}

impl PunchRangeSpec {
    pub fn validate(&self) -> Result<(), E> {
        let (a, b) = (self.punch_in_sample, self.punch_out_sample);
        if a >= b {
            return Err(E::InvalidPunchRange(a, b));
        }
        if b - a < self.min_punch_samples {
            return Err(E::PunchRangeTooShort(b - a, self.min_punch_samples));
        }
        if b > self.project_end_sample {
            return Err(E::PunchRangeExceedsProject(b, self.project_end_sample));
        }
        Ok(())
    }

    pub fn duration_samples(&self) -> u64 {
        self.punch_out_sample.saturating_sub(self.punch_in_sample)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverdubMode {
    TakeLaneStack,
    SoundOnSoundMerge,
    ReplaceLatestTake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopCycleSpec {
    pub enabled: bool,
    pub loop_start_sample: u64,
    pub loop_end_sample: u64,
    pub max_passes: u32,
    pub overdub_mode: OverdubMode,
}

impl LoopCycleSpec {
    pub fn validate(&self, p: &PunchRangeSpec) -> Result<(), E> {
        if !self.enabled {
            return Ok(());
        }
        let (s, e) = (self.loop_start_sample, self.loop_end_sample);
        if s >= e {
            return Err(E::InvalidLoopRange(s, e));
        }
        if self.max_passes == 0 {
            return Err(E::InvalidLoopMaxPasses(0));
        }
        if p.punch_in_sample < s || p.punch_out_sample > e {
            return Err(E::PunchOutsideLoopRange(
                p.punch_in_sample,
                p.punch_out_sample,
                s,
                e,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMonitorMode {
    Off,
    AlwaysInput,
    AutoTapeStyle,
    RecordOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackArmState {
    pub track_id: u32,
    pub armed: bool,
    pub locked: bool,
    pub frozen: bool,
    pub muted: bool,
    pub input_channel_count: u16,
    pub monitor_mode: InputMonitorMode,
}

impl TrackArmState {
    pub fn validate(&self) -> Result<(), E> {
        if self.input_channel_count == 0 || self.input_channel_count > MAX_CHANNELS {
            return Err(E::InvalidChannelCount(self.input_channel_count));
        }
        if self.armed && (self.locked || self.frozen) {
            return Err(E::TrackLockedOrFrozen(self.track_id));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub valid: bool,
    pub transport_bounds: TransportBounds,
    pub warnings: Vec<String>,
    pub armed_track_ids: BTreeSet<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreRecordConfig {
    pub enabled: bool,
    pub capacity_samples: usize,
    pub channels: u16,
    pub lookback_samples: usize,
    pub latency_offset_samples: usize,
}

impl PreRecordConfig {
    pub fn validate(&self) -> Result<(), E> {
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(E::InvalidChannelCount(self.channels));
        }
        if self.enabled && self.capacity_samples == 0 {
            return Err(E::InvalidPreRecordCapacity(0));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreRecordCaptureSlice {
    pub capture_start_sample: u64,
    pub punch_in_sample: u64,
    pub captured_frames: usize,
    pub samples: Vec<f32>,
    pub partial_capture: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreRecordTelemetry {
    pub capacity_frames: usize,
    pub buffered_frames: usize,
    pub total_frames_written: u64,
    pub overwritten_frames: u64,
    pub underrun_events: u64,
    pub fill_ratio: f64,
}

#[derive(Debug, Clone)]
pub struct PreRecordRingBuffer {
    config: PreRecordConfig,
    storage: Vec<f32>,
    write_cursor: usize,
    buffered_frames: usize,
    total_written: u64,
    overwritten_frames: u64,
    underrun_events: u64,
}

impl PreRecordRingBuffer {
    pub fn new(config: PreRecordConfig) -> Result<Self, E> {
        config.validate()?;
        let cap = if config.enabled {
            config.capacity_samples
        } else {
            0
        };
        Ok(Self {
            config,
            storage: vec![0.0; cap.saturating_mul(usize::from(config.channels))],
            write_cursor: 0,
            buffered_frames: 0,
            total_written: 0,
            overwritten_frames: 0,
            underrun_events: 0,
        })
    }

    pub fn reset(&mut self) {
        self.storage.fill(0.0);
        (self.write_cursor, self.buffered_frames) = (0, 0);
        (
            self.total_written,
            self.overwritten_frames,
            self.underrun_events,
        ) = (0, 0, 0);
    }

    pub fn push_interleaved(&mut self, _timeline_start: u64, samples: &[f32]) -> Result<usize, E> {
        let (ch, cap) = (
            usize::from(self.config.channels),
            self.config.capacity_samples,
        );
        if !samples.len().is_multiple_of(ch) {
            return Err(E::BufferSampleMismatch(
                (samples.len() / ch + 1) * ch,
                samples.len(),
            ));
        }
        let frames = samples.len() / ch;
        if !self.config.enabled || cap == 0 || frames == 0 {
            return Ok(0);
        }
        for i in 0..frames {
            let (s, d) = (i * ch, self.write_cursor * ch);
            self.storage[d..d + ch].copy_from_slice(&samples[s..s + ch]);
            self.write_cursor = (self.write_cursor + 1) % cap;
            if self.buffered_frames < cap {
                self.buffered_frames += 1;
            } else {
                self.overwritten_frames += 1;
            }
            self.total_written += 1;
        }
        Ok(frames)
    }

    pub fn available_frames(&self) -> usize {
        self.buffered_frames
    }

    pub fn extract_preroll_capture(&mut self, punch_in: u64, req: usize) -> PreRecordCaptureSlice {
        let (ch, cap) = (
            usize::from(self.config.channels),
            self.config.capacity_samples,
        );
        let (captured, partial, samples) = if !self.config.enabled || cap == 0 || req == 0 {
            (0, req > 0, Vec::new())
        } else {
            let skip = self.config.latency_offset_samples.min(self.buffered_frames);
            let got = req.min(self.buffered_frames.saturating_sub(skip));
            self.underrun_events = self.underrun_events.saturating_add(u64::from(got < req));
            let start = (self.write_cursor + cap - (skip % cap) + cap - (got % cap)) % cap;
            let mut out = Vec::with_capacity(got.saturating_mul(ch));
            for i in 0..got {
                let b = ((start + i) % cap) * ch;
                out.extend_from_slice(&self.storage[b..b + ch]);
            }
            (got, got < req, out)
        };
        PreRecordCaptureSlice {
            capture_start_sample: punch_in.saturating_sub(captured as u64),
            punch_in_sample: punch_in,
            captured_frames: captured,
            samples,
            partial_capture: partial,
        }
    }

    pub fn telemetry(&self) -> PreRecordTelemetry {
        let cap = self.config.capacity_samples;
        PreRecordTelemetry {
            capacity_frames: cap,
            buffered_frames: self.buffered_frames,
            total_frames_written: self.total_written,
            overwritten_frames: self.overwritten_frames,
            underrun_events: self.underrun_events,
            fill_ratio: if cap == 0 {
                0.0
            } else {
                self.buffered_frames as f64 / cap as f64
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorSource {
    Silence,
    PlaybackTape,
    LiveInput,
    BlendedCrossfade,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorSwitchState {
    pub current_source: MonitorSource,
    pub transition_remaining_samples: u64,
    pub switch_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorTransitionPlan {
    pub track_id: u32,
    pub previous_source: MonitorSource,
    pub target_source: MonitorSource,
    pub declick_ramp_samples: u64,
    pub live_input_active: bool,
    pub playback_audible: bool,
}

#[derive(Debug, Clone)]
pub struct AutoInputMonitorController {
    declick_ramp_samples: u64,
    states: BTreeMap<u32, MonitorSwitchState>,
}

impl AutoInputMonitorController {
    pub fn new(declick_ramp_samples: u64) -> Self {
        Self {
            declick_ramp_samples,
            states: BTreeMap::new(),
        }
    }

    pub fn register_track(&mut self, t: &TrackArmState) {
        let current_source = if t.muted {
            S::Silence
        } else if t.monitor_mode == M::AlwaysInput {
            S::LiveInput
        } else {
            S::PlaybackTape
        };
        self.states.insert(
            t.track_id,
            MonitorSwitchState {
                current_source,
                transition_remaining_samples: 0,
                switch_count: 0,
            },
        );
    }

    pub fn resolve_target_source(
        t: &TrackArmState,
        phase: TransportPhase,
        in_punch: bool,
    ) -> MonitorSource {
        if t.muted {
            return S::Silence;
        }
        match t.monitor_mode {
            M::Off => S::PlaybackTape,
            M::AlwaysInput => S::LiveInput,
            M::RecordOnly => {
                if t.armed && phase == P::RecordingPunchIn && in_punch {
                    S::LiveInput
                } else {
                    S::PlaybackTape
                }
            }
            M::AutoTapeStyle if !t.armed => S::PlaybackTape,
            M::AutoTapeStyle => match phase {
                P::Stopped | P::CountIn => S::LiveInput,
                P::RecordingPunchIn if in_punch => S::LiveInput,
                P::LoopWrapAround => S::BlendedCrossfade,
                _ => S::PlaybackTape,
            },
        }
    }

    pub fn evaluate_track(
        &mut self,
        t: &TrackArmState,
        phase: P,
        in_punch: bool,
    ) -> MonitorTransitionPlan {
        if !self.states.contains_key(&t.track_id) {
            self.register_track(t);
        }
        let target = Self::resolve_target_source(t, phase, in_punch);
        let (prev, ramp) = match self.states.get_mut(&t.track_id) {
            Some(st) if st.current_source != target => {
                let p = st.current_source;
                st.current_source = target;
                st.transition_remaining_samples = self.declick_ramp_samples;
                st.switch_count = st.switch_count.saturating_add(1);
                (p, self.declick_ramp_samples)
            }
            Some(st) => (st.current_source, 0),
            None => (target, 0),
        };
        MonitorTransitionPlan {
            track_id: t.track_id,
            previous_source: prev,
            target_source: target,
            declick_ramp_samples: ramp,
            live_input_active: matches!(target, S::LiveInput | S::BlendedCrossfade),
            playback_audible: matches!(target, S::PlaybackTape | S::BlendedCrossfade),
        }
    }

    pub fn advance_ramps(&mut self, samples: u64) {
        for st in self.states.values_mut() {
            st.transition_remaining_samples =
                st.transition_remaining_samples.saturating_sub(samples);
        }
    }

    pub fn state(&self, track_id: u32) -> Option<&MonitorSwitchState> {
        self.states.get(&track_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPowerSineCosine,
    SmoothSCurve,
    ExponentialLog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeAlignment {
    PreBoundary,
    CenteredOnBoundary,
    PostBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchCrossfadeSpec {
    pub punch_in_fade_samples: u64,
    pub punch_out_fade_samples: u64,
    pub loop_seam_fade_samples: u64,
    pub curve: CrossfadeCurve,
    pub in_alignment: CrossfadeAlignment,
    pub out_alignment: CrossfadeAlignment,
    pub clamp_to_half_punch: bool,
}

impl PunchCrossfadeSpec {
    pub fn validate(&self, punch_len: u64) -> Result<(), E> {
        let (a, b) = (self.punch_in_fade_samples, self.punch_out_fade_samples);
        if !self.clamp_to_half_punch && a.saturating_add(b) > punch_len {
            return Err(E::InvalidCrossfadeWindow(a, b, punch_len));
        }
        Ok(())
    }

    fn place(b: u64, req: u64, al: A, lo: u64, hi: u64, curve: C, pre_c: bool) -> CrossfadeWindow {
        let len = req.min(hi.saturating_sub(lo));
        let (rs, re) = match al {
            A::PreBoundary => (b.saturating_sub(len), b),
            A::CenteredOnBoundary => {
                let s = b.saturating_sub(len / 2);
                (s, s.saturating_add(len))
            }
            A::PostBoundary => (b, b.saturating_add(len)),
        };
        let (start, hit) = if rs < lo {
            (lo, true)
        } else if re > hi {
            (hi.saturating_sub(len), true)
        } else {
            (rs, false)
        };
        let end = start.saturating_add(len).min(hi);
        CrossfadeWindow {
            start_sample: start,
            end_sample: end,
            length_samples: end.saturating_sub(start),
            curve,
            clamped: pre_c || len < req || hit,
        }
    }

    pub fn compute_render_plan(
        &self,
        p: &PunchRangeSpec,
        lc: &LoopCycleSpec,
    ) -> Result<CrossfadeRenderPlan, E> {
        let plen = p.duration_samples();
        self.validate(plen)?;
        let half = plen / 2;
        let cap = |v: u64| {
            if self.clamp_to_half_punch && v > half {
                (half, true)
            } else {
                (v, false)
            }
        };
        let ((il, ic), (ol, oc)) = (
            cap(self.punch_in_fade_samples),
            cap(self.punch_out_fade_samples),
        );
        let in_w = Self::place(
            p.punch_in_sample,
            il,
            self.in_alignment,
            0,
            p.punch_out_sample,
            self.curve,
            ic,
        );
        let out_w = Self::place(
            p.punch_out_sample,
            ol,
            self.out_alignment,
            in_w.end_sample,
            p.project_end_sample,
            self.curve,
            oc,
        );
        let seam_w = (lc.enabled && self.loop_seam_fade_samples > 0).then(|| {
            let s = self
                .loop_seam_fade_samples
                .min(lc.loop_end_sample.saturating_sub(lc.loop_start_sample) / 4);
            Self::place(
                lc.loop_end_sample,
                s,
                A::PreBoundary,
                lc.loop_start_sample,
                lc.loop_end_sample,
                self.curve,
                s < self.loop_seam_fade_samples,
            )
        });
        let core = out_w
            .start_sample
            .min(p.punch_out_sample)
            .saturating_sub(in_w.end_sample.max(p.punch_in_sample));
        Ok(CrossfadeRenderPlan {
            punch_in_window: in_w,
            punch_out_window: out_w,
            loop_seam_window: seam_w,
            effective_core_recording_samples: core,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub outgoing_gain: f64,
    pub incoming_gain: f64,
    pub power_sum: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeWindow {
    pub start_sample: u64,
    pub end_sample: u64,
    pub length_samples: u64,
    pub curve: CrossfadeCurve,
    pub clamped: bool,
}

impl CrossfadeWindow {
    pub fn gain_at_offset(&self, offset: u64) -> CrossfadeGainPair {
        if self.length_samples == 0 {
            return CrossfadeGainPair {
                outgoing_gain: 0.0,
                incoming_gain: 1.0,
                power_sum: 1.0,
            };
        }
        let t = (offset.min(self.length_samples) as f64) / (self.length_samples as f64);
        let (og, ig) = match self.curve {
            C::Linear => (1.0 - t, t),
            C::EqualPowerSineCosine => ((t * FRAC_PI_2).cos(), (t * FRAC_PI_2).sin()),
            C::SmoothSCurve => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s, s)
            }
            C::ExponentialLog => {
                let (inc, out) = (t * t, (1.0 - t) * (1.0 - t));
                let n = (inc * inc + out * out).sqrt().max(1e-9);
                (out / n, inc / n)
            }
        };
        CrossfadeGainPair {
            outgoing_gain: og,
            incoming_gain: ig,
            power_sum: og * og + ig * ig,
        }
    }

    pub fn gain_at_timeline_sample(&self, pos: u64) -> Option<CrossfadeGainPair> {
        (pos >= self.start_sample && pos <= self.end_sample)
            .then(|| self.gain_at_offset(pos - self.start_sample))
    }

    pub fn blend_buffers(&self, out_buf: &[f32], in_buf: &[f32]) -> Result<Vec<f32>, E> {
        if out_buf.len() != in_buf.len() {
            return Err(E::BufferSampleMismatch(out_buf.len(), in_buf.len()));
        }
        let n = out_buf.len();
        Ok((0..n)
            .map(|i| {
                let off = if n <= 1 {
                    self.length_samples
                } else {
                    (i as u64).saturating_mul(self.length_samples) / (n - 1) as u64
                };
                let g = self.gain_at_offset(off);
                (f64::from(out_buf[i]) * g.outgoing_gain + f64::from(in_buf[i]) * g.incoming_gain)
                    as f32
            })
            .collect())
    }

    pub fn verify_boundary_continuity(&self) -> bool {
        if self.length_samples == 0 {
            return true;
        }
        let (s, e) = (
            self.gain_at_offset(0),
            self.gain_at_offset(self.length_samples),
        );
        (s.outgoing_gain - 1.0).abs() < 1e-6
            && s.incoming_gain.abs() < 1e-6
            && e.outgoing_gain.abs() < 1e-6
            && (e.incoming_gain - 1.0).abs() < 1e-6
    }

    pub fn find_nearest_zero_crossing(samples: &[f32], target: usize, radius: usize) -> usize {
        if samples.len() < 2 || target >= samples.len() {
            return target.min(samples.len().saturating_sub(1));
        }
        let (lo, hi) = (
            target.saturating_sub(radius),
            target.saturating_add(radius).min(samples.len() - 1),
        );
        (lo..hi)
            .filter_map(|i| {
                let (a, b) = (samples[i], samples[i + 1]);
                ((a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0))
                    .then(|| if a.abs() <= b.abs() { i } else { i + 1 })
            })
            .min_by_key(|&c| c.abs_diff(target))
            .map_or(target, |c| c)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeRenderPlan {
    pub punch_in_window: CrossfadeWindow,
    pub punch_out_window: CrossfadeWindow,
    pub loop_seam_window: Option<CrossfadeWindow>,
    pub effective_core_recording_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeRecord {
    pub take_id: u64,
    pub track_id: u32,
    pub lane_index: u32,
    pub loop_pass: u32,
    pub timeline_start_sample: u64,
    pub timeline_end_sample: u64,
    pub pre_record_prefix_frames: usize,
    pub punch_in_fade: CrossfadeWindow,
    pub punch_out_fade: CrossfadeWindow,
    pub active_in_comp: bool,
    pub peak_linear: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PunchSessionConfig {
    pub tempo: TempoMapSpec,
    pub roll: RollMeasureSpec,
    pub punch: PunchRangeSpec,
    pub loop_cycle: LoopCycleSpec,
    pub pre_record: PreRecordConfig,
    pub crossfade: PunchCrossfadeSpec,
    pub monitor_declick_samples: u64,
}

impl PunchSessionConfig {
    pub fn validate(&self) -> Result<(), E> {
        self.tempo.validate()?;
        self.roll.validate()?;
        self.punch.validate()?;
        self.loop_cycle.validate(&self.punch)?;
        self.pre_record.validate()?;
        self.crossfade.validate(self.punch.duration_samples())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PunchSessionEvent {
    PhaseChanged(TransportPhase, TransportPhase, u64),
    PreRecordAttached(u32, usize),
    PunchInTriggered(u64, u32),
    PunchOutTriggered(u64, u32, usize),
    LoopWrapped(u32, u32, u64),
    MonitorSwitched(u32, MonitorSource),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PunchSessionSnapshot {
    pub phase: TransportPhase,
    pub playhead_sample: u64,
    pub current_loop_pass: u32,
    pub countdown: CountdownReadout,
    pub active_recording: bool,
    pub total_takes_committed: usize,
    pub monitor_sources: BTreeMap<u32, MonitorSource>,
}

#[derive(Debug, Clone)]
pub struct AutoPunchSessionEngine {
    config: PunchSessionConfig,
    bounds: TransportBounds,
    crossfade_plan: CrossfadeRenderPlan,
    tracks: BTreeMap<u32, TrackArmState>,
    pre_record_buffers: BTreeMap<u32, PreRecordRingBuffer>,
    monitor_controller: AutoInputMonitorController,
    phase: TransportPhase,
    playhead_sample: u64,
    count_in_remaining: u64,
    current_loop_pass: u32,
    next_take_id: u64,
    active_pass_map: BTreeMap<u32, (u64, usize, f32)>,
    takes: Vec<TakeRecord>,
    events: Vec<PunchSessionEvent>,
}

impl AutoPunchSessionEngine {
    pub fn new(config: PunchSessionConfig, list: Vec<TrackArmState>) -> Result<Self, E> {
        config.validate()?;
        let bounds = config
            .roll
            .compute_transport_bounds(&config.punch, &config.tempo);
        let crossfade_plan = config
            .crossfade
            .compute_render_plan(&config.punch, &config.loop_cycle)?;
        let (mut tracks, mut pre_record_buffers) = (BTreeMap::new(), BTreeMap::new());
        let mut monitor_controller =
            AutoInputMonitorController::new(config.monitor_declick_samples);
        for t in list {
            t.validate()?;
            if tracks.contains_key(&t.track_id) {
                return Err(E::DuplicateTrackId(t.track_id));
            }
            monitor_controller.register_track(&t);
            let cfg = PreRecordConfig {
                channels: t.input_channel_count,
                ..config.pre_record
            };
            pre_record_buffers.insert(t.track_id, PreRecordRingBuffer::new(cfg)?);
            tracks.insert(t.track_id, t);
        }
        if !tracks.values().any(|t| t.armed) {
            return Err(E::NoArmedTrack);
        }
        Ok(Self {
            config,
            bounds,
            crossfade_plan,
            tracks,
            pre_record_buffers,
            monitor_controller,
            phase: P::Stopped,
            playhead_sample: bounds.transport_start_sample,
            count_in_remaining: 0,
            current_loop_pass: 0,
            next_take_id: 1,
            active_pass_map: BTreeMap::new(),
            takes: Vec::new(),
            events: Vec::new(),
        })
    }

    pub fn validate_session(&self) -> Result<ValidationReport, E> {
        self.config.validate()?;
        let (mut warnings, mut armed_track_ids) = (Vec::new(), BTreeSet::new());
        for (&tid, t) in &self.tracks {
            t.validate()?;
            if t.armed {
                armed_track_ids.insert(tid);
                if t.muted {
                    warnings.push(format!("武装音轨 {tid} 处于静音状态"));
                }
            }
        }
        if armed_track_ids.is_empty() {
            return Err(E::NoArmedTrack);
        }
        for (cond, msg) in [
            (
                self.bounds.pre_roll_clamped_at_zero,
                "预卷起点触及零点并已自动裁剪",
            ),
            (
                self.bounds.post_roll_clamped_at_project_end,
                "后卷终点触及工程边界并已自动裁剪",
            ),
            (
                self.crossfade_plan.punch_in_window.clamped
                    || self.crossfade_plan.punch_out_window.clamped,
                "穿插边界交叉淡化窗口已自动收窄",
            ),
        ] {
            if cond {
                warnings.push(String::from(msg));
            }
        }
        Ok(ValidationReport {
            valid: true,
            transport_bounds: self.bounds,
            warnings,
            armed_track_ids,
        })
    }

    fn enter_roll_or_punch(&mut self) {
        if self.playhead_sample < self.config.punch.punch_in_sample {
            self.set_phase(P::PreRoll);
        } else {
            self.set_phase(P::RecordingPunchIn);
            self.begin_punch_in();
        }
    }

    pub fn start(&mut self) -> Result<PunchSessionSnapshot, E> {
        if !matches!(self.phase, P::Stopped | P::Completed) {
            return Err(E::InvalidTransition(
                String::from(self.phase.label_zh()),
                "启动录音",
            ));
        }
        self.playhead_sample = self.bounds.transport_start_sample;
        self.current_loop_pass = 1;
        self.active_pass_map.clear();
        self.count_in_remaining = self
            .config
            .tempo
            .bars_to_samples(self.config.roll.count_in_bars);
        if self.count_in_remaining > 0 {
            self.set_phase(P::CountIn);
        } else {
            self.enter_roll_or_punch();
        }
        self.refresh_monitors();
        Ok(self.snapshot())
    }

    pub fn feed_input_block(&mut self, tid: u32, samples: &[f32]) -> Result<(), E> {
        let armed = self.tracks.get(&tid).ok_or(E::TrackNotFound(tid))?.armed;
        if let Some(ring) = self.pre_record_buffers.get_mut(&tid) {
            let _ = ring.push_interleaved(self.playhead_sample, samples)?;
        }
        if armed && self.phase == P::RecordingPunchIn {
            let peak = samples.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
            if let Some(e) = self.active_pass_map.get_mut(&tid) {
                e.2 = e.2.max(peak);
            }
        }
        Ok(())
    }

    fn step_to(&mut self, target: u64, rem: &mut u64) -> bool {
        let s = (*rem).min(target.saturating_sub(self.playhead_sample));
        self.playhead_sample = self.playhead_sample.saturating_add(s);
        self.monitor_controller.advance_ramps(s);
        *rem = rem.saturating_sub(s);
        self.playhead_sample >= target
    }

    pub fn advance_block(&mut self, block: u64) -> Result<PunchSessionSnapshot, E> {
        if matches!(self.phase, P::Stopped | P::Completed) {
            return Err(E::InvalidTransition(
                String::from(self.phase.label_zh()),
                "推进时钟",
            ));
        }
        let mut rem = block;
        let (p, lc) = (self.config.punch, self.config.loop_cycle);
        while rem > 0 && !matches!(self.phase, P::Stopped | P::Completed) {
            let ph = self.phase;
            match ph {
                P::CountIn => {
                    let s = rem.min(self.count_in_remaining);
                    self.count_in_remaining = self.count_in_remaining.saturating_sub(s);
                    self.monitor_controller.advance_ramps(s);
                    rem = rem.saturating_sub(s);
                    if self.count_in_remaining == 0 {
                        self.enter_roll_or_punch();
                        self.refresh_monitors();
                    }
                }
                P::PreRoll if self.step_to(p.punch_in_sample, &mut rem) => {
                    self.set_phase(P::RecordingPunchIn);
                    self.begin_punch_in();
                    self.refresh_monitors();
                }
                P::RecordingPunchIn if self.step_to(p.punch_out_sample, &mut rem) => {
                    self.commit_punch_out();
                    if lc.enabled && self.current_loop_pass < lc.max_passes {
                        self.set_phase(P::LoopWrapAround);
                    } else if self.playhead_sample < self.bounds.transport_end_sample {
                        self.set_phase(P::PunchOutPostRoll);
                    } else {
                        self.set_phase(P::Completed);
                    }
                    self.refresh_monitors();
                }
                P::LoopWrapAround if self.step_to(lc.loop_end_sample, &mut rem) => {
                    let prev = self.current_loop_pass;
                    self.current_loop_pass = prev.saturating_add(1);
                    self.playhead_sample = lc.loop_start_sample;
                    self.events.push(Ev::LoopWrapped(
                        prev,
                        self.current_loop_pass,
                        lc.loop_start_sample,
                    ));
                    self.enter_roll_or_punch();
                    self.refresh_monitors();
                }
                P::PunchOutPostRoll if self.step_to(self.bounds.transport_end_sample, &mut rem) => {
                    self.set_phase(P::Completed);
                    self.refresh_monitors();
                }
                _ => break,
            }
        }
        Ok(self.snapshot())
    }

    pub fn stop(&mut self) -> Result<PunchSessionSnapshot, E> {
        if self.phase == P::Stopped {
            return Err(E::InvalidTransition(
                String::from(self.phase.label_zh()),
                "停止录音",
            ));
        }
        if self.phase == P::RecordingPunchIn && !self.active_pass_map.is_empty() {
            self.commit_punch_out();
        }
        self.set_phase(P::Stopped);
        self.refresh_monitors();
        Ok(self.snapshot())
    }

    pub fn select_active_take(&mut self, tid: u32, take_id: u64) -> Result<(), E> {
        if !self.tracks.contains_key(&tid) {
            return Err(E::TrackNotFound(tid));
        }
        if !self
            .takes
            .iter()
            .any(|t| t.track_id == tid && t.take_id == take_id)
        {
            return Err(E::TakeNotFound(tid, take_id));
        }
        self.takes
            .iter_mut()
            .filter(|t| t.track_id == tid)
            .for_each(|t| t.active_in_comp = t.take_id == take_id);
        Ok(())
    }

    pub fn rollback_last_pass(&mut self) -> Result<usize, E> {
        let last = self
            .takes
            .iter()
            .map(|t| t.loop_pass)
            .max()
            .ok_or(E::EmptyTakeHistory)?;
        let before = self.takes.len();
        self.takes.retain(|t| t.loop_pass != last);
        let latest: BTreeMap<u32, u64> =
            self.takes.iter().map(|t| (t.track_id, t.take_id)).collect();
        self.takes
            .iter_mut()
            .for_each(|t| t.active_in_comp = latest.get(&t.track_id) == Some(&t.take_id));
        Ok(before.saturating_sub(self.takes.len()))
    }

    pub fn active_comp_takes(&self, tid: u32) -> Vec<&TakeRecord> {
        self.takes
            .iter()
            .filter(|t| t.track_id == tid && t.active_in_comp)
            .collect()
    }

    pub fn countdown_readout(&self) -> CountdownReadout {
        let bar_s = self.config.tempo.samples_per_bar().max(1);
        let beat_s = self.config.tempo.samples_per_beat().round().max(1.0) as u64;
        let (p, lc, b, r, pos) = (
            &self.config.punch,
            &self.config.loop_cycle,
            &self.bounds,
            &self.config.roll,
            self.playhead_sample,
        );
        let (rem, tot, metro) = match self.phase {
            P::CountIn => (
                self.count_in_remaining,
                self.config.tempo.bars_to_samples(r.count_in_bars),
                r.count_in_metronome_enabled,
            ),
            P::PreRoll => (
                p.punch_in_sample.saturating_sub(pos),
                b.effective_pre_roll_samples,
                r.pre_roll_metronome_enabled,
            ),
            P::RecordingPunchIn => (
                p.punch_out_sample.saturating_sub(pos),
                p.duration_samples(),
                false,
            ),
            P::PunchOutPostRoll => (
                b.transport_end_sample.saturating_sub(pos),
                b.effective_post_roll_samples,
                false,
            ),
            P::LoopWrapAround => (
                lc.loop_end_sample.saturating_sub(pos),
                lc.loop_end_sample.saturating_sub(p.punch_out_sample),
                false,
            ),
            P::Stopped | P::Completed => (0, 0, false),
        };
        let ratio = if tot == 0 {
            1.0
        } else {
            1.0 - (rem as f64 / tot as f64).clamp(0.0, 1.0)
        };
        CountdownReadout {
            phase: self.phase,
            remaining_bars: (rem / bar_s) as u16,
            remaining_beats: ((rem % bar_s) / beat_s) as u16,
            remaining_samples: rem,
            metronome_active: metro,
            progress_ratio: ratio,
        }
    }

    pub fn snapshot(&self) -> PunchSessionSnapshot {
        let srcs = self
            .monitor_controller
            .states
            .iter()
            .map(|(&id, s)| (id, s.current_source))
            .collect();
        PunchSessionSnapshot {
            phase: self.phase,
            playhead_sample: self.playhead_sample,
            current_loop_pass: self.current_loop_pass,
            countdown: self.countdown_readout(),
            active_recording: self.phase == P::RecordingPunchIn,
            total_takes_committed: self.takes.len(),
            monitor_sources: srcs,
        }
    }

    pub fn takes(&self) -> &[TakeRecord] {
        &self.takes
    }
    pub fn events(&self) -> &[PunchSessionEvent] {
        &self.events
    }
    pub fn crossfade_plan(&self) -> &CrossfadeRenderPlan {
        &self.crossfade_plan
    }
    pub fn transport_bounds(&self) -> &TransportBounds {
        &self.bounds
    }
    pub fn pre_record_telemetry(&self, tid: u32) -> Option<PreRecordTelemetry> {
        self.pre_record_buffers
            .get(&tid)
            .map(PreRecordRingBuffer::telemetry)
    }
    pub fn monitor_controller(&self) -> &AutoInputMonitorController {
        &self.monitor_controller
    }

    fn set_phase(&mut self, next: TransportPhase) {
        if self.phase != next {
            let prev = self.phase;
            self.phase = next;
            self.events
                .push(Ev::PhaseChanged(prev, next, self.playhead_sample));
        }
    }

    fn begin_punch_in(&mut self) {
        self.active_pass_map.clear();
        let (pos, pass, lb) = (
            self.playhead_sample,
            self.current_loop_pass,
            self.config.pre_record.lookback_samples,
        );
        self.events.push(Ev::PunchInTriggered(pos, pass));
        let ids: Vec<u32> = self
            .tracks
            .values()
            .filter(|t| t.armed)
            .map(|t| t.track_id)
            .collect();
        for tid in ids {
            let cap = self.pre_record_buffers.get_mut(&tid).map_or(0, |ring| {
                let s = ring.extract_preroll_capture(pos, lb);
                if s.captured_frames > 0 {
                    self.events
                        .push(Ev::PreRecordAttached(tid, s.captured_frames));
                }
                s.captured_frames
            });
            self.active_pass_map.insert(tid, (pos, cap, 0.0));
        }
    }

    fn commit_punch_out(&mut self) {
        let entries: Vec<(u32, (u64, usize, f32))> =
            self.active_pass_map.iter().map(|(&k, &v)| (k, v)).collect();
        self.active_pass_map.clear();
        let mode = self.config.loop_cycle.overdub_mode;
        for (tid, (start, pre_f, peak)) in &entries {
            match mode {
                O::ReplaceLatestTake => self.takes.retain(|t| t.track_id != *tid),
                O::TakeLaneStack => self
                    .takes
                    .iter_mut()
                    .filter(|t| t.track_id == *tid)
                    .for_each(|t| t.active_in_comp = false),
                O::SoundOnSoundMerge => {}
            }
            let lane = if mode == O::TakeLaneStack {
                self.takes.iter().filter(|t| t.track_id == *tid).count() as u32
            } else {
                0
            };
            let take_id = self.next_take_id;
            self.next_take_id = take_id.saturating_add(1);
            self.takes.push(TakeRecord {
                take_id,
                track_id: *tid,
                lane_index: lane,
                loop_pass: self.current_loop_pass,
                timeline_start_sample: *start,
                timeline_end_sample: self.playhead_sample,
                pre_record_prefix_frames: *pre_f,
                punch_in_fade: self.crossfade_plan.punch_in_window,
                punch_out_fade: self.crossfade_plan.punch_out_window,
                active_in_comp: true,
                peak_linear: *peak,
            });
        }
        self.events.push(Ev::PunchOutTriggered(
            self.playhead_sample,
            self.current_loop_pass,
            entries.len(),
        ));
    }

    fn refresh_monitors(&mut self) {
        let within = (self.playhead_sample >= self.config.punch.punch_in_sample
            && self.playhead_sample < self.config.punch.punch_out_sample)
            || self.phase == P::RecordingPunchIn;
        for t in self.tracks.values() {
            let p = self
                .monitor_controller
                .evaluate_track(t, self.phase, within);
            if p.previous_source != p.target_source {
                self.events
                    .push(Ev::MonitorSwitched(p.track_id, p.target_source));
            }
        }
    }
}

#[cfg(test)]
mod tests;
