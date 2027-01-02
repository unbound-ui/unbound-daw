use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum GrooveExtractError {
    InvalidGridSpec(String),
    InvalidNoteEvent(String),
    EmptyInput(String),
    InvalidConfig(String),
    InvalidTemplate(String),
    InvalidMixConfig(String),
    InvalidJitterConfig(String),
    TemplateMismatch(String),
    NonFiniteValue(String),
}

impl fmt::Display for GrooveExtractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGridSpec(msg) => write!(f, "网格规格无效：{msg}"),
            Self::InvalidNoteEvent(msg) => write!(f, "音符事件无效：{msg}"),
            Self::EmptyInput(msg) => write!(f, "输入数据为空：{msg}"),
            Self::InvalidConfig(msg) => write!(f, "提取配置无效：{msg}"),
            Self::InvalidTemplate(msg) => write!(f, "律动模板无效：{msg}"),
            Self::InvalidMixConfig(msg) => write!(f, "强度混合配置无效：{msg}"),
            Self::InvalidJitterConfig(msg) => write!(f, "随机抖动配置无效：{msg}"),
            Self::TemplateMismatch(msg) => write!(f, "律动模板规格不匹配：{msg}"),
            Self::NonFiniteValue(msg) => write!(f, "数值计算出现非有限值：{msg}"),
        }
    }
}

impl Error for GrooveExtractError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiGrooveNote {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiGrooveNote {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        if self.channel > 15 {
            return Err(GrooveExtractError::InvalidNoteEvent(format!(
                "音符 {} 的通道号 {} 超出范围 0..=15",
                self.id, self.channel
            )));
        }
        if self.pitch > 127 {
            return Err(GrooveExtractError::InvalidNoteEvent(format!(
                "音符 {} 的音高 {} 超出范围 0..=127",
                self.id, self.pitch
            )));
        }
        if self.duration_ticks == 0 {
            return Err(GrooveExtractError::InvalidNoteEvent(format!(
                "音符 {} 的时值必须大于 0",
                self.id
            )));
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(GrooveExtractError::InvalidNoteEvent(format!(
                "音符 {} 的力度 {} 超出范围 1..=127",
                self.id, self.velocity
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridSpec {
    pub ppq: u32,
    pub grid_step_ticks: u64,
    pub cycle_steps: u32,
}

impl GridSpec {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        if self.ppq == 0 {
            return Err(GrooveExtractError::InvalidGridSpec(
                "每四分音符脉冲数必须大于 0".to_string(),
            ));
        }
        if self.grid_step_ticks == 0 {
            return Err(GrooveExtractError::InvalidGridSpec(
                "网格步长脉冲数必须大于 0".to_string(),
            ));
        }
        if self.cycle_steps == 0 {
            return Err(GrooveExtractError::InvalidGridSpec(
                "循环步数必须大于 0".to_string(),
            ));
        }
        if self.cycle_ticks().is_none() {
            return Err(GrooveExtractError::InvalidGridSpec(
                "循环总脉冲数发生溢出".to_string(),
            ));
        }
        Ok(())
    }

    pub fn cycle_ticks(&self) -> Option<u64> {
        self.grid_step_ticks
            .checked_mul(u64::from(self.cycle_steps))
    }

    pub fn nearest_grid_index(&self, tick: u64) -> u64 {
        if self.grid_step_ticks == 0 {
            return 0;
        }
        let step = self.grid_step_ticks;
        let q = tick / step;
        let rem = tick % step;
        if rem.saturating_mul(2) >= step {
            q.saturating_add(1)
        } else {
            q
        }
    }

    pub fn nearest_grid_tick(&self, tick: u64) -> u64 {
        self.nearest_grid_index(tick)
            .saturating_mul(self.grid_step_ticks)
    }

    pub fn step_in_cycle(&self, grid_index: u64) -> u32 {
        if self.cycle_steps == 0 {
            return 0;
        }
        (grid_index % u64::from(self.cycle_steps)) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AggregationMode {
    Mean,
    VelocityWeightedMean,
    Median,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityBaselineMode {
    Fixed(f64),
    PatternMean,
    PatternMedian,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtractConfig {
    pub grid: GridSpec,
    pub max_timing_offset_ratio: f64,
    pub velocity_baseline: VelocityBaselineMode,
    pub min_velocity_ratio: f64,
    pub max_velocity_ratio: f64,
    pub min_gate_factor: f64,
    pub max_gate_factor: f64,
    pub aggregation: AggregationMode,
    pub min_hits_per_step: usize,
    pub fill_missing_neutral: bool,
}

impl Default for ExtractConfig {
    fn default() -> Self {
        Self {
            grid: GridSpec {
                ppq: 480,
                grid_step_ticks: 120,
                cycle_steps: 16,
            },
            max_timing_offset_ratio: 0.45,
            velocity_baseline: VelocityBaselineMode::PatternMean,
            min_velocity_ratio: 0.1,
            max_velocity_ratio: 2.5,
            min_gate_factor: 0.1,
            max_gate_factor: 8.0,
            aggregation: AggregationMode::Mean,
            min_hits_per_step: 1,
            fill_missing_neutral: false,
        }
    }
}

impl ExtractConfig {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        self.grid.validate()?;
        ensure_finite(self.max_timing_offset_ratio, "最大时值微偏比例")?;
        if self.max_timing_offset_ratio <= 0.0 || self.max_timing_offset_ratio > 0.5 {
            return Err(GrooveExtractError::InvalidConfig(
                "最大时值微偏比例必须位于 (0.0, 0.5] 区间".to_string(),
            ));
        }
        if let VelocityBaselineMode::Fixed(v) = self.velocity_baseline {
            ensure_finite(v, "固定基准力度")?;
            if !(1.0..=127.0).contains(&v) {
                return Err(GrooveExtractError::InvalidConfig(
                    "固定基准力度必须位于 [1.0, 127.0] 区间".to_string(),
                ));
            }
        }
        ensure_finite(self.min_velocity_ratio, "最小力度比例")?;
        ensure_finite(self.max_velocity_ratio, "最大力度比例")?;
        if self.min_velocity_ratio <= 0.0 || self.min_velocity_ratio > self.max_velocity_ratio {
            return Err(GrooveExtractError::InvalidConfig(
                "力度比例范围无效，须满足 0 < 最小值 <= 最大值".to_string(),
            ));
        }
        ensure_finite(self.min_gate_factor, "最小门长因子")?;
        ensure_finite(self.max_gate_factor, "最大门长因子")?;
        if self.min_gate_factor <= 0.0 || self.min_gate_factor > self.max_gate_factor {
            return Err(GrooveExtractError::InvalidConfig(
                "门长因子范围无效，须满足 0 < 最小值 <= 最大值".to_string(),
            ));
        }
        if self.min_hits_per_step == 0 {
            return Err(GrooveExtractError::InvalidConfig(
                "每步最少命中次数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveStepSample {
    pub step_index: u32,
    pub timing_offset_ratio: f64,
    pub timing_offset_ticks: f64,
    pub velocity_ratio: f64,
    pub gate_factor: f64,
    pub hit_count: usize,
    pub timing_std_dev_ticks: f64,
    pub velocity_std_dev_ratio: f64,
    pub gate_std_dev_factor: f64,
    pub confidence: f64,
}

impl GrooveStepSample {
    pub fn neutral(step_index: u32) -> Self {
        Self {
            step_index,
            timing_offset_ratio: 0.0,
            timing_offset_ticks: 0.0,
            velocity_ratio: 1.0,
            gate_factor: 1.0,
            hit_count: 0,
            timing_std_dev_ticks: 0.0,
            velocity_std_dev_ratio: 0.0,
            gate_std_dev_factor: 0.0,
            confidence: 0.0,
        }
    }

    pub fn validate(&self, cycle_steps: u32) -> Result<(), GrooveExtractError> {
        if self.step_index >= cycle_steps {
            return Err(GrooveExtractError::InvalidTemplate(format!(
                "步位索引 {} 超出循环步数 {}",
                self.step_index, cycle_steps
            )));
        }
        ensure_finite(self.timing_offset_ratio, "步位时值微偏比例")?;
        ensure_finite(self.timing_offset_ticks, "步位时值微偏脉冲")?;
        ensure_finite(self.velocity_ratio, "步位力度比例")?;
        ensure_finite(self.gate_factor, "步位门长因子")?;
        ensure_finite(self.timing_std_dev_ticks, "步位时值标准差")?;
        ensure_finite(self.velocity_std_dev_ratio, "步位力度标准差")?;
        ensure_finite(self.gate_std_dev_factor, "步位门长标准差")?;
        ensure_finite(self.confidence, "步位置信度")?;
        if self.velocity_ratio <= 0.0 {
            return Err(GrooveExtractError::InvalidTemplate(
                "步位力度比例必须大于 0".to_string(),
            ));
        }
        if self.gate_factor <= 0.0 {
            return Err(GrooveExtractError::InvalidTemplate(
                "步位门长因子必须大于 0".to_string(),
            ));
        }
        if self.timing_std_dev_ticks < 0.0
            || self.velocity_std_dev_ratio < 0.0
            || self.gate_std_dev_factor < 0.0
        {
            return Err(GrooveExtractError::InvalidTemplate(
                "步位标准差不能为负数".to_string(),
            ));
        }
        if !(0.0..=1.0).contains(&self.confidence) {
            return Err(GrooveExtractError::InvalidTemplate(
                "步位置信度必须位于 [0.0, 1.0] 区间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveTemplate {
    pub name: String,
    pub grid: GridSpec,
    pub baseline_velocity: f64,
    pub steps: BTreeMap<u32, GrooveStepSample>,
    pub matched_note_count: usize,
    pub ignored_note_count: usize,
    pub source_cycle_count: u64,
}

impl GrooveTemplate {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        self.grid.validate()?;
        if self.name.trim().is_empty() {
            return Err(GrooveExtractError::InvalidTemplate(
                "律动模板名称不能为空".to_string(),
            ));
        }
        ensure_finite(self.baseline_velocity, "模板基准力度")?;
        if !(1.0..=127.0).contains(&self.baseline_velocity) {
            return Err(GrooveExtractError::InvalidTemplate(
                "模板基准力度必须位于 [1.0, 127.0] 区间".to_string(),
            ));
        }
        if self.steps.is_empty() {
            return Err(GrooveExtractError::InvalidTemplate(
                "律动模板至少需要包含一个步位采样".to_string(),
            ));
        }
        for (&key, sample) in &self.steps {
            if key != sample.step_index {
                return Err(GrooveExtractError::InvalidTemplate(format!(
                    "步位键 {key} 与采样索引 {} 不一致",
                    sample.step_index
                )));
            }
            sample.validate(self.grid.cycle_steps)?;
        }
        Ok(())
    }

    pub fn step_or_neutral(&self, step_index: u32) -> GrooveStepSample {
        self.steps
            .get(&step_index)
            .copied()
            .unwrap_or_else(|| GrooveStepSample::neutral(step_index))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveStrengthMix {
    pub timing_strength: f64,
    pub velocity_strength: f64,
    pub gate_strength: f64,
    pub quantize_strength: f64,
    pub global_amount: f64,
    pub accent_boost: f64,
}

impl Default for GrooveStrengthMix {
    fn default() -> Self {
        Self {
            timing_strength: 1.0,
            velocity_strength: 1.0,
            gate_strength: 1.0,
            quantize_strength: 1.0,
            global_amount: 1.0,
            accent_boost: 1.0,
        }
    }
}

impl GrooveStrengthMix {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        for (value, label) in [
            (self.timing_strength, "时值微偏强度"),
            (self.velocity_strength, "力度比例强度"),
            (self.gate_strength, "门长因子强度"),
            (self.quantize_strength, "网格量化强度"),
            (self.global_amount, "全局混合强度"),
        ] {
            ensure_finite(value, label)?;
            if !(0.0..=1.0).contains(&value) {
                return Err(GrooveExtractError::InvalidMixConfig(format!(
                    "{label}必须位于 [0.0, 1.0] 区间"
                )));
            }
        }
        ensure_finite(self.accent_boost, "重音放大倍率")?;
        if !(0.0..=2.0).contains(&self.accent_boost) {
            return Err(GrooveExtractError::InvalidMixConfig(
                "重音放大倍率必须位于 [0.0, 2.0] 区间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitterDistribution {
    Uniform,
    Triangular,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JitterConfig {
    pub seed: u64,
    pub timing_jitter_ticks: f64,
    pub velocity_jitter_ratio: f64,
    pub gate_jitter_factor: f64,
    pub scale_by_step_variance: bool,
    pub variance_blend: f64,
    pub distribution: JitterDistribution,
}

impl Default for JitterConfig {
    fn default() -> Self {
        Self {
            seed: 0x2027_0102_0000_0215,
            timing_jitter_ticks: 0.0,
            velocity_jitter_ratio: 0.0,
            gate_jitter_factor: 0.0,
            scale_by_step_variance: false,
            variance_blend: 0.5,
            distribution: JitterDistribution::Uniform,
        }
    }
}

impl JitterConfig {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        ensure_finite(self.timing_jitter_ticks, "时值抖动幅度")?;
        ensure_finite(self.velocity_jitter_ratio, "力度抖动幅度")?;
        ensure_finite(self.gate_jitter_factor, "门长抖动幅度")?;
        ensure_finite(self.variance_blend, "方差混合权重")?;
        if self.timing_jitter_ticks < 0.0 {
            return Err(GrooveExtractError::InvalidJitterConfig(
                "时值抖动幅度不能为负数".to_string(),
            ));
        }
        if self.velocity_jitter_ratio < 0.0 || self.velocity_jitter_ratio > 1.0 {
            return Err(GrooveExtractError::InvalidJitterConfig(
                "力度抖动幅度必须位于 [0.0, 1.0] 区间".to_string(),
            ));
        }
        if self.gate_jitter_factor < 0.0 || self.gate_jitter_factor > 1.0 {
            return Err(GrooveExtractError::InvalidJitterConfig(
                "门长抖动幅度必须位于 [0.0, 1.0] 区间".to_string(),
            ));
        }
        if !(0.0..=1.0).contains(&self.variance_blend) {
            return Err(GrooveExtractError::InvalidJitterConfig(
                "方差混合权重必须位于 [0.0, 1.0] 区间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveApplyConfig {
    pub mix: GrooveStrengthMix,
    pub jitter: JitterConfig,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub min_duration_ticks: u64,
    pub max_duration_ticks: Option<u64>,
    pub preserve_note_order: bool,
}

impl Default for GrooveApplyConfig {
    fn default() -> Self {
        Self {
            mix: GrooveStrengthMix::default(),
            jitter: JitterConfig::default(),
            min_velocity: 1,
            max_velocity: 127,
            min_duration_ticks: 1,
            max_duration_ticks: None,
            preserve_note_order: false,
        }
    }
}

impl GrooveApplyConfig {
    pub fn validate(&self) -> Result<(), GrooveExtractError> {
        self.mix.validate()?;
        self.jitter.validate()?;
        if self.min_velocity == 0
            || self.max_velocity > 127
            || self.min_velocity > self.max_velocity
        {
            return Err(GrooveExtractError::InvalidMixConfig(
                "输出力度上下界无效，须满足 1 <= 最小值 <= 最大值 <= 127".to_string(),
            ));
        }
        if self.min_duration_ticks == 0 {
            return Err(GrooveExtractError::InvalidMixConfig(
                "输出最小时值必须大于 0".to_string(),
            ));
        }
        if let Some(max_dur) = self.max_duration_ticks
            && max_dur < self.min_duration_ticks
        {
            return Err(GrooveExtractError::InvalidMixConfig(
                "输出最大时值不能小于最小时值".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppliedGrooveNote {
    pub note: MidiGrooveNote,
    pub grid_tick: u64,
    pub step_index: u32,
    pub applied_timing_delta_ticks: i64,
    pub applied_velocity_ratio: f64,
    pub applied_gate_factor: f64,
    pub jitter_timing_ticks: f64,
    pub jitter_velocity_ratio: f64,
    pub jitter_gate_factor: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveApplyReport {
    pub notes: Vec<AppliedGrooveNote>,
    pub mean_abs_timing_delta_ticks: f64,
    pub max_abs_timing_delta_ticks: i64,
    pub mean_velocity_delta: f64,
    pub mean_gate_factor: f64,
    pub step_usage: BTreeMap<u32, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateBlendInput {
    pub template: GrooveTemplate,
    pub weight: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveDiffMetrics {
    pub rms_timing_offset_ratio: f64,
    pub rms_velocity_ratio: f64,
    pub rms_gate_factor: f64,
    pub max_timing_offset_ratio: f64,
    pub compared_steps: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepDelta {
    pub step_index: u32,
    pub timing_offset_ratio_delta: f64,
    pub velocity_ratio_delta: f64,
    pub gate_factor_delta: f64,
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / 9_007_199_254_740_992.0)
    }

    fn next_signed(&mut self, distribution: JitterDistribution) -> f64 {
        match distribution {
            JitterDistribution::Uniform => self.next_unit_f64() * 2.0 - 1.0,
            JitterDistribution::Triangular => self.next_unit_f64() - self.next_unit_f64(),
        }
    }
}

struct StepBucket {
    timing_ratios: Vec<f64>,
    timing_ticks: Vec<f64>,
    velocity_ratios: Vec<f64>,
    gate_factors: Vec<f64>,
    weights: Vec<f64>,
}

impl StepBucket {
    fn new() -> Self {
        Self {
            timing_ratios: Vec::new(),
            timing_ticks: Vec::new(),
            velocity_ratios: Vec::new(),
            gate_factors: Vec::new(),
            weights: Vec::new(),
        }
    }
}

fn ensure_finite(value: f64, label: &str) -> Result<(), GrooveExtractError> {
    if !value.is_finite() {
        return Err(GrooveExtractError::NonFiniteValue(format!(
            "{label}不是有限数值"
        )));
    }
    Ok(())
}

fn compute_median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) * 0.5
    } else {
        sorted[mid]
    }
}

fn aggregate_values(values: &[f64], weights: &[f64], mode: AggregationMode) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    match mode {
        AggregationMode::Mean => values.iter().sum::<f64>() / (values.len() as f64),
        AggregationMode::VelocityWeightedMean => {
            let weight_sum: f64 = weights.iter().sum();
            if weight_sum <= 0.0 {
                return values.iter().sum::<f64>() / (values.len() as f64);
            }
            let weighted: f64 = values.iter().zip(weights.iter()).map(|(v, w)| v * w).sum();
            weighted / weight_sum
        }
        AggregationMode::Median => compute_median(values),
    }
}

fn population_std_dev(values: &[f64]) -> f64 {
    if values.len() <= 1 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / (values.len() as f64);
    let variance = values
        .iter()
        .map(|v| {
            let d = v - mean;
            d * d
        })
        .sum::<f64>()
        / (values.len() as f64);
    variance.max(0.0).sqrt()
}

pub fn extract_groove_template(
    name: impl Into<String>,
    notes: &[MidiGrooveNote],
    config: &ExtractConfig,
) -> Result<GrooveTemplate, GrooveExtractError> {
    config.validate()?;
    let template_name = name.into();
    if template_name.trim().is_empty() {
        return Err(GrooveExtractError::InvalidConfig(
            "律动模板名称不能为空".to_string(),
        ));
    }
    if notes.is_empty() {
        return Err(GrooveExtractError::EmptyInput(
            "参考音符列表不能为空".to_string(),
        ));
    }
    for note in notes {
        note.validate()?;
    }

    let baseline_velocity = match config.velocity_baseline {
        VelocityBaselineMode::Fixed(v) => v,
        VelocityBaselineMode::PatternMean => {
            notes.iter().map(|n| f64::from(n.velocity)).sum::<f64>() / (notes.len() as f64)
        }
        VelocityBaselineMode::PatternMedian => {
            let velocities: Vec<f64> = notes.iter().map(|n| f64::from(n.velocity)).collect();
            compute_median(&velocities)
        }
    };
    ensure_finite(baseline_velocity, "参考基准力度")?;
    let baseline_velocity = baseline_velocity.clamp(1.0, 127.0);

    let step_ticks = config.grid.grid_step_ticks as f64;
    let max_offset_ticks = config.max_timing_offset_ratio * step_ticks;
    let mut buckets: BTreeMap<u32, StepBucket> = BTreeMap::new();
    let mut matched_note_count = 0usize;
    let mut ignored_note_count = 0usize;
    let mut observed_cycles: BTreeSet<u64> = BTreeSet::new();

    for note in notes {
        let grid_index = config.grid.nearest_grid_index(note.start_tick);
        let grid_tick = grid_index.saturating_mul(config.grid.grid_step_ticks);
        let offset_ticks = (note.start_tick as i128 - grid_tick as i128) as f64;
        if offset_ticks.abs() > max_offset_ticks {
            ignored_note_count += 1;
            continue;
        }
        let step_index = config.grid.step_in_cycle(grid_index);
        let cycle_index = grid_index / u64::from(config.grid.cycle_steps);
        observed_cycles.insert(cycle_index);

        let timing_ratio = (offset_ticks / step_ticks).clamp(
            -config.max_timing_offset_ratio,
            config.max_timing_offset_ratio,
        );
        let velocity_ratio = (f64::from(note.velocity) / baseline_velocity)
            .clamp(config.min_velocity_ratio, config.max_velocity_ratio);
        let gate_factor = ((note.duration_ticks as f64) / step_ticks)
            .clamp(config.min_gate_factor, config.max_gate_factor);

        let bucket = buckets.entry(step_index).or_insert_with(StepBucket::new);
        bucket.timing_ratios.push(timing_ratio);
        bucket.timing_ticks.push(offset_ticks);
        bucket.velocity_ratios.push(velocity_ratio);
        bucket.gate_factors.push(gate_factor);
        bucket.weights.push(f64::from(note.velocity));
        matched_note_count += 1;
    }

    if matched_note_count == 0 {
        return Err(GrooveExtractError::EmptyInput(
            "所有参考音符均超出时值微偏窗口".to_string(),
        ));
    }

    let mut steps: BTreeMap<u32, GrooveStepSample> = BTreeMap::new();
    for (&step_index, bucket) in &buckets {
        let hit_count = bucket.timing_ratios.len();
        if hit_count < config.min_hits_per_step {
            continue;
        }
        let timing_offset_ratio =
            aggregate_values(&bucket.timing_ratios, &bucket.weights, config.aggregation);
        let timing_offset_ticks =
            aggregate_values(&bucket.timing_ticks, &bucket.weights, config.aggregation);
        let velocity_ratio =
            aggregate_values(&bucket.velocity_ratios, &bucket.weights, config.aggregation)
                .clamp(config.min_velocity_ratio, config.max_velocity_ratio);
        let gate_factor =
            aggregate_values(&bucket.gate_factors, &bucket.weights, config.aggregation)
                .clamp(config.min_gate_factor, config.max_gate_factor);

        let timing_std_dev_ticks = population_std_dev(&bucket.timing_ticks);
        let velocity_std_dev_ratio = population_std_dev(&bucket.velocity_ratios);
        let gate_std_dev_factor = population_std_dev(&bucket.gate_factors);
        let confidence = (hit_count as f64) / (hit_count as f64 + 2.0);

        steps.insert(
            step_index,
            GrooveStepSample {
                step_index,
                timing_offset_ratio,
                timing_offset_ticks,
                velocity_ratio,
                gate_factor,
                hit_count,
                timing_std_dev_ticks,
                velocity_std_dev_ratio,
                gate_std_dev_factor,
                confidence,
            },
        );
    }

    if config.fill_missing_neutral {
        for step_index in 0..config.grid.cycle_steps {
            steps
                .entry(step_index)
                .or_insert_with(|| GrooveStepSample::neutral(step_index));
        }
    }

    if steps.is_empty() {
        return Err(GrooveExtractError::EmptyInput(
            "没有任何步位满足最少命中次数要求".to_string(),
        ));
    }

    let template = GrooveTemplate {
        name: template_name,
        grid: config.grid,
        baseline_velocity,
        steps,
        matched_note_count,
        ignored_note_count,
        source_cycle_count: observed_cycles.len() as u64,
    };
    template.validate()?;
    Ok(template)
}

pub fn blend_groove_templates(
    name: impl Into<String>,
    inputs: &[TemplateBlendInput],
) -> Result<GrooveTemplate, GrooveExtractError> {
    let template_name = name.into();
    if template_name.trim().is_empty() {
        return Err(GrooveExtractError::InvalidConfig(
            "混合模板名称不能为空".to_string(),
        ));
    }
    if inputs.is_empty() {
        return Err(GrooveExtractError::EmptyInput(
            "待混合律动模板列表不能为空".to_string(),
        ));
    }

    let reference_grid = inputs[0].template.grid;
    let mut total_weight = 0.0;
    let mut all_steps: BTreeSet<u32> = BTreeSet::new();
    let mut weighted_baseline = 0.0;
    let mut total_matched = 0usize;
    let mut total_ignored = 0usize;
    let mut max_cycles = 0u64;

    for input in inputs {
        input.template.validate()?;
        ensure_finite(input.weight, "模板混合权重")?;
        if input.weight < 0.0 {
            return Err(GrooveExtractError::InvalidMixConfig(
                "模板混合权重不能为负数".to_string(),
            ));
        }
        if input.template.grid != reference_grid {
            return Err(GrooveExtractError::TemplateMismatch(
                "所有待混合模板必须具有相同的网格规格".to_string(),
            ));
        }
        total_weight += input.weight;
        weighted_baseline += input.template.baseline_velocity * input.weight;
        total_matched = total_matched.saturating_add(input.template.matched_note_count);
        total_ignored = total_ignored.saturating_add(input.template.ignored_note_count);
        max_cycles = max_cycles.max(input.template.source_cycle_count);
        for &step_index in input.template.steps.keys() {
            all_steps.insert(step_index);
        }
    }

    if total_weight <= 0.0 {
        return Err(GrooveExtractError::InvalidMixConfig(
            "模板混合权重总和必须大于 0".to_string(),
        ));
    }

    let mut steps: BTreeMap<u32, GrooveStepSample> = BTreeMap::new();
    for step_index in all_steps {
        let mut timing_ratio = 0.0;
        let mut timing_ticks = 0.0;
        let mut velocity_ratio = 0.0;
        let mut gate_factor = 0.0;
        let mut timing_std = 0.0;
        let mut velocity_std = 0.0;
        let mut gate_std = 0.0;
        let mut confidence = 0.0;
        let mut hit_count = 0usize;

        for input in inputs {
            let norm_w = input.weight / total_weight;
            let sample = input.template.step_or_neutral(step_index);
            timing_ratio += sample.timing_offset_ratio * norm_w;
            timing_ticks += sample.timing_offset_ticks * norm_w;
            velocity_ratio += sample.velocity_ratio * norm_w;
            gate_factor += sample.gate_factor * norm_w;
            timing_std += sample.timing_std_dev_ticks * norm_w;
            velocity_std += sample.velocity_std_dev_ratio * norm_w;
            gate_std += sample.gate_std_dev_factor * norm_w;
            confidence += sample.confidence * norm_w;
            hit_count = hit_count.saturating_add(sample.hit_count);
        }

        steps.insert(
            step_index,
            GrooveStepSample {
                step_index,
                timing_offset_ratio: timing_ratio,
                timing_offset_ticks: timing_ticks,
                velocity_ratio: velocity_ratio.max(0.01),
                gate_factor: gate_factor.max(0.01),
                hit_count,
                timing_std_dev_ticks: timing_std,
                velocity_std_dev_ratio: velocity_std,
                gate_std_dev_factor: gate_std,
                confidence: confidence.clamp(0.0, 1.0),
            },
        );
    }

    let blended = GrooveTemplate {
        name: template_name,
        grid: reference_grid,
        baseline_velocity: (weighted_baseline / total_weight).clamp(1.0, 127.0),
        steps,
        matched_note_count: total_matched,
        ignored_note_count: total_ignored,
        source_cycle_count: max_cycles,
    };
    blended.validate()?;
    Ok(blended)
}

pub fn invert_groove_template(
    name: impl Into<String>,
    template: &GrooveTemplate,
) -> Result<GrooveTemplate, GrooveExtractError> {
    template.validate()?;
    let inverted_name = name.into();
    if inverted_name.trim().is_empty() {
        return Err(GrooveExtractError::InvalidConfig(
            "反转模板名称不能为空".to_string(),
        ));
    }
    let mut steps = BTreeMap::new();
    for (&step_index, sample) in &template.steps {
        let velocity_ratio = (1.0 / sample.velocity_ratio).clamp(0.1, 10.0);
        let gate_factor = (1.0 / sample.gate_factor).clamp(0.1, 10.0);
        steps.insert(
            step_index,
            GrooveStepSample {
                step_index,
                timing_offset_ratio: -sample.timing_offset_ratio,
                timing_offset_ticks: -sample.timing_offset_ticks,
                velocity_ratio,
                gate_factor,
                hit_count: sample.hit_count,
                timing_std_dev_ticks: sample.timing_std_dev_ticks,
                velocity_std_dev_ratio: sample.velocity_std_dev_ratio,
                gate_std_dev_factor: sample.gate_std_dev_factor,
                confidence: sample.confidence,
            },
        );
    }
    let inverted = GrooveTemplate {
        name: inverted_name,
        grid: template.grid,
        baseline_velocity: template.baseline_velocity,
        steps,
        matched_note_count: template.matched_note_count,
        ignored_note_count: template.ignored_note_count,
        source_cycle_count: template.source_cycle_count,
    };
    inverted.validate()?;
    Ok(inverted)
}

pub fn compute_step_deltas(
    left: &GrooveTemplate,
    right: &GrooveTemplate,
) -> Result<Vec<StepDelta>, GrooveExtractError> {
    left.validate()?;
    right.validate()?;
    if left.grid != right.grid {
        return Err(GrooveExtractError::TemplateMismatch(
            "对比模板的网格规格不一致".to_string(),
        ));
    }
    let mut keys: BTreeSet<u32> = BTreeSet::new();
    keys.extend(left.steps.keys().copied());
    keys.extend(right.steps.keys().copied());
    let mut deltas = Vec::with_capacity(keys.len());
    for step_index in keys {
        let a = left.step_or_neutral(step_index);
        let b = right.step_or_neutral(step_index);
        deltas.push(StepDelta {
            step_index,
            timing_offset_ratio_delta: b.timing_offset_ratio - a.timing_offset_ratio,
            velocity_ratio_delta: b.velocity_ratio - a.velocity_ratio,
            gate_factor_delta: b.gate_factor - a.gate_factor,
        });
    }
    Ok(deltas)
}

pub fn compute_groove_diff(
    left: &GrooveTemplate,
    right: &GrooveTemplate,
) -> Result<GrooveDiffMetrics, GrooveExtractError> {
    let deltas = compute_step_deltas(left, right)?;
    if deltas.is_empty() {
        return Ok(GrooveDiffMetrics {
            rms_timing_offset_ratio: 0.0,
            rms_velocity_ratio: 0.0,
            rms_gate_factor: 0.0,
            max_timing_offset_ratio: 0.0,
            compared_steps: 0,
        });
    }
    let n = deltas.len() as f64;
    let sum_t = deltas
        .iter()
        .map(|d| d.timing_offset_ratio_delta * d.timing_offset_ratio_delta)
        .sum::<f64>();
    let sum_v = deltas
        .iter()
        .map(|d| d.velocity_ratio_delta * d.velocity_ratio_delta)
        .sum::<f64>();
    let sum_g = deltas
        .iter()
        .map(|d| d.gate_factor_delta * d.gate_factor_delta)
        .sum::<f64>();
    let max_t = deltas
        .iter()
        .map(|d| d.timing_offset_ratio_delta.abs())
        .fold(0.0_f64, f64::max);
    Ok(GrooveDiffMetrics {
        rms_timing_offset_ratio: (sum_t / n).sqrt(),
        rms_velocity_ratio: (sum_v / n).sqrt(),
        rms_gate_factor: (sum_g / n).sqrt(),
        max_timing_offset_ratio: max_t,
        compared_steps: deltas.len(),
    })
}

pub fn apply_groove_template(
    notes: &[MidiGrooveNote],
    template: &GrooveTemplate,
    config: &GrooveApplyConfig,
) -> Result<GrooveApplyReport, GrooveExtractError> {
    template.validate()?;
    config.validate()?;
    if notes.is_empty() {
        return Err(GrooveExtractError::EmptyInput(
            "目标音符列表不能为空".to_string(),
        ));
    }
    for note in notes {
        note.validate()?;
    }

    let mut prng = SplitMix64::new(config.jitter.seed);
    let mix = config.mix;
    let jitter = config.jitter;
    let global = mix.global_amount;
    let eff_quantize = mix.quantize_strength * global;
    let eff_timing = mix.timing_strength * global;
    let eff_velocity = mix.velocity_strength * global;
    let eff_gate = mix.gate_strength * global;

    let mut applied_notes = Vec::with_capacity(notes.len());
    let mut step_usage: BTreeMap<u32, usize> = BTreeMap::new();
    let mut sum_abs_timing = 0.0;
    let mut max_abs_timing = 0i64;
    let mut sum_vel_delta = 0.0;
    let mut sum_gate_factor = 0.0;

    for note in notes {
        let grid_index = template.grid.nearest_grid_index(note.start_tick);
        let grid_tick = grid_index.saturating_mul(template.grid.grid_step_ticks);
        let step_index = template.grid.step_in_cycle(grid_index);
        let sample = template.step_or_neutral(step_index);

        let timing_amp = if jitter.scale_by_step_variance {
            jitter.timing_jitter_ticks * (1.0 - jitter.variance_blend)
                + sample.timing_std_dev_ticks * jitter.variance_blend
        } else {
            jitter.timing_jitter_ticks
        };
        let velocity_amp = if jitter.scale_by_step_variance {
            jitter.velocity_jitter_ratio * (1.0 - jitter.variance_blend)
                + sample.velocity_std_dev_ratio * jitter.variance_blend
        } else {
            jitter.velocity_jitter_ratio
        };
        let gate_amp = if jitter.scale_by_step_variance {
            jitter.gate_jitter_factor * (1.0 - jitter.variance_blend)
                + sample.gate_std_dev_factor * jitter.variance_blend
        } else {
            jitter.gate_jitter_factor
        };

        let jitter_timing = prng.next_signed(jitter.distribution) * timing_amp;
        let jitter_velocity = prng.next_signed(jitter.distribution) * velocity_amp;
        let jitter_gate = prng.next_signed(jitter.distribution) * gate_amp;

        let orig_start = note.start_tick as f64;
        let quantized_start = orig_start + ((grid_tick as f64) - orig_start) * eff_quantize;
        let raw_target_start =
            quantized_start + sample.timing_offset_ticks * eff_timing + jitter_timing;
        ensure_finite(raw_target_start, "目标音符起始脉冲")?;
        let new_start_tick = raw_target_start.round().max(0.0) as u64;
        let timing_delta = new_start_tick as i64 - note.start_tick as i64;

        let blended_vel_ratio = (1.0
            + (sample.velocity_ratio - 1.0) * mix.accent_boost * eff_velocity
            + jitter_velocity)
            .max(0.0);
        let raw_velocity = f64::from(note.velocity) * blended_vel_ratio;
        ensure_finite(raw_velocity, "目标音符力度")?;
        let new_velocity = raw_velocity.round().clamp(
            f64::from(config.min_velocity),
            f64::from(config.max_velocity),
        ) as u8;

        let blended_gate_factor =
            (1.0 + (sample.gate_factor - 1.0) * eff_gate + jitter_gate).max(0.05);
        let raw_duration = (note.duration_ticks as f64) * blended_gate_factor;
        ensure_finite(raw_duration, "目标音符时值")?;
        let mut new_duration = raw_duration.round().max(config.min_duration_ticks as f64) as u64;
        if let Some(max_dur) = config.max_duration_ticks {
            new_duration = new_duration.min(max_dur);
        }

        let updated = MidiGrooveNote {
            id: note.id,
            channel: note.channel,
            pitch: note.pitch,
            start_tick: new_start_tick,
            duration_ticks: new_duration,
            velocity: new_velocity,
        };

        *step_usage.entry(step_index).or_insert(0) += 1;
        sum_abs_timing += (timing_delta.unsigned_abs()) as f64;
        max_abs_timing = max_abs_timing.max(timing_delta.saturating_abs());
        sum_vel_delta += f64::from(new_velocity) - f64::from(note.velocity);
        sum_gate_factor += blended_gate_factor;

        applied_notes.push(AppliedGrooveNote {
            note: updated,
            grid_tick,
            step_index,
            applied_timing_delta_ticks: timing_delta,
            applied_velocity_ratio: blended_vel_ratio,
            applied_gate_factor: blended_gate_factor,
            jitter_timing_ticks: jitter_timing,
            jitter_velocity_ratio: jitter_velocity,
            jitter_gate_factor: jitter_gate,
        });
    }

    if !config.preserve_note_order {
        applied_notes.sort_by_key(|item| (item.note.start_tick, item.note.pitch, item.note.id));
    }

    let count = applied_notes.len() as f64;
    Ok(GrooveApplyReport {
        notes: applied_notes,
        mean_abs_timing_delta_ticks: sum_abs_timing / count,
        max_abs_timing_delta_ticks: max_abs_timing,
        mean_velocity_delta: sum_vel_delta / count,
        mean_gate_factor: sum_gate_factor / count,
        step_usage,
    })
}

#[cfg(test)]
mod tests;
