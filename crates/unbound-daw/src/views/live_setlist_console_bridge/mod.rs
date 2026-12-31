use std::collections::BTreeSet;
use std::fmt;

pub const CONSOLE_PRIMITIVE_BUDGET_CAP: usize = 1150;
pub const WATCHDOG_PRIMITIVE_BUDGET_CAP: usize = 950;
pub const COMBINED_LIVE_PRIMITIVE_BUDGET_CAP: usize = 2400;
pub const MIN_COMBINED_BUDGET_HEADROOM: usize = 300;
pub const MAX_VISIBLE_SONG_ROWS: usize = 16;
pub const MAX_VISIBLE_CUE_CHIPS: usize = 6;
pub const MIN_BPM_MILLIES: u32 = 20_000;
pub const MAX_BPM_MILLIES: u32 = 400_000;
pub const MAX_PRELOAD_PROGRESS_PERMILLE: u16 = 1000;
pub const DEFAULT_TICKS_PER_QUARTER: u64 = 480;
pub const MAX_CROSSFADE_MS: u32 = 10_000;

const BASE_CHROME_PRIMITIVES: usize = 96;
const PRIMITIVES_PER_SONG_ROW: usize = 48;
const PRIMITIVES_PER_CUE_CHIP: usize = 34;
const LOCK_BANNER_PRIMITIVES: usize = 18;
const NOTICE_BANNER_PRIMITIVES: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CoreSongTransitionMode {
    Immediate,
    BarQuantized,
    EndOfSection,
    EndOfSong,
    ManualArmOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CorePreloadSlotState {
    Empty,
    Preloading { progress_permille: u16 },
    Ready,
    Active,
    Cooldown,
    Failed { code: u16 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreSetlistSectionCue {
    pub cue_id: String,
    pub label: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub loop_enabled: bool,
    pub jump_allowed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreSetlistSongEntry {
    pub song_id: String,
    pub title: String,
    pub bpm_millies: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub key_signature: String,
    pub transition_mode: CoreSongTransitionMode,
    pub crossfade_ms: u32,
    pub preload_lead_ms: u32,
    pub target_latency_us: u32,
    pub cues: Vec<CoreSetlistSectionCue>,
    pub notes: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreSetlistSnapshot {
    pub setlist_id: String,
    pub display_name: String,
    pub show_locked: bool,
    pub songs: Vec<CoreSetlistSongEntry>,
    pub active_index: Option<usize>,
    pub armed_index: Option<usize>,
    pub active_cue_index: usize,
    pub cue_progress_permille: u16,
    pub cue_countdown_bars: u16,
    pub preload_states: Vec<CorePreloadSlotState>,
    pub effective_latency_us: u32,
    pub crossfade_progress_permille: u16,
    pub bypassed_insert_count: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum TransitionMode {
    #[default]
    BarQuantized,
    BeatQuantized,
    Immediate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum PreloadSlotState {
    #[default]
    Idle,
    Loading,
    Ready,
    Degraded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum SetlistFilter {
    #[default]
    All,
    ReadyOnly,
    ArmedOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum DawThemeKind {
    #[default]
    Dark,
    Light,
    WarmAnalog,
    HighContrast,
}

impl DawThemeKind {
    pub const ALL: [Self; 4] = [
        Self::Dark,
        Self::Light,
        Self::WarmAnalog,
        Self::HighContrast,
    ];
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SectionCueItem {
    pub cue_id: String,
    pub label: String,
    pub bars_total: u16,
    pub summary_line: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SetlistSongItem {
    pub song_id: String,
    pub order_number: u16,
    pub title: String,
    pub bpm: u16,
    pub meter_numerator: u8,
    pub meter_denominator: u8,
    pub key_name: String,
    pub preload_state: PreloadSlotState,
    pub preload_progress: f32,
    pub cues: Vec<SectionCueItem>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LiveSetlistConsoleAction {
    ArmSong(usize),
    ArmNext,
    TriggerSwitchNow,
    ToggleShowLock,
    JumpCue(String),
    SelectFilter(SetlistFilter),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CoreSetlistCommand {
    ArmSong { index: usize },
    ArmNext,
    TriggerImmediateSwitch,
    ToggleShowLock,
    JumpToCue { cue_id: String },
    UpdateFilter { filter: SetlistFilter },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PrimitiveBudgetReport {
    pub console_primitives: usize,
    pub watchdog_primitives: usize,
    pub combined_primitives: usize,
    pub headroom: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConsoleViewProjection {
    pub songs: Vec<SetlistSongItem>,
    pub active_song_index: Option<usize>,
    pub armed_song_index: Option<usize>,
    pub active_cue_index: usize,
    pub cue_progress: f32,
    pub cue_countdown_bars: u16,
    pub show_locked: bool,
    pub filter: SetlistFilter,
    pub total_latency_ms: f32,
    pub transition_mode: TransitionMode,
    pub transition_label: &'static str,
    pub crossfade_ms: u16,
    pub crossfade_progress: f32,
    pub bypassed_insert_count: u32,
    pub theme: DawThemeKind,
    pub theme_label: &'static str,
    pub preload_badges: Vec<String>,
    pub budget: PrimitiveBudgetReport,
    pub status_notice: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SetlistConsoleBridgeError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidBpm {
        song_id: String,
        bpm_millies: u32,
    },
    InvalidTimeSignature {
        song_id: String,
        numerator: u8,
        denominator: u8,
    },
    InvalidCueRange {
        song_id: String,
        cue_id: String,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidPreloadProgress {
        progress_permille: u16,
    },
    InvalidCueProgress {
        progress_permille: u16,
    },
    InvalidCrossfadeProgress {
        progress_permille: u16,
    },
    CrossfadeOutOfRange {
        song_id: String,
        crossfade_ms: u32,
    },
    DuplicateSongId {
        song_id: String,
    },
    DuplicateCueId {
        song_id: String,
        cue_id: String,
    },
    IndexOutOfBounds {
        field: &'static str,
        index: usize,
        len: usize,
    },
    PreloadCountMismatch {
        songs_len: usize,
        preload_len: usize,
    },
    PrimitiveBudgetExceeded {
        scope: &'static str,
        used: usize,
        cap: usize,
    },
    ShowLockedActionRejected {
        action_name: &'static str,
    },
    NoArmedSong,
    UnknownCueId {
        song_id: String,
        cue_id: String,
    },
    SongListEmpty,
}

impl fmt::Display for SetlistConsoleBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段“{field}”不能为空或仅包含空白字符")
            }
            Self::InvalidBpm {
                song_id,
                bpm_millies,
            } => {
                write!(
                    f,
                    "曲目“{song_id}”的速度值 {bpm_millies} 超出允许范围（{MIN_BPM_MILLIES}..={MAX_BPM_MILLIES}）"
                )
            }
            Self::InvalidTimeSignature {
                song_id,
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "曲目“{song_id}”的拍号 {numerator}/{denominator} 无效，分子须大于 0 且分母须为 2 的幂"
                )
            }
            Self::InvalidCueRange {
                song_id,
                cue_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "曲目“{song_id}”的段落“{cue_id}”范围无效：结束刻 {end_tick} 须大于起始刻 {start_tick}"
                )
            }
            Self::InvalidPreloadProgress { progress_permille } => {
                write!(
                    f,
                    "预加载进度千分比 {progress_permille} 超出允许范围（0..={MAX_PRELOAD_PROGRESS_PERMILLE}）"
                )
            }
            Self::InvalidCueProgress { progress_permille } => {
                write!(
                    f,
                    "段落进度千分比 {progress_permille} 超出允许范围（0..={MAX_PRELOAD_PROGRESS_PERMILLE}）"
                )
            }
            Self::InvalidCrossfadeProgress { progress_permille } => {
                write!(
                    f,
                    "交叉淡化进度千分比 {progress_permille} 超出允许范围（0..={MAX_PRELOAD_PROGRESS_PERMILLE}）"
                )
            }
            Self::CrossfadeOutOfRange {
                song_id,
                crossfade_ms,
            } => {
                write!(
                    f,
                    "曲目“{song_id}”的交叉淡化时长 {crossfade_ms} 毫秒超出允许范围（0..={MAX_CROSSFADE_MS}）"
                )
            }
            Self::DuplicateSongId { song_id } => {
                write!(f, "存在重复的曲目标识“{song_id}”")
            }
            Self::DuplicateCueId { song_id, cue_id } => {
                write!(f, "曲目“{song_id}”内存在重复的段落标识“{cue_id}”")
            }
            Self::IndexOutOfBounds { field, index, len } => {
                write!(
                    f,
                    "索引字段“{field}”的值 {index} 越界（当前列表长度为 {len}）"
                )
            }
            Self::PreloadCountMismatch {
                songs_len,
                preload_len,
            } => {
                write!(
                    f,
                    "曲目数量 {songs_len} 与预加载槽位数量 {preload_len} 不一致"
                )
            }
            Self::PrimitiveBudgetExceeded { scope, used, cap } => {
                write!(f, "{scope}图元预算超限：当前 {used}，上限 {cap}")
            }
            Self::ShowLockedActionRejected { action_name } => {
                write!(f, "演出锁定中，已拦截操作“{action_name}”")
            }
            Self::NoArmedSong => write!(f, "当前未布防待切换曲目，无法执行立即切换"),
            Self::UnknownCueId { song_id, cue_id } => {
                write!(f, "曲目“{song_id}”中不存在段落标识“{cue_id}”")
            }
            Self::SongListEmpty => write!(f, "当前演出曲目表为空，无法执行切换操作"),
        }
    }
}

impl std::error::Error for SetlistConsoleBridgeError {}

#[must_use]
pub const fn format_theme_label(theme: DawThemeKind) -> &'static str {
    match theme {
        DawThemeKind::Dark => "深色舞台",
        DawThemeKind::Light => "明亮排练",
        DawThemeKind::WarmAnalog => "暖色模拟",
        DawThemeKind::HighContrast => "高对比度",
    }
}

#[must_use]
pub const fn format_transition_label(mode: CoreSongTransitionMode) -> &'static str {
    match mode {
        CoreSongTransitionMode::Immediate => "立即切换",
        CoreSongTransitionMode::BarQuantized => "小节边界切换",
        CoreSongTransitionMode::EndOfSection => "段落结束切换",
        CoreSongTransitionMode::EndOfSong => "曲目结束切换",
        CoreSongTransitionMode::ManualArmOnly => "仅手动确认切换",
    }
}

#[must_use]
pub const fn map_core_transition_to_ui(
    mode: CoreSongTransitionMode,
) -> (TransitionMode, &'static str) {
    match mode {
        CoreSongTransitionMode::Immediate => (TransitionMode::Immediate, "即时平滑"),
        CoreSongTransitionMode::BarQuantized => (TransitionMode::BarQuantized, "按小节对齐"),
        CoreSongTransitionMode::EndOfSection => (TransitionMode::BarQuantized, "段落结束对齐"),
        CoreSongTransitionMode::EndOfSong => (TransitionMode::BarQuantized, "曲目结束对齐"),
        CoreSongTransitionMode::ManualArmOnly => (TransitionMode::BeatQuantized, "仅手动确认"),
    }
}

#[must_use]
pub const fn map_ui_transition_to_core(mode: TransitionMode) -> CoreSongTransitionMode {
    match mode {
        TransitionMode::BarQuantized => CoreSongTransitionMode::BarQuantized,
        TransitionMode::BeatQuantized => CoreSongTransitionMode::ManualArmOnly,
        TransitionMode::Immediate => CoreSongTransitionMode::Immediate,
    }
}

pub fn map_core_preload_to_ui(
    state: CorePreloadSlotState,
) -> Result<(PreloadSlotState, f32, String), SetlistConsoleBridgeError> {
    match state {
        CorePreloadSlotState::Empty => Ok((PreloadSlotState::Idle, 0.0, "待加载".to_string())),
        CorePreloadSlotState::Preloading { progress_permille } => {
            if progress_permille > MAX_PRELOAD_PROGRESS_PERMILLE {
                return Err(SetlistConsoleBridgeError::InvalidPreloadProgress {
                    progress_permille,
                });
            }
            let ratio = f32::from(progress_permille) / f32::from(MAX_PRELOAD_PROGRESS_PERMILLE);
            let percent = progress_permille / 10;
            Ok((
                PreloadSlotState::Loading,
                ratio,
                format!("预载中 {percent}%"),
            ))
        }
        CorePreloadSlotState::Ready => Ok((PreloadSlotState::Ready, 1.0, "已就绪".to_string())),
        CorePreloadSlotState::Active => Ok((PreloadSlotState::Ready, 1.0, "演出中".to_string())),
        CorePreloadSlotState::Cooldown => Ok((PreloadSlotState::Idle, 0.0, "冷却回收".to_string())),
        CorePreloadSlotState::Failed { code } => Ok((
            PreloadSlotState::Degraded,
            0.0,
            format!("加载失败（错误码 {code}）"),
        )),
    }
}

pub fn format_preload_badge(
    state: CorePreloadSlotState,
) -> Result<String, SetlistConsoleBridgeError> {
    let (_, _, badge) = map_core_preload_to_ui(state)?;
    Ok(badge)
}

pub fn map_core_cue_to_ui(
    song_id: &str,
    cue: &CoreSetlistSectionCue,
    time_sig_num: u8,
    time_sig_den: u8,
) -> Result<SectionCueItem, SetlistConsoleBridgeError> {
    if cue.cue_id.trim().is_empty() {
        return Err(SetlistConsoleBridgeError::EmptyIdentifier { field: "cue_id" });
    }
    if cue.end_tick <= cue.start_tick {
        return Err(SetlistConsoleBridgeError::InvalidCueRange {
            song_id: song_id.to_string(),
            cue_id: cue.cue_id.clone(),
            start_tick: cue.start_tick,
            end_tick: cue.end_tick,
        });
    }
    if time_sig_num == 0 || time_sig_den == 0 || !time_sig_den.is_power_of_two() {
        return Err(SetlistConsoleBridgeError::InvalidTimeSignature {
            song_id: song_id.to_string(),
            numerator: time_sig_num,
            denominator: time_sig_den,
        });
    }
    let duration_ticks = cue.end_tick.saturating_sub(cue.start_tick);
    let ticks_per_beat = (DEFAULT_TICKS_PER_QUARTER.saturating_mul(4)) / u64::from(time_sig_den);
    let ticks_per_bar = ticks_per_beat
        .saturating_mul(u64::from(time_sig_num))
        .max(1);
    let rounded_bars =
        duration_ticks.saturating_add(ticks_per_bar.saturating_sub(1)) / ticks_per_bar;
    let bars_total = u16::try_from(rounded_bars.max(1)).unwrap_or(u16::MAX);
    let loop_text = if cue.loop_enabled {
        "循环开启"
    } else {
        "单次播放"
    };
    let jump_text = if cue.jump_allowed {
        "可跳转"
    } else {
        "锁定段落"
    };
    let label = if cue.label.trim().is_empty() {
        cue.cue_id.clone()
    } else {
        cue.label.clone()
    };
    let summary_line = format!("{label}，{bars_total} 小节，{loop_text}，{jump_text}");
    Ok(SectionCueItem {
        cue_id: cue.cue_id.clone(),
        label,
        bars_total,
        summary_line,
    })
}

pub fn map_core_song_to_ui(
    order_number: u16,
    song: &CoreSetlistSongEntry,
    preload_state: CorePreloadSlotState,
) -> Result<SetlistSongItem, SetlistConsoleBridgeError> {
    if song.song_id.trim().is_empty() {
        return Err(SetlistConsoleBridgeError::EmptyIdentifier { field: "song_id" });
    }
    if !(MIN_BPM_MILLIES..=MAX_BPM_MILLIES).contains(&song.bpm_millies) {
        return Err(SetlistConsoleBridgeError::InvalidBpm {
            song_id: song.song_id.clone(),
            bpm_millies: song.bpm_millies,
        });
    }
    if song.time_sig_num == 0 || song.time_sig_den == 0 || !song.time_sig_den.is_power_of_two() {
        return Err(SetlistConsoleBridgeError::InvalidTimeSignature {
            song_id: song.song_id.clone(),
            numerator: song.time_sig_num,
            denominator: song.time_sig_den,
        });
    }
    if song.crossfade_ms > MAX_CROSSFADE_MS {
        return Err(SetlistConsoleBridgeError::CrossfadeOutOfRange {
            song_id: song.song_id.clone(),
            crossfade_ms: song.crossfade_ms,
        });
    }
    let (ui_preload, preload_progress, _) = map_core_preload_to_ui(preload_state)?;
    let mut seen_cues = BTreeSet::new();
    let mut cues = Vec::with_capacity(song.cues.len());
    for cue in &song.cues {
        if !seen_cues.insert(cue.cue_id.as_str()) {
            return Err(SetlistConsoleBridgeError::DuplicateCueId {
                song_id: song.song_id.clone(),
                cue_id: cue.cue_id.clone(),
            });
        }
        cues.push(map_core_cue_to_ui(
            &song.song_id,
            cue,
            song.time_sig_num,
            song.time_sig_den,
        )?);
    }
    let bpm_rounded = song.bpm_millies.saturating_add(500) / 1000;
    let bpm = u16::try_from(bpm_rounded).unwrap_or(u16::MAX);
    let title = if song.title.trim().is_empty() {
        format!("第 {order_number:02} 首演出曲目")
    } else {
        song.title.clone()
    };
    let key_name = if song.key_signature.trim().is_empty() {
        "未指定调性".to_string()
    } else {
        song.key_signature.clone()
    };
    Ok(SetlistSongItem {
        song_id: song.song_id.clone(),
        order_number,
        title,
        bpm,
        meter_numerator: song.time_sig_num,
        meter_denominator: song.time_sig_den,
        key_name,
        preload_state: ui_preload,
        preload_progress,
        cues,
    })
}

#[must_use]
pub fn estimate_console_primitives(
    visible_songs: usize,
    visible_cues: usize,
    show_locked: bool,
    has_notice: bool,
) -> usize {
    let songs_clamped = visible_songs.min(MAX_VISIBLE_SONG_ROWS);
    let cues_clamped = visible_cues.min(MAX_VISIBLE_CUE_CHIPS);
    let lock_cost = if show_locked {
        LOCK_BANNER_PRIMITIVES
    } else {
        0
    };
    let notice_cost = if has_notice {
        NOTICE_BANNER_PRIMITIVES
    } else {
        0
    };
    BASE_CHROME_PRIMITIVES
        .saturating_add(songs_clamped.saturating_mul(PRIMITIVES_PER_SONG_ROW))
        .saturating_add(cues_clamped.saturating_mul(PRIMITIVES_PER_CUE_CHIP))
        .saturating_add(lock_cost)
        .saturating_add(notice_cost)
}

pub fn verify_primitive_budget(
    console_primitives: usize,
    watchdog_primitives: usize,
) -> Result<PrimitiveBudgetReport, SetlistConsoleBridgeError> {
    if console_primitives > CONSOLE_PRIMITIVE_BUDGET_CAP {
        return Err(SetlistConsoleBridgeError::PrimitiveBudgetExceeded {
            scope: "曲目表控制台",
            used: console_primitives,
            cap: CONSOLE_PRIMITIVE_BUDGET_CAP,
        });
    }
    if watchdog_primitives > WATCHDOG_PRIMITIVE_BUDGET_CAP {
        return Err(SetlistConsoleBridgeError::PrimitiveBudgetExceeded {
            scope: "冗余热备看门狗",
            used: watchdog_primitives,
            cap: WATCHDOG_PRIMITIVE_BUDGET_CAP,
        });
    }
    let combined_primitives = console_primitives.saturating_add(watchdog_primitives);
    if combined_primitives > COMBINED_LIVE_PRIMITIVE_BUDGET_CAP {
        return Err(SetlistConsoleBridgeError::PrimitiveBudgetExceeded {
            scope: "现场演出联合视图",
            used: combined_primitives,
            cap: COMBINED_LIVE_PRIMITIVE_BUDGET_CAP,
        });
    }
    let headroom = COMBINED_LIVE_PRIMITIVE_BUDGET_CAP.saturating_sub(combined_primitives);
    if headroom < MIN_COMBINED_BUDGET_HEADROOM {
        return Err(SetlistConsoleBridgeError::PrimitiveBudgetExceeded {
            scope: "现场演出联合视图余量",
            used: combined_primitives,
            cap: COMBINED_LIVE_PRIMITIVE_BUDGET_CAP.saturating_sub(MIN_COMBINED_BUDGET_HEADROOM),
        });
    }
    Ok(PrimitiveBudgetReport {
        console_primitives,
        watchdog_primitives,
        combined_primitives,
        headroom,
    })
}

pub fn project_console_state(
    snapshot: &CoreSetlistSnapshot,
    filter: SetlistFilter,
    theme: DawThemeKind,
    watchdog_primitives: usize,
) -> Result<ConsoleViewProjection, SetlistConsoleBridgeError> {
    if snapshot.setlist_id.trim().is_empty() {
        return Err(SetlistConsoleBridgeError::EmptyIdentifier {
            field: "setlist_id",
        });
    }
    if snapshot.songs.len() != snapshot.preload_states.len() {
        return Err(SetlistConsoleBridgeError::PreloadCountMismatch {
            songs_len: snapshot.songs.len(),
            preload_len: snapshot.preload_states.len(),
        });
    }
    if snapshot.cue_progress_permille > MAX_PRELOAD_PROGRESS_PERMILLE {
        return Err(SetlistConsoleBridgeError::InvalidCueProgress {
            progress_permille: snapshot.cue_progress_permille,
        });
    }
    if snapshot.crossfade_progress_permille > MAX_PRELOAD_PROGRESS_PERMILLE {
        return Err(SetlistConsoleBridgeError::InvalidCrossfadeProgress {
            progress_permille: snapshot.crossfade_progress_permille,
        });
    }
    if let Some(index) = snapshot.active_index
        && index >= snapshot.songs.len()
    {
        return Err(SetlistConsoleBridgeError::IndexOutOfBounds {
            field: "active_index",
            index,
            len: snapshot.songs.len(),
        });
    }
    if let Some(index) = snapshot.armed_index
        && index >= snapshot.songs.len()
    {
        return Err(SetlistConsoleBridgeError::IndexOutOfBounds {
            field: "armed_index",
            index,
            len: snapshot.songs.len(),
        });
    }

    let mut seen_songs = BTreeSet::new();
    let mut ui_songs = Vec::with_capacity(snapshot.songs.len());
    let mut preload_badges = Vec::with_capacity(snapshot.songs.len());

    for (idx, song) in snapshot.songs.iter().enumerate() {
        if !seen_songs.insert(song.song_id.as_str()) {
            return Err(SetlistConsoleBridgeError::DuplicateSongId {
                song_id: song.song_id.clone(),
            });
        }
        let preload = snapshot.preload_states[idx];
        let (_, _, badge) = map_core_preload_to_ui(preload)?;
        let order_number = u16::try_from(idx.saturating_add(1)).unwrap_or(u16::MAX);
        ui_songs.push(map_core_song_to_ui(order_number, song, preload)?);
        preload_badges.push(badge);
    }

    let active_song_opt = snapshot
        .active_index
        .and_then(|idx| snapshot.songs.get(idx));
    let (transition_mode, transition_label) = match active_song_opt {
        Some(song) => map_core_transition_to_ui(song.transition_mode),
        None => (TransitionMode::BarQuantized, "按小节对齐"),
    };
    let crossfade_ms = match active_song_opt {
        Some(song) => u16::try_from(song.crossfade_ms).unwrap_or(u16::MAX),
        None => 0,
    };
    let active_cue_count = active_song_opt.map_or(0, |song| song.cues.len());
    if active_cue_count > 0 && snapshot.active_cue_index >= active_cue_count {
        return Err(SetlistConsoleBridgeError::IndexOutOfBounds {
            field: "active_cue_index",
            index: snapshot.active_cue_index,
            len: active_cue_count,
        });
    }

    let visible_songs = ui_songs
        .iter()
        .enumerate()
        .filter(|(idx, song)| match filter {
            SetlistFilter::All => true,
            SetlistFilter::ReadyOnly => matches!(song.preload_state, PreloadSlotState::Ready),
            SetlistFilter::ArmedOnly => snapshot.armed_index == Some(*idx),
        })
        .count()
        .min(MAX_VISIBLE_SONG_ROWS);

    let status_notice = if snapshot.show_locked {
        "演出锁定中，切换与跳转已受保护".to_string()
    } else if let Some(armed_idx) = snapshot.armed_index {
        let title = ui_songs
            .get(armed_idx)
            .map_or("未知曲目", |s| s.title.as_str());
        format!("待切换：{title}")
    } else {
        "未选择待切换曲目".to_string()
    };

    let console_primitives =
        estimate_console_primitives(visible_songs, active_cue_count, snapshot.show_locked, true);
    let budget = verify_primitive_budget(console_primitives, watchdog_primitives)?;

    Ok(ConsoleViewProjection {
        songs: ui_songs,
        active_song_index: snapshot.active_index,
        armed_song_index: snapshot.armed_index,
        active_cue_index: snapshot.active_cue_index,
        cue_progress: f32::from(snapshot.cue_progress_permille)
            / f32::from(MAX_PRELOAD_PROGRESS_PERMILLE),
        cue_countdown_bars: snapshot.cue_countdown_bars,
        show_locked: snapshot.show_locked,
        filter,
        total_latency_ms: snapshot.effective_latency_us as f32 / 1000.0,
        transition_mode,
        transition_label,
        crossfade_ms,
        crossfade_progress: f32::from(snapshot.crossfade_progress_permille)
            / f32::from(MAX_PRELOAD_PROGRESS_PERMILLE),
        bypassed_insert_count: snapshot.bypassed_insert_count,
        theme,
        theme_label: format_theme_label(theme),
        preload_badges,
        budget,
        status_notice,
    })
}

pub fn translate_console_action(
    action: LiveSetlistConsoleAction,
    show_locked: bool,
    song_count: usize,
    active_song_id: &str,
    active_song_cues: &[String],
    armed_index: Option<usize>,
) -> Result<CoreSetlistCommand, SetlistConsoleBridgeError> {
    match action {
        LiveSetlistConsoleAction::ToggleShowLock => Ok(CoreSetlistCommand::ToggleShowLock),
        LiveSetlistConsoleAction::SelectFilter(filter) => {
            Ok(CoreSetlistCommand::UpdateFilter { filter })
        }
        LiveSetlistConsoleAction::ArmSong(index) => {
            if show_locked {
                return Err(SetlistConsoleBridgeError::ShowLockedActionRejected {
                    action_name: "布防指定曲目",
                });
            }
            if song_count == 0 {
                return Err(SetlistConsoleBridgeError::SongListEmpty);
            }
            if index >= song_count {
                return Err(SetlistConsoleBridgeError::IndexOutOfBounds {
                    field: "ArmSong",
                    index,
                    len: song_count,
                });
            }
            Ok(CoreSetlistCommand::ArmSong { index })
        }
        LiveSetlistConsoleAction::ArmNext => {
            if show_locked {
                return Err(SetlistConsoleBridgeError::ShowLockedActionRejected {
                    action_name: "布防下一首",
                });
            }
            if song_count == 0 {
                return Err(SetlistConsoleBridgeError::SongListEmpty);
            }
            Ok(CoreSetlistCommand::ArmNext)
        }
        LiveSetlistConsoleAction::TriggerSwitchNow => {
            if show_locked {
                return Err(SetlistConsoleBridgeError::ShowLockedActionRejected {
                    action_name: "立即切换",
                });
            }
            if song_count == 0 {
                return Err(SetlistConsoleBridgeError::SongListEmpty);
            }
            let Some(target) = armed_index else {
                return Err(SetlistConsoleBridgeError::NoArmedSong);
            };
            if target >= song_count {
                return Err(SetlistConsoleBridgeError::IndexOutOfBounds {
                    field: "armed_index",
                    index: target,
                    len: song_count,
                });
            }
            Ok(CoreSetlistCommand::TriggerImmediateSwitch)
        }
        LiveSetlistConsoleAction::JumpCue(cue_id) => {
            if show_locked {
                return Err(SetlistConsoleBridgeError::ShowLockedActionRejected {
                    action_name: "跳转段落",
                });
            }
            if cue_id.trim().is_empty() {
                return Err(SetlistConsoleBridgeError::EmptyIdentifier { field: "cue_id" });
            }
            if !active_song_cues.iter().any(|existing| existing == &cue_id) {
                return Err(SetlistConsoleBridgeError::UnknownCueId {
                    song_id: active_song_id.to_string(),
                    cue_id,
                });
            }
            Ok(CoreSetlistCommand::JumpToCue { cue_id })
        }
    }
}

#[cfg(test)]
mod tests;
