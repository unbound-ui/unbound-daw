use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_SONGS_PER_SETLIST: usize = 128;
const MAX_CUES_PER_SONG: usize = 64;
const MAX_TRANSITION_MS: u64 = 30_000;
const MAX_PRELOAD_WINDOW_MS: u64 = 60_000;
const MAX_AUTO_PAGE_LEAD_MS: u64 = 15_000;
const MIN_LOCK_HOLD_MS: u64 = 200;
const MAX_LOCK_HOLD_MS: u64 = 5_000;
const MIN_DOUBLE_TAP_WINDOW_MS: u64 = 100;
const MAX_DOUBLE_TAP_WINDOW_MS: u64 = 1_500;
const MIN_BPM_X100: u32 = 2_000;
const MAX_BPM_X100: u32 = 40_000;
const SCHEMA_TAG: &str = "LIVE_SETLIST_CUE_CHAIN_SPEC_V1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CueChainSpecError {
    EmptyIdentifier { field: &'static str },
    DuplicateSongId { id: String },
    DuplicateCueId { id: String },
    UnknownSong { id: String },
    UnknownCue { id: String },
    CycleDetected { from: String, to: String },
    InvalidTransitionDuration { ms: u64 },
    InvalidPreloadWindow { ms: u64 },
    InvalidAutoPageLead { ms: u64 },
    InvalidLockHoldDuration { ms: u64 },
    InvalidDoubleTapWindow { ms: u64 },
    LockedActionRejected { reason: String },
    EmptySetlist,
    InvalidPageIndex { index: usize, total: usize },
    InvalidTotalPages { song_id: String },
    InvalidDuration { song_id: String },
    InvalidBarPosition { bar: u32 },
    CapacityExceeded { kind: &'static str, limit: usize },
    InvalidBpm { bpm_x100: u32 },
    InvalidCodecInput { detail: String },
}

impl fmt::Display for CueChainSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段「{field}」不能为空"),
            Self::DuplicateSongId { id } => write!(f, "检测到重复的曲目编号：{id}"),
            Self::DuplicateCueId { id } => write!(f, "检测到重复的提示点编号：{id}"),
            Self::UnknownSong { id } => write!(f, "未找到指定曲目：{id}"),
            Self::UnknownCue { id } => write!(f, "未找到指定提示点：{id}"),
            Self::CycleDetected { from, to } => {
                write!(f, "检测到提示点串联环路：{from} 指向 {to}")
            }
            Self::InvalidTransitionDuration { ms } => {
                write!(f, "过渡时长超出有效范围（0 至 30000 毫秒）：{ms}")
            }
            Self::InvalidPreloadWindow { ms } => {
                write!(f, "预加载窗口超出有效范围（0 至 60000 毫秒）：{ms}")
            }
            Self::InvalidAutoPageLead { ms } => {
                write!(f, "自动翻页提前量超出有效范围（0 至 15000 毫秒）：{ms}")
            }
            Self::InvalidLockHoldDuration { ms } => {
                write!(
                    f,
                    "防误触长按解锁时长超出有效范围（200 至 5000 毫秒）：{ms}"
                )
            }
            Self::InvalidDoubleTapWindow { ms } => {
                write!(f, "双击确认窗口超出有效范围（100 至 1500 毫秒）：{ms}")
            }
            Self::LockedActionRejected { reason } => {
                write!(f, "演出防误触锁已启用，拒绝执行操作：{reason}")
            }
            Self::EmptySetlist => write!(f, "曲目单至少需要包含一首曲目"),
            Self::InvalidPageIndex { index, total } => {
                write!(f, "乐谱页码越界：{index}（总页数：{total}）")
            }
            Self::InvalidTotalPages { song_id } => {
                write!(f, "曲目「{song_id}」总页数必须大于零")
            }
            Self::InvalidDuration { song_id } => {
                write!(f, "曲目「{song_id}」时长必须大于零")
            }
            Self::InvalidBarPosition { bar } => write!(f, "小节位置必须从 1 开始，当前为：{bar}"),
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{kind}数量超出规范上限：{limit}")
            }
            Self::InvalidBpm { bpm_x100 } => {
                write!(
                    f,
                    "曲目速度值超出有效范围（20.00 至 400.00 BPM）：{bpm_x100}"
                )
            }
            Self::InvalidCodecInput { detail } => {
                write!(f, "规范文本解析失败：{detail}")
            }
        }
    }
}

impl Error for CueChainSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CueTriggerKind {
    Manual,
    BarQuantized,
    FollowNext,
    TimecodeLocked,
    MidiProgramChange,
}

impl CueTriggerKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Manual => "手动触发",
            Self::BarQuantized => "小节量化",
            Self::FollowNext => "自动串联",
            Self::TimecodeLocked => "时间码锁定",
            Self::MidiProgramChange => "控制程序切换",
        }
    }

    fn as_code(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::BarQuantized => "bar_quantized",
            Self::FollowNext => "follow_next",
            Self::TimecodeLocked => "timecode_locked",
            Self::MidiProgramChange => "midi_pc",
        }
    }

    fn from_code(code: &str) -> Result<Self, CueChainSpecError> {
        match code {
            "manual" => Ok(Self::Manual),
            "bar_quantized" => Ok(Self::BarQuantized),
            "follow_next" => Ok(Self::FollowNext),
            "timecode_locked" => Ok(Self::TimecodeLocked),
            "midi_pc" => Ok(Self::MidiProgramChange),
            other => Err(CueChainSpecError::InvalidCodecInput {
                detail: format!("未知提示点触发类型：{other}"),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionPolicy {
    Immediate,
    EndOfBar,
    EndOfSection,
    Crossfade { duration_ms: u64 },
    HoldForApproval,
}

impl TransitionPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即切换",
            Self::EndOfBar => "小节末尾切换",
            Self::EndOfSection => "段落末尾切换",
            Self::Crossfade { .. } => "等功率交叉淡化",
            Self::HoldForApproval => "等待人工确认",
        }
    }

    pub fn crossfade_ms(self) -> u64 {
        match self {
            Self::Crossfade { duration_ms } => duration_ms,
            Self::Immediate | Self::EndOfBar | Self::EndOfSection | Self::HoldForApproval => 0,
        }
    }

    fn as_code(self) -> String {
        match self {
            Self::Immediate => "immediate".to_string(),
            Self::EndOfBar => "end_of_bar".to_string(),
            Self::EndOfSection => "end_of_section".to_string(),
            Self::Crossfade { duration_ms } => format!("crossfade:{duration_ms}"),
            Self::HoldForApproval => "hold".to_string(),
        }
    }

    fn from_code(code: &str) -> Result<Self, CueChainSpecError> {
        if code == "immediate" {
            Ok(Self::Immediate)
        } else if code == "end_of_bar" {
            Ok(Self::EndOfBar)
        } else if code == "end_of_section" {
            Ok(Self::EndOfSection)
        } else if code == "hold" {
            Ok(Self::HoldForApproval)
        } else if let Some(rest) = code.strip_prefix("crossfade:") {
            let duration_ms =
                rest.parse::<u64>()
                    .map_err(|_| CueChainSpecError::InvalidCodecInput {
                        detail: format!("无法解析交叉淡化时长：{rest}"),
                    })?;
            Ok(Self::Crossfade { duration_ms })
        } else {
            Err(CueChainSpecError::InvalidCodecInput {
                detail: format!("未知过渡策略：{code}"),
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockState {
    Unlocked,
    Armed,
    StageLocked { locked_at_ms: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardAction {
    JumpToSong,
    NextCue,
    PreviousCue,
    ToggleFollow,
    EditSetlist,
    ResetPanic,
}

impl GuardAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::JumpToSong => "跳转曲目",
            Self::NextCue => "下一提示点",
            Self::PreviousCue => "上一提示点",
            Self::ToggleFollow => "切换自动串联",
            Self::EditSetlist => "编辑曲目单",
            Self::ResetPanic => "紧急静音复位",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockPolicy {
    pub unlock_hold_ms: u64,
    pub double_tap_window_ms: u64,
    pub require_hold_for_jump: bool,
    pub block_edit_while_playing: bool,
    pub allow_panic_reset_when_locked: bool,
}

impl Default for LockPolicy {
    fn default() -> Self {
        Self {
            unlock_hold_ms: 800,
            double_tap_window_ms: 350,
            require_hold_for_jump: true,
            block_edit_while_playing: true,
            allow_panic_reset_when_locked: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnlockProgress {
    NotStarted,
    Holding { elapsed_ms: u64, required_ms: u64 },
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoPageMode {
    Disabled,
    ByBarLead,
    ByTimeLead,
    SyncToCue,
}

impl AutoPageMode {
    fn as_code(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::ByBarLead => "by_bar_lead",
            Self::ByTimeLead => "by_time_lead",
            Self::SyncToCue => "sync_to_cue",
        }
    }

    fn from_code(code: &str) -> Result<Self, CueChainSpecError> {
        match code {
            "disabled" => Ok(Self::Disabled),
            "by_bar_lead" => Ok(Self::ByBarLead),
            "by_time_lead" => Ok(Self::ByTimeLead),
            "sync_to_cue" => Ok(Self::SyncToCue),
            other => Err(CueChainSpecError::InvalidCodecInput {
                detail: format!("未知自动翻页模式：{other}"),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoPageConfig {
    pub mode: AutoPageMode,
    pub lead_ms: u64,
    pub lead_bars: u16,
    pub cooldown_ms: u64,
    pub preload_next_page: bool,
}

impl Default for AutoPageConfig {
    fn default() -> Self {
        Self {
            mode: AutoPageMode::ByTimeLead,
            lead_ms: 1_500,
            lead_bars: 1,
            cooldown_ms: 500,
            preload_next_page: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageTurnEvent {
    pub song_id: String,
    pub from_page: usize,
    pub to_page: usize,
    pub reason_label: &'static str,
    pub triggered_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongCueNode {
    pub cue_id: String,
    pub label: String,
    pub bar: u32,
    pub offset_ms: u64,
    pub page_index: usize,
    pub trigger: CueTriggerKind,
    pub transition: TransitionPolicy,
    pub next_cue_id: Option<String>,
    pub preload_lead_ms: u64,
    pub auto_page_enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetlistSongSpec {
    pub song_id: String,
    pub title: String,
    pub bpm_x100: u32,
    pub duration_ms: u64,
    pub total_pages: usize,
    pub cues: Vec<SongCueNode>,
    pub default_transition: TransitionPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetlistSpec {
    pub setlist_id: String,
    pub title: String,
    pub songs: Vec<SetlistSongSpec>,
    pub lock_policy: LockPolicy,
    pub auto_page: AutoPageConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainEdge {
    pub from_cue_id: String,
    pub to_cue_id: String,
    pub crossfade_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainValidationReport {
    pub song_count: usize,
    pub cue_count: usize,
    pub edge_count: usize,
    pub auto_follow_count: usize,
    pub max_chain_depth: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetlistRuntimeState {
    pub active_song_index: usize,
    pub active_cue_index: usize,
    pub current_page: usize,
    pub preloaded_page: Option<usize>,
    pub lock_state: LockState,
    pub playing: bool,
    pub last_page_turn_ms: Option<u64>,
    pub last_tap_ms: Option<u64>,
}

impl Default for SetlistRuntimeState {
    fn default() -> Self {
        Self {
            active_song_index: 0,
            active_cue_index: 0,
            current_page: 0,
            preloaded_page: None,
            lock_state: LockState::Unlocked,
            playing: false,
            last_page_turn_ms: None,
            last_tap_ms: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueDispatchDecision {
    pub target_song_id: String,
    pub target_cue_id: String,
    pub transition: TransitionPolicy,
    pub page_turn: Option<PageTurnEvent>,
    pub preload_page: Option<usize>,
    pub warning_zh: Option<&'static str>,
}

fn ensure_non_empty(value: &str, field: &'static str) -> Result<(), CueChainSpecError> {
    if value.trim().is_empty() {
        return Err(CueChainSpecError::EmptyIdentifier { field });
    }
    Ok(())
}

fn validate_transition(policy: TransitionPolicy) -> Result<(), CueChainSpecError> {
    if let TransitionPolicy::Crossfade { duration_ms } = policy
        && duration_ms > MAX_TRANSITION_MS
    {
        return Err(CueChainSpecError::InvalidTransitionDuration { ms: duration_ms });
    }
    Ok(())
}

fn validate_lock_policy(policy: &LockPolicy) -> Result<(), CueChainSpecError> {
    if !(MIN_LOCK_HOLD_MS..=MAX_LOCK_HOLD_MS).contains(&policy.unlock_hold_ms) {
        return Err(CueChainSpecError::InvalidLockHoldDuration {
            ms: policy.unlock_hold_ms,
        });
    }
    if !(MIN_DOUBLE_TAP_WINDOW_MS..=MAX_DOUBLE_TAP_WINDOW_MS).contains(&policy.double_tap_window_ms)
    {
        return Err(CueChainSpecError::InvalidDoubleTapWindow {
            ms: policy.double_tap_window_ms,
        });
    }
    Ok(())
}

fn validate_auto_page(config: &AutoPageConfig) -> Result<(), CueChainSpecError> {
    if config.lead_ms > MAX_AUTO_PAGE_LEAD_MS {
        return Err(CueChainSpecError::InvalidAutoPageLead { ms: config.lead_ms });
    }
    Ok(())
}

pub fn validate_setlist(spec: &SetlistSpec) -> Result<ChainValidationReport, CueChainSpecError> {
    ensure_non_empty(&spec.setlist_id, "曲目单编号")?;
    ensure_non_empty(&spec.title, "曲目单标题")?;
    validate_lock_policy(&spec.lock_policy)?;
    validate_auto_page(&spec.auto_page)?;

    if spec.songs.is_empty() {
        return Err(CueChainSpecError::EmptySetlist);
    }
    if spec.songs.len() > MAX_SONGS_PER_SETLIST {
        return Err(CueChainSpecError::CapacityExceeded {
            kind: "曲目",
            limit: MAX_SONGS_PER_SETLIST,
        });
    }

    let mut song_ids = BTreeSet::new();
    let mut cue_links: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut cue_count: usize = 0;
    let mut edge_count: usize = 0;
    let mut auto_follow_count: usize = 0;

    for song in &spec.songs {
        ensure_non_empty(&song.song_id, "曲目编号")?;
        ensure_non_empty(&song.title, "曲目名称")?;
        if !song_ids.insert(song.song_id.clone()) {
            return Err(CueChainSpecError::DuplicateSongId {
                id: song.song_id.clone(),
            });
        }
        if !(MIN_BPM_X100..=MAX_BPM_X100).contains(&song.bpm_x100) {
            return Err(CueChainSpecError::InvalidBpm {
                bpm_x100: song.bpm_x100,
            });
        }
        if song.duration_ms == 0 {
            return Err(CueChainSpecError::InvalidDuration {
                song_id: song.song_id.clone(),
            });
        }
        if song.total_pages == 0 {
            return Err(CueChainSpecError::InvalidTotalPages {
                song_id: song.song_id.clone(),
            });
        }
        validate_transition(song.default_transition)?;
        if song.cues.len() > MAX_CUES_PER_SONG {
            return Err(CueChainSpecError::CapacityExceeded {
                kind: "单曲提示点",
                limit: MAX_CUES_PER_SONG,
            });
        }

        for cue in &song.cues {
            ensure_non_empty(&cue.cue_id, "提示点编号")?;
            ensure_non_empty(&cue.label, "提示点名称")?;
            if cue.bar == 0 {
                return Err(CueChainSpecError::InvalidBarPosition { bar: cue.bar });
            }
            if cue.page_index >= song.total_pages {
                return Err(CueChainSpecError::InvalidPageIndex {
                    index: cue.page_index,
                    total: song.total_pages,
                });
            }
            if cue.preload_lead_ms > MAX_PRELOAD_WINDOW_MS {
                return Err(CueChainSpecError::InvalidPreloadWindow {
                    ms: cue.preload_lead_ms,
                });
            }
            validate_transition(cue.transition)?;
            if cue_links
                .insert(cue.cue_id.clone(), cue.next_cue_id.clone())
                .is_some()
            {
                return Err(CueChainSpecError::DuplicateCueId {
                    id: cue.cue_id.clone(),
                });
            }
            cue_count += 1;
            if cue.next_cue_id.is_some() {
                edge_count += 1;
            }
            if cue.trigger == CueTriggerKind::FollowNext {
                auto_follow_count += 1;
            }
        }
    }

    for (from_id, next_opt) in &cue_links {
        if let Some(to_id) = next_opt
            && !cue_links.contains_key(to_id)
        {
            return Err(CueChainSpecError::UnknownCue { id: to_id.clone() });
        }
        if let Some(to_id) = next_opt
            && from_id == to_id
        {
            return Err(CueChainSpecError::CycleDetected {
                from: from_id.clone(),
                to: to_id.clone(),
            });
        }
    }

    let mut memo: BTreeMap<String, usize> = BTreeMap::new();
    let mut visiting: BTreeSet<String> = BTreeSet::new();
    let mut max_chain_depth: usize = 0;

    for cue_id in cue_links.keys() {
        let depth = measure_depth(cue_id, &cue_links, &mut visiting, &mut memo)?;
        if depth > max_chain_depth {
            max_chain_depth = depth;
        }
    }

    Ok(ChainValidationReport {
        song_count: spec.songs.len(),
        cue_count,
        edge_count,
        auto_follow_count,
        max_chain_depth,
    })
}

fn measure_depth(
    node: &str,
    links: &BTreeMap<String, Option<String>>,
    visiting: &mut BTreeSet<String>,
    memo: &mut BTreeMap<String, usize>,
) -> Result<usize, CueChainSpecError> {
    if let Some(&cached) = memo.get(node) {
        return Ok(cached);
    }
    visiting.insert(node.to_string());
    let depth = match links.get(node).and_then(|v| v.as_deref()) {
        None => 1,
        Some(next) => {
            if visiting.contains(next) {
                return Err(CueChainSpecError::CycleDetected {
                    from: node.to_string(),
                    to: next.to_string(),
                });
            }
            1 + measure_depth(next, links, visiting, memo)?
        }
    };
    visiting.remove(node);
    memo.insert(node.to_string(), depth);
    Ok(depth)
}

pub fn resolve_cue_chain(
    spec: &SetlistSpec,
    start_cue_id: &str,
) -> Result<Vec<ChainEdge>, CueChainSpecError> {
    validate_setlist(spec)?;
    let mut index: BTreeMap<&str, &SongCueNode> = BTreeMap::new();
    for song in &spec.songs {
        for cue in &song.cues {
            index.insert(cue.cue_id.as_str(), cue);
        }
    }
    if !index.contains_key(start_cue_id) {
        return Err(CueChainSpecError::UnknownCue {
            id: start_cue_id.to_string(),
        });
    }

    let mut edges = Vec::new();
    let mut current_id = start_cue_id;
    let mut visited = BTreeSet::new();
    visited.insert(current_id);

    while let Some(node) = index.get(current_id) {
        let Some(next_id) = node.next_cue_id.as_deref() else {
            break;
        };
        if !visited.insert(next_id) {
            return Err(CueChainSpecError::CycleDetected {
                from: current_id.to_string(),
                to: next_id.to_string(),
            });
        }
        edges.push(ChainEdge {
            from_cue_id: current_id.to_string(),
            to_cue_id: next_id.to_string(),
            crossfade_ms: node.transition.crossfade_ms(),
        });
        current_id = next_id;
    }

    Ok(edges)
}

pub fn step_unlock_hold(policy: &LockPolicy, elapsed_ms: u64) -> UnlockProgress {
    if elapsed_ms == 0 {
        UnlockProgress::NotStarted
    } else if elapsed_ms >= policy.unlock_hold_ms {
        UnlockProgress::Completed
    } else {
        UnlockProgress::Holding {
            elapsed_ms,
            required_ms: policy.unlock_hold_ms,
        }
    }
}

pub fn engage_stage_lock(state: &mut SetlistRuntimeState, now_ms: u64) {
    state.lock_state = LockState::StageLocked {
        locked_at_ms: now_ms,
    };
}

pub fn release_stage_lock(
    state: &mut SetlistRuntimeState,
    policy: &LockPolicy,
    elapsed_ms: u64,
) -> Result<(), CueChainSpecError> {
    validate_lock_policy(policy)?;
    if matches!(state.lock_state, LockState::StageLocked { .. })
        && elapsed_ms < policy.unlock_hold_ms
    {
        return Err(CueChainSpecError::LockedActionRejected {
            reason: format!(
                "长按解锁时长不足（需要 {} 毫秒，当前 {} 毫秒）",
                policy.unlock_hold_ms, elapsed_ms
            ),
        });
    }
    state.lock_state = LockState::Unlocked;
    Ok(())
}

pub fn register_tap_and_check_double_tap(
    state: &mut SetlistRuntimeState,
    policy: &LockPolicy,
    now_ms: u64,
) -> bool {
    let is_double = match state.last_tap_ms {
        Some(prev) if now_ms >= prev && now_ms - prev <= policy.double_tap_window_ms => true,
        _ => false,
    };
    state.last_tap_ms = Some(now_ms);
    is_double
}

pub fn evaluate_guard(
    state: &SetlistRuntimeState,
    policy: &LockPolicy,
    action: GuardAction,
    hold_elapsed_ms: u64,
) -> Result<bool, CueChainSpecError> {
    validate_lock_policy(policy)?;
    if action == GuardAction::ResetPanic && policy.allow_panic_reset_when_locked {
        return Ok(true);
    }
    if state.playing && policy.block_edit_while_playing && action == GuardAction::EditSetlist {
        return Err(CueChainSpecError::LockedActionRejected {
            reason: "播放过程中禁止编辑曲目单".to_string(),
        });
    }
    match state.lock_state {
        LockState::Unlocked => Ok(true),
        LockState::Armed => {
            if action == GuardAction::JumpToSong
                && policy.require_hold_for_jump
                && hold_elapsed_ms < policy.unlock_hold_ms
            {
                return Err(CueChainSpecError::LockedActionRejected {
                    reason: format!(
                        "处于警戒状态，执行「{}」需长按满 {} 毫秒",
                        action.label_zh(),
                        policy.unlock_hold_ms
                    ),
                });
            }
            Ok(true)
        }
        LockState::StageLocked { .. } => {
            if hold_elapsed_ms >= policy.unlock_hold_ms {
                Ok(true)
            } else {
                Err(CueChainSpecError::LockedActionRejected {
                    reason: format!(
                        "舞台防误触锁已锁定，操作「{}」需长按解锁",
                        action.label_zh()
                    ),
                })
            }
        }
    }
}

pub fn evaluate_auto_page(
    spec: &SetlistSpec,
    state: &mut SetlistRuntimeState,
    playback_ms: u64,
    current_bar: u32,
    now_ms: u64,
) -> Result<Option<PageTurnEvent>, CueChainSpecError> {
    validate_setlist(spec)?;
    if spec.auto_page.mode == AutoPageMode::Disabled {
        return Ok(None);
    }
    let Some(song) = spec.songs.get(state.active_song_index) else {
        return Err(CueChainSpecError::UnknownSong {
            id: state.active_song_index.to_string(),
        });
    };
    if let Some(last_ms) = state.last_page_turn_ms
        && now_ms >= last_ms
        && now_ms - last_ms < spec.auto_page.cooldown_ms
    {
        return Ok(None);
    }

    let mut candidate: Option<(usize, &'static str)> = None;
    for cue in &song.cues {
        if !cue.auto_page_enabled || cue.page_index <= state.current_page {
            continue;
        }
        let matched = match spec.auto_page.mode {
            AutoPageMode::Disabled => false,
            AutoPageMode::ByTimeLead => {
                playback_ms.saturating_add(spec.auto_page.lead_ms) >= cue.offset_ms
            }
            AutoPageMode::ByBarLead => {
                current_bar.saturating_add(u32::from(spec.auto_page.lead_bars)) >= cue.bar
            }
            AutoPageMode::SyncToCue => playback_ms >= cue.offset_ms,
        };
        if matched {
            let reason_label = match spec.auto_page.mode {
                AutoPageMode::Disabled => "已禁用",
                AutoPageMode::ByTimeLead => "时间提前自动翻页",
                AutoPageMode::ByBarLead => "小节提前自动翻页",
                AutoPageMode::SyncToCue => "提示点同步翻页",
            };
            candidate = Some((cue.page_index, reason_label));
            break;
        }
    }

    let Some((target_page, reason_label)) = candidate else {
        return Ok(None);
    };
    let clamped_target = target_page.min(song.total_pages.saturating_sub(1));
    if clamped_target == state.current_page {
        return Ok(None);
    }
    let from_page = state.current_page;
    state.current_page = clamped_target;
    state.last_page_turn_ms = Some(now_ms);
    if spec.auto_page.preload_next_page && clamped_target + 1 < song.total_pages {
        state.preloaded_page = Some(clamped_target + 1);
    } else {
        state.preloaded_page = None;
    }

    Ok(Some(PageTurnEvent {
        song_id: song.song_id.clone(),
        from_page,
        to_page: clamped_target,
        reason_label,
        triggered_at_ms: now_ms,
    }))
}

fn find_cue_location(spec: &SetlistSpec, cue_id: &str) -> Option<(usize, usize)> {
    for (s_idx, song) in spec.songs.iter().enumerate() {
        for (c_idx, cue) in song.cues.iter().enumerate() {
            if cue.cue_id == cue_id {
                return Some((s_idx, c_idx));
            }
        }
    }
    None
}

pub fn advance_next_cue(
    spec: &SetlistSpec,
    state: &mut SetlistRuntimeState,
    now_ms: u64,
    hold_elapsed_ms: u64,
) -> Result<CueDispatchDecision, CueChainSpecError> {
    validate_setlist(spec)?;
    evaluate_guard(
        state,
        &spec.lock_policy,
        GuardAction::NextCue,
        hold_elapsed_ms,
    )?;
    let Some(song) = spec.songs.get(state.active_song_index) else {
        return Err(CueChainSpecError::UnknownSong {
            id: state.active_song_index.to_string(),
        });
    };
    let Some(current_cue) = song.cues.get(state.active_cue_index) else {
        return Err(CueChainSpecError::UnknownCue {
            id: state.active_cue_index.to_string(),
        });
    };

    let (target_s_idx, target_c_idx, transition, warning_zh) =
        if let Some(next_id) = current_cue.next_cue_id.as_deref() {
            let (s_idx, c_idx) =
                find_cue_location(spec, next_id).ok_or_else(|| CueChainSpecError::UnknownCue {
                    id: next_id.to_string(),
                })?;
            (s_idx, c_idx, current_cue.transition, None)
        } else if state.active_cue_index + 1 < song.cues.len() {
            (
                state.active_song_index,
                state.active_cue_index + 1,
                current_cue.transition,
                None,
            )
        } else if state.active_song_index + 1 < spec.songs.len() {
            let next_song = &spec.songs[state.active_song_index + 1];
            (
                state.active_song_index + 1,
                0,
                next_song.default_transition,
                Some("已跨曲目串联至下一首"),
            )
        } else {
            return Err(CueChainSpecError::UnknownCue {
                id: "已到达曲目单末尾".to_string(),
            });
        };

    let target_song = &spec.songs[target_s_idx];
    let target_cue =
        target_song
            .cues
            .get(target_c_idx)
            .ok_or_else(|| CueChainSpecError::UnknownCue {
                id: target_c_idx.to_string(),
            })?;

    let from_page = state.current_page;
    state.active_song_index = target_s_idx;
    state.active_cue_index = target_c_idx;
    state.current_page = target_cue.page_index;
    state.last_page_turn_ms = if from_page != target_cue.page_index {
        Some(now_ms)
    } else {
        state.last_page_turn_ms
    };

    let preload_page = if spec.auto_page.preload_next_page
        && target_cue.page_index + 1 < target_song.total_pages
    {
        Some(target_cue.page_index + 1)
    } else {
        None
    };
    state.preloaded_page = preload_page;

    let page_turn = if from_page != target_cue.page_index {
        Some(PageTurnEvent {
            song_id: target_song.song_id.clone(),
            from_page,
            to_page: target_cue.page_index,
            reason_label: "提示点串联翻页",
            triggered_at_ms: now_ms,
        })
    } else {
        None
    };

    Ok(CueDispatchDecision {
        target_song_id: target_song.song_id.clone(),
        target_cue_id: target_cue.cue_id.clone(),
        transition,
        page_turn,
        preload_page,
        warning_zh,
    })
}

pub fn jump_to_song(
    spec: &SetlistSpec,
    state: &mut SetlistRuntimeState,
    song_id: &str,
    now_ms: u64,
    hold_elapsed_ms: u64,
) -> Result<CueDispatchDecision, CueChainSpecError> {
    validate_setlist(spec)?;
    evaluate_guard(
        state,
        &spec.lock_policy,
        GuardAction::JumpToSong,
        hold_elapsed_ms,
    )?;
    let Some((target_s_idx, target_song)) = spec
        .songs
        .iter()
        .enumerate()
        .find(|(_, item)| item.song_id == song_id)
    else {
        return Err(CueChainSpecError::UnknownSong {
            id: song_id.to_string(),
        });
    };

    let from_page = state.current_page;
    state.active_song_index = target_s_idx;
    state.active_cue_index = 0;

    let (target_cue_id, target_page) = if let Some(first_cue) = target_song.cues.first() {
        (first_cue.cue_id.clone(), first_cue.page_index)
    } else {
        (format!("{}_start", target_song.song_id), 0)
    };
    state.current_page = target_page;
    let preload_page =
        if spec.auto_page.preload_next_page && target_page + 1 < target_song.total_pages {
            Some(target_page + 1)
        } else {
            None
        };
    state.preloaded_page = preload_page;

    let page_turn = if from_page != target_page {
        state.last_page_turn_ms = Some(now_ms);
        Some(PageTurnEvent {
            song_id: target_song.song_id.clone(),
            from_page,
            to_page: target_page,
            reason_label: "曲目跳转翻页",
            triggered_at_ms: now_ms,
        })
    } else {
        None
    };

    Ok(CueDispatchDecision {
        target_song_id: target_song.song_id.clone(),
        target_cue_id,
        transition: target_song.default_transition,
        page_turn,
        preload_page,
        warning_zh: None,
    })
}

pub fn encode_spec_lines(spec: &SetlistSpec) -> Result<String, CueChainSpecError> {
    validate_setlist(spec)?;
    let mut lines = Vec::new();
    lines.push(SCHEMA_TAG.to_string());
    lines.push(format!("SETLIST\t{}\t{}", spec.setlist_id, spec.title));
    lines.push(format!(
        "LOCK\t{}\t{}\t{}\t{}\t{}",
        spec.lock_policy.unlock_hold_ms,
        spec.lock_policy.double_tap_window_ms,
        spec.lock_policy.require_hold_for_jump,
        spec.lock_policy.block_edit_while_playing,
        spec.lock_policy.allow_panic_reset_when_locked
    ));
    lines.push(format!(
        "AUTOPAGE\t{}\t{}\t{}\t{}\t{}",
        spec.auto_page.mode.as_code(),
        spec.auto_page.lead_ms,
        spec.auto_page.lead_bars,
        spec.auto_page.cooldown_ms,
        spec.auto_page.preload_next_page
    ));
    for song in &spec.songs {
        lines.push(format!(
            "SONG\t{}\t{}\t{}\t{}\t{}\t{}",
            song.song_id,
            song.title,
            song.bpm_x100,
            song.duration_ms,
            song.total_pages,
            song.default_transition.as_code()
        ));
        for cue in &song.cues {
            let next_str = cue.next_cue_id.as_deref().unwrap_or("-");
            lines.push(format!(
                "CUE\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                cue.cue_id,
                cue.label,
                cue.bar,
                cue.offset_ms,
                cue.page_index,
                cue.trigger.as_code(),
                cue.transition.as_code(),
                next_str,
                cue.preload_lead_ms,
                cue.auto_page_enabled
            ));
        }
    }
    Ok(lines.join("\n"))
}

fn parse_bool(raw: &str) -> Result<bool, CueChainSpecError> {
    match raw {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(CueChainSpecError::InvalidCodecInput {
            detail: format!("无法解析布尔值：{other}"),
        }),
    }
}

fn parse_u64(raw: &str, name: &str) -> Result<u64, CueChainSpecError> {
    raw.parse::<u64>()
        .map_err(|_| CueChainSpecError::InvalidCodecInput {
            detail: format!("无法解析数值字段「{name}」：{raw}"),
        })
}

fn parse_u32(raw: &str, name: &str) -> Result<u32, CueChainSpecError> {
    raw.parse::<u32>()
        .map_err(|_| CueChainSpecError::InvalidCodecInput {
            detail: format!("无法解析数值字段「{name}」：{raw}"),
        })
}

fn parse_u16(raw: &str, name: &str) -> Result<u16, CueChainSpecError> {
    raw.parse::<u16>()
        .map_err(|_| CueChainSpecError::InvalidCodecInput {
            detail: format!("无法解析数值字段「{name}」：{raw}"),
        })
}

fn parse_usize(raw: &str, name: &str) -> Result<usize, CueChainSpecError> {
    raw.parse::<usize>()
        .map_err(|_| CueChainSpecError::InvalidCodecInput {
            detail: format!("无法解析索引字段「{name}」：{raw}"),
        })
}

pub fn decode_spec_lines(input: &str) -> Result<SetlistSpec, CueChainSpecError> {
    let mut lines = input.lines();
    let header = lines
        .next()
        .ok_or_else(|| CueChainSpecError::InvalidCodecInput {
            detail: "输入文本为空".to_string(),
        })?;
    if header != SCHEMA_TAG {
        return Err(CueChainSpecError::InvalidCodecInput {
            detail: format!("不匹配的规范版本标识：{header}"),
        });
    }

    let mut setlist_id = String::new();
    let mut title = String::new();
    let mut lock_policy = LockPolicy::default();
    let mut auto_page = AutoPageConfig::default();
    let mut songs: Vec<SetlistSongSpec> = Vec::new();

    for line in lines {
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        match cols.first().copied() {
            Some("SETLIST") if cols.len() == 3 => {
                setlist_id = cols[1].to_string();
                title = cols[2].to_string();
            }
            Some("LOCK") if cols.len() == 6 => {
                lock_policy = LockPolicy {
                    unlock_hold_ms: parse_u64(cols[1], "长按解锁时长")?,
                    double_tap_window_ms: parse_u64(cols[2], "双击窗口")?,
                    require_hold_for_jump: parse_bool(cols[3])?,
                    block_edit_while_playing: parse_bool(cols[4])?,
                    allow_panic_reset_when_locked: parse_bool(cols[5])?,
                };
            }
            Some("AUTOPAGE") if cols.len() == 6 => {
                auto_page = AutoPageConfig {
                    mode: AutoPageMode::from_code(cols[1])?,
                    lead_ms: parse_u64(cols[2], "翻页提前时间")?,
                    lead_bars: parse_u16(cols[3], "翻页提前小节")?,
                    cooldown_ms: parse_u64(cols[4], "翻页冷却时间")?,
                    preload_next_page: parse_bool(cols[5])?,
                };
            }
            Some("SONG") if cols.len() == 7 => {
                songs.push(SetlistSongSpec {
                    song_id: cols[1].to_string(),
                    title: cols[2].to_string(),
                    bpm_x100: parse_u32(cols[3], "速度")?,
                    duration_ms: parse_u64(cols[4], "曲目时长")?,
                    total_pages: parse_usize(cols[5], "总页数")?,
                    cues: Vec::new(),
                    default_transition: TransitionPolicy::from_code(cols[6])?,
                });
            }
            Some("CUE") if cols.len() == 11 => {
                let song =
                    songs
                        .last_mut()
                        .ok_or_else(|| CueChainSpecError::InvalidCodecInput {
                            detail: "提示点记录前缺少所属曲目".to_string(),
                        })?;
                let next_cue_id = if cols[8] == "-" {
                    None
                } else {
                    Some(cols[8].to_string())
                };
                song.cues.push(SongCueNode {
                    cue_id: cols[1].to_string(),
                    label: cols[2].to_string(),
                    bar: parse_u32(cols[3], "小节位置")?,
                    offset_ms: parse_u64(cols[4], "时间偏移")?,
                    page_index: parse_usize(cols[5], "页码")?,
                    trigger: CueTriggerKind::from_code(cols[6])?,
                    transition: TransitionPolicy::from_code(cols[7])?,
                    next_cue_id,
                    preload_lead_ms: parse_u64(cols[9], "预加载提前量")?,
                    auto_page_enabled: parse_bool(cols[10])?,
                });
            }
            _ => {
                return Err(CueChainSpecError::InvalidCodecInput {
                    detail: format!("无法识别的记录行：{line}"),
                });
            }
        }
    }

    let spec = SetlistSpec {
        setlist_id,
        title,
        songs,
        lock_policy,
        auto_page,
    };
    validate_setlist(&spec)?;
    Ok(spec)
}
