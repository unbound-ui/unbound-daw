use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const EPSILON_SP: f64 = 1e-6;
const ELISION_WIDTH_SP: f64 = 0.32;

#[derive(Debug, Clone, PartialEq)]
pub struct LyricEngravingSpecConfig {
    pub staff_clearance_sp: f64,
    pub verse_row_spacing_sp: f64,
    pub lyric_height_sp: f64,
    pub min_syllable_gap_sp: f64,
    pub hyphen_glyph_width_sp: f64,
    pub min_hyphen_side_gap_sp: f64,
    pub max_hyphen_span_sp: f64,
    pub repeated_hyphen_spacing_sp: f64,
    pub extender_start_gap_sp: f64,
    pub extender_min_length_sp: f64,
    pub extender_thickness_sp: f64,
    pub extender_end_margin_sp: f64,
    pub latin_char_width_sp: f64,
    pub cjk_char_width_sp: f64,
    pub min_syllable_width_sp: f64,
    pub max_anchor_shift_sp: f64,
    pub system_right_hyphen_overhang_sp: f64,
    pub system_left_extender_inset_sp: f64,
}

impl Default for LyricEngravingSpecConfig {
    fn default() -> Self {
        Self {
            staff_clearance_sp: 1.4,
            verse_row_spacing_sp: 2.1,
            lyric_height_sp: 1.35,
            min_syllable_gap_sp: 0.25,
            hyphen_glyph_width_sp: 0.45,
            min_hyphen_side_gap_sp: 0.20,
            max_hyphen_span_sp: 5.5,
            repeated_hyphen_spacing_sp: 3.5,
            extender_start_gap_sp: 0.15,
            extender_min_length_sp: 0.80,
            extender_thickness_sp: 0.12,
            extender_end_margin_sp: 0.25,
            latin_char_width_sp: 0.62,
            cjk_char_width_sp: 1.15,
            min_syllable_width_sp: 0.80,
            max_anchor_shift_sp: 1.80,
            system_right_hyphen_overhang_sp: 0.35,
            system_left_extender_inset_sp: 0.40,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyllableKind {
    Single,
    Begin,
    Middle,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyllableAlignmentPolicy {
    CenterOnNotehead,
    LeftAlignOnMelisma,
    OpticalVowelCenter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricSyllableInput {
    pub syllable_id: u64,
    pub verse_index: u16,
    pub system_index: u32,
    pub bar_index: u32,
    pub onset_tick: u64,
    pub anchor_x_sp: f64,
    pub notehead_width_sp: f64,
    pub text: String,
    pub kind: SyllableKind,
    pub alignment: SyllableAlignmentPolicy,
    pub melisma_end_system_index: Option<u32>,
    pub melisma_end_x_sp: Option<f64>,
    pub elision_count: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemGeometryBounds {
    pub system_index: u32,
    pub content_left_x_sp: f64,
    pub content_right_x_sp: f64,
    pub lowest_staff_element_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutRequest {
    pub config: LyricEngravingSpecConfig,
    pub systems: Vec<SystemGeometryBounds>,
    pub syllables: Vec<LyricSyllableInput>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LyricBoundingBoxSp {
    pub left_x_sp: f64,
    pub top_y_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
}

impl LyricBoundingBoxSp {
    pub fn right_x_sp(self) -> f64 {
        self.left_x_sp + self.width_sp
    }

    pub fn bottom_y_sp(self) -> f64 {
        self.top_y_sp + self.height_sp
    }

    pub fn horizontal_gap_to(self, next: Self) -> f64 {
        next.left_x_sp - self.right_x_sp()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedSyllableSpec {
    pub syllable_id: u64,
    pub verse_index: u16,
    pub system_index: u32,
    pub bar_index: u32,
    pub onset_tick: u64,
    pub text: String,
    pub kind: SyllableKind,
    pub anchor_x_sp: f64,
    pub baseline_y_sp: f64,
    pub box_sp: LyricBoundingBoxSp,
    pub horizontal_shift_sp: f64,
    pub requested_column_expansion_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedHyphenSpec {
    pub from_syllable_id: u64,
    pub to_syllable_id: u64,
    pub verse_index: u16,
    pub system_index: u32,
    pub center_x_sp: f64,
    pub baseline_y_sp: f64,
    pub width_sp: f64,
    pub is_system_break_trailing: bool,
    pub is_system_break_leading: bool,
    pub repeat_index: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedMelismaExtenderSpec {
    pub syllable_id: u64,
    pub verse_index: u16,
    pub system_index: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub thickness_sp: f64,
    pub is_continuation_segment: bool,
    pub is_truncated_for_collision: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LyricDiagnosticKind {
    ColumnExpansionRequested,
    HyphenSplitAcrossSystem,
    MelismaSplitAcrossSystem,
    MelismaSuppressedTooShort,
    MelismaTruncatedBeforeNextSyllable,
    HyphenCollisionResolved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricDiagnostic {
    pub kind: LyricDiagnosticKind,
    pub syllable_id: u64,
    pub verse_index: u16,
    pub system_index: u32,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutAuditSummary {
    pub total_syllables: usize,
    pub total_hyphens: usize,
    pub total_extenders: usize,
    pub verse_count: usize,
    pub system_count: usize,
    pub max_horizontal_shift_sp: f64,
    pub total_requested_expansion_sp: f64,
    pub overlap_violation_count: usize,
    pub min_observed_syllable_gap_sp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutPlan {
    pub placed_syllables: Vec<PlacedSyllableSpec>,
    pub placed_hyphens: Vec<PlacedHyphenSpec>,
    pub placed_extenders: Vec<PlacedMelismaExtenderSpec>,
    pub verse_baselines_by_system: BTreeMap<(u32, u16), f64>,
    pub column_expansion_by_syllable: BTreeMap<u64, f64>,
    pub diagnostics: Vec<LyricDiagnostic>,
    pub audit: LyricLayoutAuditSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricSpecError {
    InvalidConfig {
        reason_zh: String,
    },
    EmptySystems,
    DuplicateSystemIndex {
        system_index: u32,
    },
    InvalidSystemBounds {
        system_index: u32,
        reason_zh: String,
    },
    DuplicateSyllableId {
        syllable_id: u64,
    },
    InvalidVerseIndex {
        syllable_id: u64,
    },
    UnknownSystemIndex {
        syllable_id: u64,
        system_index: u32,
    },
    EmptySyllableText {
        syllable_id: u64,
    },
    InvalidNumericValue {
        syllable_id: u64,
        field_zh: String,
    },
    InvalidMelismaRange {
        syllable_id: u64,
        reason_zh: String,
    },
    InvalidSyllableSequence {
        verse_index: u16,
        syllable_id: u64,
        reason_zh: String,
    },
}

impl Display for LyricSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { reason_zh } => {
                write!(f, "歌词排版规范配置无效：{}", reason_zh)
            }
            Self::EmptySystems => write!(f, "谱行几何边界列表不能为空"),
            Self::DuplicateSystemIndex { system_index } => {
                write!(f, "谱行索引重复：第 {} 谱行", system_index)
            }
            Self::InvalidSystemBounds {
                system_index,
                reason_zh,
            } => write!(f, "第 {} 谱行几何边界无效：{}", system_index, reason_zh),
            Self::DuplicateSyllableId { syllable_id } => {
                write!(f, "歌词音节编号重复：{}", syllable_id)
            }
            Self::InvalidVerseIndex { syllable_id } => {
                write!(f, "歌词音节 {} 的段号无效，段号必须从 1 开始", syllable_id)
            }
            Self::UnknownSystemIndex {
                syllable_id,
                system_index,
            } => write!(
                f,
                "歌词音节 {} 引用了未定义的谱行索引 {}",
                syllable_id, system_index
            ),
            Self::EmptySyllableText { syllable_id } => {
                write!(f, "歌词音节 {} 的文本内容为空", syllable_id)
            }
            Self::InvalidNumericValue {
                syllable_id,
                field_zh,
            } => write!(f, "歌词音节 {} 的数值字段无效：{}", syllable_id, field_zh),
            Self::InvalidMelismaRange {
                syllable_id,
                reason_zh,
            } => write!(
                f,
                "歌词音节 {} 的延长线范围无效：{}",
                syllable_id, reason_zh
            ),
            Self::InvalidSyllableSequence {
                verse_index,
                syllable_id,
                reason_zh,
            } => write!(
                f,
                "第 {} 段歌词在音节 {} 处连字号序列不合法：{}",
                verse_index, syllable_id, reason_zh
            ),
        }
    }
}

impl Error for LyricSpecError {}

fn is_wide_cjk_char(ch: char) -> bool {
    let code = ch as u32;
    matches!(
        code,
        0x2E80..=0x2FFF
            | 0x3000..=0x303F
            | 0x3040..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF00..=0xFF60
    )
}

fn is_trailing_punctuation(ch: char) -> bool {
    matches!(
        ch,
        ',' | '.'
            | '!'
            | '?'
            | ';'
            | ':'
            | '"'
            | '\''
            | ')'
            | '，'
            | '。'
            | '！'
            | '？'
            | '；'
            | '：'
            | '”'
            | '’'
            | '）'
    )
}

fn estimate_raw_text_width_sp(text: &str, config: &LyricEngravingSpecConfig) -> f64 {
    let mut width = 0.0;
    for ch in text.chars() {
        if is_wide_cjk_char(ch) {
            width += config.cjk_char_width_sp;
        } else if ch.is_whitespace() {
            width += config.latin_char_width_sp * 0.45;
        } else if is_trailing_punctuation(ch) {
            width += config.latin_char_width_sp * 0.55;
        } else {
            width += config.latin_char_width_sp;
        }
    }
    width
}

pub fn estimate_syllable_width_sp(
    text: &str,
    elision_count: u8,
    config: &LyricEngravingSpecConfig,
) -> f64 {
    let base = estimate_raw_text_width_sp(text.trim(), config);
    let elision_extra = f64::from(elision_count) * ELISION_WIDTH_SP;
    (base + elision_extra).max(config.min_syllable_width_sp)
}

fn compute_ideal_left_x_sp(
    syllable: &LyricSyllableInput,
    width_sp: f64,
    config: &LyricEngravingSpecConfig,
) -> f64 {
    match syllable.alignment {
        SyllableAlignmentPolicy::CenterOnNotehead => syllable.anchor_x_sp - width_sp * 0.5,
        SyllableAlignmentPolicy::LeftAlignOnMelisma => {
            syllable.anchor_x_sp - syllable.notehead_width_sp * 0.5
        }
        SyllableAlignmentPolicy::OpticalVowelCenter => {
            let trimmed = syllable.text.trim();
            let core = trimmed.trim_end_matches(is_trailing_punctuation);
            if core.is_empty() || core.len() == trimmed.len() {
                syllable.anchor_x_sp - width_sp * 0.5
            } else {
                let core_width = estimate_raw_text_width_sp(core, config)
                    + f64::from(syllable.elision_count) * ELISION_WIDTH_SP;
                syllable.anchor_x_sp - core_width * 0.5
            }
        }
    }
}

fn check_positive_finite(value: f64, label_zh: &str) -> Result<(), LyricSpecError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(LyricSpecError::InvalidConfig {
            reason_zh: format!("{}必须为有限正数", label_zh),
        });
    }
    Ok(())
}

fn check_non_negative_finite(value: f64, label_zh: &str) -> Result<(), LyricSpecError> {
    if !value.is_finite() || value < 0.0 {
        return Err(LyricSpecError::InvalidConfig {
            reason_zh: format!("{}必须为有限非负数", label_zh),
        });
    }
    Ok(())
}

pub fn validate_lyric_layout_request(request: &LyricLayoutRequest) -> Result<(), LyricSpecError> {
    let cfg = &request.config;
    check_positive_finite(cfg.staff_clearance_sp, "谱表下方安全净空")?;
    check_positive_finite(cfg.verse_row_spacing_sp, "多段歌词基线行距")?;
    check_positive_finite(cfg.lyric_height_sp, "歌词包围盒高度")?;
    check_positive_finite(cfg.min_syllable_gap_sp, "相邻音节最小水平间距")?;
    check_positive_finite(cfg.hyphen_glyph_width_sp, "连字号字形宽度")?;
    check_positive_finite(cfg.min_hyphen_side_gap_sp, "连字号左右最小留白")?;
    check_positive_finite(cfg.max_hyphen_span_sp, "单连字号最大跨度阈值")?;
    check_positive_finite(cfg.repeated_hyphen_spacing_sp, "重复连字号步进间距")?;
    check_non_negative_finite(cfg.extender_start_gap_sp, "延长线起点留白")?;
    check_positive_finite(cfg.extender_min_length_sp, "延长线最小可见长度")?;
    check_positive_finite(cfg.extender_thickness_sp, "延长线线宽")?;
    check_non_negative_finite(cfg.extender_end_margin_sp, "延长线终点防碰撞净空")?;
    check_positive_finite(cfg.latin_char_width_sp, "拉丁字符估算宽度")?;
    check_positive_finite(cfg.cjk_char_width_sp, "中日韩宽字符估算宽度")?;
    check_positive_finite(cfg.min_syllable_width_sp, "音节最小宽度")?;
    check_non_negative_finite(cfg.max_anchor_shift_sp, "最大锚点偏移阈值")?;
    check_non_negative_finite(cfg.system_right_hyphen_overhang_sp, "谱行末连字号外探量")?;
    check_non_negative_finite(cfg.system_left_extender_inset_sp, "跨行延长线左侧缩进")?;

    if cfg.verse_row_spacing_sp < cfg.lyric_height_sp {
        return Err(LyricSpecError::InvalidConfig {
            reason_zh: String::from("多段歌词基线行距不得小于歌词包围盒高度"),
        });
    }
    if cfg.max_hyphen_span_sp < cfg.repeated_hyphen_spacing_sp {
        return Err(LyricSpecError::InvalidConfig {
            reason_zh: String::from("单连字号最大跨度阈值不得小于重复连字号步进间距"),
        });
    }

    if request.systems.is_empty() {
        return Err(LyricSpecError::EmptySystems);
    }

    let mut system_map: BTreeMap<u32, &SystemGeometryBounds> = BTreeMap::new();
    for sys in &request.systems {
        if system_map.contains_key(&sys.system_index) {
            return Err(LyricSpecError::DuplicateSystemIndex {
                system_index: sys.system_index,
            });
        }
        if !sys.content_left_x_sp.is_finite()
            || !sys.content_right_x_sp.is_finite()
            || !sys.lowest_staff_element_y_sp.is_finite()
        {
            return Err(LyricSpecError::InvalidSystemBounds {
                system_index: sys.system_index,
                reason_zh: String::from("谱行坐标包含非有限数值"),
            });
        }
        if sys.content_right_x_sp <= sys.content_left_x_sp {
            return Err(LyricSpecError::InvalidSystemBounds {
                system_index: sys.system_index,
                reason_zh: String::from("谱行右边界必须大于左边界"),
            });
        }
        system_map.insert(sys.system_index, sys);
    }

    let mut seen_ids: BTreeSet<u64> = BTreeSet::new();
    let mut by_verse: BTreeMap<u16, Vec<&LyricSyllableInput>> = BTreeMap::new();

    for syl in &request.syllables {
        if !seen_ids.insert(syl.syllable_id) {
            return Err(LyricSpecError::DuplicateSyllableId {
                syllable_id: syl.syllable_id,
            });
        }
        if syl.verse_index == 0 {
            return Err(LyricSpecError::InvalidVerseIndex {
                syllable_id: syl.syllable_id,
            });
        }
        if !system_map.contains_key(&syl.system_index) {
            return Err(LyricSpecError::UnknownSystemIndex {
                syllable_id: syl.syllable_id,
                system_index: syl.system_index,
            });
        }
        if syl.text.trim().is_empty() {
            return Err(LyricSpecError::EmptySyllableText {
                syllable_id: syl.syllable_id,
            });
        }
        if !syl.anchor_x_sp.is_finite() {
            return Err(LyricSpecError::InvalidNumericValue {
                syllable_id: syl.syllable_id,
                field_zh: String::from("音符锚点横坐标"),
            });
        }
        if !syl.notehead_width_sp.is_finite() || syl.notehead_width_sp <= 0.0 {
            return Err(LyricSpecError::InvalidNumericValue {
                syllable_id: syl.syllable_id,
                field_zh: String::from("符头宽度"),
            });
        }

        match (syl.melisma_end_system_index, syl.melisma_end_x_sp) {
            (None, None) => {}
            (Some(end_sys), Some(end_x)) => {
                if matches!(syl.kind, SyllableKind::Begin | SyllableKind::Middle) {
                    return Err(LyricSpecError::InvalidMelismaRange {
                        syllable_id: syl.syllable_id,
                        reason_zh: String::from("词首或词中连字音节不得同时附带延长线"),
                    });
                }
                if !system_map.contains_key(&end_sys) {
                    return Err(LyricSpecError::InvalidMelismaRange {
                        syllable_id: syl.syllable_id,
                        reason_zh: format!("延长线终点谱行索引 {} 未定义", end_sys),
                    });
                }
                if !end_x.is_finite() {
                    return Err(LyricSpecError::InvalidMelismaRange {
                        syllable_id: syl.syllable_id,
                        reason_zh: String::from("延长线终点横坐标必须为有限数值"),
                    });
                }
                if end_sys < syl.system_index {
                    return Err(LyricSpecError::InvalidMelismaRange {
                        syllable_id: syl.syllable_id,
                        reason_zh: String::from("延长线终点谱行不得早于起点谱行"),
                    });
                }
                if end_sys == syl.system_index && end_x < syl.anchor_x_sp {
                    return Err(LyricSpecError::InvalidMelismaRange {
                        syllable_id: syl.syllable_id,
                        reason_zh: String::from("同谱行延长线终点横坐标不得早于起点锚点"),
                    });
                }
            }
            _ => {
                return Err(LyricSpecError::InvalidMelismaRange {
                    syllable_id: syl.syllable_id,
                    reason_zh: String::from("延长线终点谱行与终点横坐标必须同时提供或同时为空"),
                });
            }
        }

        by_verse.entry(syl.verse_index).or_default().push(syl);
    }

    for (verse_index, items) in &mut by_verse {
        items.sort_by(|a, b| {
            a.system_index
                .cmp(&b.system_index)
                .then_with(|| a.bar_index.cmp(&b.bar_index))
                .then_with(|| a.onset_tick.cmp(&b.onset_tick))
                .then_with(|| a.anchor_x_sp.total_cmp(&b.anchor_x_sp))
                .then_with(|| a.syllable_id.cmp(&b.syllable_id))
        });

        let mut in_word = false;
        for (idx, syl) in items.iter().enumerate() {
            match syl.kind {
                SyllableKind::Single => {
                    if in_word {
                        return Err(LyricSpecError::InvalidSyllableSequence {
                            verse_index: *verse_index,
                            syllable_id: syl.syllable_id,
                            reason_zh: String::from("未闭合的连字词后直接出现独立音节"),
                        });
                    }
                }
                SyllableKind::Begin => {
                    if in_word {
                        return Err(LyricSpecError::InvalidSyllableSequence {
                            verse_index: *verse_index,
                            syllable_id: syl.syllable_id,
                            reason_zh: String::from("前一个连字词尚未闭合即开启新词首音节"),
                        });
                    }
                    if idx + 1 >= items.len() {
                        return Err(LyricSpecError::InvalidSyllableSequence {
                            verse_index: *verse_index,
                            syllable_id: syl.syllable_id,
                            reason_zh: String::from("词首连字音节缺少后续词中或词尾音节"),
                        });
                    }
                    in_word = true;
                }
                SyllableKind::Middle => {
                    if !in_word {
                        return Err(LyricSpecError::InvalidSyllableSequence {
                            verse_index: *verse_index,
                            syllable_id: syl.syllable_id,
                            reason_zh: String::from("词中音节缺少前置词首音节"),
                        });
                    }
                    if idx + 1 >= items.len() {
                        return Err(LyricSpecError::InvalidSyllableSequence {
                            verse_index: *verse_index,
                            syllable_id: syl.syllable_id,
                            reason_zh: String::from("词中连字音节缺少后续词尾音节"),
                        });
                    }
                }
                SyllableKind::End => {
                    if !in_word {
                        return Err(LyricSpecError::InvalidSyllableSequence {
                            verse_index: *verse_index,
                            syllable_id: syl.syllable_id,
                            reason_zh: String::from("词尾音节缺少前置词首或词中音节"),
                        });
                    }
                    in_word = false;
                }
            }
        }
    }

    Ok(())
}

fn sort_syllables_chronologically<'a>(items: &mut [&'a LyricSyllableInput]) {
    items.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.bar_index.cmp(&b.bar_index))
            .then_with(|| a.onset_tick.cmp(&b.onset_tick))
            .then_with(|| a.anchor_x_sp.total_cmp(&b.anchor_x_sp))
            .then_with(|| a.syllable_id.cmp(&b.syllable_id))
    });
}

fn audit_layout_plan(
    config: &LyricEngravingSpecConfig,
    placed_syllables: &[PlacedSyllableSpec],
    placed_hyphens: &[PlacedHyphenSpec],
    placed_extenders: &[PlacedMelismaExtenderSpec],
    system_count: usize,
) -> LyricLayoutAuditSummary {
    let mut verses: BTreeSet<u16> = BTreeSet::new();
    let mut by_sys_verse: BTreeMap<(u32, u16), Vec<&PlacedSyllableSpec>> = BTreeMap::new();
    let mut max_shift = 0.0_f64;
    let mut total_expansion = 0.0_f64;

    for syl in placed_syllables {
        verses.insert(syl.verse_index);
        by_sys_verse
            .entry((syl.system_index, syl.verse_index))
            .or_default()
            .push(syl);
        if syl.horizontal_shift_sp.abs() > max_shift {
            max_shift = syl.horizontal_shift_sp.abs();
        }
        total_expansion += syl.requested_column_expansion_sp;
    }

    let mut overlap_violations: usize = 0;
    let mut min_gap: Option<f64> = None;

    for items in by_sys_verse.values_mut() {
        items.sort_by(|a, b| {
            a.box_sp
                .left_x_sp
                .total_cmp(&b.box_sp.left_x_sp)
                .then_with(|| a.syllable_id.cmp(&b.syllable_id))
        });

        for pair in items.windows(2) {
            let gap = pair[0].box_sp.horizontal_gap_to(pair[1].box_sp);
            min_gap = match min_gap {
                Some(current) => Some(current.min(gap)),
                None => Some(gap),
            };
            if gap + EPSILON_SP < config.min_syllable_gap_sp {
                overlap_violations += 1;
            }
        }
    }

    for hyp in placed_hyphens {
        let hyp_left = hyp.center_x_sp - hyp.width_sp * 0.5;
        let hyp_right = hyp.center_x_sp + hyp.width_sp * 0.5;
        if let Some(items) = by_sys_verse.get(&(hyp.system_index, hyp.verse_index)) {
            for syl in items {
                let syl_left = syl.box_sp.left_x_sp;
                let syl_right = syl.box_sp.right_x_sp();
                if hyp_right > syl_left + EPSILON_SP && hyp_left < syl_right - EPSILON_SP {
                    overlap_violations += 1;
                }
            }
        }
    }

    for ext in placed_extenders {
        if ext.end_x_sp <= ext.start_x_sp + EPSILON_SP {
            overlap_violations += 1;
            continue;
        }
        if let Some(items) = by_sys_verse.get(&(ext.system_index, ext.verse_index)) {
            for syl in items {
                let syl_left = syl.box_sp.left_x_sp;
                let syl_right = syl.box_sp.right_x_sp();
                if ext.end_x_sp > syl_left + EPSILON_SP && ext.start_x_sp < syl_right - EPSILON_SP {
                    overlap_violations += 1;
                }
            }
        }
    }

    LyricLayoutAuditSummary {
        total_syllables: placed_syllables.len(),
        total_hyphens: placed_hyphens.len(),
        total_extenders: placed_extenders.len(),
        verse_count: verses.len(),
        system_count,
        max_horizontal_shift_sp: max_shift,
        total_requested_expansion_sp: total_expansion,
        overlap_violation_count: overlap_violations,
        min_observed_syllable_gap_sp: min_gap,
    }
}

pub fn plan_vocal_lyric_layout(
    request: &LyricLayoutRequest,
) -> Result<LyricLayoutPlan, LyricSpecError> {
    validate_lyric_layout_request(request)?;

    let cfg = &request.config;
    let mut system_map: BTreeMap<u32, &SystemGeometryBounds> = BTreeMap::new();
    for sys in &request.systems {
        system_map.insert(sys.system_index, sys);
    }

    let mut verses_per_system: BTreeMap<u32, BTreeSet<u16>> = BTreeMap::new();
    for syl in &request.syllables {
        verses_per_system
            .entry(syl.system_index)
            .or_default()
            .insert(syl.verse_index);
    }

    let mut verse_baselines_by_system: BTreeMap<(u32, u16), f64> = BTreeMap::new();
    for (sys_idx, verse_set) in &verses_per_system {
        if let Some(sys) = system_map.get(sys_idx) {
            for (rank, verse_idx) in verse_set.iter().enumerate() {
                let baseline_y = sys.lowest_staff_element_y_sp
                    + cfg.staff_clearance_sp
                    + (rank as f64) * cfg.verse_row_spacing_sp;
                verse_baselines_by_system.insert((*sys_idx, *verse_idx), baseline_y);
            }
        }
    }

    let mut by_sys_verse: BTreeMap<(u32, u16), Vec<&LyricSyllableInput>> = BTreeMap::new();
    for syl in &request.syllables {
        by_sys_verse
            .entry((syl.system_index, syl.verse_index))
            .or_default()
            .push(syl);
    }

    let mut placed_by_id: BTreeMap<u64, PlacedSyllableSpec> = BTreeMap::new();
    let mut column_expansion_by_syllable: BTreeMap<u64, f64> = BTreeMap::new();
    let mut diagnostics: Vec<LyricDiagnostic> = Vec::new();
    let hyphen_required_gap = cfg
        .min_syllable_gap_sp
        .max(cfg.hyphen_glyph_width_sp + 2.0 * cfg.min_hyphen_side_gap_sp);

    for ((sys_idx, verse_idx), items) in &mut by_sys_verse {
        sort_syllables_chronologically(items);
        let baseline_y = match verse_baselines_by_system.get(&(*sys_idx, *verse_idx)) {
            Some(&y) => y,
            None => continue,
        };
        let top_y = baseline_y - cfg.lyric_height_sp * 0.8;

        let mut prev_right: Option<f64> = None;
        let mut prev_kind: Option<SyllableKind> = None;

        for syl in items.iter() {
            let width_sp = estimate_syllable_width_sp(&syl.text, syl.elision_count, cfg);
            let ideal_left = compute_ideal_left_x_sp(syl, width_sp, cfg);
            let mut actual_left = ideal_left;
            let mut hyphen_push = false;

            if let Some(prev_r) = prev_right {
                let needs_hyphen =
                    matches!(prev_kind, Some(SyllableKind::Begin | SyllableKind::Middle));
                let required_gap = if needs_hyphen {
                    hyphen_required_gap
                } else {
                    cfg.min_syllable_gap_sp
                };
                let min_allowed_left = prev_r + required_gap;
                if actual_left < min_allowed_left {
                    if needs_hyphen {
                        hyphen_push = true;
                    }
                    actual_left = min_allowed_left;
                }
            }

            let shift = actual_left - ideal_left;
            let expansion = if shift > EPSILON_SP {
                if shift > cfg.max_anchor_shift_sp || hyphen_push {
                    shift
                } else {
                    0.0
                }
            } else {
                0.0
            };

            if expansion > EPSILON_SP {
                column_expansion_by_syllable.insert(syl.syllable_id, expansion);
                if hyphen_push {
                    diagnostics.push(LyricDiagnostic {
                        kind: LyricDiagnosticKind::HyphenCollisionResolved,
                        syllable_id: syl.syllable_id,
                        verse_index: *verse_idx,
                        system_index: *sys_idx,
                        message_zh: format!(
                            "第 {} 段第 {} 谱行音节 {} 处连字号区间偏窄，已右移并请求列宽补偿 {:.2} 谱距",
                            verse_idx, sys_idx, syl.syllable_id, expansion
                        ),
                    });
                } else {
                    diagnostics.push(LyricDiagnostic {
                        kind: LyricDiagnosticKind::ColumnExpansionRequested,
                        syllable_id: syl.syllable_id,
                        verse_index: *verse_idx,
                        system_index: *sys_idx,
                        message_zh: format!(
                            "第 {} 段第 {} 谱行音节 {} 偏移超限，已请求反向撑大节奏列宽 {:.2} 谱距",
                            verse_idx, sys_idx, syl.syllable_id, expansion
                        ),
                    });
                }
            }

            let box_sp = LyricBoundingBoxSp {
                left_x_sp: actual_left,
                top_y_sp: top_y,
                width_sp,
                height_sp: cfg.lyric_height_sp,
            };
            prev_right = Some(box_sp.right_x_sp());
            prev_kind = Some(syl.kind);

            placed_by_id.insert(
                syl.syllable_id,
                PlacedSyllableSpec {
                    syllable_id: syl.syllable_id,
                    verse_index: syl.verse_index,
                    system_index: syl.system_index,
                    bar_index: syl.bar_index,
                    onset_tick: syl.onset_tick,
                    text: syl.text.trim().to_string(),
                    kind: syl.kind,
                    anchor_x_sp: syl.anchor_x_sp,
                    baseline_y_sp: baseline_y,
                    box_sp,
                    horizontal_shift_sp: shift,
                    requested_column_expansion_sp: expansion,
                },
            );
        }
    }

    let mut by_verse: BTreeMap<u16, Vec<&LyricSyllableInput>> = BTreeMap::new();
    for syl in &request.syllables {
        by_verse.entry(syl.verse_index).or_default().push(syl);
    }

    let mut placed_hyphens: Vec<PlacedHyphenSpec> = Vec::new();
    let mut placed_extenders: Vec<PlacedMelismaExtenderSpec> = Vec::new();

    for (verse_idx, items) in &mut by_verse {
        sort_syllables_chronologically(items);

        for idx in 0..items.len() {
            let cur_in = items[idx];
            let cur_placed = match placed_by_id.get(&cur_in.syllable_id) {
                Some(p) => p,
                None => continue,
            };

            if matches!(cur_in.kind, SyllableKind::Begin | SyllableKind::Middle)
                && idx + 1 < items.len()
            {
                let next_in = items[idx + 1];
                if let Some(next_placed) = placed_by_id.get(&next_in.syllable_id) {
                    if cur_placed.system_index == next_placed.system_index {
                        let left_edge = cur_placed.box_sp.right_x_sp();
                        let right_edge = next_placed.box_sp.left_x_sp;
                        let span = right_edge - left_edge;
                        if span <= cfg.max_hyphen_span_sp {
                            placed_hyphens.push(PlacedHyphenSpec {
                                from_syllable_id: cur_placed.syllable_id,
                                to_syllable_id: next_placed.syllable_id,
                                verse_index: *verse_idx,
                                system_index: cur_placed.system_index,
                                center_x_sp: (left_edge + right_edge) * 0.5,
                                baseline_y_sp: cur_placed.baseline_y_sp,
                                width_sp: cfg.hyphen_glyph_width_sp,
                                is_system_break_trailing: false,
                                is_system_break_leading: false,
                                repeat_index: 0,
                            });
                        } else {
                            let usable_start = left_edge + cfg.min_hyphen_side_gap_sp;
                            let usable_end = right_edge - cfg.min_hyphen_side_gap_sp;
                            let count_f = (span / cfg.repeated_hyphen_spacing_sp).floor();
                            let count = (count_f as usize).max(2);
                            let step = (usable_end - usable_start) / ((count + 1) as f64);
                            for rep in 0..count {
                                let center_x = usable_start + step * ((rep + 1) as f64);
                                placed_hyphens.push(PlacedHyphenSpec {
                                    from_syllable_id: cur_placed.syllable_id,
                                    to_syllable_id: next_placed.syllable_id,
                                    verse_index: *verse_idx,
                                    system_index: cur_placed.system_index,
                                    center_x_sp: center_x,
                                    baseline_y_sp: cur_placed.baseline_y_sp,
                                    width_sp: cfg.hyphen_glyph_width_sp,
                                    is_system_break_trailing: false,
                                    is_system_break_leading: false,
                                    repeat_index: rep as u16,
                                });
                            }
                        }
                    } else {
                        if let Some(cur_sys) = system_map.get(&cur_placed.system_index) {
                            let trailing_right =
                                cur_sys.content_right_x_sp + cfg.system_right_hyphen_overhang_sp;
                            let min_center = cur_placed.box_sp.right_x_sp()
                                + cfg.min_hyphen_side_gap_sp
                                + cfg.hyphen_glyph_width_sp * 0.5;
                            let ideal_center =
                                (cur_placed.box_sp.right_x_sp() + trailing_right) * 0.5;
                            let center_x = ideal_center.max(min_center);
                            placed_hyphens.push(PlacedHyphenSpec {
                                from_syllable_id: cur_placed.syllable_id,
                                to_syllable_id: next_placed.syllable_id,
                                verse_index: *verse_idx,
                                system_index: cur_placed.system_index,
                                center_x_sp: center_x,
                                baseline_y_sp: cur_placed.baseline_y_sp,
                                width_sp: cfg.hyphen_glyph_width_sp,
                                is_system_break_trailing: true,
                                is_system_break_leading: false,
                                repeat_index: 0,
                            });
                        }

                        if let Some(next_sys) = system_map.get(&next_placed.system_index) {
                            let max_center = next_placed.box_sp.left_x_sp
                                - cfg.min_hyphen_side_gap_sp
                                - cfg.hyphen_glyph_width_sp * 0.5;
                            let min_center =
                                next_sys.content_left_x_sp + cfg.hyphen_glyph_width_sp * 0.5;
                            if max_center >= min_center {
                                let center_x = (min_center + max_center) * 0.5;
                                placed_hyphens.push(PlacedHyphenSpec {
                                    from_syllable_id: cur_placed.syllable_id,
                                    to_syllable_id: next_placed.syllable_id,
                                    verse_index: *verse_idx,
                                    system_index: next_placed.system_index,
                                    center_x_sp: center_x,
                                    baseline_y_sp: next_placed.baseline_y_sp,
                                    width_sp: cfg.hyphen_glyph_width_sp,
                                    is_system_break_trailing: false,
                                    is_system_break_leading: true,
                                    repeat_index: 0,
                                });
                            }
                        }

                        diagnostics.push(LyricDiagnostic {
                            kind: LyricDiagnosticKind::HyphenSplitAcrossSystem,
                            syllable_id: cur_placed.syllable_id,
                            verse_index: *verse_idx,
                            system_index: cur_placed.system_index,
                            message_zh: format!(
                                "第 {} 段音节 {} 至 {} 跨越第 {} 与第 {} 谱行，已完成跨行连字号拆分",
                                verse_idx,
                                cur_placed.syllable_id,
                                next_placed.syllable_id,
                                cur_placed.system_index,
                                next_placed.system_index
                            ),
                        });
                    }
                }
            }

            if let (Some(end_sys), Some(end_x)) =
                (cur_in.melisma_end_system_index, cur_in.melisma_end_x_sp)
            {
                let next_same_verse = if idx + 1 < items.len() {
                    placed_by_id.get(&items[idx + 1].syllable_id)
                } else {
                    None
                };

                if end_sys == cur_placed.system_index {
                    let start_x = cur_placed.box_sp.right_x_sp() + cfg.extender_start_gap_sp;
                    let mut clamped_end = end_x;
                    let mut truncated = false;
                    if let Some(next_p) = next_same_verse
                        && next_p.system_index == cur_placed.system_index
                    {
                        let limit = next_p.box_sp.left_x_sp - cfg.extender_end_margin_sp;
                        if clamped_end > limit {
                            clamped_end = limit;
                            truncated = true;
                        }
                    }

                    if clamped_end - start_x >= cfg.extender_min_length_sp {
                        if truncated {
                            diagnostics.push(LyricDiagnostic {
                                kind: LyricDiagnosticKind::MelismaTruncatedBeforeNextSyllable,
                                syllable_id: cur_placed.syllable_id,
                                verse_index: *verse_idx,
                                system_index: cur_placed.system_index,
                                message_zh: format!(
                                    "第 {} 段第 {} 谱行音节 {} 延长线逼近后续音节，已自动截断保留安全净空",
                                    verse_idx, cur_placed.system_index, cur_placed.syllable_id
                                ),
                            });
                        }
                        placed_extenders.push(PlacedMelismaExtenderSpec {
                            syllable_id: cur_placed.syllable_id,
                            verse_index: *verse_idx,
                            system_index: cur_placed.system_index,
                            start_x_sp: start_x,
                            end_x_sp: clamped_end,
                            baseline_y_sp: cur_placed.baseline_y_sp,
                            thickness_sp: cfg.extender_thickness_sp,
                            is_continuation_segment: false,
                            is_truncated_for_collision: truncated,
                        });
                    } else {
                        diagnostics.push(LyricDiagnostic {
                            kind: LyricDiagnosticKind::MelismaSuppressedTooShort,
                            syllable_id: cur_placed.syllable_id,
                            verse_index: *verse_idx,
                            system_index: cur_placed.system_index,
                            message_zh: format!(
                                "第 {} 段第 {} 谱行音节 {} 延长线可用跨度不足最小可见阈值，已自动抑制",
                                verse_idx, cur_placed.system_index, cur_placed.syllable_id
                            ),
                        });
                    }
                } else {
                    diagnostics.push(LyricDiagnostic {
                        kind: LyricDiagnosticKind::MelismaSplitAcrossSystem,
                        syllable_id: cur_placed.syllable_id,
                        verse_index: *verse_idx,
                        system_index: cur_placed.system_index,
                        message_zh: format!(
                            "第 {} 段音节 {} 延长线跨越第 {} 至第 {} 谱行，已按谱行边界切分为续延线段",
                            verse_idx, cur_placed.syllable_id, cur_placed.system_index, end_sys
                        ),
                    });

                    for (&sys_id, sys_bounds) in system_map.range(cur_placed.system_index..=end_sys)
                    {
                        let seg_baseline = match verse_baselines_by_system
                            .get(&(sys_id, *verse_idx))
                        {
                            Some(&y) => y,
                            None => {
                                let fallback_y =
                                    sys_bounds.lowest_staff_element_y_sp + cfg.staff_clearance_sp;
                                verse_baselines_by_system.insert((sys_id, *verse_idx), fallback_y);
                                fallback_y
                            }
                        };

                        let is_cont = sys_id > cur_placed.system_index;
                        let seg_start = if !is_cont {
                            cur_placed.box_sp.right_x_sp() + cfg.extender_start_gap_sp
                        } else {
                            sys_bounds.content_left_x_sp + cfg.system_left_extender_inset_sp
                        };
                        let mut seg_end = if sys_id == end_sys {
                            end_x
                        } else {
                            sys_bounds.content_right_x_sp
                        };
                        let mut truncated = false;

                        if let Some(next_p) = next_same_verse
                            && next_p.system_index == sys_id
                        {
                            let limit = next_p.box_sp.left_x_sp - cfg.extender_end_margin_sp;
                            if seg_end > limit {
                                seg_end = limit;
                                truncated = true;
                            }
                        }

                        if seg_end - seg_start >= cfg.extender_min_length_sp {
                            if truncated {
                                diagnostics.push(LyricDiagnostic {
                                    kind: LyricDiagnosticKind::MelismaTruncatedBeforeNextSyllable,
                                    syllable_id: cur_placed.syllable_id,
                                    verse_index: *verse_idx,
                                    system_index: sys_id,
                                    message_zh: format!(
                                        "第 {} 段第 {} 谱行音节 {} 续延延长线逼近后续音节，已自动截断",
                                        verse_idx, sys_id, cur_placed.syllable_id
                                    ),
                                });
                            }
                            placed_extenders.push(PlacedMelismaExtenderSpec {
                                syllable_id: cur_placed.syllable_id,
                                verse_index: *verse_idx,
                                system_index: sys_id,
                                start_x_sp: seg_start,
                                end_x_sp: seg_end,
                                baseline_y_sp: seg_baseline,
                                thickness_sp: cfg.extender_thickness_sp,
                                is_continuation_segment: is_cont,
                                is_truncated_for_collision: truncated,
                            });
                        }
                    }
                }
            }
        }
    }

    let mut placed_syllables: Vec<PlacedSyllableSpec> = placed_by_id.into_values().collect();
    placed_syllables.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.verse_index.cmp(&b.verse_index))
            .then_with(|| a.box_sp.left_x_sp.total_cmp(&b.box_sp.left_x_sp))
            .then_with(|| a.syllable_id.cmp(&b.syllable_id))
    });

    placed_hyphens.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.verse_index.cmp(&b.verse_index))
            .then_with(|| a.center_x_sp.total_cmp(&b.center_x_sp))
            .then_with(|| a.from_syllable_id.cmp(&b.from_syllable_id))
            .then_with(|| a.repeat_index.cmp(&b.repeat_index))
    });

    placed_extenders.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.verse_index.cmp(&b.verse_index))
            .then_with(|| a.start_x_sp.total_cmp(&b.start_x_sp))
            .then_with(|| a.syllable_id.cmp(&b.syllable_id))
    });

    diagnostics.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| a.verse_index.cmp(&b.verse_index))
            .then_with(|| a.syllable_id.cmp(&b.syllable_id))
            .then_with(|| a.kind.cmp(&b.kind))
    });

    let audit = audit_layout_plan(
        cfg,
        &placed_syllables,
        &placed_hyphens,
        &placed_extenders,
        system_map.len(),
    );

    Ok(LyricLayoutPlan {
        placed_syllables,
        placed_hyphens,
        placed_extenders,
        verse_baselines_by_system,
        column_expansion_by_syllable,
        diagnostics,
        audit,
    })
}

#[cfg(test)]
mod tests;
