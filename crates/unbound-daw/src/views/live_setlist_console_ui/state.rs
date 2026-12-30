use serde::{Deserialize, Serialize};

use crate::views::live_setlist_console_ui::copy::{
    COPY_FILTER_ALL, COPY_FILTER_ARMED, COPY_FILTER_READY, COPY_MODE_BAR_QUANTIZED,
    COPY_MODE_BEAT_QUANTIZED, COPY_MODE_IMMEDIATE, COPY_PRELOAD_DEGRADED, COPY_PRELOAD_IDLE,
    COPY_PRELOAD_LOADING, COPY_PRELOAD_READY, COPY_SECTION_BRIDGE, COPY_SECTION_CHORUS,
    COPY_SECTION_INTRO, COPY_SECTION_OUTRO, COPY_SECTION_PRE_CHORUS, COPY_SECTION_SOLO,
    COPY_SECTION_VERSE, format_sample_song_title,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_VISIBLE_SONG_ROWS: usize = 16;
pub const MAX_VISIBLE_CUE_CHIPS: usize = 6;
pub const DEFAULT_CROSSFADE_MS: u16 = 350;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetlistFilter {
    #[default]
    All,
    ReadyOnly,
    ArmedOnly,
}

impl SetlistFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::ReadyOnly, Self::ArmedOnly];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => COPY_FILTER_ALL,
            Self::ReadyOnly => COPY_FILTER_READY,
            Self::ArmedOnly => COPY_FILTER_ARMED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionMode {
    #[default]
    BarQuantized,
    BeatQuantized,
    Immediate,
}

impl TransitionMode {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::BarQuantized => COPY_MODE_BAR_QUANTIZED,
            Self::BeatQuantized => COPY_MODE_BEAT_QUANTIZED,
            Self::Immediate => COPY_MODE_IMMEDIATE,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::BarQuantized => Self::BeatQuantized,
            Self::BeatQuantized => Self::Immediate,
            Self::Immediate => Self::BarQuantized,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreloadSlotState {
    #[default]
    Idle,
    Loading,
    Ready,
    Degraded,
}

impl PreloadSlotState {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => COPY_PRELOAD_IDLE,
            Self::Loading => COPY_PRELOAD_LOADING,
            Self::Ready => COPY_PRELOAD_READY,
            Self::Degraded => COPY_PRELOAD_DEGRADED,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionCueItem {
    pub cue_id: String,
    pub label: String,
    pub bars_total: u16,
    pub summary_line: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

impl SetlistSongItem {
    #[must_use]
    pub fn clamped_progress(&self) -> f32 {
        self.preload_progress.clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn is_ready(&self) -> bool {
        matches!(self.preload_state, PreloadSlotState::Ready)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveSetlistConsoleAction {
    ArmSong(usize),
    ArmNext,
    TriggerSwitchNow,
    ToggleShowLock,
    JumpCue(String),
    SelectFilter(SetlistFilter),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveSetlistConsoleState {
    pub songs: Vec<SetlistSongItem>,
    pub active_song_index: usize,
    pub armed_song_index: Option<usize>,
    pub active_cue_index: usize,
    pub cue_progress: f32,
    pub cue_countdown_bars: u16,
    pub show_locked: bool,
    pub filter: SetlistFilter,
    pub scroll_offset: usize,
    pub total_latency_ms: f32,
    pub transition_mode: TransitionMode,
    pub crossfade_ms: u16,
    pub theme_id: DawThemeId,
    pub last_notice: Option<String>,
}

impl Default for LiveSetlistConsoleState {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl LiveSetlistConsoleState {
    #[must_use]
    pub fn new(songs: Vec<SetlistSongItem>) -> Self {
        let armed_song_index = if songs.len() > 1 { Some(1) } else { None };
        Self {
            songs,
            active_song_index: 0,
            armed_song_index,
            active_cue_index: 0,
            cue_progress: 0.35,
            cue_countdown_bars: 4,
            show_locked: false,
            filter: SetlistFilter::All,
            scroll_offset: 0,
            total_latency_ms: 4.2,
            transition_mode: TransitionMode::BarQuantized,
            crossfade_ms: DEFAULT_CROSSFADE_MS,
            theme_id: DawThemeId::Dark,
            last_notice: None,
        }
    }

    #[must_use]
    pub fn filtered_song_indices(&self) -> Vec<usize> {
        let mut indices = Vec::with_capacity(self.songs.len());
        for (idx, song) in self.songs.iter().enumerate() {
            let keep = match self.filter {
                SetlistFilter::All => true,
                SetlistFilter::ReadyOnly => song.is_ready(),
                SetlistFilter::ArmedOnly => self.armed_song_index == Some(idx),
            };
            if keep {
                indices.push(idx);
            }
        }
        indices
    }

    #[must_use]
    pub fn visible_song_window(&self) -> (Vec<usize>, usize, usize, usize) {
        let filtered = self.filtered_song_indices();
        let total = filtered.len();
        if total == 0 {
            return (Vec::new(), 0, 0, 0);
        }
        let max_start = total.saturating_sub(MAX_VISIBLE_SONG_ROWS);
        let start = self.scroll_offset.min(max_start);
        let end = (start + MAX_VISIBLE_SONG_ROWS).min(total);
        let mut slice = Vec::with_capacity(end.saturating_sub(start));
        for &idx in &filtered[start..end] {
            slice.push(idx);
        }
        (slice, start, end, total)
    }

    #[must_use]
    pub fn active_song(&self) -> Option<&SetlistSongItem> {
        self.songs.get(self.active_song_index)
    }

    #[must_use]
    pub fn armed_song(&self) -> Option<&SetlistSongItem> {
        self.armed_song_index.and_then(|idx| self.songs.get(idx))
    }

    #[must_use]
    pub fn active_cue(&self) -> Option<&SectionCueItem> {
        self.active_song()
            .and_then(|song| song.cues.get(self.active_cue_index))
    }

    #[must_use]
    pub fn next_cue(&self) -> Option<&SectionCueItem> {
        self.active_song()
            .and_then(|song| song.cues.get(self.active_cue_index + 1))
    }

    #[must_use]
    pub fn clamped_cue_progress(&self) -> f32 {
        self.cue_progress.clamp(0.0, 1.0)
    }

    pub fn set_scroll_offset(&mut self, offset: usize) {
        let total = self.filtered_song_indices().len();
        let max_start = total.saturating_sub(MAX_VISIBLE_SONG_ROWS);
        self.scroll_offset = offset.min(max_start);
    }

    pub fn apply_action(&mut self, action: LiveSetlistConsoleAction) -> bool {
        match action {
            LiveSetlistConsoleAction::ToggleShowLock => {
                self.show_locked = !self.show_locked;
                true
            }
            LiveSetlistConsoleAction::SelectFilter(filter) => {
                if self.filter == filter {
                    return false;
                }
                self.filter = filter;
                self.scroll_offset = 0;
                true
            }
            LiveSetlistConsoleAction::ArmSong(index) => {
                if index >= self.songs.len() {
                    return false;
                }
                if self.show_locked {
                    return false;
                }
                self.armed_song_index = Some(index);
                self.ensure_visible(index);
                true
            }
            LiveSetlistConsoleAction::ArmNext => {
                if self.songs.is_empty() || self.show_locked {
                    return false;
                }
                let base = self.armed_song_index.unwrap_or(self.active_song_index);
                let next = (base + 1) % self.songs.len();
                self.armed_song_index = Some(next);
                self.ensure_visible(next);
                true
            }
            LiveSetlistConsoleAction::TriggerSwitchNow => {
                if self.songs.is_empty() || self.show_locked {
                    return false;
                }
                let Some(target) = self.armed_song_index else {
                    return false;
                };
                if target >= self.songs.len() {
                    return false;
                }
                self.active_song_index = target;
                self.active_cue_index = 0;
                self.cue_progress = 0.0;
                self.cue_countdown_bars = self
                    .songs
                    .get(target)
                    .and_then(|s| s.cues.first())
                    .map_or(0, |c| c.bars_total);
                let next_arm = if target + 1 < self.songs.len() {
                    Some(target + 1)
                } else {
                    None
                };
                self.armed_song_index = next_arm;
                self.ensure_visible(target);
                true
            }
            LiveSetlistConsoleAction::JumpCue(cue_id) => {
                if self.show_locked {
                    return false;
                }
                let Some(song) = self.songs.get(self.active_song_index) else {
                    return false;
                };
                let Some(pos) = song.cues.iter().position(|cue| cue.cue_id == cue_id) else {
                    return false;
                };
                self.active_cue_index = pos;
                self.cue_progress = 0.0;
                self.cue_countdown_bars = song.cues[pos].bars_total;
                true
            }
        }
    }

    fn ensure_visible(&mut self, song_index: usize) {
        let filtered = self.filtered_song_indices();
        let Some(pos) = filtered.iter().position(|&idx| idx == song_index) else {
            return;
        };
        if pos < self.scroll_offset {
            self.scroll_offset = pos;
        } else if pos >= self.scroll_offset + MAX_VISIBLE_SONG_ROWS {
            self.scroll_offset = pos + 1 - MAX_VISIBLE_SONG_ROWS;
        }
    }
}

#[must_use]
pub fn sample_50_songs_state() -> LiveSetlistConsoleState {
    let keys = [
        "C大调", "G大调", "D大调", "A小调", "E小调", "F大调", "Bb大调", "Eb大调",
    ];
    let cue_names = [
        COPY_SECTION_INTRO,
        COPY_SECTION_VERSE,
        COPY_SECTION_PRE_CHORUS,
        COPY_SECTION_CHORUS,
        COPY_SECTION_BRIDGE,
        COPY_SECTION_SOLO,
        COPY_SECTION_OUTRO,
    ];
    let mut songs = Vec::with_capacity(50);
    for i in 0..50usize {
        let preload_state = match i % 10 {
            0..=6 => PreloadSlotState::Ready,
            7 => PreloadSlotState::Loading,
            8 => PreloadSlotState::Idle,
            _ => PreloadSlotState::Degraded,
        };
        let preload_progress = match preload_state {
            PreloadSlotState::Ready => 1.0,
            PreloadSlotState::Loading => 0.62,
            PreloadSlotState::Idle => 0.0,
            PreloadSlotState::Degraded => 0.45,
        };
        let mut cues = Vec::with_capacity(cue_names.len());
        for (c_idx, &name) in cue_names.iter().enumerate() {
            cues.push(SectionCueItem {
                cue_id: format!("s{i:02}_c{c_idx}"),
                label: name.to_string(),
                bars_total: 8 + ((c_idx as u16 % 3) * 4),
                summary_line: format!("{name}段落提示，保持稳定律动与呼吸"),
            });
        }
        songs.push(SetlistSongItem {
            song_id: format!("song_{i:02}"),
            order_number: (i + 1) as u16,
            title: format_sample_song_title(i + 1),
            bpm: 96 + ((i as u16 * 7) % 48),
            meter_numerator: if i % 7 == 0 { 3 } else { 4 },
            meter_denominator: 4,
            key_name: keys[i % keys.len()].to_string(),
            preload_state,
            preload_progress,
            cues,
        });
    }
    LiveSetlistConsoleState::new(songs)
}
