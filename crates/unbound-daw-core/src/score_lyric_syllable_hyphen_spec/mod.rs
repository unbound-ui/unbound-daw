use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_SHIFT_ITERATIONS: usize = 64;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyllablePosition {
    Single,
    Begin,
    Middle,
    End,
}

impl SyllablePosition {
    pub fn expects_hyphen_after(self) -> bool {
        matches!(self, Self::Begin | Self::Middle)
    }

    pub fn expects_hyphen_before(self) -> bool {
        matches!(self, Self::Middle | Self::End)
    }

    fn code(self) -> u8 {
        match self {
            Self::Single => 0,
            Self::Begin => 1,
            Self::Middle => 2,
            Self::End => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LyricLayoutError {
    EmptyText {
        anchor_id: u64,
    },
    InvalidDimension {
        field: &'static str,
        value: f64,
    },
    InvalidRange {
        field: &'static str,
        start: f64,
        end: f64,
    },
    NegativeOffset {
        field: &'static str,
        value: f64,
    },
    UnsortedBarlines,
    UnsortedSyllables {
        verse_index: usize,
    },
    InvalidConfig {
        detail: &'static str,
    },
    MelismaEndMissing {
        anchor_id: u64,
    },
}

impl fmt::Display for LyricLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyText { anchor_id } => {
                write!(f, "音节文本不能为空，锚点编号为 {anchor_id}")
            }
            Self::InvalidDimension { field, value } => {
                write!(f, "字段 {field} 的尺寸数值无效：{value}")
            }
            Self::InvalidRange { field, start, end } => {
                write!(f, "字段 {field} 的区间无效：起点 {start} 大于终点 {end}")
            }
            Self::NegativeOffset { field, value } => {
                write!(f, "字段 {field} 不能为负数：{value}")
            }
            Self::UnsortedBarlines => {
                write!(f, "小节线边界必须按谱表行号与横坐标递增排序")
            }
            Self::UnsortedSyllables { verse_index } => {
                write!(
                    f,
                    "第 {verse_index} 段歌词的音节必须按谱表行号与横坐标递增排序"
                )
            }
            Self::InvalidConfig { detail } => {
                write!(f, "歌词排版配置无效：{detail}")
            }
            Self::MelismaEndMissing { anchor_id } => {
                write!(f, "延音音节缺少结束坐标或结束行号，锚点编号为 {anchor_id}")
            }
        }
    }
}

impl Error for LyricLayoutError {}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricSpecConfig {
    pub min_hyphen_gap: f64,
    pub preferred_hyphen_spacing: f64,
    pub max_hyphen_spacing: f64,
    pub hyphen_width: f64,
    pub hyphen_padding: f64,
    pub barline_clearance: f64,
    pub min_extender_segment: f64,
    pub line_height: f64,
    pub verse_gap: f64,
    pub obstacle_clearance: f64,
    pub base_baseline_y: f64,
    pub melisma_left_align_ratio: f64,
}

impl Default for LyricSpecConfig {
    fn default() -> Self {
        Self {
            min_hyphen_gap: 8.0,
            preferred_hyphen_spacing: 28.0,
            max_hyphen_spacing: 44.0,
            hyphen_width: 4.5,
            hyphen_padding: 3.0,
            barline_clearance: 4.0,
            min_extender_segment: 6.0,
            line_height: 14.0,
            verse_gap: 4.0,
            obstacle_clearance: 3.0,
            base_baseline_y: 26.0,
            melisma_left_align_ratio: 0.25,
        }
    }
}

impl LyricSpecConfig {
    pub fn validate(&self) -> Result<(), LyricLayoutError> {
        ensure_positive("最小连字符间距", self.min_hyphen_gap)?;
        ensure_positive("首选连字符间隔", self.preferred_hyphen_spacing)?;
        ensure_positive("最大连字符间隔", self.max_hyphen_spacing)?;
        ensure_positive("连字符宽度", self.hyphen_width)?;
        ensure_non_negative("连字符边距", self.hyphen_padding)?;
        ensure_non_negative("小节线避让间距", self.barline_clearance)?;
        ensure_positive("最小延音线段长度", self.min_extender_segment)?;
        ensure_positive("歌词行高", self.line_height)?;
        ensure_non_negative("歌词段间距", self.verse_gap)?;
        ensure_non_negative("障碍物避让间距", self.obstacle_clearance)?;
        ensure_finite("基础基线纵坐标", self.base_baseline_y)?;
        if !self.melisma_left_align_ratio.is_finite()
            || !(0.0..=1.0).contains(&self.melisma_left_align_ratio)
        {
            return Err(LyricLayoutError::InvalidConfig {
                detail: "延音音节左对齐比例必须位于零到一之间",
            });
        }
        if self.preferred_hyphen_spacing > self.max_hyphen_spacing {
            return Err(LyricLayoutError::InvalidConfig {
                detail: "首选连字符间隔不能大于最大连字符间隔",
            });
        }
        if self.min_hyphen_gap < self.hyphen_width {
            return Err(LyricLayoutError::InvalidConfig {
                detail: "最小连字符间距不能小于连字符本身宽度",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteAnchor {
    pub id: u64,
    pub center_x: f64,
    pub notehead_width: f64,
    pub measure_index: u32,
    pub system_index: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyllableInput {
    pub verse_index: usize,
    pub position: SyllablePosition,
    pub text: String,
    pub width: f64,
    pub has_melisma: bool,
    pub leading_punct_width: f64,
    pub trailing_punct_width: f64,
    pub anchor: NoteAnchor,
    pub melisma_end_x: Option<f64>,
    pub melisma_end_system: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedSyllable {
    pub verse_index: usize,
    pub anchor_id: u64,
    pub position: SyllablePosition,
    pub text: String,
    pub left_x: f64,
    pub right_x: f64,
    pub semantic_center_x: f64,
    pub notehead_center_x: f64,
    pub baseline_y: f64,
    pub measure_index: u32,
    pub system_index: u32,
    pub has_melisma: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HyphenPlacement {
    pub verse_index: usize,
    pub from_anchor_id: u64,
    pub to_anchor_id: u64,
    pub center_x: f64,
    pub baseline_y: f64,
    pub width: f64,
    pub index: usize,
    pub total_in_gap: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarlineBoundary {
    pub x: f64,
    pub measure_after: u32,
    pub system_index: u32,
    pub is_system_break: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtenderSegment {
    pub verse_index: usize,
    pub anchor_id: u64,
    pub start_x: f64,
    pub end_x: f64,
    pub baseline_y: f64,
    pub measure_index: u32,
    pub system_index: u32,
    pub truncated_at_barline: bool,
    pub continued_from_barline: bool,
    pub continued_across_system: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerticalObstacle {
    pub left_x: f64,
    pub right_x: f64,
    pub top_y: f64,
    pub bottom_y: f64,
    pub system_index: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerseVerticalBand {
    pub verse_index: usize,
    pub system_index: u32,
    pub baseline_y: f64,
    pub top_y: f64,
    pub bottom_y: f64,
    pub shifted_amount: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLayoutResult {
    pub syllables: Vec<PlacedSyllable>,
    pub hyphens: Vec<HyphenPlacement>,
    pub extenders: Vec<ExtenderSegment>,
    pub verse_bands: Vec<VerseVerticalBand>,
    pub omitted_hyphen_gaps: usize,
    pub truncated_extender_count: usize,
    pub layout_digest: u64,
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), LyricLayoutError> {
    if !value.is_finite() {
        return Err(LyricLayoutError::InvalidDimension { field, value });
    }
    Ok(())
}

fn ensure_positive(field: &'static str, value: f64) -> Result<(), LyricLayoutError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(LyricLayoutError::InvalidDimension { field, value });
    }
    Ok(())
}

fn ensure_non_negative(field: &'static str, value: f64) -> Result<(), LyricLayoutError> {
    if !value.is_finite() || value < 0.0 {
        return Err(LyricLayoutError::NegativeOffset { field, value });
    }
    Ok(())
}

fn validate_barlines(barlines: &[BarlineBoundary]) -> Result<(), LyricLayoutError> {
    for (idx, boundary) in barlines.iter().enumerate() {
        ensure_finite("小节线横坐标", boundary.x)?;
        if idx > 0 {
            let prev = &barlines[idx - 1];
            let out_of_order = boundary.system_index < prev.system_index
                || (boundary.system_index == prev.system_index && boundary.x < prev.x);
            if out_of_order {
                return Err(LyricLayoutError::UnsortedBarlines);
            }
        }
    }
    Ok(())
}

fn validate_obstacles(obstacles: &[VerticalObstacle]) -> Result<(), LyricLayoutError> {
    for obstacle in obstacles {
        ensure_finite("障碍物左边界", obstacle.left_x)?;
        ensure_finite("障碍物右边界", obstacle.right_x)?;
        ensure_finite("障碍物上边界", obstacle.top_y)?;
        ensure_finite("障碍物下边界", obstacle.bottom_y)?;
        if obstacle.left_x > obstacle.right_x {
            return Err(LyricLayoutError::InvalidRange {
                field: "障碍物水平区间",
                start: obstacle.left_x,
                end: obstacle.right_x,
            });
        }
        if obstacle.top_y > obstacle.bottom_y {
            return Err(LyricLayoutError::InvalidRange {
                field: "障碍物垂直区间",
                start: obstacle.top_y,
                end: obstacle.bottom_y,
            });
        }
    }
    Ok(())
}

pub fn align_syllable_to_notehead(
    input: &SyllableInput,
    baseline_y: f64,
    config: &LyricSpecConfig,
) -> Result<PlacedSyllable, LyricLayoutError> {
    config.validate()?;
    ensure_finite("基线纵坐标", baseline_y)?;
    if input.text.trim().is_empty() {
        return Err(LyricLayoutError::EmptyText {
            anchor_id: input.anchor.id,
        });
    }
    ensure_positive("音节宽度", input.width)?;
    ensure_finite("符头中心横坐标", input.anchor.center_x)?;
    ensure_positive("符头宽度", input.anchor.notehead_width)?;
    ensure_non_negative("前置标点宽度", input.leading_punct_width)?;
    ensure_non_negative("后置标点宽度", input.trailing_punct_width)?;

    let punct_total = input.leading_punct_width + input.trailing_punct_width;
    if punct_total > input.width + EPSILON {
        return Err(LyricLayoutError::InvalidConfig {
            detail: "前后标点宽度之和不能大于音节总宽度",
        });
    }

    let semantic_width = (input.width - punct_total).max(0.0);
    let note_center = input.anchor.center_x;
    let note_left = note_center - input.anchor.notehead_width * 0.5;

    let left_x = if input.has_melisma && input.width > input.anchor.notehead_width {
        let centered_left = note_center - input.leading_punct_width - semantic_width * 0.5;
        let anchored_left = note_left - input.leading_punct_width;
        centered_left + (anchored_left - centered_left) * config.melisma_left_align_ratio
    } else {
        note_center - input.leading_punct_width - semantic_width * 0.5
    };

    let right_x = left_x + input.width;
    let semantic_center_x = left_x + input.leading_punct_width + semantic_width * 0.5;

    Ok(PlacedSyllable {
        verse_index: input.verse_index,
        anchor_id: input.anchor.id,
        position: input.position,
        text: input.text.clone(),
        left_x,
        right_x,
        semantic_center_x,
        notehead_center_x: note_center,
        baseline_y,
        measure_index: input.anchor.measure_index,
        system_index: input.anchor.system_index,
        has_melisma: input.has_melisma,
    })
}

pub fn interpolate_hyphens(
    left: &PlacedSyllable,
    right: &PlacedSyllable,
    config: &LyricSpecConfig,
) -> Result<Vec<HyphenPlacement>, LyricLayoutError> {
    config.validate()?;
    if left.verse_index != right.verse_index || left.system_index != right.system_index {
        return Ok(Vec::new());
    }
    if !left.position.expects_hyphen_after() || !right.position.expects_hyphen_before() {
        return Ok(Vec::new());
    }

    let gap = right.left_x - left.right_x;
    if !gap.is_finite() {
        return Err(LyricLayoutError::InvalidDimension {
            field: "音节间隙",
            value: gap,
        });
    }
    if gap < config.min_hyphen_gap {
        return Ok(Vec::new());
    }

    let usable_span = (gap - config.hyphen_padding * 2.0).max(0.0);
    let raw_count = (usable_span / config.preferred_hyphen_spacing).round() as usize;
    let min_for_max_spacing = if gap > config.max_hyphen_spacing {
        (gap / config.max_hyphen_spacing).ceil() as usize
    } else {
        1
    };
    let max_fit_count = ((gap / config.hyphen_width.max(1.0)).floor() as usize).max(1);
    let count = raw_count.max(min_for_max_spacing).max(1).min(max_fit_count);

    let step = gap / (count as f64 + 1.0);
    let mut placements = Vec::with_capacity(count);
    for idx in 0..count {
        let center_x = left.right_x + step * (idx as f64 + 1.0);
        placements.push(HyphenPlacement {
            verse_index: left.verse_index,
            from_anchor_id: left.anchor_id,
            to_anchor_id: right.anchor_id,
            center_x,
            baseline_y: left.baseline_y,
            width: config.hyphen_width,
            index: idx,
            total_in_gap: count,
        });
    }
    Ok(placements)
}

pub fn split_extender_across_barlines(
    syllable: &PlacedSyllable,
    end_x: f64,
    end_system: u32,
    barlines: &[BarlineBoundary],
    config: &LyricSpecConfig,
) -> Result<Vec<ExtenderSegment>, LyricLayoutError> {
    config.validate()?;
    validate_barlines(barlines)?;
    ensure_finite("延音结束横坐标", end_x)?;

    if end_system < syllable.system_index {
        return Err(LyricLayoutError::InvalidRange {
            field: "延音谱表行号区间",
            start: syllable.system_index as f64,
            end: end_system as f64,
        });
    }

    let raw_start = syllable.right_x + config.hyphen_padding;
    if end_system == syllable.system_index && end_x < raw_start {
        return Ok(Vec::new());
    }

    let mut segments = Vec::new();
    let mut current_system = syllable.system_index;
    let mut current_start = raw_start;
    let mut current_measure = syllable.measure_index;
    let mut continued_from_barline = false;
    let mut continued_across_system = false;

    for boundary in barlines {
        if boundary.system_index < current_system {
            continue;
        }
        if boundary.system_index > end_system {
            break;
        }
        if boundary.system_index == current_system && boundary.x <= current_start {
            continue;
        }
        if boundary.system_index == end_system && boundary.x >= end_x {
            continue;
        }

        let seg_end = boundary.x - config.barline_clearance;
        if seg_end - current_start >= config.min_extender_segment {
            segments.push(ExtenderSegment {
                verse_index: syllable.verse_index,
                anchor_id: syllable.anchor_id,
                start_x: current_start,
                end_x: seg_end,
                baseline_y: syllable.baseline_y,
                measure_index: current_measure,
                system_index: current_system,
                truncated_at_barline: true,
                continued_from_barline,
                continued_across_system,
            });
        }

        current_measure = boundary.measure_after;
        if boundary.is_system_break && current_system < end_system {
            current_system += 1;
            current_start = config.barline_clearance;
            continued_from_barline = true;
            continued_across_system = true;
        } else {
            current_start = boundary.x + config.barline_clearance;
            continued_from_barline = true;
            continued_across_system = false;
        }
    }

    if end_x - current_start >= config.min_extender_segment {
        segments.push(ExtenderSegment {
            verse_index: syllable.verse_index,
            anchor_id: syllable.anchor_id,
            start_x: current_start,
            end_x,
            baseline_y: syllable.baseline_y,
            measure_index: current_measure,
            system_index: end_system,
            truncated_at_barline: false,
            continued_from_barline,
            continued_across_system,
        });
    }

    Ok(segments)
}

fn horizontal_overlap(a_left: f64, a_right: f64, b_left: f64, b_right: f64) -> bool {
    a_left < b_right - EPSILON && b_left < a_right - EPSILON
}

fn vertical_overlap(a_top: f64, a_bottom: f64, b_top: f64, b_bottom: f64) -> bool {
    a_top < b_bottom - EPSILON && b_top < a_bottom - EPSILON
}

pub fn resolve_verse_vertical_bands(
    syllables: &[PlacedSyllable],
    obstacles: &[VerticalObstacle],
    config: &LyricSpecConfig,
) -> Result<Vec<VerseVerticalBand>, LyricLayoutError> {
    config.validate()?;
    validate_obstacles(obstacles)?;

    let mut grouped: BTreeMap<(u32, usize), Vec<&PlacedSyllable>> = BTreeMap::new();
    for syl in syllables {
        grouped
            .entry((syl.system_index, syl.verse_index))
            .or_default()
            .push(syl);
    }

    let mut previous_bottom_by_system: BTreeMap<u32, f64> = BTreeMap::new();
    let mut bands = Vec::with_capacity(grouped.len());

    for ((system_index, verse_index), items) in grouped {
        let initial_top = match previous_bottom_by_system.get(&system_index) {
            Some(prev_bottom) => *prev_bottom + config.verse_gap,
            None => config.base_baseline_y - config.line_height,
        };
        let mut top_y = initial_top;
        let mut bottom_y = top_y + config.line_height;

        for _ in 0..MAX_SHIFT_ITERATIONS {
            let mut max_needed_shift = 0.0_f64;
            for obs in obstacles {
                if obs.system_index != system_index {
                    continue;
                }
                let overlaps_any = items.iter().any(|syl| {
                    horizontal_overlap(syl.left_x, syl.right_x, obs.left_x, obs.right_x)
                });
                if !overlaps_any {
                    continue;
                }
                let padded_obs_top = obs.top_y - config.obstacle_clearance;
                let padded_obs_bottom = obs.bottom_y + config.obstacle_clearance;
                if vertical_overlap(top_y, bottom_y, padded_obs_top, padded_obs_bottom) {
                    let shift = padded_obs_bottom - top_y;
                    if shift > max_needed_shift {
                        max_needed_shift = shift;
                    }
                }
            }
            if max_needed_shift <= EPSILON {
                break;
            }
            top_y += max_needed_shift;
            bottom_y += max_needed_shift;
        }

        previous_bottom_by_system.insert(system_index, bottom_y);
        bands.push(VerseVerticalBand {
            verse_index,
            system_index,
            baseline_y: bottom_y,
            top_y,
            bottom_y,
            shifted_amount: (top_y - initial_top).max(0.0),
        });
    }

    Ok(bands)
}

fn hash_u64(state: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn hash_f64(state: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    hash_u64(state, normalized.to_bits());
}

fn compute_digest(
    syllables: &[PlacedSyllable],
    hyphens: &[HyphenPlacement],
    extenders: &[ExtenderSegment],
    bands: &[VerseVerticalBand],
) -> u64 {
    let mut state = FNV_OFFSET_BASIS;
    hash_u64(&mut state, syllables.len() as u64);
    for syl in syllables {
        hash_u64(&mut state, syl.verse_index as u64);
        hash_u64(&mut state, syl.anchor_id);
        hash_u64(&mut state, u64::from(syl.position.code()));
        hash_f64(&mut state, syl.left_x);
        hash_f64(&mut state, syl.right_x);
        hash_f64(&mut state, syl.baseline_y);
    }
    hash_u64(&mut state, hyphens.len() as u64);
    for hyp in hyphens {
        hash_u64(&mut state, hyp.from_anchor_id);
        hash_u64(&mut state, hyp.to_anchor_id);
        hash_f64(&mut state, hyp.center_x);
        hash_f64(&mut state, hyp.baseline_y);
    }
    hash_u64(&mut state, extenders.len() as u64);
    for ext in extenders {
        hash_u64(&mut state, ext.anchor_id);
        hash_f64(&mut state, ext.start_x);
        hash_f64(&mut state, ext.end_x);
        hash_f64(&mut state, ext.baseline_y);
        hash_u64(&mut state, u64::from(ext.truncated_at_barline));
        hash_u64(&mut state, u64::from(ext.continued_from_barline));
        hash_u64(&mut state, u64::from(ext.continued_across_system));
    }
    hash_u64(&mut state, bands.len() as u64);
    for band in bands {
        hash_u64(&mut state, band.verse_index as u64);
        hash_u64(&mut state, u64::from(band.system_index));
        hash_f64(&mut state, band.baseline_y);
    }
    state
}

pub fn plan_lyric_layout(
    inputs: &[SyllableInput],
    barlines: &[BarlineBoundary],
    obstacles: &[VerticalObstacle],
    config: &LyricSpecConfig,
) -> Result<LyricLayoutResult, LyricLayoutError> {
    config.validate()?;
    validate_barlines(barlines)?;
    validate_obstacles(obstacles)?;

    let mut per_verse: BTreeMap<usize, Vec<&SyllableInput>> = BTreeMap::new();
    for item in inputs {
        per_verse.entry(item.verse_index).or_default().push(item);
    }
    for (verse_index, items) in &per_verse {
        for idx in 1..items.len() {
            let prev = &items[idx - 1].anchor;
            let curr = &items[idx].anchor;
            let out_of_order = curr.system_index < prev.system_index
                || (curr.system_index == prev.system_index && curr.center_x < prev.center_x);
            if out_of_order {
                return Err(LyricLayoutError::UnsortedSyllables {
                    verse_index: *verse_index,
                });
            }
        }
    }

    let mut initial_syllables = Vec::with_capacity(inputs.len());
    for item in inputs {
        initial_syllables.push(align_syllable_to_notehead(
            item,
            config.base_baseline_y,
            config,
        )?);
    }

    let verse_bands = resolve_verse_vertical_bands(&initial_syllables, obstacles, config)?;
    let mut band_baseline: BTreeMap<(u32, usize), f64> = BTreeMap::new();
    for band in &verse_bands {
        band_baseline.insert((band.system_index, band.verse_index), band.baseline_y);
    }

    let mut syllables = initial_syllables;
    for syl in &mut syllables {
        if let Some(y) = band_baseline.get(&(syl.system_index, syl.verse_index)) {
            syl.baseline_y = *y;
        }
    }

    let mut placed_by_verse: BTreeMap<usize, Vec<&PlacedSyllable>> = BTreeMap::new();
    for syl in &syllables {
        placed_by_verse
            .entry(syl.verse_index)
            .or_default()
            .push(syl);
    }

    let mut hyphens = Vec::new();
    let mut omitted_hyphen_gaps = 0usize;
    for items in placed_by_verse.values() {
        for idx in 1..items.len() {
            let left = items[idx - 1];
            let right = items[idx];
            if left.system_index == right.system_index
                && left.position.expects_hyphen_after()
                && right.position.expects_hyphen_before()
            {
                let gap = right.left_x - left.right_x;
                if gap < config.min_hyphen_gap {
                    omitted_hyphen_gaps += 1;
                } else {
                    hyphens.extend(interpolate_hyphens(left, right, config)?);
                }
            }
        }
    }

    let mut extenders = Vec::new();
    let mut truncated_extender_count = 0usize;
    for (idx, item) in inputs.iter().enumerate() {
        if !item.has_melisma {
            continue;
        }
        let end_x = item
            .melisma_end_x
            .ok_or(LyricLayoutError::MelismaEndMissing {
                anchor_id: item.anchor.id,
            })?;
        let end_system = item.melisma_end_system.unwrap_or(item.anchor.system_index);
        let segs =
            split_extender_across_barlines(&syllables[idx], end_x, end_system, barlines, config)?;
        for seg in &segs {
            if seg.truncated_at_barline {
                truncated_extender_count += 1;
            }
        }
        extenders.extend(segs);
    }

    let layout_digest = compute_digest(&syllables, &hyphens, &extenders, &verse_bands);
    Ok(LyricLayoutResult {
        syllables,
        hyphens,
        extenders,
        verse_bands,
        omitted_hyphen_gaps,
        truncated_extender_count,
        layout_digest,
    })
}
