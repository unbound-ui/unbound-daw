use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM_LIMIT: f64 = 20.0;
const MAX_BPM_LIMIT: f64 = 400.0;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 96_000;
const DEFAULT_PPQ: u32 = 960;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_BPM: f64 = 120.0;
const EPS: f64 = 1e-9;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq)]
pub enum BeatGridError {
    InvalidSampleRate(u32),
    InvalidBpm(f64),
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidPpq(u32),
    InvalidWindowConfig(String),
    InvalidSensitivity(f64),
    InvalidTapSequence(String),
    InsufficientTaps { required: usize, actual: usize },
    InvalidBeatPosition(String),
    InvalidAnchorId(u64),
    DuplicateAnchorId(u64),
    NonMonotonicAnchors(String),
    AnchorLocked(u64),
    AnchorNotFound(u64),
    InvalidClipRange { start: u64, end: u64 },
    EmptySignal,
    EmptyBeatMarkers,
    EmptyMeasureList,
    InvalidRemapPolicy(String),
    InvalidSubdivision(String),
    InvalidSwingRatio(f64),
    InvalidConfidence(f64),
    InvalidConformStrength(f64),
    InvalidSmoothingAlpha(f64),
    NumericOverflow(String),
    AnchorOutOfBounds { sample_pos: u64, limit: u64 },
    InvalidTempoRamp(String),
    InvalidGrooveTemplate(String),
}

impl fmt::Display for BeatGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "无效的采样率：{sr}，允许范围为 {MIN_SAMPLE_RATE}..={MAX_SAMPLE_RATE}"
                )
            }
            Self::InvalidBpm(bpm) => {
                write!(
                    f,
                    "无效的速度值：{bpm:.4} BPM，允许范围为 {MIN_BPM_LIMIT}..={MAX_BPM_LIMIT}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "无效的拍号：{numerator}/{denominator}"),
            Self::InvalidPpq(ppq) => {
                write!(
                    f,
                    "无效的 PPQ 分辨率：{ppq}，允许范围为 {MIN_PPQ}..={MAX_PPQ}"
                )
            }
            Self::InvalidWindowConfig(msg) => write!(f, "无效的侦测窗口配置：{msg}"),
            Self::InvalidSensitivity(val) => {
                write!(f, "无效的侦测灵敏度：{val:.4}，允许范围为 0.0..=1.0")
            }
            Self::InvalidTapSequence(msg) => write!(f, "无效的打拍序列：{msg}"),
            Self::InsufficientTaps { required, actual } => {
                write!(
                    f,
                    "打拍次数不足：至少需要 {required} 次，当前仅 {actual} 次"
                )
            }
            Self::InvalidBeatPosition(msg) => write!(f, "无效的节拍位置：{msg}"),
            Self::InvalidAnchorId(id) => write!(f, "无效的网格锚点编号：{id}"),
            Self::DuplicateAnchorId(id) => write!(f, "重复的网格锚点编号：{id}"),
            Self::NonMonotonicAnchors(msg) => write!(f, "网格锚点不满足严格单调递增：{msg}"),
            Self::AnchorLocked(id) => write!(f, "网格锚点已锁定，禁止修改：{id}"),
            Self::AnchorNotFound(id) => write!(f, "未找到指定的网格锚点：{id}"),
            Self::InvalidClipRange { start, end } => {
                write!(f, "无效的音频切片范围：起始 {start}，结束 {end}")
            }
            Self::EmptySignal => write!(f, "输入音频包络信号为空"),
            Self::EmptyBeatMarkers => write!(f, "节拍标记列表为空"),
            Self::EmptyMeasureList => write!(f, "小节候选列表为空"),
            Self::InvalidRemapPolicy(msg) => write!(f, "无效的网格重映射策略：{msg}"),
            Self::InvalidSubdivision(msg) => write!(f, "无效的细分网格设置：{msg}"),
            Self::InvalidSwingRatio(r) => {
                write!(f, "无效的摇摆比例：{r:.4}，允许范围为 0.5..=0.75")
            }
            Self::InvalidConfidence(c) => {
                write!(f, "无效的置信度：{c:.4}，允许范围为 0.0..=1.0")
            }
            Self::InvalidConformStrength(s) => {
                write!(f, "无效的吸附对齐强度：{s:.4}，允许范围为 0.0..=1.0")
            }
            Self::InvalidSmoothingAlpha(a) => {
                write!(f, "无效的平滑系数：{a:.4}，允许范围为 0.0<..<=1.0")
            }
            Self::NumericOverflow(msg) => write!(f, "数值计算溢出：{msg}"),
            Self::AnchorOutOfBounds { sample_pos, limit } => {
                write!(f, "锚点采样位置越界：{sample_pos} 超出上限 {limit}")
            }
            Self::InvalidTempoRamp(msg) => write!(f, "无效的速度渐变参数：{msg}"),
            Self::InvalidGrooveTemplate(msg) => write!(f, "无效的律动模板：{msg}"),
        }
    }
}

impl Error for BeatGridError {}

fn validate_sample_rate(sample_rate: u32) -> Result<u32, BeatGridError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(BeatGridError::InvalidSampleRate(sample_rate));
    }
    Ok(sample_rate)
}

fn validate_ppq(ppq: u32) -> Result<u32, BeatGridError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(BeatGridError::InvalidPpq(ppq));
    }
    Ok(ppq)
}

fn clamp_unit(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_i64(hash: u64, value: i64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_u16(hash: u64, value: u16) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_bytes(hash, &normalized.to_le_bytes())
}

fn linear_to_db(amp: f64) -> f64 {
    let safe = amp.max(1e-12);
    20.0 * safe.log10()
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn median_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    let mid = n / 2;
    if n % 2 == 1 {
        sorted[mid]
    } else {
        0.5 * (sorted[mid - 1] + sorted[mid])
    }
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let clamped = p.clamp(0.0, 1.0);
    let pos = clamped * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

fn compute_mad(values: &[f64], median: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut devs: Vec<f64> = values.iter().map(|v| (*v - median).abs()).collect();
    devs.sort_by(|a, b| a.total_cmp(b));
    median_sorted(&devs)
}

fn compute_rms(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = values.iter().map(|v| v * v).sum();
    (sum_sq / values.len() as f64).sqrt()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SamplePos(pub u64);

impl SamplePos {
    pub fn as_u64(self) -> u64 {
        self.0
    }

    pub fn checked_add(self, delta: u64) -> Result<Self, BeatGridError> {
        self.0
            .checked_add(delta)
            .map(Self)
            .ok_or_else(|| BeatGridError::NumericOverflow("采样位置加法溢出".to_string()))
    }

    pub fn checked_sub(self, delta: u64) -> Result<Self, BeatGridError> {
        self.0
            .checked_sub(delta)
            .map(Self)
            .ok_or_else(|| BeatGridError::NumericOverflow("采样位置减法下溢".to_string()))
    }

    pub fn to_ms(self, sample_rate: u32) -> Result<f64, BeatGridError> {
        let sr = validate_sample_rate(sample_rate)?;
        Ok((self.0 as f64 / sr as f64) * 1000.0)
    }

    pub fn from_ms(ms: f64, sample_rate: u32) -> Result<Self, BeatGridError> {
        let sr = validate_sample_rate(sample_rate)?;
        if !ms.is_finite() || ms < 0.0 {
            return Err(BeatGridError::InvalidBeatPosition(
                "毫秒时间戳不能为负数或非有限值".to_string(),
            ));
        }
        let samples = (ms * 0.001 * sr as f64).round();
        if !samples.is_finite() || samples < 0.0 || samples > u64::MAX as f64 {
            return Err(BeatGridError::NumericOverflow(
                "毫秒转采样位置溢出".to_string(),
            ));
        }
        Ok(Self(samples as u64))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicalTick(pub i64);

impl MusicalTick {
    pub fn as_i64(self) -> i64 {
        self.0
    }

    pub fn checked_add(self, delta: i64) -> Result<Self, BeatGridError> {
        self.0
            .checked_add(delta)
            .map(Self)
            .ok_or_else(|| BeatGridError::NumericOverflow("音乐 Tick 加法溢出".to_string()))
    }

    pub fn checked_sub(self, delta: i64) -> Result<Self, BeatGridError> {
        self.0
            .checked_sub(delta)
            .map(Self)
            .ok_or_else(|| BeatGridError::NumericOverflow("音乐 Tick 减法溢出".to_string()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AnchorId(pub u64);

impl AnchorId {
    pub fn new(raw: u64) -> Result<Self, BeatGridError> {
        if raw == 0 {
            return Err(BeatGridError::InvalidAnchorId(raw));
        }
        Ok(Self(raw))
    }

    pub fn as_u64(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct BeatConfidence(f64);

impl BeatConfidence {
    pub fn new(value: f64) -> Result<Self, BeatGridError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(BeatGridError::InvalidConfidence(value));
        }
        Ok(Self(value))
    }

    pub fn clamped(value: f64) -> Self {
        Self(clamp_unit(value))
    }

    pub fn as_f64(self) -> f64 {
        self.0
    }

    pub fn meets(self, threshold: f64) -> bool {
        self.0 + EPS >= threshold
    }
}

impl Default for BeatConfidence {
    fn default() -> Self {
        Self(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatStrength {
    Ghost,
    Subdivision,
    WeakBeat,
    StrongBeat,
    Downbeat,
}

impl BeatStrength {
    pub fn weight(self) -> f64 {
        match self {
            Self::Downbeat => 1.0,
            Self::StrongBeat => 0.85,
            Self::WeakBeat => 0.6,
            Self::Subdivision => 0.35,
            Self::Ghost => 0.15,
        }
    }

    pub fn is_accent(self) -> bool {
        matches!(self, Self::Downbeat | Self::StrongBeat)
    }

    pub fn is_primary_beat(self) -> bool {
        matches!(self, Self::Downbeat | Self::StrongBeat | Self::WeakBeat)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Downbeat => "强拍头",
            Self::StrongBeat => "次强拍",
            Self::WeakBeat => "弱拍",
            Self::Subdivision => "细分拍",
            Self::Ghost => "幽灵音",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, BeatGridError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 64 || !valid_denom {
            return Err(BeatGridError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_time() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn beats_per_bar(self) -> u16 {
        self.numerator
    }

    pub fn is_compound(self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }

    pub fn grouping_count(self) -> u16 {
        if self.is_compound() {
            self.numerator / 3
        } else {
            self.numerator
        }
    }

    pub fn quarter_notes_per_bar(self) -> f64 {
        (f64::from(self.numerator) * 4.0) / f64::from(self.denominator)
    }

    pub fn ticks_per_beat(self, ppq: u32) -> Result<i64, BeatGridError> {
        let valid_ppq = validate_ppq(ppq)?;
        let num = i64::from(valid_ppq)
            .checked_mul(4)
            .ok_or_else(|| BeatGridError::NumericOverflow("每拍 Tick 计算溢出".to_string()))?;
        Ok(num / i64::from(self.denominator))
    }

    pub fn ticks_per_bar(self, ppq: u32) -> Result<i64, BeatGridError> {
        let per_beat = self.ticks_per_beat(ppq)?;
        per_beat
            .checked_mul(i64::from(self.numerator))
            .ok_or_else(|| BeatGridError::NumericOverflow("每小节 Tick 计算溢出".to_string()))
    }

    pub fn beat_strength_for_index(self, beat_in_bar: u16) -> BeatStrength {
        if beat_in_bar == 0 {
            return BeatStrength::Downbeat;
        }
        if self.is_compound() {
            if beat_in_bar % 3 == 0 {
                BeatStrength::StrongBeat
            } else {
                BeatStrength::WeakBeat
            }
        } else if self.numerator == 4 && beat_in_bar == 2 {
            BeatStrength::StrongBeat
        } else if self.numerator == 6 && beat_in_bar == 3 {
            BeatStrength::StrongBeat
        } else if self.numerator % 2 == 0 && beat_in_bar == self.numerator / 2 {
            BeatStrength::StrongBeat
        } else {
            BeatStrength::WeakBeat
        }
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self::common_time()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct TempoBpm(f64);

impl TempoBpm {
    pub fn new(bpm: f64) -> Result<Self, BeatGridError> {
        if !bpm.is_finite() || !(MIN_BPM_LIMIT..=MAX_BPM_LIMIT).contains(&bpm) {
            return Err(BeatGridError::InvalidBpm(bpm));
        }
        Ok(Self(bpm))
    }

    pub fn clamped(bpm: f64) -> Result<Self, BeatGridError> {
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(BeatGridError::InvalidBpm(bpm));
        }
        Ok(Self(bpm.clamp(MIN_BPM_LIMIT, MAX_BPM_LIMIT)))
    }

    pub fn as_f64(self) -> f64 {
        self.0
    }

    pub fn seconds_per_beat(self) -> f64 {
        60.0 / self.0
    }

    pub fn ms_per_beat(self) -> f64 {
        60_000.0 / self.0
    }

    pub fn samples_per_beat(self, sample_rate: u32) -> Result<f64, BeatGridError> {
        let sr = validate_sample_rate(sample_rate)?;
        Ok(self.seconds_per_beat() * f64::from(sr))
    }

    pub fn samples_per_tick(self, sample_rate: u32, ppq: u32) -> Result<f64, BeatGridError> {
        let valid_ppq = validate_ppq(ppq)?;
        let spb = self.samples_per_beat(sample_rate)?;
        Ok(spb / f64::from(valid_ppq))
    }

    pub fn from_interval_ms(interval_ms: f64) -> Result<Self, BeatGridError> {
        if !interval_ms.is_finite() || interval_ms <= 0.0 {
            return Err(BeatGridError::InvalidTapSequence(
                "拍间距毫秒数必须大于 0".to_string(),
            ));
        }
        Self::new(60_000.0 / interval_ms)
    }

    pub fn from_interval_samples(
        interval_samples: f64,
        sample_rate: u32,
    ) -> Result<Self, BeatGridError> {
        let sr = validate_sample_rate(sample_rate)?;
        if !interval_samples.is_finite() || interval_samples <= 0.0 {
            return Err(BeatGridError::InvalidBeatPosition(
                "拍间距采样数必须大于 0".to_string(),
            ));
        }
        let bpm = (60.0 * f64::from(sr)) / interval_samples;
        Self::new(bpm)
    }

    pub fn fold_to_octave_center(self, center_bpm: f64) -> Result<(Self, bool), BeatGridError> {
        if !center_bpm.is_finite() || !(MIN_BPM_LIMIT..=MAX_BPM_LIMIT).contains(&center_bpm) {
            return Err(BeatGridError::InvalidBpm(center_bpm));
        }
        let mut val = self.0;
        let mut folded = false;
        let ratio_low = center_bpm * 0.707_106_78;
        let ratio_high = center_bpm * 1.414_213_56;
        while val < ratio_low && val * 2.0 <= MAX_BPM_LIMIT {
            val *= 2.0;
            folded = true;
        }
        while val > ratio_high && val * 0.5 >= MIN_BPM_LIMIT {
            val *= 0.5;
            folded = true;
        }
        Ok((Self::new(val)?, folded))
    }
}

impl Default for TempoBpm {
    fn default() -> Self {
        Self(DEFAULT_BPM)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatSubdivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    TripletEighth,
    Sixteenth,
    TripletSixteenth,
    ThirtySecond,
}

impl BeatSubdivision {
    pub fn steps_per_quarter(self) -> f64 {
        match self {
            Self::Whole => 0.25,
            Self::Half => 0.5,
            Self::Quarter => 1.0,
            Self::Eighth => 2.0,
            Self::TripletEighth => 3.0,
            Self::Sixteenth => 4.0,
            Self::TripletSixteenth => 6.0,
            Self::ThirtySecond => 8.0,
        }
    }

    pub fn is_triplet(self) -> bool {
        matches!(self, Self::TripletEighth | Self::TripletSixteenth)
    }

    pub fn ticks(self, ppq: u32) -> Result<i64, BeatGridError> {
        let valid_ppq = validate_ppq(ppq)?;
        let ticks = (f64::from(valid_ppq) / self.steps_per_quarter()).round() as i64;
        if ticks <= 0 {
            return Err(BeatGridError::InvalidSubdivision(
                "当前 PPQ 无法表示该细分网格".to_string(),
            ));
        }
        Ok(ticks)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::TripletEighth => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::TripletSixteenth => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingSpec {
    pub ratio: f64,
    pub grid: BeatSubdivision,
}

impl SwingSpec {
    pub fn new(ratio: f64, grid: BeatSubdivision) -> Result<Self, BeatGridError> {
        if !ratio.is_finite() || !(0.5..=0.75).contains(&ratio) {
            return Err(BeatGridError::InvalidSwingRatio(ratio));
        }
        if !matches!(grid, BeatSubdivision::Eighth | BeatSubdivision::Sixteenth) {
            return Err(BeatGridError::InvalidSubdivision(
                "摇摆仅支持八分音符或十六分音符网格".to_string(),
            ));
        }
        Ok(Self { ratio, grid })
    }

    pub fn straight(grid: BeatSubdivision) -> Self {
        Self { ratio: 0.5, grid }
    }

    pub fn apply_to_tick(self, tick: i64, ppq: u32) -> Result<i64, BeatGridError> {
        let step = self.grid.ticks(ppq)?;
        let pair = step
            .checked_mul(2)
            .ok_or_else(|| BeatGridError::NumericOverflow("摇摆双步计算溢出".to_string()))?;
        let offset = (self.ratio - 0.5) * pair as f64;
        let phase = tick.rem_euclid(pair);
        let dist_to_odd = (phase - step).abs();
        if dist_to_odd <= (step / 4).max(1) {
            Ok((tick as f64 + offset).round() as i64)
        } else {
            Ok(tick)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DetectiveConfig {
    pub sample_rate: u32,
    pub sensitivity: f64,
    pub min_spacing_ms: f64,
    pub high_pass_alpha: f64,
    pub rms_window_frames: usize,
    pub noise_floor_db: f64,
    pub peak_lookahead_frames: usize,
    pub trigger_threshold_db: f64,
    pub hysteresis_db: f64,
    pub decay_release_ms: f64,
    pub sub_beat_merge_ms: f64,
}

impl Default for DetectiveConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            sensitivity: 0.65,
            min_spacing_ms: 60.0,
            high_pass_alpha: 0.92,
            rms_window_frames: 64,
            noise_floor_db: -54.0,
            peak_lookahead_frames: 32,
            trigger_threshold_db: -24.0,
            hysteresis_db: 4.5,
            decay_release_ms: 35.0,
            sub_beat_merge_ms: 28.0,
        }
    }
}

impl DetectiveConfig {
    pub fn validate(&self) -> Result<(), BeatGridError> {
        validate_sample_rate(self.sample_rate)?;
        if !self.sensitivity.is_finite() || !(0.0..=1.0).contains(&self.sensitivity) {
            return Err(BeatGridError::InvalidSensitivity(self.sensitivity));
        }
        if !self.min_spacing_ms.is_finite()
            || self.min_spacing_ms <= 0.0
            || self.min_spacing_ms > 2_000.0
        {
            return Err(BeatGridError::InvalidWindowConfig(
                "最小瞬态间隔必须在 (0, 2000] 毫秒内".to_string(),
            ));
        }
        if !self.high_pass_alpha.is_finite() || !(0.0..1.0).contains(&self.high_pass_alpha) {
            return Err(BeatGridError::InvalidSmoothingAlpha(self.high_pass_alpha));
        }
        if self.rms_window_frames == 0 || self.rms_window_frames > 8_192 {
            return Err(BeatGridError::InvalidWindowConfig(
                "RMS 窗口帧数必须在 1..=8192 内".to_string(),
            ));
        }
        if self.peak_lookahead_frames > 4_096 {
            return Err(BeatGridError::InvalidWindowConfig(
                "前瞻峰值帧数不能超过 4096".to_string(),
            ));
        }
        if !self.noise_floor_db.is_finite() || !self.trigger_threshold_db.is_finite() {
            return Err(BeatGridError::InvalidWindowConfig(
                "分贝阈值必须为有限值".to_string(),
            ));
        }
        if !self.hysteresis_db.is_finite() || self.hysteresis_db < 0.0 || self.hysteresis_db > 30.0
        {
            return Err(BeatGridError::InvalidWindowConfig(
                "迟滞回差必须在 0..=30 dB 内".to_string(),
            ));
        }
        if !self.decay_release_ms.is_finite() || self.decay_release_ms <= 0.0 {
            return Err(BeatGridError::InvalidWindowConfig(
                "衰减释放时间必须大于 0 毫秒".to_string(),
            ));
        }
        if !self.sub_beat_merge_ms.is_finite()
            || self.sub_beat_merge_ms < 0.0
            || self.sub_beat_merge_ms >= self.min_spacing_ms
        {
            return Err(BeatGridError::InvalidWindowConfig(
                "次拍合并窗口必须小于最小瞬态间隔".to_string(),
            ));
        }
        Ok(())
    }

    pub fn effective_threshold_db(&self) -> f64 {
        let dynamic_span = (self.trigger_threshold_db - self.noise_floor_db).max(6.0);
        let shift = (self.sensitivity - 0.5) * dynamic_span * 0.7;
        (self.trigger_threshold_db - shift).clamp(self.noise_floor_db + 2.0, -0.5)
    }

    pub fn min_spacing_samples(&self) -> u64 {
        ((self.min_spacing_ms * 0.001 * f64::from(self.sample_rate)).round() as u64).max(1)
    }

    pub fn merge_spacing_samples(&self) -> u64 {
        (self.sub_beat_merge_ms * 0.001 * f64::from(self.sample_rate)).round() as u64
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DetectedTransient {
    pub id: u64,
    pub sample_pos: u64,
    pub peak_amplitude: f64,
    pub energy_db: f64,
    pub slope: f64,
    pub confidence: BeatConfidence,
    pub strength: BeatStrength,
    pub accepted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransientFilterMode {
    All,
    AboveDb(f64),
    StrongOnly,
    MinConfidence(f64),
    AcceptedOnly,
}

#[derive(Clone, Debug)]
pub struct BeatDetectiveAnalyzer {
    config: DetectiveConfig,
}

impl BeatDetectiveAnalyzer {
    pub fn new(config: DetectiveConfig) -> Result<Self, BeatGridError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &DetectiveConfig {
        &self.config
    }

    pub fn analyze_samples(
        &self,
        samples: &[f32],
    ) -> Result<Vec<DetectedTransient>, BeatGridError> {
        if samples.is_empty() {
            return Err(BeatGridError::EmptySignal);
        }
        let filtered = self.high_pass_preemphasis(samples);
        let envelope = self.compute_rms_envelope(&filtered);
        let flux = self.compute_energy_flux(&envelope);

        let threshold_db = self.config.effective_threshold_db();
        let threshold_lin = db_to_linear(threshold_db);
        let rearm_lin = db_to_linear(threshold_db - self.config.hysteresis_db);
        let min_spacing = self.config.min_spacing_samples() as usize;
        let lookahead = self.config.peak_lookahead_frames;
        let mut armed = true;
        let mut last_trigger_idx: Option<usize> = None;
        let mut raw_hits: Vec<DetectedTransient> = Vec::new();
        let mut next_id: u64 = 1;

        for idx in 1..envelope.len() {
            let env = envelope[idx];
            if !armed && env <= rearm_lin {
                armed = true;
            }
            if !armed || env < threshold_lin {
                continue;
            }
            if let Some(prev) = last_trigger_idx
                && idx.saturating_sub(prev) < min_spacing
            {
                continue;
            }
            if flux[idx] <= 0.0 {
                continue;
            }

            let window_end = (idx + lookahead + 1).min(envelope.len());
            let mut peak_idx = idx;
            let mut peak_val = env;
            for (k, v) in envelope.iter().enumerate().take(window_end).skip(idx) {
                if *v > peak_val {
                    peak_val = *v;
                    peak_idx = k;
                }
            }

            let energy_db = linear_to_db(peak_val);
            let slope = flux[idx].max(0.0);
            let raw_conf = ((energy_db - threshold_db) / 18.0 + slope * 1.5).clamp(0.1, 1.0);
            raw_hits.push(DetectedTransient {
                id: next_id,
                sample_pos: peak_idx as u64,
                peak_amplitude: peak_val,
                energy_db,
                slope,
                confidence: BeatConfidence::clamped(raw_conf),
                strength: BeatStrength::WeakBeat,
                accepted: true,
            });
            next_id += 1;
            last_trigger_idx = Some(peak_idx);
            armed = false;
        }

        let merged = self.merge_close_hits(raw_hits);
        Ok(self.classify_relative_strengths(merged))
    }

    fn high_pass_preemphasis(&self, samples: &[f32]) -> Vec<f64> {
        let alpha = self.config.high_pass_alpha;
        let mut out = Vec::with_capacity(samples.len());
        let mut prev_x = 0.0_f64;
        let mut prev_y = 0.0_f64;
        for sample in samples {
            let x = if sample.is_finite() {
                f64::from(*sample)
            } else {
                0.0
            };
            let y = alpha * (prev_y + x - prev_x);
            prev_x = x;
            prev_y = y;
            out.push(y);
        }
        out
    }

    fn compute_rms_envelope(&self, signal: &[f64]) -> Vec<f64> {
        let win = self.config.rms_window_frames.max(1);
        let mut out = Vec::with_capacity(signal.len());
        let mut sum_sq = 0.0_f64;
        for i in 0..signal.len() {
            let s = signal[i];
            sum_sq += s * s;
            if i >= win {
                let old = signal[i - win];
                sum_sq = (sum_sq - old * old).max(0.0);
            }
            let denom = (i + 1).min(win) as f64;
            out.push((sum_sq / denom).sqrt());
        }
        out
    }

    fn compute_energy_flux(&self, envelope: &[f64]) -> Vec<f64> {
        let mut flux = Vec::with_capacity(envelope.len());
        flux.push(0.0);
        for i in 1..envelope.len() {
            let diff = envelope[i] - envelope[i - 1];
            flux.push(if diff > 0.0 { diff } else { 0.0 });
        }
        flux
    }

    fn merge_close_hits(&self, hits: Vec<DetectedTransient>) -> Vec<DetectedTransient> {
        let merge_gap = self.config.merge_spacing_samples();
        if merge_gap == 0 || hits.len() <= 1 {
            return hits;
        }
        let mut merged: Vec<DetectedTransient> = Vec::with_capacity(hits.len());
        for hit in hits {
            if let Some(last) = merged.last_mut()
                && hit.sample_pos.saturating_sub(last.sample_pos) <= merge_gap
            {
                if hit.peak_amplitude > last.peak_amplitude {
                    *last = hit;
                }
                continue;
            }
            merged.push(hit);
        }
        for (idx, item) in merged.iter_mut().enumerate() {
            item.id = (idx + 1) as u64;
        }
        merged
    }

    fn classify_relative_strengths(
        &self,
        mut hits: Vec<DetectedTransient>,
    ) -> Vec<DetectedTransient> {
        if hits.is_empty() {
            return hits;
        }
        let max_amp = hits
            .iter()
            .map(|h| h.peak_amplitude)
            .fold(0.0_f64, f64::max)
            .max(EPS);
        for hit in &mut hits {
            let ratio = hit.peak_amplitude / max_amp;
            hit.strength = if ratio >= 0.85 {
                BeatStrength::Downbeat
            } else if ratio >= 0.65 {
                BeatStrength::StrongBeat
            } else if ratio >= 0.40 {
                BeatStrength::WeakBeat
            } else if ratio >= 0.22 {
                BeatStrength::Subdivision
            } else {
                BeatStrength::Ghost
            };
        }
        hits
    }

    pub fn filter_transients(
        items: &[DetectedTransient],
        mode: TransientFilterMode,
    ) -> Vec<DetectedTransient> {
        items
            .iter()
            .filter(|t| match mode {
                TransientFilterMode::All => true,
                TransientFilterMode::AboveDb(db) => t.energy_db >= db,
                TransientFilterMode::StrongOnly => t.strength.is_accent(),
                TransientFilterMode::MinConfidence(c) => t.confidence.meets(c),
                TransientFilterMode::AcceptedOnly => t.accepted,
            })
            .cloned()
            .collect()
    }

    pub fn prune_ghosts(items: &mut [DetectedTransient], min_confidence: f64) -> usize {
        let mut pruned = 0usize;
        for item in items.iter_mut() {
            if item.strength == BeatStrength::Ghost || !item.confidence.meets(min_confidence) {
                if item.accepted {
                    item.accepted = false;
                    pruned += 1;
                }
            }
        }
        pruned
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TapTempoConfig {
    pub min_taps: usize,
    pub max_taps: usize,
    pub reset_timeout_ms: f64,
    pub outlier_mad_factor: f64,
    pub ema_alpha: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub octave_lock_bpm: Option<f64>,
    pub require_monotonic: bool,
}

impl Default for TapTempoConfig {
    fn default() -> Self {
        Self {
            min_taps: 3,
            max_taps: 16,
            reset_timeout_ms: 2_500.0,
            outlier_mad_factor: 2.5,
            ema_alpha: 0.35,
            min_bpm: MIN_BPM_LIMIT,
            max_bpm: MAX_BPM_LIMIT,
            octave_lock_bpm: None,
            require_monotonic: true,
        }
    }
}

impl TapTempoConfig {
    pub fn validate(&self) -> Result<(), BeatGridError> {
        if self.min_taps < 2 || self.max_taps < self.min_taps || self.max_taps > 128 {
            return Err(BeatGridError::InvalidTapSequence(
                "打拍窗口数量配置不合法".to_string(),
            ));
        }
        if !self.reset_timeout_ms.is_finite() || self.reset_timeout_ms <= 0.0 {
            return Err(BeatGridError::InvalidTapSequence(
                "打拍超时时间必须大于 0 毫秒".to_string(),
            ));
        }
        if !self.outlier_mad_factor.is_finite() || self.outlier_mad_factor < 1.0 {
            return Err(BeatGridError::InvalidTapSequence(
                "离群值 MAD 系数必须大于等于 1.0".to_string(),
            ));
        }
        if !self.ema_alpha.is_finite() || self.ema_alpha <= 0.0 || self.ema_alpha > 1.0 {
            return Err(BeatGridError::InvalidSmoothingAlpha(self.ema_alpha));
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < MIN_BPM_LIMIT
            || self.max_bpm > MAX_BPM_LIMIT
            || self.min_bpm >= self.max_bpm
        {
            return Err(BeatGridError::InvalidBpm(self.min_bpm));
        }
        if let Some(lock_bpm) = self.octave_lock_bpm
            && (!lock_bpm.is_finite() || !(self.min_bpm..=self.max_bpm).contains(&lock_bpm))
        {
            return Err(BeatGridError::InvalidBpm(lock_bpm));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapEvent {
    pub index: u64,
    pub timestamp_ms: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TapEstimate {
    pub bpm: TempoBpm,
    pub raw_bpm: f64,
    pub median_interval_ms: f64,
    pub mad_ms: f64,
    pub iqr_ms: f64,
    pub jitter_ms: f64,
    pub stability_score: f64,
    pub tap_count: usize,
    pub outlier_count: usize,
    pub used_intervals: usize,
    pub confidence: BeatConfidence,
    pub octave_folded: bool,
}

#[derive(Clone, Debug)]
pub struct TapTempoEstimator {
    config: TapTempoConfig,
    events: Vec<TapEvent>,
    next_index: u64,
    smoothed_bpm: Option<f64>,
}

impl TapTempoEstimator {
    pub fn new(config: TapTempoConfig) -> Result<Self, BeatGridError> {
        config.validate()?;
        Ok(Self {
            config,
            events: Vec::new(),
            next_index: 1,
            smoothed_bpm: None,
        })
    }

    pub fn config(&self) -> &TapTempoConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.events.clear();
        self.smoothed_bpm = None;
    }

    pub fn history(&self) -> &[TapEvent] {
        &self.events
    }

    pub fn smoothed_bpm(&self) -> Option<TempoBpm> {
        self.smoothed_bpm.and_then(|v| TempoBpm::new(v).ok())
    }

    pub fn record_tap(&mut self, timestamp_ms: f64) -> Result<Option<TapEstimate>, BeatGridError> {
        if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
            return Err(BeatGridError::InvalidTapSequence(
                "打拍时间戳必须为非负有限值".to_string(),
            ));
        }
        if let Some(last) = self.events.last() {
            let dt = timestamp_ms - last.timestamp_ms;
            if dt <= 0.0 {
                if self.config.require_monotonic {
                    return Err(BeatGridError::InvalidTapSequence(
                        "打拍时间戳必须严格递增".to_string(),
                    ));
                }
                return Ok(None);
            }
            if dt > self.config.reset_timeout_ms {
                self.reset();
            }
        }
        self.events.push(TapEvent {
            index: self.next_index,
            timestamp_ms,
        });
        self.next_index += 1;
        while self.events.len() > self.config.max_taps {
            self.events.remove(0);
        }
        if self.events.len() < self.config.min_taps {
            return Ok(None);
        }
        let est = self.estimate()?;
        let alpha = self.config.ema_alpha;
        let next_smoothed = match self.smoothed_bpm {
            Some(prev) => prev * (1.0 - alpha) + est.bpm.as_f64() * alpha,
            None => est.bpm.as_f64(),
        };
        self.smoothed_bpm = Some(next_smoothed);
        Ok(Some(est))
    }

    pub fn record_tap_sample(
        &mut self,
        sample_pos: u64,
        sample_rate: u32,
    ) -> Result<Option<TapEstimate>, BeatGridError> {
        let ms = SamplePos(sample_pos).to_ms(sample_rate)?;
        self.record_tap(ms)
    }

    pub fn estimate(&self) -> Result<TapEstimate, BeatGridError> {
        if self.events.len() < self.config.min_taps {
            return Err(BeatGridError::InsufficientTaps {
                required: self.config.min_taps,
                actual: self.events.len(),
            });
        }
        let timestamps: Vec<f64> = self.events.iter().map(|e| e.timestamp_ms).collect();
        Self::estimate_from_timestamps(&timestamps, &self.config)
    }

    pub fn estimate_from_timestamps(
        timestamps_ms: &[f64],
        config: &TapTempoConfig,
    ) -> Result<TapEstimate, BeatGridError> {
        config.validate()?;
        if timestamps_ms.len() < config.min_taps {
            return Err(BeatGridError::InsufficientTaps {
                required: config.min_taps,
                actual: timestamps_ms.len(),
            });
        }
        let mut intervals = Vec::with_capacity(timestamps_ms.len() - 1);
        for pair in timestamps_ms.windows(2) {
            let dt = pair[1] - pair[0];
            if !dt.is_finite() || dt <= 0.0 {
                return Err(BeatGridError::InvalidTapSequence(
                    "打拍序列间隔必须严格大于 0".to_string(),
                ));
            }
            intervals.push(dt);
        }

        let mut sorted = intervals.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let median_ms = median_sorted(&sorted);
        let q1 = percentile_sorted(&sorted, 0.25);
        let q3 = percentile_sorted(&sorted, 0.75);
        let iqr_ms = (q3 - q1).max(0.0);
        let mad_ms = compute_mad(&sorted, median_ms);

        let cutoff = if mad_ms > EPS {
            mad_ms * config.outlier_mad_factor
        } else {
            median_ms * 0.25
        };

        let mut inliers = Vec::with_capacity(intervals.len());
        let mut outliers = 0usize;
        for dt in &intervals {
            if (*dt - median_ms).abs() <= cutoff {
                inliers.push(*dt);
            } else {
                outliers += 1;
            }
        }
        if inliers.is_empty() {
            inliers.push(median_ms);
            outliers = intervals.len().saturating_sub(1);
        }

        let mean_ms = inliers.iter().sum::<f64>() / inliers.len() as f64;
        let dev_vec: Vec<f64> = inliers.iter().map(|v| *v - mean_ms).collect();
        let jitter_ms = compute_rms(&dev_vec);
        let raw_bpm = 60_000.0 / mean_ms;
        let clamped_bpm = raw_bpm.clamp(config.min_bpm, config.max_bpm);
        let base_bpm = TempoBpm::new(clamped_bpm)?;

        let (final_bpm, octave_folded) = match config.octave_lock_bpm {
            Some(lock) => base_bpm.fold_to_octave_center(lock)?,
            None => (base_bpm, false),
        };

        let rel_jitter = (jitter_ms / mean_ms.max(1.0)).clamp(0.0, 1.0);
        let stability_score = (1.0 - rel_jitter * 3.0).clamp(0.0, 1.0);
        let sample_bonus =
            ((inliers.len() as f64) / (config.min_taps as f64 * 2.0)).clamp(0.25, 1.0);
        let confidence = BeatConfidence::clamped(stability_score * 0.75 + sample_bonus * 0.25);

        Ok(TapEstimate {
            bpm: final_bpm,
            raw_bpm,
            median_interval_ms: median_ms,
            mad_ms,
            iqr_ms,
            jitter_ms,
            stability_score,
            tap_count: timestamps_ms.len(),
            outlier_count: outliers,
            used_intervals: inliers.len(),
            confidence,
            octave_folded,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeatMarker {
    pub id: u64,
    pub sample_pos: u64,
    pub bar_index: u32,
    pub beat_in_bar: u16,
    pub subdivision_index: u16,
    pub strength: BeatStrength,
    pub confidence: BeatConfidence,
    pub locked: bool,
    pub manual: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BarCandidate {
    pub bar_index: u32,
    pub start_sample: u64,
    pub end_sample: u64,
    pub estimated_bpm: TempoBpm,
    pub time_signature: TimeSignature,
    pub confidence: BeatConfidence,
    pub beat_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutoTempoInferenceConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub preferred_center_bpm: f64,
    pub octave_bias_weight: f64,
    pub histogram_bin_bpm: f64,
    pub smooth_radius_bins: usize,
}

impl Default for AutoTempoInferenceConfig {
    fn default() -> Self {
        Self {
            min_bpm: 60.0,
            max_bpm: 180.0,
            preferred_center_bpm: 120.0,
            octave_bias_weight: 0.35,
            histogram_bin_bpm: 1.0,
            smooth_radius_bins: 1,
        }
    }
}

impl AutoTempoInferenceConfig {
    pub fn validate(&self) -> Result<(), BeatGridError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < MIN_BPM_LIMIT
            || self.max_bpm > MAX_BPM_LIMIT
            || self.min_bpm >= self.max_bpm
        {
            return Err(BeatGridError::InvalidBpm(self.min_bpm));
        }
        if !self.preferred_center_bpm.is_finite()
            || !(self.min_bpm..=self.max_bpm).contains(&self.preferred_center_bpm)
        {
            return Err(BeatGridError::InvalidBpm(self.preferred_center_bpm));
        }
        if !self.histogram_bin_bpm.is_finite()
            || self.histogram_bin_bpm <= 0.1
            || self.histogram_bin_bpm > 10.0
        {
            return Err(BeatGridError::InvalidWindowConfig(
                "直方图分箱宽度必须在 (0.1, 10.0] BPM 内".to_string(),
            ));
        }
        if !self.octave_bias_weight.is_finite() || !(0.0..=1.0).contains(&self.octave_bias_weight) {
            return Err(BeatGridError::InvalidWindowConfig(
                "倍频偏置权重必须在 0..=1 内".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoHistogramBin {
    pub bpm: f64,
    pub weight: f64,
    pub hit_count: usize,
}

pub fn infer_tempo_from_transients(
    transients: &[DetectedTransient],
    sample_rate: u32,
    cfg: &AutoTempoInferenceConfig,
) -> Result<(TempoBpm, Vec<TempoHistogramBin>, BeatConfidence), BeatGridError> {
    validate_sample_rate(sample_rate)?;
    cfg.validate()?;
    let active: Vec<&DetectedTransient> = transients.iter().filter(|t| t.accepted).collect();
    if active.len() < 2 {
        return Err(BeatGridError::InsufficientTaps {
            required: 2,
            actual: active.len(),
        });
    }

    let bin_count = (((cfg.max_bpm - cfg.min_bpm) / cfg.histogram_bin_bpm).ceil() as usize).max(1);
    let mut bins: Vec<TempoHistogramBin> = (0..bin_count)
        .map(|i| TempoHistogramBin {
            bpm: cfg.min_bpm + (i as f64 + 0.5) * cfg.histogram_bin_bpm,
            weight: 0.0,
            hit_count: 0,
        })
        .collect();

    let mut total_votes = 0.0_f64;
    for i in 0..active.len() {
        let max_j = (i + 5).min(active.len());
        for j in (i + 1)..max_j {
            let dt_samples = active[j].sample_pos.saturating_sub(active[i].sample_pos);
            if dt_samples == 0 {
                continue;
            }
            let raw_bpm = (60.0 * f64::from(sample_rate)) / dt_samples as f64;
            let pair_decay = 1.0 / ((j - i) as f64);
            let base_weight = active[i].strength.weight()
                * active[j].strength.weight()
                * active[i].confidence.as_f64()
                * active[j].confidence.as_f64()
                * pair_decay;

            for mult in [0.5_f64, 1.0, 2.0] {
                let candidate = raw_bpm * mult;
                if candidate < cfg.min_bpm || candidate >= cfg.max_bpm {
                    continue;
                }
                let octave_penalty = if (mult - 1.0).abs() < EPS { 1.0 } else { 0.35 };
                let log_ratio = (candidate / cfg.preferred_center_bpm).log2();
                let center_bias = (-0.5 * (log_ratio / 0.85).powi(2)).exp()
                    * cfg.octave_bias_weight
                    + (1.0 - cfg.octave_bias_weight);
                let idx = (((candidate - cfg.min_bpm) / cfg.histogram_bin_bpm).floor() as usize)
                    .min(bin_count - 1);
                let vote = base_weight * octave_penalty * center_bias;
                bins[idx].weight += vote;
                bins[idx].hit_count += 1;
                total_votes += vote;
            }
        }
    }

    let radius = cfg.smooth_radius_bins;
    if radius > 0 && bins.len() > 2 {
        let raw_weights: Vec<f64> = bins.iter().map(|b| b.weight).collect();
        for (i, bin) in bins.iter_mut().enumerate() {
            let lo = i.saturating_sub(radius);
            let hi = (i + radius + 1).min(raw_weights.len());
            let mut acc = 0.0_f64;
            let mut norm = 0.0_f64;
            for (k, w) in raw_weights.iter().enumerate().take(hi).skip(lo) {
                let d = i.abs_diff(k) as f64;
                let kernel = 1.0 / (1.0 + d);
                acc += *w * kernel;
                norm += kernel;
            }
            bin.weight = if norm > EPS {
                acc / norm
            } else {
                *w_fallback(&raw_weights, i)
            };
        }
    }

    let mut best_idx = 0usize;
    let mut best_weight = -1.0_f64;
    for (i, bin) in bins.iter().enumerate() {
        if bin.weight > best_weight {
            best_weight = bin.weight;
            best_idx = i;
        }
    }

    if best_weight <= EPS || total_votes <= EPS {
        return Err(BeatGridError::InvalidBeatPosition(
            "无法从瞬态序列中推断有效速度".to_string(),
        ));
    }

    let best_bpm = TempoBpm::new(bins[best_idx].bpm.clamp(cfg.min_bpm, cfg.max_bpm))?;
    let peak_share = (best_weight / (total_votes / bin_count as f64).max(EPS)) / 8.0;
    let conf = BeatConfidence::clamped(peak_share.clamp(0.15, 1.0));
    Ok((best_bpm, bins, conf))
}

fn w_fallback(values: &[f64], idx: usize) -> &f64 {
    &values[idx.min(values.len().saturating_sub(1))]
}

pub fn detect_downbeat_offset(
    transients: &[DetectedTransient],
    beat_period_samples: f64,
    beats_per_bar: u16,
) -> Result<(usize, f64), BeatGridError> {
    if transients.is_empty() {
        return Err(BeatGridError::EmptyBeatMarkers);
    }
    if !beat_period_samples.is_finite() || beat_period_samples <= 0.0 {
        return Err(BeatGridError::InvalidBeatPosition(
            "节拍周期采样数必须大于 0".to_string(),
        ));
    }
    if beats_per_bar == 0 {
        return Err(BeatGridError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4,
        });
    }
    let mut scores = vec![0.0_f64; usize::from(beats_per_bar)];
    let first_sample = transients[0].sample_pos as f64;
    for t in transients.iter().filter(|x| x.accepted) {
        let rel = (t.sample_pos as f64 - first_sample) / beat_period_samples;
        let beat_slot = rel.round() as i64;
        let phase = beat_slot.rem_euclid(i64::from(beats_per_bar)) as usize;
        scores[phase] += t.peak_amplitude * t.strength.weight() * t.confidence.as_f64();
    }
    let mut best_phase = 0usize;
    let mut best_score = -1.0_f64;
    for (phase, score) in scores.iter().enumerate() {
        if *score > best_score {
            best_score = *score;
            best_phase = phase;
        }
    }
    Ok((best_phase, best_score.max(0.0)))
}

pub fn group_beats_into_bars(
    markers: &[BeatMarker],
    sig: TimeSignature,
    sample_rate: u32,
    first_bar_index: u32,
) -> Result<Vec<BarCandidate>, BeatGridError> {
    validate_sample_rate(sample_rate)?;
    if markers.is_empty() {
        return Err(BeatGridError::EmptyBeatMarkers);
    }
    let beats_per_bar = usize::from(sig.beats_per_bar());
    let mut sorted: Vec<&BeatMarker> = markers.iter().collect();
    sorted.sort_by_key(|m| m.sample_pos);

    let mut bars = Vec::new();
    let mut chunk_start = 0usize;
    let mut bar_idx = first_bar_index;
    while chunk_start < sorted.len() {
        let chunk_end = (chunk_start + beats_per_bar).min(sorted.len());
        let slice = &sorted[chunk_start..chunk_end];
        let start_sample = slice[0].sample_pos;
        let end_sample = if chunk_end < sorted.len() {
            sorted[chunk_end].sample_pos
        } else if slice.len() >= 2 {
            let last_dt = slice[slice.len() - 1]
                .sample_pos
                .saturating_sub(slice[slice.len() - 2].sample_pos);
            slice[slice.len() - 1].sample_pos.saturating_add(last_dt)
        } else {
            start_sample.saturating_add(u64::from(sample_rate) / 2)
        };
        let duration_samples = end_sample.saturating_sub(start_sample).max(1);
        let effective_beats = if chunk_end < sorted.len() {
            f64::from(sig.beats_per_bar())
        } else {
            slice.len() as f64
        };
        let bpm_val = ((60.0 * f64::from(sample_rate) * effective_beats) / duration_samples as f64)
            .clamp(MIN_BPM_LIMIT, MAX_BPM_LIMIT);
        let avg_conf =
            slice.iter().map(|m| m.confidence.as_f64()).sum::<f64>() / slice.len() as f64;
        bars.push(BarCandidate {
            bar_index: bar_idx,
            start_sample,
            end_sample,
            estimated_bpm: TempoBpm::new(bpm_val)?,
            time_signature: sig,
            confidence: BeatConfidence::clamped(avg_conf),
            beat_count: slice.len(),
        });
        bar_idx = bar_idx.saturating_add(1);
        chunk_start = chunk_end;
    }
    Ok(bars)
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridAnchor {
    pub id: AnchorId,
    pub sample_pos: u64,
    pub tick_pos: i64,
    pub bar_index: u32,
    pub beat_in_bar: u16,
    pub locked: bool,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoSegment {
    pub start_sample: u64,
    pub end_sample: u64,
    pub start_tick: i64,
    pub end_tick: i64,
    pub bpm: TempoBpm,
    pub time_signature: TimeSignature,
    pub ramp_end_bpm: Option<TempoBpm>,
}

impl TempoSegment {
    pub fn sample_span(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn tick_span(&self) -> i64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn is_ramped(&self) -> bool {
        self.ramp_end_bpm.is_some()
    }

    pub fn effective_bpm_at_ratio(&self, ratio: f64) -> Result<TempoBpm, BeatGridError> {
        let t = ratio.clamp(0.0, 1.0);
        match self.ramp_end_bpm {
            Some(end) => {
                let start = self.bpm.as_f64();
                let val = start + (end.as_f64() - start) * t;
                TempoBpm::clamped(val)
            }
            None => Ok(self.bpm),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemapCurve {
    Linear,
    SmoothStep,
    PreserveEndTempo,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RemapPolicy {
    pub curve: RemapCurve,
    pub ppq: u32,
    pub sample_rate: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub snap_tolerance_ms: f64,
    pub auto_insert_bar_start: bool,
}

impl Default for RemapPolicy {
    fn default() -> Self {
        Self {
            curve: RemapCurve::Linear,
            ppq: DEFAULT_PPQ,
            sample_rate: DEFAULT_SAMPLE_RATE,
            min_bpm: MIN_BPM_LIMIT,
            max_bpm: MAX_BPM_LIMIT,
            snap_tolerance_ms: 15.0,
            auto_insert_bar_start: true,
        }
    }
}

impl RemapPolicy {
    pub fn validate(&self) -> Result<(), BeatGridError> {
        validate_sample_rate(self.sample_rate)?;
        validate_ppq(self.ppq)?;
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < MIN_BPM_LIMIT
            || self.max_bpm > MAX_BPM_LIMIT
            || self.min_bpm >= self.max_bpm
        {
            return Err(BeatGridError::InvalidRemapPolicy(
                "速度上下界配置无效".to_string(),
            ));
        }
        if !self.snap_tolerance_ms.is_finite()
            || self.snap_tolerance_ms < 0.0
            || self.snap_tolerance_ms > 500.0
        {
            return Err(BeatGridError::InvalidRemapPolicy(
                "吸附容差必须在 0..=500 毫秒内".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridRemapReport {
    pub anchor_count: usize,
    pub segment_count: usize,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub weighted_avg_bpm: f64,
    pub max_drift_ms: f64,
    pub tempo_variance: f64,
}

#[derive(Clone, Debug)]
pub struct BarGridMap {
    policy: RemapPolicy,
    base_bpm: TempoBpm,
    base_signature: TimeSignature,
    signature_changes: BTreeMap<u32, TimeSignature>,
    anchors: BTreeMap<AnchorId, GridAnchor>,
    segments: Vec<TempoSegment>,
}

impl BarGridMap {
    pub fn new(
        policy: RemapPolicy,
        base_bpm: TempoBpm,
        base_signature: TimeSignature,
    ) -> Result<Self, BeatGridError> {
        policy.validate()?;
        let mut signature_changes = BTreeMap::new();
        signature_changes.insert(1, base_signature);
        let mut map = Self {
            policy,
            base_bpm,
            base_signature,
            signature_changes,
            anchors: BTreeMap::new(),
            segments: Vec::new(),
        };
        map.rebuild_segments()?;
        Ok(map)
    }

    pub fn policy(&self) -> &RemapPolicy {
        &self.policy
    }

    pub fn base_bpm(&self) -> TempoBpm {
        self.base_bpm
    }

    pub fn base_signature(&self) -> TimeSignature {
        self.base_signature
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn anchor_count(&self) -> usize {
        self.anchors.len()
    }

    pub fn anchors_sorted(&self) -> Vec<GridAnchor> {
        let mut list: Vec<GridAnchor> = self.anchors.values().cloned().collect();
        list.sort_by_key(|a| (a.sample_pos, a.tick_pos, a.id));
        list
    }

    pub fn signature_at_bar(&self, bar_index: u32) -> TimeSignature {
        let target = bar_index.max(1);
        self.signature_changes
            .range(..=target)
            .next_back()
            .map(|(_, sig)| *sig)
            .unwrap_or(self.base_signature)
    }

    pub fn set_time_signature_at_bar(
        &mut self,
        bar_index: u32,
        sig: TimeSignature,
    ) -> Result<(), BeatGridError> {
        if bar_index == 0 {
            return Err(BeatGridError::InvalidBeatPosition(
                "小节号必须从 1 开始".to_string(),
            ));
        }
        self.signature_changes.insert(bar_index, sig);
        self.rebuild_segments()?;
        Ok(())
    }

    pub fn add_anchor(&mut self, anchor: GridAnchor) -> Result<(), BeatGridError> {
        if anchor.id.0 == 0 {
            return Err(BeatGridError::InvalidAnchorId(0));
        }
        if self.anchors.contains_key(&anchor.id) {
            return Err(BeatGridError::DuplicateAnchorId(anchor.id.0));
        }
        if anchor.tick_pos < 0 {
            return Err(BeatGridError::InvalidBeatPosition(
                "锚点 Tick 位置不能为负数".to_string(),
            ));
        }
        for existing in self.anchors.values() {
            if existing.sample_pos == anchor.sample_pos || existing.tick_pos == anchor.tick_pos {
                return Err(BeatGridError::NonMonotonicAnchors(
                    "存在相同的采样位置或 Tick 位置".to_string(),
                ));
            }
            if (existing.sample_pos < anchor.sample_pos && existing.tick_pos > anchor.tick_pos)
                || (existing.sample_pos > anchor.sample_pos && existing.tick_pos < anchor.tick_pos)
            {
                return Err(BeatGridError::NonMonotonicAnchors(
                    "新锚点破坏了采样与 Tick 的单调对应关系".to_string(),
                ));
            }
        }
        self.anchors.insert(anchor.id, anchor);
        self.rebuild_segments()?;
        Ok(())
    }

    pub fn remove_anchor(&mut self, id: AnchorId) -> Result<GridAnchor, BeatGridError> {
        let Some(existing) = self.anchors.get(&id) else {
            return Err(BeatGridError::AnchorNotFound(id.0));
        };
        if existing.locked {
            return Err(BeatGridError::AnchorLocked(id.0));
        }
        let removed = self
            .anchors
            .remove(&id)
            .ok_or(BeatGridError::AnchorNotFound(id.0))?;
        self.rebuild_segments()?;
        Ok(removed)
    }

    pub fn move_anchor_sample(
        &mut self,
        id: AnchorId,
        new_sample_pos: u64,
    ) -> Result<(), BeatGridError> {
        let Some(target) = self.anchors.get(&id).cloned() else {
            return Err(BeatGridError::AnchorNotFound(id.0));
        };
        if target.locked {
            return Err(BeatGridError::AnchorLocked(id.0));
        }
        for existing in self.anchors.values() {
            if existing.id == id {
                continue;
            }
            if existing.sample_pos == new_sample_pos {
                return Err(BeatGridError::NonMonotonicAnchors(
                    "目标采样位置与既有锚点重叠".to_string(),
                ));
            }
            if (existing.tick_pos < target.tick_pos && existing.sample_pos > new_sample_pos)
                || (existing.tick_pos > target.tick_pos && existing.sample_pos < new_sample_pos)
            {
                return Err(BeatGridError::NonMonotonicAnchors(
                    "移动后锚点不再保持单调递增".to_string(),
                ));
            }
        }
        if let Some(entry) = self.anchors.get_mut(&id) {
            entry.sample_pos = new_sample_pos;
        }
        self.rebuild_segments()?;
        Ok(())
    }

    pub fn lock_anchor(&mut self, id: AnchorId, locked: bool) -> Result<(), BeatGridError> {
        let Some(entry) = self.anchors.get_mut(&id) else {
            return Err(BeatGridError::AnchorNotFound(id.0));
        };
        entry.locked = locked;
        Ok(())
    }

    pub fn rebuild_segments(&mut self) -> Result<usize, BeatGridError> {
        self.segments.clear();
        let sorted = self.anchors_sorted();
        let sr = f64::from(self.policy.sample_rate);
        let ppq = f64::from(self.policy.ppq);

        if sorted.is_empty() {
            self.segments.push(TempoSegment {
                start_sample: 0,
                end_sample: u64::MAX / 2,
                start_tick: 0,
                end_tick: i64::MAX / 4,
                bpm: self.base_bpm,
                time_signature: self.base_signature,
                ramp_end_bpm: None,
            });
            return Ok(self.segments.len());
        }

        if sorted[0].sample_pos > 0 && sorted[0].tick_pos > 0 {
            let ds = sorted[0].sample_pos as f64;
            let dt = sorted[0].tick_pos as f64;
            let bpm_val =
                ((60.0 * sr * dt) / (ds * ppq)).clamp(self.policy.min_bpm, self.policy.max_bpm);
            self.segments.push(TempoSegment {
                start_sample: 0,
                end_sample: sorted[0].sample_pos,
                start_tick: 0,
                end_tick: sorted[0].tick_pos,
                bpm: TempoBpm::new(bpm_val)?,
                time_signature: self.base_signature,
                ramp_end_bpm: None,
            });
        }

        for pair in sorted.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            let ds = b.sample_pos.saturating_sub(a.sample_pos);
            let dt = b.tick_pos.saturating_sub(a.tick_pos);
            if ds == 0 || dt <= 0 {
                return Err(BeatGridError::NonMonotonicAnchors(
                    "相邻锚点间距必须为正".to_string(),
                ));
            }
            let bpm_val = ((60.0 * sr * dt as f64) / (ds as f64 * ppq))
                .clamp(self.policy.min_bpm, self.policy.max_bpm);
            let ramp_end = match self.policy.curve {
                RemapCurve::Linear => None,
                RemapCurve::SmoothStep | RemapCurve::PreserveEndTempo => {
                    let next_bpm = (bpm_val * 1.0).clamp(self.policy.min_bpm, self.policy.max_bpm);
                    Some(TempoBpm::new(next_bpm)?)
                }
            };
            self.segments.push(TempoSegment {
                start_sample: a.sample_pos,
                end_sample: b.sample_pos,
                start_tick: a.tick_pos,
                end_tick: b.tick_pos,
                bpm: TempoBpm::new(bpm_val)?,
                time_signature: self.signature_at_bar(a.bar_index),
                ramp_end_bpm: ramp_end,
            });
        }

        let last = &sorted[sorted.len() - 1];
        let tail_bpm = self.segments.last().map(|s| s.bpm).unwrap_or(self.base_bpm);
        self.segments.push(TempoSegment {
            start_sample: last.sample_pos,
            end_sample: u64::MAX / 2,
            start_tick: last.tick_pos,
            end_tick: i64::MAX / 4,
            bpm: tail_bpm,
            time_signature: self.signature_at_bar(last.bar_index),
            ramp_end_bpm: None,
        });

        Ok(self.segments.len())
    }

    pub fn sample_to_tick(&self, sample_pos: u64) -> Result<i64, BeatGridError> {
        let ppq = f64::from(self.policy.ppq);
        let sr = f64::from(self.policy.sample_rate);
        for seg in &self.segments {
            if sample_pos >= seg.start_sample && sample_pos <= seg.end_sample {
                if seg.end_sample < u64::MAX / 4 && seg.sample_span() > 0 {
                    let ratio = (sample_pos - seg.start_sample) as f64 / seg.sample_span() as f64;
                    let shaped = match self.policy.curve {
                        RemapCurve::SmoothStep => ratio * ratio * (3.0 - 2.0 * ratio),
                        _ => ratio,
                    };
                    let tick = seg.start_tick as f64 + shaped * seg.tick_span() as f64;
                    return Ok(tick.round() as i64);
                }
                let ds = (sample_pos - seg.start_sample) as f64;
                let dt = (ds * seg.bpm.as_f64() * ppq) / (60.0 * sr);
                return Ok(seg.start_tick + dt.round() as i64);
            }
        }
        Err(BeatGridError::AnchorOutOfBounds {
            sample_pos,
            limit: u64::MAX / 2,
        })
    }

    pub fn tick_to_sample(&self, tick_pos: i64) -> Result<u64, BeatGridError> {
        if tick_pos < 0 {
            return Err(BeatGridError::InvalidBeatPosition(
                "Tick 位置不能为负数".to_string(),
            ));
        }
        let ppq = f64::from(self.policy.ppq);
        let sr = f64::from(self.policy.sample_rate);
        for seg in &self.segments {
            if tick_pos >= seg.start_tick && tick_pos <= seg.end_tick {
                if seg.end_tick < i64::MAX / 8 && seg.tick_span() > 0 {
                    let ratio = (tick_pos - seg.start_tick) as f64 / seg.tick_span() as f64;
                    let sample = seg.start_sample as f64 + ratio * seg.sample_span() as f64;
                    return Ok(sample.round().max(0.0) as u64);
                }
                let dt = (tick_pos - seg.start_tick) as f64;
                let ds = (dt * 60.0 * sr) / (seg.bpm.as_f64() * ppq);
                return Ok((seg.start_sample as f64 + ds).round().max(0.0) as u64);
            }
        }
        Err(BeatGridError::InvalidBeatPosition(
            "Tick 超出网格映射范围".to_string(),
        ))
    }

    pub fn local_bpm_at_sample(&self, sample_pos: u64) -> Result<TempoBpm, BeatGridError> {
        for seg in &self.segments {
            if sample_pos >= seg.start_sample && sample_pos <= seg.end_sample {
                if seg.sample_span() > 0 && seg.end_sample < u64::MAX / 4 {
                    let ratio = (sample_pos - seg.start_sample) as f64 / seg.sample_span() as f64;
                    return seg.effective_bpm_at_ratio(ratio);
                }
                return Ok(seg.bpm);
            }
        }
        Ok(self.base_bpm)
    }

    pub fn local_bpm_at_tick(&self, tick_pos: i64) -> Result<TempoBpm, BeatGridError> {
        for seg in &self.segments {
            if tick_pos >= seg.start_tick && tick_pos <= seg.end_tick {
                if seg.tick_span() > 0 && seg.end_tick < i64::MAX / 8 {
                    let ratio = (tick_pos - seg.start_tick) as f64 / seg.tick_span() as f64;
                    return seg.effective_bpm_at_ratio(ratio);
                }
                return Ok(seg.bpm);
            }
        }
        Ok(self.base_bpm)
    }

    pub fn tick_to_bar_beat(&self, tick_pos: i64) -> Result<(u32, u16, i64), BeatGridError> {
        if tick_pos < 0 {
            return Err(BeatGridError::InvalidBeatPosition(
                "Tick 不能为负数".to_string(),
            ));
        }
        let mut remaining = tick_pos;
        let mut bar_idx: u32 = 1;
        loop {
            let sig = self.signature_at_bar(bar_idx);
            let bar_ticks = sig.ticks_per_bar(self.policy.ppq)?;
            if remaining < bar_ticks {
                let beat_ticks = sig.ticks_per_beat(self.policy.ppq)?;
                let beat = (remaining / beat_ticks) as u16 + 1;
                let sub = remaining % beat_ticks;
                return Ok((bar_idx, beat, sub));
            }
            remaining -= bar_ticks;
            bar_idx = bar_idx.saturating_add(1);
            if bar_idx > 100_000 {
                return Err(BeatGridError::NumericOverflow(
                    "小节索引计算超出安全上限".to_string(),
                ));
            }
        }
    }

    pub fn bar_beat_to_tick(
        &self,
        bar_index: u32,
        beat_in_bar: u16,
        sub_tick: i64,
    ) -> Result<i64, BeatGridError> {
        if bar_index == 0 || beat_in_bar == 0 {
            return Err(BeatGridError::InvalidBeatPosition(
                "小节号和拍号必须从 1 开始".to_string(),
            ));
        }
        let mut total = 0_i64;
        for b in 1..bar_index {
            let sig = self.signature_at_bar(b);
            total = total
                .checked_add(sig.ticks_per_bar(self.policy.ppq)?)
                .ok_or_else(|| BeatGridError::NumericOverflow("小节累计 Tick 溢出".to_string()))?;
        }
        let cur_sig = self.signature_at_bar(bar_index);
        if beat_in_bar > cur_sig.beats_per_bar() {
            return Err(BeatGridError::InvalidBeatPosition(
                "拍号超出当前小节拍数".to_string(),
            ));
        }
        let beat_ticks = cur_sig.ticks_per_beat(self.policy.ppq)?;
        let beat_offset = i64::from(beat_in_bar - 1) * beat_ticks;
        Ok(total + beat_offset + sub_tick)
    }

    pub fn sample_to_bar_beat(&self, sample_pos: u64) -> Result<(u32, u16, i64), BeatGridError> {
        let tick = self.sample_to_tick(sample_pos)?;
        self.tick_to_bar_beat(tick)
    }

    pub fn bar_beat_to_sample(
        &self,
        bar_index: u32,
        beat_in_bar: u16,
        sub_tick: i64,
    ) -> Result<u64, BeatGridError> {
        let tick = self.bar_beat_to_tick(bar_index, beat_in_bar, sub_tick)?;
        self.tick_to_sample(tick)
    }

    pub fn remap_grid_to_reference(
        &mut self,
        target_bpm: TempoBpm,
    ) -> Result<GridRemapReport, BeatGridError> {
        let sorted = self.anchors_sorted();
        let sr = f64::from(self.policy.sample_rate);
        let ppq = f64::from(self.policy.ppq);
        let mut max_drift_ms = 0.0_f64;

        for anchor in &sorted {
            if anchor.locked {
                continue;
            }
            let expected_sample =
                (anchor.tick_pos as f64 * 60.0 * sr) / (target_bpm.as_f64() * ppq);
            let drift_ms = ((anchor.sample_pos as f64 - expected_sample).abs() / sr) * 1000.0;
            if drift_ms > max_drift_ms {
                max_drift_ms = drift_ms;
            }
            if let Some(entry) = self.anchors.get_mut(&anchor.id) {
                entry.sample_pos = expected_sample.round().max(0.0) as u64;
            }
        }
        self.base_bpm = target_bpm;
        self.rebuild_segments()?;

        let finite_segs: Vec<&TempoSegment> = self
            .segments
            .iter()
            .filter(|s| s.end_sample < u64::MAX / 4)
            .collect();
        let (min_bpm, max_bpm, weighted_avg_bpm, tempo_variance) = if finite_segs.is_empty() {
            let v = target_bpm.as_f64();
            (v, v, v, 0.0)
        } else {
            let mut min_v = f64::MAX;
            let mut max_v = f64::MIN;
            let mut sum_w = 0.0_f64;
            let mut sum_vw = 0.0_f64;
            for seg in &finite_segs {
                let v = seg.bpm.as_f64();
                let w = seg.sample_span() as f64;
                min_v = min_v.min(v);
                max_v = max_v.max(v);
                sum_w += w;
                sum_vw += v * w;
            }
            let avg = if sum_w > EPS {
                sum_vw / sum_w
            } else {
                target_bpm.as_f64()
            };
            let var = if sum_w > EPS {
                finite_segs
                    .iter()
                    .map(|s| {
                        let d = s.bpm.as_f64() - avg;
                        d * d * s.sample_span() as f64
                    })
                    .sum::<f64>()
                    / sum_w
            } else {
                0.0
            };
            (min_v, max_v, avg, var)
        };

        Ok(GridRemapReport {
            anchor_count: self.anchors.len(),
            segment_count: self.segments.len(),
            min_bpm,
            max_bpm,
            weighted_avg_bpm,
            max_drift_ms,
            tempo_variance,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliceRegion {
    pub id: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub anchor_tick: i64,
    pub target_sample: u64,
    pub shift_samples: i64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub stretch_ratio: f64,
    pub strength: BeatStrength,
}

impl SliceRegion {
    pub fn duration_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConformConfig {
    pub strength: f64,
    pub swing: Option<SwingSpec>,
    pub subdivision: BeatSubdivision,
    pub max_shift_ms: f64,
    pub crossfade_ms: f64,
    pub preserve_transients: bool,
    pub exclude_ghosts: bool,
    pub padding_ms: f64,
    pub min_slice_ms: f64,
}

impl Default for ConformConfig {
    fn default() -> Self {
        Self {
            strength: 1.0,
            swing: None,
            subdivision: BeatSubdivision::Sixteenth,
            max_shift_ms: 85.0,
            crossfade_ms: 6.0,
            preserve_transients: true,
            exclude_ghosts: true,
            padding_ms: 4.0,
            min_slice_ms: 12.0,
        }
    }
}

impl ConformConfig {
    pub fn validate(&self) -> Result<(), BeatGridError> {
        if !self.strength.is_finite() || !(0.0..=1.0).contains(&self.strength) {
            return Err(BeatGridError::InvalidConformStrength(self.strength));
        }
        if !self.max_shift_ms.is_finite() || self.max_shift_ms < 0.0 || self.max_shift_ms > 2_000.0
        {
            return Err(BeatGridError::InvalidWindowConfig(
                "最大对齐偏移必须在 0..=2000 毫秒内".to_string(),
            ));
        }
        if !self.crossfade_ms.is_finite() || self.crossfade_ms < 0.0 || self.crossfade_ms > 200.0 {
            return Err(BeatGridError::InvalidWindowConfig(
                "交叉淡化长度必须在 0..=200 毫秒内".to_string(),
            ));
        }
        if !self.padding_ms.is_finite() || self.padding_ms < 0.0 || self.padding_ms > 100.0 {
            return Err(BeatGridError::InvalidWindowConfig(
                "切片前置留白必须在 0..=100 毫秒内".to_string(),
            ));
        }
        if !self.min_slice_ms.is_finite() || self.min_slice_ms <= 0.0 {
            return Err(BeatGridError::InvalidWindowConfig(
                "最小切片时长必须大于 0 毫秒".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConformPlan {
    pub slices: Vec<SliceRegion>,
    pub total_shifted_count: usize,
    pub max_abs_shift_samples: u64,
    pub mean_abs_shift_ms: f64,
    pub rms_jitter_before_ms: f64,
    pub rms_jitter_after_ms: f64,
    pub skipped_count: usize,
    pub overlap_resolved_count: usize,
}

pub struct BeatDetectivePlanner;

impl BeatDetectivePlanner {
    pub fn plan_conform(
        clip_start: u64,
        clip_end: u64,
        transients: &[DetectedTransient],
        grid: &BarGridMap,
        cfg: &ConformConfig,
    ) -> Result<ConformPlan, BeatGridError> {
        if clip_end <= clip_start {
            return Err(BeatGridError::InvalidClipRange {
                start: clip_start,
                end: clip_end,
            });
        }
        cfg.validate()?;

        let sr = f64::from(grid.policy().sample_rate);
        let ppq = grid.policy().ppq;
        let step_ticks = cfg.subdivision.ticks(ppq)?;
        let padding_samples = (cfg.padding_ms * 0.001 * sr).round() as u64;
        let max_shift_samples = (cfg.max_shift_ms * 0.001 * sr).round() as i64;
        let crossfade_samples = (cfg.crossfade_ms * 0.001 * sr).round() as u64;
        let min_slice_samples = ((cfg.min_slice_ms * 0.001 * sr).round() as u64).max(1);

        let mut points: Vec<&DetectedTransient> = transients
            .iter()
            .filter(|t| t.accepted && t.sample_pos >= clip_start && t.sample_pos < clip_end)
            .filter(|t| !cfg.exclude_ghosts || t.strength != BeatStrength::Ghost)
            .collect();
        points.sort_by_key(|t| t.sample_pos);

        let mut slices = Vec::with_capacity(points.len());
        let mut skipped_count = 0usize;
        let mut shifted_count = 0usize;
        let mut max_abs_shift: u64 = 0;
        let mut abs_shifts_ms = Vec::new();
        let mut errors_before_ms = Vec::new();
        let mut errors_after_ms = Vec::new();

        for (idx, hit) in points.iter().enumerate() {
            let start = if idx == 0 {
                clip_start
            } else {
                hit.sample_pos
                    .saturating_sub(padding_samples)
                    .max(clip_start)
            };
            let end = if idx + 1 < points.len() {
                points[idx + 1]
                    .sample_pos
                    .saturating_sub(padding_samples)
                    .max(start.saturating_add(1))
                    .min(clip_end)
            } else {
                clip_end
            };
            if end.saturating_sub(start) < min_slice_samples {
                skipped_count += 1;
                continue;
            }

            let cur_tick = grid.sample_to_tick(hit.sample_pos)?;
            let nearest_step = ((cur_tick as f64 / step_ticks as f64).round() as i64) * step_ticks;
            let target_tick = match cfg.swing {
                Some(sw) => sw.apply_to_tick(nearest_step, ppq)?,
                None => nearest_step,
            };
            let target_sample_full = grid.tick_to_sample(target_tick)?;
            let raw_shift = target_sample_full as i128 - hit.sample_pos as i128;
            let scaled_shift = (raw_shift as f64 * cfg.strength).round() as i64;

            let clamped_shift = scaled_shift.clamp(-max_shift_samples, max_shift_samples);
            let target_sample = (hit.sample_pos as i128 + i128::from(clamped_shift))
                .max(0)
                .min(i128::from(clip_end)) as u64;
            let applied_shift = target_sample as i64 - hit.sample_pos as i64;

            let before_ms = (raw_shift as f64 / sr) * 1000.0;
            let after_ms = ((raw_shift - i128::from(applied_shift)) as f64 / sr) * 1000.0;
            errors_before_ms.push(before_ms);
            errors_after_ms.push(after_ms);

            if applied_shift != 0 {
                shifted_count += 1;
                let abs_s = applied_shift.unsigned_abs();
                max_abs_shift = max_abs_shift.max(abs_s);
                abs_shifts_ms.push((abs_s as f64 / sr) * 1000.0);
            } else {
                abs_shifts_ms.push(0.0);
            }

            let dur = end.saturating_sub(start).max(1);
            let fade = crossfade_samples.min(dur / 2);

            slices.push(SliceRegion {
                id: (slices.len() + 1) as u64,
                start_sample: start,
                end_sample: end,
                anchor_tick: target_tick,
                target_sample,
                shift_samples: applied_shift,
                fade_in_samples: fade,
                fade_out_samples: fade,
                stretch_ratio: 1.0,
                strength: hit.strength,
            });
        }

        let overlap_resolved_count = Self::resolve_slice_overlaps(&mut slices, min_slice_samples);
        let mean_abs_shift_ms = if abs_shifts_ms.is_empty() {
            0.0
        } else {
            abs_shifts_ms.iter().sum::<f64>() / abs_shifts_ms.len() as f64
        };

        Ok(ConformPlan {
            slices,
            total_shifted_count: shifted_count,
            max_abs_shift_samples: max_abs_shift,
            mean_abs_shift_ms,
            rms_jitter_before_ms: compute_rms(&errors_before_ms),
            rms_jitter_after_ms: compute_rms(&errors_after_ms),
            skipped_count,
            overlap_resolved_count,
        })
    }

    pub fn resolve_slice_overlaps(slices: &mut [SliceRegion], min_slice_samples: u64) -> usize {
        if slices.len() <= 1 {
            return 0;
        }
        let mut resolved = 0usize;
        for i in 0..(slices.len() - 1) {
            let next_start = slices[i + 1].start_sample;
            if slices[i].end_sample > next_start {
                let safe_end =
                    next_start.max(slices[i].start_sample.saturating_add(min_slice_samples));
                slices[i].end_sample = safe_end;
                let dur = slices[i].duration_samples();
                slices[i].fade_out_samples = slices[i].fade_out_samples.min(dur / 2);
                resolved += 1;
            }
        }
        resolved
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GrooveOffset {
    pub grid_step_index: u32,
    pub tick_offset: i64,
    pub timing_deviation_ms: f64,
    pub velocity_scale: f64,
    pub weight: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GrooveTemplate {
    pub name: String,
    pub subdivision: BeatSubdivision,
    pub time_signature: TimeSignature,
    pub bar_count: u32,
    pub offsets: Vec<GrooveOffset>,
    pub swing_estimate: f64,
}

pub fn extract_groove_template(
    name: impl Into<String>,
    transients: &[DetectedTransient],
    grid: &BarGridMap,
    subdivision: BeatSubdivision,
    bar_count: u32,
) -> Result<GrooveTemplate, BeatGridError> {
    if bar_count == 0 {
        return Err(BeatGridError::InvalidGrooveTemplate(
            "律动模板小节数必须大于 0".to_string(),
        ));
    }
    let ppq = grid.policy().ppq;
    let sr = f64::from(grid.policy().sample_rate);
    let step_ticks = subdivision.ticks(ppq)?;
    let sig = grid.base_signature();
    let bar_ticks = sig.ticks_per_bar(ppq)?;
    let steps_per_bar = (bar_ticks / step_ticks).max(1) as u32;
    let total_steps = steps_per_bar.saturating_mul(bar_count);

    let mut buckets: BTreeMap<u32, Vec<(i64, f64, f64)>> = BTreeMap::new();
    for hit in transients.iter().filter(|t| t.accepted) {
        let tick = grid.sample_to_tick(hit.sample_pos)?;
        let nearest = ((tick as f64 / step_ticks as f64).round() as i64) * step_ticks;
        let step_idx = (nearest / step_ticks).rem_euclid(i64::from(total_steps)) as u32;
        let tick_diff = tick - nearest;
        let target_sample = grid.tick_to_sample(nearest)?;
        let ms_diff = ((hit.sample_pos as f64 - target_sample as f64) / sr) * 1000.0;
        let vel = hit.peak_amplitude.clamp(0.1, 1.0);
        buckets
            .entry(step_idx)
            .or_default()
            .push((tick_diff, ms_diff, vel));
    }

    if buckets.is_empty() {
        return Err(BeatGridError::EmptyBeatMarkers);
    }

    let mut offsets = Vec::with_capacity(buckets.len());
    let mut odd_ratios = Vec::new();
    for (step_idx, entries) in buckets {
        let count = entries.len() as f64;
        let avg_tick = (entries.iter().map(|e| e.0 as f64).sum::<f64>() / count).round() as i64;
        let avg_ms = entries.iter().map(|e| e.1).sum::<f64>() / count;
        let avg_vel = entries.iter().map(|e| e.2).sum::<f64>() / count;
        if step_idx % 2 == 1 {
            let ratio = (0.5 + (avg_tick as f64 / (step_ticks as f64 * 2.0))).clamp(0.5, 0.75);
            odd_ratios.push(ratio);
        }
        offsets.push(GrooveOffset {
            grid_step_index: step_idx,
            tick_offset: avg_tick,
            timing_deviation_ms: avg_ms,
            velocity_scale: avg_vel,
            weight: (count / 4.0).clamp(0.25, 1.0),
        });
    }

    let swing_estimate = if odd_ratios.is_empty() {
        0.5
    } else {
        odd_ratios.iter().sum::<f64>() / odd_ratios.len() as f64
    };

    Ok(GrooveTemplate {
        name: name.into(),
        subdivision,
        time_signature: sig,
        bar_count,
        offsets,
        swing_estimate,
    })
}

pub fn apply_groove_to_tick(
    tick: i64,
    groove: &GrooveTemplate,
    amount: f64,
    ppq: u32,
) -> Result<i64, BeatGridError> {
    if !amount.is_finite() || !(0.0..=1.0).contains(&amount) {
        return Err(BeatGridError::InvalidConformStrength(amount));
    }
    if groove.offsets.is_empty() {
        return Err(BeatGridError::InvalidGrooveTemplate(
            "律动模板偏移表为空".to_string(),
        ));
    }
    let step_ticks = groove.subdivision.ticks(ppq)?;
    let bar_ticks = groove.time_signature.ticks_per_bar(ppq)?;
    let steps_per_bar = (bar_ticks / step_ticks).max(1) as u32;
    let total_steps = steps_per_bar.saturating_mul(groove.bar_count.max(1));
    let step_idx = (tick / step_ticks).rem_euclid(i64::from(total_steps)) as u32;
    if let Some(entry) = groove
        .offsets
        .iter()
        .find(|o| o.grid_step_index == step_idx)
    {
        let delta = (entry.tick_offset as f64 * amount * entry.weight).round() as i64;
        return Ok((tick + delta).max(0));
    }
    Ok(tick)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridAuditIssue {
    pub code: String,
    pub severity: AuditSeverity,
    pub message: String,
    pub sample_pos: Option<u64>,
    pub anchor_id: Option<AnchorId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridAuditReport {
    pub passed: bool,
    pub issues: Vec<GridAuditIssue>,
    pub anchor_count: usize,
    pub segment_count: usize,
    pub tempo_jump_count: usize,
    pub max_tempo_jump_bpm: f64,
}

pub fn audit_bar_grid(grid: &BarGridMap, max_jump_bpm: f64) -> GridAuditReport {
    let mut issues = Vec::new();
    let sorted = grid.anchors_sorted();
    let mut seen_ticks = BTreeSet::new();
    let mut seen_samples = BTreeSet::new();

    for anchor in &sorted {
        if !seen_ticks.insert(anchor.tick_pos) {
            issues.push(GridAuditIssue {
                code: "DUPLICATE_TICK".to_string(),
                severity: AuditSeverity::Error,
                message: format!("发现重复的锚点 Tick 位置：{}", anchor.tick_pos),
                sample_pos: Some(anchor.sample_pos),
                anchor_id: Some(anchor.id),
            });
        }
        if !seen_samples.insert(anchor.sample_pos) {
            issues.push(GridAuditIssue {
                code: "DUPLICATE_SAMPLE".to_string(),
                severity: AuditSeverity::Error,
                message: format!("发现重复的锚点采样位置：{}", anchor.sample_pos),
                sample_pos: Some(anchor.sample_pos),
                anchor_id: Some(anchor.id),
            });
        }
    }

    let mut tempo_jump_count = 0usize;
    let mut max_tempo_jump_bpm = 0.0_f64;
    let segs = grid.segments();
    for pair in segs.windows(2) {
        let jump = (pair[1].bpm.as_f64() - pair[0].bpm.as_f64()).abs();
        if jump > max_tempo_jump_bpm {
            max_tempo_jump_bpm = jump;
        }
        if jump > max_jump_bpm {
            tempo_jump_count += 1;
            issues.push(GridAuditIssue {
                code: "TEMPO_JUMP".to_string(),
                severity: AuditSeverity::Warning,
                message: format!(
                    "相邻速度段跳变达到 {jump:.2} BPM，超过阈值 {max_jump_bpm:.2} BPM"
                ),
                sample_pos: Some(pair[1].start_sample),
                anchor_id: None,
            });
        }
    }

    let has_error = issues.iter().any(|i| i.severity == AuditSeverity::Error);
    GridAuditReport {
        passed: !has_error,
        issues,
        anchor_count: sorted.len(),
        segment_count: segs.len(),
        tempo_jump_count,
        max_tempo_jump_bpm,
    }
}

pub fn format_grid_summary(grid: &BarGridMap) -> String {
    format!(
        "小节网格摘要：基准速度 {:.2} BPM，拍号 {}/{}，采样率 {} Hz，PPQ {}，锚点数 {}，速度段数 {}",
        grid.base_bpm().as_f64(),
        grid.base_signature().numerator,
        grid.base_signature().denominator,
        grid.policy().sample_rate,
        grid.policy().ppq,
        grid.anchor_count(),
        grid.segments().len()
    )
}

pub fn checksum_grid_state(grid: &BarGridMap) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_u32(hash, grid.policy().sample_rate);
    hash = fnv1a_u32(hash, grid.policy().ppq);
    hash = fnv1a_f64(hash, grid.base_bpm().as_f64());
    hash = fnv1a_u16(hash, grid.base_signature().numerator);
    hash = fnv1a_u16(hash, grid.base_signature().denominator);
    for anchor in grid.anchors_sorted() {
        hash = fnv1a_u64(hash, anchor.id.as_u64());
        hash = fnv1a_u64(hash, anchor.sample_pos);
        hash = fnv1a_i64(hash, anchor.tick_pos);
        hash = fnv1a_u32(hash, anchor.bar_index);
        hash = fnv1a_u16(hash, anchor.beat_in_bar);
        hash = fnv1a_bytes(hash, &[u8::from(anchor.locked)]);
    }
    hash
}

#[cfg(test)]
mod tests;
