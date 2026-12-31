use std::collections::BTreeSet;

use super::copy::lookup_copy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ClickSubdivisionKind {
    #[default]
    Quarter,
    Eighth,
    Triplet,
    Sixteenth,
    Sextuplet,
    DottedEighth,
}

impl ClickSubdivisionKind {
    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => lookup_copy("click_cue.subdivision.quarter"),
            Self::Eighth => lookup_copy("click_cue.subdivision.eighth"),
            Self::Triplet => lookup_copy("click_cue.subdivision.triplet"),
            Self::Sixteenth => lookup_copy("click_cue.subdivision.sixteenth"),
            Self::Sextuplet => lookup_copy("click_cue.subdivision.sextuplet"),
            Self::DottedEighth => lookup_copy("click_cue.subdivision.dotted_eighth"),
        }
    }

    #[must_use]
    pub const fn steps_per_beat(self) -> u8 {
        match self {
            Self::Quarter => 1,
            Self::Eighth | Self::DottedEighth => 2,
            Self::Triplet => 3,
            Self::Sixteenth => 4,
            Self::Sextuplet => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum BeatAccentLevel {
    Silent,
    Ghost,
    #[default]
    Normal,
    Primary,
    Downbeat,
}

impl BeatAccentLevel {
    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Silent => lookup_copy("click_cue.accent.silent"),
            Self::Ghost => lookup_copy("click_cue.accent.ghost"),
            Self::Normal => lookup_copy("click_cue.accent.normal"),
            Self::Primary => lookup_copy("click_cue.accent.primary"),
            Self::Downbeat => lookup_copy("click_cue.accent.downbeat"),
        }
    }

    #[must_use]
    pub const fn height_ratio(self) -> f32 {
        match self {
            Self::Silent => 0.12,
            Self::Ghost => 0.32,
            Self::Normal => 0.56,
            Self::Primary => 0.78,
            Self::Downbeat => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CueVoiceMarkerKind {
    #[default]
    SectionIntro,
    CountInOneTwoThreeFour,
    RepeatSection,
    TransitionWarning,
    BreakdownQuiet,
    EndingHold,
    CustomVoice,
}

impl CueVoiceMarkerKind {
    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SectionIntro => lookup_copy("click_cue.cue.section_intro"),
            Self::CountInOneTwoThreeFour => lookup_copy("click_cue.cue.count_in_1234"),
            Self::RepeatSection => lookup_copy("click_cue.cue.repeat_section"),
            Self::TransitionWarning => lookup_copy("click_cue.cue.transition_warning"),
            Self::BreakdownQuiet => lookup_copy("click_cue.cue.breakdown_quiet"),
            Self::EndingHold => lookup_copy("click_cue.cue.ending_hold"),
            Self::CustomVoice => lookup_copy("click_cue.cue.custom_voice"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickTimelineSection {
    pub section_id: String,
    pub label_zh: String,
    pub start_bar: u32,
    pub bar_count: u32,
    pub bpm: f32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub subdivision: ClickSubdivisionKind,
    pub accent_pattern: Vec<BeatAccentLevel>,
    pub drop_click_bars: BTreeSet<u32>,
    pub count_in_bars: u8,
}

impl ClickTimelineSection {
    #[must_use]
    pub fn clamped_bpm(&self) -> f32 {
        if self.bpm.is_finite() {
            self.bpm.clamp(20.0, 300.0)
        } else {
            120.0
        }
    }

    #[must_use]
    pub const fn safe_bar_count(&self) -> u32 {
        if self.bar_count == 0 {
            1
        } else {
            self.bar_count
        }
    }

    #[must_use]
    pub const fn end_bar_exclusive(&self) -> u32 {
        self.start_bar.saturating_add(self.safe_bar_count())
    }

    #[must_use]
    pub const fn safe_time_sig_num(&self) -> u8 {
        if self.time_sig_num == 0 {
            4
        } else if self.time_sig_num > 16 {
            16
        } else {
            self.time_sig_num
        }
    }

    #[must_use]
    pub const fn safe_time_sig_den(&self) -> u8 {
        match self.time_sig_den {
            2 | 4 | 8 | 16 => self.time_sig_den,
            _ => 4,
        }
    }

    #[must_use]
    pub fn accent_for_beat(&self, beat_index: usize) -> BeatAccentLevel {
        if let Some(&level) = self.accent_pattern.get(beat_index) {
            return level;
        }
        if beat_index == 0 {
            BeatAccentLevel::Downbeat
        } else if beat_index % 2 == 0 {
            BeatAccentLevel::Primary
        } else {
            BeatAccentLevel::Normal
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueVoiceMarker {
    pub cue_id: String,
    pub bar: u32,
    pub beat: f32,
    pub pre_roll_beats: f32,
    pub kind: CueVoiceMarkerKind,
    pub text_zh: String,
    pub duck_backing_db: f32,
}

impl CueVoiceMarker {
    #[must_use]
    pub fn display_label(&self) -> &str {
        let trimmed = self.text_zh.trim();
        if trimmed.is_empty() {
            self.kind.label_zh()
        } else {
            trimmed
        }
    }

    #[must_use]
    pub fn bar_position(&self, beats_per_bar: u8) -> f32 {
        let denom = f32::from(beats_per_bar.max(1));
        let safe_beat = if self.beat.is_finite() {
            self.beat.clamp(0.0, denom)
        } else {
            0.0
        };
        (self.bar as f32) + (safe_beat / denom)
    }

    #[must_use]
    pub fn safe_pre_roll_bars(&self, beats_per_bar: u8) -> f32 {
        let denom = f32::from(beats_per_bar.max(1));
        let pre = if self.pre_roll_beats.is_finite() {
            self.pre_roll_beats.clamp(0.0, 16.0)
        } else {
            0.0
        };
        pre / denom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountInIndicatorState {
    pub active: bool,
    pub total_bars: u8,
    pub current_bar: u8,
    pub current_beat: u8,
    pub beats_per_bar: u8,
}

impl Default for CountInIndicatorState {
    fn default() -> Self {
        Self {
            active: false,
            total_bars: 2,
            current_bar: 1,
            current_beat: 1,
            beats_per_bar: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickCueTimelineViewState {
    pub song_title_zh: String,
    pub sections: Vec<ClickTimelineSection>,
    pub cue_markers: Vec<CueVoiceMarker>,
    pub playhead_bar: f32,
    pub visible_start_bar: f32,
    pub visible_bar_span: f32,
    pub is_playing: bool,
    pub selected_section_id: Option<String>,
    pub selected_cue_id: Option<String>,
    pub count_in: CountInIndicatorState,
}

impl Default for ClickCueTimelineViewState {
    fn default() -> Self {
        let mut chorus_drops = BTreeSet::new();
        chorus_drops.insert(11);
        chorus_drops.insert(12);

        let sections = vec![
            ClickTimelineSection {
                section_id: String::from("sec-intro"),
                label_zh: String::from("前奏"),
                start_bar: 1,
                bar_count: 8,
                bpm: 118.0,
                time_sig_num: 4,
                time_sig_den: 4,
                subdivision: ClickSubdivisionKind::Eighth,
                accent_pattern: vec![
                    BeatAccentLevel::Downbeat,
                    BeatAccentLevel::Normal,
                    BeatAccentLevel::Primary,
                    BeatAccentLevel::Ghost,
                ],
                drop_click_bars: BTreeSet::new(),
                count_in_bars: 2,
            },
            ClickTimelineSection {
                section_id: String::from("sec-chorus"),
                label_zh: String::from("副歌"),
                start_bar: 9,
                bar_count: 8,
                bpm: 128.0,
                time_sig_num: 4,
                time_sig_den: 4,
                subdivision: ClickSubdivisionKind::Sixteenth,
                accent_pattern: vec![
                    BeatAccentLevel::Downbeat,
                    BeatAccentLevel::Ghost,
                    BeatAccentLevel::Primary,
                    BeatAccentLevel::Normal,
                ],
                drop_click_bars: chorus_drops,
                count_in_bars: 0,
            },
            ClickTimelineSection {
                section_id: String::from("sec-outro"),
                label_zh: String::from("尾奏"),
                start_bar: 17,
                bar_count: 4,
                bpm: 96.0,
                time_sig_num: 6,
                time_sig_den: 8,
                subdivision: ClickSubdivisionKind::Triplet,
                accent_pattern: vec![
                    BeatAccentLevel::Downbeat,
                    BeatAccentLevel::Normal,
                    BeatAccentLevel::Normal,
                    BeatAccentLevel::Primary,
                    BeatAccentLevel::Normal,
                    BeatAccentLevel::Ghost,
                ],
                drop_click_bars: BTreeSet::new(),
                count_in_bars: 0,
            },
        ];

        let cue_markers = vec![
            CueVoiceMarker {
                cue_id: String::from("cue-1"),
                bar: 1,
                beat: 0.0,
                pre_roll_beats: 4.0,
                kind: CueVoiceMarkerKind::CountInOneTwoThreeFour,
                text_zh: String::from("预备一二三四"),
                duck_backing_db: -6.0,
            },
            CueVoiceMarker {
                cue_id: String::from("cue-2"),
                bar: 9,
                beat: 0.0,
                pre_roll_beats: 2.0,
                kind: CueVoiceMarkerKind::SectionIntro,
                text_zh: String::from("进副歌全体上"),
                duck_backing_db: -4.5,
            },
            CueVoiceMarker {
                cue_id: String::from("cue-3"),
                bar: 11,
                beat: 0.0,
                pre_roll_beats: 1.5,
                kind: CueVoiceMarkerKind::BreakdownQuiet,
                text_zh: String::from("静音两小节"),
                duck_backing_db: -8.0,
            },
            CueVoiceMarker {
                cue_id: String::from("cue-4"),
                bar: 17,
                beat: 0.0,
                pre_roll_beats: 2.0,
                kind: CueVoiceMarkerKind::EndingHold,
                text_zh: String::from("降速进尾奏"),
                duck_backing_db: -6.0,
            },
        ];

        Self {
            song_title_zh: String::from("现场演播节拍编排"),
            sections,
            cue_markers,
            playhead_bar: 9.5,
            visible_start_bar: 1.0,
            visible_bar_span: 20.0,
            is_playing: true,
            selected_section_id: Some(String::from("sec-chorus")),
            selected_cue_id: Some(String::from("cue-2")),
            count_in: CountInIndicatorState {
                active: true,
                total_bars: 2,
                current_bar: 1,
                current_beat: 3,
                beats_per_bar: 4,
            },
        }
    }
}

impl ClickCueTimelineViewState {
    #[must_use]
    pub fn sanitized_visible_range(&self) -> (f32, f32) {
        let start = if self.visible_start_bar.is_finite() {
            self.visible_start_bar.max(1.0)
        } else {
            1.0
        };
        let span = if self.visible_bar_span.is_finite() {
            self.visible_bar_span.clamp(1.0, 256.0)
        } else {
            16.0
        };
        (start, start + span)
    }

    #[must_use]
    pub fn safe_playhead_bar(&self) -> f32 {
        if self.playhead_bar.is_finite() {
            self.playhead_bar.max(1.0)
        } else {
            1.0
        }
    }

    #[must_use]
    pub fn section_at_bar(&self, bar: f32) -> Option<&ClickTimelineSection> {
        let bar_floor = if bar.is_finite() && bar >= 1.0 {
            bar.floor() as u32
        } else {
            1
        };
        self.sections
            .iter()
            .find(|sec| bar_floor >= sec.start_bar && bar_floor < sec.end_bar_exclusive())
    }

    #[must_use]
    pub fn is_drop_bar_at(&self, bar: u32) -> bool {
        self.sections.iter().any(|sec| {
            bar >= sec.start_bar
                && bar < sec.end_bar_exclusive()
                && sec.drop_click_bars.contains(&bar)
        })
    }
}
