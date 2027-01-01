use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CROSSFADE_MS: f64 = 2.0;
const MAX_CROSSFADE_MS: f64 = 50.0;
const MAX_HANDLE_MS: f64 = 500.0;
const MAX_TRACK_COUNT: usize = 256;
const MAX_RECORDED_SEGMENTS: usize = 512;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PunchMode {
    #[default]
    AutoPunch,
    ManualPunch,
    QuickPunch,
    LoopPunch,
}

impl PunchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoPunch => "自动打孔录入",
            Self::ManualPunch => "手动打孔录入",
            Self::QuickPunch => "快速打孔录入",
            Self::LoopPunch => "循环打孔录入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PrerollBoundaryPolicy {
    #[default]
    ClampToZero,
    StrictReject,
}

impl PrerollBoundaryPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClampToZero => "钳位至零点",
            Self::StrictReject => "越界严格拒绝",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MonitorMode {
    Off,
    #[default]
    AutoInput,
    InputAlways,
    TapeStyle,
    LowLatencyDirect,
}

impl MonitorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭监听",
            Self::AutoInput => "自动输入监听",
            Self::InputAlways => "始终输入监听",
            Self::TapeStyle => "磁带机式监听",
            Self::LowLatencyDirect => "低延迟直通监听",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MonitorSource {
    #[default]
    Playback,
    LiveInput,
    Blended,
    Muted,
}

impl MonitorSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Playback => "既有回放",
            Self::LiveInput => "实时输入",
            Self::Blended => "混合监听",
            Self::Muted => "静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PunchPhase {
    #[default]
    Idle,
    CountIn,
    PreRoll,
    ArmedWaitingPunch,
    Recording,
    PostRoll,
    Committed,
    Aborted,
}

impl PunchPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::CountIn => "预备拍中",
            Self::PreRoll => "预卷中",
            Self::ArmedWaitingPunch => "待命等待切入",
            Self::Recording => "打孔录入中",
            Self::PostRoll => "后卷中",
            Self::Committed => "已提交",
            Self::Aborted => "已中止回滚",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::CountIn
                | Self::PreRoll
                | Self::ArmedWaitingPunch
                | Self::Recording
                | Self::PostRoll
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransitionEventKind {
    EnterPhase,
    SwitchToPlayback,
    SwitchToLiveInput,
    SwitchToBlended,
    MuteMonitor,
    BeginCapture,
    EndCapture,
    RollbackSession,
}

impl TransitionEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EnterPhase => "切换阶段",
            Self::SwitchToPlayback => "切至既有回放",
            Self::SwitchToLiveInput => "切至实时输入",
            Self::SwitchToBlended => "切至混合监听",
            Self::MuteMonitor => "监听静音",
            Self::BeginCapture => "开始采集",
            Self::EndCapture => "结束采集",
            Self::RollbackSession => "会话回滚",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AbortReason {
    UserCancelled,
    AudioUnderrun,
    DiskWriteError,
    ClockDrift,
    TrackDisarmed,
}

impl AbortReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserCancelled => "用户主动取消",
            Self::AudioUnderrun => "音频缓冲欠载",
            Self::DiskWriteError => "磁盘写入故障",
            Self::ClockDrift => "时钟漂移超限",
            Self::TrackDisarmed => "轨道解除预备",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PunchSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyTimeline,
    InvalidPunchRange {
        in_frame: u64,
        out_frame: u64,
    },
    PunchOutBeyondTimeline {
        out_frame: u64,
        timeline_end: u64,
    },
    PrerollUnderflow {
        in_frame: u64,
        preroll_frames: u64,
    },
    CountInUnderflow {
        preroll_start: u64,
        count_in_frames: u64,
    },
    PostrollOverflow,
    PostrollBeyondTimeline {
        postroll_end: u64,
        timeline_end: u64,
    },
    InvalidCrossfadeMs {
        crossfade_ms: u64,
    },
    InvalidHandleMs {
        handle_ms: u64,
    },
    InvalidStartFrame {
        start_frame: u64,
        in_frame: u64,
    },
    BackwardFrame {
        current_frame: u64,
        target_frame: u64,
    },
    InvalidTransition {
        from: PunchPhase,
        action_zh: &'static str,
    },
    TooManyTracks {
        count: usize,
    },
    TooManySegments {
        count: usize,
    },
    NoArmedTrack,
    ModeSwitchWhileActive,
    InvalidManualFrame {
        frame: u64,
    },
    MissingSnapshot,
    NotActive,
    LatencyOverflow,
    InvalidSegmentLength,
}

impl PunchSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => format!(
                "采样率（{sample_rate_hz} 赫兹）超出允许范围（{MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹）"
            ),
            Self::EmptyTimeline => String::from("时间线总帧数必须大于零"),
            Self::InvalidPunchRange {
                in_frame,
                out_frame,
            } => format!("打孔区间无效：切入帧（{in_frame}）必须严格小于切出帧（{out_frame}）"),
            Self::PunchOutBeyondTimeline {
                out_frame,
                timeline_end,
            } => format!("切出帧（{out_frame}）超出时间线总长度（{timeline_end}）"),
            Self::PrerollUnderflow {
                in_frame,
                preroll_frames,
            } => format!("预卷长度（{preroll_frames} 帧）大于切入帧（{in_frame}），发生负向下溢"),
            Self::CountInUnderflow {
                preroll_start,
                count_in_frames,
            } => format!(
                "预备拍长度（{count_in_frames} 帧）大于预卷起始帧（{preroll_start}），发生负向下溢"
            ),
            Self::PostrollOverflow => String::from("后卷结束帧计算发生正向溢出"),
            Self::PostrollBeyondTimeline {
                postroll_end,
                timeline_end,
            } => format!("后卷结束帧（{postroll_end}）超出时间线总长度（{timeline_end}）"),
            Self::InvalidCrossfadeMs { crossfade_ms } => format!(
                "交叉淡化时长编码值（{crossfade_ms}）无效，须为 {MIN_CROSSFADE_MS} 至 {MAX_CROSSFADE_MS} 毫秒的有限值"
            ),
            Self::InvalidHandleMs { handle_ms } => format!(
                "缓冲余量时长编码值（{handle_ms}）无效，须为 0 至 {MAX_HANDLE_MS} 毫秒的有限值"
            ),
            Self::InvalidStartFrame {
                start_frame,
                in_frame,
            } => format!("启动帧（{start_frame}）不得晚于打孔切入帧（{in_frame}）"),
            Self::BackwardFrame {
                current_frame,
                target_frame,
            } => format!("播放头禁止回退：当前帧 {current_frame}，目标帧 {target_frame}"),
            Self::InvalidTransition { from, action_zh } => {
                format!("当前处于“{}”阶段，无法执行“{action_zh}”", from.label_zh())
            }
            Self::TooManyTracks { count } => {
                format!("轨道数量（{count}）超出上限（{MAX_TRACK_COUNT}）")
            }
            Self::TooManySegments { count } => {
                format!("已录制片段数量（{count}）超出上限（{MAX_RECORDED_SEGMENTS}）")
            }
            Self::NoArmedTrack => String::from("未检测到任何处于预备录音状态的轨道"),
            Self::ModeSwitchWhileActive => String::from("打孔会话进行期间禁止切换录入模式"),
            Self::InvalidManualFrame { frame } => {
                format!("手动打孔位置（{frame} 帧）超出有效边界")
            }
            Self::MissingSnapshot => String::from("缺少可用于回滚的状态快照"),
            Self::NotActive => String::from("当前无进行中的打孔录入会话"),
            Self::LatencyOverflow => String::from("延迟补偿偏移计算发生溢出"),
            Self::InvalidSegmentLength => String::from("相邻片段长度必须大于零帧"),
        }
    }
}

impl fmt::Display for PunchSpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message_zh())
    }
}

impl Error for PunchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PunchTimelineConfig {
    pub sample_rate_hz: u32,
    pub timeline_length_frames: u64,
    pub punch_in_frame: u64,
    pub punch_out_frame: u64,
    pub preroll_frames: u64,
    pub postroll_frames: u64,
    pub count_in_frames: u64,
    pub latency_compensation_frames: u64,
    pub pre_handle_ms: f64,
    pub post_handle_ms: f64,
    pub crossfade_ms: f64,
    pub boundary_policy: PrerollBoundaryPolicy,
    pub punch_mode: PunchMode,
    pub monitor_mode: MonitorMode,
    pub monitor_preroll_live: bool,
    pub monitor_postroll_live: bool,
}

impl Default for PunchTimelineConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            timeline_length_frames: 480_000,
            punch_in_frame: 96_000,
            punch_out_frame: 192_000,
            preroll_frames: 48_000,
            postroll_frames: 24_000,
            count_in_frames: 0,
            latency_compensation_frames: 0,
            pre_handle_ms: 20.0,
            post_handle_ms: 20.0,
            crossfade_ms: 10.0,
            boundary_policy: PrerollBoundaryPolicy::ClampToZero,
            punch_mode: PunchMode::AutoPunch,
            monitor_mode: MonitorMode::AutoInput,
            monitor_preroll_live: false,
            monitor_postroll_live: false,
        }
    }
}

impl PunchTimelineConfig {
    pub fn validate(&self) -> Result<(), PunchSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(PunchSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.timeline_length_frames == 0 {
            return Err(PunchSpecError::EmptyTimeline);
        }
        if self.punch_in_frame >= self.punch_out_frame {
            return Err(PunchSpecError::InvalidPunchRange {
                in_frame: self.punch_in_frame,
                out_frame: self.punch_out_frame,
            });
        }
        if self.punch_out_frame > self.timeline_length_frames {
            return Err(PunchSpecError::PunchOutBeyondTimeline {
                out_frame: self.punch_out_frame,
                timeline_end: self.timeline_length_frames,
            });
        }
        if !self.crossfade_ms.is_finite()
            || !(MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&self.crossfade_ms)
        {
            return Err(PunchSpecError::InvalidCrossfadeMs {
                crossfade_ms: self.crossfade_ms.to_bits(),
            });
        }
        if !self.pre_handle_ms.is_finite() || !(0.0..=MAX_HANDLE_MS).contains(&self.pre_handle_ms) {
            return Err(PunchSpecError::InvalidHandleMs {
                handle_ms: self.pre_handle_ms.to_bits(),
            });
        }
        if !self.post_handle_ms.is_finite() || !(0.0..=MAX_HANDLE_MS).contains(&self.post_handle_ms)
        {
            return Err(PunchSpecError::InvalidHandleMs {
                handle_ms: self.post_handle_ms.to_bits(),
            });
        }
        Ok(())
    }

    pub fn ms_to_frames(&self, duration_ms: f64) -> u64 {
        if !duration_ms.is_finite() || duration_ms <= 0.0 {
            return 0;
        }
        let frames = (duration_ms * f64::from(self.sample_rate_hz) / 1000.0).round();
        if !frames.is_finite() || frames <= 0.0 {
            return 0;
        }
        if frames >= u64::MAX as f64 {
            return u64::MAX;
        }
        frames as u64
    }

    pub fn compute_window(&self) -> Result<PunchWindowLayout, PunchSpecError> {
        self.validate()?;
        let (preroll_start_frame, preroll_clamped) = match self.boundary_policy {
            PrerollBoundaryPolicy::ClampToZero => {
                if self.punch_in_frame >= self.preroll_frames {
                    (self.punch_in_frame - self.preroll_frames, false)
                } else {
                    (0, true)
                }
            }
            PrerollBoundaryPolicy::StrictReject => {
                let start = self.punch_in_frame.checked_sub(self.preroll_frames).ok_or(
                    PunchSpecError::PrerollUnderflow {
                        in_frame: self.punch_in_frame,
                        preroll_frames: self.preroll_frames,
                    },
                )?;
                (start, false)
            }
        };
        let (count_in_start_frame, count_in_clamped) = match self.boundary_policy {
            PrerollBoundaryPolicy::ClampToZero => {
                if preroll_start_frame >= self.count_in_frames {
                    (preroll_start_frame - self.count_in_frames, false)
                } else {
                    (0, true)
                }
            }
            PrerollBoundaryPolicy::StrictReject => {
                let start = preroll_start_frame
                    .checked_sub(self.count_in_frames)
                    .ok_or(PunchSpecError::CountInUnderflow {
                        preroll_start: preroll_start_frame,
                        count_in_frames: self.count_in_frames,
                    })?;
                (start, false)
            }
        };
        let postroll_end_frame = self
            .punch_out_frame
            .checked_add(self.postroll_frames)
            .ok_or(PunchSpecError::PostrollOverflow)?;
        if postroll_end_frame > self.timeline_length_frames {
            return Err(PunchSpecError::PostrollBeyondTimeline {
                postroll_end: postroll_end_frame,
                timeline_end: self.timeline_length_frames,
            });
        }
        let pre_handle_frames = self.ms_to_frames(self.pre_handle_ms);
        let post_handle_frames = self.ms_to_frames(self.post_handle_ms);
        let capture_start_frame = self
            .punch_in_frame
            .saturating_sub(pre_handle_frames)
            .saturating_sub(self.latency_compensation_frames);
        let capture_end_raw = self
            .punch_out_frame
            .checked_add(post_handle_frames)
            .ok_or(PunchSpecError::LatencyOverflow)?;
        let capture_end_frame = capture_end_raw.min(self.timeline_length_frames);
        let crossfade_frames = self.ms_to_frames(self.crossfade_ms);

        Ok(PunchWindowLayout {
            count_in_start_frame,
            preroll_start_frame,
            capture_start_frame,
            punch_in_frame: self.punch_in_frame,
            punch_out_frame: self.punch_out_frame,
            capture_end_frame,
            postroll_end_frame,
            pre_handle_frames,
            post_handle_frames,
            crossfade_frames,
            preroll_clamped,
            count_in_clamped,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchWindowLayout {
    pub count_in_start_frame: u64,
    pub preroll_start_frame: u64,
    pub capture_start_frame: u64,
    pub punch_in_frame: u64,
    pub punch_out_frame: u64,
    pub capture_end_frame: u64,
    pub postroll_end_frame: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub crossfade_frames: u64,
    pub preroll_clamped: bool,
    pub count_in_clamped: bool,
}

impl PunchWindowLayout {
    pub fn punch_duration_frames(&self) -> u64 {
        self.punch_out_frame.saturating_sub(self.punch_in_frame)
    }

    pub fn preroll_duration_frames(&self) -> u64 {
        self.punch_in_frame.saturating_sub(self.preroll_start_frame)
    }

    pub fn postroll_duration_frames(&self) -> u64 {
        self.postroll_end_frame.saturating_sub(self.punch_out_frame)
    }

    pub fn total_span_frames(&self) -> u64 {
        self.postroll_end_frame
            .saturating_sub(self.count_in_start_frame)
    }

    pub fn classify_frame(&self, frame: u64) -> PunchPhase {
        if frame < self.preroll_start_frame {
            PunchPhase::CountIn
        } else if frame < self.punch_in_frame {
            PunchPhase::PreRoll
        } else if frame < self.punch_out_frame {
            PunchPhase::Recording
        } else if frame < self.postroll_end_frame {
            PunchPhase::PostRoll
        } else {
            PunchPhase::Committed
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeamCrossfadePlan {
    pub entry_frames: u64,
    pub exit_frames: u64,
    pub clamped_entry: bool,
    pub clamped_exit: bool,
}

pub fn compute_seam_crossfade_plan(
    layout: &PunchWindowLayout,
    incoming_len_frames: u64,
    outgoing_len_frames: u64,
) -> Result<SeamCrossfadePlan, PunchSpecError> {
    if incoming_len_frames == 0 || outgoing_len_frames == 0 {
        return Err(PunchSpecError::InvalidSegmentLength);
    }
    let punch_half = layout.punch_duration_frames() / 2;
    let entry_cap = incoming_len_frames
        .min(punch_half)
        .min(layout.pre_handle_frames.saturating_add(punch_half));
    let exit_cap = outgoing_len_frames
        .min(punch_half)
        .min(layout.post_handle_frames.saturating_add(punch_half));
    let entry_frames = layout.crossfade_frames.min(entry_cap);
    let exit_frames = layout.crossfade_frames.min(exit_cap);
    Ok(SeamCrossfadePlan {
        entry_frames,
        exit_frames,
        clamped_entry: entry_frames < layout.crossfade_frames,
        clamped_exit: exit_frames < layout.crossfade_frames,
    })
}

pub fn resolve_monitor_source(
    mode: MonitorMode,
    phase: PunchPhase,
    armed: bool,
    live_during_preroll: bool,
    live_during_postroll: bool,
) -> MonitorSource {
    if !armed {
        return MonitorSource::Playback;
    }
    match mode {
        MonitorMode::Off => MonitorSource::Muted,
        MonitorMode::InputAlways | MonitorMode::LowLatencyDirect => MonitorSource::LiveInput,
        MonitorMode::AutoInput | MonitorMode::TapeStyle => match phase {
            PunchPhase::Recording => MonitorSource::LiveInput,
            PunchPhase::CountIn | PunchPhase::PreRoll | PunchPhase::ArmedWaitingPunch => {
                if live_during_preroll {
                    MonitorSource::Blended
                } else {
                    MonitorSource::Playback
                }
            }
            PunchPhase::PostRoll => {
                if live_during_postroll {
                    MonitorSource::Blended
                } else {
                    MonitorSource::Playback
                }
            }
            PunchPhase::Idle | PunchPhase::Committed | PunchPhase::Aborted => {
                MonitorSource::Playback
            }
        },
    }
}

fn event_kind_for_monitor(source: MonitorSource) -> TransitionEventKind {
    match source {
        MonitorSource::Playback => TransitionEventKind::SwitchToPlayback,
        MonitorSource::LiveInput => TransitionEventKind::SwitchToLiveInput,
        MonitorSource::Blended => TransitionEventKind::SwitchToBlended,
        MonitorSource::Muted => TransitionEventKind::MuteMonitor,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMonitorEntry {
    pub track_id: u64,
    pub armed: bool,
    pub active_source: MonitorSource,
    pub phase: PunchPhase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorTransitionEvent {
    pub frame: u64,
    pub track_id: u64,
    pub kind: TransitionEventKind,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedPunchSegment {
    pub segment_id: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub mode: PunchMode,
}

impl RecordedPunchSegment {
    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorSchedulePlan {
    pub layout: PunchWindowLayout,
    pub events: Vec<MonitorTransitionEvent>,
    pub skipped_unarmed_tracks: BTreeSet<u64>,
}

pub fn build_monitor_schedule(
    config: &PunchTimelineConfig,
    track_ids: &[u64],
    armed_tracks: &BTreeSet<u64>,
) -> Result<MonitorSchedulePlan, PunchSpecError> {
    let layout = config.compute_window()?;
    let unique_tracks: BTreeSet<u64> = track_ids.iter().copied().collect();
    if unique_tracks.len() > MAX_TRACK_COUNT {
        return Err(PunchSpecError::TooManyTracks {
            count: unique_tracks.len(),
        });
    }
    let mut events = Vec::new();
    let mut skipped_unarmed_tracks = BTreeSet::new();

    for track_id in unique_tracks {
        let armed = armed_tracks.contains(&track_id);
        if !armed {
            skipped_unarmed_tracks.insert(track_id);
            continue;
        }
        let pre_src = resolve_monitor_source(
            config.monitor_mode,
            PunchPhase::PreRoll,
            true,
            config.monitor_preroll_live,
            config.monitor_postroll_live,
        );
        let rec_src = resolve_monitor_source(
            config.monitor_mode,
            PunchPhase::Recording,
            true,
            config.monitor_preroll_live,
            config.monitor_postroll_live,
        );
        let post_src = resolve_monitor_source(
            config.monitor_mode,
            PunchPhase::PostRoll,
            true,
            config.monitor_preroll_live,
            config.monitor_postroll_live,
        );

        events.push(MonitorTransitionEvent {
            frame: layout.preroll_start_frame,
            track_id,
            kind: event_kind_for_monitor(pre_src),
            reason_zh: String::from("进入预卷区间，应用预卷监听策略"),
        });
        events.push(MonitorTransitionEvent {
            frame: layout.capture_start_frame,
            track_id,
            kind: TransitionEventKind::BeginCapture,
            reason_zh: String::from("提前开启采集缓冲"),
        });
        if rec_src != pre_src {
            events.push(MonitorTransitionEvent {
                frame: layout.punch_in_frame,
                track_id,
                kind: event_kind_for_monitor(rec_src),
                reason_zh: String::from("到达打孔切入点，自动切换监听"),
            });
        }
        if post_src != rec_src {
            events.push(MonitorTransitionEvent {
                frame: layout.punch_out_frame,
                track_id,
                kind: event_kind_for_monitor(post_src),
                reason_zh: String::from("到达打孔切出点，自动切回监听"),
            });
        }
        events.push(MonitorTransitionEvent {
            frame: layout.capture_end_frame,
            track_id,
            kind: TransitionEventKind::EndCapture,
            reason_zh: String::from("后手柄缓冲采集完成"),
        });
    }

    events.sort_by_key(|event| (event.frame, event.track_id, event.kind));
    Ok(MonitorSchedulePlan {
        layout,
        events,
        skipped_unarmed_tracks,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SessionSnapshot {
    revision: u64,
    committed_len: usize,
    checksum: u64,
    punch_mode: PunchMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbortReport {
    pub reason: AbortReason,
    pub discarded_segments: usize,
    pub restored_revision: u64,
    pub restored_checksum: u64,
    pub checksum_matched: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PunchPrerollFsm {
    config: PunchTimelineConfig,
    layout: PunchWindowLayout,
    phase: PunchPhase,
    current_frame: u64,
    revision: u64,
    next_segment_id: u64,
    active_segment_start: Option<u64>,
    tracks: BTreeMap<u64, TrackMonitorEntry>,
    committed_segments: Vec<RecordedPunchSegment>,
    provisional_segments: Vec<RecordedPunchSegment>,
    history: Vec<PunchPhase>,
    snapshot: Option<SessionSnapshot>,
    abort_count: u64,
}

impl PunchPrerollFsm {
    pub fn new(config: PunchTimelineConfig) -> Result<Self, PunchSpecError> {
        let layout = config.compute_window()?;
        Ok(Self {
            config,
            layout,
            phase: PunchPhase::Idle,
            current_frame: layout.count_in_start_frame,
            revision: 0,
            next_segment_id: 1,
            active_segment_start: None,
            tracks: BTreeMap::new(),
            committed_segments: Vec::new(),
            provisional_segments: Vec::new(),
            history: vec![PunchPhase::Idle],
            snapshot: None,
            abort_count: 0,
        })
    }

    pub fn phase(&self) -> PunchPhase {
        self.phase
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn layout(&self) -> &PunchWindowLayout {
        &self.layout
    }

    pub fn tracks(&self) -> &BTreeMap<u64, TrackMonitorEntry> {
        &self.tracks
    }

    pub fn committed_segments(&self) -> &[RecordedPunchSegment] {
        &self.committed_segments
    }

    pub fn provisional_segments(&self) -> &[RecordedPunchSegment] {
        &self.provisional_segments
    }

    pub fn transition_history(&self) -> &[PunchPhase] {
        &self.history
    }

    pub fn abort_count(&self) -> u64 {
        self.abort_count
    }

    pub fn set_punch_mode(&mut self, mode: PunchMode) -> Result<(), PunchSpecError> {
        if self.phase.is_active() {
            return Err(PunchSpecError::ModeSwitchWhileActive);
        }
        self.config.punch_mode = mode;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_armed(&mut self, track_id: u64, armed: bool) -> Result<(), PunchSpecError> {
        if !self.tracks.contains_key(&track_id) && self.tracks.len() >= MAX_TRACK_COUNT {
            return Err(PunchSpecError::TooManyTracks {
                count: self.tracks.len() + 1,
            });
        }
        let source = resolve_monitor_source(
            self.config.monitor_mode,
            self.phase,
            armed,
            self.config.monitor_preroll_live,
            self.config.monitor_postroll_live,
        );
        self.tracks.insert(
            track_id,
            TrackMonitorEntry {
                track_id,
                armed,
                active_source: source,
                phase: self.phase,
            },
        );
        Ok(())
    }

    pub fn state_checksum(&self) -> u64 {
        let mut acc = FNV_OFFSET_BASIS;
        fn mix(state: &mut u64, value: u64) {
            *state ^= value;
            *state = state.wrapping_mul(FNV_PRIME);
        }
        mix(&mut acc, self.revision);
        mix(&mut acc, self.config.punch_mode as u64);
        mix(&mut acc, self.layout.punch_in_frame);
        mix(&mut acc, self.layout.punch_out_frame);
        mix(&mut acc, self.committed_segments.len() as u64);
        for seg in &self.committed_segments {
            mix(&mut acc, seg.segment_id);
            mix(&mut acc, seg.start_frame);
            mix(&mut acc, seg.end_frame);
            mix(&mut acc, seg.mode as u64);
        }
        acc
    }

    pub fn start(
        &mut self,
        start_frame: u64,
    ) -> Result<(PunchPhase, Vec<MonitorTransitionEvent>), PunchSpecError> {
        if !matches!(
            self.phase,
            PunchPhase::Idle | PunchPhase::Committed | PunchPhase::Aborted
        ) {
            return Err(PunchSpecError::InvalidTransition {
                from: self.phase,
                action_zh: "启动打孔会话",
            });
        }
        if !self.tracks.values().any(|entry| entry.armed) {
            return Err(PunchSpecError::NoArmedTrack);
        }
        if start_frame > self.layout.punch_in_frame {
            return Err(PunchSpecError::InvalidStartFrame {
                start_frame,
                in_frame: self.layout.punch_in_frame,
            });
        }
        self.snapshot = Some(SessionSnapshot {
            revision: self.revision,
            committed_len: self.committed_segments.len(),
            checksum: self.state_checksum(),
            punch_mode: self.config.punch_mode,
        });
        self.provisional_segments.clear();
        self.active_segment_start = None;
        self.current_frame = start_frame;

        let next =
            if self.config.count_in_frames > 0 && start_frame < self.layout.preroll_start_frame {
                PunchPhase::CountIn
            } else if start_frame < self.layout.punch_in_frame {
                PunchPhase::PreRoll
            } else if matches!(
                self.config.punch_mode,
                PunchMode::AutoPunch | PunchMode::LoopPunch
            ) {
                self.active_segment_start = Some(self.layout.punch_in_frame);
                PunchPhase::Recording
            } else {
                PunchPhase::ArmedWaitingPunch
            };

        let events = self.transition_to(next, start_frame);
        Ok((next, events))
    }

    pub fn advance_to(
        &mut self,
        target_frame: u64,
    ) -> Result<(PunchPhase, Vec<MonitorTransitionEvent>), PunchSpecError> {
        if !self.phase.is_active() {
            return Err(PunchSpecError::InvalidTransition {
                from: self.phase,
                action_zh: "推进播放头",
            });
        }
        if target_frame < self.current_frame {
            return Err(PunchSpecError::BackwardFrame {
                current_frame: self.current_frame,
                target_frame,
            });
        }
        self.current_frame = target_frame;

        let mut next = self.phase;
        match self.config.punch_mode {
            PunchMode::AutoPunch | PunchMode::LoopPunch => {
                if target_frame < self.layout.preroll_start_frame {
                    next = PunchPhase::CountIn;
                } else if target_frame < self.layout.punch_in_frame {
                    next = PunchPhase::PreRoll;
                } else if target_frame < self.layout.punch_out_frame {
                    if self.active_segment_start.is_none() {
                        self.active_segment_start = Some(self.layout.punch_in_frame);
                    }
                    next = PunchPhase::Recording;
                } else if target_frame < self.layout.postroll_end_frame {
                    if let Some(start) = self.active_segment_start.take() {
                        self.push_provisional(start, self.layout.punch_out_frame)?;
                    }
                    next = PunchPhase::PostRoll;
                } else {
                    if let Some(start) = self.active_segment_start.take() {
                        self.push_provisional(start, self.layout.punch_out_frame)?;
                    }
                    next = PunchPhase::Committed;
                    self.finalize_commit();
                }
            }
            PunchMode::ManualPunch | PunchMode::QuickPunch => {
                if self.phase == PunchPhase::Recording {
                    if target_frame >= self.layout.postroll_end_frame {
                        if let Some(start) = self.active_segment_start.take() {
                            self.push_provisional(start, self.layout.postroll_end_frame)?;
                        }
                        next = PunchPhase::Committed;
                        self.finalize_commit();
                    }
                } else if target_frame < self.layout.preroll_start_frame {
                    next = PunchPhase::CountIn;
                } else if target_frame < self.layout.punch_in_frame {
                    next = PunchPhase::PreRoll;
                } else if target_frame < self.layout.postroll_end_frame {
                    next = PunchPhase::ArmedWaitingPunch;
                } else {
                    next = PunchPhase::Committed;
                    self.finalize_commit();
                }
            }
        }

        if next == self.phase {
            return Ok((self.phase, Vec::new()));
        }
        let events = self.transition_to(next, target_frame);
        Ok((next, events))
    }

    pub fn trigger_punch_in(
        &mut self,
        frame: u64,
    ) -> Result<Vec<MonitorTransitionEvent>, PunchSpecError> {
        if !matches!(
            self.config.punch_mode,
            PunchMode::ManualPunch | PunchMode::QuickPunch
        ) {
            return Err(PunchSpecError::InvalidTransition {
                from: self.phase,
                action_zh: "手动切入",
            });
        }
        if !matches!(
            self.phase,
            PunchPhase::PreRoll | PunchPhase::ArmedWaitingPunch | PunchPhase::PostRoll
        ) {
            return Err(PunchSpecError::InvalidTransition {
                from: self.phase,
                action_zh: "手动切入",
            });
        }
        if frame < self.current_frame || frame >= self.config.timeline_length_frames {
            return Err(PunchSpecError::InvalidManualFrame { frame });
        }
        self.current_frame = frame;
        self.active_segment_start = Some(frame);
        Ok(self.transition_to(PunchPhase::Recording, frame))
    }

    pub fn trigger_punch_out(
        &mut self,
        frame: u64,
    ) -> Result<Vec<MonitorTransitionEvent>, PunchSpecError> {
        if self.phase != PunchPhase::Recording {
            return Err(PunchSpecError::InvalidTransition {
                from: self.phase,
                action_zh: "手动切出",
            });
        }
        let start = self
            .active_segment_start
            .ok_or(PunchSpecError::InvalidTransition {
                from: self.phase,
                action_zh: "手动切出",
            })?;
        if frame <= start || frame > self.config.timeline_length_frames {
            return Err(PunchSpecError::InvalidManualFrame { frame });
        }
        self.current_frame = frame;
        self.active_segment_start = None;
        self.push_provisional(start, frame)?;
        let next = if self.config.postroll_frames > 0 && frame < self.layout.postroll_end_frame {
            PunchPhase::PostRoll
        } else {
            self.finalize_commit();
            PunchPhase::Committed
        };
        Ok(self.transition_to(next, frame))
    }

    pub fn abort(&mut self, reason: AbortReason) -> Result<AbortReport, PunchSpecError> {
        if !self.phase.is_active() {
            return Err(PunchSpecError::NotActive);
        }
        let snapshot = self
            .snapshot
            .take()
            .ok_or(PunchSpecError::MissingSnapshot)?;
        let discarded_segments = self.provisional_segments.len();
        self.provisional_segments.clear();
        self.active_segment_start = None;
        self.committed_segments.truncate(snapshot.committed_len);
        self.revision = snapshot.revision;
        self.config.punch_mode = snapshot.punch_mode;
        self.abort_count = self.abort_count.saturating_add(1);
        let _ = self.transition_to(PunchPhase::Aborted, self.current_frame);
        let restored_checksum = self.state_checksum();
        Ok(AbortReport {
            reason,
            discarded_segments,
            restored_revision: self.revision,
            restored_checksum,
            checksum_matched: restored_checksum == snapshot.checksum,
        })
    }

    pub fn reset(&mut self) -> Result<(), PunchSpecError> {
        if self.phase.is_active() {
            return Err(PunchSpecError::InvalidTransition {
                from: self.phase,
                action_zh: "复位状态机",
            });
        }
        self.active_segment_start = None;
        self.snapshot = None;
        self.provisional_segments.clear();
        self.current_frame = self.layout.count_in_start_frame;
        self.history.clear();
        self.history.push(PunchPhase::Idle);
        self.phase = PunchPhase::Idle;
        for entry in self.tracks.values_mut() {
            entry.phase = PunchPhase::Idle;
            entry.active_source = resolve_monitor_source(
                self.config.monitor_mode,
                PunchPhase::Idle,
                entry.armed,
                self.config.monitor_preroll_live,
                self.config.monitor_postroll_live,
            );
        }
        Ok(())
    }

    fn push_provisional(&mut self, start_frame: u64, end_frame: u64) -> Result<(), PunchSpecError> {
        if end_frame <= start_frame {
            return Err(PunchSpecError::InvalidManualFrame { frame: end_frame });
        }
        let total = self
            .committed_segments
            .len()
            .saturating_add(self.provisional_segments.len());
        if total >= MAX_RECORDED_SEGMENTS {
            return Err(PunchSpecError::TooManySegments { count: total + 1 });
        }
        let segment_id = self.next_segment_id;
        self.next_segment_id = self.next_segment_id.saturating_add(1);
        self.provisional_segments.push(RecordedPunchSegment {
            segment_id,
            start_frame,
            end_frame,
            mode: self.config.punch_mode,
        });
        Ok(())
    }

    fn finalize_commit(&mut self) {
        self.committed_segments
            .append(&mut self.provisional_segments);
        self.snapshot = None;
        self.active_segment_start = None;
        self.revision = self.revision.saturating_add(1);
    }

    fn transition_to(&mut self, next: PunchPhase, frame: u64) -> Vec<MonitorTransitionEvent> {
        let mut events = Vec::new();
        self.phase = next;
        self.history.push(next);
        for entry in self.tracks.values_mut() {
            let prev_src = entry.active_source;
            let next_src = resolve_monitor_source(
                self.config.monitor_mode,
                next,
                entry.armed,
                self.config.monitor_preroll_live,
                self.config.monitor_postroll_live,
            );
            entry.phase = next;
            entry.active_source = next_src;
            if entry.armed && next_src != prev_src {
                events.push(MonitorTransitionEvent {
                    frame,
                    track_id: entry.track_id,
                    kind: event_kind_for_monitor(next_src),
                    reason_zh: format!("状态切至“{}”，自动切换监听源", next.label_zh()),
                });
            }
            if entry.armed && next == PunchPhase::Recording {
                events.push(MonitorTransitionEvent {
                    frame,
                    track_id: entry.track_id,
                    kind: TransitionEventKind::BeginCapture,
                    reason_zh: String::from("进入打孔录入阶段，开始采集"),
                });
            } else if entry.armed
                && matches!(
                    next,
                    PunchPhase::PostRoll | PunchPhase::Committed | PunchPhase::Aborted
                )
            {
                let kind = if next == PunchPhase::Aborted {
                    TransitionEventKind::RollbackSession
                } else {
                    TransitionEventKind::EndCapture
                };
                events.push(MonitorTransitionEvent {
                    frame,
                    track_id: entry.track_id,
                    kind,
                    reason_zh: format!("退出录入阶段：{}", next.label_zh()),
                });
            }
        }
        events
    }
}

#[cfg(test)]
mod tests;
