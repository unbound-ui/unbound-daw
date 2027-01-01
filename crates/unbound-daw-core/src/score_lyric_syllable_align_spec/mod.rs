use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricAlignError {
    EmptyLyricText,
    EmptyNoteSequence,
    InvalidNoteOrder {
        index: usize,
    },
    InvalidNotePosition {
        note_id: u64,
    },
    InvalidVerseIndex {
        verse: u8,
    },
    InvalidConfigValue {
        field: &'static str,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    DuplicateLyricToken {
        verse: u8,
        token_index: usize,
    },
    UnknownNoteRef {
        note_id: u64,
    },
    InvalidSyllableSequence {
        verse: u8,
        reason: &'static str,
    },
    CrossSystemSpanMismatch {
        start_note_id: u64,
        end_note_id: u64,
    },
}

impl fmt::Display for LyricAlignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLyricText => write!(f, "歌词文本不能为空"),
            Self::EmptyNoteSequence => write!(f, "音符序列不能为空"),
            Self::InvalidNoteOrder { index } => {
                write!(f, "音符序号或起始位置必须严格递增：{index}")
            }
            Self::InvalidNotePosition { note_id } => {
                write!(f, "音符 {note_id} 的横向坐标或宽度无效")
            }
            Self::InvalidVerseIndex { verse } => {
                write!(f, "歌词行号无效：{verse}，必须在有效范围内")
            }
            Self::InvalidConfigValue { field } => {
                write!(f, "排版配置参数无效：{field}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "存在重复的音符标识：{note_id}")
            }
            Self::DuplicateLyricToken { verse, token_index } => {
                write!(f, "第 {verse} 段歌词第 {token_index} 个音节存在重复定义")
            }
            Self::UnknownNoteRef { note_id } => {
                write!(f, "歌词引用了不存在的音符标识：{note_id}")
            }
            Self::InvalidSyllableSequence { verse, reason } => {
                write!(f, "第 {verse} 段歌词音节序列无效：{reason}")
            }
            Self::CrossSystemSpanMismatch {
                start_note_id,
                end_note_id,
            } => {
                write!(
                    f,
                    "跨行延音线端点音符不匹配：{start_note_id} -> {end_note_id}"
                )
            }
        }
    }
}

impl Error for LyricAlignError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyllableKind {
    Single,
    Begin,
    Middle,
    End,
    Elision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyllableAnchor {
    Center,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorKind {
    None,
    Hyphen,
    Extender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemBreakRole {
    Whole,
    StartHalf,
    ContinueHalf,
    EndHalf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricScriptKind {
    Latin,
    Cjk,
    Mixed,
    Punctuation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LyricAlignConfig {
    pub min_syllable_gap_sp: f64,
    pub min_note_clear_below_sp: f64,
    pub verse_line_spacing_sp: f64,
    pub char_width_latin_sp: f64,
    pub char_width_cjk_sp: f64,
    pub char_width_punct_sp: f64,
    pub hyphen_width_sp: f64,
    pub min_hyphen_gap_sp: f64,
    pub max_hyphen_span_sp: f64,
    pub extender_min_len_sp: f64,
    pub extender_end_pad_sp: f64,
    pub hyphen_y_offset_sp: f64,
    pub lyric_font_height_sp: f64,
    pub system_right_margin_pad_sp: f64,
    pub system_left_margin_pad_sp: f64,
    pub max_collision_iters: usize,
    pub max_verse_count: u8,
}

impl Default for LyricAlignConfig {
    fn default() -> Self {
        Self {
            min_syllable_gap_sp: 0.25,
            min_note_clear_below_sp: 1.40,
            verse_line_spacing_sp: 2.10,
            char_width_latin_sp: 0.62,
            char_width_cjk_sp: 1.05,
            char_width_punct_sp: 0.35,
            hyphen_width_sp: 0.45,
            min_hyphen_gap_sp: 0.30,
            max_hyphen_span_sp: 6.00,
            extender_min_len_sp: 0.80,
            extender_end_pad_sp: 0.20,
            hyphen_y_offset_sp: -0.35,
            lyric_font_height_sp: 1.20,
            system_right_margin_pad_sp: 0.60,
            system_left_margin_pad_sp: 0.50,
            max_collision_iters: 6,
            max_verse_count: 8,
        }
    }
}

impl LyricAlignConfig {
    pub fn validate(&self) -> Result<(), LyricAlignError> {
        let checks = [
            (self.min_syllable_gap_sp, "min_syllable_gap_sp", false),
            (
                self.min_note_clear_below_sp,
                "min_note_clear_below_sp",
                true,
            ),
            (self.verse_line_spacing_sp, "verse_line_spacing_sp", true),
            (self.char_width_latin_sp, "char_width_latin_sp", true),
            (self.char_width_cjk_sp, "char_width_cjk_sp", true),
            (self.char_width_punct_sp, "char_width_punct_sp", false),
            (self.hyphen_width_sp, "hyphen_width_sp", true),
            (self.min_hyphen_gap_sp, "min_hyphen_gap_sp", false),
            (self.max_hyphen_span_sp, "max_hyphen_span_sp", true),
            (self.extender_min_len_sp, "extender_min_len_sp", false),
            (self.extender_end_pad_sp, "extender_end_pad_sp", false),
            (self.lyric_font_height_sp, "lyric_font_height_sp", true),
            (
                self.system_right_margin_pad_sp,
                "system_right_margin_pad_sp",
                false,
            ),
            (
                self.system_left_margin_pad_sp,
                "system_left_margin_pad_sp",
                false,
            ),
        ];
        for (value, field, strictly_positive) in checks {
            if !value.is_finite() {
                return Err(LyricAlignError::InvalidConfigValue { field });
            }
            if strictly_positive && value <= 0.0 {
                return Err(LyricAlignError::InvalidConfigValue { field });
            }
            if !strictly_positive && value < 0.0 {
                return Err(LyricAlignError::InvalidConfigValue { field });
            }
        }
        if !self.hyphen_y_offset_sp.is_finite() {
            return Err(LyricAlignError::InvalidConfigValue {
                field: "hyphen_y_offset_sp",
            });
        }
        if self.max_collision_iters == 0 {
            return Err(LyricAlignError::InvalidConfigValue {
                field: "max_collision_iters",
            });
        }
        if self.max_verse_count == 0 {
            return Err(LyricAlignError::InvalidConfigValue {
                field: "max_verse_count",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteAnchor {
    pub note_id: u64,
    pub tick: u64,
    pub duration_ticks: u64,
    pub system_index: usize,
    pub x_sp: f64,
    pub head_width_sp: f64,
    pub lowest_y_sp: f64,
    pub tie_to_next: bool,
    pub slur_melisma: bool,
    pub is_rest: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricSyllableToken {
    pub verse: u8,
    pub token_index: usize,
    pub text: String,
    pub kind: SyllableKind,
    pub has_elision: bool,
    pub melisma_count: usize,
    pub anchor: SyllableAnchor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedSyllable {
    pub verse: u8,
    pub token_index: usize,
    pub note_id: u64,
    pub system_index: usize,
    pub text: String,
    pub kind: SyllableKind,
    pub anchor_x_sp: f64,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub width_sp: f64,
    pub baseline_y_sp: f64,
    pub shift_x_sp: f64,
    pub column_extra_left_sp: f64,
    pub column_extra_right_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricConnector {
    pub verse: u8,
    pub kind: ConnectorKind,
    pub system_index: usize,
    pub break_role: SystemBreakRole,
    pub start_note_id: u64,
    pub end_note_id: u64,
    pub x_positions_sp: Vec<f64>,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnClearance {
    pub note_id: u64,
    pub required_left_sp: f64,
    pub required_right_sp: f64,
    pub recommended_min_width_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricSystemLayout {
    pub system_index: usize,
    pub baseline_y_by_verse: BTreeMap<u8, f64>,
    pub syllables: Vec<PlacedSyllable>,
    pub connectors: Vec<LyricConnector>,
    pub column_clearances: BTreeMap<u64, ColumnClearance>,
    pub max_shift_abs_sp: f64,
    pub collision_iterations_used: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutReport {
    pub systems: Vec<LyricSystemLayout>,
    pub total_syllables: usize,
    pub total_hyphens: usize,
    pub total_extenders: usize,
    pub split_cross_system_connectors: usize,
    pub column_clearances: BTreeMap<u64, ColumnClearance>,
    pub unresolved_overlaps: usize,
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

fn is_punctuation_char(ch: char) -> bool {
    ch.is_ascii_punctuation()
        || matches!(
            ch,
            '，' | '。'
                | '！'
                | '？'
                | '；'
                | '：'
                | '、'
                | '“'
                | '”'
                | '‘'
                | '’'
                | '（'
                | '）'
                | '《'
                | '》'
                | '—'
                | '…'
        )
}

pub fn classify_script(text: &str) -> LyricScriptKind {
    let mut has_cjk = false;
    let mut has_latin = false;
    let mut has_punct = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if is_cjk_char(ch) {
            has_cjk = true;
        } else if is_punctuation_char(ch) {
            has_punct = true;
        } else {
            has_latin = true;
        }
    }
    match (has_cjk, has_latin, has_punct) {
        (true, true, _) => LyricScriptKind::Mixed,
        (true, false, _) => LyricScriptKind::Cjk,
        (false, true, _) => LyricScriptKind::Latin,
        (false, false, true) => LyricScriptKind::Punctuation,
        (false, false, false) => LyricScriptKind::Latin,
    }
}

pub fn estimate_syllable_width_sp(
    text: &str,
    cfg: &LyricAlignConfig,
) -> Result<f64, LyricAlignError> {
    cfg.validate()?;
    let mut width = 0.0_f64;
    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if is_cjk_char(ch) {
            width += cfg.char_width_cjk_sp;
        } else if is_punctuation_char(ch) {
            width += cfg.char_width_punct_sp;
        } else {
            width += cfg.char_width_latin_sp;
        }
    }
    Ok(width)
}

fn estimate_core_width_sp(text: &str, cfg: &LyricAlignConfig) -> f64 {
    let trimmed = text.trim_end_matches(is_punctuation_char);
    let target = if trimmed.is_empty() { text } else { trimmed };
    let mut width = 0.0_f64;
    for ch in target.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if is_cjk_char(ch) {
            width += cfg.char_width_cjk_sp;
        } else if is_punctuation_char(ch) {
            width += cfg.char_width_punct_sp;
        } else {
            width += cfg.char_width_latin_sp;
        }
    }
    width
}

fn split_cjk_runs(word: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut buffer = String::new();
    for ch in word.chars() {
        if is_cjk_char(ch) {
            if !buffer.is_empty() {
                result.push(std::mem::take(&mut buffer));
            }
            result.push(ch.to_string());
        } else if is_punctuation_char(ch) && !result.is_empty() && buffer.is_empty() {
            if let Some(last) = result.last_mut() {
                last.push(ch);
            }
        } else {
            buffer.push(ch);
        }
    }
    if !buffer.is_empty() {
        result.push(buffer);
    }
    result
}

pub fn parse_lyric_line(
    verse: u8,
    raw: &str,
    cfg: &LyricAlignConfig,
) -> Result<Vec<LyricSyllableToken>, LyricAlignError> {
    cfg.validate()?;
    if verse == 0 || verse > cfg.max_verse_count {
        return Err(LyricAlignError::InvalidVerseIndex { verse });
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LyricAlignError::EmptyLyricText);
    }

    let mut tokens: Vec<LyricSyllableToken> = Vec::new();
    let mut next_index = 0_usize;

    for raw_word in trimmed.split_whitespace() {
        if raw_word == "_" {
            if let Some(last) = tokens.last_mut() {
                last.melisma_count += 1;
                continue;
            }
            return Err(LyricAlignError::InvalidSyllableSequence {
                verse,
                reason: "延音符下划线前缺少起始音节",
            });
        }

        if raw_word.starts_with('_') {
            return Err(LyricAlignError::InvalidSyllableSequence {
                verse,
                reason: "延音符下划线不能置于音节开头",
            });
        }

        let mut trailing_melismas = 0_usize;
        let mut word = raw_word;
        while let Some(stripped) = word.strip_suffix('_') {
            trailing_melismas += 1;
            word = stripped;
        }
        if word.is_empty() {
            if let Some(last) = tokens.last_mut() {
                last.melisma_count += trailing_melismas;
                continue;
            }
            return Err(LyricAlignError::InvalidSyllableSequence {
                verse,
                reason: "延音符下划线前缺少起始音节",
            });
        }

        if word.contains('-') {
            let parts: Vec<&str> = word.split('-').collect();
            if parts.iter().any(|p| p.is_empty()) {
                return Err(LyricAlignError::InvalidSyllableSequence {
                    verse,
                    reason: "连字符两侧存在空音节",
                });
            }
            let total = parts.len();
            for (idx, part) in parts.into_iter().enumerate() {
                let kind = if total == 1 {
                    SyllableKind::Single
                } else if idx == 0 {
                    SyllableKind::Begin
                } else if idx + 1 == total {
                    SyllableKind::End
                } else {
                    SyllableKind::Middle
                };
                let has_elision = part.contains('~') || part.contains('‿');
                let final_kind = if has_elision && kind == SyllableKind::Single {
                    SyllableKind::Elision
                } else {
                    kind
                };
                let melisma_count = if idx + 1 == total {
                    trailing_melismas
                } else {
                    0
                };
                tokens.push(LyricSyllableToken {
                    verse,
                    token_index: next_index,
                    text: part.to_string(),
                    kind: final_kind,
                    has_elision,
                    melisma_count,
                    anchor: SyllableAnchor::Center,
                });
                next_index += 1;
            }
        } else {
            let chunks = split_cjk_runs(word);
            let total = chunks.len();
            for (idx, chunk) in chunks.into_iter().enumerate() {
                let has_elision = chunk.contains('~') || chunk.contains('‿');
                let kind = if has_elision {
                    SyllableKind::Elision
                } else {
                    SyllableKind::Single
                };
                let melisma_count = if idx + 1 == total {
                    trailing_melismas
                } else {
                    0
                };
                tokens.push(LyricSyllableToken {
                    verse,
                    token_index: next_index,
                    text: chunk,
                    kind,
                    has_elision,
                    melisma_count,
                    anchor: SyllableAnchor::Center,
                });
                next_index += 1;
            }
        }
    }

    if tokens.is_empty() {
        return Err(LyricAlignError::EmptyLyricText);
    }
    Ok(tokens)
}

pub fn compute_hyphen_positions_sp(
    start_x_sp: f64,
    end_x_sp: f64,
    cfg: &LyricAlignConfig,
) -> Result<Vec<f64>, LyricAlignError> {
    cfg.validate()?;
    if !start_x_sp.is_finite() || !end_x_sp.is_finite() {
        return Err(LyricAlignError::InvalidConfigValue {
            field: "hyphen_span_sp",
        });
    }
    let span = end_x_sp - start_x_sp;
    if span < cfg.hyphen_width_sp + cfg.min_hyphen_gap_sp {
        return Ok(Vec::new());
    }
    if span <= cfg.max_hyphen_span_sp {
        return Ok(vec![start_x_sp + span * 0.5]);
    }
    let count = (span / cfg.max_hyphen_span_sp).ceil() as usize;
    let count = count.max(2);
    let step = span / (count as f64 + 1.0);
    let mut positions = Vec::with_capacity(count);
    for idx in 1..=count {
        positions.push(start_x_sp + step * idx as f64);
    }
    Ok(positions)
}

fn validate_notes(notes: &[NoteAnchor]) -> Result<(), LyricAlignError> {
    if notes.is_empty() {
        return Err(LyricAlignError::EmptyNoteSequence);
    }
    let mut seen_ids = BTreeSet::new();
    let mut prev_tick: Option<u64> = None;
    let mut prev_sys: Option<usize> = None;
    let mut prev_x: Option<f64> = None;
    for (idx, note) in notes.iter().enumerate() {
        if !seen_ids.insert(note.note_id) {
            return Err(LyricAlignError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if !note.x_sp.is_finite() || !note.head_width_sp.is_finite() || note.head_width_sp <= 0.0 {
            return Err(LyricAlignError::InvalidNotePosition {
                note_id: note.note_id,
            });
        }
        if !note.lowest_y_sp.is_finite() {
            return Err(LyricAlignError::InvalidNotePosition {
                note_id: note.note_id,
            });
        }
        if let Some(pt) = prev_tick
            && note.tick < pt
        {
            return Err(LyricAlignError::InvalidNoteOrder { index: idx });
        }
        if let (Some(ps), Some(px)) = (prev_sys, prev_x) {
            if note.system_index < ps {
                return Err(LyricAlignError::InvalidNoteOrder { index: idx });
            }
            if note.system_index == ps && note.x_sp < px {
                return Err(LyricAlignError::InvalidNoteOrder { index: idx });
            }
        }
        prev_tick = Some(note.tick);
        prev_sys = Some(note.system_index);
        prev_x = Some(note.x_sp);
    }
    Ok(())
}

fn anchor_offset_sp(
    text: &str,
    full_width: f64,
    anchor: SyllableAnchor,
    cfg: &LyricAlignConfig,
) -> f64 {
    match anchor {
        SyllableAnchor::Left => 0.0,
        SyllableAnchor::Right => -full_width,
        SyllableAnchor::Center => {
            let core = estimate_core_width_sp(text, cfg);
            -core * 0.5
        }
    }
}

fn build_connectors_for_verse(
    verse: u8,
    placed_with_span: &[(PlacedSyllable, usize, usize)],
    notes: &[NoteAnchor],
    system_bounds: &BTreeMap<usize, (f64, f64)>,
    cfg: &LyricAlignConfig,
) -> Result<(Vec<LyricConnector>, usize), LyricAlignError> {
    let mut connectors = Vec::new();
    let mut split_count = 0_usize;

    for (idx, (syllable, start_note_idx, end_note_idx)) in placed_with_span.iter().enumerate() {
        let start_note = notes
            .get(*start_note_idx)
            .ok_or(LyricAlignError::UnknownNoteRef {
                note_id: syllable.note_id,
            })?;
        let end_note = notes
            .get(*end_note_idx)
            .ok_or(LyricAlignError::UnknownNoteRef {
                note_id: syllable.note_id,
            })?;

        if matches!(syllable.kind, SyllableKind::Begin | SyllableKind::Middle)
            && let Some((next_syl, next_start_idx, _)) = placed_with_span.get(idx + 1)
        {
            let next_note = notes
                .get(*next_start_idx)
                .ok_or(LyricAlignError::UnknownNoteRef {
                    note_id: next_syl.note_id,
                })?;
            let y_sp = syllable.baseline_y_sp + cfg.hyphen_y_offset_sp;
            if start_note.system_index == next_note.system_index {
                let positions =
                    compute_hyphen_positions_sp(syllable.right_x_sp, next_syl.left_x_sp, cfg)?;
                connectors.push(LyricConnector {
                    verse,
                    kind: ConnectorKind::Hyphen,
                    system_index: start_note.system_index,
                    break_role: SystemBreakRole::Whole,
                    start_note_id: start_note.note_id,
                    end_note_id: next_note.note_id,
                    x_positions_sp: positions,
                    start_x_sp: syllable.right_x_sp,
                    end_x_sp: next_syl.left_x_sp,
                    y_sp,
                });
            } else {
                split_count += 1;
                let (_, start_sys_right) = system_bounds
                    .get(&start_note.system_index)
                    .copied()
                    .unwrap_or((start_note.x_sp, start_note.x_sp + start_note.head_width_sp));
                let first_end = start_sys_right + cfg.system_right_margin_pad_sp;
                let first_pos = compute_hyphen_positions_sp(syllable.right_x_sp, first_end, cfg)?;
                connectors.push(LyricConnector {
                    verse,
                    kind: ConnectorKind::Hyphen,
                    system_index: start_note.system_index,
                    break_role: SystemBreakRole::StartHalf,
                    start_note_id: start_note.note_id,
                    end_note_id: next_note.note_id,
                    x_positions_sp: first_pos,
                    start_x_sp: syllable.right_x_sp,
                    end_x_sp: first_end,
                    y_sp,
                });

                let (next_sys_left, _) = system_bounds
                    .get(&next_note.system_index)
                    .copied()
                    .unwrap_or((next_note.x_sp, next_note.x_sp + next_note.head_width_sp));
                let second_start = next_sys_left - cfg.system_left_margin_pad_sp;
                let second_pos =
                    compute_hyphen_positions_sp(second_start, next_syl.left_x_sp, cfg)?;
                connectors.push(LyricConnector {
                    verse,
                    kind: ConnectorKind::Hyphen,
                    system_index: next_note.system_index,
                    break_role: SystemBreakRole::EndHalf,
                    start_note_id: start_note.note_id,
                    end_note_id: next_note.note_id,
                    x_positions_sp: second_pos,
                    start_x_sp: second_start,
                    end_x_sp: next_syl.left_x_sp,
                    y_sp: next_syl.baseline_y_sp + cfg.hyphen_y_offset_sp,
                });
            }
        }

        if end_note_idx > start_note_idx {
            if start_note.system_index == end_note.system_index {
                let start_x = syllable.right_x_sp + cfg.extender_end_pad_sp;
                let end_x = end_note.x_sp + end_note.head_width_sp;
                if end_x - start_x >= cfg.extender_min_len_sp {
                    connectors.push(LyricConnector {
                        verse,
                        kind: ConnectorKind::Extender,
                        system_index: start_note.system_index,
                        break_role: SystemBreakRole::Whole,
                        start_note_id: start_note.note_id,
                        end_note_id: end_note.note_id,
                        x_positions_sp: vec![start_x, end_x],
                        start_x_sp: start_x,
                        end_x_sp: end_x,
                        y_sp: syllable.baseline_y_sp,
                    });
                }
            } else if end_note.system_index > start_note.system_index {
                split_count += 1;
                for sys in start_note.system_index..=end_note.system_index {
                    let (sys_left, sys_right) = system_bounds
                        .get(&sys)
                        .copied()
                        .unwrap_or((start_note.x_sp, end_note.x_sp + end_note.head_width_sp));
                    let (seg_start, seg_end, role) = if sys == start_note.system_index {
                        (
                            syllable.right_x_sp + cfg.extender_end_pad_sp,
                            sys_right + cfg.system_right_margin_pad_sp,
                            SystemBreakRole::StartHalf,
                        )
                    } else if sys == end_note.system_index {
                        (
                            sys_left - cfg.system_left_margin_pad_sp,
                            end_note.x_sp + end_note.head_width_sp,
                            SystemBreakRole::EndHalf,
                        )
                    } else {
                        (
                            sys_left - cfg.system_left_margin_pad_sp,
                            sys_right + cfg.system_right_margin_pad_sp,
                            SystemBreakRole::ContinueHalf,
                        )
                    };
                    if seg_end > seg_start {
                        connectors.push(LyricConnector {
                            verse,
                            kind: ConnectorKind::Extender,
                            system_index: sys,
                            break_role: role,
                            start_note_id: start_note.note_id,
                            end_note_id: end_note.note_id,
                            x_positions_sp: vec![seg_start, seg_end],
                            start_x_sp: seg_start,
                            end_x_sp: seg_end,
                            y_sp: syllable.baseline_y_sp,
                        });
                    }
                }
            } else {
                return Err(LyricAlignError::CrossSystemSpanMismatch {
                    start_note_id: start_note.note_id,
                    end_note_id: end_note.note_id,
                });
            }
        }
    }

    Ok((connectors, split_count))
}

pub fn verify_zero_overlap(
    layout: &LyricSystemLayout,
    min_gap_sp: f64,
) -> Result<(), LyricAlignError> {
    let mut by_verse: BTreeMap<u8, Vec<&PlacedSyllable>> = BTreeMap::new();
    for syl in &layout.syllables {
        by_verse.entry(syl.verse).or_default().push(syl);
    }
    for (verse, mut items) in by_verse {
        items.sort_by(|a, b| {
            a.anchor_x_sp
                .total_cmp(&b.anchor_x_sp)
                .then_with(|| a.token_index.cmp(&b.token_index))
        });
        for pair in items.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if right.left_x_sp - left.right_x_sp + 1e-6 < min_gap_sp {
                return Err(LyricAlignError::InvalidSyllableSequence {
                    verse,
                    reason: "相邻歌词音节包围盒存在碰撞或间距不足",
                });
            }
        }
    }
    Ok(())
}

pub fn align_and_layout_lyrics(
    notes: &[NoteAnchor],
    tokens: &[LyricSyllableToken],
    cfg: &LyricAlignConfig,
) -> Result<LyricLayoutReport, LyricAlignError> {
    cfg.validate()?;
    validate_notes(notes)?;

    let mut system_lowest_y: BTreeMap<usize, f64> = BTreeMap::new();
    let mut system_bounds: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
    for note in notes {
        let entry = system_lowest_y
            .entry(note.system_index)
            .or_insert(note.lowest_y_sp);
        if note.lowest_y_sp > *entry {
            *entry = note.lowest_y_sp;
        }
        let bounds = system_bounds
            .entry(note.system_index)
            .or_insert((note.x_sp, note.x_sp + note.head_width_sp));
        if note.x_sp < bounds.0 {
            bounds.0 = note.x_sp;
        }
        let right = note.x_sp + note.head_width_sp;
        if right > bounds.1 {
            bounds.1 = right;
        }
    }

    let mut tokens_by_verse: BTreeMap<u8, Vec<&LyricSyllableToken>> = BTreeMap::new();
    let mut seen_tokens: BTreeSet<(u8, usize)> = BTreeSet::new();
    for token in tokens {
        if token.verse == 0 || token.verse > cfg.max_verse_count {
            return Err(LyricAlignError::InvalidVerseIndex { verse: token.verse });
        }
        if !seen_tokens.insert((token.verse, token.token_index)) {
            return Err(LyricAlignError::DuplicateLyricToken {
                verse: token.verse,
                token_index: token.token_index,
            });
        }
        tokens_by_verse.entry(token.verse).or_default().push(token);
    }

    let active_verses: Vec<u8> = tokens_by_verse.keys().copied().collect();
    let mut baseline_by_sys_verse: BTreeMap<usize, BTreeMap<u8, f64>> = BTreeMap::new();
    for (sys, lowest_y) in &system_lowest_y {
        let mut verse_map = BTreeMap::new();
        for (line_idx, verse) in active_verses.iter().enumerate() {
            let y = *lowest_y
                + cfg.min_note_clear_below_sp
                + line_idx as f64 * cfg.verse_line_spacing_sp;
            verse_map.insert(*verse, y);
        }
        baseline_by_sys_verse.insert(*sys, verse_map);
    }

    let singable_indices: Vec<usize> = notes
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.is_rest)
        .map(|(i, _)| i)
        .collect();

    let mut sys_syllables: BTreeMap<usize, Vec<PlacedSyllable>> = BTreeMap::new();
    let mut sys_connectors: BTreeMap<usize, Vec<LyricConnector>> = BTreeMap::new();
    let mut sys_iters: BTreeMap<usize, usize> = BTreeMap::new();
    let mut global_clearances: BTreeMap<u64, ColumnClearance> = BTreeMap::new();
    let mut total_syllables = 0_usize;
    let mut split_cross_system_connectors = 0_usize;

    for (verse, mut verse_tokens) in tokens_by_verse {
        verse_tokens.sort_by_key(|t| t.token_index);
        let mut cursor = 0_usize;
        let mut placed_with_span: Vec<(PlacedSyllable, usize, usize)> = Vec::new();

        for token in verse_tokens {
            if cursor >= singable_indices.len() {
                return Err(LyricAlignError::InvalidSyllableSequence {
                    verse,
                    reason: "歌词音节数量超出可对齐的音符数量",
                });
            }
            let start_note_idx = singable_indices[cursor];
            let mut end_note_idx = start_note_idx;
            let mut consumed = 1_usize;

            let mut auto_advance = 0_usize;
            let mut check_idx = start_note_idx;
            while check_idx + 1 < notes.len() {
                let current_note = notes[check_idx];
                if current_note.tie_to_next || current_note.slur_melisma {
                    let next_idx = check_idx + 1;
                    if !notes[next_idx].is_rest {
                        auto_advance += 1;
                    }
                    check_idx = next_idx;
                } else {
                    break;
                }
            }

            let target_extra = token.melisma_count.max(auto_advance);
            for _ in 0..target_extra {
                if cursor + consumed < singable_indices.len() {
                    end_note_idx = singable_indices[cursor + consumed];
                    consumed += 1;
                }
            }
            cursor += consumed;

            let note = notes[start_note_idx];
            let width_sp = estimate_syllable_width_sp(&token.text, cfg)?;
            let anchor_x_sp = note.x_sp + note.head_width_sp * 0.5;
            let offset = anchor_offset_sp(&token.text, width_sp, token.anchor, cfg);
            let left_x_sp = anchor_x_sp + offset;
            let right_x_sp = left_x_sp + width_sp;
            let baseline_y_sp = baseline_by_sys_verse
                .get(&note.system_index)
                .and_then(|m| m.get(&verse))
                .copied()
                .unwrap_or(note.lowest_y_sp + cfg.min_note_clear_below_sp);

            placed_with_span.push((
                PlacedSyllable {
                    verse,
                    token_index: token.token_index,
                    note_id: note.note_id,
                    system_index: note.system_index,
                    text: token.text.clone(),
                    kind: token.kind,
                    anchor_x_sp,
                    left_x_sp,
                    right_x_sp,
                    width_sp,
                    baseline_y_sp,
                    shift_x_sp: 0.0,
                    column_extra_left_sp: (anchor_x_sp - left_x_sp).max(0.0),
                    column_extra_right_sp: (right_x_sp - anchor_x_sp).max(0.0),
                },
                start_note_idx,
                end_note_idx,
            ));
        }

        let mut sys_indices: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (idx, (syl, _, _)) in placed_with_span.iter().enumerate() {
            sys_indices.entry(syl.system_index).or_default().push(idx);
        }

        for (sys, indices) in sys_indices {
            let mut iters_used = 0_usize;
            for iter in 0..cfg.max_collision_iters {
                let mut adjusted = false;
                for pair in indices.windows(2) {
                    let i_left = pair[0];
                    let i_right = pair[1];
                    let left_right_edge = placed_with_span[i_left].0.right_x_sp;
                    let right_left_edge = placed_with_span[i_right].0.left_x_sp;
                    let deficit = left_right_edge + cfg.min_syllable_gap_sp - right_left_edge;
                    if deficit > 1e-6 {
                        adjusted = true;
                        let shift = deficit;
                        let right = &mut placed_with_span[i_right].0;
                        right.left_x_sp += shift;
                        right.right_x_sp += shift;
                        right.shift_x_sp += shift;
                        right.column_extra_right_sp =
                            (right.right_x_sp - right.anchor_x_sp).max(0.0);
                        right.column_extra_left_sp = (right.anchor_x_sp - right.left_x_sp).max(0.0);
                    }
                }
                iters_used = iter + 1;
                if !adjusted {
                    break;
                }
            }
            let max_iter = sys_iters.entry(sys).or_insert(0);
            if iters_used > *max_iter {
                *max_iter = iters_used;
            }
        }

        let (verse_connectors, split_n) =
            build_connectors_for_verse(verse, &placed_with_span, notes, &system_bounds, cfg)?;
        split_cross_system_connectors += split_n;
        for conn in verse_connectors {
            sys_connectors
                .entry(conn.system_index)
                .or_default()
                .push(conn);
        }

        for (syl, _, _) in placed_with_span {
            let required_left = syl.width_sp * 0.5 + cfg.min_syllable_gap_sp * 0.5;
            let required_right = syl.width_sp * 0.5 + cfg.min_syllable_gap_sp * 0.5;
            let clearance = global_clearances
                .entry(syl.note_id)
                .or_insert(ColumnClearance {
                    note_id: syl.note_id,
                    required_left_sp: 0.0,
                    required_right_sp: 0.0,
                    recommended_min_width_sp: 0.0,
                });
            if required_left > clearance.required_left_sp {
                clearance.required_left_sp = required_left;
            }
            if required_right > clearance.required_right_sp {
                clearance.required_right_sp = required_right;
            }
            clearance.recommended_min_width_sp =
                clearance.required_left_sp + clearance.required_right_sp;

            total_syllables += 1;
            sys_syllables.entry(syl.system_index).or_default().push(syl);
        }
    }

    let mut systems = Vec::new();
    let mut total_hyphens = 0_usize;
    let mut total_extenders = 0_usize;
    let mut unresolved_overlaps = 0_usize;

    for sys_idx in system_bounds.keys().copied() {
        let syllables = sys_syllables.remove(&sys_idx).unwrap_or_default();
        let connectors = sys_connectors.remove(&sys_idx).unwrap_or_default();
        let baseline_y_by_verse = baseline_by_sys_verse.remove(&sys_idx).unwrap_or_default();
        let collision_iterations_used = sys_iters.remove(&sys_idx).unwrap_or(0);

        let mut max_shift_abs_sp = 0.0_f64;
        let mut local_clearances = BTreeMap::new();
        for syl in &syllables {
            let abs_shift = syl.shift_x_sp.abs();
            if abs_shift > max_shift_abs_sp {
                max_shift_abs_sp = abs_shift;
            }
            if let Some(c) = global_clearances.get(&syl.note_id) {
                local_clearances.insert(syl.note_id, *c);
            }
        }

        for conn in &connectors {
            match conn.kind {
                ConnectorKind::Hyphen => total_hyphens += conn.x_positions_sp.len(),
                ConnectorKind::Extender => total_extenders += 1,
                ConnectorKind::None => {}
            }
        }

        let sys_layout = LyricSystemLayout {
            system_index: sys_idx,
            baseline_y_by_verse,
            syllables,
            connectors,
            column_clearances: local_clearances,
            max_shift_abs_sp,
            collision_iterations_used,
        };
        if verify_zero_overlap(&sys_layout, cfg.min_syllable_gap_sp).is_err() {
            unresolved_overlaps += 1;
        }
        systems.push(sys_layout);
    }

    Ok(LyricLayoutReport {
        systems,
        total_syllables,
        total_hyphens,
        total_extenders,
        split_cross_system_connectors,
        column_clearances: global_clearances,
        unresolved_overlaps,
    })
}

#[cfg(test)]
mod tests;
