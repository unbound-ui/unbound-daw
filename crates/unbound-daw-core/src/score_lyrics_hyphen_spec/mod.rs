use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const DEFAULT_MIN_SYLLABLE_GAP_SP: f64 = 0.25;
pub const DEFAULT_VERSE_LINE_HEIGHT_SP: f64 = 2.1;
pub const DEFAULT_STAFF_CLEARANCE_SP: f64 = 1.4;
pub const DEFAULT_FONT_SIZE_SP: f64 = 1.15;
pub const DEFAULT_HYPHEN_MIN_GAP_SP: f64 = 0.35;
pub const DEFAULT_HYPHEN_MAX_SPACING_SP: f64 = 4.5;
pub const DEFAULT_HYPHEN_GLYPH_WIDTH_SP: f64 = 0.42;
pub const DEFAULT_EXTENDER_MIN_LEN_SP: f64 = 0.6;
pub const DEFAULT_EXTENDER_THICKNESS_SP: f64 = 0.08;
pub const DEFAULT_SYSTEM_MARGIN_RIGHT_SP: f64 = 0.6;
pub const DEFAULT_SYSTEM_CONTENT_LEFT_SP: f64 = 2.5;
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricsHyphenError {
    InvalidConfig(String),
    InvalidCoordinate(String),
    EmptyInput(String),
    DuplicateNoteAnchor(String),
    InvalidSyllableSequence(String),
    JsonFormat(String),
    NumericOverflow(String),
}

impl fmt::Display for LyricsHyphenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "排版配置无效：{}", msg),
            Self::InvalidCoordinate(msg) => write!(f, "坐标参数无效：{}", msg),
            Self::EmptyInput(msg) => write!(f, "输入数据为空：{}", msg),
            Self::DuplicateNoteAnchor(msg) => write!(f, "音符锚点重复：{}", msg),
            Self::InvalidSyllableSequence(msg) => write!(f, "音节序列无效：{}", msg),
            Self::JsonFormat(msg) => write!(f, "JSON 格式错误：{}", msg),
            Self::NumericOverflow(msg) => write!(f, "数值超出允许范围：{}", msg),
        }
    }
}

impl std::error::Error for LyricsHyphenError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyllablePosition {
    Single,
    Begin,
    Middle,
    End,
}

impl SyllablePosition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Begin => "begin",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }

    pub fn parse(value: &str) -> Result<Self, LyricsHyphenError> {
        match value {
            "single" => Ok(Self::Single),
            "begin" => Ok(Self::Begin),
            "middle" => Ok(Self::Middle),
            "end" => Ok(Self::End),
            other => Err(LyricsHyphenError::JsonFormat(format!(
                "未知音节位置标识：{}",
                other
            ))),
        }
    }

    pub fn requires_trailing_hyphen(self) -> bool {
        matches!(self, Self::Begin | Self::Middle)
    }

    pub fn allows_extender(self) -> bool {
        matches!(self, Self::Single | Self::End)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LyricStyle {
    Normal,
    Chorus,
    Translation,
    Cue,
}

impl LyricStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Chorus => "chorus",
            Self::Translation => "translation",
            Self::Cue => "cue",
        }
    }

    pub fn parse(value: &str) -> Result<Self, LyricsHyphenError> {
        match value {
            "normal" => Ok(Self::Normal),
            "chorus" => Ok(Self::Chorus),
            "translation" => Ok(Self::Translation),
            "cue" => Ok(Self::Cue),
            other => Err(LyricsHyphenError::JsonFormat(format!(
                "未知歌词样式标识：{}",
                other
            ))),
        }
    }

    pub fn width_factor(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Chorus => 1.04,
            Self::Translation => 0.92,
            Self::Cue => 0.88,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    pub fn parse(value: &str) -> Result<Self, LyricsHyphenError> {
        match value {
            "info" => Ok(Self::Info),
            "warning" => Ok(Self::Warning),
            "error" => Ok(Self::Error),
            other => Err(LyricsHyphenError::JsonFormat(format!(
                "未知审计级别标识：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsLayoutConfig {
    pub font_size_sp: f64,
    pub min_syllable_gap_sp: f64,
    pub verse_line_height_sp: f64,
    pub staff_clearance_sp: f64,
    pub hyphen_min_gap_sp: f64,
    pub hyphen_max_spacing_sp: f64,
    pub hyphen_glyph_width_sp: f64,
    pub extender_min_len_sp: f64,
    pub extender_thickness_sp: f64,
    pub system_margin_right_sp: f64,
    pub system_content_left_sp: f64,
}

impl Default for LyricsLayoutConfig {
    fn default() -> Self {
        Self {
            font_size_sp: DEFAULT_FONT_SIZE_SP,
            min_syllable_gap_sp: DEFAULT_MIN_SYLLABLE_GAP_SP,
            verse_line_height_sp: DEFAULT_VERSE_LINE_HEIGHT_SP,
            staff_clearance_sp: DEFAULT_STAFF_CLEARANCE_SP,
            hyphen_min_gap_sp: DEFAULT_HYPHEN_MIN_GAP_SP,
            hyphen_max_spacing_sp: DEFAULT_HYPHEN_MAX_SPACING_SP,
            hyphen_glyph_width_sp: DEFAULT_HYPHEN_GLYPH_WIDTH_SP,
            extender_min_len_sp: DEFAULT_EXTENDER_MIN_LEN_SP,
            extender_thickness_sp: DEFAULT_EXTENDER_THICKNESS_SP,
            system_margin_right_sp: DEFAULT_SYSTEM_MARGIN_RIGHT_SP,
            system_content_left_sp: DEFAULT_SYSTEM_CONTENT_LEFT_SP,
        }
    }
}

impl LyricsLayoutConfig {
    pub fn validate(&self) -> Result<(), LyricsHyphenError> {
        check_positive("字体大小", self.font_size_sp)?;
        check_non_negative("最小音节间距", self.min_syllable_gap_sp)?;
        check_positive("多段歌词行高", self.verse_line_height_sp)?;
        check_non_negative("谱表下方净空", self.staff_clearance_sp)?;
        check_non_negative("连字符最小间距", self.hyphen_min_gap_sp)?;
        check_positive("连字符最大间距", self.hyphen_max_spacing_sp)?;
        check_positive("连字符字形宽度", self.hyphen_glyph_width_sp)?;
        check_non_negative("延音线最小长度", self.extender_min_len_sp)?;
        check_positive("延音线线宽", self.extender_thickness_sp)?;
        check_non_negative("行尾连字符外延", self.system_margin_right_sp)?;
        check_non_negative("新行歌词起始偏移", self.system_content_left_sp)?;
        if self.hyphen_max_spacing_sp < self.hyphen_min_gap_sp {
            return Err(LyricsHyphenError::InvalidConfig(
                "连字符最大间距不能小于最小间距".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSyllable {
    pub text: String,
    pub position: SyllablePosition,
    pub has_elision: bool,
    pub is_cjk: bool,
    pub trailing_extender: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemBounds {
    pub system_index: u32,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub staff_bottom_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricAnchor {
    pub note_id: u64,
    pub bar_index: u32,
    pub system_index: u32,
    pub x_sp: f64,
    pub notehead_width_sp: f64,
    pub text: String,
    pub position: SyllablePosition,
    pub style: LyricStyle,
    pub extender_end_x_sp: Option<f64>,
    pub extender_end_system_index: Option<u32>,
    pub has_elision: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsVerseInput {
    pub voice_id: u8,
    pub verse_index: u8,
    pub style: LyricStyle,
    pub anchors: Vec<LyricAnchor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsLayoutRequest {
    pub schema_version: u32,
    pub config: LyricsLayoutConfig,
    pub systems: Vec<SystemBounds>,
    pub verses: Vec<LyricsVerseInput>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedSyllable {
    pub voice_id: u8,
    pub verse_index: u8,
    pub note_id: u64,
    pub bar_index: u32,
    pub system_index: u32,
    pub text: String,
    pub position: SyllablePosition,
    pub style: LyricStyle,
    pub anchor_x_sp: f64,
    pub center_x_sp: f64,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub baseline_y_sp: f64,
    pub width_sp: f64,
    pub pushed_delta_sp: f64,
    pub has_elision: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HyphenSegment {
    pub voice_id: u8,
    pub verse_index: u8,
    pub from_note_id: u64,
    pub to_note_id: u64,
    pub system_index: u32,
    pub bar_index: u32,
    pub x_sp: f64,
    pub baseline_y_sp: f64,
    pub width_sp: f64,
    pub is_cross_bar: bool,
    pub is_system_break: bool,
    pub is_leading_courtesy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtenderSegment {
    pub voice_id: u8,
    pub verse_index: u8,
    pub note_id: u64,
    pub system_index: u32,
    pub bar_index: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub thickness_sp: f64,
    pub is_system_break: bool,
    pub is_continuation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnExpansion {
    pub system_index: u32,
    pub bar_index: u32,
    pub note_id: u64,
    pub extra_width_sp: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsAuditIssue {
    pub severity: AuditSeverity,
    pub code: String,
    pub voice_id: u8,
    pub verse_index: u8,
    pub system_index: u32,
    pub bar_index: u32,
    pub note_id: u64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsAuditReport {
    pub total_syllables: usize,
    pub total_hyphens: usize,
    pub total_extenders: usize,
    pub cross_bar_hyphens: usize,
    pub system_break_hyphens: usize,
    pub system_break_extenders: usize,
    pub collision_push_count: usize,
    pub max_push_delta_sp: f64,
    pub total_overlap_resolved_sp: f64,
    pub dangling_hyphen_count: usize,
    pub over_max_gap_count: usize,
    pub issues: Vec<LyricsAuditIssue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsLayoutPlan {
    pub schema_version: u32,
    pub config: LyricsLayoutConfig,
    pub syllables: Vec<PlacedSyllable>,
    pub hyphens: Vec<HyphenSegment>,
    pub extenders: Vec<ExtenderSegment>,
    pub column_expansions: Vec<ColumnExpansion>,
    pub audit: LyricsAuditReport,
}

fn check_finite(label: &str, value: f64) -> Result<f64, LyricsHyphenError> {
    if !value.is_finite() {
        return Err(LyricsHyphenError::NumericOverflow(format!(
            "{}不是有限浮点数",
            label
        )));
    }
    Ok(if value == 0.0 { 0.0 } else { value })
}

fn check_positive(label: &str, value: f64) -> Result<f64, LyricsHyphenError> {
    let clean = check_finite(label, value)?;
    if clean <= 0.0 {
        return Err(LyricsHyphenError::InvalidConfig(format!(
            "{}必须大于零",
            label
        )));
    }
    Ok(clean)
}

fn check_non_negative(label: &str, value: f64) -> Result<f64, LyricsHyphenError> {
    let clean = check_finite(label, value)?;
    if clean < 0.0 {
        return Err(LyricsHyphenError::InvalidConfig(format!(
            "{}不能为负数",
            label
        )));
    }
    Ok(clean)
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

pub fn is_fullwidth_punct(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3000..=0x303F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6
    )
}

fn is_combining_mark(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
    )
}

pub fn estimate_text_width_sp(text: &str, font_size_sp: f64) -> f64 {
    if text.is_empty() || !font_size_sp.is_finite() || font_size_sp <= 0.0 {
        return 0.0;
    }
    let mut total = 0.0_f64;
    for ch in text.chars() {
        if is_combining_mark(ch) {
            continue;
        }
        let advance = if is_cjk_char(ch) || is_fullwidth_punct(ch) {
            1.02
        } else if ch == ' ' {
            0.28
        } else if matches!(
            ch,
            'i' | 'l' | 'I' | 'j' | '!' | '.' | ',' | ':' | ';' | '\'' | '`'
        ) {
            0.27
        } else if matches!(
            ch,
            'f' | 'r' | 't' | '-' | '–' | '—' | '(' | ')' | '[' | ']'
        ) {
            0.34
        } else if matches!(ch, 'm' | 'w' | 'M' | 'W' | '‿') {
            0.84
        } else if ch.is_ascii_uppercase() {
            0.68
        } else if ch.is_ascii_digit() {
            0.56
        } else if ch.is_ascii_lowercase() {
            0.52
        } else if ch == '_' {
            0.5
        } else {
            0.58
        };
        total += advance;
    }
    total * font_size_sp
}

pub fn split_utf8_lyrics(input: &str) -> Vec<ParsedSyllable> {
    let mut result = Vec::new();
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return result;
    }

    for word in trimmed.split_whitespace() {
        let mut word_parts = Vec::new();
        let mut current = String::new();
        let mut has_elision = false;
        let mut trailing_extender = false;
        let mut saw_hyphen = false;

        let chars: Vec<char> = word.chars().collect();
        let mut idx = 0;
        while idx < chars.len() {
            let ch = chars[idx];
            if ch == '-' || ch == '–' {
                if !current.is_empty() {
                    word_parts.push((std::mem::take(&mut current), has_elision, false, true));
                    has_elision = false;
                    saw_hyphen = true;
                }
                idx += 1;
                continue;
            }
            if ch == '_' {
                if !current.is_empty() {
                    trailing_extender = true;
                }
                idx += 1;
                continue;
            }
            if ch == '‿' {
                has_elision = true;
                current.push(ch);
                idx += 1;
                continue;
            }
            if is_cjk_char(ch) {
                if !current.is_empty() {
                    word_parts.push((
                        std::mem::take(&mut current),
                        has_elision,
                        trailing_extender,
                        false,
                    ));
                    has_elision = false;
                    trailing_extender = false;
                }
                let mut cjk_syl = String::new();
                cjk_syl.push(ch);
                idx += 1;
                while idx < chars.len() && is_fullwidth_punct(chars[idx]) {
                    cjk_syl.push(chars[idx]);
                    idx += 1;
                }
                let mut next_extender = false;
                if idx < chars.len() && chars[idx] == '_' {
                    next_extender = true;
                    idx += 1;
                }
                word_parts.push((cjk_syl, false, next_extender, false));
                continue;
            }
            current.push(ch);
            idx += 1;
        }
        if !current.is_empty() {
            word_parts.push((current, has_elision, trailing_extender, false));
        }

        let part_count = word_parts.len();
        for (p_idx, (text, elision, ext, forced_hyphen_after)) in word_parts.into_iter().enumerate()
        {
            let is_cjk = text.chars().any(is_cjk_char);
            let position = if !saw_hyphen && !forced_hyphen_after {
                SyllablePosition::Single
            } else if part_count == 1 {
                if forced_hyphen_after {
                    SyllablePosition::Begin
                } else {
                    SyllablePosition::Single
                }
            } else if p_idx == 0 {
                SyllablePosition::Begin
            } else if p_idx + 1 == part_count {
                if forced_hyphen_after {
                    SyllablePosition::Middle
                } else {
                    SyllablePosition::End
                }
            } else {
                SyllablePosition::Middle
            };

            result.push(ParsedSyllable {
                text,
                position,
                has_elision: elision,
                is_cjk,
                trailing_extender: ext,
            });
        }
    }

    result
}

pub fn layout_lyrics(request: &LyricsLayoutRequest) -> Result<LyricsLayoutPlan, LyricsHyphenError> {
    if request.schema_version != SCHEMA_VERSION {
        return Err(LyricsHyphenError::InvalidConfig(format!(
            "不支持的模式版本号：{}",
            request.schema_version
        )));
    }
    request.config.validate()?;
    if request.systems.is_empty() {
        return Err(LyricsHyphenError::EmptyInput(
            "至少需要定义一个谱行边界".to_string(),
        ));
    }

    let mut system_map: BTreeMap<u32, SystemBounds> = BTreeMap::new();
    for sys in &request.systems {
        check_finite("谱行左边界", sys.left_x_sp)?;
        check_finite("谱行右边界", sys.right_x_sp)?;
        check_finite("谱行底线纵坐标", sys.staff_bottom_y_sp)?;
        if sys.right_x_sp <= sys.left_x_sp {
            return Err(LyricsHyphenError::InvalidCoordinate(format!(
                "谱行 {} 的右边界必须大于左边界",
                sys.system_index
            )));
        }
        if system_map.contains_key(&sys.system_index) {
            return Err(LyricsHyphenError::InvalidCoordinate(format!(
                "谱行 {} 重复定义",
                sys.system_index
            )));
        }
        system_map.insert(sys.system_index, sys.clone());
    }

    let mut sorted_verses: Vec<&LyricsVerseInput> = request.verses.iter().collect();
    sorted_verses.sort_by_key(|v| (v.voice_id, v.verse_index));

    let mut verse_rank_map: BTreeMap<(u32, u8, u8), usize> = BTreeMap::new();
    let mut voice_verse_keys: BTreeSet<(u8, u8)> = BTreeSet::new();
    for verse in &sorted_verses {
        voice_verse_keys.insert((verse.voice_id, verse.verse_index));
    }
    for sys_idx in system_map.keys() {
        for (rank, (voice_id, verse_index)) in voice_verse_keys.iter().enumerate() {
            verse_rank_map.insert((*sys_idx, *voice_id, *verse_index), rank);
        }
    }

    let mut placed_syllables: Vec<PlacedSyllable> = Vec::new();
    let mut hyphens: Vec<HyphenSegment> = Vec::new();
    let mut extenders: Vec<ExtenderSegment> = Vec::new();
    let mut column_extra_map: BTreeMap<(u32, u32, u64), f64> = BTreeMap::new();
    let mut issues: Vec<LyricsAuditIssue> = Vec::new();

    let mut cross_bar_hyphens = 0usize;
    let mut system_break_hyphens = 0usize;
    let mut system_break_extenders = 0usize;
    let mut collision_push_count = 0usize;
    let mut max_push_delta_sp = 0.0_f64;
    let mut total_overlap_resolved_sp = 0.0_f64;
    let mut dangling_hyphen_count = 0usize;
    let mut over_max_gap_count = 0usize;

    for verse in sorted_verses {
        if verse.anchors.is_empty() {
            continue;
        }
        let mut seen_notes: BTreeSet<u64> = BTreeSet::new();
        let mut anchors: Vec<&LyricAnchor> = Vec::with_capacity(verse.anchors.len());
        for anchor in &verse.anchors {
            check_finite("音符横坐标", anchor.x_sp)?;
            check_non_negative("符头宽度", anchor.notehead_width_sp)?;
            if !system_map.contains_key(&anchor.system_index) {
                return Err(LyricsHyphenError::InvalidCoordinate(format!(
                    "音符 {} 引用的谱行 {} 不存在",
                    anchor.note_id, anchor.system_index
                )));
            }
            if !seen_notes.insert(anchor.note_id) {
                return Err(LyricsHyphenError::DuplicateNoteAnchor(format!(
                    "声部 {} 第 {} 段存在重复音符锚点 {}",
                    verse.voice_id, verse.verse_index, anchor.note_id
                )));
            }
            if let Some(end_x) = anchor.extender_end_x_sp {
                check_finite("延音线终点横坐标", end_x)?;
            }
            if let Some(end_sys) = anchor.extender_end_system_index
                && !system_map.contains_key(&end_sys)
            {
                return Err(LyricsHyphenError::InvalidCoordinate(format!(
                    "音符 {} 的延音线终点谱行 {} 不存在",
                    anchor.note_id, end_sys
                )));
            }
            anchors.push(anchor);
        }

        anchors.sort_by(|a, b| {
            (a.system_index, a.bar_index)
                .cmp(&(b.system_index, b.bar_index))
                .then_with(|| a.x_sp.total_cmp(&b.x_sp))
                .then_with(|| a.note_id.cmp(&b.note_id))
        });

        let mut placed_for_verse: Vec<PlacedSyllable> = Vec::with_capacity(anchors.len());
        let mut last_right_by_system: BTreeMap<u32, f64> = BTreeMap::new();

        for anchor in &anchors {
            let sys = match system_map.get(&anchor.system_index) {
                Some(s) => s,
                None => {
                    return Err(LyricsHyphenError::InvalidCoordinate(format!(
                        "谱行 {} 不存在",
                        anchor.system_index
                    )));
                }
            };
            let rank = verse_rank_map
                .get(&(anchor.system_index, verse.voice_id, verse.verse_index))
                .copied()
                .unwrap_or(0);
            let baseline_y_sp = sys.staff_bottom_y_sp
                + request.config.staff_clearance_sp
                + (rank as f64) * request.config.verse_line_height_sp;

            let font_size = request.config.font_size_sp * anchor.style.width_factor();
            let width_sp = estimate_text_width_sp(&anchor.text, font_size);
            let half_w = width_sp * 0.5;
            let raw_center = anchor.x_sp;
            let mut left_x = raw_center - half_w;
            let mut right_x = raw_center + half_w;
            let mut pushed_delta = 0.0_f64;

            if let Some(prev_right) = last_right_by_system.get(&anchor.system_index) {
                let min_allowed_left = *prev_right + request.config.min_syllable_gap_sp;
                if left_x < min_allowed_left {
                    pushed_delta = min_allowed_left - left_x;
                    left_x = min_allowed_left;
                    right_x = left_x + width_sp;
                    collision_push_count += 1;
                    total_overlap_resolved_sp += pushed_delta;
                    if pushed_delta > max_push_delta_sp {
                        max_push_delta_sp = pushed_delta;
                    }
                    let col_key = (anchor.system_index, anchor.bar_index, anchor.note_id);
                    let entry = column_extra_map.entry(col_key).or_insert(0.0);
                    if pushed_delta > *entry {
                        *entry = pushed_delta;
                    }
                    issues.push(LyricsAuditIssue {
                        severity: AuditSeverity::Info,
                        code: "LYRIC_PUSH_RIGHT".to_string(),
                        voice_id: verse.voice_id,
                        verse_index: verse.verse_index,
                        system_index: anchor.system_index,
                        bar_index: anchor.bar_index,
                        note_id: anchor.note_id,
                        message: format!(
                            "音节「{}」已向右推挤 {:.2} sp 以避免重叠",
                            anchor.text, pushed_delta
                        ),
                    });
                }
            }

            let center_x = left_x + half_w;
            last_right_by_system.insert(anchor.system_index, right_x);

            placed_for_verse.push(PlacedSyllable {
                voice_id: verse.voice_id,
                verse_index: verse.verse_index,
                note_id: anchor.note_id,
                bar_index: anchor.bar_index,
                system_index: anchor.system_index,
                text: anchor.text.clone(),
                position: anchor.position,
                style: anchor.style,
                anchor_x_sp: anchor.x_sp,
                center_x_sp: center_x,
                left_x_sp: left_x,
                right_x_sp: right_x,
                baseline_y_sp,
                width_sp,
                pushed_delta_sp: pushed_delta,
                has_elision: anchor.has_elision,
            });
        }

        for idx in 0..placed_for_verse.len() {
            let curr = &placed_for_verse[idx];
            let anchor = anchors[idx];

            if curr.position.requires_trailing_hyphen() {
                if idx + 1 >= placed_for_verse.len() {
                    dangling_hyphen_count += 1;
                    issues.push(LyricsAuditIssue {
                        severity: AuditSeverity::Warning,
                        code: "DANGLING_HYPHEN".to_string(),
                        voice_id: curr.voice_id,
                        verse_index: curr.verse_index,
                        system_index: curr.system_index,
                        bar_index: curr.bar_index,
                        note_id: curr.note_id,
                        message: format!("音节「{}」后缺少后续音节，存在悬空连字符", curr.text),
                    });
                } else {
                    let next = &placed_for_verse[idx + 1];
                    if next.system_index > curr.system_index {
                        let curr_sys = match system_map.get(&curr.system_index) {
                            Some(s) => s,
                            None => {
                                return Err(LyricsHyphenError::InvalidCoordinate(format!(
                                    "谱行 {} 不存在",
                                    curr.system_index
                                )));
                            }
                        };
                        let next_sys = match system_map.get(&next.system_index) {
                            Some(s) => s,
                            None => {
                                return Err(LyricsHyphenError::InvalidCoordinate(format!(
                                    "谱行 {} 不存在",
                                    next.system_index
                                )));
                            }
                        };
                        let trailing_x = (curr.right_x_sp + request.config.hyphen_min_gap_sp)
                            .max(curr_sys.right_x_sp - request.config.hyphen_glyph_width_sp);
                        hyphens.push(HyphenSegment {
                            voice_id: curr.voice_id,
                            verse_index: curr.verse_index,
                            from_note_id: curr.note_id,
                            to_note_id: next.note_id,
                            system_index: curr.system_index,
                            bar_index: curr.bar_index,
                            x_sp: trailing_x,
                            baseline_y_sp: curr.baseline_y_sp,
                            width_sp: request.config.hyphen_glyph_width_sp,
                            is_cross_bar: next.bar_index != curr.bar_index,
                            is_system_break: true,
                            is_leading_courtesy: false,
                        });
                        let leading_x =
                            (next_sys.left_x_sp + request.config.system_content_left_sp).min(
                                next.left_x_sp
                                    - request.config.hyphen_min_gap_sp
                                    - request.config.hyphen_glyph_width_sp,
                            );
                        hyphens.push(HyphenSegment {
                            voice_id: curr.voice_id,
                            verse_index: curr.verse_index,
                            from_note_id: curr.note_id,
                            to_note_id: next.note_id,
                            system_index: next.system_index,
                            bar_index: next.bar_index,
                            x_sp: leading_x,
                            baseline_y_sp: next.baseline_y_sp,
                            width_sp: request.config.hyphen_glyph_width_sp,
                            is_cross_bar: next.bar_index != curr.bar_index,
                            is_system_break: true,
                            is_leading_courtesy: true,
                        });
                        system_break_hyphens += 2;
                        if next.bar_index != curr.bar_index {
                            cross_bar_hyphens += 2;
                        }
                    } else {
                        let gap = next.left_x_sp - curr.right_x_sp;
                        let is_cross_bar = next.bar_index != curr.bar_index;
                        if gap <= request.config.hyphen_glyph_width_sp * 0.25 {
                            issues.push(LyricsAuditIssue {
                                severity: AuditSeverity::Warning,
                                code: "HYPHEN_TIGHT_GAP".to_string(),
                                voice_id: curr.voice_id,
                                verse_index: curr.verse_index,
                                system_index: curr.system_index,
                                bar_index: curr.bar_index,
                                note_id: curr.note_id,
                                message: format!(
                                    "音节「{}」与「{}」之间连字符空间不足",
                                    curr.text, next.text
                                ),
                            });
                        } else {
                            let count = if gap > request.config.hyphen_max_spacing_sp {
                                over_max_gap_count += 1;
                                ((gap / request.config.hyphen_max_spacing_sp).ceil() as usize)
                                    .max(1)
                            } else {
                                1
                            };
                            let step = gap / ((count + 1) as f64);
                            for h_idx in 1..=count {
                                let center_h = curr.right_x_sp + step * (h_idx as f64);
                                hyphens.push(HyphenSegment {
                                    voice_id: curr.voice_id,
                                    verse_index: curr.verse_index,
                                    from_note_id: curr.note_id,
                                    to_note_id: next.note_id,
                                    system_index: curr.system_index,
                                    bar_index: if center_h <= next.left_x_sp {
                                        curr.bar_index
                                    } else {
                                        next.bar_index
                                    },
                                    x_sp: center_h - request.config.hyphen_glyph_width_sp * 0.5,
                                    baseline_y_sp: curr.baseline_y_sp,
                                    width_sp: request.config.hyphen_glyph_width_sp,
                                    is_cross_bar,
                                    is_system_break: false,
                                    is_leading_courtesy: false,
                                });
                                if is_cross_bar {
                                    cross_bar_hyphens += 1;
                                }
                            }
                        }
                    }
                }
            }

            if let Some(end_x) = anchor.extender_end_x_sp {
                if !curr.position.allows_extender() {
                    issues.push(LyricsAuditIssue {
                        severity: AuditSeverity::Warning,
                        code: "EXTENDER_ON_HYPHEN_SYLLABLE".to_string(),
                        voice_id: curr.voice_id,
                        verse_index: curr.verse_index,
                        system_index: curr.system_index,
                        bar_index: curr.bar_index,
                        note_id: curr.note_id,
                        message: format!("音节「{}」位于词中位置，不应叠加延音线", curr.text),
                    });
                } else {
                    let end_sys_idx = anchor
                        .extender_end_system_index
                        .unwrap_or(curr.system_index);
                    let start_x = curr.right_x_sp + 0.15;
                    if end_sys_idx > curr.system_index {
                        let curr_sys = match system_map.get(&curr.system_index) {
                            Some(s) => s,
                            None => {
                                return Err(LyricsHyphenError::InvalidCoordinate(format!(
                                    "谱行 {} 不存在",
                                    curr.system_index
                                )));
                            }
                        };
                        let first_end = curr_sys.right_x_sp + request.config.system_margin_right_sp;
                        if first_end - start_x >= request.config.extender_min_len_sp {
                            extenders.push(ExtenderSegment {
                                voice_id: curr.voice_id,
                                verse_index: curr.verse_index,
                                note_id: curr.note_id,
                                system_index: curr.system_index,
                                bar_index: curr.bar_index,
                                start_x_sp: start_x,
                                end_x_sp: first_end,
                                baseline_y_sp: curr.baseline_y_sp,
                                thickness_sp: request.config.extender_thickness_sp,
                                is_system_break: true,
                                is_continuation: false,
                            });
                            system_break_extenders += 1;
                        }
                        for mid_sys_idx in (curr.system_index + 1)..=end_sys_idx {
                            if let Some(mid_sys) = system_map.get(&mid_sys_idx) {
                                let mid_rank = verse_rank_map
                                    .get(&(mid_sys_idx, curr.voice_id, curr.verse_index))
                                    .copied()
                                    .unwrap_or(0);
                                let mid_y = mid_sys.staff_bottom_y_sp
                                    + request.config.staff_clearance_sp
                                    + (mid_rank as f64) * request.config.verse_line_height_sp;
                                let mid_start =
                                    mid_sys.left_x_sp + request.config.system_content_left_sp;
                                let mid_end = if mid_sys_idx == end_sys_idx {
                                    end_x
                                } else {
                                    mid_sys.right_x_sp + request.config.system_margin_right_sp
                                };
                                if mid_end - mid_start >= request.config.extender_min_len_sp {
                                    extenders.push(ExtenderSegment {
                                        voice_id: curr.voice_id,
                                        verse_index: curr.verse_index,
                                        note_id: curr.note_id,
                                        system_index: mid_sys_idx,
                                        bar_index: curr.bar_index,
                                        start_x_sp: mid_start,
                                        end_x_sp: mid_end,
                                        baseline_y_sp: mid_y,
                                        thickness_sp: request.config.extender_thickness_sp,
                                        is_system_break: true,
                                        is_continuation: true,
                                    });
                                    system_break_extenders += 1;
                                }
                            }
                        }
                    } else if end_x - start_x >= request.config.extender_min_len_sp {
                        extenders.push(ExtenderSegment {
                            voice_id: curr.voice_id,
                            verse_index: curr.verse_index,
                            note_id: curr.note_id,
                            system_index: curr.system_index,
                            bar_index: curr.bar_index,
                            start_x_sp: start_x,
                            end_x_sp: end_x,
                            baseline_y_sp: curr.baseline_y_sp,
                            thickness_sp: request.config.extender_thickness_sp,
                            is_system_break: false,
                            is_continuation: false,
                        });
                    }
                }
            }
        }

        placed_syllables.extend(placed_for_verse);
    }

    let column_expansions: Vec<ColumnExpansion> = column_extra_map
        .into_iter()
        .map(
            |((system_index, bar_index, note_id), extra_width_sp)| ColumnExpansion {
                system_index,
                bar_index,
                note_id,
                extra_width_sp,
            },
        )
        .collect();

    let audit = LyricsAuditReport {
        total_syllables: placed_syllables.len(),
        total_hyphens: hyphens.len(),
        total_extenders: extenders.len(),
        cross_bar_hyphens,
        system_break_hyphens,
        system_break_extenders,
        collision_push_count,
        max_push_delta_sp,
        total_overlap_resolved_sp,
        dangling_hyphen_count,
        over_max_gap_count,
        issues,
    };

    Ok(LyricsLayoutPlan {
        schema_version: request.schema_version,
        config: request.config.clone(),
        syllables: placed_syllables,
        hyphens,
        extenders,
        column_expansions,
        audit,
    })
}

fn push_json_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                out.push_str(&format!("\\u{:04x}", code));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_json_f64(out: &mut String, value: f64) -> Result<(), LyricsHyphenError> {
    let clean = check_finite("序列化浮点字段", value)?;
    let formatted = format!("{:.4}", clean);
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        out.push('0');
    } else {
        out.push_str(trimmed);
    }
    Ok(())
}

impl LyricsLayoutPlan {
    pub fn to_json(&self) -> Result<String, LyricsHyphenError> {
        let mut out = String::new();
        out.push('{');
        out.push_str("\"schema_version\":");
        out.push_str(&self.schema_version.to_string());

        out.push_str(",\"config\":{");
        out.push_str("\"font_size_sp\":");
        push_json_f64(&mut out, self.config.font_size_sp)?;
        out.push_str(",\"min_syllable_gap_sp\":");
        push_json_f64(&mut out, self.config.min_syllable_gap_sp)?;
        out.push_str(",\"verse_line_height_sp\":");
        push_json_f64(&mut out, self.config.verse_line_height_sp)?;
        out.push_str(",\"staff_clearance_sp\":");
        push_json_f64(&mut out, self.config.staff_clearance_sp)?;
        out.push_str(",\"hyphen_min_gap_sp\":");
        push_json_f64(&mut out, self.config.hyphen_min_gap_sp)?;
        out.push_str(",\"hyphen_max_spacing_sp\":");
        push_json_f64(&mut out, self.config.hyphen_max_spacing_sp)?;
        out.push_str(",\"hyphen_glyph_width_sp\":");
        push_json_f64(&mut out, self.config.hyphen_glyph_width_sp)?;
        out.push_str(",\"extender_min_len_sp\":");
        push_json_f64(&mut out, self.config.extender_min_len_sp)?;
        out.push_str(",\"extender_thickness_sp\":");
        push_json_f64(&mut out, self.config.extender_thickness_sp)?;
        out.push_str(",\"system_margin_right_sp\":");
        push_json_f64(&mut out, self.config.system_margin_right_sp)?;
        out.push_str(",\"system_content_left_sp\":");
        push_json_f64(&mut out, self.config.system_content_left_sp)?;
        out.push('}');

        out.push_str(",\"syllables\":[");
        for (idx, s) in self.syllables.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"voice_id\":");
            out.push_str(&s.voice_id.to_string());
            out.push_str(",\"verse_index\":");
            out.push_str(&s.verse_index.to_string());
            out.push_str(",\"note_id\":");
            out.push_str(&s.note_id.to_string());
            out.push_str(",\"bar_index\":");
            out.push_str(&s.bar_index.to_string());
            out.push_str(",\"system_index\":");
            out.push_str(&s.system_index.to_string());
            out.push_str(",\"text\":");
            push_json_str(&mut out, &s.text);
            out.push_str(",\"position\":");
            push_json_str(&mut out, s.position.as_str());
            out.push_str(",\"style\":");
            push_json_str(&mut out, s.style.as_str());
            out.push_str(",\"anchor_x_sp\":");
            push_json_f64(&mut out, s.anchor_x_sp)?;
            out.push_str(",\"center_x_sp\":");
            push_json_f64(&mut out, s.center_x_sp)?;
            out.push_str(",\"left_x_sp\":");
            push_json_f64(&mut out, s.left_x_sp)?;
            out.push_str(",\"right_x_sp\":");
            push_json_f64(&mut out, s.right_x_sp)?;
            out.push_str(",\"baseline_y_sp\":");
            push_json_f64(&mut out, s.baseline_y_sp)?;
            out.push_str(",\"width_sp\":");
            push_json_f64(&mut out, s.width_sp)?;
            out.push_str(",\"pushed_delta_sp\":");
            push_json_f64(&mut out, s.pushed_delta_sp)?;
            out.push_str(",\"has_elision\":");
            out.push_str(if s.has_elision { "true" } else { "false" });
            out.push('}');
        }
        out.push(']');

        out.push_str(",\"hyphens\":[");
        for (idx, h) in self.hyphens.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"voice_id\":");
            out.push_str(&h.voice_id.to_string());
            out.push_str(",\"verse_index\":");
            out.push_str(&h.verse_index.to_string());
            out.push_str(",\"from_note_id\":");
            out.push_str(&h.from_note_id.to_string());
            out.push_str(",\"to_note_id\":");
            out.push_str(&h.to_note_id.to_string());
            out.push_str(",\"system_index\":");
            out.push_str(&h.system_index.to_string());
            out.push_str(",\"bar_index\":");
            out.push_str(&h.bar_index.to_string());
            out.push_str(",\"x_sp\":");
            push_json_f64(&mut out, h.x_sp)?;
            out.push_str(",\"baseline_y_sp\":");
            push_json_f64(&mut out, h.baseline_y_sp)?;
            out.push_str(",\"width_sp\":");
            push_json_f64(&mut out, h.width_sp)?;
            out.push_str(",\"is_cross_bar\":");
            out.push_str(if h.is_cross_bar { "true" } else { "false" });
            out.push_str(",\"is_system_break\":");
            out.push_str(if h.is_system_break { "true" } else { "false" });
            out.push_str(",\"is_leading_courtesy\":");
            out.push_str(if h.is_leading_courtesy {
                "true"
            } else {
                "false"
            });
            out.push('}');
        }
        out.push(']');

        out.push_str(",\"extenders\":[");
        for (idx, e) in self.extenders.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"voice_id\":");
            out.push_str(&e.voice_id.to_string());
            out.push_str(",\"verse_index\":");
            out.push_str(&e.verse_index.to_string());
            out.push_str(",\"note_id\":");
            out.push_str(&e.note_id.to_string());
            out.push_str(",\"system_index\":");
            out.push_str(&e.system_index.to_string());
            out.push_str(",\"bar_index\":");
            out.push_str(&e.bar_index.to_string());
            out.push_str(",\"start_x_sp\":");
            push_json_f64(&mut out, e.start_x_sp)?;
            out.push_str(",\"end_x_sp\":");
            push_json_f64(&mut out, e.end_x_sp)?;
            out.push_str(",\"baseline_y_sp\":");
            push_json_f64(&mut out, e.baseline_y_sp)?;
            out.push_str(",\"thickness_sp\":");
            push_json_f64(&mut out, e.thickness_sp)?;
            out.push_str(",\"is_system_break\":");
            out.push_str(if e.is_system_break { "true" } else { "false" });
            out.push_str(",\"is_continuation\":");
            out.push_str(if e.is_continuation { "true" } else { "false" });
            out.push('}');
        }
        out.push(']');

        out.push_str(",\"column_expansions\":[");
        for (idx, c) in self.column_expansions.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"system_index\":");
            out.push_str(&c.system_index.to_string());
            out.push_str(",\"bar_index\":");
            out.push_str(&c.bar_index.to_string());
            out.push_str(",\"note_id\":");
            out.push_str(&c.note_id.to_string());
            out.push_str(",\"extra_width_sp\":");
            push_json_f64(&mut out, c.extra_width_sp)?;
            out.push('}');
        }
        out.push(']');

        out.push_str(",\"audit\":{");
        out.push_str("\"total_syllables\":");
        out.push_str(&self.audit.total_syllables.to_string());
        out.push_str(",\"total_hyphens\":");
        out.push_str(&self.audit.total_hyphens.to_string());
        out.push_str(",\"total_extenders\":");
        out.push_str(&self.audit.total_extenders.to_string());
        out.push_str(",\"cross_bar_hyphens\":");
        out.push_str(&self.audit.cross_bar_hyphens.to_string());
        out.push_str(",\"system_break_hyphens\":");
        out.push_str(&self.audit.system_break_hyphens.to_string());
        out.push_str(",\"system_break_extenders\":");
        out.push_str(&self.audit.system_break_extenders.to_string());
        out.push_str(",\"collision_push_count\":");
        out.push_str(&self.audit.collision_push_count.to_string());
        out.push_str(",\"max_push_delta_sp\":");
        push_json_f64(&mut out, self.audit.max_push_delta_sp)?;
        out.push_str(",\"total_overlap_resolved_sp\":");
        push_json_f64(&mut out, self.audit.total_overlap_resolved_sp)?;
        out.push_str(",\"dangling_hyphen_count\":");
        out.push_str(&self.audit.dangling_hyphen_count.to_string());
        out.push_str(",\"over_max_gap_count\":");
        out.push_str(&self.audit.over_max_gap_count.to_string());
        out.push_str(",\"issues\":[");
        for (idx, issue) in self.audit.issues.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"severity\":");
            push_json_str(&mut out, issue.severity.as_str());
            out.push_str(",\"code\":");
            push_json_str(&mut out, &issue.code);
            out.push_str(",\"voice_id\":");
            out.push_str(&issue.voice_id.to_string());
            out.push_str(",\"verse_index\":");
            out.push_str(&issue.verse_index.to_string());
            out.push_str(",\"system_index\":");
            out.push_str(&issue.system_index.to_string());
            out.push_str(",\"bar_index\":");
            out.push_str(&issue.bar_index.to_string());
            out.push_str(",\"note_id\":");
            out.push_str(&issue.note_id.to_string());
            out.push_str(",\"message\":");
            push_json_str(&mut out, &issue.message);
            out.push('}');
        }
        out.push_str("]}");

        out.push('}');
        Ok(out)
    }

    pub fn from_json(input: &str) -> Result<Self, LyricsHyphenError> {
        let mut parser = JsonParser::new(input);
        let root = parser.parse_value()?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(LyricsHyphenError::JsonFormat(
                "JSON 末尾存在多余字符".to_string(),
            ));
        }
        let obj = root.as_object()?;
        let schema_version = req_u32(obj, "schema_version")?;
        let config_obj = req_obj(obj, "config")?;
        let config = LyricsLayoutConfig {
            font_size_sp: req_f64(config_obj, "font_size_sp")?,
            min_syllable_gap_sp: req_f64(config_obj, "min_syllable_gap_sp")?,
            verse_line_height_sp: req_f64(config_obj, "verse_line_height_sp")?,
            staff_clearance_sp: req_f64(config_obj, "staff_clearance_sp")?,
            hyphen_min_gap_sp: req_f64(config_obj, "hyphen_min_gap_sp")?,
            hyphen_max_spacing_sp: req_f64(config_obj, "hyphen_max_spacing_sp")?,
            hyphen_glyph_width_sp: req_f64(config_obj, "hyphen_glyph_width_sp")?,
            extender_min_len_sp: req_f64(config_obj, "extender_min_len_sp")?,
            extender_thickness_sp: req_f64(config_obj, "extender_thickness_sp")?,
            system_margin_right_sp: req_f64(config_obj, "system_margin_right_sp")?,
            system_content_left_sp: req_f64(config_obj, "system_content_left_sp")?,
        };
        config.validate()?;

        let mut syllables = Vec::new();
        for item in req_arr(obj, "syllables")? {
            let m = item.as_object()?;
            syllables.push(PlacedSyllable {
                voice_id: req_u8(m, "voice_id")?,
                verse_index: req_u8(m, "verse_index")?,
                note_id: req_u64(m, "note_id")?,
                bar_index: req_u32(m, "bar_index")?,
                system_index: req_u32(m, "system_index")?,
                text: req_str(m, "text")?,
                position: SyllablePosition::parse(&req_str(m, "position")?)?,
                style: LyricStyle::parse(&req_str(m, "style")?)?,
                anchor_x_sp: req_f64(m, "anchor_x_sp")?,
                center_x_sp: req_f64(m, "center_x_sp")?,
                left_x_sp: req_f64(m, "left_x_sp")?,
                right_x_sp: req_f64(m, "right_x_sp")?,
                baseline_y_sp: req_f64(m, "baseline_y_sp")?,
                width_sp: req_f64(m, "width_sp")?,
                pushed_delta_sp: req_f64(m, "pushed_delta_sp")?,
                has_elision: req_bool(m, "has_elision")?,
            });
        }

        let mut hyphens = Vec::new();
        for item in req_arr(obj, "hyphens")? {
            let m = item.as_object()?;
            hyphens.push(HyphenSegment {
                voice_id: req_u8(m, "voice_id")?,
                verse_index: req_u8(m, "verse_index")?,
                from_note_id: req_u64(m, "from_note_id")?,
                to_note_id: req_u64(m, "to_note_id")?,
                system_index: req_u32(m, "system_index")?,
                bar_index: req_u32(m, "bar_index")?,
                x_sp: req_f64(m, "x_sp")?,
                baseline_y_sp: req_f64(m, "baseline_y_sp")?,
                width_sp: req_f64(m, "width_sp")?,
                is_cross_bar: req_bool(m, "is_cross_bar")?,
                is_system_break: req_bool(m, "is_system_break")?,
                is_leading_courtesy: req_bool(m, "is_leading_courtesy")?,
            });
        }

        let mut extenders = Vec::new();
        for item in req_arr(obj, "extenders")? {
            let m = item.as_object()?;
            extenders.push(ExtenderSegment {
                voice_id: req_u8(m, "voice_id")?,
                verse_index: req_u8(m, "verse_index")?,
                note_id: req_u64(m, "note_id")?,
                system_index: req_u32(m, "system_index")?,
                bar_index: req_u32(m, "bar_index")?,
                start_x_sp: req_f64(m, "start_x_sp")?,
                end_x_sp: req_f64(m, "end_x_sp")?,
                baseline_y_sp: req_f64(m, "baseline_y_sp")?,
                thickness_sp: req_f64(m, "thickness_sp")?,
                is_system_break: req_bool(m, "is_system_break")?,
                is_continuation: req_bool(m, "is_continuation")?,
            });
        }

        let mut column_expansions = Vec::new();
        for item in req_arr(obj, "column_expansions")? {
            let m = item.as_object()?;
            column_expansions.push(ColumnExpansion {
                system_index: req_u32(m, "system_index")?,
                bar_index: req_u32(m, "bar_index")?,
                note_id: req_u64(m, "note_id")?,
                extra_width_sp: req_f64(m, "extra_width_sp")?,
            });
        }

        let audit_obj = req_obj(obj, "audit")?;
        let mut issues = Vec::new();
        for item in req_arr(audit_obj, "issues")? {
            let m = item.as_object()?;
            issues.push(LyricsAuditIssue {
                severity: AuditSeverity::parse(&req_str(m, "severity")?)?,
                code: req_str(m, "code")?,
                voice_id: req_u8(m, "voice_id")?,
                verse_index: req_u8(m, "verse_index")?,
                system_index: req_u32(m, "system_index")?,
                bar_index: req_u32(m, "bar_index")?,
                note_id: req_u64(m, "note_id")?,
                message: req_str(m, "message")?,
            });
        }

        let audit = LyricsAuditReport {
            total_syllables: req_u64(audit_obj, "total_syllables")? as usize,
            total_hyphens: req_u64(audit_obj, "total_hyphens")? as usize,
            total_extenders: req_u64(audit_obj, "total_extenders")? as usize,
            cross_bar_hyphens: req_u64(audit_obj, "cross_bar_hyphens")? as usize,
            system_break_hyphens: req_u64(audit_obj, "system_break_hyphens")? as usize,
            system_break_extenders: req_u64(audit_obj, "system_break_extenders")? as usize,
            collision_push_count: req_u64(audit_obj, "collision_push_count")? as usize,
            max_push_delta_sp: req_f64(audit_obj, "max_push_delta_sp")?,
            total_overlap_resolved_sp: req_f64(audit_obj, "total_overlap_resolved_sp")?,
            dangling_hyphen_count: req_u64(audit_obj, "dangling_hyphen_count")? as usize,
            over_max_gap_count: req_u64(audit_obj, "over_max_gap_count")? as usize,
            issues,
        };

        Ok(Self {
            schema_version,
            config,
            syllables,
            hyphens,
            extenders,
            column_expansions,
            audit,
        })
    }
}

enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    fn as_object(&self) -> Result<&BTreeMap<String, JsonValue>, LyricsHyphenError> {
        match self {
            Self::Object(map) => Ok(map),
            _ => Err(LyricsHyphenError::JsonFormat("期望 JSON 对象".to_string())),
        }
    }

    fn as_array(&self) -> Result<&Vec<JsonValue>, LyricsHyphenError> {
        match self {
            Self::Array(arr) => Ok(arr),
            _ => Err(LyricsHyphenError::JsonFormat("期望 JSON 数组".to_string())),
        }
    }

    fn as_str(&self) -> Result<&str, LyricsHyphenError> {
        match self {
            Self::Str(s) => Ok(s.as_str()),
            _ => Err(LyricsHyphenError::JsonFormat(
                "期望 JSON 字符串".to_string(),
            )),
        }
    }

    fn as_bool(&self) -> Result<bool, LyricsHyphenError> {
        match self {
            Self::Bool(b) => Ok(*b),
            _ => Err(LyricsHyphenError::JsonFormat(
                "期望 JSON 布尔值".to_string(),
            )),
        }
    }

    fn as_number_str(&self) -> Result<&str, LyricsHyphenError> {
        match self {
            Self::Number(n) => Ok(n.as_str()),
            _ => Err(LyricsHyphenError::JsonFormat("期望 JSON 数字".to_string())),
        }
    }
}

fn req_field<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a JsonValue, LyricsHyphenError> {
    obj.get(key)
        .ok_or_else(|| LyricsHyphenError::JsonFormat(format!("缺少必需字段：{}", key)))
}

fn req_obj<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a BTreeMap<String, JsonValue>, LyricsHyphenError> {
    req_field(obj, key)?.as_object()
}

fn req_arr<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a Vec<JsonValue>, LyricsHyphenError> {
    req_field(obj, key)?.as_array()
}

fn req_str(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<String, LyricsHyphenError> {
    Ok(req_field(obj, key)?.as_str()?.to_string())
}

fn req_bool(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<bool, LyricsHyphenError> {
    req_field(obj, key)?.as_bool()
}

fn req_u64(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u64, LyricsHyphenError> {
    let raw = req_field(obj, key)?.as_number_str()?;
    raw.parse::<u64>()
        .map_err(|_| LyricsHyphenError::JsonFormat(format!("字段 {} 不是有效无符号整数", key)))
}

fn req_u32(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u32, LyricsHyphenError> {
    let v = req_u64(obj, key)?;
    u32::try_from(v)
        .map_err(|_| LyricsHyphenError::NumericOverflow(format!("字段 {} 超出 u32 范围", key)))
}

fn req_u8(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u8, LyricsHyphenError> {
    let v = req_u64(obj, key)?;
    u8::try_from(v)
        .map_err(|_| LyricsHyphenError::NumericOverflow(format!("字段 {} 超出 u8 范围", key)))
}

fn req_f64(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<f64, LyricsHyphenError> {
    let raw = req_field(obj, key)?.as_number_str()?;
    let val = raw
        .parse::<f64>()
        .map_err(|_| LyricsHyphenError::JsonFormat(format!("字段 {} 不是有效浮点数", key)))?;
    check_finite(key, val)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), LyricsHyphenError> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(LyricsHyphenError::JsonFormat(format!(
                "JSON 语法错误，位置 {} 缺少期望分隔符",
                self.pos
            ))),
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, LyricsHyphenError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b't') => {
                self.expect_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.expect_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'n') => {
                self.expect_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            _ => Err(LyricsHyphenError::JsonFormat(format!(
                "位置 {} 存在无法识别的 JSON 标记",
                self.pos
            ))),
        }
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Result<(), LyricsHyphenError> {
        let end = self.pos.saturating_add(lit.len());
        if self.bytes.get(self.pos..end) == Some(lit) {
            self.pos = end;
            Ok(())
        } else {
            Err(LyricsHyphenError::JsonFormat(format!(
                "位置 {} 的字面量解析失败",
                self.pos
            )))
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, LyricsHyphenError> {
        self.expect_byte(b'{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    return Err(LyricsHyphenError::JsonFormat(
                        "JSON 对象缺少逗号或闭合花括号".to_string(),
                    ));
                }
            }
        }
        Ok(JsonValue::Object(map))
    }

    fn parse_array(&mut self) -> Result<JsonValue, LyricsHyphenError> {
        self.expect_byte(b'[')?;
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(arr));
        }
        loop {
            let value = self.parse_value()?;
            arr.push(value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    return Err(LyricsHyphenError::JsonFormat(
                        "JSON 数组缺少逗号或闭合方括号".to_string(),
                    ));
                }
            }
        }
        Ok(JsonValue::Array(arr))
    }

    fn parse_number(&mut self) -> Result<String, LyricsHyphenError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digit_start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == digit_start {
            return Err(LyricsHyphenError::JsonFormat("数字缺少整数位".to_string()));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == frac_start {
                return Err(LyricsHyphenError::JsonFormat(
                    "小数点后缺少数字".to_string(),
                ));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == exp_start {
                return Err(LyricsHyphenError::JsonFormat(
                    "指数部分缺少数字".to_string(),
                ));
            }
        }
        let slice = self
            .bytes
            .get(start..self.pos)
            .ok_or_else(|| LyricsHyphenError::JsonFormat("数字切片越界".to_string()))?;
        std::str::from_utf8(slice)
            .map(ToOwned::to_owned)
            .map_err(|_| LyricsHyphenError::JsonFormat("数字包含非法 UTF-8 字节".to_string()))
    }

    fn parse_hex4(&mut self) -> Result<u16, LyricsHyphenError> {
        let end = self.pos.saturating_add(4);
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| LyricsHyphenError::JsonFormat("Unicode 转义长度不足".to_string()))?;
        let text = std::str::from_utf8(slice)
            .map_err(|_| LyricsHyphenError::JsonFormat("Unicode 转义非法".to_string()))?;
        self.pos = end;
        u16::from_str_radix(text, 16)
            .map_err(|_| LyricsHyphenError::JsonFormat("Unicode 转义非十六进制".to_string()))
    }

    fn parse_string(&mut self) -> Result<String, LyricsHyphenError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                match self.peek() {
                    Some(b'"') => {
                        out.push('"');
                        self.pos += 1;
                    }
                    Some(b'\\') => {
                        out.push('\\');
                        self.pos += 1;
                    }
                    Some(b'/') => {
                        out.push('/');
                        self.pos += 1;
                    }
                    Some(b'b') => {
                        out.push('\u{0008}');
                        self.pos += 1;
                    }
                    Some(b'f') => {
                        out.push('\u{000C}');
                        self.pos += 1;
                    }
                    Some(b'n') => {
                        out.push('\n');
                        self.pos += 1;
                    }
                    Some(b'r') => {
                        out.push('\r');
                        self.pos += 1;
                    }
                    Some(b't') => {
                        out.push('\t');
                        self.pos += 1;
                    }
                    Some(b'u') => {
                        self.pos += 1;
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            self.expect_byte(b'\\')?;
                            self.expect_byte(b'u')?;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(LyricsHyphenError::JsonFormat(
                                    "Unicode 代理对低位无效".to_string(),
                                ));
                            }
                            let combined = 0x10000
                                + (((code as u32) - 0xD800) << 10)
                                + ((low as u32) - 0xDC00);
                            let ch = char::from_u32(combined).ok_or_else(|| {
                                LyricsHyphenError::JsonFormat("Unicode 码点无效".to_string())
                            })?;
                            out.push(ch);
                        } else {
                            let ch = char::from_u32(code as u32).ok_or_else(|| {
                                LyricsHyphenError::JsonFormat("Unicode 码点无效".to_string())
                            })?;
                            out.push(ch);
                        }
                    }
                    _ => {
                        return Err(LyricsHyphenError::JsonFormat(
                            "存在不支持的 JSON 转义字符".to_string(),
                        ));
                    }
                }
            } else if b < 0x80 {
                out.push(b as char);
                self.pos += 1;
            } else {
                let rest = self
                    .bytes
                    .get(self.pos..)
                    .ok_or_else(|| LyricsHyphenError::JsonFormat("字符串越界".to_string()))?;
                let ch_len = if b & 0xE0 == 0xC0 {
                    2
                } else if b & 0xF0 == 0xE0 {
                    3
                } else if b & 0xF8 == 0xF0 {
                    4
                } else {
                    return Err(LyricsHyphenError::JsonFormat(
                        "非法 UTF-8 起始字节".to_string(),
                    ));
                };
                let slice = rest
                    .get(..ch_len)
                    .ok_or_else(|| LyricsHyphenError::JsonFormat("UTF-8 序列被截断".to_string()))?;
                let s = std::str::from_utf8(slice)
                    .map_err(|_| LyricsHyphenError::JsonFormat("非法 UTF-8 字符".to_string()))?;
                out.push_str(s);
                self.pos += ch_len;
            }
        }
        Err(LyricsHyphenError::JsonFormat(
            "JSON 字符串未闭合".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests;
