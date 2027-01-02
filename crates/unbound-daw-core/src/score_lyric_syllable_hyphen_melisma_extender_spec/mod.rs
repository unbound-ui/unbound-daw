use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_LYRIC_GAP_FLOOR_SP: f64 = 0.05;
const MAX_VERSES_LIMIT: usize = 8;
const MAX_SYLLABLES_LIMIT: usize = 4096;
const MAX_SYSTEMS_LIMIT: usize = 256;
const SYSTEM_BREAK_HYPHEN_PAD_SP: f64 = 0.45;
const SYSTEM_BREAK_EXTENDER_PAD_SP: f64 = 0.50;
const HYPHEN_VERTICAL_RATIO: f64 = 0.34;
const MELISMA_VERTICAL_OFFSET_SP: f64 = 0.04;
const OPTICAL_PUNCT_DISCOUNT: f64 = 0.50;
const EPSILON_SP: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyllablePosition {
    Single,
    Begin,
    Middle,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyllableAlignment {
    Centered,
    LeftAligned,
    PunctuationOffsetCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HyphenBreakPolicy {
    RepeatAtNextSystemStart,
    TrailingOnly,
    LeadingOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MelismaEndKind {
    Standard,
    SystemBreakOpen,
    BarlineClamped,
    TieChainContinuation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricSpecError {
    InvalidParameter(String),
    EmptyInput(String),
    CapacityExceeded(String),
    DuplicateSyllableId(u64),
    UnknownSystem(u32),
    UnorderedSyllables(String),
    GeometryCollision(String),
    InvalidLinkChain(String),
}

impl fmt::Display for LyricSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter(msg) => write!(f, "参数无效：{msg}"),
            Self::EmptyInput(msg) => write!(f, "输入为空：{msg}"),
            Self::CapacityExceeded(msg) => write!(f, "超出容量上限：{msg}"),
            Self::DuplicateSyllableId(id) => write!(f, "存在重复的音节编号：{id}"),
            Self::UnknownSystem(idx) => write!(f, "未找到对应的谱行索引：{idx}"),
            Self::UnorderedSyllables(msg) => write!(f, "音节序列未按时间排序：{msg}"),
            Self::GeometryCollision(msg) => write!(f, "排版几何碰撞：{msg}"),
            Self::InvalidLinkChain(msg) => write!(f, "连字符或延长线连接链无效：{msg}"),
        }
    }
}

impl std::error::Error for LyricSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutPolicy {
    pub min_gap_sp: f64,
    pub verse_baseline_spacing_sp: f64,
    pub below_lowest_clearance_sp: f64,
    pub hyphen_min_gap_sp: f64,
    pub hyphen_max_spacing_sp: f64,
    pub hyphen_length_sp: f64,
    pub hyphen_thickness_sp: f64,
    pub melisma_min_length_sp: f64,
    pub melisma_start_gap_sp: f64,
    pub melisma_end_pad_sp: f64,
    pub melisma_thickness_sp: f64,
    pub system_break_policy: HyphenBreakPolicy,
    pub enable_punctuation_optical_center: bool,
    pub enforce_column_widening: bool,
    pub line_height_sp: f64,
    pub cjk_char_width_sp: f64,
    pub latin_char_width_sp: f64,
    pub punctuation_char_width_sp: f64,
}

impl Default for LyricLayoutPolicy {
    fn default() -> Self {
        Self {
            min_gap_sp: 0.25,
            verse_baseline_spacing_sp: 2.10,
            below_lowest_clearance_sp: 1.40,
            hyphen_min_gap_sp: 0.80,
            hyphen_max_spacing_sp: 5.50,
            hyphen_length_sp: 0.55,
            hyphen_thickness_sp: 0.12,
            melisma_min_length_sp: 0.75,
            melisma_start_gap_sp: 0.18,
            melisma_end_pad_sp: 0.10,
            melisma_thickness_sp: 0.10,
            system_break_policy: HyphenBreakPolicy::RepeatAtNextSystemStart,
            enable_punctuation_optical_center: true,
            enforce_column_widening: true,
            line_height_sp: 1.50,
            cjk_char_width_sp: 1.15,
            latin_char_width_sp: 0.62,
            punctuation_char_width_sp: 0.36,
        }
    }
}

impl LyricLayoutPolicy {
    pub fn validate(&self) -> Result<(), LyricSpecError> {
        let checks = [
            (self.min_gap_sp, "相邻音节最小间距"),
            (self.verse_baseline_spacing_sp, "多段歌词基线间距"),
            (self.below_lowest_clearance_sp, "歌词与谱面最低元素净距"),
            (self.hyphen_min_gap_sp, "连字符最小触发间距"),
            (self.hyphen_max_spacing_sp, "连字符最大重复步距"),
            (self.hyphen_length_sp, "连字符长度"),
            (self.hyphen_thickness_sp, "连字符线宽"),
            (self.melisma_min_length_sp, "延长线最小长度"),
            (self.melisma_start_gap_sp, "延长线起始间隔"),
            (self.melisma_end_pad_sp, "延长线尾部留白"),
            (self.melisma_thickness_sp, "延长线线宽"),
            (self.line_height_sp, "歌词行高"),
            (self.cjk_char_width_sp, "中文字符估算宽度"),
            (self.latin_char_width_sp, "拉丁字符估算宽度"),
            (self.punctuation_char_width_sp, "标点字符估算宽度"),
        ];
        for (value, label) in checks {
            if !value.is_finite() || value <= 0.0 {
                return Err(LyricSpecError::InvalidParameter(format!(
                    "{label}必须为有限正数"
                )));
            }
        }
        if self.min_gap_sp < MIN_LYRIC_GAP_FLOOR_SP {
            return Err(LyricSpecError::InvalidParameter(
                "相邻音节最小间距不得低于 0.05 sp".to_string(),
            ));
        }
        if self.hyphen_max_spacing_sp < self.hyphen_min_gap_sp {
            return Err(LyricSpecError::InvalidParameter(
                "连字符最大重复步距不得小于最小触发间距".to_string(),
            ));
        }
        if self.verse_baseline_spacing_sp < self.line_height_sp {
            return Err(LyricSpecError::InvalidParameter(
                "多段歌词基线间距不得小于歌词行高".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemSpan {
    pub system_index: u32,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub lowest_element_y_sp: f64,
    pub first_note_x_sp: f64,
    pub last_note_right_x_sp: f64,
}

impl SystemSpan {
    pub fn validate(&self) -> Result<(), LyricSpecError> {
        let coords = [
            self.left_x_sp,
            self.right_x_sp,
            self.lowest_element_y_sp,
            self.first_note_x_sp,
            self.last_note_right_x_sp,
        ];
        if coords.iter().any(|v| !v.is_finite()) {
            return Err(LyricSpecError::InvalidParameter(format!(
                "谱行 {} 存在非有限坐标",
                self.system_index
            )));
        }
        if self.right_x_sp <= self.left_x_sp {
            return Err(LyricSpecError::InvalidParameter(format!(
                "谱行 {} 的右边界必须大于左边界",
                self.system_index
            )));
        }
        if self.first_note_x_sp < self.left_x_sp || self.last_note_right_x_sp > self.right_x_sp {
            return Err(LyricSpecError::InvalidParameter(format!(
                "谱行 {} 的音符边界超出谱行水平范围",
                self.system_index
            )));
        }
        if self.last_note_right_x_sp < self.first_note_x_sp {
            return Err(LyricSpecError::InvalidParameter(format!(
                "谱行 {} 的末音符右边界不得小于首音符位置",
                self.system_index
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricSyllableInput {
    pub syllable_id: u64,
    pub verse_index: u32,
    pub system_index: u32,
    pub bar_index: u32,
    pub onset_tick: u64,
    pub note_anchor_x_sp: f64,
    pub notehead_width_sp: f64,
    pub text: String,
    pub position: SyllablePosition,
    pub melisma_end_x_sp: Option<f64>,
    pub melisma_continues_next_system: bool,
    pub force_left_align: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedLyricSyllable {
    pub syllable_id: u64,
    pub verse_index: u32,
    pub system_index: u32,
    pub bar_index: u32,
    pub onset_tick: u64,
    pub text: String,
    pub position: SyllablePosition,
    pub alignment: SyllableAlignment,
    pub baseline_y_sp: f64,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub text_width_sp: f64,
    pub optical_center_x_sp: f64,
    pub anchor_x_sp: f64,
    pub horizontal_shift_sp: f64,
    pub required_col_left_clearance_sp: f64,
    pub required_col_right_clearance_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedHyphen {
    pub from_syllable_id: u64,
    pub to_syllable_id: u64,
    pub verse_index: u32,
    pub system_index: u32,
    pub center_x_sp: f64,
    pub baseline_y_sp: f64,
    pub length_sp: f64,
    pub thickness_sp: f64,
    pub is_cross_system_leading: bool,
    pub is_cross_system_trailing: bool,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedMelismaExtender {
    pub syllable_id: u64,
    pub verse_index: u32,
    pub system_index: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub thickness_sp: f64,
    pub end_kind: MelismaEndKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnWideningRequest {
    pub system_index: u32,
    pub verse_index: u32,
    pub syllable_id: u64,
    pub bar_index: u32,
    pub onset_tick: u64,
    pub extra_left_sp: f64,
    pub extra_right_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutReport {
    pub syllables: Vec<PlacedLyricSyllable>,
    pub hyphens: Vec<PlacedHyphen>,
    pub extenders: Vec<PlacedMelismaExtender>,
    pub widening_requests: Vec<ColumnWideningRequest>,
    pub system_verse_baselines: BTreeMap<(u32, u32), f64>,
    pub system_lowest_lyric_y: BTreeMap<u32, f64>,
    pub total_cross_system_hyphens: usize,
    pub total_cross_system_extenders: usize,
    pub min_observed_gap_sp: Option<f64>,
    pub max_horizontal_shift_sp: f64,
}

pub fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3040..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

pub fn is_leading_punctuation(ch: char) -> bool {
    matches!(
        ch,
        '(' | '[' | '{' | '"' | '\'' | '“' | '‘' | '（' | '【' | '「'
    )
}

pub fn is_trailing_punctuation(ch: char) -> bool {
    matches!(
        ch,
        ',' | '.'
            | ';'
            | ':'
            | '!'
            | '?'
            | ')'
            | ']'
            | '}'
            | '"'
            | '\''
            | '，'
            | '。'
            | '；'
            | '：'
            | '！'
            | '？'
            | '）'
            | '】'
            | '」'
            | '”'
            | '’'
    )
}

pub fn estimate_syllable_width_sp(text: &str, policy: &LyricLayoutPolicy) -> (f64, f64, f64) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return (0.0, 0.0, 0.0);
    }

    let char_width = |ch: char| -> f64 {
        if is_cjk_char(ch) {
            policy.cjk_char_width_sp
        } else if is_leading_punctuation(ch) || is_trailing_punctuation(ch) {
            policy.punctuation_char_width_sp
        } else if ch.is_whitespace() {
            policy.latin_char_width_sp * 0.45
        } else {
            policy.latin_char_width_sp
        }
    };

    let mut total_w = 0.0;
    for &ch in &chars {
        total_w += char_width(ch);
    }

    let mut leading_w = 0.0;
    for &ch in &chars {
        if is_leading_punctuation(ch) {
            leading_w += char_width(ch);
        } else {
            break;
        }
    }

    let mut trailing_w = 0.0;
    for &ch in chars.iter().rev() {
        if is_trailing_punctuation(ch) {
            trailing_w += char_width(ch);
        } else {
            break;
        }
    }

    if leading_w + trailing_w >= total_w {
        return (total_w, 0.0, 0.0);
    }

    (total_w, leading_w, trailing_w)
}

pub fn compute_verse_baselines(
    systems: &[SystemSpan],
    verse_indices: &BTreeSet<u32>,
    policy: &LyricLayoutPolicy,
) -> Result<BTreeMap<(u32, u32), f64>, LyricSpecError> {
    policy.validate()?;
    if verse_indices.len() > MAX_VERSES_LIMIT {
        return Err(LyricSpecError::CapacityExceeded(format!(
            "歌词段落数量 {} 超过上限 {}",
            verse_indices.len(),
            MAX_VERSES_LIMIT
        )));
    }
    let mut baselines = BTreeMap::new();
    for system in systems {
        system.validate()?;
        for (row, &verse_idx) in verse_indices.iter().enumerate() {
            let y = system.lowest_element_y_sp
                + policy.below_lowest_clearance_sp
                + row as f64 * policy.verse_baseline_spacing_sp;
            baselines.insert((system.system_index, verse_idx), y);
        }
    }
    Ok(baselines)
}

fn expects_hyphen_after(position: SyllablePosition) -> bool {
    matches!(position, SyllablePosition::Begin | SyllablePosition::Middle)
}

fn expects_hyphen_before(position: SyllablePosition) -> bool {
    matches!(position, SyllablePosition::Middle | SyllablePosition::End)
}

fn validate_inputs<'a>(
    systems: &'a [SystemSpan],
    syllables: &[LyricSyllableInput],
    policy: &LyricLayoutPolicy,
) -> Result<BTreeMap<u32, &'a SystemSpan>, LyricSpecError> {
    policy.validate()?;
    if systems.is_empty() {
        return Err(LyricSpecError::EmptyInput("谱行列表不能为空".to_string()));
    }
    if syllables.is_empty() {
        return Err(LyricSpecError::EmptyInput("音节列表不能为空".to_string()));
    }
    if systems.len() > MAX_SYSTEMS_LIMIT {
        return Err(LyricSpecError::CapacityExceeded(format!(
            "谱行数量 {} 超过上限 {}",
            systems.len(),
            MAX_SYSTEMS_LIMIT
        )));
    }
    if syllables.len() > MAX_SYLLABLES_LIMIT {
        return Err(LyricSpecError::CapacityExceeded(format!(
            "音节数量 {} 超过上限 {}",
            syllables.len(),
            MAX_SYLLABLES_LIMIT
        )));
    }

    let mut sys_map = BTreeMap::new();
    for sys in systems {
        sys.validate()?;
        if sys_map.insert(sys.system_index, sys).is_some() {
            return Err(LyricSpecError::InvalidParameter(format!(
                "谱行索引 {} 重复",
                sys.system_index
            )));
        }
    }

    let mut seen_ids = BTreeSet::new();
    for syl in syllables {
        if !seen_ids.insert(syl.syllable_id) {
            return Err(LyricSpecError::DuplicateSyllableId(syl.syllable_id));
        }
        let sys = sys_map
            .get(&syl.system_index)
            .ok_or(LyricSpecError::UnknownSystem(syl.system_index))?;
        if !syl.note_anchor_x_sp.is_finite() || !syl.notehead_width_sp.is_finite() {
            return Err(LyricSpecError::InvalidParameter(format!(
                "音节 {} 存在非有限几何坐标",
                syl.syllable_id
            )));
        }
        if syl.notehead_width_sp <= 0.0 {
            return Err(LyricSpecError::InvalidParameter(format!(
                "音节 {} 的符头宽度必须为正数",
                syl.syllable_id
            )));
        }
        if syl.text.trim().is_empty() {
            return Err(LyricSpecError::EmptyInput(format!(
                "音节 {} 文本不能为空",
                syl.syllable_id
            )));
        }
        if syl.note_anchor_x_sp < sys.left_x_sp || syl.note_anchor_x_sp > sys.right_x_sp {
            return Err(LyricSpecError::InvalidParameter(format!(
                "音节 {} 的锚点超出谱行 {} 水平范围",
                syl.syllable_id, syl.system_index
            )));
        }
        if let Some(end_x) = syl.melisma_end_x_sp {
            if !end_x.is_finite() {
                return Err(LyricSpecError::InvalidParameter(format!(
                    "音节 {} 的延长线终点非有限数值",
                    syl.syllable_id
                )));
            }
            if end_x < syl.note_anchor_x_sp {
                return Err(LyricSpecError::InvalidLinkChain(format!(
                    "音节 {} 的延长线终点早于音符锚点",
                    syl.syllable_id
                )));
            }
        }
        if syl.melisma_continues_next_system && syl.melisma_end_x_sp.is_some() {
            return Err(LyricSpecError::InvalidLinkChain(format!(
                "音节 {} 不能同时设置行内延长线终点与跨行续接",
                syl.syllable_id
            )));
        }
        if expects_hyphen_after(syl.position)
            && (syl.melisma_end_x_sp.is_some() || syl.melisma_continues_next_system)
        {
            return Err(LyricSpecError::InvalidLinkChain(format!(
                "音节 {} 为连字符前置音节，不能同时挂载延长线",
                syl.syllable_id
            )));
        }
    }

    Ok(sys_map)
}

pub fn layout_lyrics(
    systems: &[SystemSpan],
    syllables: &[LyricSyllableInput],
    policy: &LyricLayoutPolicy,
) -> Result<LyricLayoutReport, LyricSpecError> {
    let sys_map = validate_inputs(systems, syllables, policy)?;

    let mut verse_indices = BTreeSet::new();
    let mut by_verse: BTreeMap<u32, Vec<&LyricSyllableInput>> = BTreeMap::new();
    for syl in syllables {
        verse_indices.insert(syl.verse_index);
        by_verse.entry(syl.verse_index).or_default().push(syl);
    }

    let baselines = compute_verse_baselines(systems, &verse_indices, policy)?;
    let mut placed_all: Vec<PlacedLyricSyllable> = Vec::with_capacity(syllables.len());
    let mut hyphens: Vec<PlacedHyphen> = Vec::new();
    let mut extenders: Vec<PlacedMelismaExtender> = Vec::new();
    let mut widening_requests: Vec<ColumnWideningRequest> = Vec::new();
    let mut system_lowest_lyric_y: BTreeMap<u32, f64> = BTreeMap::new();
    let mut total_cross_system_hyphens = 0usize;
    let mut total_cross_system_extenders = 0usize;
    let mut min_observed_gap_sp: Option<f64> = None;
    let mut max_horizontal_shift_sp = 0.0f64;

    for (&verse_idx, verse_items) in &mut by_verse {
        verse_items.sort_by(|a, b| {
            a.system_index
                .cmp(&b.system_index)
                .then_with(|| a.bar_index.cmp(&b.bar_index))
                .then_with(|| a.onset_tick.cmp(&b.onset_tick))
                .then_with(|| a.syllable_id.cmp(&b.syllable_id))
        });

        for pair in verse_items.windows(2) {
            let prev = pair[0];
            let next = pair[1];
            if expects_hyphen_after(prev.position) && !expects_hyphen_before(next.position) {
                return Err(LyricSpecError::InvalidLinkChain(format!(
                    "第 {verse_idx} 段音节 {} 缺少后续连字符目标音节",
                    prev.syllable_id
                )));
            }
            if !expects_hyphen_after(prev.position) && expects_hyphen_before(next.position) {
                return Err(LyricSpecError::InvalidLinkChain(format!(
                    "第 {verse_idx} 段音节 {} 缺少前置连字符来源音节",
                    next.syllable_id
                )));
            }
        }
        if let Some(last) = verse_items.last()
            && expects_hyphen_after(last.position)
        {
            return Err(LyricSpecError::InvalidLinkChain(format!(
                "第 {verse_idx} 段末尾音节 {} 悬空等待连字符续接",
                last.syllable_id
            )));
        }
        if let Some(first) = verse_items.first()
            && expects_hyphen_before(first.position)
        {
            return Err(LyricSpecError::InvalidLinkChain(format!(
                "第 {verse_idx} 段起始音节 {} 缺少前置连字符音节",
                first.syllable_id
            )));
        }

        let mut by_system: BTreeMap<u32, Vec<&LyricSyllableInput>> = BTreeMap::new();
        for &syl in verse_items.iter() {
            by_system.entry(syl.system_index).or_default().push(syl);
        }

        let mut placed_by_id: BTreeMap<u64, PlacedLyricSyllable> = BTreeMap::new();
        let mut system_last_placed: BTreeMap<u32, PlacedLyricSyllable> = BTreeMap::new();
        let mut system_first_placed: BTreeMap<u32, PlacedLyricSyllable> = BTreeMap::new();

        for (&sys_idx, sys_items) in &by_system {
            let sys = sys_map
                .get(&sys_idx)
                .ok_or(LyricSpecError::UnknownSystem(sys_idx))?;
            let baseline_y = baselines
                .get(&(sys_idx, verse_idx))
                .copied()
                .ok_or(LyricSpecError::UnknownSystem(sys_idx))?;
            let lowest_entry = system_lowest_lyric_y.entry(sys_idx).or_insert(baseline_y);
            if baseline_y > *lowest_entry {
                *lowest_entry = baseline_y;
            }

            let mut prev_right = f64::NEG_INFINITY;
            let mut prev_needed_hyphen = false;

            for &syl in sys_items {
                let (text_w, lead_punct_w, trail_punct_w) =
                    estimate_syllable_width_sp(&syl.text, policy);
                let use_left_align = syl.force_left_align
                    || syl.melisma_end_x_sp.is_some()
                    || syl.melisma_continues_next_system;

                let (ideal_left, alignment, optical_center_x) = if use_left_align {
                    let left = syl.note_anchor_x_sp - syl.notehead_width_sp * 0.5;
                    (left, SyllableAlignment::LeftAligned, left + text_w * 0.5)
                } else if policy.enable_punctuation_optical_center
                    && (lead_punct_w > 0.0 || trail_punct_w > 0.0)
                {
                    let optical_w =
                        text_w - (lead_punct_w + trail_punct_w) * OPTICAL_PUNCT_DISCOUNT;
                    let left = syl.note_anchor_x_sp - optical_w * 0.5;
                    (
                        left,
                        SyllableAlignment::PunctuationOffsetCenter,
                        syl.note_anchor_x_sp,
                    )
                } else {
                    let left = syl.note_anchor_x_sp - text_w * 0.5;
                    (left, SyllableAlignment::Centered, syl.note_anchor_x_sp)
                };

                let required_gap = if prev_needed_hyphen {
                    policy.hyphen_min_gap_sp
                } else {
                    policy.min_gap_sp
                };

                let mut left_x = ideal_left;
                if prev_right.is_finite() {
                    let min_allowed_left = prev_right + required_gap;
                    if left_x < min_allowed_left {
                        left_x = min_allowed_left;
                    }
                    let observed = left_x - prev_right;
                    min_observed_gap_sp = Some(match min_observed_gap_sp {
                        Some(curr) => curr.min(observed),
                        None => observed,
                    });
                }

                let shift = left_x - ideal_left;
                if shift.abs() > max_horizontal_shift_sp {
                    max_horizontal_shift_sp = shift.abs();
                }

                let right_x = left_x + text_w;
                let extra_left = (ideal_left - sys.left_x_sp).min(0.0).abs();
                let extra_right = (right_x - sys.right_x_sp).max(0.0) + shift.max(0.0);

                if policy.enforce_column_widening
                    && (extra_left > EPSILON_SP || extra_right > EPSILON_SP)
                {
                    widening_requests.push(ColumnWideningRequest {
                        system_index: sys_idx,
                        verse_index: verse_idx,
                        syllable_id: syl.syllable_id,
                        bar_index: syl.bar_index,
                        onset_tick: syl.onset_tick,
                        extra_left_sp: extra_left,
                        extra_right_sp: extra_right,
                    });
                }

                let placed = PlacedLyricSyllable {
                    syllable_id: syl.syllable_id,
                    verse_index: verse_idx,
                    system_index: sys_idx,
                    bar_index: syl.bar_index,
                    onset_tick: syl.onset_tick,
                    text: syl.text.clone(),
                    position: syl.position,
                    alignment,
                    baseline_y_sp: baseline_y,
                    left_x_sp: left_x,
                    right_x_sp: right_x,
                    text_width_sp: text_w,
                    optical_center_x_sp: optical_center_x + shift,
                    anchor_x_sp: syl.note_anchor_x_sp,
                    horizontal_shift_sp: shift,
                    required_col_left_clearance_sp: (syl.note_anchor_x_sp - left_x).max(0.0)
                        + policy.min_gap_sp * 0.5,
                    required_col_right_clearance_sp: (right_x - syl.note_anchor_x_sp).max(0.0)
                        + if expects_hyphen_after(syl.position) {
                            policy.hyphen_min_gap_sp * 0.5
                        } else {
                            policy.min_gap_sp * 0.5
                        },
                };

                if !system_first_placed.contains_key(&sys_idx) {
                    system_first_placed.insert(sys_idx, placed.clone());
                }
                system_last_placed.insert(sys_idx, placed.clone());
                placed_by_id.insert(placed.syllable_id, placed.clone());
                placed_all.push(placed);

                prev_right = right_x;
                prev_needed_hyphen = expects_hyphen_after(syl.position);

                if syl.melisma_continues_next_system {
                    let start_x = right_x + policy.melisma_start_gap_sp;
                    let end_x = (sys.right_x_sp + SYSTEM_BREAK_EXTENDER_PAD_SP)
                        .max(start_x + policy.melisma_min_length_sp);
                    extenders.push(PlacedMelismaExtender {
                        syllable_id: syl.syllable_id,
                        verse_index: verse_idx,
                        system_index: sys_idx,
                        start_x_sp: start_x,
                        end_x_sp: end_x,
                        baseline_y_sp: baseline_y + MELISMA_VERTICAL_OFFSET_SP,
                        thickness_sp: policy.melisma_thickness_sp,
                        end_kind: MelismaEndKind::SystemBreakOpen,
                    });
                    total_cross_system_extenders += 1;
                } else if let Some(target_end_x) = syl.melisma_end_x_sp {
                    let start_x = right_x + policy.melisma_start_gap_sp;
                    let clamped_end = target_end_x - policy.melisma_end_pad_sp;
                    let barline_limit = sys.right_x_sp - policy.melisma_end_pad_sp;
                    let (final_end_x, end_kind) = if clamped_end > barline_limit {
                        (barline_limit, MelismaEndKind::BarlineClamped)
                    } else {
                        (clamped_end, MelismaEndKind::Standard)
                    };
                    if final_end_x - start_x >= policy.melisma_min_length_sp - EPSILON_SP {
                        extenders.push(PlacedMelismaExtender {
                            syllable_id: syl.syllable_id,
                            verse_index: verse_idx,
                            system_index: sys_idx,
                            start_x_sp: start_x,
                            end_x_sp: final_end_x,
                            baseline_y_sp: baseline_y + MELISMA_VERTICAL_OFFSET_SP,
                            thickness_sp: policy.melisma_thickness_sp,
                            end_kind,
                        });
                    }
                }
            }
        }

        for pair in verse_items.windows(2) {
            let prev_in = pair[0];
            let next_in = pair[1];
            if !expects_hyphen_after(prev_in.position) {
                continue;
            }
            let prev = placed_by_id
                .get(&prev_in.syllable_id)
                .ok_or_else(|| LyricSpecError::InvalidLinkChain("前置音节缺失".to_string()))?;
            let next = placed_by_id
                .get(&next_in.syllable_id)
                .ok_or_else(|| LyricSpecError::InvalidLinkChain("后置音节缺失".to_string()))?;

            if prev.system_index == next.system_index {
                let gap = next.left_x_sp - prev.right_x_sp;
                let hyphen_y = prev.baseline_y_sp - policy.line_height_sp * HYPHEN_VERTICAL_RATIO;
                let raw_count = (gap / policy.hyphen_max_spacing_sp).floor() as u32;
                let count = raw_count.max(1);
                for k in 0..count {
                    let frac = (k as f64 + 1.0) / (count as f64 + 1.0);
                    let cx = prev.right_x_sp + gap * frac;
                    hyphens.push(PlacedHyphen {
                        from_syllable_id: prev.syllable_id,
                        to_syllable_id: next.syllable_id,
                        verse_index: verse_idx,
                        system_index: prev.system_index,
                        center_x_sp: cx,
                        baseline_y_sp: hyphen_y,
                        length_sp: policy.hyphen_length_sp,
                        thickness_sp: policy.hyphen_thickness_sp,
                        is_cross_system_leading: false,
                        is_cross_system_trailing: false,
                        count,
                    });
                }
            } else {
                let prev_sys = sys_map
                    .get(&prev.system_index)
                    .ok_or(LyricSpecError::UnknownSystem(prev.system_index))?;
                let next_sys = sys_map
                    .get(&next.system_index)
                    .ok_or(LyricSpecError::UnknownSystem(next.system_index))?;
                let prev_y = prev.baseline_y_sp - policy.line_height_sp * HYPHEN_VERTICAL_RATIO;
                let next_y = next.baseline_y_sp - policy.line_height_sp * HYPHEN_VERTICAL_RATIO;

                if matches!(
                    policy.system_break_policy,
                    HyphenBreakPolicy::RepeatAtNextSystemStart | HyphenBreakPolicy::TrailingOnly
                ) {
                    let tail_x = (prev.right_x_sp + SYSTEM_BREAK_HYPHEN_PAD_SP)
                        .min(prev_sys.right_x_sp + SYSTEM_BREAK_HYPHEN_PAD_SP);
                    hyphens.push(PlacedHyphen {
                        from_syllable_id: prev.syllable_id,
                        to_syllable_id: next.syllable_id,
                        verse_index: verse_idx,
                        system_index: prev.system_index,
                        center_x_sp: tail_x,
                        baseline_y_sp: prev_y,
                        length_sp: policy.hyphen_length_sp,
                        thickness_sp: policy.hyphen_thickness_sp,
                        is_cross_system_leading: false,
                        is_cross_system_trailing: true,
                        count: 1,
                    });
                }

                if matches!(
                    policy.system_break_policy,
                    HyphenBreakPolicy::RepeatAtNextSystemStart | HyphenBreakPolicy::LeadingOnly
                ) {
                    let lead_x = (next.left_x_sp - SYSTEM_BREAK_HYPHEN_PAD_SP)
                        .max(next_sys.left_x_sp - SYSTEM_BREAK_HYPHEN_PAD_SP);
                    hyphens.push(PlacedHyphen {
                        from_syllable_id: prev.syllable_id,
                        to_syllable_id: next.syllable_id,
                        verse_index: verse_idx,
                        system_index: next.system_index,
                        center_x_sp: lead_x,
                        baseline_y_sp: next_y,
                        length_sp: policy.hyphen_length_sp,
                        thickness_sp: policy.hyphen_thickness_sp,
                        is_cross_system_leading: true,
                        is_cross_system_trailing: false,
                        count: 1,
                    });
                }

                total_cross_system_hyphens += 1;
            }
        }

        let _ = (system_first_placed, system_last_placed);
    }

    let report = LyricLayoutReport {
        syllables: placed_all,
        hyphens,
        extenders,
        widening_requests,
        system_verse_baselines: baselines,
        system_lowest_lyric_y,
        total_cross_system_hyphens,
        total_cross_system_extenders,
        min_observed_gap_sp,
        max_horizontal_shift_sp,
    };

    verify_layout_invariants(&report, policy)?;
    Ok(report)
}

pub fn verify_layout_invariants(
    report: &LyricLayoutReport,
    policy: &LyricLayoutPolicy,
) -> Result<(), LyricSpecError> {
    let mut grouped: BTreeMap<(u32, u32), Vec<&PlacedLyricSyllable>> = BTreeMap::new();
    for syl in &report.syllables {
        grouped
            .entry((syl.system_index, syl.verse_index))
            .or_default()
            .push(syl);
    }

    for ((sys_idx, verse_idx), items) in &mut grouped {
        items.sort_by(|a, b| {
            a.left_x_sp
                .total_cmp(&b.left_x_sp)
                .then_with(|| a.syllable_id.cmp(&b.syllable_id))
        });
        for pair in items.windows(2) {
            let prev = pair[0];
            let next = pair[1];
            let required = if expects_hyphen_after(prev.position) {
                policy.hyphen_min_gap_sp
            } else {
                policy.min_gap_sp
            };
            let gap = next.left_x_sp - prev.right_x_sp;
            if gap + EPSILON_SP < required {
                return Err(LyricSpecError::GeometryCollision(format!(
                    "谱行 {sys_idx} 第 {verse_idx} 段音节 {} 与 {} 间距 {gap:.3} sp 小于要求 {required:.3} sp",
                    prev.syllable_id, next.syllable_id
                )));
            }
        }
    }

    for ext in &report.extenders {
        if ext.end_x_sp <= ext.start_x_sp {
            return Err(LyricSpecError::InvalidLinkChain(format!(
                "音节 {} 的延长线终点必须大于起点",
                ext.syllable_id
            )));
        }
    }

    Ok(())
}

pub fn format_report_summary_zh(report: &LyricLayoutReport) -> String {
    let min_gap = match report.min_observed_gap_sp {
        Some(gap) => format!("{gap:.2} sp"),
        None => "无相邻音节".to_string(),
    };
    format!(
        "歌词排版完成：音节 {} 个，连字符 {} 个（跨行 {} 处），延长线 {} 条（跨行 {} 条），最小间距 {}，最大水平偏移 {:.2} sp。",
        report.syllables.len(),
        report.hyphens.len(),
        report.total_cross_system_hyphens,
        report.extenders.len(),
        report.total_cross_system_extenders,
        min_gap,
        report.max_horizontal_shift_sp
    )
}

#[cfg(test)]
mod tests;
