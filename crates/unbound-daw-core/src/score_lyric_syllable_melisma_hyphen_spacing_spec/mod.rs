use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_SYLLABLE_GAP_SP: f64 = 0.25;
const DEFAULT_VERSE_BASELINE_STEP_SP: f64 = 2.10;
const DEFAULT_BELOW_LOWEST_CLEARANCE_SP: f64 = 1.40;
const DEFAULT_HYPHEN_WIDTH_SP: f64 = 0.45;
const DEFAULT_MIN_HYPHEN_SIDE_GAP_SP: f64 = 0.25;
const DEFAULT_MAX_HYPHEN_REPEAT_PITCH_SP: f64 = 5.50;
const DEFAULT_MELISMA_THICKNESS_SP: f64 = 0.14;
const DEFAULT_MELISMA_MIN_LENGTH_SP: f64 = 0.65;
const DEFAULT_MELISMA_LEFT_GAP_SP: f64 = 0.18;
const DEFAULT_MELISMA_RIGHT_GAP_SP: f64 = 0.18;
const DEFAULT_PUNCTUATION_OPTICAL_SHIFT_RATIO: f64 = 0.30;
const DEFAULT_MM_PER_SP: f64 = 1.75;
const DEFAULT_SYSTEM_BREAK_LEAD_IN_SP: f64 = 0.50;
const DEFAULT_SYSTEM_BREAK_TAIL_PAD_SP: f64 = 0.60;
const DEFAULT_NOTEHEAD_WIDTH_SP: f64 = 1.18;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricSpacingError {
    InvalidConfig(String),
    EmptyText {
        verse_index: usize,
        event_id: u64,
    },
    MissingAnchor {
        verse_index: usize,
        event_id: u64,
    },
    DuplicateEventInVerse {
        verse_index: usize,
        event_id: u64,
    },
    InvalidWidth {
        verse_index: usize,
        event_id: u64,
        detail: String,
    },
    NonMonotonicX {
        verse_index: usize,
        previous_event_id: u64,
        current_event_id: u64,
    },
    MelismaRangeInvalid {
        verse_index: usize,
        event_id: u64,
        target_event_id: u64,
    },
    InvalidSystemBreak {
        verse_index: usize,
        event_id: u64,
        system_index: usize,
    },
}

impl fmt::Display for LyricSpacingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "歌词排版参数无效：{msg}"),
            Self::EmptyText {
                verse_index,
                event_id,
            } => write!(f, "第 {verse_index} 段歌词事件 {event_id} 文本为空"),
            Self::MissingAnchor {
                verse_index,
                event_id,
            } => write!(f, "第 {verse_index} 段歌词事件 {event_id} 缺少对应音符锚点"),
            Self::DuplicateEventInVerse {
                verse_index,
                event_id,
            } => write!(f, "第 {verse_index} 段歌词存在重复事件 {event_id}"),
            Self::InvalidWidth {
                verse_index,
                event_id,
                detail,
            } => write!(
                f,
                "第 {verse_index} 段歌词事件 {event_id} 宽度非法：{detail}"
            ),
            Self::NonMonotonicX {
                verse_index,
                previous_event_id,
                current_event_id,
            } => write!(
                f,
                "第 {verse_index} 段歌词水平坐标非单调：事件 {previous_event_id} 与事件 {current_event_id}"
            ),
            Self::MelismaRangeInvalid {
                verse_index,
                event_id,
                target_event_id,
            } => write!(
                f,
                "第 {verse_index} 段歌词延音线区间无效：起点 {event_id}，终点 {target_event_id}"
            ),
            Self::InvalidSystemBreak {
                verse_index,
                event_id,
                system_index,
            } => write!(
                f,
                "第 {verse_index} 段歌词事件 {event_id} 所在谱行 {system_index} 边界无效"
            ),
        }
    }
}

impl Error for LyricSpacingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyllablePart {
    Single,
    Begin,
    Middle,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyllableAlignment {
    LeftEdge,
    Center,
    OpticalCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricScriptKind {
    Latin,
    Cjk,
    Mixed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricSpacingConfig {
    pub min_syllable_gap_sp: f64,
    pub verse_baseline_step_sp: f64,
    pub below_lowest_clearance_sp: f64,
    pub hyphen_width_sp: f64,
    pub min_hyphen_side_gap_sp: f64,
    pub max_hyphen_repeat_pitch_sp: f64,
    pub melisma_thickness_sp: f64,
    pub melisma_min_length_sp: f64,
    pub melisma_left_gap_sp: f64,
    pub melisma_right_gap_sp: f64,
    pub punctuation_optical_shift_ratio: f64,
    pub mm_per_sp: f64,
    pub system_break_lead_in_sp: f64,
    pub system_break_tail_pad_sp: f64,
    pub default_notehead_width_sp: f64,
}

impl Default for LyricSpacingConfig {
    fn default() -> Self {
        Self {
            min_syllable_gap_sp: DEFAULT_MIN_SYLLABLE_GAP_SP,
            verse_baseline_step_sp: DEFAULT_VERSE_BASELINE_STEP_SP,
            below_lowest_clearance_sp: DEFAULT_BELOW_LOWEST_CLEARANCE_SP,
            hyphen_width_sp: DEFAULT_HYPHEN_WIDTH_SP,
            min_hyphen_side_gap_sp: DEFAULT_MIN_HYPHEN_SIDE_GAP_SP,
            max_hyphen_repeat_pitch_sp: DEFAULT_MAX_HYPHEN_REPEAT_PITCH_SP,
            melisma_thickness_sp: DEFAULT_MELISMA_THICKNESS_SP,
            melisma_min_length_sp: DEFAULT_MELISMA_MIN_LENGTH_SP,
            melisma_left_gap_sp: DEFAULT_MELISMA_LEFT_GAP_SP,
            melisma_right_gap_sp: DEFAULT_MELISMA_RIGHT_GAP_SP,
            punctuation_optical_shift_ratio: DEFAULT_PUNCTUATION_OPTICAL_SHIFT_RATIO,
            mm_per_sp: DEFAULT_MM_PER_SP,
            system_break_lead_in_sp: DEFAULT_SYSTEM_BREAK_LEAD_IN_SP,
            system_break_tail_pad_sp: DEFAULT_SYSTEM_BREAK_TAIL_PAD_SP,
            default_notehead_width_sp: DEFAULT_NOTEHEAD_WIDTH_SP,
        }
    }
}

impl LyricSpacingConfig {
    pub fn validate(&self) -> Result<(), LyricSpacingError> {
        let positive_checks = [
            ("最小音节间距", self.min_syllable_gap_sp, 0.25),
            ("多段基线步进", self.verse_baseline_step_sp, 1.0),
            ("最低内容净空", self.below_lowest_clearance_sp, 1.4),
            ("连字符宽度", self.hyphen_width_sp, 0.1),
            ("连字符两侧净空", self.min_hyphen_side_gap_sp, 0.1),
            ("连字符最大重复间距", self.max_hyphen_repeat_pitch_sp, 1.0),
            ("延音线线宽", self.melisma_thickness_sp, 0.05),
            ("延音线最小长度", self.melisma_min_length_sp, 0.1),
            ("谱线毫米换算比例", self.mm_per_sp, 0.8),
            ("默认符头宽度", self.default_notehead_width_sp, 0.5),
        ];
        for (label, value, floor_val) in positive_checks {
            if !value.is_finite() || value < floor_val {
                return Err(LyricSpacingError::InvalidConfig(format!(
                    "{label}必须为有限数值且不小于 {floor_val:.2}"
                )));
            }
        }
        let non_negative_checks = [
            ("延音线左净空", self.melisma_left_gap_sp),
            ("延音线右净空", self.melisma_right_gap_sp),
            ("跨行前导偏移", self.system_break_lead_in_sp),
            ("跨行尾部延伸", self.system_break_tail_pad_sp),
        ];
        for (label, value) in non_negative_checks {
            if !value.is_finite() || value < 0.0 {
                return Err(LyricSpacingError::InvalidConfig(format!(
                    "{label}必须为有限非负数值"
                )));
            }
        }
        if !self.punctuation_optical_shift_ratio.is_finite()
            || !(0.0..=1.0).contains(&self.punctuation_optical_shift_ratio)
        {
            return Err(LyricSpacingError::InvalidConfig(
                "标点视觉居中权重必须位于 0.0 至 1.0 之间".to_string(),
            ));
        }
        if self.mm_per_sp > 3.5 {
            return Err(LyricSpacingError::InvalidConfig(
                "谱线毫米换算比例不得大于 3.50".to_string(),
            ));
        }
        Ok(())
    }

    pub fn sp_to_mm(&self, sp_value: f64) -> f64 {
        sp_value * self.mm_per_sp
    }

    pub fn min_hyphenated_gap_sp(&self) -> f64 {
        self.hyphen_width_sp + 2.0 * self.min_hyphen_side_gap_sp
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricNoteAnchor {
    pub event_id: u64,
    pub column_index: usize,
    pub system_index: usize,
    pub note_x_sp: f64,
    pub notehead_right_sp: f64,
    pub lowest_content_y_sp: f64,
    pub is_tied_continuation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricSyllableInput {
    pub verse_index: usize,
    pub event_id: u64,
    pub text: String,
    pub part: SyllablePart,
    pub explicit_alignment: Option<SyllableAlignment>,
    pub glyph_width_sp: f64,
    pub leading_punct_width_sp: f64,
    pub trailing_punct_width_sp: f64,
    pub melisma_end_event_id: Option<u64>,
    pub has_elision: bool,
    pub script_override: Option<LyricScriptKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedSyllable {
    pub verse_index: usize,
    pub event_id: u64,
    pub system_index: usize,
    pub column_index: usize,
    pub text: String,
    pub part: SyllablePart,
    pub script: LyricScriptKind,
    pub alignment: SyllableAlignment,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub anchor_x_sp: f64,
    pub baseline_y_sp: f64,
    pub glyph_width_sp: f64,
    pub optical_offset_sp: f64,
    pub pushed_right_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HyphenSegment {
    pub verse_index: usize,
    pub from_event_id: u64,
    pub to_event_id: u64,
    pub system_index: usize,
    pub center_x_sp: f64,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub baseline_y_sp: f64,
    pub width_sp: f64,
    pub is_continuation_break: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MelismaSegment {
    pub verse_index: usize,
    pub start_event_id: u64,
    pub end_event_id: u64,
    pub system_index: usize,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub thickness_sp: f64,
    pub is_system_break_start: bool,
    pub is_system_break_end: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnClearanceExpansion {
    pub column_index: usize,
    pub system_index: usize,
    pub left_expansion_sp: f64,
    pub right_expansion_sp: f64,
    pub required_min_width_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerseBaselinePlan {
    pub verse_index: usize,
    pub system_index: usize,
    pub baseline_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricCollisionReport {
    pub min_observed_gap_sp: Option<f64>,
    pub overlap_count: usize,
    pub hyphen_count: usize,
    pub melisma_count: usize,
    pub expanded_column_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutPlan {
    pub syllables: Vec<PlacedSyllable>,
    pub hyphens: Vec<HyphenSegment>,
    pub melismas: Vec<MelismaSegment>,
    pub verse_baselines: Vec<VerseBaselinePlan>,
    pub column_expansions: BTreeMap<usize, ColumnClearanceExpansion>,
    pub collision_report: LyricCollisionReport,
}

impl LyricLayoutPlan {
    pub fn syllables_in_verse(&self, verse_index: usize) -> Vec<&PlacedSyllable> {
        self.syllables
            .iter()
            .filter(|s| s.verse_index == verse_index)
            .collect()
    }

    pub fn hyphens_in_system(&self, system_index: usize) -> Vec<&HyphenSegment> {
        self.hyphens
            .iter()
            .filter(|h| h.system_index == system_index)
            .collect()
    }

    pub fn melismas_in_system(&self, system_index: usize) -> Vec<&MelismaSegment> {
        self.melismas
            .iter()
            .filter(|m| m.system_index == system_index)
            .collect()
    }

    pub fn baseline_for(&self, verse_index: usize, system_index: usize) -> Option<f64> {
        self.verse_baselines
            .iter()
            .find(|b| b.verse_index == verse_index && b.system_index == system_index)
            .map(|b| b.baseline_y_sp)
    }

    pub fn system_span_sp(&self, system_index: usize) -> f64 {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        for s in &self.syllables {
            if s.system_index == system_index {
                min_x = min_x.min(s.left_x_sp);
                max_x = max_x.max(s.right_x_sp);
            }
        }
        for m in &self.melismas {
            if m.system_index == system_index {
                min_x = min_x.min(m.start_x_sp);
                max_x = max_x.max(m.end_x_sp);
            }
        }
        if min_x.is_finite() && max_x.is_finite() && max_x >= min_x {
            max_x - min_x
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct LyricSpacingEngine {
    config: LyricSpacingConfig,
}

impl LyricSpacingEngine {
    pub fn new(config: LyricSpacingConfig) -> Result<Self, LyricSpacingError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: LyricSpacingConfig::default(),
        }
    }

    pub fn config(&self) -> &LyricSpacingConfig {
        &self.config
    }

    pub fn detect_script(text: &str) -> LyricScriptKind {
        let mut has_cjk = false;
        let mut has_latin = false;
        for ch in text.chars() {
            if is_cjk_char(ch) {
                has_cjk = true;
            } else if ch.is_ascii_alphabetic() || ch.is_alphabetic() {
                has_latin = true;
            }
        }
        match (has_cjk, has_latin) {
            (true, true) => LyricScriptKind::Mixed,
            (true, false) => LyricScriptKind::Cjk,
            _ => LyricScriptKind::Latin,
        }
    }

    pub fn plan_layout(
        &self,
        anchors: &[LyricNoteAnchor],
        inputs: &[LyricSyllableInput],
        system_bounds: &BTreeMap<usize, (f64, f64)>,
    ) -> Result<LyricLayoutPlan, LyricSpacingError> {
        self.config.validate()?;

        let mut anchor_map: BTreeMap<u64, &LyricNoteAnchor> = BTreeMap::new();
        let mut system_lowest_y: BTreeMap<usize, f64> = BTreeMap::new();
        for anchor in anchors {
            anchor_map.insert(anchor.event_id, anchor);
            let entry = system_lowest_y
                .entry(anchor.system_index)
                .or_insert(anchor.lowest_content_y_sp);
            if anchor.lowest_content_y_sp > *entry {
                *entry = anchor.lowest_content_y_sp;
            }
        }

        let mut seen_verse_events: BTreeSet<(usize, u64)> = BTreeSet::new();
        let mut verses: BTreeMap<usize, Vec<(&LyricSyllableInput, &LyricNoteAnchor)>> =
            BTreeMap::new();

        for input in inputs {
            if input.text.trim().is_empty() {
                return Err(LyricSpacingError::EmptyText {
                    verse_index: input.verse_index,
                    event_id: input.event_id,
                });
            }
            if !input.glyph_width_sp.is_finite() || input.glyph_width_sp <= 0.0 {
                return Err(LyricSpacingError::InvalidWidth {
                    verse_index: input.verse_index,
                    event_id: input.event_id,
                    detail: "字形宽度必须为有限正数".to_string(),
                });
            }
            if !input.leading_punct_width_sp.is_finite() || input.leading_punct_width_sp < 0.0 {
                return Err(LyricSpacingError::InvalidWidth {
                    verse_index: input.verse_index,
                    event_id: input.event_id,
                    detail: "前导标点宽度必须为有限非负数".to_string(),
                });
            }
            if !input.trailing_punct_width_sp.is_finite() || input.trailing_punct_width_sp < 0.0 {
                return Err(LyricSpacingError::InvalidWidth {
                    verse_index: input.verse_index,
                    event_id: input.event_id,
                    detail: "尾随标点宽度必须为有限非负数".to_string(),
                });
            }
            if !seen_verse_events.insert((input.verse_index, input.event_id)) {
                return Err(LyricSpacingError::DuplicateEventInVerse {
                    verse_index: input.verse_index,
                    event_id: input.event_id,
                });
            }
            let Some(anchor) = anchor_map.get(&input.event_id).copied() else {
                return Err(LyricSpacingError::MissingAnchor {
                    verse_index: input.verse_index,
                    event_id: input.event_id,
                });
            };
            if let Some(target_id) = input.melisma_end_event_id {
                let Some(target_anchor) = anchor_map.get(&target_id).copied() else {
                    return Err(LyricSpacingError::MelismaRangeInvalid {
                        verse_index: input.verse_index,
                        event_id: input.event_id,
                        target_event_id: target_id,
                    });
                };
                let target_before = target_anchor.system_index < anchor.system_index
                    || (target_anchor.system_index == anchor.system_index
                        && target_anchor.note_x_sp < anchor.note_x_sp);
                if target_before {
                    return Err(LyricSpacingError::MelismaRangeInvalid {
                        verse_index: input.verse_index,
                        event_id: input.event_id,
                        target_event_id: target_id,
                    });
                }
            }
            verses
                .entry(input.verse_index)
                .or_default()
                .push((input, anchor));
        }

        let mut verse_baselines: Vec<VerseBaselinePlan> = Vec::new();
        let mut baseline_lookup: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        let mut active_systems: BTreeSet<usize> = BTreeSet::new();
        for entries in verses.values() {
            for (_, anchor) in entries {
                active_systems.insert(anchor.system_index);
            }
        }
        for (&verse_index, _) in &verses {
            for &system_index in &active_systems {
                let lowest_y = system_lowest_y.get(&system_index).copied().unwrap_or(0.0);
                let baseline_y_sp = lowest_y
                    + self.config.below_lowest_clearance_sp
                    + (verse_index as f64) * self.config.verse_baseline_step_sp;
                baseline_lookup.insert((verse_index, system_index), baseline_y_sp);
                verse_baselines.push(VerseBaselinePlan {
                    verse_index,
                    system_index,
                    baseline_y_sp,
                });
            }
        }

        let mut syllables: Vec<PlacedSyllable> = Vec::new();
        let mut hyphens: Vec<HyphenSegment> = Vec::new();
        let mut melismas: Vec<MelismaSegment> = Vec::new();
        let mut column_expansions: BTreeMap<usize, ColumnClearanceExpansion> = BTreeMap::new();

        for (verse_index, mut entries) in verses {
            entries.sort_by(|a, b| {
                a.1.system_index
                    .cmp(&b.1.system_index)
                    .then_with(|| a.1.column_index.cmp(&b.1.column_index))
                    .then_with(|| a.1.note_x_sp.total_cmp(&b.1.note_x_sp))
            });

            let mut verse_placed: Vec<PlacedSyllable> = Vec::with_capacity(entries.len());
            for (input, anchor) in &entries {
                let script = input
                    .script_override
                    .unwrap_or_else(|| Self::detect_script(&input.text));
                let alignment = input.explicit_alignment.unwrap_or_else(|| {
                    if input.melisma_end_event_id.is_some() {
                        SyllableAlignment::LeftEdge
                    } else if script == LyricScriptKind::Cjk {
                        SyllableAlignment::Center
                    } else if input.leading_punct_width_sp > 0.0
                        || input.trailing_punct_width_sp > 0.0
                    {
                        SyllableAlignment::OpticalCenter
                    } else {
                        SyllableAlignment::Center
                    }
                });

                let optical_offset_sp = match alignment {
                    SyllableAlignment::LeftEdge | SyllableAlignment::Center => 0.0,
                    SyllableAlignment::OpticalCenter => {
                        (input.trailing_punct_width_sp - input.leading_punct_width_sp)
                            * self.config.punctuation_optical_shift_ratio
                    }
                };

                let base_left = match alignment {
                    SyllableAlignment::LeftEdge => {
                        anchor.note_x_sp - 0.5 * self.config.default_notehead_width_sp
                    }
                    SyllableAlignment::Center => anchor.note_x_sp - 0.5 * input.glyph_width_sp,
                    SyllableAlignment::OpticalCenter => {
                        anchor.note_x_sp - 0.5 * input.glyph_width_sp + optical_offset_sp
                    }
                };
                let baseline_y_sp = baseline_lookup
                    .get(&(verse_index, anchor.system_index))
                    .copied()
                    .unwrap_or(anchor.lowest_content_y_sp + self.config.below_lowest_clearance_sp);

                verse_placed.push(PlacedSyllable {
                    verse_index,
                    event_id: input.event_id,
                    system_index: anchor.system_index,
                    column_index: anchor.column_index,
                    text: input.text.clone(),
                    part: input.part,
                    script,
                    alignment,
                    left_x_sp: base_left,
                    right_x_sp: base_left + input.glyph_width_sp,
                    anchor_x_sp: anchor.note_x_sp,
                    baseline_y_sp,
                    glyph_width_sp: input.glyph_width_sp,
                    optical_offset_sp,
                    pushed_right_sp: 0.0,
                });
            }

            for idx in 1..verse_placed.len() {
                if verse_placed[idx].system_index != verse_placed[idx - 1].system_index {
                    continue;
                }
                if verse_placed[idx].anchor_x_sp < verse_placed[idx - 1].anchor_x_sp {
                    return Err(LyricSpacingError::NonMonotonicX {
                        verse_index,
                        previous_event_id: verse_placed[idx - 1].event_id,
                        current_event_id: verse_placed[idx].event_id,
                    });
                }
                let needs_hyphen = matches!(
                    verse_placed[idx - 1].part,
                    SyllablePart::Begin | SyllablePart::Middle
                );
                let required_gap = if needs_hyphen {
                    self.config
                        .min_syllable_gap_sp
                        .max(self.config.min_hyphenated_gap_sp())
                } else {
                    self.config.min_syllable_gap_sp
                };
                let current_gap = verse_placed[idx].left_x_sp - verse_placed[idx - 1].right_x_sp;
                if current_gap < required_gap {
                    let shift = required_gap - current_gap;
                    verse_placed[idx].left_x_sp += shift;
                    verse_placed[idx].right_x_sp += shift;
                    verse_placed[idx].pushed_right_sp += shift;

                    let prev_col = verse_placed[idx - 1].column_index;
                    let prev_sys = verse_placed[idx - 1].system_index;
                    let right_need = 0.5 * shift + 0.5 * required_gap;
                    let entry =
                        column_expansions
                            .entry(prev_col)
                            .or_insert(ColumnClearanceExpansion {
                                column_index: prev_col,
                                system_index: prev_sys,
                                left_expansion_sp: 0.0,
                                right_expansion_sp: 0.0,
                                required_min_width_sp: 0.0,
                            });
                    if right_need > entry.right_expansion_sp {
                        entry.right_expansion_sp = right_need;
                    }
                    entry.required_min_width_sp =
                        entry.left_expansion_sp + entry.right_expansion_sp;

                    let cur_col = verse_placed[idx].column_index;
                    let cur_sys = verse_placed[idx].system_index;
                    let left_need = 0.5 * shift;
                    let cur_entry =
                        column_expansions
                            .entry(cur_col)
                            .or_insert(ColumnClearanceExpansion {
                                column_index: cur_col,
                                system_index: cur_sys,
                                left_expansion_sp: 0.0,
                                right_expansion_sp: 0.0,
                                required_min_width_sp: 0.0,
                            });
                    if left_need > cur_entry.left_expansion_sp {
                        cur_entry.left_expansion_sp = left_need;
                    }
                    cur_entry.required_min_width_sp =
                        cur_entry.left_expansion_sp + cur_entry.right_expansion_sp;
                }
            }

            for idx in 0..entries.len() {
                let (input, anchor) = entries[idx];
                let placed = &verse_placed[idx];

                let needs_hyphen = matches!(input.part, SyllablePart::Begin | SyllablePart::Middle);
                if needs_hyphen && idx + 1 < verse_placed.len() {
                    let next_placed = &verse_placed[idx + 1];
                    if next_placed.system_index == placed.system_index {
                        let gap_start = placed.right_x_sp;
                        let gap_end = next_placed.left_x_sp;
                        let gap = gap_end - gap_start;
                        let count = if gap > self.config.max_hyphen_repeat_pitch_sp {
                            (gap / self.config.max_hyphen_repeat_pitch_sp).ceil() as usize
                        } else {
                            1
                        };
                        let step = gap / ((count + 1) as f64);
                        for k in 1..=count {
                            let center = gap_start + step * (k as f64);
                            hyphens.push(HyphenSegment {
                                verse_index,
                                from_event_id: placed.event_id,
                                to_event_id: next_placed.event_id,
                                system_index: placed.system_index,
                                center_x_sp: center,
                                left_x_sp: center - 0.5 * self.config.hyphen_width_sp,
                                right_x_sp: center + 0.5 * self.config.hyphen_width_sp,
                                baseline_y_sp: placed.baseline_y_sp,
                                width_sp: self.config.hyphen_width_sp,
                                is_continuation_break: false,
                            });
                        }
                    } else {
                        let Some(&(sys_start, sys_end)) = system_bounds.get(&placed.system_index)
                        else {
                            return Err(LyricSpacingError::InvalidSystemBreak {
                                verse_index,
                                event_id: placed.event_id,
                                system_index: placed.system_index,
                            });
                        };
                        if sys_end <= sys_start {
                            return Err(LyricSpacingError::InvalidSystemBreak {
                                verse_index,
                                event_id: placed.event_id,
                                system_index: placed.system_index,
                            });
                        }
                        let center = (placed.right_x_sp
                            + self.config.min_hyphen_side_gap_sp
                            + 0.5 * self.config.hyphen_width_sp)
                            .min(sys_end - 0.5 * self.config.hyphen_width_sp);
                        hyphens.push(HyphenSegment {
                            verse_index,
                            from_event_id: placed.event_id,
                            to_event_id: next_placed.event_id,
                            system_index: placed.system_index,
                            center_x_sp: center,
                            left_x_sp: center - 0.5 * self.config.hyphen_width_sp,
                            right_x_sp: center + 0.5 * self.config.hyphen_width_sp,
                            baseline_y_sp: placed.baseline_y_sp,
                            width_sp: self.config.hyphen_width_sp,
                            is_continuation_break: true,
                        });
                    }
                }

                if let Some(target_id) = input.melisma_end_event_id
                    && let Some(target_anchor) = anchor_map.get(&target_id).copied()
                {
                    let start_x = placed.right_x_sp + self.config.melisma_left_gap_sp;
                    let end_x_target =
                        target_anchor.notehead_right_sp + self.config.melisma_right_gap_sp;
                    if target_anchor.system_index == anchor.system_index {
                        let final_end =
                            end_x_target.max(start_x + self.config.melisma_min_length_sp);
                        melismas.push(MelismaSegment {
                            verse_index,
                            start_event_id: input.event_id,
                            end_event_id: target_id,
                            system_index: anchor.system_index,
                            start_x_sp: start_x,
                            end_x_sp: final_end,
                            baseline_y_sp: placed.baseline_y_sp,
                            thickness_sp: self.config.melisma_thickness_sp,
                            is_system_break_start: false,
                            is_system_break_end: false,
                        });
                    } else {
                        for sys in anchor.system_index..=target_anchor.system_index {
                            let Some(&(sys_start, sys_end)) = system_bounds.get(&sys) else {
                                return Err(LyricSpacingError::InvalidSystemBreak {
                                    verse_index,
                                    event_id: input.event_id,
                                    system_index: sys,
                                });
                            };
                            if sys_end <= sys_start {
                                return Err(LyricSpacingError::InvalidSystemBreak {
                                    verse_index,
                                    event_id: input.event_id,
                                    system_index: sys,
                                });
                            }
                            let sys_baseline = baseline_lookup
                                .get(&(verse_index, sys))
                                .copied()
                                .unwrap_or(placed.baseline_y_sp);
                            let (seg_start, seg_end, is_break_start, is_break_end) =
                                if sys == anchor.system_index {
                                    (
                                        start_x,
                                        (sys_end + self.config.system_break_tail_pad_sp)
                                            .max(start_x + self.config.melisma_min_length_sp),
                                        true,
                                        false,
                                    )
                                } else if sys == target_anchor.system_index {
                                    let lead = sys_start - self.config.system_break_lead_in_sp;
                                    (
                                        lead,
                                        end_x_target.max(lead + self.config.melisma_min_length_sp),
                                        false,
                                        true,
                                    )
                                } else {
                                    (
                                        sys_start - self.config.system_break_lead_in_sp,
                                        sys_end + self.config.system_break_tail_pad_sp,
                                        true,
                                        true,
                                    )
                                };
                            melismas.push(MelismaSegment {
                                verse_index,
                                start_event_id: input.event_id,
                                end_event_id: target_id,
                                system_index: sys,
                                start_x_sp: seg_start,
                                end_x_sp: seg_end,
                                baseline_y_sp: sys_baseline,
                                thickness_sp: self.config.melisma_thickness_sp,
                                is_system_break_start: is_break_start,
                                is_system_break_end: is_break_end,
                            });
                        }
                    }
                }
            }

            syllables.extend(verse_placed);
        }

        let collision_report =
            audit_collisions(&syllables, &hyphens, &melismas, &column_expansions);

        Ok(LyricLayoutPlan {
            syllables,
            hyphens,
            melismas,
            verse_baselines,
            column_expansions,
            collision_report,
        })
    }
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3040..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

fn audit_collisions(
    syllables: &[PlacedSyllable],
    hyphens: &[HyphenSegment],
    melismas: &[MelismaSegment],
    column_expansions: &BTreeMap<usize, ColumnClearanceExpansion>,
) -> LyricCollisionReport {
    let mut grouped: BTreeMap<(usize, usize), Vec<&PlacedSyllable>> = BTreeMap::new();
    for s in syllables {
        grouped
            .entry((s.verse_index, s.system_index))
            .or_default()
            .push(s);
    }

    let mut min_gap: Option<f64> = None;
    let mut overlap_count = 0usize;

    for mut row in grouped.into_values() {
        row.sort_by(|a, b| a.left_x_sp.total_cmp(&b.left_x_sp));
        for pair in row.windows(2) {
            let gap = pair[1].left_x_sp - pair[0].right_x_sp;
            if gap < 0.0 {
                overlap_count += 1;
            }
            min_gap = Some(match min_gap {
                Some(prev) => prev.min(gap),
                None => gap,
            });
        }
    }

    LyricCollisionReport {
        min_observed_gap_sp: min_gap,
        overlap_count,
        hyphen_count: hyphens.len(),
        melisma_count: melismas.len(),
        expanded_column_count: column_expansions.len(),
    }
}

#[cfg(test)]
mod tests;
