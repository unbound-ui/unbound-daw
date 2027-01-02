use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

fn fnv1a_basis() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0000_0100_0000_01b3
}

fn fnv1a_push_bytes(hash: &mut u64, bytes: &[u8]) {
    let prime = fnv1a_prime();
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_push_u64(hash: &mut u64, value: u64) {
    fnv1a_push_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_push_u32(hash: &mut u64, value: u32) {
    fnv1a_push_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_push_bool(hash: &mut u64, value: bool) {
    fnv1a_push_bytes(hash, &[u8::from(value)]);
}

fn fnv1a_push_str(hash: &mut u64, value: &str) {
    fnv1a_push_u64(hash, value.len() as u64);
    fnv1a_push_bytes(hash, value.as_bytes());
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchedulerError {
    InvalidSampleRate(u32),
    InvalidTempoBpm(String),
    InvalidTimeSignature(u8, u8),
    InvalidBlockSize(usize),
    InvalidPunchRange(u64, u64),
    CrossfadeTooLong(u64, u64),
    MissingPunchRange,
    InvalidLoopRange(u64, u64),
    StopBeforeStart(u64, u64),
    DuplicateTrackId(String),
    EmptyTrackId,
    EmptyPresetName,
    DuplicatePresetName(String),
    PresetNotFound(String),
    InvalidLatency(u64),
    InvalidPreRollDuration(String),
    InvalidPostRollDuration(String),
    CountInTooLarge(u32),
    NoArmedTracksForRecord,
    UnorderedTempoSegments,
    EmptyTempoMap,
}

impl fmt::Display for SchedulerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率非法：{rate} Hz，仅支持 8000 至 384000 Hz")
            }
            Self::InvalidTempoBpm(detail) => {
                write!(f, "速度值非法：{detail}，仅支持 20.0 至 999.0 BPM")
            }
            Self::InvalidTimeSignature(num, den) => {
                write!(
                    f,
                    "拍号非法：{num}/{den}，分子须为 1..=32，分母须为 2 的幂（1..=32）"
                )
            }
            Self::InvalidBlockSize(size) => {
                write!(f, "音频块大小非法：{size}，须为 1 至 65536 帧")
            }
            Self::InvalidPunchRange(punch_in, punch_out) => {
                write!(
                    f,
                    "自动穿插录区间非法：入点 {punch_in} 必须小于出点 {punch_out}"
                )
            }
            Self::CrossfadeTooLong(cf_total, span) => {
                write!(f, "穿插录淡变总长度 {cf_total} 超过区间跨度 {span}")
            }
            Self::MissingPunchRange => {
                write!(f, "当前穿插录模式必须显式提供穿插录区间")
            }
            Self::InvalidLoopRange(loop_start, loop_end) => {
                write!(f, "循环区间非法：起点 {loop_start} 必须小于终点 {loop_end}")
            }
            Self::StopBeforeStart(start, stop) => {
                write!(f, "停止位置 {stop} 早于起始位置 {start}")
            }
            Self::DuplicateTrackId(id) => {
                write!(f, "轨道标识重复：{id}")
            }
            Self::EmptyTrackId => {
                write!(f, "轨道标识不能为空")
            }
            Self::EmptyPresetName => {
                write!(f, "调度预设名称不能为空")
            }
            Self::DuplicatePresetName(name) => {
                write!(f, "调度预设名称已存在：{name}")
            }
            Self::PresetNotFound(name) => {
                write!(f, "未找到指定的调度预设：{name}")
            }
            Self::InvalidLatency(latency) => {
                write!(f, "轨道输入延迟过大：{latency} 采样，超出上限")
            }
            Self::InvalidPreRollDuration(detail) => {
                write!(f, "预卷时长参数非法：{detail}")
            }
            Self::InvalidPostRollDuration(detail) => {
                write!(f, "后卷时长参数非法：{detail}")
            }
            Self::CountInTooLarge(bars) => {
                write!(f, "预备拍小节数过大：{bars}，仅支持 0 至 16 小节")
            }
            Self::NoArmedTracksForRecord => {
                write!(f, "启用录音调度时至少需要一条处于布防状态的轨道")
            }
            Self::UnorderedTempoSegments => {
                write!(f, "速度图段落必须按起始采样位置严格递增排列")
            }
            Self::EmptyTempoMap => {
                write!(f, "速度图至少需要包含一个有效段落")
            }
        }
    }
}

impl std::error::Error for SchedulerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SchedulerError> {
        let valid_num = (1..=32).contains(&numerator);
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_num || !valid_den {
            return Err(SchedulerError::InvalidTimeSignature(numerator, denominator));
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_time() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn beats_per_bar(&self) -> u32 {
        u32::from(self.numerator)
    }

    pub fn beat_unit_quarter_ratio(&self) -> f64 {
        4.0 / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSegment {
    pub start_sample: u64,
    pub bpm: f64,
    pub time_signature: TimeSignature,
}

impl TempoSegment {
    pub fn new(
        start_sample: u64,
        bpm: f64,
        time_signature: TimeSignature,
    ) -> Result<Self, SchedulerError> {
        if !bpm.is_finite() || !(20.0..=999.0).contains(&bpm) {
            return Err(SchedulerError::InvalidTempoBpm(format!("{bpm}")));
        }
        Ok(Self {
            start_sample,
            bpm,
            time_signature,
        })
    }

    pub fn samples_per_beat(&self, sample_rate_hz: u32) -> f64 {
        let quarter_samples = (f64::from(sample_rate_hz) * 60.0) / self.bpm;
        quarter_samples * self.time_signature.beat_unit_quarter_ratio()
    }

    pub fn samples_per_bar(&self, sample_rate_hz: u32) -> f64 {
        self.samples_per_beat(sample_rate_hz) * f64::from(self.time_signature.beats_per_bar())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    sample_rate_hz: u32,
    segments: Vec<TempoSegment>,
}

impl TempoMap {
    pub fn new(sample_rate_hz: u32, segments: Vec<TempoSegment>) -> Result<Self, SchedulerError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(SchedulerError::InvalidSampleRate(sample_rate_hz));
        }
        if segments.is_empty() {
            return Err(SchedulerError::EmptyTempoMap);
        }
        for seg in &segments {
            if !seg.bpm.is_finite() || !(20.0..=999.0).contains(&seg.bpm) {
                return Err(SchedulerError::InvalidTempoBpm(format!("{}", seg.bpm)));
            }
        }
        for pair in segments.windows(2) {
            if pair[1].start_sample <= pair[0].start_sample {
                return Err(SchedulerError::UnorderedTempoSegments);
            }
        }
        Ok(Self {
            sample_rate_hz,
            segments,
        })
    }

    pub fn constant(
        sample_rate_hz: u32,
        bpm: f64,
        time_signature: TimeSignature,
    ) -> Result<Self, SchedulerError> {
        let seg = TempoSegment::new(0, bpm, time_signature)?;
        Self::new(sample_rate_hz, vec![seg])
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn segment_at(&self, sample_pos: u64) -> TempoSegment {
        let mut chosen = self.segments[0];
        for seg in &self.segments {
            if seg.start_sample <= sample_pos {
                chosen = *seg;
            } else {
                break;
            }
        }
        chosen
    }

    pub fn samples_for_beats(&self, anchor_sample: u64, beats: u32) -> u64 {
        let seg = self.segment_at(anchor_sample);
        let raw = seg.samples_per_beat(self.sample_rate_hz) * f64::from(beats);
        if raw.is_finite() && raw >= 0.0 {
            raw.round() as u64
        } else {
            0
        }
    }

    pub fn samples_for_bars(&self, anchor_sample: u64, bars: u32) -> u64 {
        let seg = self.segment_at(anchor_sample);
        let raw = seg.samples_per_bar(self.sample_rate_hz) * f64::from(bars);
        if raw.is_finite() && raw >= 0.0 {
            raw.round() as u64
        } else {
            0
        }
    }

    pub fn samples_for_seconds(&self, seconds: f64) -> Result<u64, SchedulerError> {
        if !seconds.is_finite() || seconds < 0.0 || seconds > 3600.0 {
            return Err(SchedulerError::InvalidPreRollDuration(format!(
                "{seconds} 秒"
            )));
        }
        Ok((seconds * f64::from(self.sample_rate_hz)).round() as u64)
    }

    pub fn hash_into(&self, hash: &mut u64) {
        fnv1a_push_u32(hash, self.sample_rate_hz);
        fnv1a_push_u64(hash, self.segments.len() as u64);
        for seg in &self.segments {
            fnv1a_push_u64(hash, seg.start_sample);
            fnv1a_push_u64(hash, seg.bpm.to_bits());
            fnv1a_push_bytes(
                hash,
                &[seg.time_signature.numerator, seg.time_signature.denominator],
            );
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PreRollMode {
    Disabled,
    Bars(u32),
    Beats(u32),
    Samples(u64),
    Seconds(f64),
}

impl PreRollMode {
    pub fn resolve_samples(
        &self,
        tempo_map: &TempoMap,
        anchor_sample: u64,
    ) -> Result<u64, SchedulerError> {
        match *self {
            Self::Disabled => Ok(0),
            Self::Bars(bars) => {
                if bars > 64 {
                    return Err(SchedulerError::InvalidPreRollDuration(format!(
                        "{bars} 小节"
                    )));
                }
                Ok(tempo_map.samples_for_bars(anchor_sample, bars))
            }
            Self::Beats(beats) => {
                if beats > 512 {
                    return Err(SchedulerError::InvalidPreRollDuration(format!(
                        "{beats} 拍"
                    )));
                }
                Ok(tempo_map.samples_for_beats(anchor_sample, beats))
            }
            Self::Samples(samples) => {
                let max_samples = u64::from(tempo_map.sample_rate_hz()) * 600;
                if samples > max_samples {
                    return Err(SchedulerError::InvalidPreRollDuration(format!(
                        "{samples} 采样"
                    )));
                }
                Ok(samples)
            }
            Self::Seconds(seconds) => {
                if !seconds.is_finite() || !(0.0..=600.0).contains(&seconds) {
                    return Err(SchedulerError::InvalidPreRollDuration(format!(
                        "{seconds} 秒"
                    )));
                }
                Ok((seconds * f64::from(tempo_map.sample_rate_hz())).round() as u64)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PostRollMode {
    Disabled,
    Bars(u32),
    Beats(u32),
    Samples(u64),
    Seconds(f64),
}

impl PostRollMode {
    pub fn resolve_samples(
        &self,
        tempo_map: &TempoMap,
        anchor_sample: u64,
    ) -> Result<u64, SchedulerError> {
        match *self {
            Self::Disabled => Ok(0),
            Self::Bars(bars) => {
                if bars > 64 {
                    return Err(SchedulerError::InvalidPostRollDuration(format!(
                        "{bars} 小节"
                    )));
                }
                Ok(tempo_map.samples_for_bars(anchor_sample, bars))
            }
            Self::Beats(beats) => {
                if beats > 512 {
                    return Err(SchedulerError::InvalidPostRollDuration(format!(
                        "{beats} 拍"
                    )));
                }
                Ok(tempo_map.samples_for_beats(anchor_sample, beats))
            }
            Self::Samples(samples) => {
                let max_samples = u64::from(tempo_map.sample_rate_hz()) * 600;
                if samples > max_samples {
                    return Err(SchedulerError::InvalidPostRollDuration(format!(
                        "{samples} 采样"
                    )));
                }
                Ok(samples)
            }
            Self::Seconds(seconds) => {
                if !seconds.is_finite() || !(0.0..=600.0).contains(&seconds) {
                    return Err(SchedulerError::InvalidPostRollDuration(format!(
                        "{seconds} 秒"
                    )));
                }
                Ok((seconds * f64::from(tempo_map.sample_rate_hz())).round() as u64)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountInMode {
    Disabled,
    OnlyWhenRecording,
    AlwaysOnPlay,
    AdaptiveToPunch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountInPattern {
    StandardAccent,
    Uniform,
    SubdividedEighths,
    DoubleAccent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PunchMode {
    Disabled,
    ManualRange,
    LoopAutoPunch,
    QuickPunch,
    PrePostRollPunch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchRange {
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub crossfade_in_samples: u64,
    pub crossfade_out_samples: u64,
}

impl PunchRange {
    pub fn new(
        punch_in_sample: u64,
        punch_out_sample: u64,
        crossfade_in_samples: u64,
        crossfade_out_samples: u64,
    ) -> Result<Self, SchedulerError> {
        if punch_in_sample >= punch_out_sample {
            return Err(SchedulerError::InvalidPunchRange(
                punch_in_sample,
                punch_out_sample,
            ));
        }
        let span = punch_out_sample.saturating_sub(punch_in_sample);
        let cf_total = crossfade_in_samples.saturating_add(crossfade_out_samples);
        if cf_total > span {
            return Err(SchedulerError::CrossfadeTooLong(cf_total, span));
        }
        Ok(Self {
            punch_in_sample,
            punch_out_sample,
            crossfade_in_samples,
            crossfade_out_samples,
        })
    }

    pub fn span_samples(&self) -> u64 {
        self.punch_out_sample.saturating_sub(self.punch_in_sample)
    }

    pub fn contains(&self, sample_pos: u64) -> bool {
        sample_pos >= self.punch_in_sample && sample_pos < self.punch_out_sample
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackMonitorMode {
    Off,
    Auto,
    InputOnly,
    TapeStyle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmedTrackState {
    pub track_id: String,
    pub armed: bool,
    pub monitor_mode: TrackMonitorMode,
    pub latency_samples: u64,
    pub allow_punch_override: bool,
}

impl ArmedTrackState {
    pub fn new(
        track_id: impl Into<String>,
        armed: bool,
        monitor_mode: TrackMonitorMode,
        latency_samples: u64,
        allow_punch_override: bool,
        sample_rate_hz: u32,
    ) -> Result<Self, SchedulerError> {
        let id = track_id.into();
        if id.trim().is_empty() {
            return Err(SchedulerError::EmptyTrackId);
        }
        let max_latency = u64::from(sample_rate_hz).saturating_mul(2);
        if latency_samples > max_latency {
            return Err(SchedulerError::InvalidLatency(latency_samples));
        }
        Ok(Self {
            track_id: id,
            armed,
            monitor_mode,
            latency_samples,
            allow_punch_override,
        })
    }

    pub fn is_monitoring_active(&self, phase: SchedulerPhase) -> bool {
        if !self.armed {
            return matches!(self.monitor_mode, TrackMonitorMode::InputOnly);
        }
        match self.monitor_mode {
            TrackMonitorMode::Off => false,
            TrackMonitorMode::InputOnly => true,
            TrackMonitorMode::Auto => matches!(
                phase,
                SchedulerPhase::CountIn
                    | SchedulerPhase::PreRoll
                    | SchedulerPhase::RecordingArmedWaiting
                    | SchedulerPhase::PunchInRecording
                    | SchedulerPhase::PostRoll
            ),
            TrackMonitorMode::TapeStyle => matches!(
                phase,
                SchedulerPhase::Stopped
                    | SchedulerPhase::CountIn
                    | SchedulerPhase::RecordingArmedWaiting
                    | SchedulerPhase::PunchInRecording
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SchedulerPhase {
    Stopped,
    CountIn,
    PreRoll,
    Playing,
    RecordingArmedWaiting,
    PunchInRecording,
    PostRoll,
    LoopWrapping,
}

impl SchedulerPhase {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::CountIn => "预备拍",
            Self::PreRoll => "预卷",
            Self::Playing => "播放中",
            Self::RecordingArmedWaiting => "录音待穿入",
            Self::PunchInRecording => "穿插录音中",
            Self::PostRoll => "后卷",
            Self::LoopWrapping => "循环回绕",
        }
    }

    pub fn code(&self) -> u32 {
        match self {
            Self::Stopped => 0,
            Self::CountIn => 1,
            Self::PreRoll => 2,
            Self::Playing => 3,
            Self::RecordingArmedWaiting => 4,
            Self::PunchInRecording => 5,
            Self::PostRoll => 6,
            Self::LoopWrapping => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetronomeEvent {
    pub offset_from_timeline_start: u64,
    pub bar_index: u32,
    pub beat_index: u32,
    pub is_accent: bool,
    pub is_subdivision: bool,
    pub phase: SchedulerPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseSegment {
    pub start_sample: u64,
    pub end_sample: u64,
    pub phase: SchedulerPhase,
}

impl PhaseSegment {
    pub fn duration_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportRequest {
    pub record_enabled: bool,
    pub start_sample: u64,
    pub stop_sample: Option<u64>,
    pub loop_range: Option<(u64, u64)>,
    pub preroll: PreRollMode,
    pub count_in_bars: u32,
    pub count_in_mode: CountInMode,
    pub count_in_pattern: CountInPattern,
    pub punch_mode: PunchMode,
    pub punch_range: Option<PunchRange>,
    pub post_roll: PostRollMode,
    pub preroll_from_punch_in: bool,
    pub compensate_input_latency: bool,
    pub metronome_during_preroll: bool,
}

impl Default for TransportRequest {
    fn default() -> Self {
        Self {
            record_enabled: false,
            start_sample: 0,
            stop_sample: None,
            loop_range: None,
            preroll: PreRollMode::Disabled,
            count_in_bars: 1,
            count_in_mode: CountInMode::OnlyWhenRecording,
            count_in_pattern: CountInPattern::StandardAccent,
            punch_mode: PunchMode::Disabled,
            punch_range: None,
            post_roll: PostRollMode::Disabled,
            preroll_from_punch_in: false,
            compensate_input_latency: true,
            metronome_during_preroll: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchedulerCommand {
    MetronomeClick {
        offset_in_block: usize,
        is_accent: bool,
        is_subdivision: bool,
        bar_index: u32,
        beat_index: u32,
        phase: SchedulerPhase,
    },
    PhaseTransition {
        offset_in_block: usize,
        from: SchedulerPhase,
        to: SchedulerPhase,
    },
    StartRecording {
        offset_in_block: usize,
        crossfade_in_samples: u64,
        latency_compensated_samples: u64,
    },
    StopRecording {
        offset_in_block: usize,
        crossfade_out_samples: u64,
    },
    UpdateTrackMonitor {
        offset_in_block: usize,
        track_id: String,
        monitoring_active: bool,
    },
    LoopJump {
        offset_in_block: usize,
        target_sample: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditIssue {
    pub severity_code: u8,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleAuditReport {
    pub passed: bool,
    pub warning_count: usize,
    pub error_count: usize,
    pub issues: Vec<AuditIssue>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SchedulePlan {
    pub sample_rate_hz: u32,
    pub record_enabled: bool,
    pub punch_mode: PunchMode,
    pub timeline_start_sample: u64,
    pub playback_anchor_sample: u64,
    pub count_in_samples: u64,
    pub preroll_samples: u64,
    pub post_roll_samples: u64,
    pub record_start_sample: Option<u64>,
    pub record_end_sample: Option<u64>,
    pub record_capture_start_sample: Option<u64>,
    pub timeline_end_sample: Option<u64>,
    pub effective_punch_range: Option<PunchRange>,
    pub loop_range: Option<(u64, u64)>,
    pub max_track_latency_samples: u64,
    pub phase_segments: Vec<PhaseSegment>,
    pub metronome_events: Vec<MetronomeEvent>,
    pub tracks: BTreeMap<String, ArmedTrackState>,
    pub fingerprint_fnv1a64: u64,
}

impl SchedulePlan {
    pub fn phase_at(&self, sample_pos: u64) -> SchedulerPhase {
        for seg in &self.phase_segments {
            if sample_pos >= seg.start_sample && sample_pos < seg.end_sample {
                return seg.phase;
            }
        }
        SchedulerPhase::Stopped
    }

    pub fn active_monitoring_tracks(&self, sample_pos: u64) -> BTreeSet<String> {
        let phase = self.phase_at(sample_pos);
        let mut out = BTreeSet::new();
        for (id, track) in &self.tracks {
            if track.is_monitoring_active(phase) {
                out.insert(id.clone());
            }
        }
        out
    }

    pub fn slice_block(
        &self,
        block_start_sample: u64,
        block_size: usize,
    ) -> Result<Vec<SchedulerCommand>, SchedulerError> {
        if block_size == 0 || block_size > 65_536 {
            return Err(SchedulerError::InvalidBlockSize(block_size));
        }
        let block_end_sample = block_start_sample.saturating_add(block_size as u64);
        let mut commands = Vec::new();

        for (idx, seg) in self.phase_segments.iter().enumerate() {
            if seg.start_sample >= block_start_sample && seg.start_sample < block_end_sample {
                let offset = (seg.start_sample - block_start_sample) as usize;
                let from = if idx == 0 {
                    SchedulerPhase::Stopped
                } else {
                    self.phase_segments[idx - 1].phase
                };
                commands.push(SchedulerCommand::PhaseTransition {
                    offset_in_block: offset,
                    from,
                    to: seg.phase,
                });
                for (track_id, track) in &self.tracks {
                    let before = track.is_monitoring_active(from);
                    let after = track.is_monitoring_active(seg.phase);
                    if before != after {
                        commands.push(SchedulerCommand::UpdateTrackMonitor {
                            offset_in_block: offset,
                            track_id: track_id.clone(),
                            monitoring_active: after,
                        });
                    }
                }
            }
        }

        let origin = self.timeline_start_sample;
        for ev in &self.metronome_events {
            let abs_pos = origin.saturating_add(ev.offset_from_timeline_start);
            if abs_pos >= block_start_sample && abs_pos < block_end_sample {
                commands.push(SchedulerCommand::MetronomeClick {
                    offset_in_block: (abs_pos - block_start_sample) as usize,
                    is_accent: ev.is_accent,
                    is_subdivision: ev.is_subdivision,
                    bar_index: ev.bar_index,
                    beat_index: ev.beat_index,
                    phase: ev.phase,
                });
            }
        }

        if let Some(capture_start) = self.record_capture_start_sample {
            if capture_start >= block_start_sample && capture_start < block_end_sample {
                let cf_in = self
                    .effective_punch_range
                    .map_or(0, |r| r.crossfade_in_samples);
                let compensated = self
                    .record_start_sample
                    .map_or(0, |s| s.saturating_sub(capture_start));
                commands.push(SchedulerCommand::StartRecording {
                    offset_in_block: (capture_start - block_start_sample) as usize,
                    crossfade_in_samples: cf_in,
                    latency_compensated_samples: compensated,
                });
            }
        }

        if let Some(rec_end) = self.record_end_sample {
            if rec_end >= block_start_sample && rec_end < block_end_sample {
                let cf_out = self
                    .effective_punch_range
                    .map_or(0, |r| r.crossfade_out_samples);
                commands.push(SchedulerCommand::StopRecording {
                    offset_in_block: (rec_end - block_start_sample) as usize,
                    crossfade_out_samples: cf_out,
                });
            }
        }

        if let Some((loop_start, loop_end)) = self.loop_range {
            if loop_end >= block_start_sample && loop_end < block_end_sample {
                commands.push(SchedulerCommand::LoopJump {
                    offset_in_block: (loop_end - block_start_sample) as usize,
                    target_sample: loop_start,
                });
            }
        }

        commands.sort_by_key(|cmd| match cmd {
            SchedulerCommand::PhaseTransition {
                offset_in_block, ..
            } => (*offset_in_block, 0u8),
            SchedulerCommand::UpdateTrackMonitor {
                offset_in_block, ..
            } => (*offset_in_block, 1u8),
            SchedulerCommand::StartRecording {
                offset_in_block, ..
            } => (*offset_in_block, 2u8),
            SchedulerCommand::MetronomeClick {
                offset_in_block, ..
            } => (*offset_in_block, 3u8),
            SchedulerCommand::StopRecording {
                offset_in_block, ..
            } => (*offset_in_block, 4u8),
            SchedulerCommand::LoopJump {
                offset_in_block, ..
            } => (*offset_in_block, 5u8),
        });

        Ok(commands)
    }

    pub fn audit(&self) -> ScheduleAuditReport {
        let mut issues = Vec::new();
        let mut warning_count = 0usize;
        let mut error_count = 0usize;

        for seg in &self.phase_segments {
            if seg.end_sample <= seg.start_sample {
                error_count += 1;
                issues.push(AuditIssue {
                    severity_code: 2,
                    message_zh: format!(
                        "发现零长度或倒置阶段：{}（起点 {}，终点 {}）",
                        seg.phase.label_zh(),
                        seg.start_sample,
                        seg.end_sample
                    ),
                });
            }
        }

        for pair in self.phase_segments.windows(2) {
            if pair[1].start_sample < pair[0].end_sample {
                error_count += 1;
                issues.push(AuditIssue {
                    severity_code: 2,
                    message_zh: format!(
                        "阶段区间重叠：{} 结束于 {}，但 {} 开始于 {}",
                        pair[0].phase.label_zh(),
                        pair[0].end_sample,
                        pair[1].phase.label_zh(),
                        pair[1].start_sample
                    ),
                });
            }
        }

        let armed_count = self.tracks.values().filter(|t| t.armed).count();
        if self.record_enabled && armed_count == 0 {
            warning_count += 1;
            issues.push(AuditIssue {
                severity_code: 1,
                message_zh: "已启用录音但当前无布防轨道".to_string(),
            });
        }

        if let Some(punch) = self.effective_punch_range {
            if punch.crossfade_in_samples + punch.crossfade_out_samples > punch.span_samples() {
                error_count += 1;
                issues.push(AuditIssue {
                    severity_code: 2,
                    message_zh: "穿插录淡入淡出总长度超过穿插录区间长度".to_string(),
                });
            }
        }

        if self.max_track_latency_samples
            > self.preroll_samples.saturating_add(self.count_in_samples)
            && self.max_track_latency_samples > 0
            && self.record_enabled
        {
            warning_count += 1;
            issues.push(AuditIssue {
                severity_code: 1,
                message_zh: format!(
                    "最大轨道输入延迟 {} 采样大于预备拍与预卷总长度 {} 采样，录音起始补偿可能被截断至时间轴起点",
                    self.max_track_latency_samples,
                    self.preroll_samples.saturating_add(self.count_in_samples)
                ),
            });
        }

        ScheduleAuditReport {
            passed: error_count == 0,
            warning_count,
            error_count,
            issues,
            fingerprint_fnv1a64: self.fingerprint_fnv1a64,
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "走带调度摘要：采样率={} Hz，录音={}，穿插模式={:?}",
            self.sample_rate_hz,
            if self.record_enabled {
                "启用"
            } else {
                "关闭"
            },
            self.punch_mode
        ));
        lines.push(format!(
            "时间轴起点={}，锚点={}，预备拍={} 采样，预卷={} 采样，后卷={} 采样",
            self.timeline_start_sample,
            self.playback_anchor_sample,
            self.count_in_samples,
            self.preroll_samples,
            self.post_roll_samples
        ));
        if let (Some(rs), Some(re)) = (self.record_start_sample, self.record_end_sample) {
            lines.push(format!(
                "录音区间=[{rs}, {re})，捕获起点={:?}",
                self.record_capture_start_sample
            ));
        }
        lines.push(format!(
            "阶段数={}，节拍事件数={}，轨道数={}，指纹=0x{:016x}",
            self.phase_segments.len(),
            self.metronome_events.len(),
            self.tracks.len(),
            self.fingerprint_fnv1a64
        ));
        lines.join("\n")
    }
}

fn should_enable_count_in(request: &TransportRequest) -> bool {
    if request.count_in_bars == 0 {
        return false;
    }
    match request.count_in_mode {
        CountInMode::Disabled => false,
        CountInMode::OnlyWhenRecording => request.record_enabled,
        CountInMode::AlwaysOnPlay => true,
        CountInMode::AdaptiveToPunch => {
            request.record_enabled
                && matches!(
                    request.punch_mode,
                    PunchMode::Disabled | PunchMode::QuickPunch
                )
        }
    }
}

fn build_metronome_events(
    tempo_map: &TempoMap,
    timeline_start_sample: u64,
    phase_start_sample: u64,
    duration_samples: u64,
    pattern: CountInPattern,
    phase: SchedulerPhase,
) -> Vec<MetronomeEvent> {
    let mut events = Vec::new();
    if duration_samples == 0 {
        return events;
    }
    let seg = tempo_map.segment_at(phase_start_sample);
    let spb = seg.samples_per_beat(tempo_map.sample_rate_hz());
    if !spb.is_finite() || spb < 1.0 {
        return events;
    }
    let beats_per_bar = seg.time_signature.beats_per_bar().max(1);
    let total_beats = (duration_samples as f64 / spb).floor() as u32;
    let phase_end = phase_start_sample.saturating_add(duration_samples);

    for beat_global in 0..=total_beats {
        let rel = (f64::from(beat_global) * spb).round() as u64;
        let abs_pos = phase_start_sample.saturating_add(rel);
        if abs_pos >= phase_end {
            break;
        }
        let bar_index = beat_global / beats_per_bar;
        let beat_index = beat_global % beats_per_bar;
        let is_accent = match pattern {
            CountInPattern::Uniform => false,
            CountInPattern::StandardAccent | CountInPattern::SubdividedEighths => beat_index == 0,
            CountInPattern::DoubleAccent => beat_index == 0 || beat_index == beats_per_bar / 2,
        };
        events.push(MetronomeEvent {
            offset_from_timeline_start: abs_pos.saturating_sub(timeline_start_sample),
            bar_index,
            beat_index,
            is_accent,
            is_subdivision: false,
            phase,
        });

        if matches!(pattern, CountInPattern::SubdividedEighths) {
            let sub_rel = ((f64::from(beat_global) + 0.5) * spb).round() as u64;
            let sub_abs = phase_start_sample.saturating_add(sub_rel);
            if sub_abs < phase_end {
                events.push(MetronomeEvent {
                    offset_from_timeline_start: sub_abs.saturating_sub(timeline_start_sample),
                    bar_index,
                    beat_index,
                    is_accent: false,
                    is_subdivision: true,
                    phase,
                });
            }
        }
    }
    events
}

fn compute_plan_fingerprint(
    tempo_map: &TempoMap,
    request: &TransportRequest,
    timeline_start_sample: u64,
    record_start_sample: Option<u64>,
    record_end_sample: Option<u64>,
    tracks: &BTreeMap<String, ArmedTrackState>,
    phase_segments: &[PhaseSegment],
) -> u64 {
    let mut hash = fnv1a_basis();
    tempo_map.hash_into(&mut hash);
    fnv1a_push_bool(&mut hash, request.record_enabled);
    fnv1a_push_u64(&mut hash, request.start_sample);
    fnv1a_push_u64(&mut hash, timeline_start_sample);
    fnv1a_push_u64(&mut hash, record_start_sample.unwrap_or(u64::MAX));
    fnv1a_push_u64(&mut hash, record_end_sample.unwrap_or(u64::MAX));
    fnv1a_push_u32(&mut hash, request.count_in_bars);
    fnv1a_push_u64(&mut hash, phase_segments.len() as u64);
    for seg in phase_segments {
        fnv1a_push_u64(&mut hash, seg.start_sample);
        fnv1a_push_u64(&mut hash, seg.end_sample);
        fnv1a_push_u32(&mut hash, seg.phase.code());
    }
    fnv1a_push_u64(&mut hash, tracks.len() as u64);
    for (id, track) in tracks {
        fnv1a_push_str(&mut hash, id);
        fnv1a_push_bool(&mut hash, track.armed);
        fnv1a_push_u64(&mut hash, track.latency_samples);
    }
    hash
}

pub fn build_schedule_plan(
    tempo_map: &TempoMap,
    request: &TransportRequest,
    tracks: &[ArmedTrackState],
) -> Result<SchedulePlan, SchedulerError> {
    if request.count_in_bars > 16 {
        return Err(SchedulerError::CountInTooLarge(request.count_in_bars));
    }

    if let Some((ls, le)) = request.loop_range {
        if ls >= le {
            return Err(SchedulerError::InvalidLoopRange(ls, le));
        }
    }

    if let Some(stop) = request.stop_sample {
        if stop <= request.start_sample {
            return Err(SchedulerError::StopBeforeStart(request.start_sample, stop));
        }
    }

    let mut track_map = BTreeMap::new();
    let mut max_latency = 0u64;
    let mut armed_count = 0usize;
    for t in tracks {
        if t.track_id.trim().is_empty() {
            return Err(SchedulerError::EmptyTrackId);
        }
        if track_map.contains_key(&t.track_id) {
            return Err(SchedulerError::DuplicateTrackId(t.track_id.clone()));
        }
        if t.armed {
            armed_count += 1;
            if t.latency_samples > max_latency {
                max_latency = t.latency_samples;
            }
        }
        track_map.insert(t.track_id.clone(), t.clone());
    }

    if request.record_enabled && armed_count == 0 {
        return Err(SchedulerError::NoArmedTracksForRecord);
    }

    let effective_punch = match request.punch_mode {
        PunchMode::Disabled => None,
        PunchMode::ManualRange | PunchMode::LoopAutoPunch | PunchMode::PrePostRollPunch => {
            let pr = request
                .punch_range
                .ok_or(SchedulerError::MissingPunchRange)?;
            let validated = PunchRange::new(
                pr.punch_in_sample,
                pr.punch_out_sample,
                pr.crossfade_in_samples,
                pr.crossfade_out_samples,
            )?;
            Some(validated)
        }
        PunchMode::QuickPunch => {
            if let Some(pr) = request.punch_range {
                Some(PunchRange::new(
                    pr.punch_in_sample,
                    pr.punch_out_sample,
                    pr.crossfade_in_samples,
                    pr.crossfade_out_samples,
                )?)
            } else {
                None
            }
        }
    };

    let playback_anchor = if request.preroll_from_punch_in {
        effective_punch.map_or(request.start_sample, |p| p.punch_in_sample)
    } else {
        request.start_sample
    };

    let preroll_samples = request
        .preroll
        .resolve_samples(tempo_map, playback_anchor)?;
    let post_roll_anchor = effective_punch
        .map_or(request.stop_sample.unwrap_or(playback_anchor), |p| {
            p.punch_out_sample
        });
    let post_roll_samples = request
        .post_roll
        .resolve_samples(tempo_map, post_roll_anchor)?;

    let preroll_start = playback_anchor.saturating_sub(preroll_samples);
    let count_in_enabled = should_enable_count_in(request);
    let count_in_samples = if count_in_enabled {
        tempo_map.samples_for_bars(preroll_start, request.count_in_bars)
    } else {
        0
    };
    let timeline_start_sample = preroll_start.saturating_sub(count_in_samples);

    let (record_start_sample, record_end_sample) = if request.record_enabled {
        if let Some(punch) = effective_punch {
            (Some(punch.punch_in_sample), Some(punch.punch_out_sample))
        } else {
            (Some(playback_anchor), request.stop_sample)
        }
    } else {
        (None, None)
    };

    let record_capture_start_sample = record_start_sample.map(|rs| {
        if request.compensate_input_latency {
            rs.saturating_sub(max_latency)
        } else {
            rs
        }
    });

    let timeline_end_sample = if let Some(stop) = request.stop_sample {
        Some(stop.saturating_add(post_roll_samples))
    } else if let Some(punch) = effective_punch {
        Some(punch.punch_out_sample.saturating_add(post_roll_samples))
    } else if let Some((_, loop_end)) = request.loop_range {
        Some(loop_end)
    } else {
        None
    };

    let mut phase_segments = Vec::new();
    let mut cursor = timeline_start_sample;

    if count_in_samples > 0 && preroll_start > cursor {
        phase_segments.push(PhaseSegment {
            start_sample: cursor,
            end_sample: preroll_start,
            phase: SchedulerPhase::CountIn,
        });
        cursor = preroll_start;
    }

    if preroll_samples > 0 && playback_anchor > cursor {
        phase_segments.push(PhaseSegment {
            start_sample: cursor,
            end_sample: playback_anchor,
            phase: SchedulerPhase::PreRoll,
        });
        cursor = playback_anchor;
    }

    if request.record_enabled {
        if let Some(punch) = effective_punch {
            if punch.punch_in_sample > cursor {
                phase_segments.push(PhaseSegment {
                    start_sample: cursor,
                    end_sample: punch.punch_in_sample,
                    phase: SchedulerPhase::RecordingArmedWaiting,
                });
                cursor = punch.punch_in_sample;
            }
            if punch.punch_out_sample > cursor {
                phase_segments.push(PhaseSegment {
                    start_sample: cursor,
                    end_sample: punch.punch_out_sample,
                    phase: SchedulerPhase::PunchInRecording,
                });
                cursor = punch.punch_out_sample;
            }
            if post_roll_samples > 0 {
                let end = cursor.saturating_add(post_roll_samples);
                phase_segments.push(PhaseSegment {
                    start_sample: cursor,
                    end_sample: end,
                    phase: SchedulerPhase::PostRoll,
                });
                cursor = end;
            }
        } else {
            let rec_end = timeline_end_sample
                .map(|e| e.saturating_sub(post_roll_samples))
                .unwrap_or_else(|| cursor.saturating_add(tempo_map.samples_for_bars(cursor, 4)));
            if rec_end > cursor {
                phase_segments.push(PhaseSegment {
                    start_sample: cursor,
                    end_sample: rec_end,
                    phase: SchedulerPhase::PunchInRecording,
                });
                cursor = rec_end;
            }
            if post_roll_samples > 0 {
                let end = cursor.saturating_add(post_roll_samples);
                phase_segments.push(PhaseSegment {
                    start_sample: cursor,
                    end_sample: end,
                    phase: SchedulerPhase::PostRoll,
                });
                cursor = end;
            }
        }
    } else {
        let play_end = timeline_end_sample
            .unwrap_or_else(|| cursor.saturating_add(tempo_map.samples_for_bars(cursor, 4)));
        if play_end > cursor {
            phase_segments.push(PhaseSegment {
                start_sample: cursor,
                end_sample: play_end,
                phase: SchedulerPhase::Playing,
            });
            cursor = play_end;
        }
    }

    if let Some((_, loop_end)) = request.loop_range {
        if loop_end == cursor {
            let wrap_marker = cursor.saturating_add(1);
            phase_segments.push(PhaseSegment {
                start_sample: cursor,
                end_sample: wrap_marker,
                phase: SchedulerPhase::LoopWrapping,
            });
        }
    }

    let mut metronome_events = Vec::new();
    if count_in_samples > 0 && preroll_start > timeline_start_sample {
        let mut ci_events = build_metronome_events(
            tempo_map,
            timeline_start_sample,
            timeline_start_sample,
            preroll_start.saturating_sub(timeline_start_sample),
            request.count_in_pattern,
            SchedulerPhase::CountIn,
        );
        metronome_events.append(&mut ci_events);
    }

    if request.metronome_during_preroll && preroll_samples > 0 && playback_anchor > preroll_start {
        let mut pr_events = build_metronome_events(
            tempo_map,
            timeline_start_sample,
            preroll_start,
            playback_anchor.saturating_sub(preroll_start),
            request.count_in_pattern,
            SchedulerPhase::PreRoll,
        );
        metronome_events.append(&mut pr_events);
    }

    let fingerprint_fnv1a64 = compute_plan_fingerprint(
        tempo_map,
        request,
        timeline_start_sample,
        record_start_sample,
        record_end_sample,
        &track_map,
        &phase_segments,
    );

    Ok(SchedulePlan {
        sample_rate_hz: tempo_map.sample_rate_hz(),
        record_enabled: request.record_enabled,
        punch_mode: request.punch_mode,
        timeline_start_sample,
        playback_anchor_sample: playback_anchor,
        count_in_samples,
        preroll_samples,
        post_roll_samples,
        record_start_sample,
        record_end_sample,
        record_capture_start_sample,
        timeline_end_sample,
        effective_punch_range: effective_punch,
        loop_range: request.loop_range,
        max_track_latency_samples: max_latency,
        phase_segments,
        metronome_events,
        tracks: track_map,
        fingerprint_fnv1a64,
    })
}

#[derive(Debug, Clone, Default)]
pub struct TransportSchedulerRegistry {
    presets: BTreeMap<String, SchedulePlan>,
    pinned: BTreeSet<String>,
}

impl TransportSchedulerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(
        &mut self,
        name: impl Into<String>,
        plan: SchedulePlan,
    ) -> Result<(), SchedulerError> {
        let key = name.into();
        if key.trim().is_empty() {
            return Err(SchedulerError::EmptyPresetName);
        }
        if self.presets.contains_key(&key) {
            return Err(SchedulerError::DuplicatePresetName(key));
        }
        self.presets.insert(key, plan);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&SchedulePlan, SchedulerError> {
        self.presets
            .get(name)
            .ok_or_else(|| SchedulerError::PresetNotFound(name.to_string()))
    }

    pub fn remove(&mut self, name: &str) -> Result<SchedulePlan, SchedulerError> {
        self.pinned.remove(name);
        self.presets
            .remove(name)
            .ok_or_else(|| SchedulerError::PresetNotFound(name.to_string()))
    }

    pub fn set_pinned(&mut self, name: &str, pinned: bool) -> Result<(), SchedulerError> {
        if !self.presets.contains_key(name) {
            return Err(SchedulerError::PresetNotFound(name.to_string()));
        }
        if pinned {
            self.pinned.insert(name.to_string());
        } else {
            self.pinned.remove(name);
        }
        Ok(())
    }

    pub fn preset_names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn pinned_names(&self) -> Vec<String> {
        self.pinned.iter().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }
}
