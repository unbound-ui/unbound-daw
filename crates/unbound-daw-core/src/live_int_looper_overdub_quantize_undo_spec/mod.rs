use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooperSpecError {
    InvalidSampleRate(u32),
    InvalidBpm(u64),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidQuantizeBars(u32),
    InvalidFeedbackRatio(u64),
    InvalidGainDb(u64),
    InvalidTempoBounds {
        min_bits: u64,
        max_bits: u64,
    },
    InvalidLoopLength(u64),
    InvalidUndoDepth(usize),
    InvalidFrameOrder {
        requested: u64,
        current: u64,
    },
    TrackNotFound(u32),
    TrackAlreadyExists(u32),
    InvalidTransition {
        from: LooperState,
        command: LooperCommand,
    },
    CannotUndoEmpty(u32),
    CannotRedoEmpty(u32),
    DerivedBpmOutOfRange {
        bpm_bits: u64,
        min_bits: u64,
        max_bits: u64,
    },
    MasterTrackConflict {
        existing: u32,
        requested: u32,
    },
}

impl fmt::Display for LooperSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate} Hz，必须在 8000 到 384000 之间")
            }
            Self::InvalidBpm(bits) => {
                let bpm = f64::from_bits(*bits);
                write!(f, "速度值无效：{bpm} BPM，必须为有限正数且位于合理范围")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{numerator}/{denominator}，分子须为 1..=32 且分母须为 1..=32 的二次幂"
                )
            }
            Self::InvalidQuantizeBars(bars) => {
                write!(f, "量化小节数无效：{bars}，必须大于 0")
            }
            Self::InvalidFeedbackRatio(bits) => {
                let ratio = f64::from_bits(*bits);
                write!(
                    f,
                    "叠录反馈系数无效：{ratio}，必须为 0.0 到 1.0 之间的有限值"
                )
            }
            Self::InvalidGainDb(bits) => {
                let db = f64::from_bits(*bits);
                write!(
                    f,
                    "层增益分贝无效：{db} dB，必须为 -96.0 到 12.0 之间的有限值"
                )
            }
            Self::InvalidTempoBounds { min_bits, max_bits } => {
                let min_bpm = f64::from_bits(*min_bits);
                let max_bpm = f64::from_bits(*max_bits);
                write!(f, "速度上下界无效：[{min_bpm}, {max_bpm}] BPM")
            }
            Self::InvalidLoopLength(frames) => {
                write!(f, "循环长度无效：{frames} 帧，必须大于 0")
            }
            Self::InvalidUndoDepth(depth) => {
                write!(f, "撤销栈深度无效：{depth}，必须大于 0")
            }
            Self::InvalidFrameOrder { requested, current } => {
                write!(f, "目标帧位置倒退：请求 {requested} 小于当前 {current}")
            }
            Self::TrackNotFound(track_id) => {
                write!(f, "未找到循环轨：{track_id}")
            }
            Self::TrackAlreadyExists(track_id) => {
                write!(f, "循环轨已存在：{track_id}")
            }
            Self::InvalidTransition { from, command } => {
                write!(
                    f,
                    "状态机拒绝操作：当前处于 {}，无法执行 {}",
                    from.label_zh(),
                    command.label_zh()
                )
            }
            Self::CannotUndoEmpty(track_id) => {
                write!(f, "循环轨 {track_id} 没有可撤销的录音层")
            }
            Self::CannotRedoEmpty(track_id) => {
                write!(f, "循环轨 {track_id} 没有可重做的录音层")
            }
            Self::DerivedBpmOutOfRange {
                bpm_bits,
                min_bits,
                max_bits,
            } => {
                let bpm = f64::from_bits(*bpm_bits);
                let min_bpm = f64::from_bits(*min_bits);
                let max_bpm = f64::from_bits(*max_bits);
                write!(
                    f,
                    "首轨推导速度越界：{bpm:.3} BPM，超出允许区间 [{min_bpm:.3}, {max_bpm:.3}]"
                )
            }
            Self::MasterTrackConflict {
                existing,
                requested,
            } => {
                write!(
                    f,
                    "主定速轨冲突：当前主轨为 {existing}，拒绝替换为 {requested}"
                )
            }
        }
    }
}

impl Error for LooperSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantizeGrid {
    Immediate,
    Beat,
    HalfBar,
    Bar,
    MultiBar(u32),
}

impl QuantizeGrid {
    pub fn validate(self) -> Result<(), LooperSpecError> {
        if let Self::MultiBar(bars) = self
            && bars == 0
        {
            return Err(LooperSpecError::InvalidQuantizeBars(bars));
        }
        Ok(())
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即触发",
            Self::Beat => "拍量化",
            Self::HalfBar => "半小节量化",
            Self::Bar => "小节量化",
            Self::MultiBar(_) => "多小节量化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, LooperSpecError> {
        let valid_num = (1..=32).contains(&numerator);
        let valid_den = (1..=32).contains(&denominator) && denominator.is_power_of_two();
        if !valid_num || !valid_den {
            return Err(LooperSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beats_per_bar(self) -> u32 {
        u32::from(self.numerator)
    }

    pub fn beat_unit_scale(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportClock {
    sample_rate_hz: u32,
    bpm: f64,
    time_signature: TimeSignature,
    origin_frame: u64,
    current_frame: u64,
}

impl TransportClock {
    pub fn new(
        sample_rate_hz: u32,
        bpm: f64,
        time_signature: TimeSignature,
        origin_frame: u64,
    ) -> Result<Self, LooperSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_bpm(bpm)?;
        TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
        Ok(Self {
            sample_rate_hz,
            bpm,
            time_signature,
            origin_frame,
            current_frame: origin_frame,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn time_signature(&self) -> TimeSignature {
        self.time_signature
    }

    pub fn origin_frame(&self) -> u64 {
        self.origin_frame
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn set_bpm(&mut self, bpm: f64) -> Result<(), LooperSpecError> {
        validate_bpm(bpm)?;
        self.bpm = bpm;
        Ok(())
    }

    pub fn advance_to(&mut self, target_frame: u64) -> Result<(), LooperSpecError> {
        if target_frame < self.current_frame {
            return Err(LooperSpecError::InvalidFrameOrder {
                requested: target_frame,
                current: self.current_frame,
            });
        }
        self.current_frame = target_frame;
        Ok(())
    }

    pub fn frames_per_beat(&self) -> u64 {
        let sec_per_quarter = 60.0 / self.bpm;
        let sec_per_beat = sec_per_quarter * self.time_signature.beat_unit_scale();
        let raw = (sec_per_beat * f64::from(self.sample_rate_hz)).round();
        (raw.max(1.0)) as u64
    }

    pub fn frames_per_bar(&self) -> u64 {
        self.frames_per_beat()
            .saturating_mul(u64::from(self.time_signature.numerator))
    }

    pub fn quantize_step_frames(&self, grid: QuantizeGrid) -> Result<u64, LooperSpecError> {
        grid.validate()?;
        let step = match grid {
            QuantizeGrid::Immediate => 1,
            QuantizeGrid::Beat => self.frames_per_beat(),
            QuantizeGrid::HalfBar => (self.frames_per_bar() / 2).max(1),
            QuantizeGrid::Bar => self.frames_per_bar(),
            QuantizeGrid::MultiBar(bars) => self.frames_per_bar().saturating_mul(u64::from(bars)),
        };
        Ok(step.max(1))
    }

    pub fn next_quantized_frame(
        &self,
        request_frame: u64,
        grid: QuantizeGrid,
    ) -> Result<u64, LooperSpecError> {
        if grid == QuantizeGrid::Immediate {
            return Ok(request_frame.max(self.origin_frame));
        }
        let step = self.quantize_step_frames(grid)?;
        let effective = request_frame.max(self.origin_frame);
        let rel = effective.saturating_sub(self.origin_frame);
        let rem = rel % step;
        if rem == 0 {
            Ok(effective)
        } else {
            Ok(effective.saturating_add(step - rem))
        }
    }

    pub fn bar_and_beat_at(&self, frame: u64) -> (u64, u32) {
        let rel = frame.saturating_sub(self.origin_frame);
        let bar_frames = self.frames_per_bar().max(1);
        let beat_frames = self.frames_per_beat().max(1);
        let bar = rel / bar_frames + 1;
        let within_bar = rel % bar_frames;
        let beat = (within_bar / beat_frames) as u32 + 1;
        (bar, beat.min(u32::from(self.time_signature.numerator)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LooperState {
    Empty,
    ArmedRecord,
    Recording,
    Playing,
    ArmedOverdub,
    Overdubbing,
    Stopped,
    Muted,
}

impl LooperState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Empty => "空闲",
            Self::ArmedRecord => "待录制",
            Self::Recording => "录制中",
            Self::Playing => "播放中",
            Self::ArmedOverdub => "待叠录",
            Self::Overdubbing => "叠录中",
            Self::Stopped => "已停止",
            Self::Muted => "已静音",
        }
    }

    pub fn is_active_capture(self) -> bool {
        matches!(self, Self::Recording | Self::Overdubbing)
    }

    pub fn is_audible(self) -> bool {
        matches!(self, Self::Playing | Self::Overdubbing)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LooperCommand {
    Record,
    Overdub,
    Play,
    Stop,
    Mute,
    Unmute,
    Undo,
    Redo,
    Clear,
}

impl LooperCommand {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Record => "录制",
            Self::Overdub => "叠录",
            Self::Play => "播放",
            Self::Stop => "停止",
            Self::Mute => "静音",
            Self::Unmute => "解除静音",
            Self::Undo => "撤销",
            Self::Redo => "重做",
            Self::Clear => "清空",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OverdubFeedbackPolicy {
    PreserveOriginal,
    DecayPerPass { feedback_ratio: f64 },
    ReplaceLayer,
}

impl OverdubFeedbackPolicy {
    pub fn validate(self) -> Result<(), LooperSpecError> {
        if let Self::DecayPerPass { feedback_ratio } = self {
            validate_feedback_ratio(feedback_ratio)?;
        }
        Ok(())
    }

    pub fn effective_feedback(self) -> f64 {
        match self {
            Self::PreserveOriginal => 1.0,
            Self::DecayPerPass { feedback_ratio } => feedback_ratio,
            Self::ReplaceLayer => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoSyncPolicy {
    FixedMasterTempo,
    SyncFromFirstTrack {
        min_bpm: f64,
        max_bpm: f64,
        target_bars: Option<u32>,
    },
}

impl TempoSyncPolicy {
    pub fn validate(self) -> Result<(), LooperSpecError> {
        if let Self::SyncFromFirstTrack {
            min_bpm,
            max_bpm,
            target_bars,
        } = self
        {
            validate_bpm(min_bpm)?;
            validate_bpm(max_bpm)?;
            if min_bpm > max_bpm {
                return Err(LooperSpecError::InvalidTempoBounds {
                    min_bits: min_bpm.to_bits(),
                    max_bits: max_bpm.to_bits(),
                });
            }
            if let Some(bars) = target_bars
                && bars == 0
            {
                return Err(LooperSpecError::InvalidQuantizeBars(bars));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSyncResult {
    pub derived_bpm: f64,
    pub original_bpm: f64,
    pub bar_count: u32,
    pub beat_count: u32,
    pub loop_frames: u64,
    pub octave_adjusted: bool,
}

pub fn derive_bpm_from_first_track(
    loop_frames: u64,
    sample_rate_hz: u32,
    time_signature: TimeSignature,
    min_bpm: f64,
    max_bpm: f64,
    target_bars: Option<u32>,
) -> Result<TempoSyncResult, LooperSpecError> {
    if loop_frames == 0 {
        return Err(LooperSpecError::InvalidLoopLength(loop_frames));
    }
    validate_sample_rate(sample_rate_hz)?;
    TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
    validate_bpm(min_bpm)?;
    validate_bpm(max_bpm)?;
    if min_bpm > max_bpm {
        return Err(LooperSpecError::InvalidTempoBounds {
            min_bits: min_bpm.to_bits(),
            max_bits: max_bpm.to_bits(),
        });
    }
    if let Some(bars) = target_bars
        && bars == 0
    {
        return Err(LooperSpecError::InvalidQuantizeBars(bars));
    }

    let duration_sec = loop_frames as f64 / f64::from(sample_rate_hz);
    let beats_per_bar = f64::from(time_signature.numerator);
    let quarters_per_bar = beats_per_bar * time_signature.beat_unit_scale();

    let bar_count = match target_bars {
        Some(bars) => bars,
        None => {
            let mid_bpm = (min_bpm + max_bpm) * 0.5;
            let bar_sec_at_mid = (60.0 / mid_bpm) * quarters_per_bar;
            let est_bars = (duration_sec / bar_sec_at_mid).round().max(1.0);
            est_bars as u32
        }
    };

    let total_quarters = f64::from(bar_count) * quarters_per_bar;
    let original_bpm = (total_quarters / duration_sec) * 60.0;
    let mut derived_bpm = original_bpm;
    let mut octave_adjusted = false;

    let mut steps = 0_u8;
    while derived_bpm < min_bpm && steps < 8 {
        derived_bpm *= 2.0;
        octave_adjusted = true;
        steps += 1;
    }
    steps = 0;
    while derived_bpm > max_bpm && steps < 8 {
        derived_bpm *= 0.5;
        octave_adjusted = true;
        steps += 1;
    }

    if !derived_bpm.is_finite() || derived_bpm < min_bpm || derived_bpm > max_bpm {
        return Err(LooperSpecError::DerivedBpmOutOfRange {
            bpm_bits: original_bpm.to_bits(),
            min_bits: min_bpm.to_bits(),
            max_bits: max_bpm.to_bits(),
        });
    }

    let beat_count = bar_count.saturating_mul(u32::from(time_signature.numerator));
    Ok(TempoSyncResult {
        derived_bpm,
        original_bpm,
        bar_count,
        beat_count,
        loop_frames,
        octave_adjusted,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopLayer {
    pub layer_id: u64,
    pub created_frame: u64,
    pub start_frame: u64,
    pub length_frames: u64,
    pub gain_db: f64,
    pub feedback_ratio: f64,
    pub is_overdub: bool,
    pub fingerprint: u64,
}

impl LoopLayer {
    pub fn new(
        layer_id: u64,
        created_frame: u64,
        start_frame: u64,
        length_frames: u64,
        gain_db: f64,
        feedback_ratio: f64,
        is_overdub: bool,
    ) -> Result<Self, LooperSpecError> {
        if length_frames == 0 {
            return Err(LooperSpecError::InvalidLoopLength(length_frames));
        }
        validate_gain_db(gain_db)?;
        validate_feedback_ratio(feedback_ratio)?;
        let fingerprint = compute_layer_fingerprint(
            layer_id,
            created_frame,
            start_frame,
            length_frames,
            gain_db,
            feedback_ratio,
            is_overdub,
        );
        Ok(Self {
            layer_id,
            created_frame,
            start_frame,
            length_frames,
            gain_db,
            feedback_ratio,
            is_overdub,
            fingerprint,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingAction {
    pub track_id: u32,
    pub command: LooperCommand,
    pub requested_frame: u64,
    pub scheduled_frame: u64,
    pub grid: QuantizeGrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionEvent {
    pub frame: u64,
    pub track_id: u32,
    pub command: LooperCommand,
    pub from: LooperState,
    pub to: LooperState,
    pub layer_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LooperTrack {
    track_id: u32,
    state: LooperState,
    loop_start_frame: Option<u64>,
    loop_length_frames: Option<u64>,
    active_capture_start: Option<u64>,
    undo_stack: Vec<LoopLayer>,
    redo_stack: Vec<LoopLayer>,
    max_undo_depth: usize,
    next_layer_id: u64,
    feedback_policy: OverdubFeedbackPolicy,
    is_master_tempo_source: bool,
}

impl LooperTrack {
    pub fn new(
        track_id: u32,
        max_undo_depth: usize,
        feedback_policy: OverdubFeedbackPolicy,
    ) -> Result<Self, LooperSpecError> {
        if max_undo_depth == 0 {
            return Err(LooperSpecError::InvalidUndoDepth(max_undo_depth));
        }
        feedback_policy.validate()?;
        Ok(Self {
            track_id,
            state: LooperState::Empty,
            loop_start_frame: None,
            loop_length_frames: None,
            active_capture_start: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth,
            next_layer_id: 1,
            feedback_policy,
            is_master_tempo_source: false,
        })
    }

    pub fn track_id(&self) -> u32 {
        self.track_id
    }

    pub fn state(&self) -> LooperState {
        self.state
    }

    pub fn loop_start_frame(&self) -> Option<u64> {
        self.loop_start_frame
    }

    pub fn loop_length_frames(&self) -> Option<u64> {
        self.loop_length_frames
    }

    pub fn layer_count(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_count(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn layers(&self) -> &[LoopLayer] {
        &self.undo_stack
    }

    pub fn is_master_tempo_source(&self) -> bool {
        self.is_master_tempo_source
    }

    pub fn feedback_policy(&self) -> OverdubFeedbackPolicy {
        self.feedback_policy
    }

    pub fn set_feedback_policy(
        &mut self,
        policy: OverdubFeedbackPolicy,
    ) -> Result<(), LooperSpecError> {
        policy.validate()?;
        self.feedback_policy = policy;
        Ok(())
    }

    pub fn mark_armed(&mut self, command: LooperCommand) -> Result<(), LooperSpecError> {
        match (self.state, command) {
            (LooperState::Empty, LooperCommand::Record)
            | (LooperState::Stopped, LooperCommand::Record) => {
                self.state = LooperState::ArmedRecord;
                Ok(())
            }
            (LooperState::Playing, LooperCommand::Overdub)
            | (LooperState::Stopped, LooperCommand::Overdub) => {
                self.state = LooperState::ArmedOverdub;
                Ok(())
            }
            (from, cmd) => Err(LooperSpecError::InvalidTransition { from, command: cmd }),
        }
    }

    pub fn apply_command(
        &mut self,
        command: LooperCommand,
        frame: u64,
    ) -> Result<TransitionEvent, LooperSpecError> {
        let from = self.state;
        let to = match (self.state, command) {
            (
                LooperState::Empty | LooperState::ArmedRecord | LooperState::Stopped,
                LooperCommand::Record,
            ) => {
                self.active_capture_start = Some(frame);
                LooperState::Recording
            }
            (LooperState::Recording, LooperCommand::Play | LooperCommand::Overdub) => {
                let start = self.active_capture_start.unwrap_or(frame);
                let length = frame.saturating_sub(start).max(1);
                let layer = self.alloc_layer(frame, start, length, 0.0, 1.0, false)?;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.push_layer_bounded(layer);
                self.loop_start_frame = Some(start);
                self.loop_length_frames = Some(length);
                self.active_capture_start = None;
                if command == LooperCommand::Overdub {
                    self.active_capture_start = Some(frame);
                    LooperState::Overdubbing
                } else {
                    LooperState::Playing
                }
            }
            (LooperState::Recording, LooperCommand::Stop) => {
                let start = self.active_capture_start.unwrap_or(frame);
                let length = frame.saturating_sub(start).max(1);
                let layer = self.alloc_layer(frame, start, length, 0.0, 1.0, false)?;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.push_layer_bounded(layer);
                self.loop_start_frame = Some(start);
                self.loop_length_frames = Some(length);
                self.active_capture_start = None;
                LooperState::Stopped
            }
            (LooperState::Playing | LooperState::ArmedOverdub, LooperCommand::Overdub) => {
                self.active_capture_start = Some(frame);
                LooperState::Overdubbing
            }
            (LooperState::Overdubbing, LooperCommand::Play | LooperCommand::Overdub) => {
                self.commit_overdub_layer(frame)?;
                LooperState::Playing
            }
            (LooperState::Overdubbing, LooperCommand::Stop) => {
                self.commit_overdub_layer(frame)?;
                LooperState::Stopped
            }
            (LooperState::Playing, LooperCommand::Stop)
            | (LooperState::Muted, LooperCommand::Stop) => LooperState::Stopped,
            (LooperState::ArmedRecord, LooperCommand::Stop) => {
                if self.undo_stack.is_empty() {
                    LooperState::Empty
                } else {
                    LooperState::Stopped
                }
            }
            (LooperState::ArmedOverdub, LooperCommand::Stop) => LooperState::Playing,
            (LooperState::Stopped | LooperState::Muted, LooperCommand::Play) => {
                if self.undo_stack.is_empty() {
                    return Err(LooperSpecError::InvalidTransition { from, command });
                }
                LooperState::Playing
            }
            (LooperState::Playing, LooperCommand::Mute) => LooperState::Muted,
            (LooperState::Muted, LooperCommand::Unmute) => LooperState::Playing,
            (
                LooperState::Empty
                | LooperState::Playing
                | LooperState::Stopped
                | LooperState::Muted,
                LooperCommand::Undo,
            ) => {
                let popped = self
                    .undo_stack
                    .pop()
                    .ok_or(LooperSpecError::CannotUndoEmpty(self.track_id))?;
                self.redo_stack.push(popped);
                if self.undo_stack.is_empty() {
                    self.loop_start_frame = None;
                    self.loop_length_frames = None;
                    self.is_master_tempo_source = false;
                    LooperState::Empty
                } else {
                    self.state
                }
            }
            (
                LooperState::Empty
                | LooperState::Playing
                | LooperState::Stopped
                | LooperState::Muted,
                LooperCommand::Redo,
            ) => {
                let restored = self
                    .redo_stack
                    .pop()
                    .ok_or(LooperSpecError::CannotRedoEmpty(self.track_id))?;
                if self.undo_stack.is_empty() {
                    self.loop_start_frame = Some(restored.start_frame);
                    self.loop_length_frames = Some(restored.length_frames);
                }
                self.push_layer_bounded(restored);
                if from == LooperState::Empty {
                    LooperState::Stopped
                } else {
                    from
                }
            }
            (_, LooperCommand::Clear) => {
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.loop_start_frame = None;
                self.loop_length_frames = None;
                self.active_capture_start = None;
                self.is_master_tempo_source = false;
                LooperState::Empty
            }
            _ => return Err(LooperSpecError::InvalidTransition { from, command }),
        };

        self.state = to;
        Ok(TransitionEvent {
            frame,
            track_id: self.track_id,
            command,
            from,
            to,
            layer_count: self.undo_stack.len(),
        })
    }

    fn alloc_layer(
        &mut self,
        created_frame: u64,
        start_frame: u64,
        length_frames: u64,
        gain_db: f64,
        feedback_ratio: f64,
        is_overdub: bool,
    ) -> Result<LoopLayer, LooperSpecError> {
        let layer_id = self.next_layer_id;
        self.next_layer_id = self.next_layer_id.saturating_add(1);
        LoopLayer::new(
            layer_id,
            created_frame,
            start_frame,
            length_frames,
            gain_db,
            feedback_ratio,
            is_overdub,
        )
    }

    fn push_layer_bounded(&mut self, layer: LoopLayer) {
        if self.undo_stack.len() >= self.max_undo_depth && self.undo_stack.len() > 1 {
            self.undo_stack.remove(1);
        }
        self.undo_stack.push(layer);
    }

    fn commit_overdub_layer(&mut self, frame: u64) -> Result<(), LooperSpecError> {
        let start = self.loop_start_frame.unwrap_or(frame);
        let length = self.loop_length_frames.unwrap_or(1).max(1);
        let feedback = self.feedback_policy.effective_feedback();
        let layer = self.alloc_layer(frame, start, length, 0.0, feedback, true)?;
        self.redo_stack.clear();
        if matches!(self.feedback_policy, OverdubFeedbackPolicy::ReplaceLayer)
            && self.undo_stack.len() > 1
        {
            self.undo_stack.pop();
        }
        self.push_layer_bounded(layer);
        self.active_capture_start = None;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAuditReport {
    pub track_count: usize,
    pub active_recording_tracks: usize,
    pub playing_tracks: usize,
    pub muted_tracks: usize,
    pub pending_action_count: usize,
    pub master_track_id: Option<u32>,
    pub total_layers: usize,
    pub integrity_ok: bool,
    pub checksum: u64,
}

#[derive(Debug, Clone)]
pub struct LooperSession {
    clock: TransportClock,
    tempo_sync_policy: TempoSyncPolicy,
    tracks: BTreeMap<u32, LooperTrack>,
    muted_track_ids: BTreeSet<u32>,
    pending_actions: BTreeMap<u32, PendingAction>,
    master_track_id: Option<u32>,
    last_tempo_sync: Option<TempoSyncResult>,
    events: Vec<TransitionEvent>,
}

impl LooperSession {
    pub fn new(
        clock: TransportClock,
        tempo_sync_policy: TempoSyncPolicy,
    ) -> Result<Self, LooperSpecError> {
        tempo_sync_policy.validate()?;
        Ok(Self {
            clock,
            tempo_sync_policy,
            tracks: BTreeMap::new(),
            muted_track_ids: BTreeSet::new(),
            pending_actions: BTreeMap::new(),
            master_track_id: None,
            last_tempo_sync: None,
            events: Vec::new(),
        })
    }

    pub fn clock(&self) -> &TransportClock {
        &self.clock
    }

    pub fn master_track_id(&self) -> Option<u32> {
        self.master_track_id
    }

    pub fn last_tempo_sync(&self) -> Option<TempoSyncResult> {
        self.last_tempo_sync
    }

    pub fn events(&self) -> &[TransitionEvent] {
        &self.events
    }

    pub fn track(&self, track_id: u32) -> Option<&LooperTrack> {
        self.tracks.get(&track_id)
    }

    pub fn pending_action(&self, track_id: u32) -> Option<&PendingAction> {
        self.pending_actions.get(&track_id)
    }

    pub fn add_track(
        &mut self,
        track_id: u32,
        max_undo_depth: usize,
        feedback_policy: OverdubFeedbackPolicy,
    ) -> Result<(), LooperSpecError> {
        if self.tracks.contains_key(&track_id) {
            return Err(LooperSpecError::TrackAlreadyExists(track_id));
        }
        let track = LooperTrack::new(track_id, max_undo_depth, feedback_policy)?;
        self.tracks.insert(track_id, track);
        Ok(())
    }

    pub fn schedule_command(
        &mut self,
        track_id: u32,
        command: LooperCommand,
        grid: QuantizeGrid,
    ) -> Result<PendingAction, LooperSpecError> {
        grid.validate()?;
        if !self.tracks.contains_key(&track_id) {
            return Err(LooperSpecError::TrackNotFound(track_id));
        }
        let request_frame = self.clock.current_frame();
        let scheduled_frame = self.clock.next_quantized_frame(request_frame, grid)?;
        let action = PendingAction {
            track_id,
            command,
            requested_frame: request_frame,
            scheduled_frame,
            grid,
        };
        if grid == QuantizeGrid::Immediate || scheduled_frame == request_frame {
            self.execute_track_command(track_id, command, scheduled_frame)?;
            self.pending_actions.remove(&track_id);
        } else {
            if matches!(command, LooperCommand::Record | LooperCommand::Overdub)
                && let Some(track) = self.tracks.get_mut(&track_id)
                && matches!(
                    (track.state(), command),
                    (
                        LooperState::Empty | LooperState::Stopped,
                        LooperCommand::Record
                    ) | (
                        LooperState::Playing | LooperState::Stopped,
                        LooperCommand::Overdub
                    )
                )
            {
                track.mark_armed(command)?;
            }
            self.pending_actions.insert(track_id, action);
        }
        Ok(action)
    }

    pub fn apply_immediate(
        &mut self,
        track_id: u32,
        command: LooperCommand,
    ) -> Result<TransitionEvent, LooperSpecError> {
        let frame = self.clock.current_frame();
        self.pending_actions.remove(&track_id);
        self.execute_track_command(track_id, command, frame)
    }

    pub fn advance_to_frame(
        &mut self,
        target_frame: u64,
    ) -> Result<Vec<TransitionEvent>, LooperSpecError> {
        if target_frame < self.clock.current_frame() {
            return Err(LooperSpecError::InvalidFrameOrder {
                requested: target_frame,
                current: self.clock.current_frame(),
            });
        }
        let mut due_ids = Vec::new();
        for (track_id, action) in &self.pending_actions {
            if action.scheduled_frame <= target_frame {
                due_ids.push(*track_id);
            }
        }
        let mut fired = Vec::new();
        for track_id in due_ids {
            if let Some(action) = self.pending_actions.remove(&track_id) {
                let evt =
                    self.execute_track_command(track_id, action.command, action.scheduled_frame)?;
                fired.push(evt);
            }
        }
        self.clock.advance_to(target_frame)?;
        Ok(fired)
    }

    pub fn audit_integrity(&self) -> SessionAuditReport {
        let mut active_recording_tracks = 0_usize;
        let mut playing_tracks = 0_usize;
        let mut muted_tracks = 0_usize;
        let mut total_layers = 0_usize;
        let mut integrity_ok = true;
        let mut hash = 0xcbf29ce484222325_u64;

        for (track_id, track) in &self.tracks {
            hash = fnv1a_u64(hash, u64::from(*track_id));
            hash = fnv1a_u64(hash, track.layer_count() as u64);
            total_layers = total_layers.saturating_add(track.layer_count());
            if track.state().is_active_capture() {
                active_recording_tracks += 1;
            }
            if track.state() == LooperState::Playing {
                playing_tracks += 1;
            }
            if track.state() == LooperState::Muted {
                muted_tracks += 1;
                if !self.muted_track_ids.contains(track_id) {
                    integrity_ok = false;
                }
            } else if self.muted_track_ids.contains(track_id) {
                integrity_ok = false;
            }
            for layer in track.layers() {
                hash = fnv1a_u64(hash, layer.fingerprint);
            }
        }

        if let Some(master_id) = self.master_track_id {
            match self.tracks.get(&master_id) {
                Some(track) if track.is_master_tempo_source() => {}
                _ => integrity_ok = false,
            }
        }

        if muted_tracks != self.muted_track_ids.len() {
            integrity_ok = false;
        }

        SessionAuditReport {
            track_count: self.tracks.len(),
            active_recording_tracks,
            playing_tracks,
            muted_tracks,
            pending_action_count: self.pending_actions.len(),
            master_track_id: self.master_track_id,
            total_layers,
            integrity_ok,
            checksum: hash,
        }
    }

    fn execute_track_command(
        &mut self,
        track_id: u32,
        command: LooperCommand,
        frame: u64,
    ) -> Result<TransitionEvent, LooperSpecError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(LooperSpecError::TrackNotFound(track_id))?;
        let evt = track.apply_command(command, frame)?;

        match evt.to {
            LooperState::Muted => {
                self.muted_track_ids.insert(track_id);
            }
            _ => {
                self.muted_track_ids.remove(&track_id);
            }
        }

        if evt.to == LooperState::Empty && self.master_track_id == Some(track_id) {
            self.master_track_id = None;
        }

        if evt.from == LooperState::Recording
            && matches!(
                evt.to,
                LooperState::Playing | LooperState::Stopped | LooperState::Overdubbing
            )
            && let Some(loop_len) = self
                .tracks
                .get(&track_id)
                .and_then(LooperTrack::loop_length_frames)
        {
            self.maybe_sync_tempo_from_first_track(track_id, loop_len)?;
        }

        self.events.push(evt);
        Ok(evt)
    }

    fn maybe_sync_tempo_from_first_track(
        &mut self,
        track_id: u32,
        loop_frames: u64,
    ) -> Result<(), LooperSpecError> {
        if self.master_track_id.is_some() {
            return Ok(());
        }
        if let TempoSyncPolicy::SyncFromFirstTrack {
            min_bpm,
            max_bpm,
            target_bars,
        } = self.tempo_sync_policy
        {
            let sync = derive_bpm_from_first_track(
                loop_frames,
                self.clock.sample_rate_hz(),
                self.clock.time_signature(),
                min_bpm,
                max_bpm,
                target_bars,
            )?;
            self.clock.set_bpm(sync.derived_bpm)?;
            self.master_track_id = Some(track_id);
            self.last_tempo_sync = Some(sync);
            if let Some(track) = self.tracks.get_mut(&track_id) {
                track.is_master_tempo_source = true;
            }
        }
        Ok(())
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), LooperSpecError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(LooperSpecError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn validate_bpm(bpm: f64) -> Result<(), LooperSpecError> {
    if !bpm.is_finite() || !(20.0..=400.0).contains(&bpm) {
        return Err(LooperSpecError::InvalidBpm(bpm.to_bits()));
    }
    Ok(())
}

fn validate_feedback_ratio(ratio: f64) -> Result<(), LooperSpecError> {
    if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
        return Err(LooperSpecError::InvalidFeedbackRatio(ratio.to_bits()));
    }
    Ok(())
}

fn validate_gain_db(gain_db: f64) -> Result<(), LooperSpecError> {
    if !gain_db.is_finite() || !(-96.0..=12.0).contains(&gain_db) {
        return Err(LooperSpecError::InvalidGainDb(gain_db.to_bits()));
    }
    Ok(())
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn compute_layer_fingerprint(
    layer_id: u64,
    created_frame: u64,
    start_frame: u64,
    length_frames: u64,
    gain_db: f64,
    feedback_ratio: f64,
    is_overdub: bool,
) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    hash = fnv1a_u64(hash, layer_id);
    hash = fnv1a_u64(hash, created_frame);
    hash = fnv1a_u64(hash, start_frame);
    hash = fnv1a_u64(hash, length_frames);
    hash = fnv1a_u64(hash, gain_db.to_bits());
    hash = fnv1a_u64(hash, feedback_ratio.to_bits());
    hash = fnv1a_u64(hash, u64::from(u8::from(is_overdub)));
    hash
}

#[cfg(test)]
mod tests;
