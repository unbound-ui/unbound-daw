use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_CROSSFADE_MS: f64 = 2.0;
const MAX_CROSSFADE_MS: f64 = 20.0;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_ZERO_CROSSING_WINDOW: u64 = 4_800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RollKind {
    PreRoll,
    PostRoll,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PunchSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempo {
        bpm: f64,
    },
    InvalidTimeSignature {
        beats_per_bar: u16,
        beat_unit: u16,
    },
    InvalidPunchRange {
        punch_in_sample: u64,
        punch_out_sample: u64,
    },
    InvalidRollDuration {
        kind: RollKind,
        reason: &'static str,
    },
    InvalidCrossfadeDuration {
        duration_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    CrossfadeExceedsPunchWindow {
        crossfade_samples: u64,
        punch_length_samples: u64,
    },
    InvalidZeroCrossingWindow {
        search_window_samples: u64,
        max_samples: u64,
    },
    InvalidMaxSnapshots,
    DuplicateTakeIndex {
        take_index: u32,
    },
    TakeNotFound {
        take_index: u32,
    },
    InvalidTakeSnapshot {
        take_index: u32,
        reason: &'static str,
    },
    Overflow {
        context: &'static str,
    },
}

impl fmt::Display for PunchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{} Hz，必须在 1 至 {} Hz 之间",
                    sample_rate_hz, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidTempo { bpm } => {
                write!(f, "速度值无效：{} BPM，必须为有限正数", bpm)
            }
            Self::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            } => {
                write!(
                    f,
                    "拍号无效：{}/{}，每小节拍数必须大于零且拍号单位须为 2 的幂",
                    beats_per_bar, beat_unit
                )
            }
            Self::InvalidPunchRange {
                punch_in_sample,
                punch_out_sample,
            } => {
                write!(
                    f,
                    "插录区间无效：切出点 {} 必须严格大于切入点 {}",
                    punch_out_sample, punch_in_sample
                )
            }
            Self::InvalidRollDuration { kind, reason } => {
                let label = match kind {
                    RollKind::PreRoll => "预卷",
                    RollKind::PostRoll => "后卷",
                };
                write!(f, "{}时长无效：{}", label, reason)
            }
            Self::InvalidCrossfadeDuration {
                duration_ms,
                min_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "淡变时长无效：{} ms，必须位于 {} 至 {} ms 区间内",
                    duration_ms, min_ms, max_ms
                )
            }
            Self::CrossfadeExceedsPunchWindow {
                crossfade_samples,
                punch_length_samples,
            } => {
                write!(
                    f,
                    "淡变采样长度 {} 超出插录窗口可用长度 {}",
                    crossfade_samples, punch_length_samples
                )
            }
            Self::InvalidZeroCrossingWindow {
                search_window_samples,
                max_samples,
            } => {
                write!(
                    f,
                    "零交叉搜索窗口无效：{} 采样点，不能超过 {} 采样点",
                    search_window_samples, max_samples
                )
            }
            Self::InvalidMaxSnapshots => {
                write!(f, "循环插录最大快照保留数必须大于零")
            }
            Self::DuplicateTakeIndex { take_index } => {
                write!(f, "循环插录版本序号重复：{}", take_index)
            }
            Self::TakeNotFound { take_index } => {
                write!(f, "未找到指定的循环插录版本快照：{}", take_index)
            }
            Self::InvalidTakeSnapshot { take_index, reason } => {
                write!(f, "版本快照 {} 无效：{}", take_index, reason)
            }
            Self::Overflow { context } => {
                write!(f, "计算溢出：{}", context)
            }
        }
    }
}

impl Error for PunchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RollDuration {
    Samples(u64),
    Bars(f64),
}

impl RollDuration {
    pub fn to_samples(
        self,
        kind: RollKind,
        grid: &MusicalTempoGrid,
    ) -> Result<u64, PunchSpecError> {
        match self {
            Self::Samples(samples) => Ok(samples),
            Self::Bars(bars) => {
                if !bars.is_finite() || bars < 0.0 {
                    return Err(PunchSpecError::InvalidRollDuration {
                        kind,
                        reason: "小节数必须为非负有限实数",
                    });
                }
                let raw = bars * grid.samples_per_bar();
                if !raw.is_finite() || raw < 0.0 || raw > (u64::MAX as f64) {
                    return Err(PunchSpecError::Overflow {
                        context: "小节换算采样点数超出范围",
                    });
                }
                Ok(raw.round() as u64)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicalTempoGrid {
    sample_rate_hz: u32,
    bpm: f64,
    beats_per_bar: u16,
    beat_unit: u16,
}

impl MusicalTempoGrid {
    pub fn new(
        sample_rate_hz: u32,
        bpm: f64,
        beats_per_bar: u16,
        beat_unit: u16,
    ) -> Result<Self, PunchSpecError> {
        if sample_rate_hz == 0 || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(PunchSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(PunchSpecError::InvalidTempo { bpm });
        }
        if beats_per_bar == 0 || beat_unit == 0 || !beat_unit.is_power_of_two() || beat_unit > 64 {
            return Err(PunchSpecError::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            });
        }
        Ok(Self {
            sample_rate_hz,
            bpm,
            beats_per_bar,
            beat_unit,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn beats_per_bar(&self) -> u16 {
        self.beats_per_bar
    }

    pub fn beat_unit(&self) -> u16 {
        self.beat_unit
    }

    pub fn samples_per_beat(&self) -> f64 {
        let quarter_scale = 4.0 / f64::from(self.beat_unit);
        (f64::from(self.sample_rate_hz) * 60.0 / self.bpm) * quarter_scale
    }

    pub fn samples_per_bar(&self) -> f64 {
        self.samples_per_beat() * f64::from(self.beats_per_bar)
    }

    pub fn ms_to_samples(&self, ms: f64) -> Result<u64, PunchSpecError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(PunchSpecError::InvalidCrossfadeDuration {
                duration_ms: ms,
                min_ms: MIN_CROSSFADE_MS,
                max_ms: MAX_CROSSFADE_MS,
            });
        }
        let value = (ms / 1000.0) * f64::from(self.sample_rate_hz);
        if !value.is_finite() || value > (u64::MAX as f64) {
            return Err(PunchSpecError::Overflow {
                context: "毫秒换算采样点数超出范围",
            });
        }
        Ok(value.round() as u64)
    }

    pub fn samples_to_ms(&self, samples: u64) -> f64 {
        (samples as f64) * 1000.0 / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PunchWindowSpec {
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub pre_roll: RollDuration,
    pub post_roll: RollDuration,
    pub timeline_end_sample: Option<u64>,
}

impl PunchWindowSpec {
    pub fn new(
        punch_in_sample: u64,
        punch_out_sample: u64,
        pre_roll: RollDuration,
        post_roll: RollDuration,
        timeline_end_sample: Option<u64>,
    ) -> Result<Self, PunchSpecError> {
        if punch_out_sample <= punch_in_sample {
            return Err(PunchSpecError::InvalidPunchRange {
                punch_in_sample,
                punch_out_sample,
            });
        }
        if let Some(end) = timeline_end_sample
            && punch_out_sample > end
        {
            return Err(PunchSpecError::InvalidPunchRange {
                punch_in_sample,
                punch_out_sample,
            });
        }
        Ok(Self {
            punch_in_sample,
            punch_out_sample,
            pre_roll,
            post_roll,
            timeline_end_sample,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollPhase {
    Idle,
    PreRoll,
    Recording,
    PostRoll,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedPunchTimeline {
    pub transport_start_sample: u64,
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub transport_end_sample: u64,
    pub requested_pre_roll_samples: u64,
    pub requested_post_roll_samples: u64,
    pub effective_pre_roll_samples: u64,
    pub effective_post_roll_samples: u64,
    pub pre_roll_clamped_to_zero: bool,
    pub post_roll_clamped_to_end: bool,
    pub punch_length_samples: u64,
}

impl ResolvedPunchTimeline {
    pub fn resolve(
        spec: &PunchWindowSpec,
        grid: &MusicalTempoGrid,
    ) -> Result<Self, PunchSpecError> {
        if spec.punch_out_sample <= spec.punch_in_sample {
            return Err(PunchSpecError::InvalidPunchRange {
                punch_in_sample: spec.punch_in_sample,
                punch_out_sample: spec.punch_out_sample,
            });
        }
        if let Some(limit) = spec.timeline_end_sample
            && spec.punch_out_sample > limit
        {
            return Err(PunchSpecError::InvalidPunchRange {
                punch_in_sample: spec.punch_in_sample,
                punch_out_sample: spec.punch_out_sample,
            });
        }

        let requested_pre_roll_samples = spec.pre_roll.to_samples(RollKind::PreRoll, grid)?;
        let requested_post_roll_samples = spec.post_roll.to_samples(RollKind::PostRoll, grid)?;

        let pre_roll_clamped_to_zero = requested_pre_roll_samples > spec.punch_in_sample;
        let transport_start_sample = spec
            .punch_in_sample
            .saturating_sub(requested_pre_roll_samples);
        let effective_pre_roll_samples =
            spec.punch_in_sample.saturating_sub(transport_start_sample);

        let raw_end = spec
            .punch_out_sample
            .checked_add(requested_post_roll_samples)
            .ok_or(PunchSpecError::Overflow {
                context: "后卷结束位置采样点溢出",
            })?;

        let (transport_end_sample, post_roll_clamped_to_end) = match spec.timeline_end_sample {
            Some(limit) if raw_end > limit => (limit, true),
            _ => (raw_end, false),
        };
        let effective_post_roll_samples =
            transport_end_sample.saturating_sub(spec.punch_out_sample);
        let punch_length_samples = spec.punch_out_sample.saturating_sub(spec.punch_in_sample);

        Ok(Self {
            transport_start_sample,
            punch_in_sample: spec.punch_in_sample,
            punch_out_sample: spec.punch_out_sample,
            transport_end_sample,
            requested_pre_roll_samples,
            requested_post_roll_samples,
            effective_pre_roll_samples,
            effective_post_roll_samples,
            pre_roll_clamped_to_zero,
            post_roll_clamped_to_end,
            punch_length_samples,
        })
    }

    pub fn phase_at(&self, sample: u64) -> RollPhase {
        if sample < self.transport_start_sample {
            RollPhase::Idle
        } else if sample < self.punch_in_sample {
            RollPhase::PreRoll
        } else if sample < self.punch_out_sample {
            RollPhase::Recording
        } else if sample < self.transport_end_sample {
            RollPhase::PostRoll
        } else {
            RollPhase::Stopped
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorMode {
    AutoInput,
    TapeMachine,
    InputOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorSignalSource {
    TrackPlayback,
    LiveInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorTransition {
    pub previous_phase: RollPhase,
    pub next_phase: RollPhase,
    pub previous_source: MonitorSignalSource,
    pub next_source: MonitorSignalSource,
    pub source_switched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorStateMachine {
    mode: MonitorMode,
    current_phase: RollPhase,
    current_source: MonitorSignalSource,
}

impl MonitorStateMachine {
    pub fn new(mode: MonitorMode) -> Self {
        let initial_source = match mode {
            MonitorMode::InputOnly => MonitorSignalSource::LiveInput,
            MonitorMode::AutoInput | MonitorMode::TapeMachine => MonitorSignalSource::TrackPlayback,
        };
        Self {
            mode,
            current_phase: RollPhase::Idle,
            current_source: initial_source,
        }
    }

    pub fn mode(&self) -> MonitorMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: MonitorMode) {
        self.mode = mode;
    }

    pub fn current_phase(&self) -> RollPhase {
        self.current_phase
    }

    pub fn current_source(&self) -> MonitorSignalSource {
        self.current_source
    }

    pub fn resolve_source(
        mode: MonitorMode,
        is_rolling: bool,
        is_record_armed: bool,
        in_punch_window: bool,
        is_input_forced: bool,
    ) -> MonitorSignalSource {
        if is_input_forced {
            return MonitorSignalSource::LiveInput;
        }
        match mode {
            MonitorMode::InputOnly => MonitorSignalSource::LiveInput,
            MonitorMode::AutoInput => {
                if !is_rolling && is_record_armed {
                    MonitorSignalSource::LiveInput
                } else if is_rolling && is_record_armed && in_punch_window {
                    MonitorSignalSource::LiveInput
                } else {
                    MonitorSignalSource::TrackPlayback
                }
            }
            MonitorMode::TapeMachine => {
                if is_rolling && is_record_armed && in_punch_window {
                    MonitorSignalSource::LiveInput
                } else {
                    MonitorSignalSource::TrackPlayback
                }
            }
        }
    }

    pub fn evaluate_at_sample(
        &mut self,
        timeline: &ResolvedPunchTimeline,
        sample: u64,
        is_rolling: bool,
        is_record_armed: bool,
        is_input_forced: bool,
    ) -> MonitorTransition {
        let next_phase = if is_rolling {
            timeline.phase_at(sample)
        } else {
            RollPhase::Stopped
        };
        let in_punch_window = next_phase == RollPhase::Recording;
        let next_source = Self::resolve_source(
            self.mode,
            is_rolling,
            is_record_armed,
            in_punch_window,
            is_input_forced,
        );
        let transition = MonitorTransition {
            previous_phase: self.current_phase,
            next_phase,
            previous_source: self.current_source,
            next_source,
            source_switched: self.current_source != next_source,
        };
        self.current_phase = next_phase;
        self.current_source = next_source;
        transition
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeAlignment {
    Symmetric,
    PreBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    EqualPower,
    Linear,
    RaisedCosine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryKind {
    PunchIn,
    PunchOut,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeConfig {
    pub duration_ms: f64,
    pub alignment: CrossfadeAlignment,
    pub curve: CrossfadeCurve,
    pub zero_crossing_search_samples: u64,
}

impl CrossfadeConfig {
    pub fn new(
        duration_ms: f64,
        alignment: CrossfadeAlignment,
        curve: CrossfadeCurve,
        zero_crossing_search_samples: u64,
    ) -> Result<Self, PunchSpecError> {
        if !duration_ms.is_finite()
            || duration_ms < MIN_CROSSFADE_MS
            || duration_ms > MAX_CROSSFADE_MS
        {
            return Err(PunchSpecError::InvalidCrossfadeDuration {
                duration_ms,
                min_ms: MIN_CROSSFADE_MS,
                max_ms: MAX_CROSSFADE_MS,
            });
        }
        if zero_crossing_search_samples > MAX_ZERO_CROSSING_WINDOW {
            return Err(PunchSpecError::InvalidZeroCrossingWindow {
                search_window_samples: zero_crossing_search_samples,
                max_samples: MAX_ZERO_CROSSING_WINDOW,
            });
        }
        Ok(Self {
            duration_ms,
            alignment,
            curve,
            zero_crossing_search_samples,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeWindow {
    pub boundary: BoundaryKind,
    pub anchor_sample: u64,
    pub snapped_sample: u64,
    pub zero_crossing_offset_samples: i64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub duration_samples: u64,
    pub alignment: CrossfadeAlignment,
    pub curve: CrossfadeCurve,
}

impl CrossfadeWindow {
    pub fn gains_at(&self, sample: u64) -> Option<(f64, f64)> {
        if self.duration_samples == 0 || sample < self.start_sample || sample >= self.end_sample {
            return None;
        }
        let pos = sample.saturating_sub(self.start_sample) as f64;
        let denom = self.duration_samples as f64;
        let t = (pos / denom).clamp(0.0, 1.0);
        let (outgoing, incoming) = match self.curve {
            CrossfadeCurve::Linear => (1.0 - t, t),
            CrossfadeCurve::EqualPower => {
                let angle = t * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            CrossfadeCurve::RaisedCosine => {
                let fade_in = 0.5 * (1.0 - (t * core::f64::consts::PI).cos());
                (1.0 - fade_in, fade_in)
            }
        };
        Some((outgoing, incoming))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchCrossfadeSchedule {
    pub punch_in_fade: CrossfadeWindow,
    pub punch_out_fade: CrossfadeWindow,
}

pub fn find_nearest_zero_crossing(
    samples: &[f32],
    target_index: usize,
    search_radius: usize,
) -> Option<usize> {
    if samples.is_empty() || target_index >= samples.len() {
        return None;
    }
    let start = target_index.saturating_sub(search_radius);
    let end = target_index
        .saturating_add(search_radius)
        .min(samples.len().saturating_sub(1));

    let mut best_index: Option<usize> = None;
    let mut best_distance: usize = usize::MAX;

    for idx in start..=end {
        let current = samples[idx];
        let is_exact_zero = current == 0.0;
        let crosses_from_prev = if idx > start {
            let prev = samples[idx - 1];
            (prev < 0.0 && current > 0.0) || (prev > 0.0 && current < 0.0)
        } else {
            false
        };
        if is_exact_zero || crosses_from_prev {
            let dist = idx.abs_diff(target_index);
            if dist < best_distance {
                best_distance = dist;
                best_index = Some(idx);
            }
        }
    }

    best_index
}

fn build_crossfade_window(
    boundary: BoundaryKind,
    anchor_sample: u64,
    snapped_sample: u64,
    duration_samples: u64,
    alignment: CrossfadeAlignment,
    curve: CrossfadeCurve,
    timeline_end_sample: u64,
) -> CrossfadeWindow {
    let offset = if snapped_sample >= anchor_sample {
        let diff = snapped_sample.saturating_sub(anchor_sample);
        diff.min(i64::MAX as u64) as i64
    } else {
        let diff = anchor_sample.saturating_sub(snapped_sample);
        -(diff.min(i64::MAX as u64) as i64)
    };

    let (start_sample, end_sample) = match alignment {
        CrossfadeAlignment::Symmetric => {
            let half_before = duration_samples / 2;
            let start = snapped_sample.saturating_sub(half_before);
            let end = start
                .saturating_add(duration_samples)
                .min(timeline_end_sample);
            let adjusted_start = end.saturating_sub(duration_samples);
            (adjusted_start, end)
        }
        CrossfadeAlignment::PreBoundary => {
            let start = snapped_sample.saturating_sub(duration_samples);
            let end = start
                .saturating_add(duration_samples)
                .min(timeline_end_sample);
            (start, end)
        }
    };

    CrossfadeWindow {
        boundary,
        anchor_sample,
        snapped_sample,
        zero_crossing_offset_samples: offset,
        start_sample,
        end_sample,
        duration_samples: end_sample.saturating_sub(start_sample),
        alignment,
        curve,
    }
}

pub fn schedule_boundary_crossfades(
    timeline: &ResolvedPunchTimeline,
    grid: &MusicalTempoGrid,
    config: &CrossfadeConfig,
    punch_in_probe: Option<(&[f32], usize)>,
    punch_out_probe: Option<(&[f32], usize)>,
) -> Result<PunchCrossfadeSchedule, PunchSpecError> {
    if !config.duration_ms.is_finite()
        || config.duration_ms < MIN_CROSSFADE_MS
        || config.duration_ms > MAX_CROSSFADE_MS
    {
        return Err(PunchSpecError::InvalidCrossfadeDuration {
            duration_ms: config.duration_ms,
            min_ms: MIN_CROSSFADE_MS,
            max_ms: MAX_CROSSFADE_MS,
        });
    }
    if config.zero_crossing_search_samples > MAX_ZERO_CROSSING_WINDOW {
        return Err(PunchSpecError::InvalidZeroCrossingWindow {
            search_window_samples: config.zero_crossing_search_samples,
            max_samples: MAX_ZERO_CROSSING_WINDOW,
        });
    }

    let duration_samples = grid.ms_to_samples(config.duration_ms)?.max(1);
    if duration_samples > timeline.punch_length_samples {
        return Err(PunchSpecError::CrossfadeExceedsPunchWindow {
            crossfade_samples: duration_samples,
            punch_length_samples: timeline.punch_length_samples,
        });
    }

    let radius = config.zero_crossing_search_samples as usize;

    let snapped_in = match punch_in_probe {
        Some((buf, target_idx)) => match find_nearest_zero_crossing(buf, target_idx, radius) {
            Some(found_idx) if found_idx >= target_idx => timeline
                .punch_in_sample
                .saturating_add((found_idx - target_idx) as u64),
            Some(found_idx) => timeline
                .punch_in_sample
                .saturating_sub((target_idx - found_idx) as u64),
            None => timeline.punch_in_sample,
        },
        None => timeline.punch_in_sample,
    };

    let snapped_out = match punch_out_probe {
        Some((buf, target_idx)) => match find_nearest_zero_crossing(buf, target_idx, radius) {
            Some(found_idx) if found_idx >= target_idx => timeline
                .punch_out_sample
                .saturating_add((found_idx - target_idx) as u64),
            Some(found_idx) => timeline
                .punch_out_sample
                .saturating_sub((target_idx - found_idx) as u64),
            None => timeline.punch_out_sample,
        },
        None => timeline.punch_out_sample,
    };

    let punch_in_fade = build_crossfade_window(
        BoundaryKind::PunchIn,
        timeline.punch_in_sample,
        snapped_in,
        duration_samples,
        config.alignment,
        config.curve,
        timeline.transport_end_sample,
    );
    let punch_out_fade = build_crossfade_window(
        BoundaryKind::PunchOut,
        timeline.punch_out_sample,
        snapped_out,
        duration_samples,
        config.alignment,
        config.curve,
        timeline.transport_end_sample,
    );

    if punch_in_fade.end_sample > punch_out_fade.start_sample {
        return Err(PunchSpecError::CrossfadeExceedsPunchWindow {
            crossfade_samples: punch_in_fade
                .duration_samples
                .saturating_add(punch_out_fade.duration_samples),
            punch_length_samples: timeline.punch_length_samples,
        });
    }

    Ok(PunchCrossfadeSchedule {
        punch_in_fade,
        punch_out_fade,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeStatus {
    Active,
    Muted,
    Archived,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchTakeSnapshot {
    pub take_index: u32,
    pub loop_round: u32,
    pub timeline: ResolvedPunchTimeline,
    pub crossfade_schedule: PunchCrossfadeSchedule,
    pub monitor_mode: MonitorMode,
    pub status: TakeStatus,
    pub label: String,
    pub tags: BTreeSet<String>,
}

impl PunchTakeSnapshot {
    pub fn validate(&self) -> Result<(), PunchSpecError> {
        if self.timeline.punch_out_sample <= self.timeline.punch_in_sample {
            return Err(PunchSpecError::InvalidTakeSnapshot {
                take_index: self.take_index,
                reason: "快照插录区间非法",
            });
        }
        if self.label.trim().is_empty() {
            return Err(PunchSpecError::InvalidTakeSnapshot {
                take_index: self.take_index,
                reason: "快照标签不能为空",
            });
        }
        if self.crossfade_schedule.punch_in_fade.end_sample
            > self.crossfade_schedule.punch_out_fade.start_sample
        {
            return Err(PunchSpecError::InvalidTakeSnapshot {
                take_index: self.take_index,
                reason: "快照边界淡变窗口存在重叠",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopPunchLedger {
    snapshots: BTreeMap<u32, PunchTakeSnapshot>,
    active_take_index: Option<u32>,
    max_retained_snapshots: usize,
}

impl LoopPunchLedger {
    pub fn new(max_retained_snapshots: usize) -> Result<Self, PunchSpecError> {
        if max_retained_snapshots == 0 {
            return Err(PunchSpecError::InvalidMaxSnapshots);
        }
        Ok(Self {
            snapshots: BTreeMap::new(),
            active_take_index: None,
            max_retained_snapshots,
        })
    }

    pub fn max_retained_snapshots(&self) -> usize {
        self.max_retained_snapshots
    }

    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    pub fn active_take_index(&self) -> Option<u32> {
        self.active_take_index
    }

    pub fn record_snapshot(
        &mut self,
        mut snapshot: PunchTakeSnapshot,
    ) -> Result<Option<u32>, PunchSpecError> {
        snapshot.validate()?;
        if self.snapshots.contains_key(&snapshot.take_index) {
            return Err(PunchSpecError::DuplicateTakeIndex {
                take_index: snapshot.take_index,
            });
        }

        let new_index = snapshot.take_index;
        let should_activate =
            snapshot.status == TakeStatus::Active || self.active_take_index.is_none();

        if should_activate {
            if let Some(prev_idx) = self.active_take_index
                && let Some(prev) = self.snapshots.get_mut(&prev_idx)
                && prev.status == TakeStatus::Active
            {
                prev.status = TakeStatus::Archived;
            }
            snapshot.status = TakeStatus::Active;
            self.active_take_index = Some(new_index);
        }

        self.snapshots.insert(new_index, snapshot);

        let mut evicted = None;
        if self.snapshots.len() > self.max_retained_snapshots {
            let candidate = self
                .snapshots
                .keys()
                .copied()
                .find(|idx| Some(*idx) != self.active_take_index);
            if let Some(drop_idx) = candidate {
                self.snapshots.remove(&drop_idx);
                evicted = Some(drop_idx);
            }
        }

        Ok(evicted)
    }

    pub fn activate_take(&mut self, take_index: u32) -> Result<(), PunchSpecError> {
        if !self.snapshots.contains_key(&take_index) {
            return Err(PunchSpecError::TakeNotFound { take_index });
        }
        if let Some(prev_idx) = self.active_take_index
            && let Some(prev) = self.snapshots.get_mut(&prev_idx)
            && prev_idx != take_index
        {
            prev.status = TakeStatus::Archived;
        }
        if let Some(target) = self.snapshots.get_mut(&take_index) {
            target.status = TakeStatus::Active;
        }
        self.active_take_index = Some(take_index);
        Ok(())
    }

    pub fn snapshot(&self, take_index: u32) -> Option<&PunchTakeSnapshot> {
        self.snapshots.get(&take_index)
    }

    pub fn active_snapshot(&self) -> Option<&PunchTakeSnapshot> {
        self.active_take_index
            .and_then(|idx| self.snapshots.get(&idx))
    }

    pub fn snapshots_in_order(&self) -> Vec<&PunchTakeSnapshot> {
        self.snapshots.values().collect()
    }

    pub fn snapshots_by_round(&self) -> BTreeMap<u32, Vec<u32>> {
        let mut grouped: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for snap in self.snapshots.values() {
            grouped
                .entry(snap.loop_round)
                .or_default()
                .push(snap.take_index);
        }
        grouped
    }
}

#[cfg(test)]
mod tests;
