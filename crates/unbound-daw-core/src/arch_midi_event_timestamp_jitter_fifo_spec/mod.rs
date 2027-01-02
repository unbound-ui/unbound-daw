use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const NANOS_PER_SECOND_F64: f64 = 1_000_000_000.0;
const PPM_SCALE_F64: f64 = 1_000_000.0;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA_BYTE: u8 = 127;
const MAX_PITCH_BEND_14BIT: u16 = 16_383;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_ALL_NOTES_OFF: u8 = 123;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ErrorCode {
    InvalidSampleRate,
    InvalidBlockSize,
    InvalidRegressionWindow,
    InvalidDriftBound,
    InvalidSmoothingAlpha,
    InvalidJitterGuard,
    InvalidOutlierThreshold,
    InvalidFifoCapacity,
    InvalidWatermarkRatio,
    InvalidClampHorizon,
    InvalidMidiChannel,
    InvalidMidiDataByte,
    InvalidPitchBendValue,
    NonMonotonicAudioBlock,
    BlockSizeMismatch,
    InsufficientClockAnchors,
    SingularClockRegression,
    FifoOverflowRejected,
    InvalidTimestampInput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiJitterSpecError {
    code: ErrorCode,
    message: String,
}

impl MidiJitterSpecError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
    pub fn code(&self) -> ErrorCode {
        self.code
    }
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for MidiJitterSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for MidiJitterSpecError {}

fn ensure(cond: bool, code: ErrorCode, msg: &str) -> Result<(), MidiJitterSpecError> {
    if cond {
        Ok(())
    } else {
        Err(MidiJitterSpecError::new(code, msg))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockDomainConfig {
    pub sample_rate_hz: u32,
    pub block_size_frames: u32,
    pub regression_window_len: usize,
    pub max_drift_ppm: f64,
    pub nominal_jitter_guard_ns: i64,
    pub outlier_residual_ns: i64,
    pub smoothing_alpha: f64,
    pub max_forward_jump_ns: u64,
}

impl Default for ClockDomainConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            block_size_frames: 256,
            regression_window_len: 32,
            max_drift_ppm: 500.0,
            nominal_jitter_guard_ns: 2_000_000,
            outlier_residual_ns: 5_000_000,
            smoothing_alpha: 0.25,
            max_forward_jump_ns: 2_000_000_000,
        }
    }
}

impl ClockDomainConfig {
    pub fn validate(&self) -> Result<(), MidiJitterSpecError> {
        let checks = [
            (
                (8_000..=768_000).contains(&self.sample_rate_hz),
                ErrorCode::InvalidSampleRate,
                "采样率超出允许范围",
            ),
            (
                (16..=16_384).contains(&self.block_size_frames),
                ErrorCode::InvalidBlockSize,
                "音频块长度无效",
            ),
            (
                (4..=512).contains(&self.regression_window_len),
                ErrorCode::InvalidRegressionWindow,
                "线性回归窗口长度无效",
            ),
            (
                self.max_drift_ppm.is_finite()
                    && self.max_drift_ppm > 0.0
                    && self.max_drift_ppm <= 50_000.0,
                ErrorCode::InvalidDriftBound,
                "时钟漂移上限无效",
            ),
            (
                (0..=100_000_000).contains(&self.nominal_jitter_guard_ns),
                ErrorCode::InvalidJitterGuard,
                "去抖动保护偏移无效",
            ),
            (
                (1..=1_000_000_000).contains(&self.outlier_residual_ns),
                ErrorCode::InvalidOutlierThreshold,
                "离群残差阈值无效",
            ),
            (
                self.smoothing_alpha.is_finite()
                    && self.smoothing_alpha > 0.0
                    && self.smoothing_alpha <= 1.0,
                ErrorCode::InvalidSmoothingAlpha,
                "平滑系数无效",
            ),
            (
                self.max_forward_jump_ns > 0,
                ErrorCode::InvalidTimestampInput,
                "前向跳变上限必须大于 0",
            ),
        ];
        for (ok, code, msg) in checks {
            ensure(ok, code, msg)?;
        }
        Ok(())
    }

    pub fn nominal_samples_per_ns(&self) -> f64 {
        f64::from(self.sample_rate_hz) / NANOS_PER_SECOND_F64
    }

    pub fn block_duration_ns(&self) -> i64 {
        let secs = f64::from(self.block_size_frames) / f64::from(self.sample_rate_hz);
        (secs * NANOS_PER_SECOND_F64).round() as i64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LateEventStrategy {
    ClampToBlockStart,
    DropIfBeyondThreshold,
    StretchIntoEarlyWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EarlyEventStrategy {
    DeferToFutureBlock,
    ClampToBlockEnd,
    DropIfBeyondHorizon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClampPolicy {
    pub late_strategy: LateEventStrategy,
    pub max_late_frames: u64,
    pub early_strategy: EarlyEventStrategy,
    pub max_early_horizon_frames: u64,
    pub stretch_window_frames: u32,
    pub preserve_monotonic_hw_order: bool,
}

impl Default for ClampPolicy {
    fn default() -> Self {
        Self {
            late_strategy: LateEventStrategy::ClampToBlockStart,
            max_late_frames: 4_096,
            early_strategy: EarlyEventStrategy::DeferToFutureBlock,
            max_early_horizon_frames: 48_000,
            stretch_window_frames: 16,
            preserve_monotonic_hw_order: true,
        }
    }
}

impl ClampPolicy {
    pub fn validate(&self, block_size_frames: u32) -> Result<(), MidiJitterSpecError> {
        ensure(
            self.max_late_frames > 0,
            ErrorCode::InvalidClampHorizon,
            "迟到最大容忍帧数必须大于 0",
        )?;
        ensure(
            self.max_early_horizon_frames >= u64::from(block_size_frames),
            ErrorCode::InvalidClampHorizon,
            "提前地平线不得小于单块长度",
        )?;
        if self.late_strategy == LateEventStrategy::StretchIntoEarlyWindow {
            ensure(
                (1..=block_size_frames).contains(&self.stretch_window_frames),
                ErrorCode::InvalidClampHorizon,
                "迟到展平窗口帧数无效",
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverflowDropStrategy {
    RejectIncomingLowerPriority,
    EvictOldestLowestPriority,
    CoalesceContinuousControllers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FifoOverflowPolicy {
    pub capacity: usize,
    pub high_watermark_ratio_pct: u8,
    pub drop_strategy: OverflowDropStrategy,
    pub coalesce_cc_and_pitch_bend: bool,
}

impl Default for FifoOverflowPolicy {
    fn default() -> Self {
        Self {
            capacity: 512,
            high_watermark_ratio_pct: 80,
            drop_strategy: OverflowDropStrategy::CoalesceContinuousControllers,
            coalesce_cc_and_pitch_bend: true,
        }
    }
}

impl FifoOverflowPolicy {
    pub fn validate(&self) -> Result<(), MidiJitterSpecError> {
        ensure(
            (4..=65_536).contains(&self.capacity),
            ErrorCode::InvalidFifoCapacity,
            "环形队列容量无效",
        )?;
        ensure(
            (50..=99).contains(&self.high_watermark_ratio_pct),
            ErrorCode::InvalidWatermarkRatio,
            "高水位告警比例无效",
        )
    }

    pub fn high_watermark_count(&self) -> usize {
        self.capacity
            .saturating_mul(usize::from(self.high_watermark_ratio_pct))
            .div_ceil(100)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MidiPipelineSpecConfig {
    pub clock: ClockDomainConfig,
    pub clamp: ClampPolicy,
    pub fifo: FifoOverflowPolicy,
}

impl MidiPipelineSpecConfig {
    pub fn validate(&self) -> Result<(), MidiJitterSpecError> {
        self.clock.validate()?;
        self.clamp.validate(self.clock.block_size_frames)?;
        self.fifo.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DispatchPriorityTier {
    SystemRealtime = 0,
    BankSelectMsb = 1,
    BankSelectLsb = 2,
    ProgramChange = 3,
    ControlChange = 4,
    PitchBend = 5,
    ChannelExpression = 6,
    NoteOn = 7,
    NoteOff = 8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DropCriticality {
    ContinuousExpression = 1,
    NotePerformance = 2,
    StructuralProgram = 3,
    CriticalState = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiMessageKind {
    SystemReset,
    RealtimeClock,
    BankSelectMsb { value: u8 },
    BankSelectLsb { value: u8 },
    ProgramChange { program: u8 },
    ControlChange { controller: u8, value: u8 },
    PitchBend { value_14bit: u16 },
    ChannelPressure { pressure: u8 },
    PolyAftertouch { note: u8, pressure: u8 },
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8, velocity: u8 },
}

fn check_data7(v: u8) -> Result<(), MidiJitterSpecError> {
    ensure(
        v <= MAX_MIDI_DATA_BYTE,
        ErrorCode::InvalidMidiDataByte,
        "MIDI 数据字节超出 7 位范围",
    )
}

fn is_critical_cc(cc: u8) -> bool {
    matches!(
        cc,
        CC_SUSTAIN_PEDAL | CC_ALL_SOUND_OFF | CC_RESET_ALL_CONTROLLERS | CC_ALL_NOTES_OFF
    )
}

impl MidiMessageKind {
    pub fn validate(&self) -> Result<(), MidiJitterSpecError> {
        match *self {
            Self::SystemReset | Self::RealtimeClock => Ok(()),
            Self::BankSelectMsb { value: v }
            | Self::BankSelectLsb { value: v }
            | Self::ProgramChange { program: v }
            | Self::ChannelPressure { pressure: v } => check_data7(v),
            Self::ControlChange {
                controller: a,
                value: b,
            }
            | Self::PolyAftertouch {
                note: a,
                pressure: b,
            }
            | Self::NoteOn {
                note: a,
                velocity: b,
            }
            | Self::NoteOff {
                note: a,
                velocity: b,
            } => {
                check_data7(a)?;
                check_data7(b)
            }
            Self::PitchBend { value_14bit } => ensure(
                value_14bit <= MAX_PITCH_BEND_14BIT,
                ErrorCode::InvalidPitchBendValue,
                "弯音轮数值超出 14 位范围",
            ),
        }
    }

    pub fn canonicalize(self) -> Self {
        match self {
            Self::ControlChange {
                controller: CC_BANK_SELECT_MSB,
                value,
            } => Self::BankSelectMsb { value },
            Self::ControlChange {
                controller: CC_BANK_SELECT_LSB,
                value,
            } => Self::BankSelectLsb { value },
            Self::NoteOn { note, velocity: 0 } => Self::NoteOff { note, velocity: 0 },
            other => other,
        }
    }

    pub fn dispatch_priority(self) -> DispatchPriorityTier {
        match self.canonicalize() {
            Self::SystemReset | Self::RealtimeClock => DispatchPriorityTier::SystemRealtime,
            Self::BankSelectMsb { .. } => DispatchPriorityTier::BankSelectMsb,
            Self::BankSelectLsb { .. } => DispatchPriorityTier::BankSelectLsb,
            Self::ProgramChange { .. } => DispatchPriorityTier::ProgramChange,
            Self::ControlChange { .. } => DispatchPriorityTier::ControlChange,
            Self::PitchBend { .. } => DispatchPriorityTier::PitchBend,
            Self::ChannelPressure { .. } | Self::PolyAftertouch { .. } => {
                DispatchPriorityTier::ChannelExpression
            }
            Self::NoteOn { .. } => DispatchPriorityTier::NoteOn,
            Self::NoteOff { .. } => DispatchPriorityTier::NoteOff,
        }
    }

    pub fn drop_criticality(self) -> DropCriticality {
        match self.canonicalize() {
            Self::SystemReset | Self::NoteOff { .. } => DropCriticality::CriticalState,
            Self::ControlChange { controller, .. } if is_critical_cc(controller) => {
                DropCriticality::CriticalState
            }
            Self::BankSelectMsb { .. }
            | Self::BankSelectLsb { .. }
            | Self::ProgramChange { .. } => DropCriticality::StructuralProgram,
            Self::NoteOn { .. } => DropCriticality::NotePerformance,
            Self::ControlChange { .. }
            | Self::PitchBend { .. }
            | Self::ChannelPressure { .. }
            | Self::PolyAftertouch { .. }
            | Self::RealtimeClock => DropCriticality::ContinuousExpression,
        }
    }

    pub fn coalesce_key(self) -> Option<CoalesceSlotKey> {
        match self.canonicalize() {
            Self::ControlChange { controller, .. } if !is_critical_cc(controller) => {
                Some(CoalesceSlotKey::ControlChange(controller))
            }
            Self::PitchBend { .. } => Some(CoalesceSlotKey::PitchBend),
            Self::ChannelPressure { .. } => Some(CoalesceSlotKey::ChannelPressure),
            Self::PolyAftertouch { note, .. } => Some(CoalesceSlotKey::PolyAftertouch(note)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoalesceSlotKey {
    ControlChange(u8),
    PitchBend,
    ChannelPressure,
    PolyAftertouch(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawMidiPacket {
    pub port_id: u16,
    pub channel: u8,
    pub hw_timestamp_ns: u64,
    pub arrival_seq: u64,
    pub kind: MidiMessageKind,
}

impl RawMidiPacket {
    pub fn validate(&self) -> Result<(), MidiJitterSpecError> {
        ensure(
            self.channel <= MAX_MIDI_CHANNEL,
            ErrorCode::InvalidMidiChannel,
            "MIDI 通道编号无效",
        )?;
        self.kind.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonotonicCorrectionKind {
    InitialAnchor,
    CleanAdvance,
    BackwardClamped,
    ForwardSpikeClamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalibratedMidiEvent {
    pub port_id: u16,
    pub channel: u8,
    pub raw_hw_timestamp_ns: u64,
    pub calibrated_ns: i64,
    pub arrival_seq: u64,
    pub correction: MonotonicCorrectionKind,
    pub kind: MidiMessageKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PortClockState {
    last_raw_ns: u64,
    last_calibrated_ns: i64,
    backward_clamps: u64,
    forward_spike_clamps: u64,
}

#[derive(Debug, Clone)]
pub struct HardwareTimestampCalibrator {
    max_forward_jump_ns: u64,
    ports: BTreeMap<u16, PortClockState>,
}

impl HardwareTimestampCalibrator {
    pub fn new(max_forward_jump_ns: u64) -> Result<Self, MidiJitterSpecError> {
        ensure(
            max_forward_jump_ns > 0,
            ErrorCode::InvalidTimestampInput,
            "前向跳变上限必须大于 0",
        )?;
        Ok(Self {
            max_forward_jump_ns,
            ports: BTreeMap::new(),
        })
    }

    pub fn calibrate(
        &mut self,
        packet: RawMidiPacket,
    ) -> Result<CalibratedMidiEvent, MidiJitterSpecError> {
        packet.validate()?;
        let kind = packet.kind.canonicalize();
        let raw_i64 = i64::try_from(packet.hw_timestamp_ns).map_err(|_| {
            MidiJitterSpecError::new(ErrorCode::InvalidTimestampInput, "硬件时间戳超出 64 位上限")
        })?;
        let (calibrated_ns, correction) = match self.ports.get_mut(&packet.port_id) {
            None => {
                self.ports.insert(
                    packet.port_id,
                    PortClockState {
                        last_raw_ns: packet.hw_timestamp_ns,
                        last_calibrated_ns: raw_i64,
                        backward_clamps: 0,
                        forward_spike_clamps: 0,
                    },
                );
                (raw_i64, MonotonicCorrectionKind::InitialAnchor)
            }
            Some(st)
                if packet.hw_timestamp_ns < st.last_raw_ns || raw_i64 < st.last_calibrated_ns =>
            {
                st.backward_clamps = st.backward_clamps.saturating_add(1);
                (
                    st.last_calibrated_ns,
                    MonotonicCorrectionKind::BackwardClamped,
                )
            }
            Some(st) => {
                let delta = packet.hw_timestamp_ns.saturating_sub(st.last_raw_ns);
                let step = i64::try_from(delta.min(self.max_forward_jump_ns)).map_err(|_| {
                    MidiJitterSpecError::new(ErrorCode::InvalidTimestampInput, "时间戳增量溢出")
                })?;
                let next_cal = st.last_calibrated_ns.saturating_add(step);
                st.last_raw_ns = packet.hw_timestamp_ns;
                st.last_calibrated_ns = next_cal;
                if delta > self.max_forward_jump_ns {
                    st.forward_spike_clamps = st.forward_spike_clamps.saturating_add(1);
                    (next_cal, MonotonicCorrectionKind::ForwardSpikeClamped)
                } else {
                    (next_cal, MonotonicCorrectionKind::CleanAdvance)
                }
            }
        };
        Ok(CalibratedMidiEvent {
            port_id: packet.port_id,
            channel: packet.channel,
            raw_hw_timestamp_ns: packet.hw_timestamp_ns,
            calibrated_ns,
            arrival_seq: packet.arrival_seq,
            correction,
            kind,
        })
    }

    pub fn port_backward_clamps(&self, port_id: u16) -> u64 {
        self.ports.get(&port_id).map_or(0, |s| s.backward_clamps)
    }

    pub fn port_forward_spike_clamps(&self, port_id: u16) -> u64 {
        self.ports
            .get(&port_id)
            .map_or(0, |s| s.forward_spike_clamps)
    }

    pub fn tracked_port_ids(&self) -> BTreeSet<u16> {
        self.ports.keys().copied().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockAnchor {
    pub system_monotonic_ns: i64,
    pub audio_sample_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftEstimateSnapshot {
    pub slope_samples_per_ns: f64,
    pub drift_ppm: f64,
    pub anchor_system_ns: i64,
    pub anchor_sample_frame: f64,
    pub rms_residual_frames: f64,
    pub r_squared: f64,
    pub window_sample_count: usize,
    pub total_anchors_accepted: u64,
    pub outlier_reject_count: u64,
}

#[derive(Debug, Clone)]
pub struct ClockDomainDriftEstimator {
    config: ClockDomainConfig,
    anchors: Vec<ClockAnchor>,
    slope_samples_per_ns: f64,
    anchor_system_ns: i64,
    anchor_sample_frame: f64,
    rms_residual_frames: f64,
    r_squared: f64,
    has_anchor: bool,
    total_anchors_accepted: u64,
    outlier_reject_count: u64,
}

impl ClockDomainDriftEstimator {
    pub fn new(config: ClockDomainConfig) -> Result<Self, MidiJitterSpecError> {
        config.validate()?;
        Ok(Self {
            slope_samples_per_ns: config.nominal_samples_per_ns(),
            config,
            anchors: Vec::new(),
            anchor_system_ns: 0,
            anchor_sample_frame: 0.0,
            rms_residual_frames: 0.0,
            r_squared: 1.0,
            has_anchor: false,
            total_anchors_accepted: 0,
            outlier_reject_count: 0,
        })
    }

    pub fn observe_anchor(
        &mut self,
        system_monotonic_ns: i64,
        audio_sample_frame: u64,
    ) -> Result<bool, MidiJitterSpecError> {
        if let Some(last) = self.anchors.last() {
            ensure(
                audio_sample_frame >= last.audio_sample_frame,
                ErrorCode::NonMonotonicAudioBlock,
                "音频采样帧锚点倒退",
            )?;
            ensure(
                system_monotonic_ns > last.system_monotonic_ns,
                ErrorCode::NonMonotonicAudioBlock,
                "系统单调时钟锚点未递增",
            )?;
        }
        if self.anchors.len() >= 2 {
            let pred = self.predict_raw_frame(system_monotonic_ns)?;
            let max_res =
                (self.config.outlier_residual_ns as f64) * self.config.nominal_samples_per_ns();
            if (audio_sample_frame as f64 - pred).abs() > max_res {
                self.outlier_reject_count = self.outlier_reject_count.saturating_add(1);
                return Ok(false);
            }
        }
        if self.anchors.len() >= self.config.regression_window_len {
            self.anchors.remove(0);
        }
        self.anchors.push(ClockAnchor {
            system_monotonic_ns,
            audio_sample_frame,
        });
        self.total_anchors_accepted = self.total_anchors_accepted.saturating_add(1);
        self.has_anchor = true;

        if self.anchors.len() == 1 {
            self.anchor_system_ns = system_monotonic_ns;
            self.anchor_sample_frame = audio_sample_frame as f64;
            self.slope_samples_per_ns = self.config.nominal_samples_per_ns();
            self.rms_residual_frames = 0.0;
            self.r_squared = 1.0;
            return Ok(true);
        }
        self.recompute_regression()?;
        Ok(true)
    }

    fn recompute_regression(&mut self) -> Result<(), MidiJitterSpecError> {
        let count = self.anchors.len();
        ensure(
            count >= 2,
            ErrorCode::InsufficientClockAnchors,
            "线性回归至少需要 2 个锚点",
        )?;
        let origin = self.anchors[0];
        let n = count as f64;
        let (mut sum_t, mut sum_s) = (0.0_f64, 0.0_f64);
        for a in &self.anchors {
            sum_t += (a.system_monotonic_ns - origin.system_monotonic_ns) as f64;
            sum_s += (a.audio_sample_frame - origin.audio_sample_frame) as f64;
        }
        let (mean_t, mean_s) = (sum_t / n, sum_s / n);
        let (mut cov_ts, mut var_t, mut var_s) = (0.0_f64, 0.0_f64, 0.0_f64);
        for a in &self.anchors {
            let dt = (a.system_monotonic_ns - origin.system_monotonic_ns) as f64 - mean_t;
            let ds = (a.audio_sample_frame - origin.audio_sample_frame) as f64 - mean_s;
            cov_ts += dt * ds;
            var_t += dt * dt;
            var_s += ds * ds;
        }
        ensure(
            var_t > f64::EPSILON,
            ErrorCode::SingularClockRegression,
            "时钟样本方差为零，无法回归",
        )?;

        let nom = self.config.nominal_samples_per_ns();
        let rel = self.config.max_drift_ppm / PPM_SCALE_F64;
        let (lo, hi) = (nom * (1.0 - rel), nom * (1.0 + rel));
        let raw_slope = (cov_ts / var_t).clamp(lo, hi);
        let alpha = if count == 2 {
            1.0
        } else {
            self.config.smoothing_alpha
        };
        let slope = (self.slope_samples_per_ns * (1.0 - alpha) + raw_slope * alpha).clamp(lo, hi);
        let mean_ns = origin
            .system_monotonic_ns
            .saturating_add(mean_t.round() as i64);
        let mean_frame = origin.audio_sample_frame as f64 + mean_s;

        let mut sse = 0.0_f64;
        for a in &self.anchors {
            let err = a.audio_sample_frame as f64
                - (mean_frame + slope * (a.system_monotonic_ns - mean_ns) as f64);
            sse += err * err;
        }
        self.slope_samples_per_ns = slope;
        self.anchor_system_ns = mean_ns;
        self.anchor_sample_frame = mean_frame;
        self.rms_residual_frames = (sse / n).sqrt();
        self.r_squared = if var_s <= f64::EPSILON {
            1.0
        } else {
            (1.0 - sse / var_s).clamp(0.0, 1.0)
        };
        Ok(())
    }

    fn predict_raw_frame(&self, system_ns: i64) -> Result<f64, MidiJitterSpecError> {
        ensure(
            self.has_anchor,
            ErrorCode::InsufficientClockAnchors,
            "尚未建立跨时钟域锚点",
        )?;
        Ok(self.anchor_sample_frame
            + self.slope_samples_per_ns * (system_ns - self.anchor_system_ns) as f64)
    }

    pub fn predict_sample_frame(&self, calibrated_ns: i64) -> Result<f64, MidiJitterSpecError> {
        self.predict_raw_frame(calibrated_ns.saturating_add(self.config.nominal_jitter_guard_ns))
    }

    pub fn predict_system_ns(&self, sample_frame: u64) -> Result<i64, MidiJitterSpecError> {
        ensure(
            self.has_anchor,
            ErrorCode::InsufficientClockAnchors,
            "尚未建立跨时钟域锚点",
        )?;
        let dt_ns = ((sample_frame as f64 - self.anchor_sample_frame) / self.slope_samples_per_ns)
            .round() as i64;
        Ok(self.anchor_system_ns.saturating_add(dt_ns))
    }

    pub fn snapshot(&self) -> DriftEstimateSnapshot {
        let nom = self.config.nominal_samples_per_ns();
        DriftEstimateSnapshot {
            slope_samples_per_ns: self.slope_samples_per_ns,
            drift_ppm: ((self.slope_samples_per_ns - nom) / nom) * PPM_SCALE_F64,
            anchor_system_ns: self.anchor_system_ns,
            anchor_sample_frame: self.anchor_sample_frame,
            rms_residual_frames: self.rms_residual_frames,
            r_squared: self.r_squared,
            window_sample_count: self.anchors.len(),
            total_anchors_accepted: self.total_anchors_accepted,
            outlier_reject_count: self.outlier_reject_count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TemporalDisposition {
    InBlock(u64, u32, f64),
    ClampedLateToStart(i64, u64, u64),
    ClampedLateStretched(i64, u64, u32, u64),
    DeferredFuture(u64, u64),
    ClampedEarlyToEnd(u64, u64, u32, u64),
    DroppedLate(i64, u64),
    DroppedEarly(u64, u64),
}

impl TemporalDisposition {
    fn resolved_slot(self) -> Option<(u32, u64, f64, bool)> {
        match self {
            Self::InBlock(target, offset, frac) => Some((offset, target, frac, false)),
            Self::ClampedLateToStart(_, clamped, _) => Some((0, clamped, 0.0, true)),
            Self::ClampedLateStretched(_, clamped, offset, _)
            | Self::ClampedEarlyToEnd(_, clamped, offset, _) => Some((offset, clamped, 0.0, true)),
            Self::DeferredFuture(_, _) | Self::DroppedLate(_, _) | Self::DroppedEarly(_, _) => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClampTelemetry {
    pub in_block_count: u64,
    pub clamped_late_start_count: u64,
    pub clamped_late_stretch_count: u64,
    pub deferred_future_count: u64,
    pub clamped_early_end_count: u64,
    pub dropped_late_count: u64,
    pub dropped_early_count: u64,
    pub max_observed_lateness_frames: u64,
    pub max_observed_earliness_frames: u64,
}

#[derive(Debug, Clone)]
pub struct TimestampAnomalyClamper {
    policy: ClampPolicy,
    telemetry: ClampTelemetry,
    stretch_cursor: u32,
}

impl TimestampAnomalyClamper {
    pub fn new(policy: ClampPolicy, block_size_frames: u32) -> Result<Self, MidiJitterSpecError> {
        policy.validate(block_size_frames)?;
        Ok(Self {
            policy,
            telemetry: ClampTelemetry::default(),
            stretch_cursor: 0,
        })
    }

    pub fn begin_block(&mut self) {
        self.stretch_cursor = 0;
    }

    pub fn evaluate(
        &mut self,
        predicted_frame: f64,
        block_start: u64,
        block_size: u32,
    ) -> TemporalDisposition {
        let block_end = block_start.saturating_add(u64::from(block_size));
        let floor_f = predicted_frame.floor();
        let floor_i64 = floor_f as i64;
        let frac = (predicted_frame - floor_f).clamp(0.0, 0.999_999);

        if floor_i64 < block_start as i64 {
            let late = (block_start as i64).saturating_sub(floor_i64) as u64;
            self.telemetry.max_observed_lateness_frames =
                self.telemetry.max_observed_lateness_frames.max(late);
            if late > self.policy.max_late_frames
                && self.policy.late_strategy == LateEventStrategy::DropIfBeyondThreshold
            {
                self.telemetry.dropped_late_count =
                    self.telemetry.dropped_late_count.saturating_add(1);
                return TemporalDisposition::DroppedLate(floor_i64, late);
            }
            if self.policy.late_strategy == LateEventStrategy::StretchIntoEarlyWindow {
                let win = self.policy.stretch_window_frames.min(block_size).max(1);
                let offset = self.stretch_cursor % win;
                self.stretch_cursor = self.stretch_cursor.saturating_add(1);
                self.telemetry.clamped_late_stretch_count =
                    self.telemetry.clamped_late_stretch_count.saturating_add(1);
                return TemporalDisposition::ClampedLateStretched(
                    floor_i64,
                    block_start.saturating_add(u64::from(offset)),
                    offset,
                    late,
                );
            }
            self.telemetry.clamped_late_start_count =
                self.telemetry.clamped_late_start_count.saturating_add(1);
            return TemporalDisposition::ClampedLateToStart(floor_i64, block_start, late);
        }

        let target = floor_i64 as u64;
        if target < block_end {
            self.telemetry.in_block_count = self.telemetry.in_block_count.saturating_add(1);
            return TemporalDisposition::InBlock(target, (target - block_start) as u32, frac);
        }

        let ahead = target.saturating_sub(block_end.saturating_sub(1));
        self.telemetry.max_observed_earliness_frames =
            self.telemetry.max_observed_earliness_frames.max(ahead);
        if ahead > self.policy.max_early_horizon_frames
            && self.policy.early_strategy == EarlyEventStrategy::DropIfBeyondHorizon
        {
            self.telemetry.dropped_early_count =
                self.telemetry.dropped_early_count.saturating_add(1);
            return TemporalDisposition::DroppedEarly(target, ahead);
        }
        if self.policy.early_strategy == EarlyEventStrategy::ClampToBlockEnd {
            let last_off = block_size.saturating_sub(1);
            self.telemetry.clamped_early_end_count =
                self.telemetry.clamped_early_end_count.saturating_add(1);
            return TemporalDisposition::ClampedEarlyToEnd(
                target,
                block_start.saturating_add(u64::from(last_off)),
                last_off,
                ahead,
            );
        }
        self.telemetry.deferred_future_count =
            self.telemetry.deferred_future_count.saturating_add(1);
        TemporalDisposition::DeferredFuture(target, ahead)
    }

    pub fn telemetry(&self) -> &ClampTelemetry {
        &self.telemetry
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QueuedMidiEvent {
    pub calibrated: CalibratedMidiEvent,
    pub predicted_frame: f64,
    pub criticality: DropCriticality,
    pub priority: DispatchPriorityTier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnqueueOutcome {
    Enqueued,
    CoalescedInPlace,
    EvictedLowerPriority {
        evicted_seq: u64,
        evicted_criticality: DropCriticality,
    },
    DroppedIncoming {
        incoming_criticality: DropCriticality,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FifoTelemetry {
    pub pushed_total: u64,
    pub popped_total: u64,
    pub coalesced_total: u64,
    pub dropped_incoming_total: u64,
    pub evicted_queued_total: u64,
    pub dropped_by_tier: BTreeMap<DropCriticality, u64>,
    pub peak_occupancy: usize,
    pub high_watermark_hits: u64,
}

#[derive(Debug, Clone)]
pub struct TieredMidiRingFifo {
    policy: FifoOverflowPolicy,
    slots: Vec<Option<QueuedMidiEvent>>,
    head: usize,
    tail: usize,
    len: usize,
    telemetry: FifoTelemetry,
}

impl TieredMidiRingFifo {
    pub fn new(policy: FifoOverflowPolicy) -> Result<Self, MidiJitterSpecError> {
        policy.validate()?;
        Ok(Self {
            slots: vec![None; policy.capacity],
            policy,
            head: 0,
            tail: 0,
            len: 0,
            telemetry: FifoTelemetry::default(),
        })
    }

    pub fn capacity(&self) -> usize {
        self.policy.capacity
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn telemetry(&self) -> &FifoTelemetry {
        &self.telemetry
    }

    pub fn enqueue(&mut self, event: QueuedMidiEvent) -> EnqueueOutcome {
        if self.policy.coalesce_cc_and_pitch_bend {
            if let Some(key) = event.calibrated.kind.coalesce_key() {
                if self.try_coalesce(event, key) {
                    self.telemetry.coalesced_total =
                        self.telemetry.coalesced_total.saturating_add(1);
                    return EnqueueOutcome::CoalescedInPlace;
                }
            }
        }
        if self.len < self.policy.capacity {
            self.push_back(event);
            return EnqueueOutcome::Enqueued;
        }
        let allow_equal =
            self.policy.drop_strategy != OverflowDropStrategy::RejectIncomingLowerPriority;
        self.handle_overflow(event, allow_equal)
    }

    fn try_coalesce(&mut self, incoming: QueuedMidiEvent, key: CoalesceSlotKey) -> bool {
        let cap = self.policy.capacity;
        for off in (0..self.len).rev() {
            if let Some(ex) = &mut self.slots[(self.head + off) % cap] {
                if ex.calibrated.port_id == incoming.calibrated.port_id
                    && ex.calibrated.channel == incoming.calibrated.channel
                    && ex.calibrated.kind.coalesce_key() == Some(key)
                    && (ex.predicted_frame - incoming.predicted_frame).abs() <= 1.0
                {
                    ex.calibrated.kind = incoming.calibrated.kind;
                    ex.calibrated.calibrated_ns = incoming.calibrated.calibrated_ns;
                    ex.calibrated.raw_hw_timestamp_ns = incoming.calibrated.raw_hw_timestamp_ns;
                    ex.predicted_frame = incoming.predicted_frame;
                    return true;
                }
            }
        }
        false
    }

    fn handle_overflow(&mut self, incoming: QueuedMidiEvent, allow_equal: bool) -> EnqueueOutcome {
        let cap = self.policy.capacity;
        let mut victim: Option<(usize, DropCriticality)> = None;
        for off in 0..self.len {
            if let Some(item) = &self.slots[(self.head + off) % cap] {
                if victim.map_or(true, |(_, c)| item.criticality < c) {
                    victim = Some((off, item.criticality));
                }
            }
        }
        let Some((off, v_crit)) = victim else {
            return self.drop_incoming(incoming.criticality);
        };
        let evict_ok = v_crit < incoming.criticality
            || (allow_equal
                && incoming.criticality == DropCriticality::CriticalState
                && v_crit == DropCriticality::CriticalState);
        if !evict_ok {
            return self.drop_incoming(incoming.criticality);
        }
        let evicted = self.remove_at_offset(off);
        self.push_back(incoming);
        match evicted {
            Some(ev) => {
                self.telemetry.evicted_queued_total =
                    self.telemetry.evicted_queued_total.saturating_add(1);
                let c = self
                    .telemetry
                    .dropped_by_tier
                    .entry(ev.criticality)
                    .or_insert(0);
                *c = c.saturating_add(1);
                EnqueueOutcome::EvictedLowerPriority {
                    evicted_seq: ev.calibrated.arrival_seq,
                    evicted_criticality: ev.criticality,
                }
            }
            None => EnqueueOutcome::Enqueued,
        }
    }

    fn drop_incoming(&mut self, crit: DropCriticality) -> EnqueueOutcome {
        self.telemetry.dropped_incoming_total =
            self.telemetry.dropped_incoming_total.saturating_add(1);
        let c = self.telemetry.dropped_by_tier.entry(crit).or_insert(0);
        *c = c.saturating_add(1);
        EnqueueOutcome::DroppedIncoming {
            incoming_criticality: crit,
        }
    }

    fn push_back(&mut self, event: QueuedMidiEvent) {
        let cap = self.policy.capacity;
        self.slots[self.tail] = Some(event);
        self.tail = (self.tail + 1) % cap;
        self.len += 1;
        self.telemetry.pushed_total = self.telemetry.pushed_total.saturating_add(1);
        self.telemetry.peak_occupancy = self.telemetry.peak_occupancy.max(self.len);
        if self.len >= self.policy.high_watermark_count() {
            self.telemetry.high_watermark_hits =
                self.telemetry.high_watermark_hits.saturating_add(1);
        }
    }

    fn remove_at_offset(&mut self, off: usize) -> Option<QueuedMidiEvent> {
        if off >= self.len {
            return None;
        }
        let cap = self.policy.capacity;
        let removed = self.slots[(self.head + off) % cap].take();
        for s in off..self.len.saturating_sub(1) {
            self.slots[(self.head + s) % cap] = self.slots[(self.head + s + 1) % cap].take();
        }
        self.len = self.len.saturating_sub(1);
        self.tail = (self.head + self.len) % cap;
        removed
    }

    pub fn pop_front(&mut self) -> Option<QueuedMidiEvent> {
        if self.len == 0 {
            return None;
        }
        let item = self.slots[self.head].take();
        self.head = (self.head + 1) % self.policy.capacity;
        self.len -= 1;
        if item.is_some() {
            self.telemetry.popped_total = self.telemetry.popped_total.saturating_add(1);
        }
        item
    }

    pub fn drain_all(&mut self) -> Vec<QueuedMidiEvent> {
        let mut out = Vec::with_capacity(self.len);
        while let Some(item) = self.pop_front() {
            out.push(item);
        }
        out
    }

    pub fn retain_items(&mut self, items: Vec<QueuedMidiEvent>) -> Result<(), MidiJitterSpecError> {
        ensure(
            items.len() <= self.policy.capacity,
            ErrorCode::FifoOverflowRejected,
            "回写环形队列长度超出容量上限",
        )?;
        self.slots.fill(None);
        self.head = 0;
        self.tail = 0;
        self.len = 0;
        let cap = self.policy.capacity;
        for item in items {
            self.slots[self.tail] = Some(item);
            self.tail = (self.tail + 1) % cap;
            self.len += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DispatchedMidiEvent {
    pub port_id: u16,
    pub channel: u8,
    pub block_start_frame: u64,
    pub frame_offset: u32,
    pub absolute_frame: u64,
    pub sub_sample_frac: f64,
    pub arrival_seq: u64,
    pub priority: DispatchPriorityTier,
    pub disposition: TemporalDisposition,
    pub kind: MidiMessageKind,
}

impl DispatchedMidiEvent {
    pub fn cmp_deterministic(&self, other: &Self) -> Ordering {
        self.frame_offset
            .cmp(&other.frame_offset)
            .then_with(|| self.priority.cmp(&other.priority))
            .then_with(|| self.channel.cmp(&other.channel))
            .then_with(|| self.port_id.cmp(&other.port_id))
            .then_with(|| self.arrival_seq.cmp(&other.arrival_seq))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlockDispatchBatch {
    pub block_start_frame: u64,
    pub block_size_frames: u32,
    pub events: Vec<DispatchedMidiEvent>,
    pub frame_histogram: BTreeMap<u32, usize>,
    pub deferred_remaining: usize,
    pub dropped_in_block: u64,
    pub clamped_in_block: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipelineHealthSnapshot {
    pub drift: DriftEstimateSnapshot,
    pub clamp: ClampTelemetry,
    pub fifo: FifoTelemetry,
    pub pending_fifo_len: usize,
    pub last_dispatched_block_end: Option<u64>,
    pub tracked_port_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantAuditReport {
    pub fifo_within_capacity: bool,
    pub drift_within_ppm_bound: bool,
    pub anchors_non_empty: bool,
    pub all_checks_passed: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct MidiTimestampJitterFifoEngine {
    config: MidiPipelineSpecConfig,
    calibrator: HardwareTimestampCalibrator,
    drift_estimator: ClockDomainDriftEstimator,
    clamper: TimestampAnomalyClamper,
    fifo: TieredMidiRingFifo,
    last_dispatched_block_end: Option<u64>,
    total_ingested_packets: u64,
    total_dispatched_events: u64,
}

impl MidiTimestampJitterFifoEngine {
    pub fn new(config: MidiPipelineSpecConfig) -> Result<Self, MidiJitterSpecError> {
        config.validate()?;
        Ok(Self {
            calibrator: HardwareTimestampCalibrator::new(config.clock.max_forward_jump_ns)?,
            drift_estimator: ClockDomainDriftEstimator::new(config.clock)?,
            clamper: TimestampAnomalyClamper::new(config.clamp, config.clock.block_size_frames)?,
            fifo: TieredMidiRingFifo::new(config.fifo)?,
            config,
            last_dispatched_block_end: None,
            total_ingested_packets: 0,
            total_dispatched_events: 0,
        })
    }

    pub fn config(&self) -> MidiPipelineSpecConfig {
        self.config
    }

    pub fn on_audio_block_anchor(
        &mut self,
        system_monotonic_ns: i64,
        block_start_frame: u64,
    ) -> Result<bool, MidiJitterSpecError> {
        self.drift_estimator
            .observe_anchor(system_monotonic_ns, block_start_frame)
    }

    pub fn ingest_raw_packet(
        &mut self,
        packet: RawMidiPacket,
    ) -> Result<EnqueueOutcome, MidiJitterSpecError> {
        let calibrated = self.calibrator.calibrate(packet)?;
        let predicted_frame = self
            .drift_estimator
            .predict_sample_frame(calibrated.calibrated_ns)?;
        let queued = QueuedMidiEvent {
            criticality: calibrated.kind.drop_criticality(),
            priority: calibrated.kind.dispatch_priority(),
            calibrated,
            predicted_frame,
        };
        self.total_ingested_packets = self.total_ingested_packets.saturating_add(1);
        Ok(self.fifo.enqueue(queued))
    }

    pub fn dispatch_audio_block(
        &mut self,
        block_start_frame: u64,
        block_size_frames: u32,
    ) -> Result<AudioBlockDispatchBatch, MidiJitterSpecError> {
        ensure(
            block_size_frames == self.config.clock.block_size_frames,
            ErrorCode::BlockSizeMismatch,
            "分派音频块长度与管线配置不一致",
        )?;
        if let Some(prev_end) = self.last_dispatched_block_end {
            ensure(
                block_start_frame >= prev_end,
                ErrorCode::NonMonotonicAudioBlock,
                "音频分派块起始帧倒退",
            )?;
        }

        self.clamper.begin_block();
        let mut deferred_items = Vec::new();
        let mut dispatched = Vec::new();
        let mut dropped_in_block = 0_u64;
        let mut clamped_in_block = 0_u64;

        for item in self.fifo.drain_all() {
            let disp =
                self.clamper
                    .evaluate(item.predicted_frame, block_start_frame, block_size_frames);
            if let Some((frame_offset, absolute_frame, sub_sample_frac, clamped)) =
                disp.resolved_slot()
            {
                if clamped {
                    clamped_in_block = clamped_in_block.saturating_add(1);
                }
                dispatched.push(DispatchedMidiEvent {
                    port_id: item.calibrated.port_id,
                    channel: item.calibrated.channel,
                    block_start_frame,
                    frame_offset,
                    absolute_frame,
                    sub_sample_frac,
                    arrival_seq: item.calibrated.arrival_seq,
                    priority: item.priority,
                    disposition: disp,
                    kind: item.calibrated.kind,
                });
            } else if matches!(disp, TemporalDisposition::DeferredFuture(_, _)) {
                deferred_items.push(item);
            } else {
                dropped_in_block = dropped_in_block.saturating_add(1);
            }
        }

        dispatched.sort_by(DispatchedMidiEvent::cmp_deterministic);
        let mut frame_histogram = BTreeMap::new();
        for ev in &dispatched {
            *frame_histogram.entry(ev.frame_offset).or_insert(0) += 1;
        }

        let deferred_remaining = deferred_items.len();
        self.fifo.retain_items(deferred_items)?;
        self.last_dispatched_block_end =
            Some(block_start_frame.saturating_add(u64::from(block_size_frames)));
        self.total_dispatched_events = self
            .total_dispatched_events
            .saturating_add(dispatched.len() as u64);

        Ok(AudioBlockDispatchBatch {
            block_start_frame,
            block_size_frames,
            events: dispatched,
            frame_histogram,
            deferred_remaining,
            dropped_in_block,
            clamped_in_block,
        })
    }

    pub fn calibrator(&self) -> &HardwareTimestampCalibrator {
        &self.calibrator
    }

    pub fn drift_estimator(&self) -> &ClockDomainDriftEstimator {
        &self.drift_estimator
    }

    pub fn total_ingested_packets(&self) -> u64 {
        self.total_ingested_packets
    }

    pub fn total_dispatched_events(&self) -> u64 {
        self.total_dispatched_events
    }

    pub fn health_snapshot(&self) -> PipelineHealthSnapshot {
        PipelineHealthSnapshot {
            drift: self.drift_estimator.snapshot(),
            clamp: self.clamper.telemetry().clone(),
            fifo: self.fifo.telemetry().clone(),
            pending_fifo_len: self.fifo.len(),
            last_dispatched_block_end: self.last_dispatched_block_end,
            tracked_port_count: self.calibrator.tracked_port_ids().len(),
        }
    }

    pub fn audit_invariants(&self) -> InvariantAuditReport {
        let drift = self.drift_estimator.snapshot();
        let fifo_ok = self.fifo.len() <= self.fifo.capacity();
        let drift_ok = drift.drift_ppm.abs() <= self.config.clock.max_drift_ppm + 1e-6;
        let anchor_ok = drift.total_anchors_accepted > 0;
        let passed = fifo_ok && drift_ok && anchor_ok;
        let summary_zh = if passed {
            format!(
                "全部不变量通过：队列 {}/{}，漂移 {:.2} ppm",
                self.fifo.len(),
                self.fifo.capacity(),
                drift.drift_ppm
            )
        } else {
            format!(
                "存在不变量异常：队列={}，漂移={}，锚点={}",
                fifo_ok, drift_ok, anchor_ok
            )
        };
        InvariantAuditReport {
            fifo_within_capacity: fifo_ok,
            drift_within_ppm_bound: drift_ok,
            anchors_non_empty: anchor_ok,
            all_checks_passed: passed,
            summary_zh,
        }
    }
}

#[cfg(test)]
mod tests;
