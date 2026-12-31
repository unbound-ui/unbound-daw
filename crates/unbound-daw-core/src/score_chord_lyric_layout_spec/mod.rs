use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const SCORE_CHORD_LYRIC_SPEC_KEY: &str = "score_chord_lyric_layout_spec_v1";
pub const SCORE_CHORD_LYRIC_SPEC_VERSION: u32 = 1;
pub const DEFAULT_NOTEHEAD_WIDTH_SP: f64 = 1.18;
pub const DEFAULT_STAFF_HEIGHT_SP: f64 = 4.0;
pub const DEFAULT_LYRIC_MIN_GAP_SP: f64 = 0.25;
pub const DEFAULT_LYRIC_HEIGHT_SP: f64 = 1.6;
pub const DEFAULT_LYRIC_TOP_CLEARANCE_SP: f64 = 1.4;
pub const DEFAULT_VERSE_BASELINE_STEP_SP: f64 = 2.1;
pub const DEFAULT_VOICE_BLOCK_GAP_SP: f64 = 0.8;
pub const DEFAULT_HYPHEN_MIN_WIDTH_SP: f64 = 0.55;
pub const DEFAULT_HYPHEN_PAD_SP: f64 = 0.20;
pub const DEFAULT_HYPHEN_Y_RATIO: f64 = 0.35;
pub const DEFAULT_EXTENDER_MIN_LENGTH_SP: f64 = 0.85;
pub const DEFAULT_CHORD_MIN_VERTICAL_GAP_SP: f64 = 1.2;
pub const DEFAULT_CHORD_PREFERRED_VERTICAL_GAP_SP: f64 = 1.5;
pub const DEFAULT_CHORD_HEIGHT_SP: f64 = 1.6;
pub const DEFAULT_CHORD_HORIZONTAL_GAP_SP: f64 = 0.4;
pub const DEFAULT_CHORD_TIER_STEP_SP: f64 = 1.9;
pub const DEFAULT_CHORD_MAX_HORIZONTAL_DRIFT_SP: f64 = 3.0;
pub const DEFAULT_LEDGER_LINE_CLEARANCE_SP: f64 = 0.35;
pub const DEFAULT_ASCII_LYRIC_CHAR_SP: f64 = 0.62;
pub const DEFAULT_CJK_LYRIC_CHAR_SP: f64 = 1.15;
pub const DEFAULT_ASCII_CHORD_CHAR_SP: f64 = 0.72;
pub const DEFAULT_CJK_CHORD_CHAR_SP: f64 = 1.15;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPSILON_SP: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LyricSyllabic {
    Single,
    Begin,
    Middle,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LyricHorizontalAlign {
    CenterOnNotehead,
    LeftAlignToNotehead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordCollisionPolicy {
    ShiftHorizontalOnly,
    LiftTierOnOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LyricLineKey {
    pub part_id: u32,
    pub voice_id: u32,
    pub verse_index: u8,
}

impl LyricLineKey {
    pub const fn new(part_id: u32, voice_id: u32, verse_index: u8) -> Self {
        Self {
            part_id,
            voice_id,
            verse_index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutBoundsSp {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LayoutBoundsSp {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    pub fn is_finite(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }

    pub fn overlaps(&self, other: &Self, tolerance: f64) -> bool {
        let tol = tolerance.max(0.0);
        self.x + tol < other.right()
            && other.x + tol < self.right()
            && self.y + tol < other.bottom()
            && other.y + tol < self.bottom()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordLyricLayoutConfig {
    pub notehead_width_sp: f64,
    pub staff_top_line_y_sp: f64,
    pub staff_height_sp: f64,
    pub lyric_min_gap_sp: f64,
    pub lyric_height_sp: f64,
    pub lyric_top_clearance_sp: f64,
    pub verse_baseline_step_sp: f64,
    pub voice_block_gap_sp: f64,
    pub hyphen_min_width_sp: f64,
    pub hyphen_pad_sp: f64,
    pub extender_min_length_sp: f64,
    pub chord_min_vertical_gap_sp: f64,
    pub chord_preferred_vertical_gap_sp: f64,
    pub chord_height_sp: f64,
    pub chord_horizontal_gap_sp: f64,
    pub chord_tier_step_sp: f64,
    pub chord_max_horizontal_drift_sp: f64,
    pub ledger_line_clearance_sp: f64,
    pub ascii_lyric_char_sp: f64,
    pub cjk_lyric_char_sp: f64,
    pub ascii_chord_char_sp: f64,
    pub cjk_chord_char_sp: f64,
    pub lyric_align: LyricHorizontalAlign,
    pub chord_collision_policy: ChordCollisionPolicy,
}

impl Default for ChordLyricLayoutConfig {
    fn default() -> Self {
        Self {
            notehead_width_sp: DEFAULT_NOTEHEAD_WIDTH_SP,
            staff_top_line_y_sp: 0.0,
            staff_height_sp: DEFAULT_STAFF_HEIGHT_SP,
            lyric_min_gap_sp: DEFAULT_LYRIC_MIN_GAP_SP,
            lyric_height_sp: DEFAULT_LYRIC_HEIGHT_SP,
            lyric_top_clearance_sp: DEFAULT_LYRIC_TOP_CLEARANCE_SP,
            verse_baseline_step_sp: DEFAULT_VERSE_BASELINE_STEP_SP,
            voice_block_gap_sp: DEFAULT_VOICE_BLOCK_GAP_SP,
            hyphen_min_width_sp: DEFAULT_HYPHEN_MIN_WIDTH_SP,
            hyphen_pad_sp: DEFAULT_HYPHEN_PAD_SP,
            extender_min_length_sp: DEFAULT_EXTENDER_MIN_LENGTH_SP,
            chord_min_vertical_gap_sp: DEFAULT_CHORD_MIN_VERTICAL_GAP_SP,
            chord_preferred_vertical_gap_sp: DEFAULT_CHORD_PREFERRED_VERTICAL_GAP_SP,
            chord_height_sp: DEFAULT_CHORD_HEIGHT_SP,
            chord_horizontal_gap_sp: DEFAULT_CHORD_HORIZONTAL_GAP_SP,
            chord_tier_step_sp: DEFAULT_CHORD_TIER_STEP_SP,
            chord_max_horizontal_drift_sp: DEFAULT_CHORD_MAX_HORIZONTAL_DRIFT_SP,
            ledger_line_clearance_sp: DEFAULT_LEDGER_LINE_CLEARANCE_SP,
            ascii_lyric_char_sp: DEFAULT_ASCII_LYRIC_CHAR_SP,
            cjk_lyric_char_sp: DEFAULT_CJK_LYRIC_CHAR_SP,
            ascii_chord_char_sp: DEFAULT_ASCII_CHORD_CHAR_SP,
            cjk_chord_char_sp: DEFAULT_CJK_CHORD_CHAR_SP,
            lyric_align: LyricHorizontalAlign::CenterOnNotehead,
            chord_collision_policy: ChordCollisionPolicy::LiftTierOnOverflow,
        }
    }
}

impl ChordLyricLayoutConfig {
    pub fn validate(&self) -> Result<(), ScoreChordLyricError> {
        let positive_fields = [
            ("音符头宽度", self.notehead_width_sp),
            ("谱表高度", self.staff_height_sp),
            ("歌词行高", self.lyric_height_sp),
            ("歌词段间距", self.verse_baseline_step_sp),
            ("连字符最小宽度", self.hyphen_min_width_sp),
            ("延音线最小长度", self.extender_min_length_sp),
            ("和弦记号高度", self.chord_height_sp),
            ("和弦分层步进", self.chord_tier_step_sp),
            ("ASCII 歌词字符宽度", self.ascii_lyric_char_sp),
            ("CJK 歌词字符宽度", self.cjk_lyric_char_sp),
            ("ASCII 和弦字符宽度", self.ascii_chord_char_sp),
            ("CJK 和弦字符宽度", self.cjk_chord_char_sp),
        ];
        for (field, value) in positive_fields {
            if !value.is_finite() || value <= 0.0 {
                return Err(ScoreChordLyricError::InvalidConfig {
                    field,
                    reason: "必须为大于零的有限数值",
                });
            }
        }
        let non_negative_fields = [
            ("歌词最小水平间距", self.lyric_min_gap_sp),
            ("歌词顶部避让间距", self.lyric_top_clearance_sp),
            ("多声部歌词块间距", self.voice_block_gap_sp),
            ("连字符两侧留白", self.hyphen_pad_sp),
            ("和弦最小垂直间距", self.chord_min_vertical_gap_sp),
            ("和弦首选垂直间距", self.chord_preferred_vertical_gap_sp),
            ("和弦水平间距", self.chord_horizontal_gap_sp),
            ("和弦最大水平偏移", self.chord_max_horizontal_drift_sp),
            ("高音加线避让留白", self.ledger_line_clearance_sp),
        ];
        for (field, value) in non_negative_fields {
            if !value.is_finite() || value < 0.0 {
                return Err(ScoreChordLyricError::InvalidConfig {
                    field,
                    reason: "必须为非负有限数值",
                });
            }
        }
        if !self.staff_top_line_y_sp.is_finite() {
            return Err(ScoreChordLyricError::InvalidConfig {
                field: "谱表顶线坐标",
                reason: "必须为有限数值",
            });
        }
        if self.verse_baseline_step_sp < self.lyric_height_sp {
            return Err(ScoreChordLyricError::InvalidConfig {
                field: "歌词段间距",
                reason: "不得小于歌词行高",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteheadColumnInput {
    pub column_index: u32,
    pub bar_index: u32,
    pub onset_ticks: u64,
    pub notehead_center_x_sp: f64,
    pub current_column_width_sp: f64,
    pub highest_note_y_sp: f64,
    pub highest_stem_or_slur_y_sp: f64,
    pub lowest_obstacle_y_sp: f64,
    pub upper_ledger_lines: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricSyllableInput {
    pub syllable_id: u64,
    pub line: LyricLineKey,
    pub bar_index: u32,
    pub onset_ticks: u64,
    pub column_index: u32,
    pub anchor_x_sp: f64,
    pub melisma_end_x_sp: Option<f64>,
    pub text: String,
    pub syllabic: LyricSyllabic,
    pub has_extender: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordSymbolInput {
    pub chord_id: u64,
    pub bar_index: u32,
    pub onset_ticks: u64,
    pub column_index: u32,
    pub anchor_x_sp: f64,
    pub label: String,
    pub upper_ledger_lines: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreChordLyricInput {
    pub system_index: u32,
    pub system_highest_y_sp: f64,
    pub system_lowest_y_sp: f64,
    pub columns: Vec<NoteheadColumnInput>,
    pub lyrics: Vec<LyricSyllableInput>,
    pub chords: Vec<ChordSymbolInput>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedLyricSyllable {
    pub syllable_id: u64,
    pub line: LyricLineKey,
    pub bar_index: u32,
    pub onset_ticks: u64,
    pub column_index: u32,
    pub text: String,
    pub syllabic: LyricSyllabic,
    pub anchor_x_sp: f64,
    pub aligned_x_sp: f64,
    pub baseline_y_sp: f64,
    pub horizontal_shift_sp: f64,
    pub bounds: LayoutBoundsSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedHyphen {
    pub from_syllable_id: u64,
    pub to_syllable_id: u64,
    pub line: LyricLineKey,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedExtender {
    pub syllable_id: u64,
    pub line: LyricLineKey,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedChordSymbol {
    pub chord_id: u64,
    pub bar_index: u32,
    pub onset_ticks: u64,
    pub column_index: u32,
    pub label: String,
    pub anchor_x_sp: f64,
    pub baseline_y_sp: f64,
    pub tier_index: u8,
    pub ledger_avoidance_lift_sp: f64,
    pub horizontal_shift_sp: f64,
    pub bounds: LayoutBoundsSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreChordLyricLayoutPlan {
    pub spec_key: &'static str,
    pub spec_version: u32,
    pub system_index: u32,
    pub system_highest_obstacle_y_sp: f64,
    pub system_lowest_obstacle_y_sp: f64,
    pub chord_base_baseline_y_sp: f64,
    pub chord_max_ledger_lift_sp: f64,
    pub lyric_baselines_sp: BTreeMap<LyricLineKey, f64>,
    pub lyrics_by_line: BTreeMap<LyricLineKey, Vec<PlacedLyricSyllable>>,
    pub chords_by_bar: BTreeMap<u32, Vec<PlacedChordSymbol>>,
    pub column_min_widths_sp: BTreeMap<u32, f64>,
    pub column_expansions_sp: BTreeMap<u32, f64>,
    pub hyphens: Vec<PlacedHyphen>,
    pub extenders: Vec<PlacedExtender>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScoreChordLyricError {
    InvalidConfig {
        field: &'static str,
        reason: &'static str,
    },
    NonFiniteCoordinate {
        item_kind: &'static str,
        item_id: u64,
    },
    InvalidColumnWidth {
        column_index: u32,
    },
    EmptyLyricText {
        syllable_id: u64,
    },
    EmptyChordLabel {
        chord_id: u64,
    },
    DuplicateSyllableId {
        syllable_id: u64,
    },
    DuplicateChordId {
        chord_id: u64,
    },
    DuplicateColumnIndex {
        column_index: u32,
    },
    InvariantViolation {
        reason: &'static str,
    },
}

impl fmt::Display for ScoreChordLyricError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, reason } => {
                write!(f, "排版配置项“{field}”无效：{reason}")
            }
            Self::NonFiniteCoordinate { item_kind, item_id } => {
                write!(f, "{item_kind}（编号 {item_id}）包含非有限坐标值")
            }
            Self::InvalidColumnWidth { column_index } => {
                write!(
                    f,
                    "音符列（索引 {column_index}）宽度无效，必须为非负有限数值"
                )
            }
            Self::EmptyLyricText { syllable_id } => {
                write!(f, "歌词音节（编号 {syllable_id}）文本为空")
            }
            Self::EmptyChordLabel { chord_id } => {
                write!(f, "和弦记号（编号 {chord_id}）标签为空")
            }
            Self::DuplicateSyllableId { syllable_id } => {
                write!(f, "检测到重复的歌词音节编号：{syllable_id}")
            }
            Self::DuplicateChordId { chord_id } => {
                write!(f, "检测到重复的和弦记号编号：{chord_id}")
            }
            Self::DuplicateColumnIndex { column_index } => {
                write!(f, "检测到重复的音符列索引：{column_index}")
            }
            Self::InvariantViolation { reason } => {
                write!(f, "排版不变量校验失败：{reason}")
            }
        }
    }
}

impl Error for ScoreChordLyricError {}

pub fn estimate_text_width_sp(text: &str, ascii_char_sp: f64, cjk_char_sp: f64) -> f64 {
    let mut total = 0.0;
    for ch in text.chars() {
        if ch.is_ascii() {
            total += ascii_char_sp;
        } else {
            total += cjk_char_sp;
        }
    }
    total
}

pub fn ledger_line_avoidance_lift_sp(upper_ledger_lines: u8, ledger_line_clearance_sp: f64) -> f64 {
    if upper_ledger_lines == 0 {
        0.0
    } else {
        f64::from(upper_ledger_lines) + ledger_line_clearance_sp
    }
}

pub fn compute_system_lyric_baselines(
    line_keys: &[LyricLineKey],
    lowest_obstacle_y_sp: f64,
    config: &ChordLyricLayoutConfig,
) -> BTreeMap<LyricLineKey, f64> {
    let mut unique_by_voice: BTreeMap<(u32, u32), BTreeMap<u8, LyricLineKey>> = BTreeMap::new();
    for &key in line_keys {
        unique_by_voice
            .entry((key.part_id, key.voice_id))
            .or_default()
            .insert(key.verse_index, key);
    }

    let mut baselines = BTreeMap::new();
    let mut cursor_y =
        lowest_obstacle_y_sp + config.lyric_top_clearance_sp + config.lyric_height_sp;
    let voice_count = unique_by_voice.len();

    for (voice_pos, verses) in unique_by_voice.values().enumerate() {
        for (verse_pos, &key) in verses.values().enumerate() {
            if verse_pos > 0 {
                cursor_y += config.verse_baseline_step_sp;
            }
            baselines.insert(key, cursor_y);
        }
        if voice_pos + 1 < voice_count {
            cursor_y += config.verse_baseline_step_sp + config.voice_block_gap_sp;
        }
    }
    baselines
}

pub fn solve_score_chord_lyric_layout(
    input: &ScoreChordLyricInput,
    config: &ChordLyricLayoutConfig,
) -> Result<ScoreChordLyricLayoutPlan, ScoreChordLyricError> {
    config.validate()?;
    validate_inputs(input)?;

    let mut column_map: BTreeMap<u32, &NoteheadColumnInput> = BTreeMap::new();
    let mut column_min_widths_sp: BTreeMap<u32, f64> = BTreeMap::new();
    let mut system_highest = input.system_highest_y_sp.min(config.staff_top_line_y_sp);
    let mut system_lowest = input
        .system_lowest_y_sp
        .max(config.staff_top_line_y_sp + config.staff_height_sp);
    let mut max_ledger_lift = 0.0_f64;

    for col in &input.columns {
        column_map.insert(col.column_index, col);
        column_min_widths_sp.insert(
            col.column_index,
            col.current_column_width_sp.max(config.notehead_width_sp),
        );
        let ledger_top = config.staff_top_line_y_sp
            - ledger_line_avoidance_lift_sp(
                col.upper_ledger_lines,
                config.ledger_line_clearance_sp,
            );
        system_highest = system_highest
            .min(col.highest_note_y_sp)
            .min(col.highest_stem_or_slur_y_sp)
            .min(ledger_top);
        system_lowest = system_lowest.max(col.lowest_obstacle_y_sp);
        let col_lift =
            ledger_line_avoidance_lift_sp(col.upper_ledger_lines, config.ledger_line_clearance_sp);
        if col_lift > max_ledger_lift {
            max_ledger_lift = col_lift;
        }
    }

    for chord in &input.chords {
        let lift = ledger_line_avoidance_lift_sp(
            chord.upper_ledger_lines,
            config.ledger_line_clearance_sp,
        );
        if lift > max_ledger_lift {
            max_ledger_lift = lift;
        }
        let ledger_top = config.staff_top_line_y_sp - lift;
        if ledger_top < system_highest {
            system_highest = ledger_top;
        }
    }

    let mut line_keys_set: BTreeMap<LyricLineKey, Vec<&LyricSyllableInput>> = BTreeMap::new();
    for syl in &input.lyrics {
        line_keys_set.entry(syl.line).or_default().push(syl);
    }
    let ordered_keys: Vec<LyricLineKey> = line_keys_set.keys().copied().collect();
    let lyric_baselines_sp = compute_system_lyric_baselines(&ordered_keys, system_lowest, config);

    let mut lyrics_by_line: BTreeMap<LyricLineKey, Vec<PlacedLyricSyllable>> = BTreeMap::new();
    let mut hyphens: Vec<PlacedHyphen> = Vec::new();
    let mut extenders: Vec<PlacedExtender> = Vec::new();

    for (line_key, mut items) in line_keys_set {
        items.sort_by(|a, b| {
            a.bar_index
                .cmp(&b.bar_index)
                .then_with(|| a.onset_ticks.cmp(&b.onset_ticks))
                .then_with(|| a.column_index.cmp(&b.column_index))
                .then_with(|| a.syllable_id.cmp(&b.syllable_id))
        });

        let baseline_y = lyric_baselines_sp
            .get(&line_key)
            .copied()
            .unwrap_or(system_lowest + config.lyric_top_clearance_sp + config.lyric_height_sp);
        let rect_top = baseline_y - config.lyric_height_sp * 0.8;
        let mut placed_line: Vec<PlacedLyricSyllable> = Vec::with_capacity(items.len());
        let mut prev_right = f64::NEG_INFINITY;

        for (idx, syl) in items.iter().enumerate() {
            let anchor_x = column_map
                .get(&syl.column_index)
                .map_or(syl.anchor_x_sp, |col| col.notehead_center_x_sp);
            let raw_width = estimate_text_width_sp(
                syl.text.trim(),
                config.ascii_lyric_char_sp,
                config.cjk_lyric_char_sp,
            );
            let width = raw_width.max(config.notehead_width_sp * 0.68);
            let desired_left = match config.lyric_align {
                LyricHorizontalAlign::CenterOnNotehead => anchor_x - width * 0.5,
                LyricHorizontalAlign::LeftAlignToNotehead => {
                    anchor_x - config.notehead_width_sp * 0.5
                }
            };

            let needs_hyphen = matches!(syl.syllabic, LyricSyllabic::Begin | LyricSyllabic::Middle)
                && idx + 1 < items.len();
            let min_gap = if idx > 0 {
                let prev_syl = items[idx - 1];
                if matches!(
                    prev_syl.syllabic,
                    LyricSyllabic::Begin | LyricSyllabic::Middle
                ) {
                    config
                        .lyric_min_gap_sp
                        .max(config.hyphen_min_width_sp + config.hyphen_pad_sp * 2.0)
                } else {
                    config.lyric_min_gap_sp
                }
            } else {
                0.0
            };

            let left_x = if prev_right.is_finite() && desired_left < prev_right + min_gap {
                prev_right + min_gap
            } else {
                desired_left
            };

            let bounds = LayoutBoundsSp::new(left_x, rect_top, width, config.lyric_height_sp);
            prev_right = bounds.right();

            let required_col_width = width
                + config.lyric_min_gap_sp
                + if needs_hyphen {
                    config.hyphen_min_width_sp + config.hyphen_pad_sp * 2.0
                } else {
                    0.0
                };
            if let Some(col_w) = column_min_widths_sp.get_mut(&syl.column_index) {
                if required_col_width > *col_w {
                    *col_w = required_col_width;
                }
            }

            let aligned_x = match config.lyric_align {
                LyricHorizontalAlign::CenterOnNotehead => left_x + width * 0.5,
                LyricHorizontalAlign::LeftAlignToNotehead => {
                    left_x + config.notehead_width_sp * 0.5
                }
            };
            placed_line.push(PlacedLyricSyllable {
                syllable_id: syl.syllable_id,
                line: line_key,
                bar_index: syl.bar_index,
                onset_ticks: syl.onset_ticks,
                column_index: syl.column_index,
                text: syl.text.trim().to_string(),
                syllabic: syl.syllabic,
                anchor_x_sp: anchor_x,
                aligned_x_sp: aligned_x,
                baseline_y_sp: baseline_y,
                horizontal_shift_sp: left_x - desired_left,
                bounds,
            });
        }

        for idx in 0..placed_line.len() {
            let current = &placed_line[idx];
            let raw = items[idx];
            if matches!(
                current.syllabic,
                LyricSyllabic::Begin | LyricSyllabic::Middle
            ) && idx + 1 < placed_line.len()
            {
                let next = &placed_line[idx + 1];
                let avail_start = current.bounds.right() + config.hyphen_pad_sp;
                let avail_end = next.bounds.x - config.hyphen_pad_sp;
                let span = (avail_end - avail_start).max(config.hyphen_min_width_sp);
                let center = (current.bounds.right() + next.bounds.x) * 0.5;
                let hyphen_len = config.hyphen_min_width_sp.min(span);
                hyphens.push(PlacedHyphen {
                    from_syllable_id: current.syllable_id,
                    to_syllable_id: next.syllable_id,
                    line: line_key,
                    start_x_sp: center - hyphen_len * 0.5,
                    end_x_sp: center + hyphen_len * 0.5,
                    y_sp: current.baseline_y_sp - config.lyric_height_sp * DEFAULT_HYPHEN_Y_RATIO,
                });
            }

            if raw.has_extender
                && matches!(current.syllabic, LyricSyllabic::Single | LyricSyllabic::End)
            {
                let start_x = current.bounds.right() + config.hyphen_pad_sp;
                let target_end = raw.melisma_end_x_sp.unwrap_or(
                    current.bounds.right() + config.hyphen_pad_sp + config.extender_min_length_sp,
                );
                let max_next_left = if idx + 1 < placed_line.len() {
                    placed_line[idx + 1].bounds.x - config.lyric_min_gap_sp
                } else {
                    f64::INFINITY
                };
                let bounded_end = target_end.min(max_next_left);
                if bounded_end - start_x >= config.extender_min_length_sp - EPSILON_SP {
                    extenders.push(PlacedExtender {
                        syllable_id: current.syllable_id,
                        line: line_key,
                        start_x_sp: start_x,
                        end_x_sp: bounded_end,
                        y_sp: current.baseline_y_sp - 0.1,
                    });
                }
            }
        }

        lyrics_by_line.insert(line_key, placed_line);
    }

    let mut column_expansions_sp: BTreeMap<u32, f64> = BTreeMap::new();
    for col in &input.columns {
        if let Some(&required_w) = column_min_widths_sp.get(&col.column_index) {
            let delta = (required_w - col.current_column_width_sp).max(0.0);
            if delta > EPSILON_SP {
                column_expansions_sp.insert(col.column_index, delta);
            }
        }
    }

    let chord_clearance = config
        .chord_preferred_vertical_gap_sp
        .max(config.chord_min_vertical_gap_sp);
    let chord_base_baseline_y_sp = system_highest - chord_clearance;
    let chords_by_bar =
        place_chord_symbols(&input.chords, &column_map, chord_base_baseline_y_sp, config);

    hyphens.sort_by(|a, b| {
        a.line
            .cmp(&b.line)
            .then_with(|| a.from_syllable_id.cmp(&b.from_syllable_id))
            .then_with(|| a.to_syllable_id.cmp(&b.to_syllable_id))
    });
    extenders.sort_by(|a, b| {
        a.line
            .cmp(&b.line)
            .then_with(|| a.syllable_id.cmp(&b.syllable_id))
    });

    let mut plan = ScoreChordLyricLayoutPlan {
        spec_key: SCORE_CHORD_LYRIC_SPEC_KEY,
        spec_version: SCORE_CHORD_LYRIC_SPEC_VERSION,
        system_index: input.system_index,
        system_highest_obstacle_y_sp: system_highest,
        system_lowest_obstacle_y_sp: system_lowest,
        chord_base_baseline_y_sp,
        chord_max_ledger_lift_sp: max_ledger_lift,
        lyric_baselines_sp,
        lyrics_by_line,
        chords_by_bar,
        column_min_widths_sp,
        column_expansions_sp,
        hyphens,
        extenders,
        fingerprint_fnv1a64: 0,
    };
    plan.fingerprint_fnv1a64 = compute_plan_fingerprint_fnv1a64(&plan);
    verify_layout_invariants(&plan, config)?;
    Ok(plan)
}

fn place_chord_symbols(
    chords: &[ChordSymbolInput],
    column_map: &BTreeMap<u32, &NoteheadColumnInput>,
    base_baseline_y_sp: f64,
    config: &ChordLyricLayoutConfig,
) -> BTreeMap<u32, Vec<PlacedChordSymbol>> {
    let mut ordered: Vec<&ChordSymbolInput> = chords.iter().collect();
    ordered.sort_by(|a, b| {
        a.bar_index
            .cmp(&b.bar_index)
            .then_with(|| a.onset_ticks.cmp(&b.onset_ticks))
            .then_with(|| a.column_index.cmp(&b.column_index))
            .then_with(|| a.chord_id.cmp(&b.chord_id))
    });

    let mut tier_right_edges: Vec<f64> = Vec::new();
    let mut by_bar: BTreeMap<u32, Vec<PlacedChordSymbol>> = BTreeMap::new();

    for chord in ordered {
        let anchor_x = column_map
            .get(&chord.column_index)
            .map_or(chord.anchor_x_sp, |col| col.notehead_center_x_sp);
        let width = estimate_text_width_sp(
            chord.label.trim(),
            config.ascii_chord_char_sp,
            config.cjk_chord_char_sp,
        )
        .max(1.2);
        let desired_left = anchor_x - width * 0.5;
        let ledger_lift = ledger_line_avoidance_lift_sp(
            chord.upper_ledger_lines,
            config.ledger_line_clearance_sp,
        );

        let (tier_index, left_x) = match config.chord_collision_policy {
            ChordCollisionPolicy::ShiftHorizontalOnly => {
                let prev_right = tier_right_edges
                    .first()
                    .copied()
                    .unwrap_or(f64::NEG_INFINITY);
                let chosen_left = if prev_right.is_finite()
                    && desired_left < prev_right + config.chord_horizontal_gap_sp
                {
                    prev_right + config.chord_horizontal_gap_sp
                } else {
                    desired_left
                };
                let right = chosen_left + width;
                if let Some(edge) = tier_right_edges.first_mut() {
                    *edge = right;
                } else {
                    tier_right_edges.push(right);
                }
                (0_u8, chosen_left)
            }
            ChordCollisionPolicy::LiftTierOnOverflow => {
                let mut selected: Option<(u8, f64)> = None;
                for (idx, edge) in tier_right_edges.iter_mut().enumerate() {
                    let shifted = if desired_left < *edge + config.chord_horizontal_gap_sp {
                        *edge + config.chord_horizontal_gap_sp
                    } else {
                        desired_left
                    };
                    if shifted - desired_left <= config.chord_max_horizontal_drift_sp + EPSILON_SP {
                        *edge = shifted + width;
                        selected = Some((idx as u8, shifted));
                        break;
                    }
                }
                if let Some(hit) = selected {
                    hit
                } else {
                    let tier = tier_right_edges.len().min(u8::MAX as usize) as u8;
                    tier_right_edges.push(desired_left + width);
                    (tier, desired_left)
                }
            }
        };

        let baseline_y = base_baseline_y_sp - f64::from(tier_index) * config.chord_tier_step_sp;
        let rect_top = baseline_y - config.chord_height_sp;
        let bounds = LayoutBoundsSp::new(left_x, rect_top, width, config.chord_height_sp);
        by_bar
            .entry(chord.bar_index)
            .or_default()
            .push(PlacedChordSymbol {
                chord_id: chord.chord_id,
                bar_index: chord.bar_index,
                onset_ticks: chord.onset_ticks,
                column_index: chord.column_index,
                label: chord.label.trim().to_string(),
                anchor_x_sp: anchor_x,
                baseline_y_sp: baseline_y,
                tier_index,
                ledger_avoidance_lift_sp: ledger_lift,
                horizontal_shift_sp: left_x - desired_left,
                bounds,
            });
    }

    by_bar
}

fn validate_inputs(input: &ScoreChordLyricInput) -> Result<(), ScoreChordLyricError> {
    if !input.system_highest_y_sp.is_finite() || !input.system_lowest_y_sp.is_finite() {
        return Err(ScoreChordLyricError::NonFiniteCoordinate {
            item_kind: "谱行边界",
            item_id: u64::from(input.system_index),
        });
    }

    let mut seen_cols: BTreeMap<u32, ()> = BTreeMap::new();
    for col in &input.columns {
        if seen_cols.insert(col.column_index, ()).is_some() {
            return Err(ScoreChordLyricError::DuplicateColumnIndex {
                column_index: col.column_index,
            });
        }
        if !col.notehead_center_x_sp.is_finite()
            || !col.highest_note_y_sp.is_finite()
            || !col.highest_stem_or_slur_y_sp.is_finite()
            || !col.lowest_obstacle_y_sp.is_finite()
        {
            return Err(ScoreChordLyricError::NonFiniteCoordinate {
                item_kind: "音符列",
                item_id: u64::from(col.column_index),
            });
        }
        if !col.current_column_width_sp.is_finite() || col.current_column_width_sp < 0.0 {
            return Err(ScoreChordLyricError::InvalidColumnWidth {
                column_index: col.column_index,
            });
        }
    }

    let mut seen_syls: BTreeMap<u64, ()> = BTreeMap::new();
    for syl in &input.lyrics {
        if seen_syls.insert(syl.syllable_id, ()).is_some() {
            return Err(ScoreChordLyricError::DuplicateSyllableId {
                syllable_id: syl.syllable_id,
            });
        }
        if !syl.anchor_x_sp.is_finite()
            || syl.melisma_end_x_sp.is_some_and(|end_x| !end_x.is_finite())
        {
            return Err(ScoreChordLyricError::NonFiniteCoordinate {
                item_kind: "歌词音节",
                item_id: syl.syllable_id,
            });
        }
        if syl.text.trim().is_empty() {
            return Err(ScoreChordLyricError::EmptyLyricText {
                syllable_id: syl.syllable_id,
            });
        }
    }

    let mut seen_chords: BTreeMap<u64, ()> = BTreeMap::new();
    for chord in &input.chords {
        if seen_chords.insert(chord.chord_id, ()).is_some() {
            return Err(ScoreChordLyricError::DuplicateChordId {
                chord_id: chord.chord_id,
            });
        }
        if !chord.anchor_x_sp.is_finite() {
            return Err(ScoreChordLyricError::NonFiniteCoordinate {
                item_kind: "和弦记号",
                item_id: chord.chord_id,
            });
        }
        if chord.label.trim().is_empty() {
            return Err(ScoreChordLyricError::EmptyChordLabel {
                chord_id: chord.chord_id,
            });
        }
    }
    Ok(())
}

pub fn verify_layout_invariants(
    plan: &ScoreChordLyricLayoutPlan,
    config: &ChordLyricLayoutConfig,
) -> Result<(), ScoreChordLyricError> {
    let min_chord_clearance = config
        .chord_min_vertical_gap_sp
        .min(config.chord_preferred_vertical_gap_sp);
    if plan.chord_base_baseline_y_sp
        > plan.system_highest_obstacle_y_sp - min_chord_clearance + EPSILON_SP
    {
        return Err(ScoreChordLyricError::InvariantViolation {
            reason: "和弦基线未满足最高障碍物避让间距",
        });
    }

    let mut prev_baseline_y: Option<f64> = None;
    for (line_key, items) in &plan.lyrics_by_line {
        let Some(&baseline_y) = plan.lyric_baselines_sp.get(line_key) else {
            return Err(ScoreChordLyricError::InvariantViolation {
                reason: "缺少歌词声部段基线记录",
            });
        };
        if baseline_y
            < plan.system_lowest_obstacle_y_sp + config.lyric_top_clearance_sp - EPSILON_SP
        {
            return Err(ScoreChordLyricError::InvariantViolation {
                reason: "歌词基线侵入谱行最低障碍物区域",
            });
        }
        if let Some(prev_y) = prev_baseline_y {
            if baseline_y + EPSILON_SP < prev_y + config.lyric_height_sp {
                return Err(ScoreChordLyricError::InvariantViolation {
                    reason: "多段歌词基线出现垂直重叠",
                });
            }
        }
        prev_baseline_y = Some(baseline_y);

        for pair in items.windows(2) {
            if !pair[0].bounds.is_finite() || !pair[1].bounds.is_finite() {
                return Err(ScoreChordLyricError::InvariantViolation {
                    reason: "歌词包围盒包含非有限数值",
                });
            }
            let gap = pair[1].bounds.x - pair[0].bounds.right();
            if gap + EPSILON_SP < config.lyric_min_gap_sp {
                return Err(ScoreChordLyricError::InvariantViolation {
                    reason: "相邻歌词音节水平间距低于最小阈值",
                });
            }
        }
    }

    let mut chords_by_tier: BTreeMap<u8, Vec<&PlacedChordSymbol>> = BTreeMap::new();
    for chords in plan.chords_by_bar.values() {
        for chord in chords {
            if !chord.bounds.is_finite() {
                return Err(ScoreChordLyricError::InvariantViolation {
                    reason: "和弦记号包围盒包含非有限数值",
                });
            }
            chords_by_tier
                .entry(chord.tier_index)
                .or_default()
                .push(chord);
        }
    }
    for items in chords_by_tier.values_mut() {
        items.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
        for pair in items.windows(2) {
            let gap = pair[1].bounds.x - pair[0].bounds.right();
            if gap + EPSILON_SP < config.chord_horizontal_gap_sp {
                return Err(ScoreChordLyricError::InvariantViolation {
                    reason: "同层和弦记号水平间距低于最小阈值",
                });
            }
        }
    }
    Ok(())
}

pub fn compute_plan_fingerprint_fnv1a64(plan: &ScoreChordLyricLayoutPlan) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_bytes(&mut hash, plan.spec_key.as_bytes());
    fnv1a_u32(&mut hash, plan.spec_version);
    fnv1a_u32(&mut hash, plan.system_index);
    fnv1a_f64(&mut hash, plan.system_highest_obstacle_y_sp);
    fnv1a_f64(&mut hash, plan.system_lowest_obstacle_y_sp);
    fnv1a_f64(&mut hash, plan.chord_base_baseline_y_sp);
    fnv1a_f64(&mut hash, plan.chord_max_ledger_lift_sp);

    fnv1a_usize(&mut hash, plan.lyric_baselines_sp.len());
    for (key, &y) in &plan.lyric_baselines_sp {
        fnv1a_line_key(&mut hash, *key);
        fnv1a_f64(&mut hash, y);
    }

    fnv1a_usize(&mut hash, plan.lyrics_by_line.len());
    for (key, items) in &plan.lyrics_by_line {
        fnv1a_line_key(&mut hash, *key);
        fnv1a_usize(&mut hash, items.len());
        for syl in items {
            fnv1a_u64(&mut hash, syl.syllable_id);
            fnv1a_u32(&mut hash, syl.bar_index);
            fnv1a_u64(&mut hash, syl.onset_ticks);
            fnv1a_u32(&mut hash, syl.column_index);
            fnv1a_bytes(&mut hash, syl.text.as_bytes());
            fnv1a_u8(&mut hash, syllabic_tag(syl.syllabic));
            fnv1a_f64(&mut hash, syl.aligned_x_sp);
            fnv1a_f64(&mut hash, syl.baseline_y_sp);
            fnv1a_bounds(&mut hash, syl.bounds);
        }
    }

    fnv1a_usize(&mut hash, plan.chords_by_bar.len());
    for (&bar, items) in &plan.chords_by_bar {
        fnv1a_u32(&mut hash, bar);
        fnv1a_usize(&mut hash, items.len());
        for chord in items {
            fnv1a_u64(&mut hash, chord.chord_id);
            fnv1a_u64(&mut hash, chord.onset_ticks);
            fnv1a_u32(&mut hash, chord.column_index);
            fnv1a_bytes(&mut hash, chord.label.as_bytes());
            fnv1a_f64(&mut hash, chord.baseline_y_sp);
            fnv1a_u8(&mut hash, chord.tier_index);
            fnv1a_f64(&mut hash, chord.ledger_avoidance_lift_sp);
            fnv1a_bounds(&mut hash, chord.bounds);
        }
    }

    fnv1a_usize(&mut hash, plan.column_min_widths_sp.len());
    for (&col, &w) in &plan.column_min_widths_sp {
        fnv1a_u32(&mut hash, col);
        fnv1a_f64(&mut hash, w);
    }

    fnv1a_usize(&mut hash, plan.column_expansions_sp.len());
    for (&col, &delta) in &plan.column_expansions_sp {
        fnv1a_u32(&mut hash, col);
        fnv1a_f64(&mut hash, delta);
    }

    fnv1a_usize(&mut hash, plan.hyphens.len());
    for hyphen in &plan.hyphens {
        fnv1a_line_key(&mut hash, hyphen.line);
        fnv1a_u64(&mut hash, hyphen.from_syllable_id);
        fnv1a_u64(&mut hash, hyphen.to_syllable_id);
        fnv1a_f64(&mut hash, hyphen.start_x_sp);
        fnv1a_f64(&mut hash, hyphen.end_x_sp);
        fnv1a_f64(&mut hash, hyphen.y_sp);
    }

    fnv1a_usize(&mut hash, plan.extenders.len());
    for extender in &plan.extenders {
        fnv1a_line_key(&mut hash, extender.line);
        fnv1a_u64(&mut hash, extender.syllable_id);
        fnv1a_f64(&mut hash, extender.start_x_sp);
        fnv1a_f64(&mut hash, extender.end_x_sp);
        fnv1a_f64(&mut hash, extender.y_sp);
    }

    hash
}

fn syllabic_tag(syllabic: LyricSyllabic) -> u8 {
    match syllabic {
        LyricSyllabic::Single => 0,
        LyricSyllabic::Begin => 1,
        LyricSyllabic::Middle => 2,
        LyricSyllabic::End => 3,
    }
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn fnv1a_u8(hash: &mut u64, value: u8) {
    fnv1a_bytes(hash, &[value]);
}

fn fnv1a_u32(hash: &mut u64, value: u32) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_usize(hash: &mut u64, value: usize) {
    fnv1a_u64(hash, value as u64);
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_u64(hash, normalized.to_bits());
}

fn fnv1a_line_key(hash: &mut u64, key: LyricLineKey) {
    fnv1a_u32(hash, key.part_id);
    fnv1a_u32(hash, key.voice_id);
    fnv1a_u8(hash, key.verse_index);
}

fn fnv1a_bounds(hash: &mut u64, bounds: LayoutBoundsSp) {
    fnv1a_f64(hash, bounds.x);
    fnv1a_f64(hash, bounds.y);
    fnv1a_f64(hash, bounds.width);
    fnv1a_f64(hash, bounds.height);
}

#[cfg(test)]
mod tests;
