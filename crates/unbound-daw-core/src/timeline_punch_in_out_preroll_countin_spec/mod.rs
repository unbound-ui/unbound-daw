use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MILLIBPM_PER_BPM: u128 = 1_000;
const SECONDS_PER_MINUTE: u128 = 60;
const GAIN_PPM_MAX: u32 = 1_000_000;
const PERMILLE_MAX: u16 = 1_000;
const MAX_COUNT_IN_BARS: u8 = 16;
const MAX_CYCLE_PASSES: u32 = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PunchScheduleError {
    InvalidSampleRate {
        sample_rate: u32,
    },
    EmptyTempoMap,
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTempoMillibpm {
        bpm_millibpm: u32,
    },
    MissingTempoAnchorAtZero,
    InvalidCountInBars {
        bars: u8,
    },
    InvalidPunchRange {
        punch_in: i64,
        punch_out: i64,
    },
    InvalidCycleRange {
        start: i64,
        end: i64,
    },
    InvalidCyclePasses {
        max_passes: u32,
    },
    DisjointCycleAndPunch {
        cycle_start: i64,
        cycle_end: i64,
        punch_in: i64,
        punch_out: i64,
    },
    PreRollCrossesZero {
        nominal_start: i64,
    },
    PreRollExceedsNegativeFloor {
        nominal_start: i64,
        floor: i64,
    },
    InvalidCrossfadeBias {
        permille: u16,
    },
    NoArmedTracks,
    TrackNotFound {
        track_id: u32,
    },
}

impl fmt::Display for PunchScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率无效：{}，必须大于零", sample_rate)
            }
            Self::EmptyTempoMap => write!(f, "速度与拍号映射不能为空"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{}/{}，分子需大于零且分母须为 1、2、4、8、16 或 32",
                    numerator, denominator
                )
            }
            Self::InvalidTempoMillibpm { bpm_millibpm } => {
                write!(
                    f,
                    "速度配置无效：{} 毫拍每分，必须处于有效正值区间",
                    bpm_millibpm
                )
            }
            Self::MissingTempoAnchorAtZero => write!(f, "速度与拍号映射缺少第 0 小节起始锚点"),
            Self::InvalidCountInBars { bars } => {
                write!(
                    f,
                    "预备拍小节数无效：{}，启用时须处于 1 至 {} 小节之间",
                    bars, MAX_COUNT_IN_BARS
                )
            }
            Self::InvalidPunchRange {
                punch_in,
                punch_out,
            } => {
                write!(
                    f,
                    "自动穿插区间无效：起点 {} 与终点 {} 须满足非负且终点严格大于起点",
                    punch_in, punch_out
                )
            }
            Self::InvalidCycleRange { start, end } => {
                write!(
                    f,
                    "循环区间无效：起点 {} 与终点 {} 须满足非负且终点严格大于起点",
                    start, end
                )
            }
            Self::InvalidCyclePasses { max_passes } => {
                write!(
                    f,
                    "循环录音遍数无效：{}，启用循环时须处于 1 至 {} 之间",
                    max_passes, MAX_CYCLE_PASSES
                )
            }
            Self::DisjointCycleAndPunch {
                cycle_start,
                cycle_end,
                punch_in,
                punch_out,
            } => {
                write!(
                    f,
                    "严格交集模式下循环区间 [{}, {}) 与穿插区间 [{}, {}) 无有效交集",
                    cycle_start, cycle_end, punch_in, punch_out
                )
            }
            Self::PreRollCrossesZero { nominal_start } => {
                write!(
                    f,
                    "预卷起点 {} 越过时间轴零点，当前策略禁止负时间预卷",
                    nominal_start
                )
            }
            Self::PreRollExceedsNegativeFloor {
                nominal_start,
                floor,
            } => {
                write!(
                    f,
                    "预卷起点 {} 超出允许的负时间下限 {}",
                    nominal_start, floor
                )
            }
            Self::InvalidCrossfadeBias { permille } => {
                write!(
                    f,
                    "交叉淡变边界偏移千分比无效：{}，须处于 0 至 {} 之间",
                    permille, PERMILLE_MAX
                )
            }
            Self::NoArmedTracks => write!(f, "当前多轨快照中不存在任何已武装可录音轨道"),
            Self::TrackNotFound { track_id } => {
                write!(f, "多轨快照中未找到编号为 {} 的轨道", track_id)
            }
        }
    }
}

impl Error for PunchScheduleError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetronomeAccent {
    Downbeat,
    SecondaryAccent,
    SubBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, PunchScheduleError> {
        let valid_denominator = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || !valid_denominator {
            return Err(PunchScheduleError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn is_compound(&self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }

    pub fn beat_accent(&self, beat_index: u8) -> MetronomeAccent {
        if beat_index == 0 {
            return MetronomeAccent::Downbeat;
        }
        if self.is_compound() {
            if beat_index % 3 == 0 {
                return MetronomeAccent::SecondaryAccent;
            }
            return MetronomeAccent::SubBeat;
        }
        if self.numerator >= 4 && self.numerator % 2 == 0 && beat_index == self.numerator / 2 {
            return MetronomeAccent::SecondaryAccent;
        }
        MetronomeAccent::SubBeat
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoSegment {
    pub start_bar: u32,
    pub bpm_millibpm: u32,
    pub time_signature: TimeSignature,
}

impl TempoSegment {
    pub fn new(
        start_bar: u32,
        bpm_millibpm: u32,
        time_signature: TimeSignature,
    ) -> Result<Self, PunchScheduleError> {
        if !(10_000..=999_000).contains(&bpm_millibpm) {
            return Err(PunchScheduleError::InvalidTempoMillibpm { bpm_millibpm });
        }
        Ok(Self {
            start_bar,
            bpm_millibpm,
            time_signature,
        })
    }

    pub fn samples_per_beat(&self, sample_rate: u32) -> u64 {
        let numerator = (sample_rate as u128) * SECONDS_PER_MINUTE * MILLIBPM_PER_BPM * 4u128;
        let denominator = (self.bpm_millibpm as u128) * (self.time_signature.denominator as u128);
        let raw = numerator / denominator;
        if raw == 0 { 1 } else { raw as u64 }
    }

    pub fn samples_per_bar(&self, sample_rate: u32) -> u64 {
        self.samples_per_beat(sample_rate) * (self.time_signature.numerator as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoTimeSigMap {
    sample_rate: u32,
    segments: BTreeMap<u32, TempoSegment>,
}

impl TempoTimeSigMap {
    pub fn new(sample_rate: u32, segments: Vec<TempoSegment>) -> Result<Self, PunchScheduleError> {
        if sample_rate == 0 {
            return Err(PunchScheduleError::InvalidSampleRate { sample_rate });
        }
        if segments.is_empty() {
            return Err(PunchScheduleError::EmptyTempoMap);
        }
        let mut map = BTreeMap::new();
        for seg in segments {
            map.insert(seg.start_bar, seg);
        }
        if !map.contains_key(&0) {
            return Err(PunchScheduleError::MissingTempoAnchorAtZero);
        }
        Ok(Self {
            sample_rate,
            segments: map,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn segment_at_bar(&self, bar: u32) -> TempoSegment {
        if let Some((_, seg)) = self.segments.range(..=bar).next_back() {
            return *seg;
        }
        if let Some((_, seg)) = self.segments.iter().next() {
            return *seg;
        }
        TempoSegment {
            start_bar: 0,
            bpm_millibpm: 120_000,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
        }
    }

    pub fn bar_to_sample(&self, target_bar: u32) -> i64 {
        let mut acc: i64 = 0;
        let mut bar: u32 = 0;
        while bar < target_bar {
            let seg = self.segment_at_bar(bar);
            acc = acc.saturating_add(seg.samples_per_bar(self.sample_rate) as i64);
            bar += 1;
        }
        acc
    }

    pub fn sample_to_bar_floor(&self, sample: i64) -> i32 {
        if sample < 0 {
            let seg0 = self.segment_at_bar(0);
            let bar_len = seg0.samples_per_bar(self.sample_rate) as i64;
            let neg_dist = sample.saturating_neg();
            let bars_back = (neg_dist + bar_len - 1) / bar_len;
            return -(bars_back as i32);
        }
        let mut acc: i64 = 0;
        let mut bar: u32 = 0;
        loop {
            let seg = self.segment_at_bar(bar);
            let next_acc = acc.saturating_add(seg.samples_per_bar(self.sample_rate) as i64);
            if sample < next_acc {
                return bar as i32;
            }
            acc = next_acc;
            bar += 1;
        }
    }

    pub fn resolve_roll_samples(&self, anchor_sample: i64, duration: RollDuration) -> u64 {
        match duration {
            RollDuration::Samples(samples) => samples,
            RollDuration::Beats(beats) => {
                let bar = self.sample_to_bar_floor(anchor_sample).max(0) as u32;
                let seg = self.segment_at_bar(bar);
                seg.samples_per_beat(self.sample_rate)
                    .saturating_mul(beats as u64)
            }
            RollDuration::Bars(bars) => {
                let anchor_bar = self.sample_to_bar_floor(anchor_sample).max(0) as u32;
                let mut total: u64 = 0;
                let mut step: u16 = 0;
                while step < bars {
                    let query_bar = anchor_bar.saturating_sub((step as u32) + 1);
                    let seg = self.segment_at_bar(query_bar);
                    total = total.saturating_add(seg.samples_per_bar(self.sample_rate));
                    step += 1;
                }
                total
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollDuration {
    Samples(u64),
    Beats(u32),
    Bars(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreRollBoundaryPolicy {
    ClampAtZero,
    AllowNegativeLeadIn { max_negative_samples: u64 },
    RejectBeforeZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreRollPostRollConfig {
    pub pre_roll_enabled: bool,
    pub pre_roll_duration: RollDuration,
    pub pre_roll_policy: PreRollBoundaryPolicy,
    pub post_roll_enabled: bool,
    pub post_roll_duration: RollDuration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollWindowPlan {
    pub nominal_pre_roll_start: i64,
    pub effective_pre_roll_start: i64,
    pub effective_pre_roll_samples: u64,
    pub clamped_samples: u64,
    pub was_clamped_at_zero: bool,
    pub post_roll_end_sample: i64,
    pub effective_post_roll_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountInConfig {
    pub enabled: bool,
    pub bars: u8,
    pub only_while_recording: bool,
    pub click_during_preroll: bool,
    pub accent_downbeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountInClickEvent {
    pub sample_offset: i64,
    pub bar_index: i32,
    pub beat_in_bar: u8,
    pub accent: MetronomeAccent,
    pub is_audible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountInPlan {
    pub enabled: bool,
    pub start_sample: i64,
    pub anchor_sample: i64,
    pub total_samples: u64,
    pub events: Vec<CountInClickEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchRange {
    pub punch_in_sample: i64,
    pub punch_out_sample: i64,
    pub auto_punch_in: bool,
    pub auto_punch_out: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CycleRange {
    pub start_sample: i64,
    pub end_sample: i64,
    pub enabled: bool,
    pub max_passes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CyclePunchInteractionMode {
    StrictIntersection,
    PunchOnFirstPassThenLoop,
    PerPassPunchWithTakeLanes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CyclePassSchedule {
    pub pass_index: u32,
    pub take_lane_id: u32,
    pub cycle_start_sample: i64,
    pub cycle_end_sample: i64,
    pub record_start_sample: i64,
    pub record_end_sample: i64,
    pub punch_active: bool,
    pub has_count_in: bool,
    pub has_pre_roll: bool,
    pub has_post_roll: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchCrossfadeConfig {
    pub in_samples: u32,
    pub out_samples: u32,
    pub curve: CrossfadeCurve,
    pub pre_boundary_bias_ratio_permille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeWindow {
    pub start_sample: i64,
    pub end_sample: i64,
    pub boundary_sample: i64,
    pub length_samples: u32,
    pub curve: CrossfadeCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeGainPair {
    pub existing_track_ppm: u32,
    pub recorded_input_ppm: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchCrossfadePlan {
    pub punch_in_window: CrossfadeWindow,
    pub punch_out_window: CrossfadeWindow,
    pub was_shortened_for_overlap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitoringMode {
    Off,
    InputAlways,
    TapeAutoInput,
    PlaybackOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitoringSource {
    Silent,
    ExistingTrackPlayback,
    LiveInput,
    CrossfadeBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportPhase {
    CountIn,
    PreRoll,
    PunchInCrossfade,
    RecordingActive,
    PunchOutCrossfade,
    PostRoll,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackArmState {
    pub track_id: u32,
    pub armed: bool,
    pub input_channel: u16,
    pub monitoring_mode: MonitoringMode,
    pub punch_exempt: bool,
    pub solo_safe: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitoringTransition {
    pub sample: i64,
    pub from_source: MonitoringSource,
    pub to_source: MonitoringSource,
    pub phase: TransportPhase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiTrackArmSnapshot {
    pub tracks: BTreeMap<u32, TrackArmState>,
    pub armed_track_ids: BTreeSet<u32>,
    pub punch_active_track_ids: BTreeSet<u32>,
    pub exempt_track_ids: BTreeSet<u32>,
}

impl MultiTrackArmSnapshot {
    pub fn from_tracks(states: Vec<TrackArmState>) -> Result<Self, PunchScheduleError> {
        let mut tracks = BTreeMap::new();
        let mut armed_track_ids = BTreeSet::new();
        let mut punch_active_track_ids = BTreeSet::new();
        let mut exempt_track_ids = BTreeSet::new();

        for state in states {
            if state.armed {
                armed_track_ids.insert(state.track_id);
                if state.punch_exempt {
                    exempt_track_ids.insert(state.track_id);
                } else {
                    punch_active_track_ids.insert(state.track_id);
                }
            }
            tracks.insert(state.track_id, state);
        }

        if armed_track_ids.is_empty() {
            return Err(PunchScheduleError::NoArmedTracks);
        }

        Ok(Self {
            tracks,
            armed_track_ids,
            punch_active_track_ids,
            exempt_track_ids,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchScheduleRequest {
    pub tempo_map: TempoTimeSigMap,
    pub punch_range: PunchRange,
    pub cycle_range: CycleRange,
    pub cycle_mode: CyclePunchInteractionMode,
    pub roll_config: PreRollPostRollConfig,
    pub count_in: CountInConfig,
    pub crossfade: PunchCrossfadeConfig,
    pub track_states: Vec<TrackArmState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchSchedulePlan {
    pub transport_start_sample: i64,
    pub transport_end_sample: i64,
    pub active_punch_in_sample: i64,
    pub active_punch_out_sample: i64,
    pub count_in_plan: CountInPlan,
    pub roll_plan: RollWindowPlan,
    pub crossfade_plan: PunchCrossfadePlan,
    pub cycle_passes: Vec<CyclePassSchedule>,
    pub arm_snapshot: MultiTrackArmSnapshot,
}

pub fn plan_punch_recording(
    request: &PunchScheduleRequest,
) -> Result<PunchSchedulePlan, PunchScheduleError> {
    if request.punch_range.punch_in_sample < 0
        || request.punch_range.punch_out_sample <= request.punch_range.punch_in_sample
    {
        return Err(PunchScheduleError::InvalidPunchRange {
            punch_in: request.punch_range.punch_in_sample,
            punch_out: request.punch_range.punch_out_sample,
        });
    }

    if request.crossfade.pre_boundary_bias_ratio_permille > PERMILLE_MAX {
        return Err(PunchScheduleError::InvalidCrossfadeBias {
            permille: request.crossfade.pre_boundary_bias_ratio_permille,
        });
    }

    if request.count_in.enabled
        && (request.count_in.bars == 0 || request.count_in.bars > MAX_COUNT_IN_BARS)
    {
        return Err(PunchScheduleError::InvalidCountInBars {
            bars: request.count_in.bars,
        });
    }

    let arm_snapshot = MultiTrackArmSnapshot::from_tracks(request.track_states.clone())?;

    let (active_punch_in_sample, active_punch_out_sample, cycle_passes) =
        build_cycle_passes(request)?;

    let roll_plan = build_roll_window_plan(
        &request.tempo_map,
        &request.roll_config,
        active_punch_in_sample,
        active_punch_out_sample,
    )?;

    let count_in_plan = build_count_in_plan(
        &request.tempo_map,
        &request.count_in,
        roll_plan.effective_pre_roll_start,
        !arm_snapshot.armed_track_ids.is_empty(),
    );

    let transport_start_sample = if count_in_plan.enabled {
        count_in_plan.start_sample
    } else {
        roll_plan.effective_pre_roll_start
    };
    let transport_end_sample = roll_plan.post_roll_end_sample;

    let crossfade_plan = build_crossfade_plan(
        &request.crossfade,
        active_punch_in_sample,
        active_punch_out_sample,
        transport_start_sample,
        transport_end_sample,
    );

    Ok(PunchSchedulePlan {
        transport_start_sample,
        transport_end_sample,
        active_punch_in_sample,
        active_punch_out_sample,
        count_in_plan,
        roll_plan,
        crossfade_plan,
        cycle_passes,
        arm_snapshot,
    })
}

fn build_cycle_passes(
    request: &PunchScheduleRequest,
) -> Result<(i64, i64, Vec<CyclePassSchedule>), PunchScheduleError> {
    let punch_in = request.punch_range.punch_in_sample;
    let punch_out = request.punch_range.punch_out_sample;

    if !request.cycle_range.enabled {
        let single_pass = CyclePassSchedule {
            pass_index: 0,
            take_lane_id: 1,
            cycle_start_sample: punch_in,
            cycle_end_sample: punch_out,
            record_start_sample: punch_in,
            record_end_sample: punch_out,
            punch_active: request.punch_range.auto_punch_in || request.punch_range.auto_punch_out,
            has_count_in: request.count_in.enabled,
            has_pre_roll: request.roll_config.pre_roll_enabled,
            has_post_roll: request.roll_config.post_roll_enabled,
        };
        return Ok((punch_in, punch_out, vec![single_pass]));
    }

    let c_start = request.cycle_range.start_sample;
    let c_end = request.cycle_range.end_sample;
    if c_start < 0 || c_end <= c_start {
        return Err(PunchScheduleError::InvalidCycleRange {
            start: c_start,
            end: c_end,
        });
    }
    if request.cycle_range.max_passes == 0 || request.cycle_range.max_passes > MAX_CYCLE_PASSES {
        return Err(PunchScheduleError::InvalidCyclePasses {
            max_passes: request.cycle_range.max_passes,
        });
    }

    let inter_start = c_start.max(punch_in);
    let inter_end = c_end.min(punch_out);
    let has_intersection = inter_start < inter_end;

    if !has_intersection {
        return Err(PunchScheduleError::DisjointCycleAndPunch {
            cycle_start: c_start,
            cycle_end: c_end,
            punch_in,
            punch_out,
        });
    }

    let total_passes = request.cycle_range.max_passes;
    let mut passes = Vec::with_capacity(total_passes as usize);
    let mut idx: u32 = 0;
    while idx < total_passes {
        let (rec_start, rec_end, punch_active) = match request.cycle_mode {
            CyclePunchInteractionMode::StrictIntersection => (inter_start, inter_end, true),
            CyclePunchInteractionMode::PunchOnFirstPassThenLoop => {
                if idx == 0 {
                    (inter_start, inter_end, true)
                } else {
                    (c_start, c_end, false)
                }
            }
            CyclePunchInteractionMode::PerPassPunchWithTakeLanes => (inter_start, inter_end, true),
        };
        passes.push(CyclePassSchedule {
            pass_index: idx,
            take_lane_id: idx + 1,
            cycle_start_sample: c_start,
            cycle_end_sample: c_end,
            record_start_sample: rec_start,
            record_end_sample: rec_end,
            punch_active,
            has_count_in: idx == 0 && request.count_in.enabled,
            has_pre_roll: idx == 0 && request.roll_config.pre_roll_enabled,
            has_post_roll: idx + 1 == total_passes && request.roll_config.post_roll_enabled,
        });
        idx += 1;
    }

    Ok((inter_start, inter_end, passes))
}

fn build_roll_window_plan(
    tempo_map: &TempoTimeSigMap,
    config: &PreRollPostRollConfig,
    punch_in: i64,
    punch_out: i64,
) -> Result<RollWindowPlan, PunchScheduleError> {
    let requested_pre_roll = if config.pre_roll_enabled {
        tempo_map.resolve_roll_samples(punch_in, config.pre_roll_duration)
    } else {
        0
    };
    let nominal_pre_roll_start = punch_in.saturating_sub(requested_pre_roll as i64);

    let (effective_pre_roll_start, clamped_samples, was_clamped_at_zero) =
        if nominal_pre_roll_start < 0 {
            match config.pre_roll_policy {
                PreRollBoundaryPolicy::ClampAtZero => {
                    (0, nominal_pre_roll_start.saturating_neg() as u64, true)
                }
                PreRollBoundaryPolicy::AllowNegativeLeadIn {
                    max_negative_samples,
                } => {
                    let floor = -(max_negative_samples as i64);
                    if nominal_pre_roll_start < floor {
                        return Err(PunchScheduleError::PreRollExceedsNegativeFloor {
                            nominal_start: nominal_pre_roll_start,
                            floor,
                        });
                    }
                    (nominal_pre_roll_start, 0, false)
                }
                PreRollBoundaryPolicy::RejectBeforeZero => {
                    return Err(PunchScheduleError::PreRollCrossesZero {
                        nominal_start: nominal_pre_roll_start,
                    });
                }
            }
        } else {
            (nominal_pre_roll_start, 0, false)
        };

    let effective_pre_roll_samples = punch_in.saturating_sub(effective_pre_roll_start) as u64;

    let effective_post_roll_samples = if config.post_roll_enabled {
        tempo_map.resolve_roll_samples(punch_out, config.post_roll_duration)
    } else {
        0
    };
    let post_roll_end_sample = punch_out.saturating_add(effective_post_roll_samples as i64);

    Ok(RollWindowPlan {
        nominal_pre_roll_start,
        effective_pre_roll_start,
        effective_pre_roll_samples,
        clamped_samples,
        was_clamped_at_zero,
        post_roll_end_sample,
        effective_post_roll_samples,
    })
}

fn build_count_in_plan(
    tempo_map: &TempoTimeSigMap,
    config: &CountInConfig,
    anchor_sample: i64,
    is_recording: bool,
) -> CountInPlan {
    let active = config.enabled && (!config.only_while_recording || is_recording);
    if !active {
        return CountInPlan {
            enabled: false,
            start_sample: anchor_sample,
            anchor_sample,
            total_samples: 0,
            events: Vec::new(),
        };
    }

    let anchor_bar = tempo_map.sample_to_bar_floor(anchor_sample);
    let mut bar_durations: Vec<(i32, TempoSegment, u64)> = Vec::with_capacity(config.bars as usize);
    let mut total_samples: u64 = 0;

    let mut offset_bar: i32 = config.bars as i32;
    while offset_bar >= 1 {
        let bar_idx = anchor_bar - offset_bar;
        let query_bar = if bar_idx < 0 { 0 } else { bar_idx as u32 };
        let seg = tempo_map.segment_at_bar(query_bar);
        let bar_len = seg.samples_per_bar(tempo_map.sample_rate());
        bar_durations.push((bar_idx, seg, bar_len));
        total_samples = total_samples.saturating_add(bar_len);
        offset_bar -= 1;
    }

    let start_sample = anchor_sample.saturating_sub(total_samples as i64);
    let mut events = Vec::new();
    let mut cursor = start_sample;

    for (bar_idx, seg, _) in bar_durations {
        let spb = seg.samples_per_beat(tempo_map.sample_rate()) as i64;
        let mut beat: u8 = 0;
        while beat < seg.time_signature.numerator {
            let accent = if config.accent_downbeat {
                seg.time_signature.beat_accent(beat)
            } else {
                MetronomeAccent::SubBeat
            };
            events.push(CountInClickEvent {
                sample_offset: cursor,
                bar_index: bar_idx,
                beat_in_bar: beat,
                accent,
                is_audible: true,
            });
            cursor = cursor.saturating_add(spb);
            beat += 1;
        }
    }

    CountInPlan {
        enabled: true,
        start_sample,
        anchor_sample,
        total_samples,
        events,
    }
}

fn build_crossfade_plan(
    config: &PunchCrossfadeConfig,
    punch_in: i64,
    punch_out: i64,
    transport_start: i64,
    transport_end: i64,
) -> PunchCrossfadePlan {
    let bias = config.pre_boundary_bias_ratio_permille as i64;
    let in_pre = ((config.in_samples as i64) * bias) / (PERMILLE_MAX as i64);
    let in_post = (config.in_samples as i64) - in_pre;

    let out_pre = ((config.out_samples as i64) * bias) / (PERMILLE_MAX as i64);
    let out_post = (config.out_samples as i64) - out_pre;

    let mut in_start = punch_in.saturating_sub(in_pre).max(transport_start);
    let mut in_end = punch_in.saturating_add(in_post).min(punch_out);
    let mut out_start = punch_out.saturating_sub(out_pre).max(punch_in);
    let mut out_end = punch_out.saturating_add(out_post).min(transport_end);

    let mut was_shortened_for_overlap = false;
    if in_end > out_start {
        let mid = punch_in + (punch_out - punch_in) / 2;
        in_end = mid;
        out_start = mid;
        was_shortened_for_overlap = true;
    }

    if in_end < in_start {
        in_start = punch_in;
        in_end = punch_in;
    }
    if out_end < out_start {
        out_start = punch_out;
        out_end = punch_out;
    }

    PunchCrossfadePlan {
        punch_in_window: CrossfadeWindow {
            start_sample: in_start,
            end_sample: in_end,
            boundary_sample: punch_in,
            length_samples: (in_end - in_start) as u32,
            curve: config.curve,
        },
        punch_out_window: CrossfadeWindow {
            start_sample: out_start,
            end_sample: out_end,
            boundary_sample: punch_out,
            length_samples: (out_end - out_start) as u32,
            curve: config.curve,
        },
        was_shortened_for_overlap,
    }
}

pub fn evaluate_fade_in_ppm(progress_ppm: u32, curve: CrossfadeCurve) -> CrossfadeGainPair {
    let clamped = progress_ppm.min(GAIN_PPM_MAX);
    match curve {
        CrossfadeCurve::Linear => CrossfadeGainPair {
            existing_track_ppm: GAIN_PPM_MAX - clamped,
            recorded_input_ppm: clamped,
        },
        CrossfadeCurve::EqualPower => {
            let t = (clamped as f64) / (GAIN_PPM_MAX as f64);
            let angle = t * FRAC_PI_2;
            let rec = (angle.sin() * (GAIN_PPM_MAX as f64)).round() as u32;
            let exist = (angle.cos() * (GAIN_PPM_MAX as f64)).round() as u32;
            CrossfadeGainPair {
                existing_track_ppm: exist.min(GAIN_PPM_MAX),
                recorded_input_ppm: rec.min(GAIN_PPM_MAX),
            }
        }
        CrossfadeCurve::SCurve => {
            let t = (clamped as f64) / (GAIN_PPM_MAX as f64);
            let smooth = t * t * (3.0 - 2.0 * t);
            let rec = (smooth * (GAIN_PPM_MAX as f64)).round() as u32;
            let rec_clamped = rec.min(GAIN_PPM_MAX);
            CrossfadeGainPair {
                existing_track_ppm: GAIN_PPM_MAX - rec_clamped,
                recorded_input_ppm: rec_clamped,
            }
        }
    }
}

pub fn evaluate_fade_out_ppm(progress_ppm: u32, curve: CrossfadeCurve) -> CrossfadeGainPair {
    let pair = evaluate_fade_in_ppm(progress_ppm, curve);
    CrossfadeGainPair {
        existing_track_ppm: pair.recorded_input_ppm,
        recorded_input_ppm: pair.existing_track_ppm,
    }
}

impl PunchSchedulePlan {
    pub fn phase_at_sample(&self, sample: i64) -> TransportPhase {
        if sample < self.transport_start_sample || sample >= self.transport_end_sample {
            return TransportPhase::Stopped;
        }
        if self.count_in_plan.enabled && sample < self.count_in_plan.anchor_sample {
            return TransportPhase::CountIn;
        }
        let in_win = self.crossfade_plan.punch_in_window;
        if in_win.length_samples > 0 && sample >= in_win.start_sample && sample < in_win.end_sample
        {
            return TransportPhase::PunchInCrossfade;
        }
        if sample < self.active_punch_in_sample {
            return TransportPhase::PreRoll;
        }
        let out_win = self.crossfade_plan.punch_out_window;
        if out_win.length_samples > 0
            && sample >= out_win.start_sample
            && sample < out_win.end_sample
        {
            return TransportPhase::PunchOutCrossfade;
        }
        if sample < self.active_punch_out_sample {
            return TransportPhase::RecordingActive;
        }
        TransportPhase::PostRoll
    }

    pub fn crossfade_gains_at(&self, sample: i64) -> CrossfadeGainPair {
        let in_win = self.crossfade_plan.punch_in_window;
        if in_win.length_samples > 0 && sample >= in_win.start_sample && sample < in_win.end_sample
        {
            let elapsed = (sample - in_win.start_sample) as u128;
            let progress =
                ((elapsed * (GAIN_PPM_MAX as u128)) / (in_win.length_samples as u128)) as u32;
            return evaluate_fade_in_ppm(progress, in_win.curve);
        }
        let out_win = self.crossfade_plan.punch_out_window;
        if out_win.length_samples > 0
            && sample >= out_win.start_sample
            && sample < out_win.end_sample
        {
            let elapsed = (sample - out_win.start_sample) as u128;
            let progress =
                ((elapsed * (GAIN_PPM_MAX as u128)) / (out_win.length_samples as u128)) as u32;
            return evaluate_fade_out_ppm(progress, out_win.curve);
        }
        if sample >= self.active_punch_in_sample && sample < self.active_punch_out_sample {
            CrossfadeGainPair {
                existing_track_ppm: 0,
                recorded_input_ppm: GAIN_PPM_MAX,
            }
        } else {
            CrossfadeGainPair {
                existing_track_ppm: GAIN_PPM_MAX,
                recorded_input_ppm: 0,
            }
        }
    }

    pub fn monitoring_source_at(
        &self,
        track_id: u32,
        sample: i64,
    ) -> Result<MonitoringSource, PunchScheduleError> {
        let Some(track) = self.arm_snapshot.tracks.get(&track_id) else {
            return Err(PunchScheduleError::TrackNotFound { track_id });
        };
        let phase = self.phase_at_sample(sample);
        if phase == TransportPhase::Stopped {
            return Ok(MonitoringSource::Silent);
        }
        let source = match track.monitoring_mode {
            MonitoringMode::Off => MonitoringSource::Silent,
            MonitoringMode::PlaybackOnly => MonitoringSource::ExistingTrackPlayback,
            MonitoringMode::InputAlways => {
                if track.armed {
                    MonitoringSource::LiveInput
                } else {
                    MonitoringSource::ExistingTrackPlayback
                }
            }
            MonitoringMode::TapeAutoInput => {
                if !track.armed || track.punch_exempt {
                    MonitoringSource::ExistingTrackPlayback
                } else {
                    match phase {
                        TransportPhase::CountIn
                        | TransportPhase::PreRoll
                        | TransportPhase::PostRoll => MonitoringSource::ExistingTrackPlayback,
                        TransportPhase::PunchInCrossfade | TransportPhase::PunchOutCrossfade => {
                            MonitoringSource::CrossfadeBlend
                        }
                        TransportPhase::RecordingActive => MonitoringSource::LiveInput,
                        TransportPhase::Stopped => MonitoringSource::Silent,
                    }
                }
            }
        };
        Ok(source)
    }

    pub fn track_monitoring_transitions(
        &self,
        track_id: u32,
    ) -> Result<Vec<MonitoringTransition>, PunchScheduleError> {
        if !self.arm_snapshot.tracks.contains_key(&track_id) {
            return Err(PunchScheduleError::TrackNotFound { track_id });
        }
        let mut checkpoints = BTreeSet::new();
        checkpoints.insert(self.transport_start_sample);
        if self.count_in_plan.enabled {
            checkpoints.insert(self.count_in_plan.anchor_sample);
        }
        checkpoints.insert(self.crossfade_plan.punch_in_window.start_sample);
        checkpoints.insert(self.crossfade_plan.punch_in_window.end_sample);
        checkpoints.insert(self.active_punch_in_sample);
        checkpoints.insert(self.crossfade_plan.punch_out_window.start_sample);
        checkpoints.insert(self.crossfade_plan.punch_out_window.end_sample);
        checkpoints.insert(self.active_punch_out_sample);
        checkpoints.insert(self.transport_end_sample);

        let mut transitions = Vec::new();
        let mut prev_source = MonitoringSource::Silent;
        for sample in checkpoints {
            if sample < self.transport_start_sample || sample > self.transport_end_sample {
                continue;
            }
            let next_source = self.monitoring_source_at(track_id, sample)?;
            if next_source != prev_source {
                transitions.push(MonitoringTransition {
                    sample,
                    from_source: prev_source,
                    to_source: next_source,
                    phase: self.phase_at_sample(sample),
                });
                prev_source = next_source;
            }
        }
        Ok(transitions)
    }
}

#[cfg(test)]
mod tests;
