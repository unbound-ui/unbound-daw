use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_PREROLL_BARS: u16 = 16;
const MAX_POSTROLL_BARS: u16 = 16;
const MAX_COUNT_IN_BARS: u16 = 8;
const MAX_HANDLE_MS: f64 = 500.0;
const MIN_CROSSFADE_MS: f64 = 2.0;
const MAX_CROSSFADE_MS: f64 = 50.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 19200;
const MAX_TRACK_STATES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn validate(&self) -> Result<(), PunchPrerollError> {
        if self.numerator == 0 || self.numerator > 32 {
            return Err(PunchPrerollError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if !matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(PunchPrerollError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, PunchPrerollError> {
        self.validate()?;
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(PunchPrerollError::InvalidPpq { ppq });
        }
        let whole_note_ticks = u64::from(ppq)
            .checked_mul(4)
            .ok_or(PunchPrerollError::TickOverflow)?;
        let numerator_ticks = whole_note_ticks
            .checked_mul(u64::from(self.numerator))
            .ok_or(PunchPrerollError::TickOverflow)?;
        Ok(numerator_ticks / u64::from(self.denominator))
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> Result<u64, PunchPrerollError> {
        self.validate()?;
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(PunchPrerollError::InvalidPpq { ppq });
        }
        let whole_note_ticks = u64::from(ppq)
            .checked_mul(4)
            .ok_or(PunchPrerollError::TickOverflow)?;
        Ok(whole_note_ticks / u64::from(self.denominator))
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PunchTempoSpec {
    pub bpm: f64,
    pub ppq: u32,
    pub time_signature: TimeSignature,
}

impl PunchTempoSpec {
    pub fn validate(&self) -> Result<(), PunchPrerollError> {
        if !self.bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&self.bpm) {
            return Err(PunchPrerollError::InvalidBpm { bpm: self.bpm });
        }
        if !(MIN_PPQ..=MAX_PPQ).contains(&self.ppq) {
            return Err(PunchPrerollError::InvalidPpq { ppq: self.ppq });
        }
        self.time_signature.validate()
    }

    pub fn ticks_per_bar(&self) -> Result<u64, PunchPrerollError> {
        self.validate()?;
        self.time_signature.ticks_per_bar(self.ppq)
    }

    pub fn ms_to_ticks(&self, duration_ms: f64) -> Result<u64, PunchPrerollError> {
        self.validate()?;
        if !duration_ms.is_finite() || duration_ms < 0.0 {
            return Err(PunchPrerollError::InvalidHandleMs {
                handle_ms: duration_ms,
            });
        }
        let ticks_per_ms = (self.bpm / 60_000.0) * f64::from(self.ppq);
        let raw_ticks = (duration_ms * ticks_per_ms).round();
        if !raw_ticks.is_finite() || raw_ticks > u64::MAX as f64 {
            return Err(PunchPrerollError::TickOverflow);
        }
        Ok(raw_ticks as u64)
    }

    pub fn ticks_to_ms(&self, ticks: u64) -> Result<f64, PunchPrerollError> {
        self.validate()?;
        let ms_per_tick = 60_000.0 / (self.bpm * f64::from(self.ppq));
        let result = ticks as f64 * ms_per_tick;
        if !result.is_finite() {
            return Err(PunchPrerollError::TickOverflow);
        }
        Ok(result)
    }
}

impl Default for PunchTempoSpec {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            ppq: 960,
            time_signature: TimeSignature::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonitorMode {
    Off,
    #[default]
    Auto,
    InputOnly,
    PlaybackOnly,
}

impl MonitorMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭监听",
            Self::Auto => "自动监听",
            Self::InputOnly => "仅输入监听",
            Self::PlaybackOnly => "仅回放监听",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PunchMode {
    #[default]
    AutoPunch,
    ManualQuickPunch,
    DestructiveDisabled,
}

impl PunchMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::AutoPunch => "自动穿插录音",
            Self::ManualQuickPunch => "手动快速穿插",
            Self::DestructiveDisabled => "禁用穿插",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonitorSignalSource {
    #[default]
    ExistingPlayback,
    LiveInput,
    BlendedMonitor,
    Muted,
}

impl MonitorSignalSource {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ExistingPlayback => "现有回放",
            Self::LiveInput => "实时输入",
            Self::BlendedMonitor => "混合监听",
            Self::Muted => "静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PunchPhase {
    #[default]
    Idle,
    CountIn,
    PreRoll,
    ArmedWaitingPunch,
    Recording,
    PostRoll,
    Completed,
    Cancelled,
}

impl PunchPhase {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::CountIn => "预备拍",
            Self::PreRoll => "预卷中",
            Self::ArmedWaitingPunch => "待穿插",
            Self::Recording => "穿插录音中",
            Self::PostRoll => "后卷中",
            Self::Completed => "已完成",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorEventKind {
    SwitchToPlayback,
    SwitchToLiveInput,
    SwitchToBlended,
    MuteOutput,
    BeginCapture,
    EndCapture,
    ArmTrack,
    DisarmTrack,
}

impl MonitorEventKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::SwitchToPlayback => "切至现有回放",
            Self::SwitchToLiveInput => "切至实时输入",
            Self::SwitchToBlended => "切至混合监听",
            Self::MuteOutput => "静音输出",
            Self::BeginCapture => "开始采集",
            Self::EndCapture => "结束采集",
            Self::ArmTrack => "轨道预备录音",
            Self::DisarmTrack => "取消轨道预备",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorSwitchEvent {
    pub tick: u64,
    pub track_id: u64,
    pub kind: MonitorEventKind,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PunchPrerollSpec {
    pub punch_mode: PunchMode,
    pub punch_in_tick: u64,
    pub punch_out_tick: u64,
    pub preroll_bars: u16,
    pub postroll_bars: u16,
    pub count_in_bars: u16,
    pub pre_handle_ms: f64,
    pub post_handle_ms: f64,
    pub crossfade_ms: f64,
    pub monitor_mode: MonitorMode,
    pub monitor_preroll_live: bool,
    pub monitor_postroll_live: bool,
    pub zero_cross_snap: bool,
    pub tempo: PunchTempoSpec,
}

impl Default for PunchPrerollSpec {
    fn default() -> Self {
        Self {
            punch_mode: PunchMode::AutoPunch,
            punch_in_tick: 7680,
            punch_out_tick: 23040,
            preroll_bars: 2,
            postroll_bars: 1,
            count_in_bars: 1,
            pre_handle_ms: 25.0,
            post_handle_ms: 25.0,
            crossfade_ms: 10.0,
            monitor_mode: MonitorMode::Auto,
            monitor_preroll_live: false,
            monitor_postroll_live: false,
            zero_cross_snap: true,
            tempo: PunchTempoSpec::default(),
        }
    }
}

impl PunchPrerollSpec {
    pub fn validate(&self) -> Result<(), PunchPrerollError> {
        self.tempo.validate()?;
        if self.punch_mode != PunchMode::DestructiveDisabled
            && self.punch_in_tick >= self.punch_out_tick
        {
            return Err(PunchPrerollError::InvalidPunchRange {
                punch_in_tick: self.punch_in_tick,
                punch_out_tick: self.punch_out_tick,
            });
        }
        if self.preroll_bars > MAX_PREROLL_BARS {
            return Err(PunchPrerollError::PrerollBarsOutOfRange {
                bars: self.preroll_bars,
            });
        }
        if self.postroll_bars > MAX_POSTROLL_BARS {
            return Err(PunchPrerollError::PostrollBarsOutOfRange {
                bars: self.postroll_bars,
            });
        }
        if self.count_in_bars > MAX_COUNT_IN_BARS {
            return Err(PunchPrerollError::CountInBarsOutOfRange {
                bars: self.count_in_bars,
            });
        }
        if !self.pre_handle_ms.is_finite() || !(0.0..=MAX_HANDLE_MS).contains(&self.pre_handle_ms) {
            return Err(PunchPrerollError::InvalidHandleMs {
                handle_ms: self.pre_handle_ms,
            });
        }
        if !self.post_handle_ms.is_finite() || !(0.0..=MAX_HANDLE_MS).contains(&self.post_handle_ms)
        {
            return Err(PunchPrerollError::InvalidHandleMs {
                handle_ms: self.post_handle_ms,
            });
        }
        if !self.crossfade_ms.is_finite()
            || !(MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&self.crossfade_ms)
        {
            return Err(PunchPrerollError::InvalidCrossfadeMs {
                crossfade_ms: self.crossfade_ms,
            });
        }
        Ok(())
    }

    pub fn compute_bounds(&self) -> Result<PunchWindowBounds, PunchPrerollError> {
        self.validate()?;
        let ticks_per_bar = self.tempo.ticks_per_bar()?;
        let requested_preroll = u64::from(self.preroll_bars)
            .checked_mul(ticks_per_bar)
            .ok_or(PunchPrerollError::TickOverflow)?;
        let requested_postroll = u64::from(self.postroll_bars)
            .checked_mul(ticks_per_bar)
            .ok_or(PunchPrerollError::TickOverflow)?;
        let requested_count_in = u64::from(self.count_in_bars)
            .checked_mul(ticks_per_bar)
            .ok_or(PunchPrerollError::TickOverflow)?;

        let (preroll_start_tick, preroll_clamped_to_zero) =
            if self.punch_in_tick >= requested_preroll {
                (self.punch_in_tick - requested_preroll, false)
            } else {
                (0, true)
            };
        let (count_in_start_tick, count_in_clamped_to_zero) =
            if preroll_start_tick >= requested_count_in {
                (preroll_start_tick - requested_count_in, false)
            } else {
                (0, true)
            };
        let postroll_end_tick = self
            .punch_out_tick
            .checked_add(requested_postroll)
            .ok_or(PunchPrerollError::TickOverflow)?;

        let pre_handle_ticks = self.tempo.ms_to_ticks(self.pre_handle_ms)?;
        let post_handle_ticks = self.tempo.ms_to_ticks(self.post_handle_ms)?;
        let capture_start_tick = self.punch_in_tick.saturating_sub(pre_handle_ticks);
        let capture_end_tick = self
            .punch_out_tick
            .checked_add(post_handle_ticks)
            .ok_or(PunchPrerollError::TickOverflow)?;
        let punch_duration_ticks = self.punch_out_tick.saturating_sub(self.punch_in_tick);

        Ok(PunchWindowBounds {
            count_in_start_tick,
            preroll_start_tick,
            punch_in_tick: self.punch_in_tick,
            punch_out_tick: self.punch_out_tick,
            postroll_end_tick,
            capture_start_tick,
            capture_end_tick,
            preroll_clamped_to_zero,
            count_in_clamped_to_zero,
            preroll_ticks: self.punch_in_tick.saturating_sub(preroll_start_tick),
            postroll_ticks: postroll_end_tick.saturating_sub(self.punch_out_tick),
            punch_duration_ticks,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchWindowBounds {
    pub count_in_start_tick: u64,
    pub preroll_start_tick: u64,
    pub punch_in_tick: u64,
    pub punch_out_tick: u64,
    pub postroll_end_tick: u64,
    pub capture_start_tick: u64,
    pub capture_end_tick: u64,
    pub preroll_clamped_to_zero: bool,
    pub count_in_clamped_to_zero: bool,
    pub preroll_ticks: u64,
    pub postroll_ticks: u64,
    pub punch_duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMonitorState {
    pub track_id: u64,
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub active_source: MonitorSignalSource,
    pub phase: PunchPhase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchPrerollPlan {
    pub bounds: PunchWindowBounds,
    pub events: Vec<MonitorSwitchEvent>,
    pub track_sources_during_preroll: BTreeMap<u64, MonitorSignalSource>,
    pub track_sources_during_punch: BTreeMap<u64, MonitorSignalSource>,
    pub track_sources_during_postroll: BTreeMap<u64, MonitorSignalSource>,
    pub skipped_unarmed_tracks: BTreeSet<u64>,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PunchPrerollError {
    InvalidPunchRange {
        punch_in_tick: u64,
        punch_out_tick: u64,
    },
    PrerollBarsOutOfRange {
        bars: u16,
    },
    PostrollBarsOutOfRange {
        bars: u16,
    },
    CountInBarsOutOfRange {
        bars: u16,
    },
    InvalidHandleMs {
        handle_ms: f64,
    },
    InvalidCrossfadeMs {
        crossfade_ms: f64,
    },
    InvalidBpm {
        bpm: f64,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    TickOverflow,
    TooManyTracks {
        count: usize,
    },
    PunchDisabled,
    InvalidStateTransition {
        from: PunchPhase,
        action_zh: &'static str,
    },
    PlayheadMovedBackward {
        current_tick: u64,
        requested_tick: u64,
    },
}

impl fmt::Display for PunchPrerollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPunchRange {
                punch_in_tick,
                punch_out_tick,
            } => write!(
                f,
                "穿插区间无效：切入点（{punch_in_tick}）必须小于切出点（{punch_out_tick}）"
            ),
            Self::PrerollBarsOutOfRange { bars } => {
                write!(
                    f,
                    "预卷小节数（{bars}）超出允许上限（{MAX_PREROLL_BARS} 小节）"
                )
            }
            Self::PostrollBarsOutOfRange { bars } => {
                write!(
                    f,
                    "后卷小节数（{bars}）超出允许上限（{MAX_POSTROLL_BARS} 小节）"
                )
            }
            Self::CountInBarsOutOfRange { bars } => {
                write!(
                    f,
                    "预备拍小节数（{bars}）超出允许上限（{MAX_COUNT_IN_BARS} 小节）"
                )
            }
            Self::InvalidHandleMs { handle_ms } => write!(
                f,
                "手柄缓冲时长（{handle_ms} 毫秒）无效，须为 0 至 {MAX_HANDLE_MS} 毫秒内的有限数值"
            ),
            Self::InvalidCrossfadeMs { crossfade_ms } => write!(
                f,
                "接缝交叉淡化时长（{crossfade_ms} 毫秒）无效，须在 {MIN_CROSSFADE_MS} 至 {MAX_CROSSFADE_MS} 毫秒之间"
            ),
            Self::InvalidBpm { bpm } => {
                write!(
                    f,
                    "速度参数（{bpm} BPM）无效，须在 {MIN_BPM} 至 {MAX_BPM} 之间"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "分辨率参数（{ppq} PPQ）无效，须在 {MIN_PPQ} 至 {MAX_PPQ} 之间"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号（{numerator}/{denominator}）无效"),
            Self::TickOverflow => write!(f, "时间轴 Tick 计算发生溢出"),
            Self::TooManyTracks { count } => {
                write!(
                    f,
                    "参与监听规划的轨道数量（{count}）超出上限（{MAX_TRACK_STATES}）"
                )
            }
            Self::PunchDisabled => write!(f, "当前已禁用穿插录音模式"),
            Self::InvalidStateTransition { from, action_zh } => {
                write!(
                    f,
                    "当前处于“{}”状态，无法执行“{action_zh}”",
                    from.label_zh()
                )
            }
            Self::PlayheadMovedBackward {
                current_tick,
                requested_tick,
            } => write!(
                f,
                "播放头位置不可回退：当前为 {current_tick}，请求为 {requested_tick}"
            ),
        }
    }
}

impl Error for PunchPrerollError {}

pub fn resolve_monitor_source(
    mode: MonitorMode,
    phase: PunchPhase,
    record_armed: bool,
    monitor_preroll_live: bool,
    monitor_postroll_live: bool,
) -> MonitorSignalSource {
    if !record_armed {
        return MonitorSignalSource::ExistingPlayback;
    }
    match mode {
        MonitorMode::Off => MonitorSignalSource::Muted,
        MonitorMode::PlaybackOnly => MonitorSignalSource::ExistingPlayback,
        MonitorMode::InputOnly => MonitorSignalSource::LiveInput,
        MonitorMode::Auto => match phase {
            PunchPhase::Recording => MonitorSignalSource::LiveInput,
            PunchPhase::CountIn | PunchPhase::PreRoll | PunchPhase::ArmedWaitingPunch => {
                if monitor_preroll_live {
                    MonitorSignalSource::BlendedMonitor
                } else {
                    MonitorSignalSource::ExistingPlayback
                }
            }
            PunchPhase::PostRoll => {
                if monitor_postroll_live {
                    MonitorSignalSource::BlendedMonitor
                } else {
                    MonitorSignalSource::ExistingPlayback
                }
            }
            PunchPhase::Idle | PunchPhase::Completed | PunchPhase::Cancelled => {
                MonitorSignalSource::ExistingPlayback
            }
        },
    }
}

fn event_kind_for_source(source: MonitorSignalSource) -> MonitorEventKind {
    match source {
        MonitorSignalSource::ExistingPlayback => MonitorEventKind::SwitchToPlayback,
        MonitorSignalSource::LiveInput => MonitorEventKind::SwitchToLiveInput,
        MonitorSignalSource::BlendedMonitor => MonitorEventKind::SwitchToBlended,
        MonitorSignalSource::Muted => MonitorEventKind::MuteOutput,
    }
}

pub fn build_punch_preroll_plan(
    spec: &PunchPrerollSpec,
    track_ids: &[u64],
    armed_tracks: &BTreeSet<u64>,
) -> Result<PunchPrerollPlan, PunchPrerollError> {
    if spec.punch_mode == PunchMode::DestructiveDisabled {
        return Err(PunchPrerollError::PunchDisabled);
    }
    let bounds = spec.compute_bounds()?;
    let unique_tracks: BTreeSet<u64> = track_ids.iter().copied().collect();
    if unique_tracks.len() > MAX_TRACK_STATES {
        return Err(PunchPrerollError::TooManyTracks {
            count: unique_tracks.len(),
        });
    }

    let mut warnings_zh = Vec::new();
    if bounds.preroll_clamped_to_zero {
        warnings_zh.push(String::from("预卷起点已钳位至时间轴零点"));
    }
    if bounds.count_in_clamped_to_zero && spec.count_in_bars > 0 {
        warnings_zh.push(String::from("预备拍起点已钳位至时间轴零点"));
    }

    let mut track_sources_during_preroll = BTreeMap::new();
    let mut track_sources_during_punch = BTreeMap::new();
    let mut track_sources_during_postroll = BTreeMap::new();
    let mut skipped_unarmed_tracks = BTreeSet::new();
    let mut events = Vec::new();

    for track_id in unique_tracks {
        let is_armed = armed_tracks.contains(&track_id);
        let preroll_source = resolve_monitor_source(
            spec.monitor_mode,
            PunchPhase::PreRoll,
            is_armed,
            spec.monitor_preroll_live,
            spec.monitor_postroll_live,
        );
        let punch_source = resolve_monitor_source(
            spec.monitor_mode,
            PunchPhase::Recording,
            is_armed,
            spec.monitor_preroll_live,
            spec.monitor_postroll_live,
        );
        let postroll_source = resolve_monitor_source(
            spec.monitor_mode,
            PunchPhase::PostRoll,
            is_armed,
            spec.monitor_preroll_live,
            spec.monitor_postroll_live,
        );

        track_sources_during_preroll.insert(track_id, preroll_source);
        track_sources_during_punch.insert(track_id, punch_source);
        track_sources_during_postroll.insert(track_id, postroll_source);

        if !is_armed {
            skipped_unarmed_tracks.insert(track_id);
            continue;
        }

        events.push(MonitorSwitchEvent {
            tick: bounds.preroll_start_tick,
            track_id,
            kind: MonitorEventKind::ArmTrack,
            reason_zh: String::from("进入预卷阶段，确认轨道预备状态"),
        });
        events.push(MonitorSwitchEvent {
            tick: bounds.preroll_start_tick,
            track_id,
            kind: event_kind_for_source(preroll_source),
            reason_zh: String::from("按预卷监听策略初始化输入源"),
        });

        if bounds.capture_start_tick < bounds.punch_in_tick {
            events.push(MonitorSwitchEvent {
                tick: bounds.capture_start_tick,
                track_id,
                kind: MonitorEventKind::BeginCapture,
                reason_zh: String::from("提前开启前手柄缓冲采集"),
            });
        } else {
            events.push(MonitorSwitchEvent {
                tick: bounds.punch_in_tick,
                track_id,
                kind: MonitorEventKind::BeginCapture,
                reason_zh: String::from("到达穿插切入点，开始采集"),
            });
        }

        if punch_source != preroll_source {
            events.push(MonitorSwitchEvent {
                tick: bounds.punch_in_tick,
                track_id,
                kind: event_kind_for_source(punch_source),
                reason_zh: String::from("到达穿插切入点，自动切换监听"),
            });
        }

        if postroll_source != punch_source {
            events.push(MonitorSwitchEvent {
                tick: bounds.punch_out_tick,
                track_id,
                kind: event_kind_for_source(postroll_source),
                reason_zh: String::from("到达穿插切出点，自动切回监听"),
            });
        }

        events.push(MonitorSwitchEvent {
            tick: bounds.capture_end_tick,
            track_id,
            kind: MonitorEventKind::EndCapture,
            reason_zh: String::from("后手柄缓冲采集完成"),
        });
        events.push(MonitorSwitchEvent {
            tick: bounds.postroll_end_tick,
            track_id,
            kind: MonitorEventKind::DisarmTrack,
            reason_zh: String::from("后卷结束，退出本次穿插会话"),
        });
    }

    events.sort_by_key(|ev| (ev.tick, ev.track_id));

    Ok(PunchPrerollPlan {
        bounds,
        events,
        track_sources_during_preroll,
        track_sources_during_punch,
        track_sources_during_postroll,
        skipped_unarmed_tracks,
        warnings_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct PunchPrerollMachine {
    spec: PunchPrerollSpec,
    bounds: PunchWindowBounds,
    phase: PunchPhase,
    playhead_tick: u64,
    tracks: BTreeMap<u64, TrackMonitorState>,
    transition_log: Vec<PunchPhase>,
}

impl PunchPrerollMachine {
    pub fn new(spec: PunchPrerollSpec) -> Result<Self, PunchPrerollError> {
        if spec.punch_mode == PunchMode::DestructiveDisabled {
            return Err(PunchPrerollError::PunchDisabled);
        }
        let bounds = spec.compute_bounds()?;
        Ok(Self {
            spec,
            bounds,
            phase: PunchPhase::Idle,
            playhead_tick: bounds.count_in_start_tick,
            tracks: BTreeMap::new(),
            transition_log: vec![PunchPhase::Idle],
        })
    }

    pub fn set_track_armed(&mut self, track_id: u64, armed: bool) -> Result<(), PunchPrerollError> {
        if !self.tracks.contains_key(&track_id) && self.tracks.len() >= MAX_TRACK_STATES {
            return Err(PunchPrerollError::TooManyTracks {
                count: self.tracks.len() + 1,
            });
        }
        let source = resolve_monitor_source(
            self.spec.monitor_mode,
            self.phase,
            armed,
            self.spec.monitor_preroll_live,
            self.spec.monitor_postroll_live,
        );
        self.tracks.insert(
            track_id,
            TrackMonitorState {
                track_id,
                record_armed: armed,
                input_monitoring: matches!(
                    source,
                    MonitorSignalSource::LiveInput | MonitorSignalSource::BlendedMonitor
                ),
                active_source: source,
                phase: self.phase,
            },
        );
        Ok(())
    }

    pub fn start(&mut self) -> Result<PunchPhase, PunchPrerollError> {
        if !matches!(
            self.phase,
            PunchPhase::Idle | PunchPhase::Completed | PunchPhase::Cancelled
        ) {
            return Err(PunchPrerollError::InvalidStateTransition {
                from: self.phase,
                action_zh: "启动穿插录音",
            });
        }
        let next = if self.spec.count_in_bars > 0
            && self.bounds.count_in_start_tick < self.bounds.preroll_start_tick
        {
            self.playhead_tick = self.bounds.count_in_start_tick;
            PunchPhase::CountIn
        } else if self.bounds.preroll_start_tick < self.bounds.punch_in_tick {
            self.playhead_tick = self.bounds.preroll_start_tick;
            PunchPhase::PreRoll
        } else {
            self.playhead_tick = self.bounds.punch_in_tick;
            PunchPhase::Recording
        };
        self.set_phase(next);
        Ok(next)
    }

    pub fn advance_to(
        &mut self,
        requested_tick: u64,
    ) -> Result<Vec<MonitorSwitchEvent>, PunchPrerollError> {
        if matches!(
            self.phase,
            PunchPhase::Idle | PunchPhase::Completed | PunchPhase::Cancelled
        ) {
            return Err(PunchPrerollError::InvalidStateTransition {
                from: self.phase,
                action_zh: "推进播放头",
            });
        }
        if requested_tick < self.playhead_tick {
            return Err(PunchPrerollError::PlayheadMovedBackward {
                current_tick: self.playhead_tick,
                requested_tick,
            });
        }
        self.playhead_tick = requested_tick;

        let target_phase = match self.spec.punch_mode {
            PunchMode::AutoPunch => {
                if requested_tick < self.bounds.preroll_start_tick {
                    PunchPhase::CountIn
                } else if requested_tick < self.bounds.punch_in_tick {
                    PunchPhase::PreRoll
                } else if requested_tick < self.bounds.punch_out_tick {
                    PunchPhase::Recording
                } else if requested_tick < self.bounds.postroll_end_tick {
                    PunchPhase::PostRoll
                } else {
                    PunchPhase::Completed
                }
            }
            PunchMode::ManualQuickPunch => {
                if self.phase == PunchPhase::Recording {
                    if requested_tick >= self.bounds.postroll_end_tick {
                        PunchPhase::Completed
                    } else {
                        PunchPhase::Recording
                    }
                } else if requested_tick < self.bounds.preroll_start_tick {
                    PunchPhase::CountIn
                } else if requested_tick < self.bounds.punch_in_tick {
                    PunchPhase::PreRoll
                } else if requested_tick < self.bounds.postroll_end_tick {
                    PunchPhase::ArmedWaitingPunch
                } else {
                    PunchPhase::Completed
                }
            }
            PunchMode::DestructiveDisabled => return Err(PunchPrerollError::PunchDisabled),
        };

        if target_phase == self.phase {
            return Ok(Vec::new());
        }
        Ok(self.set_phase_and_emit(target_phase, requested_tick))
    }

    pub fn manual_punch_in(
        &mut self,
        tick: u64,
    ) -> Result<Vec<MonitorSwitchEvent>, PunchPrerollError> {
        if self.spec.punch_mode != PunchMode::ManualQuickPunch {
            return Err(PunchPrerollError::InvalidStateTransition {
                from: self.phase,
                action_zh: "手动切入录音",
            });
        }
        if !matches!(
            self.phase,
            PunchPhase::PreRoll | PunchPhase::ArmedWaitingPunch | PunchPhase::PostRoll
        ) {
            return Err(PunchPrerollError::InvalidStateTransition {
                from: self.phase,
                action_zh: "手动切入录音",
            });
        }
        self.playhead_tick = tick.max(self.playhead_tick);
        Ok(self.set_phase_and_emit(PunchPhase::Recording, self.playhead_tick))
    }

    pub fn manual_punch_out(
        &mut self,
        tick: u64,
    ) -> Result<Vec<MonitorSwitchEvent>, PunchPrerollError> {
        if self.phase != PunchPhase::Recording {
            return Err(PunchPrerollError::InvalidStateTransition {
                from: self.phase,
                action_zh: "手动切出录音",
            });
        }
        self.playhead_tick = tick.max(self.playhead_tick);
        let next = if self.bounds.postroll_ticks > 0 {
            PunchPhase::PostRoll
        } else {
            PunchPhase::Completed
        };
        Ok(self.set_phase_and_emit(next, self.playhead_tick))
    }

    pub fn cancel(&mut self) -> Vec<MonitorSwitchEvent> {
        if matches!(
            self.phase,
            PunchPhase::Idle | PunchPhase::Completed | PunchPhase::Cancelled
        ) {
            return Vec::new();
        }
        self.set_phase_and_emit(PunchPhase::Cancelled, self.playhead_tick)
    }

    pub fn reset(&mut self) {
        self.phase = PunchPhase::Idle;
        self.playhead_tick = self.bounds.count_in_start_tick;
        self.transition_log.clear();
        self.transition_log.push(PunchPhase::Idle);
        for state in self.tracks.values_mut() {
            state.phase = PunchPhase::Idle;
            let source = resolve_monitor_source(
                self.spec.monitor_mode,
                PunchPhase::Idle,
                state.record_armed,
                self.spec.monitor_preroll_live,
                self.spec.monitor_postroll_live,
            );
            state.active_source = source;
            state.input_monitoring = matches!(
                source,
                MonitorSignalSource::LiveInput | MonitorSignalSource::BlendedMonitor
            );
        }
    }

    pub fn phase(&self) -> PunchPhase {
        self.phase
    }

    pub fn playhead_tick(&self) -> u64 {
        self.playhead_tick
    }

    pub fn bounds(&self) -> &PunchWindowBounds {
        &self.bounds
    }

    pub fn track_states(&self) -> &BTreeMap<u64, TrackMonitorState> {
        &self.tracks
    }

    pub fn transition_log(&self) -> &[PunchPhase] {
        &self.transition_log
    }

    fn set_phase(&mut self, next: PunchPhase) {
        self.phase = next;
        self.transition_log.push(next);
        for state in self.tracks.values_mut() {
            state.phase = next;
            let source = resolve_monitor_source(
                self.spec.monitor_mode,
                next,
                state.record_armed,
                self.spec.monitor_preroll_live,
                self.spec.monitor_postroll_live,
            );
            state.active_source = source;
            state.input_monitoring = matches!(
                source,
                MonitorSignalSource::LiveInput | MonitorSignalSource::BlendedMonitor
            );
        }
    }

    fn set_phase_and_emit(&mut self, next: PunchPhase, tick: u64) -> Vec<MonitorSwitchEvent> {
        let mut events = Vec::new();
        self.phase = next;
        self.transition_log.push(next);
        for state in self.tracks.values_mut() {
            let prev_source = state.active_source;
            let next_source = resolve_monitor_source(
                self.spec.monitor_mode,
                next,
                state.record_armed,
                self.spec.monitor_preroll_live,
                self.spec.monitor_postroll_live,
            );
            state.phase = next;
            state.active_source = next_source;
            state.input_monitoring = matches!(
                next_source,
                MonitorSignalSource::LiveInput | MonitorSignalSource::BlendedMonitor
            );
            if state.record_armed && next_source != prev_source {
                events.push(MonitorSwitchEvent {
                    tick,
                    track_id: state.track_id,
                    kind: event_kind_for_source(next_source),
                    reason_zh: format!("状态切至“{}”，自动更新监听源", next.label_zh()),
                });
            }
            if state.record_armed && next == PunchPhase::Recording {
                events.push(MonitorSwitchEvent {
                    tick,
                    track_id: state.track_id,
                    kind: MonitorEventKind::BeginCapture,
                    reason_zh: String::from("进入穿插录音阶段，开始采集"),
                });
            } else if state.record_armed
                && matches!(
                    next,
                    PunchPhase::PostRoll | PunchPhase::Completed | PunchPhase::Cancelled
                )
            {
                events.push(MonitorSwitchEvent {
                    tick,
                    track_id: state.track_id,
                    kind: MonitorEventKind::EndCapture,
                    reason_zh: String::from("退出穿插录音阶段，结束采集"),
                });
            }
        }
        events
    }
}

#[cfg(test)]
mod tests;
