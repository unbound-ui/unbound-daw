use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_PPQ: u64 = 9_600;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_TIMING_JITTER_TICKS: u64 = 480;
const MAX_VELOCITY_STD_DEV: f64 = 40.0;
const MAX_VELOCITY_MEAN_OFFSET: f64 = 40.0;
const MIN_SIGMA_CLAMP: f64 = 0.5;
const MAX_SIGMA_CLAMP: f64 = 6.0;
const MAX_BEATS_PER_BAR: u8 = 16;
const MAX_SUBDIVISION_PER_BEAT: u8 = 8;
const MAX_WEIGHT_FACTOR: f64 = 2.0;
const MAX_SNAPSHOT_HISTORY: usize = 256;
const IRWIN_HALL_SAMPLES: usize = 12;
const SPLITMIX_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX_MUL_A: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX_MUL_B: u64 = 0x94D0_49BB_1331_11EB;
const UNIT_F64_SCALE: f64 = 1.0 / ((1_u64 << 53) as f64);

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

#[derive(Debug, Clone, PartialEq)]
pub enum HumanizeGaussError {
    InvalidPpq {
        ppq: u64,
    },
    InvalidBeatGrid {
        beats_per_bar: u8,
        subdivision_per_beat: u8,
    },
    WeightLengthMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidWeightValue {
        index: usize,
        value: f64,
    },
    InvalidDistributionParam {
        field: &'static str,
        value: f64,
    },
    InvalidCorrelationParam {
        field: &'static str,
        value: f64,
    },
    InvalidTimingBounds {
        clip_start_tick: u64,
        clip_end_tick: Option<u64>,
        min_duration_ticks: u64,
    },
    InvalidNoteVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidNoteDuration {
        note_id: u64,
        duration_ticks: u64,
    },
    InvalidHistoryLimit {
        max_history: usize,
    },
}

impl fmt::Display for HumanizeGaussError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的 PPQ 时间基准：{ppq}，合法范围为 1..={MAX_PPQ}")
            }
            Self::InvalidBeatGrid {
                beats_per_bar,
                subdivision_per_beat,
            } => write!(
                f,
                "无效的节拍网格配置：每小节拍数 {beats_per_bar}，每拍细分 {subdivision_per_beat}"
            ),
            Self::WeightLengthMismatch { expected, actual } => {
                write!(f, "力度权重曲线长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidWeightValue { index, value } => {
                write!(
                    f,
                    "力度权重曲线第 {index} 项数值无效：{value}，合法范围为 0.0..={MAX_WEIGHT_FACTOR}"
                )
            }
            Self::InvalidDistributionParam { field, value } => {
                write!(f, "高斯分布参数 {field} 数值无效：{value}")
            }
            Self::InvalidCorrelationParam { field, value } => {
                write!(f, "和弦偏移相关性参数 {field} 数值无效：{value}")
            }
            Self::InvalidTimingBounds {
                clip_start_tick,
                clip_end_tick,
                min_duration_ticks,
            } => write!(
                f,
                "微时序边界配置无效：起点 {clip_start_tick}，终点 {clip_end_tick:?}，最小时值 {min_duration_ticks}"
            ),
            Self::InvalidNoteVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 力度无效：{velocity}，合法范围为 {MIN_MIDI_VELOCITY}..={MAX_MIDI_VELOCITY}"
                )
            }
            Self::InvalidNoteDuration {
                note_id,
                duration_ticks,
            } => write!(f, "音符 {note_id} 时值无效：{duration_ticks}，必须大于 0"),
            Self::InvalidHistoryLimit { max_history } => {
                write!(
                    f,
                    "撤销快照历史上限无效：{max_history}，合法范围为 1..={MAX_SNAPSHOT_HISTORY}"
                )
            }
        }
    }
}

impl Error for HumanizeGaussError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64Rng {
    state: u64,
}

impl SplitMix64Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn from_context(seed: u64, group_key: u64, item_key: u64, channel_tag: u64) -> Self {
        let mut mixer = Self::new(seed);
        let mut acc = mixer.next_u64() ^ group_key.rotate_left(17);
        acc = acc.wrapping_add(item_key.wrapping_mul(SPLITMIX_INCREMENT));
        acc ^= channel_tag.rotate_left(31);
        Self {
            state: Self::mix_value(acc),
        }
    }

    fn mix_value(input: u64) -> u64 {
        let mut z = input.wrapping_add(SPLITMIX_INCREMENT);
        z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_MUL_A);
        z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_MUL_B);
        z ^ (z >> 31)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_MUL_A);
        z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_MUL_B);
        z ^ (z >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * UNIT_F64_SCALE
    }

    pub fn next_approx_gauss_clamped(&mut self, sigma_clamp: f64) -> f64 {
        let mut sum = 0.0_f64;
        for _ in 0..IRWIN_HALL_SAMPLES {
            sum += self.next_unit_f64();
        }
        let z = sum - 6.0;
        let bound = sigma_clamp.abs();
        z.clamp(-bound, bound)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaussDistributionSpec {
    pub sigma_clamp: f64,
    pub mean_offset_velocity: f64,
    pub std_dev_velocity: f64,
    pub mean_offset_ticks: f64,
    pub std_dev_ticks: f64,
}

impl Default for GaussDistributionSpec {
    fn default() -> Self {
        Self {
            sigma_clamp: 3.0,
            mean_offset_velocity: 0.0,
            std_dev_velocity: 6.0,
            mean_offset_ticks: 0.0,
            std_dev_ticks: 8.0,
        }
    }
}

impl GaussDistributionSpec {
    pub fn validate(&self) -> Result<(), HumanizeGaussError> {
        if !self.sigma_clamp.is_finite()
            || self.sigma_clamp < MIN_SIGMA_CLAMP
            || self.sigma_clamp > MAX_SIGMA_CLAMP
        {
            return Err(HumanizeGaussError::InvalidDistributionParam {
                field: "sigma_clamp",
                value: self.sigma_clamp,
            });
        }
        if !self.mean_offset_velocity.is_finite()
            || self.mean_offset_velocity < -MAX_VELOCITY_MEAN_OFFSET
            || self.mean_offset_velocity > MAX_VELOCITY_MEAN_OFFSET
        {
            return Err(HumanizeGaussError::InvalidDistributionParam {
                field: "mean_offset_velocity",
                value: self.mean_offset_velocity,
            });
        }
        if !self.std_dev_velocity.is_finite()
            || self.std_dev_velocity < 0.0
            || self.std_dev_velocity > MAX_VELOCITY_STD_DEV
        {
            return Err(HumanizeGaussError::InvalidDistributionParam {
                field: "std_dev_velocity",
                value: self.std_dev_velocity,
            });
        }
        let tick_limit = MAX_TIMING_JITTER_TICKS as f64;
        if !self.mean_offset_ticks.is_finite()
            || self.mean_offset_ticks < -tick_limit
            || self.mean_offset_ticks > tick_limit
        {
            return Err(HumanizeGaussError::InvalidDistributionParam {
                field: "mean_offset_ticks",
                value: self.mean_offset_ticks,
            });
        }
        if !self.std_dev_ticks.is_finite()
            || self.std_dev_ticks < 0.0
            || self.std_dev_ticks > tick_limit
        {
            return Err(HumanizeGaussError::InvalidDistributionParam {
                field: "std_dev_ticks",
                value: self.std_dev_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatAccentCurve {
    pub ppq: u64,
    pub beats_per_bar: u8,
    pub subdivision_per_beat: u8,
    pub weights: Vec<f64>,
}

impl BeatAccentCurve {
    pub fn neutral(ppq: u64) -> Result<Self, HumanizeGaussError> {
        Self::custom(ppq, 4, 1, vec![1.0, 1.0, 1.0, 1.0])
    }

    pub fn four_four_16th(ppq: u64) -> Result<Self, HumanizeGaussError> {
        Self::custom(
            ppq,
            4,
            4,
            vec![
                1.15, 0.78, 0.90, 0.74, 0.96, 0.76, 0.88, 0.72, 1.06, 0.78, 0.90, 0.74, 0.94, 0.76,
                0.86, 0.70,
            ],
        )
    }

    pub fn three_four_16th(ppq: u64) -> Result<Self, HumanizeGaussError> {
        Self::custom(
            ppq,
            3,
            4,
            vec![
                1.14, 0.76, 0.86, 0.72, 0.92, 0.74, 0.84, 0.70, 0.96, 0.75, 0.85, 0.71,
            ],
        )
    }

    pub fn six_eight_8th(ppq: u64) -> Result<Self, HumanizeGaussError> {
        Self::custom(ppq, 6, 1, vec![1.14, 0.76, 0.82, 1.02, 0.76, 0.80])
    }

    pub fn custom(
        ppq: u64,
        beats_per_bar: u8,
        subdivision_per_beat: u8,
        weights: Vec<f64>,
    ) -> Result<Self, HumanizeGaussError> {
        let curve = Self {
            ppq,
            beats_per_bar,
            subdivision_per_beat,
            weights,
        };
        curve.validate()?;
        Ok(curve)
    }

    pub fn validate(&self) -> Result<(), HumanizeGaussError> {
        if self.ppq == 0 || self.ppq > MAX_PPQ {
            return Err(HumanizeGaussError::InvalidPpq { ppq: self.ppq });
        }
        if self.beats_per_bar == 0
            || self.beats_per_bar > MAX_BEATS_PER_BAR
            || self.subdivision_per_beat == 0
            || self.subdivision_per_beat > MAX_SUBDIVISION_PER_BEAT
        {
            return Err(HumanizeGaussError::InvalidBeatGrid {
                beats_per_bar: self.beats_per_bar,
                subdivision_per_beat: self.subdivision_per_beat,
            });
        }
        let expected = usize::from(self.beats_per_bar) * usize::from(self.subdivision_per_beat);
        if self.weights.len() != expected {
            return Err(HumanizeGaussError::WeightLengthMismatch {
                expected,
                actual: self.weights.len(),
            });
        }
        for (index, &value) in self.weights.iter().enumerate() {
            if !value.is_finite() || value < 0.0 || value > MAX_WEIGHT_FACTOR {
                return Err(HumanizeGaussError::InvalidWeightValue { index, value });
            }
        }
        Ok(())
    }

    pub fn weight_at_tick(&self, tick: u64) -> f64 {
        let steps_per_bar = u128::from(self.beats_per_bar) * u128::from(self.subdivision_per_beat);
        if steps_per_bar == 0 || self.ppq == 0 || self.weights.is_empty() {
            return 1.0;
        }
        let sub = u128::from(self.subdivision_per_beat);
        let ppq = u128::from(self.ppq);
        let step_total = (u128::from(tick) * sub) / ppq;
        let idx = (step_total % steps_per_bar) as usize;
        self.weights.get(idx).copied().unwrap_or(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordCorrelationConfig {
    pub window_ticks: u64,
    pub timing_correlation: f64,
    pub velocity_correlation: f64,
}

impl Default for ChordCorrelationConfig {
    fn default() -> Self {
        Self {
            window_ticks: 24,
            timing_correlation: 0.65,
            velocity_correlation: 0.50,
        }
    }
}

impl ChordCorrelationConfig {
    pub fn validate(&self) -> Result<(), HumanizeGaussError> {
        if !self.timing_correlation.is_finite()
            || self.timing_correlation < 0.0
            || self.timing_correlation > 1.0
        {
            return Err(HumanizeGaussError::InvalidCorrelationParam {
                field: "timing_correlation",
                value: self.timing_correlation,
            });
        }
        if !self.velocity_correlation.is_finite()
            || self.velocity_correlation < 0.0
            || self.velocity_correlation > 1.0
        {
            return Err(HumanizeGaussError::InvalidCorrelationParam {
                field: "velocity_correlation",
                value: self.velocity_correlation,
            });
        }
        if self.window_ticks > MAX_TIMING_JITTER_TICKS {
            return Err(HumanizeGaussError::InvalidCorrelationParam {
                field: "window_ticks",
                value: self.window_ticks as f64,
            });
        }
        Ok(())
    }

    pub fn blend_normal(&self, shared_z: f64, independent_z: f64, correlation: f64) -> f64 {
        let rho = correlation.clamp(0.0, 1.0);
        let ortho = (1.0 - rho * rho).max(0.0).sqrt();
        rho * shared_z + ortho * independent_z
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingBoundsPolicy {
    pub clip_start_tick: u64,
    pub clip_end_tick: Option<u64>,
    pub min_duration_ticks: u64,
    pub prevent_same_pitch_overlap: bool,
    pub min_gap_ticks: u64,
    pub max_abs_shift_ticks: u64,
}

impl Default for TimingBoundsPolicy {
    fn default() -> Self {
        Self {
            clip_start_tick: 0,
            clip_end_tick: None,
            min_duration_ticks: 10,
            prevent_same_pitch_overlap: true,
            min_gap_ticks: 2,
            max_abs_shift_ticks: 120,
        }
    }
}

impl TimingBoundsPolicy {
    pub fn validate(&self) -> Result<(), HumanizeGaussError> {
        if self.min_duration_ticks == 0 {
            return Err(HumanizeGaussError::InvalidTimingBounds {
                clip_start_tick: self.clip_start_tick,
                clip_end_tick: self.clip_end_tick,
                min_duration_ticks: self.min_duration_ticks,
            });
        }
        if let Some(end_tick) = self.clip_end_tick
            && end_tick < self.clip_start_tick.saturating_add(self.min_duration_ticks)
        {
            return Err(HumanizeGaussError::InvalidTimingBounds {
                clip_start_tick: self.clip_start_tick,
                clip_end_tick: self.clip_end_tick,
                min_duration_ticks: self.min_duration_ticks,
            });
        }
        if self.max_abs_shift_ticks > MAX_TIMING_JITTER_TICKS {
            return Err(HumanizeGaussError::InvalidTimingBounds {
                clip_start_tick: self.clip_start_tick,
                clip_end_tick: self.clip_end_tick,
                min_duration_ticks: self.min_duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeNote {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl HumanizeNote {
    pub fn validate(&self) -> Result<(), HumanizeGaussError> {
        if self.velocity < MIN_MIDI_VELOCITY || self.velocity > MAX_MIDI_VELOCITY {
            return Err(HumanizeGaussError::InvalidNoteVelocity {
                note_id: self.note_id,
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(HumanizeGaussError::InvalidNoteDuration {
                note_id: self.note_id,
                duration_ticks: self.duration_ticks,
            });
        }
        Ok(())
    }

    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeGaussConfig {
    pub seed: u64,
    pub distribution: GaussDistributionSpec,
    pub accent_curve: BeatAccentCurve,
    pub accent_strength: f64,
    pub chord_correlation: ChordCorrelationConfig,
    pub timing_bounds: TimingBoundsPolicy,
}

impl HumanizeGaussConfig {
    pub fn new(seed: u64) -> Result<Self, HumanizeGaussError> {
        let cfg = Self {
            seed,
            distribution: GaussDistributionSpec::default(),
            accent_curve: BeatAccentCurve::four_four_16th(DEFAULT_PPQ)?,
            accent_strength: 0.75,
            chord_correlation: ChordCorrelationConfig::default(),
            timing_bounds: TimingBoundsPolicy::default(),
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), HumanizeGaussError> {
        self.distribution.validate()?;
        self.accent_curve.validate()?;
        if !self.accent_strength.is_finite()
            || self.accent_strength < 0.0
            || self.accent_strength > 1.0
        {
            return Err(HumanizeGaussError::InvalidDistributionParam {
                field: "accent_strength",
                value: self.accent_strength,
            });
        }
        self.chord_correlation.validate()?;
        self.timing_bounds.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeSummary {
    pub total_notes: usize,
    pub chord_groups: usize,
    pub timing_clamped_notes: usize,
    pub overlap_resolved_notes: usize,
    pub max_abs_timing_delta_ticks: u64,
    pub max_abs_velocity_delta: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeOutcome {
    pub notes: Vec<HumanizeNote>,
    pub summary: HumanizeSummary,
}

pub fn apply_velocity_humanize_gauss(
    input_notes: &[HumanizeNote],
    config: &HumanizeGaussConfig,
) -> Result<HumanizeOutcome, HumanizeGaussError> {
    config.validate()?;
    for note in input_notes {
        note.validate()?;
    }

    if input_notes.is_empty() {
        return Ok(HumanizeOutcome {
            notes: Vec::new(),
            summary: HumanizeSummary {
                total_notes: 0,
                chord_groups: 0,
                timing_clamped_notes: 0,
                overlap_resolved_notes: 0,
                max_abs_timing_delta_ticks: 0,
                max_abs_velocity_delta: 0,
            },
        });
    }

    let mut order: Vec<usize> = (0..input_notes.len()).collect();
    order.sort_by_key(|&idx| {
        let note = input_notes[idx];
        (note.start_tick, note.channel, note.pitch, note.note_id)
    });

    let mut chord_groups: Vec<Vec<usize>> = Vec::new();
    let window = config.chord_correlation.window_ticks;
    for idx in order {
        let start = input_notes[idx].start_tick;
        let joins_last = chord_groups
            .last()
            .and_then(|group| group.first().copied())
            .map(|first_idx| start.saturating_sub(input_notes[first_idx].start_tick) <= window)
            .unwrap_or(false);
        if joins_last {
            if let Some(group) = chord_groups.last_mut() {
                group.push(idx);
            }
        } else {
            chord_groups.push(vec![idx]);
        }
    }

    let mut output_notes = input_notes.to_vec();
    let mut timing_clamped_notes = 0_usize;
    let mut max_abs_timing_delta_ticks = 0_u64;
    let mut max_abs_velocity_delta = 0_u8;
    let max_shift = i128::from(config.timing_bounds.max_abs_shift_ticks);
    let sigma = config.distribution.sigma_clamp;

    for (group_index, group) in chord_groups.iter().enumerate() {
        let anchor_tick = group
            .first()
            .map(|&idx| input_notes[idx].start_tick)
            .unwrap_or(0);
        let mut group_rng =
            SplitMix64Rng::from_context(config.seed, group_index as u64, anchor_tick, 0xC0DE);
        let shared_vel_z = group_rng.next_approx_gauss_clamped(sigma);
        let shared_tick_z = group_rng.next_approx_gauss_clamped(sigma);

        for &note_idx in group {
            let note = input_notes[note_idx];
            let mut note_rng = SplitMix64Rng::from_context(
                config.seed,
                group_index as u64,
                note.note_id,
                u64::from(note.channel) << 8 | u64::from(note.pitch),
            );
            let ind_vel_z = note_rng.next_approx_gauss_clamped(sigma);
            let ind_tick_z = note_rng.next_approx_gauss_clamped(sigma);

            let vel_z = config.chord_correlation.blend_normal(
                shared_vel_z,
                ind_vel_z,
                config.chord_correlation.velocity_correlation,
            );
            let tick_z = config.chord_correlation.blend_normal(
                shared_tick_z,
                ind_tick_z,
                config.chord_correlation.timing_correlation,
            );

            let curve_weight = config.accent_curve.weight_at_tick(note.start_tick);
            let effective_weight = 1.0 + (curve_weight - 1.0) * config.accent_strength;
            let base_velocity = f64::from(note.velocity) * effective_weight;
            let vel_delta = config.distribution.mean_offset_velocity
                + config.distribution.std_dev_velocity * vel_z;
            let new_vel_f64 = (base_velocity + vel_delta)
                .round()
                .clamp(f64::from(MIN_MIDI_VELOCITY), f64::from(MAX_MIDI_VELOCITY));
            let new_velocity = new_vel_f64 as u8;
            let abs_vel_delta = new_velocity.abs_diff(note.velocity);
            if abs_vel_delta > max_abs_velocity_delta {
                max_abs_velocity_delta = abs_vel_delta;
            }

            let raw_shift_f64 =
                config.distribution.mean_offset_ticks + config.distribution.std_dev_ticks * tick_z;
            let raw_shift = raw_shift_f64.round() as i128;
            let bounded_shift = raw_shift.clamp(-max_shift, max_shift);
            let mut clamped = bounded_shift != raw_shift;

            let candidate_start = i128::from(note.start_tick) + bounded_shift;
            let min_start = i128::from(config.timing_bounds.clip_start_tick);
            let mut new_start_i128 = candidate_start.max(min_start);
            if new_start_i128 != candidate_start {
                clamped = true;
            }

            let mut new_duration = note
                .duration_ticks
                .max(config.timing_bounds.min_duration_ticks);
            if let Some(clip_end) = config.timing_bounds.clip_end_tick {
                let latest_start =
                    i128::from(clip_end.saturating_sub(config.timing_bounds.min_duration_ticks));
                if new_start_i128 > latest_start {
                    new_start_i128 = latest_start.max(min_start);
                    clamped = true;
                }
                let start_u64 = new_start_i128.max(0) as u64;
                let max_dur = clip_end.saturating_sub(start_u64);
                if new_duration > max_dur {
                    new_duration =
                        max_dur.max(config.timing_bounds.min_duration_ticks.min(max_dur));
                    clamped = true;
                }
            }

            let new_start = new_start_i128.max(0) as u64;
            if clamped {
                timing_clamped_notes += 1;
            }
            let tick_delta = new_start.abs_diff(note.start_tick);
            if tick_delta > max_abs_timing_delta_ticks {
                max_abs_timing_delta_ticks = tick_delta;
            }

            output_notes[note_idx] = HumanizeNote {
                start_tick: new_start,
                duration_ticks: new_duration,
                velocity: new_velocity,
                ..note
            };
        }
    }

    let overlap_resolved_notes = if config.timing_bounds.prevent_same_pitch_overlap {
        resolve_same_pitch_overlaps(&mut output_notes, &config.timing_bounds)
    } else {
        0
    };

    for note in &output_notes {
        let orig = input_notes
            .iter()
            .find(|item| item.note_id == note.note_id)
            .copied();
        if let Some(prev) = orig {
            let delta = note.start_tick.abs_diff(prev.start_tick);
            if delta > max_abs_timing_delta_ticks {
                max_abs_timing_delta_ticks = delta;
            }
        }
    }

    Ok(HumanizeOutcome {
        notes: output_notes,
        summary: HumanizeSummary {
            total_notes: input_notes.len(),
            chord_groups: chord_groups.len(),
            timing_clamped_notes,
            overlap_resolved_notes,
            max_abs_timing_delta_ticks,
            max_abs_velocity_delta,
        },
    })
}

fn resolve_same_pitch_overlaps(notes: &mut [HumanizeNote], bounds: &TimingBoundsPolicy) -> usize {
    let mut lanes: BTreeMap<(u8, u8), Vec<usize>> = BTreeMap::new();
    for (idx, note) in notes.iter().enumerate() {
        lanes
            .entry((note.channel, note.pitch))
            .or_default()
            .push(idx);
    }

    let mut resolved = 0_usize;
    for indices in lanes.values_mut() {
        indices.sort_by_key(|&idx| (notes[idx].start_tick, notes[idx].note_id));
        for pair_idx in 1..indices.len() {
            let prev_idx = indices[pair_idx - 1];
            let cur_idx = indices[pair_idx];
            let prev_start = notes[prev_idx].start_tick;
            let prev_end = notes[prev_idx].end_tick();
            let cur_start = notes[cur_idx].start_tick;
            let required_start = prev_end.saturating_add(bounds.min_gap_ticks);
            if required_start <= cur_start {
                continue;
            }

            let target_prev_end = cur_start.saturating_sub(bounds.min_gap_ticks);
            let min_prev_end = prev_start.saturating_add(bounds.min_duration_ticks);
            if target_prev_end >= min_prev_end {
                notes[prev_idx].duration_ticks = target_prev_end.saturating_sub(prev_start);
            } else {
                notes[prev_idx].duration_ticks = bounds.min_duration_ticks;
                let adjusted_start = notes[prev_idx]
                    .end_tick()
                    .saturating_add(bounds.min_gap_ticks);
                let final_start = if let Some(clip_end) = bounds.clip_end_tick {
                    let max_start = clip_end.saturating_sub(bounds.min_duration_ticks);
                    adjusted_start.min(max_start)
                } else {
                    adjusted_start
                };
                notes[cur_idx].start_tick = final_start.max(bounds.clip_start_tick);
                if let Some(clip_end) = bounds.clip_end_tick {
                    let max_dur = clip_end.saturating_sub(notes[cur_idx].start_tick);
                    if notes[cur_idx].duration_ticks > max_dur {
                        notes[cur_idx].duration_ticks =
                            max_dur.max(bounds.min_duration_ticks.min(max_dur));
                    }
                }
            }
            resolved += 1;
        }
    }
    resolved
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeSnapshot {
    pub revision: u64,
    pub seed: u64,
    pub notes: Vec<HumanizeNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeSession {
    original_notes: Vec<HumanizeNote>,
    current_notes: Vec<HumanizeNote>,
    undo_stack: Vec<HumanizeSnapshot>,
    redo_stack: Vec<HumanizeSnapshot>,
    max_history: usize,
    next_revision: u64,
    current_seed: u64,
}

impl HumanizeSession {
    pub fn new(notes: Vec<HumanizeNote>, max_history: usize) -> Result<Self, HumanizeGaussError> {
        if max_history == 0 || max_history > MAX_SNAPSHOT_HISTORY {
            return Err(HumanizeGaussError::InvalidHistoryLimit { max_history });
        }
        for note in &notes {
            note.validate()?;
        }
        Ok(Self {
            original_notes: notes.clone(),
            current_notes: notes,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history,
            next_revision: 1,
            current_seed: 0,
        })
    }

    pub fn apply(
        &mut self,
        config: &HumanizeGaussConfig,
    ) -> Result<HumanizeSummary, HumanizeGaussError> {
        let outcome = apply_velocity_humanize_gauss(&self.current_notes, config)?;
        let snapshot = HumanizeSnapshot {
            revision: self.next_revision,
            seed: self.current_seed,
            notes: self.current_notes.clone(),
        };
        self.next_revision = self.next_revision.saturating_add(1);
        if self.undo_stack.len() == self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
        self.current_seed = config.seed;
        self.current_notes = outcome.notes;
        Ok(outcome.summary)
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        let redo_snapshot = HumanizeSnapshot {
            revision: self.next_revision,
            seed: self.current_seed,
            notes: self.current_notes.clone(),
        };
        self.next_revision = self.next_revision.saturating_add(1);
        if self.redo_stack.len() == self.max_history {
            self.redo_stack.remove(0);
        }
        self.redo_stack.push(redo_snapshot);
        self.current_seed = prev.seed;
        self.current_notes = prev.notes;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let undo_snapshot = HumanizeSnapshot {
            revision: self.next_revision,
            seed: self.current_seed,
            notes: self.current_notes.clone(),
        };
        self.next_revision = self.next_revision.saturating_add(1);
        if self.undo_stack.len() == self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(undo_snapshot);
        self.current_seed = next.seed;
        self.current_notes = next.notes;
        true
    }

    pub fn restore_original(&mut self) {
        let snapshot = HumanizeSnapshot {
            revision: self.next_revision,
            seed: self.current_seed,
            notes: self.current_notes.clone(),
        };
        self.next_revision = self.next_revision.saturating_add(1);
        if self.undo_stack.len() == self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
        self.current_seed = 0;
        self.current_notes = self.original_notes.clone();
    }

    pub fn current_notes(&self) -> &[HumanizeNote] {
        &self.current_notes
    }

    pub fn original_notes(&self) -> &[HumanizeNote] {
        &self.original_notes
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn current_seed(&self) -> u64 {
        self.current_seed
    }
}

#[cfg(test)]
mod tests;
