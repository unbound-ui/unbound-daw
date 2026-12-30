use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;

pub const GUIDE_CHEATSHEET_MAX_PRIMITIVES: usize = 950;
pub const LAUNCHPAD_BUDGET_REFERENCE_PRIMITIVES: usize = 1_150;
pub const ONBOARD_COMBINED_BUDGET_LIMIT: usize = 2_100;
pub const WORKSPACE_COMBINED_HARD_CEILING: usize = 2_400;
pub const CHEATSHEET_COLUMNS: usize = 2;
pub const CHEATSHEET_MAX_VISIBLE_CARDS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuideTrackKind {
    FirstSound5Min,
    MidiWorkflow,
    MixingAndBuses,
    ExportAndDelivery,
}

impl GuideTrackKind {
    pub const ALL: [Self; 4] = [
        Self::FirstSound5Min,
        Self::MidiWorkflow,
        Self::MixingAndBuses,
        Self::ExportAndDelivery,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuideStepStatus {
    Pending,
    Active,
    Completed,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyPlatform {
    WinLinux,
    MacOs,
}

impl KeyPlatform {
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::WinLinux => Self::MacOs,
            Self::MacOs => Self::WinLinux,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShortcutCategory {
    Transport,
    ArrangementEdit,
    PianoRollMidi,
    MixerRouting,
    WorkspaceNavigation,
    ProjectFile,
}

impl ShortcutCategory {
    pub const ALL: [Self; 6] = [
        Self::Transport,
        Self::ArrangementEdit,
        Self::PianoRollMidi,
        Self::MixerRouting,
        Self::WorkspaceNavigation,
        Self::ProjectFile,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheatsheetTriggerKey {
    F1,
    QuestionMark,
    Escape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideStepItem {
    pub step_id: String,
    pub track: GuideTrackKind,
    pub title_zh: String,
    pub instruction_zh: String,
    pub target_anchor_id: String,
    pub target_anchor_label_zh: String,
    pub trigger_event_key: String,
    pub shortcut_win_linux: Option<String>,
    pub shortcut_macos: Option<String>,
}

impl GuideStepItem {
    #[must_use]
    pub fn shortcut_for_platform(&self, platform: KeyPlatform) -> Option<&str> {
        match platform {
            KeyPlatform::WinLinux => self.shortcut_win_linux.as_deref(),
            KeyPlatform::MacOs => self.shortcut_macos.as_deref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutEntry {
    pub entry_id: String,
    pub category: ShortcutCategory,
    pub action_title_zh: String,
    pub description_zh: String,
    pub key_combo_win_linux: String,
    pub key_combo_macos: String,
    pub context_scope_zh: String,
}

impl ShortcutEntry {
    #[must_use]
    pub fn key_combo_for(&self, platform: KeyPlatform) -> &str {
        match platform {
            KeyPlatform::WinLinux => self.key_combo_win_linux.as_str(),
            KeyPlatform::MacOs => self.key_combo_macos.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutMatchResult {
    pub entry_index: usize,
    pub score: u16,
    pub matched_by_query: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideCheatsheetAction {
    SelectGuideTrack(GuideTrackKind),
    CompleteActiveStep,
    SkipActiveStep,
    PreviousStep,
    DismissGuide,
    ReopenGuide,
    ResetGuideTrack(GuideTrackKind),
    ReportTriggerEvent(String),
    ToggleCheatsheetByHotkey(CheatsheetTriggerKey),
    SetCheatsheetVisible(bool),
    SetSearchQuery(String),
    ClearSearchQuery,
    SelectShortcutCategory(Option<ShortcutCategory>),
    SetPlatform(KeyPlatform),
    TogglePlatform,
    NextCheatsheetPage,
    PrevCheatsheetPage,
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideCheatsheetEvent {
    GuideStepCompleted {
        step_id: String,
        track: GuideTrackKind,
    },
    GuideStepSkipped {
        step_id: String,
        track: GuideTrackKind,
    },
    GuideTrackFinished {
        track: GuideTrackKind,
    },
    GuideDismissed,
    CheatsheetVisibilityChanged {
        visible: bool,
    },
    PlatformSwitched {
        platform: KeyPlatform,
    },
}

#[derive(Debug, Clone)]
pub struct InteractiveGuideCheatsheetState {
    pub theme_id: DawThemeId,
    pub platform: KeyPlatform,
    pub guide_visible: bool,
    pub guide_dismissed: bool,
    pub active_track: GuideTrackKind,
    pub guide_steps: Vec<GuideStepItem>,
    pub step_statuses: BTreeMap<String, GuideStepStatus>,
    pub target_anchor_rects: BTreeMap<String, Rect>,
    pub cheatsheet_visible: bool,
    pub selected_category: Option<ShortcutCategory>,
    pub search_query: String,
    pub cheatsheet_page: usize,
    pub shortcuts: Vec<ShortcutEntry>,
    pub emitted_events: Vec<GuideCheatsheetEvent>,
}

impl InteractiveGuideCheatsheetState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        let guide_steps = build_factory_guide_steps();
        let shortcuts = build_factory_shortcuts();
        let mut step_statuses = BTreeMap::new();
        for step in &guide_steps {
            step_statuses.insert(step.step_id.clone(), GuideStepStatus::Pending);
        }
        let mut state = Self {
            theme_id,
            platform: KeyPlatform::WinLinux,
            guide_visible: true,
            guide_dismissed: false,
            active_track: GuideTrackKind::FirstSound5Min,
            guide_steps,
            step_statuses,
            target_anchor_rects: default_anchor_rects(),
            cheatsheet_visible: false,
            selected_category: None,
            search_query: String::new(),
            cheatsheet_page: 0,
            shortcuts,
            emitted_events: Vec::new(),
        };
        state.activate_first_pending_in_track(GuideTrackKind::FirstSound5Min);
        state
    }

    #[must_use]
    pub fn new_full_load_sample(theme_id: DawThemeId) -> Self {
        let mut state = Self::new(theme_id);
        state.guide_visible = true;
        state.cheatsheet_visible = true;
        state.selected_category = None;
        state.search_query.clear();
        state.cheatsheet_page = 0;
        state
    }

    pub fn set_anchor_rect(&mut self, anchor_id: impl Into<String>, rect: Rect) {
        self.target_anchor_rects.insert(anchor_id.into(), rect);
    }

    #[must_use]
    pub fn active_track_steps(&self) -> Vec<&GuideStepItem> {
        self.guide_steps
            .iter()
            .filter(|s| s.track == self.active_track)
            .collect()
    }

    #[must_use]
    pub fn active_step(&self) -> Option<&GuideStepItem> {
        let mut first_pending: Option<&GuideStepItem> = None;
        for step in self
            .guide_steps
            .iter()
            .filter(|s| s.track == self.active_track)
        {
            match self.step_statuses.get(&step.step_id).copied() {
                Some(GuideStepStatus::Active) => return Some(step),
                Some(GuideStepStatus::Pending) | None => {
                    if first_pending.is_none() {
                        first_pending = Some(step);
                    }
                }
                Some(GuideStepStatus::Completed | GuideStepStatus::Skipped) => {}
            }
        }
        first_pending
    }

    #[must_use]
    pub fn active_step_position(&self) -> (usize, usize) {
        let steps = self.active_track_steps();
        let total = steps.len();
        if total == 0 {
            return (0, 0);
        }
        if let Some(active) = self.active_step() {
            for (idx, step) in steps.iter().enumerate() {
                if step.step_id == active.step_id {
                    return (idx + 1, total);
                }
            }
        }
        (total, total)
    }

    #[must_use]
    pub fn active_target_anchor_rect(&self, viewport: Vec2) -> Option<Rect> {
        let step = self.active_step()?;
        let raw = self
            .target_anchor_rects
            .get(&step.target_anchor_id)
            .copied()?;
        let vw = viewport.x.max(1.0);
        let vh = viewport.y.max(1.0);
        let x = raw.origin.x.clamp(0.0, vw);
        let y = raw.origin.y.clamp(0.0, vh);
        let max_w = (vw - x).max(0.0);
        let max_h = (vh - y).max(0.0);
        Some(Rect::new(
            x,
            y,
            raw.size.x.clamp(0.0, max_w),
            raw.size.y.clamp(0.0, max_h),
        ))
    }

    #[must_use]
    pub fn completion_ratio_bps(&self, track: GuideTrackKind) -> u16 {
        let mut total: usize = 0;
        let mut done: usize = 0;
        for step in self.guide_steps.iter().filter(|s| s.track == track) {
            total += 1;
            if matches!(
                self.step_statuses.get(&step.step_id).copied(),
                Some(GuideStepStatus::Completed | GuideStepStatus::Skipped)
            ) {
                done += 1;
            }
        }
        if total == 0 {
            return 0;
        }
        let ratio = (done.saturating_mul(10_000)) / total;
        u16::try_from(ratio.min(10_000)).unwrap_or(10_000)
    }

    #[must_use]
    pub fn filtered_shortcuts(&self) -> Vec<ShortcutMatchResult> {
        let query = self.search_query.trim().to_ascii_lowercase();
        let has_query = !query.is_empty();
        let mut results = Vec::new();
        for (idx, entry) in self.shortcuts.iter().enumerate() {
            if let Some(cat) = self.selected_category
                && entry.category != cat
            {
                continue;
            }
            if !has_query {
                results.push(ShortcutMatchResult {
                    entry_index: idx,
                    score: 100,
                    matched_by_query: false,
                });
                continue;
            }
            let title_lc = entry.action_title_zh.to_ascii_lowercase();
            let desc_lc = entry.description_zh.to_ascii_lowercase();
            let win_lc = entry.key_combo_win_linux.to_ascii_lowercase();
            let mac_lc = entry.key_combo_macos.to_ascii_lowercase();
            let scope_lc = entry.context_scope_zh.to_ascii_lowercase();
            let score = if title_lc == query || win_lc == query || mac_lc == query {
                300
            } else if title_lc.contains(&query)
                || win_lc.contains(&query)
                || mac_lc.contains(&query)
            {
                200
            } else if desc_lc.contains(&query) || scope_lc.contains(&query) {
                120
            } else {
                0
            };
            if score > 0 {
                results.push(ShortcutMatchResult {
                    entry_index: idx,
                    score,
                    matched_by_query: true,
                });
            }
        }
        results.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.entry_index.cmp(&b.entry_index))
        });
        results
    }

    #[must_use]
    pub fn total_cheatsheet_pages(&self) -> usize {
        let count = self.filtered_shortcuts().len();
        if count == 0 {
            1
        } else {
            count.div_ceil(CHEATSHEET_MAX_VISIBLE_CARDS)
        }
    }

    #[must_use]
    pub fn visible_shortcuts_page(&self) -> Vec<ShortcutMatchResult> {
        let all = self.filtered_shortcuts();
        let total_pages = if all.is_empty() {
            1
        } else {
            all.len().div_ceil(CHEATSHEET_MAX_VISIBLE_CARDS)
        };
        let clamped_page = self.cheatsheet_page.min(total_pages.saturating_sub(1));
        let start = clamped_page.saturating_mul(CHEATSHEET_MAX_VISIBLE_CARDS);
        if start >= all.len() {
            return Vec::new();
        }
        let end = (start + CHEATSHEET_MAX_VISIBLE_CARDS).min(all.len());
        all[start..end].to_vec()
    }

    pub fn take_events(&mut self) -> Vec<GuideCheatsheetEvent> {
        std::mem::take(&mut self.emitted_events)
    }

    pub fn apply_action(&mut self, action: GuideCheatsheetAction) -> bool {
        match action {
            GuideCheatsheetAction::SelectGuideTrack(track) => {
                self.active_track = track;
                self.guide_visible = true;
                self.guide_dismissed = false;
                self.activate_first_pending_in_track(track);
                true
            }
            GuideCheatsheetAction::CompleteActiveStep => {
                self.finish_active_step(GuideStepStatus::Completed)
            }
            GuideCheatsheetAction::SkipActiveStep => {
                self.finish_active_step(GuideStepStatus::Skipped)
            }
            GuideCheatsheetAction::PreviousStep => self.step_backward_in_track(),
            GuideCheatsheetAction::DismissGuide => {
                if !self.guide_visible && self.guide_dismissed {
                    return false;
                }
                self.guide_visible = false;
                self.guide_dismissed = true;
                self.emitted_events
                    .push(GuideCheatsheetEvent::GuideDismissed);
                true
            }
            GuideCheatsheetAction::ReopenGuide => {
                self.guide_visible = true;
                self.guide_dismissed = false;
                self.activate_first_pending_in_track(self.active_track);
                true
            }
            GuideCheatsheetAction::ResetGuideTrack(track) => {
                for step in self.guide_steps.iter().filter(|s| s.track == track) {
                    self.step_statuses
                        .insert(step.step_id.clone(), GuideStepStatus::Pending);
                }
                self.active_track = track;
                self.guide_visible = true;
                self.guide_dismissed = false;
                self.activate_first_pending_in_track(track);
                true
            }
            GuideCheatsheetAction::ReportTriggerEvent(event_key) => {
                let Some(active) = self.active_step() else {
                    return false;
                };
                if active.trigger_event_key == event_key {
                    self.finish_active_step(GuideStepStatus::Completed)
                } else {
                    false
                }
            }
            GuideCheatsheetAction::ToggleCheatsheetByHotkey(key) => match key {
                CheatsheetTriggerKey::F1 | CheatsheetTriggerKey::QuestionMark => {
                    let next = !self.cheatsheet_visible;
                    self.cheatsheet_visible = next;
                    self.emitted_events
                        .push(GuideCheatsheetEvent::CheatsheetVisibilityChanged { visible: next });
                    true
                }
                CheatsheetTriggerKey::Escape => {
                    if self.cheatsheet_visible {
                        self.cheatsheet_visible = false;
                        self.emitted_events.push(
                            GuideCheatsheetEvent::CheatsheetVisibilityChanged { visible: false },
                        );
                        true
                    } else {
                        false
                    }
                }
            },
            GuideCheatsheetAction::SetCheatsheetVisible(visible) => {
                if self.cheatsheet_visible == visible {
                    return false;
                }
                self.cheatsheet_visible = visible;
                self.emitted_events
                    .push(GuideCheatsheetEvent::CheatsheetVisibilityChanged { visible });
                true
            }
            GuideCheatsheetAction::SetSearchQuery(query) => {
                if self.search_query == query {
                    return false;
                }
                self.search_query = query;
                self.cheatsheet_page = 0;
                true
            }
            GuideCheatsheetAction::ClearSearchQuery => {
                if self.search_query.is_empty() {
                    return false;
                }
                self.search_query.clear();
                self.cheatsheet_page = 0;
                true
            }
            GuideCheatsheetAction::SelectShortcutCategory(category) => {
                if self.selected_category == category {
                    return false;
                }
                self.selected_category = category;
                self.cheatsheet_page = 0;
                true
            }
            GuideCheatsheetAction::SetPlatform(platform) => {
                if self.platform == platform {
                    return false;
                }
                self.platform = platform;
                self.emitted_events
                    .push(GuideCheatsheetEvent::PlatformSwitched { platform });
                true
            }
            GuideCheatsheetAction::TogglePlatform => {
                let next = self.platform.toggle();
                self.platform = next;
                self.emitted_events
                    .push(GuideCheatsheetEvent::PlatformSwitched { platform: next });
                true
            }
            GuideCheatsheetAction::NextCheatsheetPage => {
                let total = self.total_cheatsheet_pages();
                if self.cheatsheet_page + 1 < total {
                    self.cheatsheet_page += 1;
                    true
                } else {
                    false
                }
            }
            GuideCheatsheetAction::PrevCheatsheetPage => {
                if self.cheatsheet_page > 0 {
                    self.cheatsheet_page -= 1;
                    true
                } else {
                    false
                }
            }
            GuideCheatsheetAction::SetTheme(theme) => {
                if self.theme_id == theme {
                    return false;
                }
                self.theme_id = theme;
                true
            }
        }
    }

    fn activate_first_pending_in_track(&mut self, track: GuideTrackKind) {
        let mut has_active = false;
        let mut first_pending: Option<String> = None;
        for step in self.guide_steps.iter().filter(|s| s.track == track) {
            match self.step_statuses.get(&step.step_id).copied() {
                Some(GuideStepStatus::Active) => {
                    has_active = true;
                    break;
                }
                Some(GuideStepStatus::Pending) | None => {
                    if first_pending.is_none() {
                        first_pending = Some(step.step_id.clone());
                    }
                }
                Some(GuideStepStatus::Completed | GuideStepStatus::Skipped) => {}
            }
        }
        if !has_active && let Some(step_id) = first_pending {
            self.step_statuses.insert(step_id, GuideStepStatus::Active);
        }
    }

    fn finish_active_step(&mut self, outcome: GuideStepStatus) -> bool {
        let Some((step_id, track)) = self.active_step().map(|s| (s.step_id.clone(), s.track))
        else {
            return false;
        };
        self.step_statuses.insert(step_id.clone(), outcome);
        match outcome {
            GuideStepStatus::Completed => {
                self.emitted_events
                    .push(GuideCheatsheetEvent::GuideStepCompleted { step_id, track });
            }
            GuideStepStatus::Skipped => {
                self.emitted_events
                    .push(GuideCheatsheetEvent::GuideStepSkipped { step_id, track });
            }
            GuideStepStatus::Pending | GuideStepStatus::Active => {}
        }
        self.activate_first_pending_in_track(track);
        if self.active_step().is_none() {
            self.emitted_events
                .push(GuideCheatsheetEvent::GuideTrackFinished { track });
        }
        true
    }

    fn step_backward_in_track(&mut self) -> bool {
        let track_ids: Vec<String> = self
            .guide_steps
            .iter()
            .filter(|s| s.track == self.active_track)
            .map(|s| s.step_id.clone())
            .collect();
        if track_ids.is_empty() {
            return false;
        }
        let active_idx = track_ids.iter().position(|id| {
            matches!(
                self.step_statuses.get(id).copied(),
                Some(GuideStepStatus::Active)
            )
        });
        match active_idx {
            Some(0) => false,
            Some(idx) => {
                if let Some(curr_id) = track_ids.get(idx) {
                    self.step_statuses
                        .insert(curr_id.clone(), GuideStepStatus::Pending);
                }
                if let Some(prev_id) = track_ids.get(idx - 1) {
                    self.step_statuses
                        .insert(prev_id.clone(), GuideStepStatus::Active);
                }
                true
            }
            None => {
                if let Some(last_id) = track_ids.last() {
                    self.step_statuses
                        .insert(last_id.clone(), GuideStepStatus::Active);
                    true
                } else {
                    false
                }
            }
        }
    }
}

#[must_use]
fn default_anchor_rects() -> BTreeMap<String, Rect> {
    let mut map = BTreeMap::new();
    map.insert(
        "transport_play_btn".to_owned(),
        Rect::new(420.0, 12.0, 110.0, 36.0),
    );
    map.insert(
        "track_solo_btn".to_owned(),
        Rect::new(28.0, 140.0, 180.0, 52.0),
    );
    map.insert(
        "mixer_volume_fader".to_owned(),
        Rect::new(160.0, 560.0, 96.0, 160.0),
    );
    map.insert(
        "piano_roll_canvas".to_owned(),
        Rect::new(320.0, 480.0, 420.0, 220.0),
    );
    map.insert(
        "top_export_btn".to_owned(),
        Rect::new(1120.0, 12.0, 110.0, 36.0),
    );
    map
}

#[must_use]
pub fn build_factory_guide_steps() -> Vec<GuideStepItem> {
    vec![
        GuideStepItem {
            step_id: "first_sound_1".to_owned(),
            track: GuideTrackKind::FirstSound5Min,
            title_zh: "打开示范工程并试听".to_owned(),
            instruction_zh: "在启动台选择霓虹合成器之夜示范曲，点击播放听见第一声专业混音。"
                .to_owned(),
            target_anchor_id: "transport_play_btn".to_owned(),
            target_anchor_label_zh: "走带播放区".to_owned(),
            trigger_event_key: "transport.play".to_owned(),
            shortcut_win_linux: Some("Space".to_owned()),
            shortcut_macos: Some("Space".to_owned()),
        },
        GuideStepItem {
            step_id: "first_sound_2".to_owned(),
            track: GuideTrackKind::FirstSound5Min,
            title_zh: "独奏主音合成器轨道".to_owned(),
            instruction_zh: "点击主音轨的独奏按钮，单独聆听合成器旋律与空间混响层次。".to_owned(),
            target_anchor_id: "track_solo_btn".to_owned(),
            target_anchor_label_zh: "轨道独奏按钮".to_owned(),
            trigger_event_key: "track.solo_toggle".to_owned(),
            shortcut_win_linux: Some("S".to_owned()),
            shortcut_macos: Some("S".to_owned()),
        },
        GuideStepItem {
            step_id: "first_sound_3".to_owned(),
            track: GuideTrackKind::FirstSound5Min,
            title_zh: "调整鼓组音量推子".to_owned(),
            instruction_zh: "拖动混音台鼓组推子微调动态平衡，感受实时电平表响应。".to_owned(),
            target_anchor_id: "mixer_volume_fader".to_owned(),
            target_anchor_label_zh: "混音台推子区".to_owned(),
            trigger_event_key: "mixer.fader_adjust".to_owned(),
            shortcut_win_linux: Some("F3".to_owned()),
            shortcut_macos: Some("F3".to_owned()),
        },
        GuideStepItem {
            step_id: "first_sound_4".to_owned(),
            track: GuideTrackKind::FirstSound5Min,
            title_zh: "在钢琴卷帘绘制一个音符".to_owned(),
            instruction_zh: "切换到画笔工具并在小节网格单击，快速添加自定义旋律音符。".to_owned(),
            target_anchor_id: "piano_roll_canvas".to_owned(),
            target_anchor_label_zh: "钢琴卷帘画布".to_owned(),
            trigger_event_key: "piano_roll.note_add".to_owned(),
            shortcut_win_linux: Some("B".to_owned()),
            shortcut_macos: Some("B".to_owned()),
        },
        GuideStepItem {
            step_id: "first_sound_5".to_owned(),
            track: GuideTrackKind::FirstSound5Min,
            title_zh: "保存并准备导出成品".to_owned(),
            instruction_zh: "保存当前创作进度，随时可以一键渲染立体声母带成品。".to_owned(),
            target_anchor_id: "top_export_btn".to_owned(),
            target_anchor_label_zh: "顶部导出入口".to_owned(),
            trigger_event_key: "project.save".to_owned(),
            shortcut_win_linux: Some("Ctrl+S".to_owned()),
            shortcut_macos: Some("⌘+S".to_owned()),
        },
        GuideStepItem {
            step_id: "midi_1".to_owned(),
            track: GuideTrackKind::MidiWorkflow,
            title_zh: "新建合成器乐器轨道".to_owned(),
            instruction_zh: "新增一条乐器轨道并加载内置音色，开启旋律编配流程。".to_owned(),
            target_anchor_id: "track_solo_btn".to_owned(),
            target_anchor_label_zh: "轨道列表区".to_owned(),
            trigger_event_key: "track.create_instrument".to_owned(),
            shortcut_win_linux: Some("Ctrl+T".to_owned()),
            shortcut_macos: Some("⌘+T".to_owned()),
        },
        GuideStepItem {
            step_id: "midi_2".to_owned(),
            track: GuideTrackKind::MidiWorkflow,
            title_zh: "设定循环区间并开启节拍器".to_owned(),
            instruction_zh: "框选四小节循环并打开节拍提示音，方便反复打磨律动。".to_owned(),
            target_anchor_id: "transport_play_btn".to_owned(),
            target_anchor_label_zh: "循环与节拍器".to_owned(),
            trigger_event_key: "transport.loop_toggle".to_owned(),
            shortcut_win_linux: Some("L".to_owned()),
            shortcut_macos: Some("L".to_owned()),
        },
        GuideStepItem {
            step_id: "midi_3".to_owned(),
            track: GuideTrackKind::MidiWorkflow,
            title_zh: "绘制基础和弦进行".to_owned(),
            instruction_zh: "在钢琴卷帘中绘制四小节三和弦，搭建整曲和声骨架。".to_owned(),
            target_anchor_id: "piano_roll_canvas".to_owned(),
            target_anchor_label_zh: "钢琴卷帘画布".to_owned(),
            trigger_event_key: "piano_roll.chord_draw".to_owned(),
            shortcut_win_linux: Some("B".to_owned()),
            shortcut_macos: Some("B".to_owned()),
        },
        GuideStepItem {
            step_id: "midi_4".to_owned(),
            track: GuideTrackKind::MidiWorkflow,
            title_zh: "量化音符对齐节拍网格".to_owned(),
            instruction_zh: "框选全部音符并执行量化，使演奏起点紧贴节拍网格。".to_owned(),
            target_anchor_id: "piano_roll_canvas".to_owned(),
            target_anchor_label_zh: "量化工具栏".to_owned(),
            trigger_event_key: "piano_roll.quantize".to_owned(),
            shortcut_win_linux: Some("Q".to_owned()),
            shortcut_macos: Some("Q".to_owned()),
        },
        GuideStepItem {
            step_id: "midi_5".to_owned(),
            track: GuideTrackKind::MidiWorkflow,
            title_zh: "复制扩展乐段结构".to_owned(),
            instruction_zh: "紧邻复制当前四小节乐段并微调尾音，形成完整主歌段落。".to_owned(),
            target_anchor_id: "piano_roll_canvas".to_owned(),
            target_anchor_label_zh: "编曲时间轴".to_owned(),
            trigger_event_key: "arrangement.duplicate".to_owned(),
            shortcut_win_linux: Some("Ctrl+D".to_owned()),
            shortcut_macos: Some("⌘+D".to_owned()),
        },
        GuideStepItem {
            step_id: "mixing_1".to_owned(),
            track: GuideTrackKind::MixingAndBuses,
            title_zh: "展开全景混音台视图".to_owned(),
            instruction_zh: "切换底部混音面板，总览全部音轨音量、声像与效果插入槽。".to_owned(),
            target_anchor_id: "mixer_volume_fader".to_owned(),
            target_anchor_label_zh: "底部混音台".to_owned(),
            trigger_event_key: "view.mixer_toggle".to_owned(),
            shortcut_win_linux: Some("F3".to_owned()),
            shortcut_macos: Some("F3".to_owned()),
        },
        GuideStepItem {
            step_id: "mixing_2".to_owned(),
            track: GuideTrackKind::MixingAndBuses,
            title_zh: "编组鼓组与乐器总线".to_owned(),
            instruction_zh: "将同类分轨路由至同一条编组总线，方便统一压缩与整体推子控制。"
                .to_owned(),
            target_anchor_id: "mixer_volume_fader".to_owned(),
            target_anchor_label_zh: "总线路由槽".to_owned(),
            trigger_event_key: "mixer.bus_assign".to_owned(),
            shortcut_win_linux: Some("Ctrl+G".to_owned()),
            shortcut_macos: Some("⌘+G".to_owned()),
        },
        GuideStepItem {
            step_id: "mixing_3".to_owned(),
            track: GuideTrackKind::MixingAndBuses,
            title_zh: "调节空间声像平衡".to_owned(),
            instruction_zh: "适当将吉他与和声向左右声道展开，为中央人声与底鼓留出清晰空间。"
                .to_owned(),
            target_anchor_id: "mixer_volume_fader".to_owned(),
            target_anchor_label_zh: "声像旋钮".to_owned(),
            trigger_event_key: "mixer.pan_adjust".to_owned(),
            shortcut_win_linux: Some("Alt+Click".to_owned()),
            shortcut_macos: Some("⌥+Click".to_owned()),
        },
        GuideStepItem {
            step_id: "mixing_4".to_owned(),
            track: GuideTrackKind::MixingAndBuses,
            title_zh: "挂载均衡与动态效果".to_owned(),
            instruction_zh: "在插入效果槽挂载参数均衡器与压缩器，清理低频浑浊并稳定动态。"
                .to_owned(),
            target_anchor_id: "mixer_volume_fader".to_owned(),
            target_anchor_label_zh: "效果插入槽".to_owned(),
            trigger_event_key: "mixer.insert_add".to_owned(),
            shortcut_win_linux: Some("Shift+E".to_owned()),
            shortcut_macos: Some("⇧+E".to_owned()),
        },
        GuideStepItem {
            step_id: "mixing_5".to_owned(),
            track: GuideTrackKind::MixingAndBuses,
            title_zh: "观察主输出安全余量".to_owned(),
            instruction_zh: "确认主输出峰值表未触发红灯过载，为母带润色保留充足动态余量。"
                .to_owned(),
            target_anchor_id: "mixer_volume_fader".to_owned(),
            target_anchor_label_zh: "主输出电平表".to_owned(),
            trigger_event_key: "mixer.master_check".to_owned(),
            shortcut_win_linux: Some("Shift+B".to_owned()),
            shortcut_macos: Some("⇧+B".to_owned()),
        },
        GuideStepItem {
            step_id: "export_1".to_owned(),
            track: GuideTrackKind::ExportAndDelivery,
            title_zh: "框选成品起止范围".to_owned(),
            instruction_zh: "在时间轴标尺拖拽设定循环范围，确保片头呼吸与尾音残响完整覆盖。"
                .to_owned(),
            target_anchor_id: "transport_play_btn".to_owned(),
            target_anchor_label_zh: "时间轴标尺".to_owned(),
            trigger_event_key: "timeline.range_set".to_owned(),
            shortcut_win_linux: Some("L".to_owned()),
            shortcut_macos: Some("L".to_owned()),
        },
        GuideStepItem {
            step_id: "export_2".to_owned(),
            track: GuideTrackKind::ExportAndDelivery,
            title_zh: "打开母带与响度视图".to_owned(),
            instruction_zh: "切换至母带面板核对综合响度与真峰值指标，满足主流发行平台要求。"
                .to_owned(),
            target_anchor_id: "mixer_volume_fader".to_owned(),
            target_anchor_label_zh: "底部母带标签".to_owned(),
            trigger_event_key: "view.mastering_open".to_owned(),
            shortcut_win_linux: Some("F5".to_owned()),
            shortcut_macos: Some("F5".to_owned()),
        },
        GuideStepItem {
            step_id: "export_3".to_owned(),
            track: GuideTrackKind::ExportAndDelivery,
            title_zh: "冻结高负载合成器轨道".to_owned(),
            instruction_zh: "对已完成编配的复杂轨道执行冻结，保障整曲导出前实时回放零卡顿。"
                .to_owned(),
            target_anchor_id: "track_solo_btn".to_owned(),
            target_anchor_label_zh: "轨道冻结按钮".to_owned(),
            trigger_event_key: "track.freeze".to_owned(),
            shortcut_win_linux: Some("Ctrl+Shift+F".to_owned()),
            shortcut_macos: Some("⌘+⇧+F".to_owned()),
        },
        GuideStepItem {
            step_id: "export_4".to_owned(),
            track: GuideTrackKind::ExportAndDelivery,
            title_zh: "执行高质量成品音频导出".to_owned(),
            instruction_zh: "打开导出对话框选择无损采样格式，一键生成可发行立体声成品。".to_owned(),
            target_anchor_id: "top_export_btn".to_owned(),
            target_anchor_label_zh: "顶部导出按钮".to_owned(),
            trigger_event_key: "project.export".to_owned(),
            shortcut_win_linux: Some("Ctrl+Shift+E".to_owned()),
            shortcut_macos: Some("⌘+⇧+E".to_owned()),
        },
        GuideStepItem {
            step_id: "export_5".to_owned(),
            track: GuideTrackKind::ExportAndDelivery,
            title_zh: "归档备份工程素材".to_owned(),
            instruction_zh: "使用工程归档功能将音频素材一并打包，方便跨设备迁移与长期留档。"
                .to_owned(),
            target_anchor_id: "top_export_btn".to_owned(),
            target_anchor_label_zh: "工程归档按钮".to_owned(),
            trigger_event_key: "project.archive".to_owned(),
            shortcut_win_linux: Some("Ctrl+Alt+S".to_owned()),
            shortcut_macos: Some("⌘+⌥+S".to_owned()),
        },
    ]
}

#[must_use]
pub fn build_factory_shortcuts() -> Vec<ShortcutEntry> {
    let raw: &[(&str, ShortcutCategory, &str, &str, &str, &str, &str)] = &[
        (
            "tr_play",
            ShortcutCategory::Transport,
            "播放或暂停",
            "启动或暂停当前工程走带播放",
            "Space",
            "Space",
            "全局走带",
        ),
        (
            "tr_stop",
            ShortcutCategory::Transport,
            "停止并归位",
            "停止播放并将播放头返回上次起点",
            "Enter",
            "Return",
            "全局走带",
        ),
        (
            "tr_record",
            ShortcutCategory::Transport,
            "开始或停止录制",
            "立即开启或结束音轨与乐器录制",
            "R",
            "R",
            "全局走带",
        ),
        (
            "tr_loop",
            ShortcutCategory::Transport,
            "开关段落循环",
            "启用或关闭当前选定循环区间",
            "L",
            "L",
            "全局走带",
        ),
        (
            "tr_metro",
            ShortcutCategory::Transport,
            "开关节拍器",
            "开启或关闭录音与编曲节拍提示音",
            "K",
            "K",
            "全局走带",
        ),
        (
            "tr_home",
            ShortcutCategory::Transport,
            "跳回工程开头",
            "将播放头快速定位至第一小节首拍",
            "Home",
            "Fn+Left",
            "全局走带",
        ),
        (
            "tr_nudge_l",
            ShortcutCategory::Transport,
            "播放头后退一小节",
            "按小节步长快速向左移动播放头",
            "Comma",
            "Comma",
            "全局走带",
        ),
        (
            "tr_nudge_r",
            ShortcutCategory::Transport,
            "播放头前进一小节",
            "按小节步长快速向右移动播放头",
            "Period",
            "Period",
            "全局走带",
        ),
        (
            "ar_undo",
            ShortcutCategory::ArrangementEdit,
            "撤销上一步操作",
            "撤回最近一次编曲、音符或参数修改",
            "Ctrl+Z",
            "⌘+Z",
            "编曲编辑",
        ),
        (
            "ar_redo",
            ShortcutCategory::ArrangementEdit,
            "重做已撤销操作",
            "恢复刚刚被撤销的工程改动",
            "Ctrl+Shift+Z",
            "⌘+⇧+Z",
            "编曲编辑",
        ),
        (
            "ar_split",
            ShortcutCategory::ArrangementEdit,
            "在播放头处拆分片段",
            "将选中音频或乐器片段沿播放头切分",
            "Ctrl+E",
            "⌘+E",
            "时间轴",
        ),
        (
            "ar_dup",
            ShortcutCategory::ArrangementEdit,
            "紧邻复制选中片段",
            "在选中片段后方无缝复制相同乐段",
            "Ctrl+D",
            "⌘+D",
            "时间轴",
        ),
        (
            "ar_delete",
            ShortcutCategory::ArrangementEdit,
            "删除选中片段",
            "从当前轨道移除所选片段或标记",
            "Delete",
            "Backspace",
            "时间轴",
        ),
        (
            "ar_join",
            ShortcutCategory::ArrangementEdit,
            "合并选中片段",
            "将相邻同类片段整合成连续片段",
            "Ctrl+J",
            "⌘+J",
            "时间轴",
        ),
        (
            "ar_snap",
            ShortcutCategory::ArrangementEdit,
            "切换网格吸附",
            "开启或关闭时间轴片段对齐网格",
            "N",
            "N",
            "时间轴",
        ),
        (
            "ar_new_track",
            ShortcutCategory::ArrangementEdit,
            "新建乐器轨道",
            "在工程中追加一条可编辑新轨道",
            "Ctrl+T",
            "⌘+T",
            "轨道列表",
        ),
        (
            "pr_draw",
            ShortcutCategory::PianoRollMidi,
            "切换画笔绘制工具",
            "在钢琴卷帘直接单击绘制或擦除音符",
            "B",
            "B",
            "钢琴卷帘",
        ),
        (
            "pr_select",
            ShortcutCategory::PianoRollMidi,
            "切换框选指针工具",
            "框选、拖动或缩放已有音符时值",
            "V",
            "V",
            "钢琴卷帘",
        ),
        (
            "pr_quantize",
            ShortcutCategory::PianoRollMidi,
            "量化选中音符",
            "将所选音符起点对齐至当前节拍网格",
            "Q",
            "Q",
            "钢琴卷帘",
        ),
        (
            "pr_oct_up",
            ShortcutCategory::PianoRollMidi,
            "选中音符升八度",
            "将当前选定音符整体升高十二半音",
            "Shift+Up",
            "⇧+Up",
            "钢琴卷帘",
        ),
        (
            "pr_oct_dn",
            ShortcutCategory::PianoRollMidi,
            "选中音符降八度",
            "将当前选定音符整体降低十二半音",
            "Shift+Down",
            "⇧+Down",
            "钢琴卷帘",
        ),
        (
            "pr_semi_up",
            ShortcutCategory::PianoRollMidi,
            "选中音符升半音",
            "将当前选定音符音高微调升高一半音",
            "Up",
            "Up",
            "钢琴卷帘",
        ),
        (
            "pr_semi_dn",
            ShortcutCategory::PianoRollMidi,
            "选中音符降半音",
            "将当前选定音符音高微调降低一半音",
            "Down",
            "Down",
            "钢琴卷帘",
        ),
        (
            "pr_legato",
            ShortcutCategory::PianoRollMidi,
            "连奏衔接音符",
            "延长音符尾部使其平滑衔接下一音符",
            "Ctrl+L",
            "⌘+L",
            "钢琴卷帘",
        ),
        (
            "mx_mute",
            ShortcutCategory::MixerRouting,
            "切换选中轨道静音",
            "快速静音或恢复当前焦点轨道声音",
            "M",
            "M",
            "混音台",
        ),
        (
            "mx_solo",
            ShortcutCategory::MixerRouting,
            "切换选中轨道独奏",
            "单独聆听当前轨道并静音其余轨道",
            "S",
            "S",
            "混音台",
        ),
        (
            "mx_arm",
            ShortcutCategory::MixerRouting,
            "切换录音待命状态",
            "启用或关闭当前轨道的实时录音准备",
            "A",
            "A",
            "混音台",
        ),
        (
            "mx_group",
            ShortcutCategory::MixerRouting,
            "新建总线编组",
            "将选定多条轨道汇聚至统一控制总线",
            "Ctrl+G",
            "⌘+G",
            "混音台",
        ),
        (
            "mx_freeze",
            ShortcutCategory::MixerRouting,
            "冻结或解冻轨道",
            "将重负载乐器轨道渲染冻结释放算力",
            "Ctrl+Shift+F",
            "⌘+⇧+F",
            "混音台",
        ),
        (
            "mx_insert",
            ShortcutCategory::MixerRouting,
            "展开效果器插入槽",
            "快速打开或切换当前轨道效果链面板",
            "Shift+E",
            "⇧+E",
            "混音台",
        ),
        (
            "mx_reset_gain",
            ShortcutCategory::MixerRouting,
            "重置推子至零分贝",
            "将选中推子或声像一键还原默认值",
            "Alt+Click",
            "⌥+Click",
            "混音台",
        ),
        (
            "mx_bypass",
            ShortcutCategory::MixerRouting,
            "旁通轨道效果链",
            "一键对比加效果前后的干湿声听感",
            "Shift+B",
            "⇧+B",
            "混音台",
        ),
        (
            "ws_palette",
            ShortcutCategory::WorkspaceNavigation,
            "打开全局命令面板",
            "搜索并执行任意工作台功能与操作",
            "Ctrl+K",
            "⌘+K",
            "全局工作区",
        ),
        (
            "ws_cheatsheet",
            ShortcutCategory::WorkspaceNavigation,
            "呼出快捷键速查",
            "打开或关闭分类快捷键实时检索浮层",
            "F1",
            "F1",
            "全局工作区",
        ),
        (
            "ws_mixer",
            ShortcutCategory::WorkspaceNavigation,
            "切换底部混音面板",
            "展开或收起全景混音台与总线视图",
            "F3",
            "F3",
            "全局工作区",
        ),
        (
            "ws_browser",
            ShortcutCategory::WorkspaceNavigation,
            "切换左侧素材浏览器",
            "显示或隐藏音色预设与采样浏览栏",
            "F2",
            "F2",
            "全局工作区",
        ),
        (
            "ws_inspector",
            ShortcutCategory::WorkspaceNavigation,
            "切换右侧属性检查器",
            "展开或收起轨道与片段详情检查栏",
            "F4",
            "F4",
            "全局工作区",
        ),
        (
            "ws_mastering",
            ShortcutCategory::WorkspaceNavigation,
            "切换母带与响度视图",
            "快速跳转至母带机架与响度仪表区",
            "F5",
            "F5",
            "全局工作区",
        ),
        (
            "ws_zoom_in",
            ShortcutCategory::WorkspaceNavigation,
            "横向放大时间轴",
            "聚焦细看当前播放头附近的波形与节拍",
            "Ctrl+Plus",
            "⌘+Plus",
            "全局工作区",
        ),
        (
            "ws_zoom_out",
            ShortcutCategory::WorkspaceNavigation,
            "横向缩小时间轴",
            "拉远视野浏览整首曲目的结构段落",
            "Ctrl+Minus",
            "⌘+Minus",
            "全局工作区",
        ),
        (
            "pf_new",
            ShortcutCategory::ProjectFile,
            "新建空白或模板工程",
            "打开商业启动台选择模板或创建新工程",
            "Ctrl+N",
            "⌘+N",
            "工程文件",
        ),
        (
            "pf_open",
            ShortcutCategory::ProjectFile,
            "打开已有工程文件",
            "从本地磁盘浏览并载入已保存工程",
            "Ctrl+O",
            "⌘+O",
            "工程文件",
        ),
        (
            "pf_save",
            ShortcutCategory::ProjectFile,
            "保存当前工程",
            "立即将当前编曲与混音状态写入磁盘",
            "Ctrl+S",
            "⌘+S",
            "工程文件",
        ),
        (
            "pf_save_as",
            ShortcutCategory::ProjectFile,
            "另存为新版本工程",
            "保留当前副本并另存为新的工程文件",
            "Ctrl+Shift+S",
            "⌘+⇧+S",
            "工程文件",
        ),
        (
            "pf_export",
            ShortcutCategory::ProjectFile,
            "导出成品音频文件",
            "将当前工程渲染输出为高质量立体声音频",
            "Ctrl+Shift+E",
            "⌘+⇧+E",
            "工程文件",
        ),
        (
            "pf_archive",
            ShortcutCategory::ProjectFile,
            "打包归档工程素材",
            "收集全部关联采样生成可迁移工程归档",
            "Ctrl+Alt+S",
            "⌘+⌥+S",
            "工程文件",
        ),
        (
            "pf_prefs",
            ShortcutCategory::ProjectFile,
            "打开硬件与音频偏好",
            "配置音频接口、采样率与缓冲区参数",
            "Ctrl+Comma",
            "⌘+Comma",
            "工程文件",
        ),
        (
            "pf_close_modal",
            ShortcutCategory::ProjectFile,
            "关闭当前浮层弹窗",
            "退出快捷键速查、命令面板或设置浮层",
            "Esc",
            "Esc",
            "全局工作区",
        ),
    ];

    raw.iter()
        .map(|(id, cat, title, desc, win, mac, scope)| ShortcutEntry {
            entry_id: (*id).to_owned(),
            category: *cat,
            action_title_zh: (*title).to_owned(),
            description_zh: (*desc).to_owned(),
            key_combo_win_linux: (*win).to_owned(),
            key_combo_macos: (*mac).to_owned(),
            context_scope_zh: (*scope).to_owned(),
        })
        .collect()
}
