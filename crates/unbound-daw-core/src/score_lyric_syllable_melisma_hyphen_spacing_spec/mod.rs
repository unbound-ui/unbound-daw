use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyllabicKind {
    Single,
    Begin,
    Middle,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricAlignment {
    NoteCenter,
    LeftEdge,
    PunctuationExcluded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricStylePreset {
    StandardScore,
    ChoralCompact,
    LeadSheetWide,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LyricStyleSpec {
    pub staff_space_mm: f64,
    pub verse_line_spacing_sp: f64,
    pub min_clearance_below_staff_sp: f64,
    pub min_syllable_gap_sp: f64,
    pub hyphen_width_sp: f64,
    pub hyphen_stroke_thickness_sp: f64,
    pub hyphen_baseline_offset_sp: f64,
    pub max_hyphen_gap_sp: f64,
    pub min_hyphen_edge_clearance_sp: f64,
    pub melisma_min_length_sp: f64,
    pub melisma_thickness_sp: f64,
    pub melisma_start_gap_sp: f64,
    pub melisma_end_pad_sp: f64,
    pub system_break_hyphen_overflow_sp: f64,
    pub system_break_melisma_lead_sp: f64,
}

impl LyricStyleSpec {
    pub fn from_preset(preset: LyricStylePreset) -> Self {
        match preset {
            LyricStylePreset::StandardScore => Self {
                staff_space_mm: 1.75,
                verse_line_spacing_sp: 2.1,
                min_clearance_below_staff_sp: 1.4,
                min_syllable_gap_sp: 0.25,
                hyphen_width_sp: 0.55,
                hyphen_stroke_thickness_sp: 0.12,
                hyphen_baseline_offset_sp: 0.28,
                max_hyphen_gap_sp: 6.0,
                min_hyphen_edge_clearance_sp: 0.30,
                melisma_min_length_sp: 0.80,
                melisma_thickness_sp: 0.10,
                melisma_start_gap_sp: 0.15,
                melisma_end_pad_sp: 0.35,
                system_break_hyphen_overflow_sp: 0.55,
                system_break_melisma_lead_sp: 0.45,
            },
            LyricStylePreset::ChoralCompact => Self {
                staff_space_mm: 1.60,
                verse_line_spacing_sp: 1.9,
                min_clearance_below_staff_sp: 1.25,
                min_syllable_gap_sp: 0.25,
                hyphen_width_sp: 0.48,
                hyphen_stroke_thickness_sp: 0.11,
                hyphen_baseline_offset_sp: 0.25,
                max_hyphen_gap_sp: 5.0,
                min_hyphen_edge_clearance_sp: 0.25,
                melisma_min_length_sp: 0.65,
                melisma_thickness_sp: 0.09,
                melisma_start_gap_sp: 0.12,
                melisma_end_pad_sp: 0.30,
                system_break_hyphen_overflow_sp: 0.45,
                system_break_melisma_lead_sp: 0.38,
            },
            LyricStylePreset::LeadSheetWide => Self {
                staff_space_mm: 1.90,
                verse_line_spacing_sp: 2.35,
                min_clearance_below_staff_sp: 1.6,
                min_syllable_gap_sp: 0.32,
                hyphen_width_sp: 0.62,
                hyphen_stroke_thickness_sp: 0.13,
                hyphen_baseline_offset_sp: 0.30,
                max_hyphen_gap_sp: 7.0,
                min_hyphen_edge_clearance_sp: 0.35,
                melisma_min_length_sp: 0.90,
                melisma_thickness_sp: 0.11,
                melisma_start_gap_sp: 0.18,
                melisma_end_pad_sp: 0.40,
                system_break_hyphen_overflow_sp: 0.60,
                system_break_melisma_lead_sp: 0.50,
            },
        }
    }

    pub fn validate(&self) -> Result<(), LyricSpacingError> {
        check_finite_range("五线谱线距", self.staff_space_mm, 0.8, 3.5)?;
        check_finite_range("歌词段间基线距", self.verse_line_spacing_sp, 1.5, 4.0)?;
        check_finite_range(
            "谱表下方最小净空",
            self.min_clearance_below_staff_sp,
            1.0,
            4.0,
        )?;
        check_finite_range("相邻音节最小水平间距", self.min_syllable_gap_sp, 0.25, 2.0)?;
        check_finite_range("连字符宽度", self.hyphen_width_sp, 0.2, 1.5)?;
        check_finite_range("连字符线宽", self.hyphen_stroke_thickness_sp, 0.05, 0.35)?;
        check_finite_range("连字符基线偏移", self.hyphen_baseline_offset_sp, 0.0, 0.8)?;
        check_finite_range("连字符最大间距", self.max_hyphen_gap_sp, 2.0, 16.0)?;
        check_finite_range(
            "连字符最小边距",
            self.min_hyphen_edge_clearance_sp,
            0.1,
            1.5,
        )?;
        check_finite_range("拖腔延伸线最小长度", self.melisma_min_length_sp, 0.3, 4.0)?;
        check_finite_range("拖腔延伸线线宽", self.melisma_thickness_sp, 0.05, 0.30)?;
        check_finite_range("拖腔延伸线起点间隙", self.melisma_start_gap_sp, 0.05, 1.0)?;
        check_finite_range("拖腔延伸线终点余量", self.melisma_end_pad_sp, 0.0, 1.5)?;
        check_finite_range(
            "跨行连字符溢出偏移",
            self.system_break_hyphen_overflow_sp,
            0.2,
            1.5,
        )?;
        check_finite_range(
            "跨行拖腔前导偏移",
            self.system_break_melisma_lead_sp,
            0.1,
            1.5,
        )?;
        Ok(())
    }

    pub fn sp_to_mm(&self, value_sp: f64) -> f64 {
        value_sp * self.staff_space_mm
    }
}

impl Default for LyricStyleSpec {
    fn default() -> Self {
        Self::from_preset(LyricStylePreset::StandardScore)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricTokenInput {
    pub token_id: u64,
    pub verse_index: u32,
    pub system_index: u32,
    pub column_index: u32,
    pub note_center_x_sp: f64,
    pub notehead_right_x_sp: f64,
    pub lowest_content_y_sp: f64,
    pub text: String,
    pub text_width_sp: f64,
    pub syllabic: SyllabicKind,
    pub alignment: LyricAlignment,
    pub melisma_end_system: Option<u32>,
    pub melisma_end_x_sp: Option<f64>,
    pub system_break_left_margin_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedSyllable {
    pub token_id: u64,
    pub verse_index: u32,
    pub system_index: u32,
    pub column_index: u32,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub baseline_y_sp: f64,
    pub text: String,
    pub syllabic: SyllabicKind,
    pub punctuation_shift_sp: f64,
    pub pushed_right_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HyphenSegment {
    pub from_token_id: u64,
    pub to_token_id: u64,
    pub verse_index: u32,
    pub system_index: u32,
    pub center_x_sp: f64,
    pub baseline_y_sp: f64,
    pub width_sp: f64,
    pub thickness_sp: f64,
    pub is_system_break: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MelismaLineSegment {
    pub token_id: u64,
    pub verse_index: u32,
    pub system_index: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub thickness_sp: f64,
    pub is_open_end: bool,
    pub is_continuation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnWidthAdjustment {
    pub system_index: u32,
    pub column_index: u32,
    pub min_required_gap_sp: f64,
    pub added_width_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerseBaselineInfo {
    pub system_index: u32,
    pub verse_index: u32,
    pub baseline_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutResult {
    pub syllables: Vec<PlacedSyllable>,
    pub hyphens: Vec<HyphenSegment>,
    pub melismas: Vec<MelismaLineSegment>,
    pub column_adjustments: Vec<ColumnWidthAdjustment>,
    pub verse_baselines: Vec<VerseBaselineInfo>,
    pub min_observed_gap_sp: Option<f64>,
    pub pushed_syllable_count: usize,
    pub hyphen_count: usize,
    pub melisma_count: usize,
    pub fingerprint_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricAuditReport {
    pub overlap_count: usize,
    pub gap_violation_count: usize,
    pub baseline_order_violation_count: usize,
    pub invalid_melisma_count: usize,
    pub is_clean: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LyricSpacingError {
    OutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidFloat {
        field: String,
    },
    DuplicateTokenId {
        token_id: u64,
    },
    InvalidVerseIndex {
        token_id: u64,
        verse_index: u32,
    },
    EmptyLyricText {
        token_id: u64,
    },
    InvalidTextWidth {
        token_id: u64,
        width_sp: f64,
    },
    InvalidMelismaTarget {
        token_id: u64,
    },
}

impl LyricSpacingError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => format!("{field}数值越界：当前 {value:.3}，允许范围 [{min:.3}, {max:.3}]"),
            Self::InvalidFloat { field } => format!("{field}包含非有限浮点数（NaN 或无穷大）"),
            Self::DuplicateTokenId { token_id } => format!("存在重复的歌词音节编号：{token_id}"),
            Self::InvalidVerseIndex {
                token_id,
                verse_index,
            } => format!("歌词音节 {token_id} 的段号无效：{verse_index}，必须大于等于 1"),
            Self::EmptyLyricText { token_id } => format!("歌词音节 {token_id} 的文本内容为空"),
            Self::InvalidTextWidth { token_id, width_sp } => {
                format!("歌词音节 {token_id} 的估算宽度无效：{width_sp:.3} sp")
            }
            Self::InvalidMelismaTarget { token_id } => {
                format!("歌词音节 {token_id} 的拖腔终点坐标或跨行目标无效")
            }
        }
    }
}

impl fmt::Display for LyricSpacingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for LyricSpacingError {}

fn check_finite_range(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), LyricSpacingError> {
    if !value.is_finite() {
        return Err(LyricSpacingError::InvalidFloat {
            field: field.to_string(),
        });
    }
    if value < min || value > max {
        return Err(LyricSpacingError::OutOfRange {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn is_trailing_punctuation(ch: char) -> bool {
    matches!(
        ch,
        ',' | '.'
            | ';'
            | ':'
            | '!'
            | '?'
            | '，'
            | '。'
            | '；'
            | '：'
            | '！'
            | '？'
            | '”'
            | '’'
            | '」'
            | '』'
            | ')'
            | '）'
    )
}

pub fn punctuation_visual_ratio(text: &str) -> f64 {
    let total_chars = text.chars().count();
    if total_chars == 0 {
        return 1.0;
    }
    let trimmed = text.trim_end_matches(is_trailing_punctuation);
    let core_chars = trimmed.chars().count();
    if core_chars == 0 || core_chars == total_chars {
        return 1.0;
    }
    (core_chars as f64) / (total_chars as f64)
}

fn validate_tokens(tokens: &[LyricTokenInput]) -> Result<(), LyricSpacingError> {
    let mut seen_ids = BTreeSet::new();
    for token in tokens {
        if !seen_ids.insert(token.token_id) {
            return Err(LyricSpacingError::DuplicateTokenId {
                token_id: token.token_id,
            });
        }
        if token.verse_index == 0 {
            return Err(LyricSpacingError::InvalidVerseIndex {
                token_id: token.token_id,
                verse_index: token.verse_index,
            });
        }
        if token.text.trim().is_empty() {
            return Err(LyricSpacingError::EmptyLyricText {
                token_id: token.token_id,
            });
        }
        if !token.note_center_x_sp.is_finite() {
            return Err(LyricSpacingError::InvalidFloat {
                field: format!("歌词音节 {} 音符中心坐标", token.token_id),
            });
        }
        if !token.notehead_right_x_sp.is_finite() {
            return Err(LyricSpacingError::InvalidFloat {
                field: format!("歌词音节 {} 符头右沿坐标", token.token_id),
            });
        }
        if !token.lowest_content_y_sp.is_finite() {
            return Err(LyricSpacingError::InvalidFloat {
                field: format!("歌词音节 {} 谱行最低内容坐标", token.token_id),
            });
        }
        if !token.system_break_left_margin_sp.is_finite() {
            return Err(LyricSpacingError::InvalidFloat {
                field: format!("歌词音节 {} 跨行左边界坐标", token.token_id),
            });
        }
        if !token.text_width_sp.is_finite() || token.text_width_sp <= 0.0 {
            return Err(LyricSpacingError::InvalidTextWidth {
                token_id: token.token_id,
                width_sp: token.text_width_sp,
            });
        }
        if let Some(end_x) = token.melisma_end_x_sp {
            if !end_x.is_finite() {
                return Err(LyricSpacingError::InvalidMelismaTarget {
                    token_id: token.token_id,
                });
            }
            if let Some(end_sys) = token.melisma_end_system
                && end_sys < token.system_index
            {
                return Err(LyricSpacingError::InvalidMelismaTarget {
                    token_id: token.token_id,
                });
            }
        }
    }
    Ok(())
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(1099511628211);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let quantized = (value * 10000.0).round() as i64;
    fnv1a_update_u64(hash, quantized as u64);
}

fn compute_fingerprint(
    syllables: &[PlacedSyllable],
    hyphens: &[HyphenSegment],
    melismas: &[MelismaLineSegment],
) -> u64 {
    let mut hash = 14695981039346656037u64;
    for s in syllables {
        fnv1a_update_u64(&mut hash, s.token_id);
        fnv1a_update_u64(&mut hash, u64::from(s.system_index));
        fnv1a_update_u64(&mut hash, u64::from(s.verse_index));
        fnv1a_update_f64(&mut hash, s.left_x_sp);
        fnv1a_update_f64(&mut hash, s.right_x_sp);
        fnv1a_update_f64(&mut hash, s.baseline_y_sp);
    }
    for h in hyphens {
        fnv1a_update_u64(&mut hash, h.from_token_id);
        fnv1a_update_u64(&mut hash, h.to_token_id);
        fnv1a_update_f64(&mut hash, h.center_x_sp);
        fnv1a_update_f64(&mut hash, h.baseline_y_sp);
    }
    for m in melismas {
        fnv1a_update_u64(&mut hash, m.token_id);
        fnv1a_update_f64(&mut hash, m.start_x_sp);
        fnv1a_update_f64(&mut hash, m.end_x_sp);
        fnv1a_update_f64(&mut hash, m.baseline_y_sp);
    }
    hash
}

fn requires_hyphen_after(kind: SyllabicKind) -> bool {
    matches!(kind, SyllabicKind::Begin | SyllabicKind::Middle)
}

fn requires_hyphen_before(kind: SyllabicKind) -> bool {
    matches!(kind, SyllabicKind::Middle | SyllabicKind::End)
}

pub fn layout_lyrics(
    tokens: &[LyricTokenInput],
    style: &LyricStyleSpec,
) -> Result<LyricLayoutResult, LyricSpacingError> {
    style.validate()?;
    validate_tokens(tokens)?;

    let mut system_lowest_y: BTreeMap<u32, f64> = BTreeMap::new();
    let mut system_verses: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();

    for token in tokens {
        system_lowest_y
            .entry(token.system_index)
            .and_modify(|cur| {
                if token.lowest_content_y_sp > *cur {
                    *cur = token.lowest_content_y_sp;
                }
            })
            .or_insert(token.lowest_content_y_sp);
        system_verses
            .entry(token.system_index)
            .or_default()
            .insert(token.verse_index);
    }

    let mut baseline_map: BTreeMap<(u32, u32), f64> = BTreeMap::new();
    let mut verse_baselines = Vec::new();
    for (system_index, verses) in &system_verses {
        let lowest = system_lowest_y.get(system_index).copied().unwrap_or(0.0);
        let verse1_y = lowest + style.min_clearance_below_staff_sp;
        for &verse_index in verses {
            let baseline_y_sp = verse1_y + f64::from(verse_index - 1) * style.verse_line_spacing_sp;
            baseline_map.insert((*system_index, verse_index), baseline_y_sp);
            verse_baselines.push(VerseBaselineInfo {
                system_index: *system_index,
                verse_index,
                baseline_y_sp,
            });
        }
    }

    let mut grouped_by_verse: BTreeMap<u32, Vec<&LyricTokenInput>> = BTreeMap::new();
    for token in tokens {
        grouped_by_verse
            .entry(token.verse_index)
            .or_default()
            .push(token);
    }

    let mut placed_syllables = Vec::with_capacity(tokens.len());
    let mut hyphens = Vec::new();
    let mut melismas = Vec::new();
    let mut column_adjustments = Vec::new();
    let mut min_observed_gap_sp: Option<f64> = None;
    let mut pushed_syllable_count = 0usize;

    for (verse_index, verse_tokens) in &mut grouped_by_verse {
        verse_tokens.sort_by_key(|t| (t.system_index, t.column_index, t.token_id));

        let mut prev_placed: Option<(PlacedSyllable, &LyricTokenInput)> = None;

        for token in verse_tokens.iter().copied() {
            let baseline_y_sp = baseline_map
                .get(&(token.system_index, *verse_index))
                .copied()
                .unwrap_or(style.min_clearance_below_staff_sp);

            let (base_left, punctuation_shift_sp) = match token.alignment {
                LyricAlignment::NoteCenter => {
                    (token.note_center_x_sp - token.text_width_sp * 0.5, 0.0)
                }
                LyricAlignment::LeftEdge => (token.note_center_x_sp, 0.0),
                LyricAlignment::PunctuationExcluded => {
                    let ratio = punctuation_visual_ratio(&token.text);
                    let visual_core_width = token.text_width_sp * ratio;
                    let shift = (token.text_width_sp - visual_core_width) * 0.5;
                    (token.note_center_x_sp - visual_core_width * 0.5, shift)
                }
            };

            let mut left_x_sp = base_left;
            let mut pushed_right_sp = 0.0;

            if let Some((ref prev, prev_tok)) = prev_placed {
                let same_system = prev.system_index == token.system_index;
                let has_hyphen_link =
                    requires_hyphen_after(prev.syllabic) && requires_hyphen_before(token.syllabic);

                if same_system {
                    let required_gap = if has_hyphen_link {
                        let hyphen_min =
                            style.hyphen_width_sp + style.min_hyphen_edge_clearance_sp * 2.0;
                        style.min_syllable_gap_sp.max(hyphen_min)
                    } else {
                        style.min_syllable_gap_sp
                    };

                    let current_gap = left_x_sp - prev.right_x_sp;
                    if current_gap < required_gap {
                        let delta = required_gap - current_gap;
                        left_x_sp += delta;
                        pushed_right_sp = delta;
                        pushed_syllable_count += 1;
                        column_adjustments.push(ColumnWidthAdjustment {
                            system_index: token.system_index,
                            column_index: token.column_index,
                            min_required_gap_sp: required_gap,
                            added_width_sp: delta,
                        });
                    }

                    let final_gap = left_x_sp - prev.right_x_sp;
                    min_observed_gap_sp = Some(match min_observed_gap_sp {
                        Some(m) => m.min(final_gap),
                        None => final_gap,
                    });

                    if has_hyphen_link {
                        let avail = final_gap - style.min_hyphen_edge_clearance_sp * 2.0;
                        let count = if avail <= style.max_hyphen_gap_sp {
                            1usize
                        } else {
                            ((avail / style.max_hyphen_gap_sp).ceil() as usize).max(1)
                        };
                        let step = final_gap / ((count + 1) as f64);
                        let hyphen_y = baseline_y_sp - style.hyphen_baseline_offset_sp;
                        for idx in 1..=count {
                            let center_x = prev.right_x_sp + step * (idx as f64);
                            hyphens.push(HyphenSegment {
                                from_token_id: prev.token_id,
                                to_token_id: token.token_id,
                                verse_index: *verse_index,
                                system_index: token.system_index,
                                center_x_sp: center_x,
                                baseline_y_sp: hyphen_y,
                                width_sp: style.hyphen_width_sp,
                                thickness_sp: style.hyphen_stroke_thickness_sp,
                                is_system_break: false,
                            });
                        }
                    }
                } else if has_hyphen_link {
                    let prev_hyphen_y = prev.baseline_y_sp - style.hyphen_baseline_offset_sp;
                    hyphens.push(HyphenSegment {
                        from_token_id: prev.token_id,
                        to_token_id: token.token_id,
                        verse_index: *verse_index,
                        system_index: prev.system_index,
                        center_x_sp: prev.right_x_sp
                            + style.min_hyphen_edge_clearance_sp
                            + style.system_break_hyphen_overflow_sp * 0.5,
                        baseline_y_sp: prev_hyphen_y,
                        width_sp: style.hyphen_width_sp,
                        thickness_sp: style.hyphen_stroke_thickness_sp,
                        is_system_break: true,
                    });

                    let next_hyphen_y = baseline_y_sp - style.hyphen_baseline_offset_sp;
                    hyphens.push(HyphenSegment {
                        from_token_id: prev.token_id,
                        to_token_id: token.token_id,
                        verse_index: *verse_index,
                        system_index: token.system_index,
                        center_x_sp: left_x_sp
                            - style.min_hyphen_edge_clearance_sp
                            - style.hyphen_width_sp * 0.5,
                        baseline_y_sp: next_hyphen_y,
                        width_sp: style.hyphen_width_sp,
                        thickness_sp: style.hyphen_stroke_thickness_sp,
                        is_system_break: true,
                    });
                }
                let _ = prev_tok;
            }

            let right_x_sp = left_x_sp + token.text_width_sp;
            let placed = PlacedSyllable {
                token_id: token.token_id,
                verse_index: *verse_index,
                system_index: token.system_index,
                column_index: token.column_index,
                left_x_sp,
                right_x_sp,
                baseline_y_sp,
                text: token.text.clone(),
                syllabic: token.syllabic,
                punctuation_shift_sp,
                pushed_right_sp,
            };

            if let Some(end_x) = token.melisma_end_x_sp {
                let end_sys = token.melisma_end_system.unwrap_or(token.system_index);
                let start_x = right_x_sp + style.melisma_start_gap_sp;
                let target_end_x = end_x.max(token.notehead_right_x_sp) + style.melisma_end_pad_sp;

                if end_sys == token.system_index {
                    let length = target_end_x - start_x;
                    if length >= style.melisma_min_length_sp {
                        melismas.push(MelismaLineSegment {
                            token_id: token.token_id,
                            verse_index: *verse_index,
                            system_index: token.system_index,
                            start_x_sp: start_x,
                            end_x_sp: target_end_x,
                            baseline_y_sp,
                            thickness_sp: style.melisma_thickness_sp,
                            is_open_end: false,
                            is_continuation: false,
                        });
                    }
                } else {
                    let open_end_x = (token.notehead_right_x_sp
                        + style.system_break_hyphen_overflow_sp)
                        .max(start_x + style.melisma_min_length_sp);
                    melismas.push(MelismaLineSegment {
                        token_id: token.token_id,
                        verse_index: *verse_index,
                        system_index: token.system_index,
                        start_x_sp: start_x,
                        end_x_sp: open_end_x,
                        baseline_y_sp,
                        thickness_sp: style.melisma_thickness_sp,
                        is_open_end: true,
                        is_continuation: false,
                    });

                    let cont_baseline = baseline_map
                        .get(&(end_sys, *verse_index))
                        .copied()
                        .unwrap_or(baseline_y_sp);
                    let cont_start_x = token
                        .system_break_left_margin_sp
                        .min(target_end_x - style.system_break_melisma_lead_sp);
                    if target_end_x - cont_start_x >= style.melisma_min_length_sp {
                        melismas.push(MelismaLineSegment {
                            token_id: token.token_id,
                            verse_index: *verse_index,
                            system_index: end_sys,
                            start_x_sp: cont_start_x,
                            end_x_sp: target_end_x,
                            baseline_y_sp: cont_baseline,
                            thickness_sp: style.melisma_thickness_sp,
                            is_open_end: false,
                            is_continuation: true,
                        });
                    }
                }
            }

            placed_syllables.push(placed.clone());
            prev_placed = Some((placed, token));
        }
    }

    let hyphen_count = hyphens.len();
    let melisma_count = melismas.len();
    let fingerprint_fnv1a = compute_fingerprint(&placed_syllables, &hyphens, &melismas);

    Ok(LyricLayoutResult {
        syllables: placed_syllables,
        hyphens,
        melismas,
        column_adjustments,
        verse_baselines,
        min_observed_gap_sp,
        pushed_syllable_count,
        hyphen_count,
        melisma_count,
        fingerprint_fnv1a,
    })
}

pub fn audit_lyric_layout(result: &LyricLayoutResult, style: &LyricStyleSpec) -> LyricAuditReport {
    let mut by_sys_verse: BTreeMap<(u32, u32), Vec<&PlacedSyllable>> = BTreeMap::new();
    for s in &result.syllables {
        by_sys_verse
            .entry((s.system_index, s.verse_index))
            .or_default()
            .push(s);
    }

    let mut overlap_count = 0usize;
    let mut gap_violation_count = 0usize;
    for group in by_sys_verse.values_mut() {
        group.sort_by(|a, b| a.left_x_sp.total_cmp(&b.left_x_sp));
        for pair in group.windows(2) {
            let gap = pair[1].left_x_sp - pair[0].right_x_sp;
            if gap < -1e-6 {
                overlap_count += 1;
            }
            if gap + 1e-6 < style.min_syllable_gap_sp {
                gap_violation_count += 1;
            }
        }
    }

    let mut baselines_by_sys: BTreeMap<u32, Vec<(u32, f64)>> = BTreeMap::new();
    for b in &result.verse_baselines {
        baselines_by_sys
            .entry(b.system_index)
            .or_default()
            .push((b.verse_index, b.baseline_y_sp));
    }

    let mut baseline_order_violation_count = 0usize;
    for group in baselines_by_sys.values_mut() {
        group.sort_by_key(|item| item.0);
        for pair in group.windows(2) {
            let expected_delta = f64::from(pair[1].0 - pair[0].0) * style.verse_line_spacing_sp;
            let actual_delta = pair[1].1 - pair[0].1;
            if actual_delta + 1e-6 < expected_delta {
                baseline_order_violation_count += 1;
            }
        }
    }

    let mut invalid_melisma_count = 0usize;
    for m in &result.melismas {
        if m.end_x_sp <= m.start_x_sp
            || m.end_x_sp - m.start_x_sp + 1e-6 < style.melisma_min_length_sp
        {
            invalid_melisma_count += 1;
        }
    }

    let is_clean = overlap_count == 0
        && gap_violation_count == 0
        && baseline_order_violation_count == 0
        && invalid_melisma_count == 0;

    LyricAuditReport {
        overlap_count,
        gap_violation_count,
        baseline_order_violation_count,
        invalid_melisma_count,
        is_clean,
    }
}

#[cfg(test)]
mod tests;
