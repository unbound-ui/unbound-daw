use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const SPEC_PPQ: u64 = 960;
const MAX_LEGACY_PPQ: u32 = 9600;
const MIN_STEP_COUNT: u8 = 1;
const MAX_STEP_COUNT: u8 = 64;
const MAX_TIMING_OFFSET_TICKS: i64 = 480;
const MIN_VELOCITY_SCALE: f64 = 0.0;
const MAX_VELOCITY_SCALE: f64 = 2.0;
const MIN_DURATION_SCALE: f64 = 0.05;
const MAX_DURATION_SCALE: f64 = 4.0;
const MIN_STRENGTH: f64 = 0.0;
const MAX_STRENGTH: f64 = 1.0;
const MAX_HUMANIZE_TICKS: u32 = 120;
const MAX_HUMANIZE_VELOCITY: u8 = 40;
const MAX_SOURCE_NOTES: usize = 8192;
const MIN_VELOCITY_MIDI: u8 = 1;
const MAX_VELOCITY_MIDI: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExtractQuantizeGrid {
    Quarter,
    QuarterTriplet,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
    SixtyFourthTriplet,
}

impl ExtractQuantizeGrid {
    pub fn step_ticks(self) -> u64 {
        match self {
            Self::Quarter => SPEC_PPQ,
            Self::QuarterTriplet => (SPEC_PPQ * 2) / 3,
            Self::Eighth => SPEC_PPQ / 2,
            Self::EighthTriplet => SPEC_PPQ / 3,
            Self::Sixteenth => SPEC_PPQ / 4,
            Self::SixteenthTriplet => SPEC_PPQ / 6,
            Self::ThirtySecond => SPEC_PPQ / 8,
            Self::ThirtySecondTriplet => SPEC_PPQ / 12,
            Self::SixtyFourth => SPEC_PPQ / 16,
            Self::SixtyFourthTriplet => SPEC_PPQ / 24,
        }
    }

    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
                | Self::SixtyFourthTriplet
        )
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
            Self::ThirtySecondTriplet => "三十二分三连音",
            Self::SixtyFourth => "六十四分音符",
            Self::SixtyFourthTriplet => "六十四分三连音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingAggregateMode {
    WeightedMean,
    ClampedMedian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityPoolStrategy {
    WeightedMean,
    Median,
    PeakPreserve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveSourceNote {
    pub note_id: u64,
    pub onset_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub source_weight: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveOffsetStep {
    pub step_index: u8,
    pub timing_offset_ticks: i64,
    pub velocity_scale: f64,
    pub duration_scale: f64,
    pub sample_count: u32,
    pub hit_weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveTemplateExtractConfig {
    pub grid: ExtractQuantizeGrid,
    pub step_count: u8,
    pub timing_mode: TimingAggregateMode,
    pub velocity_strategy: VelocityPoolStrategy,
    pub reference_velocity: u8,
    pub reference_duration_ticks: u64,
    pub timing_capture_limit_ticks: i64,
    pub min_step_weight: f64,
}

impl Default for GrooveTemplateExtractConfig {
    fn default() -> Self {
        Self {
            grid: ExtractQuantizeGrid::Sixteenth,
            step_count: 16,
            timing_mode: TimingAggregateMode::WeightedMean,
            velocity_strategy: VelocityPoolStrategy::WeightedMean,
            reference_velocity: 100,
            reference_duration_ticks: ExtractQuantizeGrid::Sixteenth.step_ticks(),
            timing_capture_limit_ticks: 120,
            min_step_weight: 0.0,
        }
    }
}

impl GrooveTemplateExtractConfig {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        if self.step_count < MIN_STEP_COUNT || self.step_count > MAX_STEP_COUNT {
            return Err(GrooveExtractError::InvalidStepCount {
                steps: self.step_count,
                min: MIN_STEP_COUNT,
                max: MAX_STEP_COUNT,
            });
        }
        if self.reference_velocity < MIN_VELOCITY_MIDI
            || self.reference_velocity > MAX_VELOCITY_MIDI
        {
            return Err(GrooveExtractError::InvalidReferenceVelocity {
                velocity: self.reference_velocity,
            });
        }
        if self.reference_duration_ticks == 0 {
            return Err(GrooveExtractError::InvalidReferenceDuration {
                duration_ticks: self.reference_duration_ticks,
            });
        }
        let max_capture = (self.grid.step_ticks() / 2) as i64;
        if self.timing_capture_limit_ticks <= 0
            || self.timing_capture_limit_ticks > MAX_TIMING_OFFSET_TICKS
            || self.timing_capture_limit_ticks > max_capture
        {
            return Err(GrooveExtractError::TimingLimitOutOfRange {
                limit_ticks: self.timing_capture_limit_ticks,
                max_ticks: max_capture.min(MAX_TIMING_OFFSET_TICKS),
            });
        }
        if !self.min_step_weight.is_finite() || self.min_step_weight < 0.0 {
            return Err(GrooveExtractError::InvalidMinStepWeight {
                detail: "最小步进权重必须为非负有限数值",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedGrooveTemplate {
    pub ppq: u64,
    pub grid: ExtractQuantizeGrid,
    pub step_count: u8,
    pub steps: Vec<GrooveOffsetStep>,
    pub total_source_notes: usize,
    pub matched_notes: usize,
    pub discarded_outliers: usize,
    pub mean_abs_timing_offset_ticks: f64,
}

impl ExtractedGrooveTemplate {
    pub fn step_at(&self, index: u8) -> Option<&GrooveOffsetStep> {
        if self.step_count == 0 {
            return None;
        }
        let wrapped = usize::from(index % self.step_count);
        self.steps.get(wrapped)
    }

    pub fn occupied_step_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|step| step.sample_count > 0)
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveQuantizeBlend {
    pub quantize_strength: f64,
    pub timing_strength: f64,
    pub velocity_strength: f64,
    pub duration_strength: f64,
    pub humanize_ticks: u32,
    pub humanize_velocity: u8,
    pub seed: u64,
}

impl Default for GrooveQuantizeBlend {
    fn default() -> Self {
        Self {
            quantize_strength: 1.0,
            timing_strength: 1.0,
            velocity_strength: 0.5,
            duration_strength: 0.0,
            humanize_ticks: 0,
            humanize_velocity: 0,
            seed: 0,
        }
    }
}

impl GrooveQuantizeBlend {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        check_unit_strength("量化强度", self.quantize_strength)?;
        check_unit_strength("时序强度", self.timing_strength)?;
        check_unit_strength("力度强度", self.velocity_strength)?;
        check_unit_strength("时值强度", self.duration_strength)?;
        if self.humanize_ticks > MAX_HUMANIZE_TICKS {
            return Err(GrooveExtractError::InvalidHumanizeRange {
                field: "人性化时序抖动",
                actual: self.humanize_ticks,
                max: MAX_HUMANIZE_TICKS,
            });
        }
        if self.humanize_velocity > MAX_HUMANIZE_VELOCITY {
            return Err(GrooveExtractError::InvalidHumanizeRange {
                field: "人性化力度抖动",
                actual: u32::from(self.humanize_velocity),
                max: u32::from(MAX_HUMANIZE_VELOCITY),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlendedNoteResult {
    pub note_id: u64,
    pub original_onset_tick: u64,
    pub applied_onset_tick: u64,
    pub timing_delta_ticks: i64,
    pub original_duration_ticks: u64,
    pub applied_duration_ticks: u64,
    pub original_velocity: u8,
    pub applied_velocity: u8,
    pub step_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrooveExtractError {
    EmptySourceNotes,
    TooManySourceNotes {
        count: usize,
        max_allowed: usize,
    },
    UnsupportedLegacyPpq {
        actual: u32,
    },
    LegacyTickOverflow {
        raw_tick: i64,
        source_ppq: u32,
    },
    InvalidStepCount {
        steps: u8,
        min: u8,
        max: u8,
    },
    InvalidReferenceVelocity {
        velocity: u8,
    },
    InvalidReferenceDuration {
        duration_ticks: u64,
    },
    TimingLimitOutOfRange {
        limit_ticks: i64,
        max_ticks: i64,
    },
    InvalidMinStepWeight {
        detail: &'static str,
    },
    InvalidBlendStrength {
        field: &'static str,
        detail: &'static str,
    },
    InvalidHumanizeRange {
        field: &'static str,
        actual: u32,
        max: u32,
    },
    InvalidTemplatePpq {
        actual: u64,
        expected: u64,
    },
    InvalidTemplateStepLength {
        actual: usize,
        expected: usize,
    },
    NoteVelocityOutOfRange {
        note_id: u64,
        velocity: u8,
    },
    NoteDurationZero {
        note_id: u64,
    },
    TimingOffsetOutOfRange {
        step_index: u8,
        offset_ticks: i64,
        limit_ticks: i64,
    },
    ScaleOutOfRange {
        step_index: u8,
        field: &'static str,
    },
    NonFiniteWeight {
        step_index: u8,
        field: &'static str,
    },
}

impl fmt::Display for GrooveExtractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySourceNotes => write!(f, "源音符列表为空，无法提取律动模板"),
            Self::TooManySourceNotes { count, max_allowed } => {
                write!(
                    f,
                    "源音符数量超出上限：当前 {count}，最多允许 {max_allowed}"
                )
            }
            Self::UnsupportedLegacyPpq { actual } => {
                write!(
                    f,
                    "不支持的历史 PPQ 基准：{actual}（有效范围为 1..={MAX_LEGACY_PPQ}）"
                )
            }
            Self::LegacyTickOverflow {
                raw_tick,
                source_ppq,
            } => {
                write!(
                    f,
                    "历史刻点换算溢出：raw_tick={raw_tick}，source_ppq={source_ppq}"
                )
            }
            Self::InvalidStepCount { steps, min, max } => {
                write!(f, "律动步数无效：{steps}（有效范围为 {min}..={max}）")
            }
            Self::InvalidReferenceVelocity { velocity } => {
                write!(
                    f,
                    "参考力度无效：{velocity}（有效范围为 {MIN_VELOCITY_MIDI}..={MAX_VELOCITY_MIDI}）"
                )
            }
            Self::InvalidReferenceDuration { duration_ticks } => {
                write!(f, "参考时值必须大于 0，当前值为 {duration_ticks}")
            }
            Self::TimingLimitOutOfRange {
                limit_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "时序捕获阈值越界：{limit_ticks}（有效范围为 1..={max_ticks}）"
                )
            }
            Self::InvalidMinStepWeight { detail } => {
                write!(f, "步进权重配置无效：{detail}")
            }
            Self::InvalidBlendStrength { field, detail } => {
                write!(f, "{field}无效：{detail}")
            }
            Self::InvalidHumanizeRange { field, actual, max } => {
                write!(f, "{field}越界：当前 {actual}，最多允许 {max}")
            }
            Self::InvalidTemplatePpq { actual, expected } => {
                write!(f, "模板 PPQ 不一致：当前 {actual}，要求 {expected}")
            }
            Self::InvalidTemplateStepLength { actual, expected } => {
                write!(f, "模板步进长度不一致：当前 {actual}，要求 {expected}")
            }
            Self::NoteVelocityOutOfRange { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 力度越界：{velocity}（有效范围为 {MIN_VELOCITY_MIDI}..={MAX_VELOCITY_MIDI}）"
                )
            }
            Self::NoteDurationZero { note_id } => {
                write!(f, "音符 {note_id} 时值必须大于 0")
            }
            Self::TimingOffsetOutOfRange {
                step_index,
                offset_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "步进 {step_index} 时序偏移越界：{offset_ticks}（允许范围为 -{limit_ticks}..={limit_ticks}）"
                )
            }
            Self::ScaleOutOfRange { step_index, field } => {
                write!(f, "步进 {step_index} 的{field}超出有效范围")
            }
            Self::NonFiniteWeight { step_index, field } => {
                write!(f, "步进 {step_index} 的{field}必须为非负有限数值")
            }
        }
    }
}

impl Error for GrooveExtractError {}

struct PoolSample {
    timing_offset: i64,
    velocity: u8,
    duration_ticks: u64,
    weight: f64,
}

pub fn authoritative_ppq() -> u64 {
    SPEC_PPQ
}

pub fn max_timing_offset_ticks() -> i64 {
    MAX_TIMING_OFFSET_TICKS
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, GrooveExtractError> {
    if source_ppq == 0 || source_ppq > MAX_LEGACY_PPQ {
        return Err(GrooveExtractError::UnsupportedLegacyPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(SPEC_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| GrooveExtractError::LegacyTickOverflow {
        raw_tick,
        source_ppq,
    })
}

pub fn splitmix64(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn deterministic_unit_signed(seed: u64, note_id: u64, step_index: u8, channel_tag: u64) -> f64 {
    let h1 = splitmix64(seed ^ note_id.rotate_left(17));
    let h2 = splitmix64(h1 ^ u64::from(step_index).rotate_left(7));
    let h3 = splitmix64(h2 ^ channel_tag);
    let normalized = (h3 >> 11) as f64 / ((1_u64 << 53) as f64);
    (normalized * 2.0) - 1.0
}

pub fn extract_groove_template(
    notes: &[GrooveSourceNote],
    config: &GrooveTemplateExtractConfig,
) -> Result<ExtractedGrooveTemplate, GrooveExtractError> {
    config.validate()?;
    if notes.is_empty() {
        return Err(GrooveExtractError::EmptySourceNotes);
    }
    if notes.len() > MAX_SOURCE_NOTES {
        return Err(GrooveExtractError::TooManySourceNotes {
            count: notes.len(),
            max_allowed: MAX_SOURCE_NOTES,
        });
    }

    let step_ticks = config.grid.step_ticks();
    let step_count_u64 = u64::from(config.step_count);
    let mut pools: BTreeMap<u8, Vec<PoolSample>> = BTreeMap::new();
    let mut matched_notes = 0_usize;
    let mut discarded_outliers = 0_usize;

    for note in notes {
        if note.velocity < MIN_VELOCITY_MIDI || note.velocity > MAX_VELOCITY_MIDI {
            return Err(GrooveExtractError::NoteVelocityOutOfRange {
                note_id: note.note_id,
                velocity: note.velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(GrooveExtractError::NoteDurationZero {
                note_id: note.note_id,
            });
        }
        let weight = f64::from(note.source_weight.max(1));
        let (nearest_grid_index, timing_offset) =
            nearest_grid_position(note.onset_tick, step_ticks);
        if timing_offset.abs() > config.timing_capture_limit_ticks {
            discarded_outliers += 1;
            continue;
        }
        let step_index = (nearest_grid_index % step_count_u64) as u8;
        pools.entry(step_index).or_default().push(PoolSample {
            timing_offset,
            velocity: note.velocity,
            duration_ticks: note.duration_ticks,
            weight,
        });
        matched_notes += 1;
    }

    let mut steps = Vec::with_capacity(usize::from(config.step_count));
    let mut weighted_abs_sum = 0.0_f64;
    let mut total_abs_weight = 0.0_f64;

    for step_index in 0..config.step_count {
        let Some(samples) = pools.get(&step_index) else {
            steps.push(GrooveOffsetStep {
                step_index,
                timing_offset_ticks: 0,
                velocity_scale: 1.0,
                duration_scale: 1.0,
                sample_count: 0,
                hit_weight: 0.0,
            });
            continue;
        };

        let sum_weight: f64 = samples.iter().map(|sample| sample.weight).sum();
        if sum_weight < config.min_step_weight {
            steps.push(GrooveOffsetStep {
                step_index,
                timing_offset_ticks: 0,
                velocity_scale: 1.0,
                duration_scale: 1.0,
                sample_count: 0,
                hit_weight: 0.0,
            });
            continue;
        }

        let raw_timing = match config.timing_mode {
            TimingAggregateMode::WeightedMean => weighted_mean_i64(samples, sum_weight),
            TimingAggregateMode::ClampedMedian => median_i64(samples),
        };
        let timing_offset_ticks =
            raw_timing.clamp(-MAX_TIMING_OFFSET_TICKS, MAX_TIMING_OFFSET_TICKS);

        let velocity_value = match config.velocity_strategy {
            VelocityPoolStrategy::WeightedMean => {
                let weighted_sum: f64 = samples
                    .iter()
                    .map(|sample| f64::from(sample.velocity) * sample.weight)
                    .sum();
                weighted_sum / sum_weight
            }
            VelocityPoolStrategy::Median => {
                let mut sorted: Vec<u8> = samples.iter().map(|sample| sample.velocity).collect();
                sorted.sort_unstable();
                let mid = sorted.len() / 2;
                if sorted.len() % 2 == 1 {
                    f64::from(sorted[mid])
                } else {
                    (f64::from(sorted[mid - 1]) + f64::from(sorted[mid])) / 2.0
                }
            }
            VelocityPoolStrategy::PeakPreserve => samples
                .iter()
                .map(|sample| f64::from(sample.velocity))
                .fold(0.0_f64, f64::max),
        };
        let velocity_scale = (velocity_value / f64::from(config.reference_velocity))
            .clamp(MIN_VELOCITY_SCALE, MAX_VELOCITY_SCALE);

        let weighted_duration: f64 = samples
            .iter()
            .map(|sample| (sample.duration_ticks as f64) * sample.weight)
            .sum();
        let duration_scale = ((weighted_duration / sum_weight)
            / (config.reference_duration_ticks as f64))
            .clamp(MIN_DURATION_SCALE, MAX_DURATION_SCALE);

        weighted_abs_sum += (timing_offset_ticks.abs() as f64) * sum_weight;
        total_abs_weight += sum_weight;

        steps.push(GrooveOffsetStep {
            step_index,
            timing_offset_ticks,
            velocity_scale,
            duration_scale,
            sample_count: samples.len() as u32,
            hit_weight: sum_weight,
        });
    }

    let mean_abs_timing_offset_ticks = if total_abs_weight > 0.0 {
        weighted_abs_sum / total_abs_weight
    } else {
        0.0
    };

    let template = ExtractedGrooveTemplate {
        ppq: SPEC_PPQ,
        grid: config.grid,
        step_count: config.step_count,
        steps,
        total_source_notes: notes.len(),
        matched_notes,
        discarded_outliers,
        mean_abs_timing_offset_ticks,
    };
    validate_extracted_template(&template)?;
    Ok(template)
}

pub fn validate_extracted_template(
    template: &ExtractedGrooveTemplate,
) -> Result<(), GrooveExtractError> {
    if template.ppq != SPEC_PPQ {
        return Err(GrooveExtractError::InvalidTemplatePpq {
            actual: template.ppq,
            expected: SPEC_PPQ,
        });
    }
    if template.step_count < MIN_STEP_COUNT || template.step_count > MAX_STEP_COUNT {
        return Err(GrooveExtractError::InvalidStepCount {
            steps: template.step_count,
            min: MIN_STEP_COUNT,
            max: MAX_STEP_COUNT,
        });
    }
    let expected_len = usize::from(template.step_count);
    if template.steps.len() != expected_len {
        return Err(GrooveExtractError::InvalidTemplateStepLength {
            actual: template.steps.len(),
            expected: expected_len,
        });
    }
    for step in &template.steps {
        if step.timing_offset_ticks.abs() > MAX_TIMING_OFFSET_TICKS {
            return Err(GrooveExtractError::TimingOffsetOutOfRange {
                step_index: step.step_index,
                offset_ticks: step.timing_offset_ticks,
                limit_ticks: MAX_TIMING_OFFSET_TICKS,
            });
        }
        if !step.velocity_scale.is_finite()
            || step.velocity_scale < MIN_VELOCITY_SCALE
            || step.velocity_scale > MAX_VELOCITY_SCALE
        {
            return Err(GrooveExtractError::ScaleOutOfRange {
                step_index: step.step_index,
                field: "力度缩放系数",
            });
        }
        if !step.duration_scale.is_finite()
            || step.duration_scale < MIN_DURATION_SCALE
            || step.duration_scale > MAX_DURATION_SCALE
        {
            return Err(GrooveExtractError::ScaleOutOfRange {
                step_index: step.step_index,
                field: "时值缩放系数",
            });
        }
        if !step.hit_weight.is_finite() || step.hit_weight < 0.0 {
            return Err(GrooveExtractError::NonFiniteWeight {
                step_index: step.step_index,
                field: "命中权重",
            });
        }
    }
    Ok(())
}

pub fn blend_groove_note(
    note: &GrooveSourceNote,
    template: &ExtractedGrooveTemplate,
    blend: &GrooveQuantizeBlend,
) -> Result<BlendedNoteResult, GrooveExtractError> {
    validate_extracted_template(template)?;
    blend.validate()?;
    if note.velocity < MIN_VELOCITY_MIDI || note.velocity > MAX_VELOCITY_MIDI {
        return Err(GrooveExtractError::NoteVelocityOutOfRange {
            note_id: note.note_id,
            velocity: note.velocity,
        });
    }
    if note.duration_ticks == 0 {
        return Err(GrooveExtractError::NoteDurationZero {
            note_id: note.note_id,
        });
    }

    let step_ticks = template.grid.step_ticks();
    let (nearest_grid_index, _) = nearest_grid_position(note.onset_tick, step_ticks);
    let grid_tick = nearest_grid_index.saturating_mul(step_ticks);
    let step_index = (nearest_grid_index % u64::from(template.step_count)) as u8;
    let step =
        template
            .step_at(step_index)
            .ok_or(GrooveExtractError::InvalidTemplateStepLength {
                actual: template.steps.len(),
                expected: usize::from(template.step_count),
            })?;

    let pull_delta = (i128::from(grid_tick) - i128::from(note.onset_tick)) as f64;
    let quantized_shift = (pull_delta * blend.quantize_strength).round() as i64;
    let groove_shift = ((step.timing_offset_ticks as f64) * blend.timing_strength).round() as i64;
    let humanize_shift = if blend.humanize_ticks > 0 {
        let jitter = deterministic_unit_signed(blend.seed, note.note_id, step_index, 0x11_u64);
        (jitter * f64::from(blend.humanize_ticks)).round() as i64
    } else {
        0
    };

    let target_onset_i128 = i128::from(note.onset_tick)
        + i128::from(quantized_shift)
        + i128::from(groove_shift)
        + i128::from(humanize_shift);
    let applied_onset_tick = target_onset_i128.max(0).min(i128::from(u64::MAX)) as u64;
    let timing_delta_ticks = (i128::from(applied_onset_tick) - i128::from(note.onset_tick)) as i64;

    let eff_vel_scale = 1.0 + (step.velocity_scale - 1.0) * blend.velocity_strength;
    let humanize_vel = if blend.humanize_velocity > 0 {
        let jitter = deterministic_unit_signed(blend.seed, note.note_id, step_index, 0x22_u64);
        (jitter * f64::from(blend.humanize_velocity)).round()
    } else {
        0.0
    };
    let blended_vel = (f64::from(note.velocity) * eff_vel_scale + humanize_vel).round();
    let applied_velocity =
        blended_vel.clamp(f64::from(MIN_VELOCITY_MIDI), f64::from(MAX_VELOCITY_MIDI)) as u8;

    let eff_dur_scale = 1.0 + (step.duration_scale - 1.0) * blend.duration_strength;
    let blended_dur = ((note.duration_ticks as f64) * eff_dur_scale).round();
    let applied_duration_ticks = blended_dur.max(1.0) as u64;

    Ok(BlendedNoteResult {
        note_id: note.note_id,
        original_onset_tick: note.onset_tick,
        applied_onset_tick,
        timing_delta_ticks,
        original_duration_ticks: note.duration_ticks,
        applied_duration_ticks,
        original_velocity: note.velocity,
        applied_velocity,
        step_index,
    })
}

pub fn blend_groove_batch(
    notes: &[GrooveSourceNote],
    template: &ExtractedGrooveTemplate,
    blend: &GrooveQuantizeBlend,
) -> Result<Vec<BlendedNoteResult>, GrooveExtractError> {
    validate_extracted_template(template)?;
    blend.validate()?;
    let mut results = Vec::with_capacity(notes.len());
    for note in notes {
        results.push(blend_groove_note(note, template, blend)?);
    }
    Ok(results)
}

fn check_unit_strength(field: &'static str, value: f64) -> Result<(), GrooveExtractError> {
    if !value.is_finite() || !(MIN_STRENGTH..=MAX_STRENGTH).contains(&value) {
        return Err(GrooveExtractError::InvalidBlendStrength {
            field,
            detail: "取值必须在 0.0..=1.0 范围内",
        });
    }
    Ok(())
}

fn nearest_grid_position(onset_tick: u64, step_ticks: u64) -> (u64, i64) {
    let base_index = onset_tick / step_ticks;
    let rem = onset_tick % step_ticks;
    if rem * 2 >= step_ticks {
        let idx = base_index.saturating_add(1);
        let offset = -((step_ticks - rem) as i64);
        (idx, offset)
    } else {
        (base_index, rem as i64)
    }
}

fn weighted_mean_i64(samples: &[PoolSample], sum_weight: f64) -> i64 {
    let weighted_sum: f64 = samples
        .iter()
        .map(|sample| (sample.timing_offset as f64) * sample.weight)
        .sum();
    (weighted_sum / sum_weight).round() as i64
}

fn median_i64(samples: &[PoolSample]) -> i64 {
    let mut values: Vec<i64> = samples.iter().map(|sample| sample.timing_offset).collect();
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        ((i128::from(values[mid - 1]) + i128::from(values[mid])) / 2) as i64
    }
}

#[cfg(test)]
mod tests;
