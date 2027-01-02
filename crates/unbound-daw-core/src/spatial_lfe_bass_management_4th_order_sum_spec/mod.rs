use core::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 120.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_LFE_OFFSET_DB: f64 = -12.0;
const MAX_LFE_OFFSET_DB: f64 = 20.0;
const MIN_MANUAL_TRIM_DB: f64 = -24.0;
const MAX_MANUAL_TRIM_DB: f64 = 12.0;
const MIN_CEILING_DBFS: f64 = -36.0;
const MAX_CEILING_DBFS: f64 = 0.0;
const MIN_LINEAR_FLOOR: f64 = 1.0e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurroundLayout {
    Stereo21,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MainSpeakerId {
    L,
    R,
    C,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Lw,
    Rw,
    Ltf,
    Rtf,
    Ltm,
    Rtm,
    Ltr,
    Rtr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossoverOrder {
    FourthOrderLinkwitzRiley,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SummationMode {
    Coherent,
    Uncorrelated,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lr4CrossoverSpec {
    pub crossover_hz: f64,
    pub sample_rate_hz: f64,
    pub order: CrossoverOrder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lr4StageDesign {
    pub lowpass_stage: BiquadCoeffs,
    pub highpass_stage: BiquadCoeffs,
    pub stage_q: f64,
    pub cascade_stages: usize,
    pub slope_db_per_octave: f64,
    pub crossover_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeSumPolicy {
    pub layout: SurroundLayout,
    pub crossover: Lr4CrossoverSpec,
    pub summation_mode: SummationMode,
    pub coherence_factor: f64,
    pub in_band_lfe_offset_db: f64,
    pub include_height_channels: bool,
    pub include_direct_lfe_input: bool,
    pub manual_trim_db: f64,
    pub headroom_ceiling_dbfs: f64,
    pub enabled_channels: BTreeSet<MainSpeakerId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeCompensationPlan {
    pub layout: SurroundLayout,
    pub crossover: Lr4CrossoverSpec,
    pub summation_mode: SummationMode,
    pub redirect_channel_count: usize,
    pub sum_attenuation_db: f64,
    pub lfe_playback_compensation_db: f64,
    pub total_redirect_trim_db: f64,
    pub channel_gains_db: BTreeMap<MainSpeakerId, f64>,
    pub channel_gains_linear: BTreeMap<MainSpeakerId, f64>,
    pub direct_lfe_gain_linear: f64,
    pub worst_case_coherent_peak_db: f64,
    pub expected_uncorrelated_rms_db: f64,
    pub headroom_margin_db: f64,
    pub exceeds_headroom_ceiling: bool,
    pub deterministic_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeSummationAudit {
    pub coherent_peak_dbfs: f64,
    pub uncorrelated_rms_dbfs: f64,
    pub headroom_margin_db: f64,
    pub exceeds_ceiling: bool,
    pub active_redirect_channels: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LfeBassSpecError {
    NonFiniteValue { field: &'static str },
    InvalidCrossoverFrequency,
    InvalidSampleRate,
    CrossoverExceedsNyquistLimit,
    InvalidCoherenceFactor,
    InvalidLfeOffset,
    InvalidManualTrim,
    InvalidHeadroomCeiling,
    EmptyEnabledChannels,
    ChannelNotInLayout { channel: MainSpeakerId },
    NegativeSignalLevel { field: &'static str },
}

impl LfeBassSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::InvalidCrossoverFrequency => "低频管理分频点必须在 40 Hz 至 120 Hz 之间",
            Self::InvalidSampleRate => "采样率必须不低于 8000 Hz",
            Self::CrossoverExceedsNyquistLimit => "分频点超出采样率奈奎斯特安全上限",
            Self::InvalidCoherenceFactor => "相关系数必须在 0.0 至 1.0 之间",
            Self::InvalidLfeOffset => "LFE 声学回放偏置必须在 -12 dB 至 +20 dB 之间",
            Self::InvalidManualTrim => "手动补偿微调必须在 -24 dB 至 +12 dB 之间",
            Self::InvalidHeadroomCeiling => "安全裕量上限必须在 -36 dBFS 至 0 dBFS 之间",
            Self::EmptyEnabledChannels => "至少需要启用一个主声道参与低频管理汇总",
            Self::ChannelNotInLayout { .. } => "指定的声道不属于当前环绕声布局",
            Self::NegativeSignalLevel { .. } => "待审计的信号电平不能为负数",
        }
    }
}

impl fmt::Display for LfeBassSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl MainSpeakerId {
    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    fn code_byte(self) -> u8 {
        match self {
            Self::L => 1,
            Self::R => 2,
            Self::C => 3,
            Self::Ls => 4,
            Self::Rs => 5,
            Self::Lrs => 6,
            Self::Rrs => 7,
            Self::Lw => 8,
            Self::Rw => 9,
            Self::Ltf => 10,
            Self::Rtf => 11,
            Self::Ltm => 12,
            Self::Rtm => 13,
            Self::Ltr => 14,
            Self::Rtr => 15,
        }
    }
}

impl SurroundLayout {
    pub fn main_channels(self) -> BTreeSet<MainSpeakerId> {
        let mut set = BTreeSet::new();
        match self {
            Self::Stereo21 => {
                set.insert(MainSpeakerId::L);
                set.insert(MainSpeakerId::R);
            }
            Self::Surround51 => {
                for ch in [
                    MainSpeakerId::L,
                    MainSpeakerId::R,
                    MainSpeakerId::C,
                    MainSpeakerId::Ls,
                    MainSpeakerId::Rs,
                ] {
                    set.insert(ch);
                }
            }
            Self::Atmos712 => {
                for ch in [
                    MainSpeakerId::L,
                    MainSpeakerId::R,
                    MainSpeakerId::C,
                    MainSpeakerId::Ls,
                    MainSpeakerId::Rs,
                    MainSpeakerId::Lrs,
                    MainSpeakerId::Rrs,
                    MainSpeakerId::Ltm,
                    MainSpeakerId::Rtm,
                ] {
                    set.insert(ch);
                }
            }
            Self::Atmos714 => {
                for ch in [
                    MainSpeakerId::L,
                    MainSpeakerId::R,
                    MainSpeakerId::C,
                    MainSpeakerId::Ls,
                    MainSpeakerId::Rs,
                    MainSpeakerId::Lrs,
                    MainSpeakerId::Rrs,
                    MainSpeakerId::Ltf,
                    MainSpeakerId::Rtf,
                    MainSpeakerId::Ltr,
                    MainSpeakerId::Rtr,
                ] {
                    set.insert(ch);
                }
            }
            Self::Atmos914 => {
                for ch in [
                    MainSpeakerId::L,
                    MainSpeakerId::R,
                    MainSpeakerId::C,
                    MainSpeakerId::Ls,
                    MainSpeakerId::Rs,
                    MainSpeakerId::Lrs,
                    MainSpeakerId::Rrs,
                    MainSpeakerId::Lw,
                    MainSpeakerId::Rw,
                    MainSpeakerId::Ltf,
                    MainSpeakerId::Rtf,
                    MainSpeakerId::Ltr,
                    MainSpeakerId::Rtr,
                ] {
                    set.insert(ch);
                }
            }
            Self::Atmos916 => {
                for ch in [
                    MainSpeakerId::L,
                    MainSpeakerId::R,
                    MainSpeakerId::C,
                    MainSpeakerId::Ls,
                    MainSpeakerId::Rs,
                    MainSpeakerId::Lrs,
                    MainSpeakerId::Rrs,
                    MainSpeakerId::Lw,
                    MainSpeakerId::Rw,
                    MainSpeakerId::Ltf,
                    MainSpeakerId::Rtf,
                    MainSpeakerId::Ltm,
                    MainSpeakerId::Rtm,
                    MainSpeakerId::Ltr,
                    MainSpeakerId::Rtr,
                ] {
                    set.insert(ch);
                }
            }
        }
        set
    }

    pub fn main_channel_count(self) -> usize {
        self.main_channels().len()
    }

    pub fn bed_only_channels(self) -> BTreeSet<MainSpeakerId> {
        self.main_channels()
            .into_iter()
            .filter(|ch| !ch.is_height())
            .collect()
    }

    fn code_byte(self) -> u8 {
        match self {
            Self::Stereo21 => 1,
            Self::Surround51 => 2,
            Self::Atmos712 => 3,
            Self::Atmos714 => 4,
            Self::Atmos914 => 5,
            Self::Atmos916 => 6,
        }
    }
}

impl SummationMode {
    fn code_byte(self) -> u8 {
        match self {
            Self::Coherent => 1,
            Self::Uncorrelated => 2,
            Self::Hybrid => 3,
        }
    }
}

impl Lr4CrossoverSpec {
    pub fn default_80hz(sample_rate_hz: f64) -> Self {
        Self {
            crossover_hz: 80.0,
            sample_rate_hz,
            order: CrossoverOrder::FourthOrderLinkwitzRiley,
        }
    }

    pub fn validate(&self) -> Result<(), LfeBassSpecError> {
        ensure_finite(self.crossover_hz, "crossover_hz")?;
        ensure_finite(self.sample_rate_hz, "sample_rate_hz")?;
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ {
            return Err(LfeBassSpecError::InvalidSampleRate);
        }
        if self.crossover_hz < MIN_CROSSOVER_HZ || self.crossover_hz > MAX_CROSSOVER_HZ {
            return Err(LfeBassSpecError::InvalidCrossoverFrequency);
        }
        if self.crossover_hz >= self.sample_rate_hz * MAX_NYQUIST_RATIO {
            return Err(LfeBassSpecError::CrossoverExceedsNyquistLimit);
        }
        Ok(())
    }

    pub fn design_stages(&self) -> Result<Lr4StageDesign, LfeBassSpecError> {
        self.validate()?;
        let omega = 2.0 * PI * self.crossover_hz / self.sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / SQRT_2;
        let a0 = 1.0 + alpha;

        let lp = BiquadCoeffs {
            b0: normalize_zero(((1.0 - cos_w) * 0.5) / a0),
            b1: normalize_zero((1.0 - cos_w) / a0),
            b2: normalize_zero(((1.0 - cos_w) * 0.5) / a0),
            a1: normalize_zero((-2.0 * cos_w) / a0),
            a2: normalize_zero((1.0 - alpha) / a0),
        };

        let hp = BiquadCoeffs {
            b0: normalize_zero(((1.0 + cos_w) * 0.5) / a0),
            b1: normalize_zero(-(1.0 + cos_w) / a0),
            b2: normalize_zero(((1.0 + cos_w) * 0.5) / a0),
            a1: normalize_zero((-2.0 * cos_w) / a0),
            a2: normalize_zero((1.0 - alpha) / a0),
        };

        Ok(Lr4StageDesign {
            lowpass_stage: lp,
            highpass_stage: hp,
            stage_q: FRAC_1_SQRT_2,
            cascade_stages: 2,
            slope_db_per_octave: 24.0,
            crossover_gain_db: linear_to_db(0.5),
        })
    }

    pub fn analog_magnitude_sum(&self, frequency_hz: f64) -> Result<f64, LfeBassSpecError> {
        self.validate()?;
        ensure_finite(frequency_hz, "frequency_hz")?;
        if frequency_hz < 0.0 {
            return Err(LfeBassSpecError::NegativeSignalLevel {
                field: "frequency_hz",
            });
        }
        let r = frequency_hz / self.crossover_hz;
        let r2 = r * r;
        let r4 = r2 * r2;
        let denom_mag2 = (1.0 - r2) * (1.0 - r2) + 2.0 * r2;
        let lp_mag = 1.0 / denom_mag2;
        let hp_mag = r4 / denom_mag2;
        Ok(normalize_zero(lp_mag + hp_mag))
    }
}

impl LfeSumPolicy {
    pub fn cinema_default(layout: SurroundLayout, sample_rate_hz: f64) -> Self {
        Self {
            layout,
            crossover: Lr4CrossoverSpec::default_80hz(sample_rate_hz),
            summation_mode: SummationMode::Hybrid,
            coherence_factor: 0.5,
            in_band_lfe_offset_db: 10.0,
            include_height_channels: false,
            include_direct_lfe_input: true,
            manual_trim_db: 0.0,
            headroom_ceiling_dbfs: -1.0,
            enabled_channels: layout.bed_only_channels(),
        }
    }
}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn db_to_linear(db: f64) -> f64 {
    normalize_zero(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = linear.max(MIN_LINEAR_FLOOR);
    normalize_zero(20.0 * clamped.log10())
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), LfeBassSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(LfeBassSpecError::NonFiniteValue { field })
    }
}

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *state ^= u64::from(b);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn effective_sum_divisor(count: usize, mode: SummationMode, coherence_factor: f64) -> f64 {
    let n = count as f64;
    match mode {
        SummationMode::Coherent => n,
        SummationMode::Uncorrelated => n.sqrt(),
        SummationMode::Hybrid => (n + coherence_factor * n * (n - 1.0)).sqrt(),
    }
}

pub fn evaluate_plan(policy: &LfeSumPolicy) -> Result<LfeCompensationPlan, LfeBassSpecError> {
    policy.crossover.validate()?;
    ensure_finite(policy.coherence_factor, "coherence_factor")?;
    ensure_finite(policy.in_band_lfe_offset_db, "in_band_lfe_offset_db")?;
    ensure_finite(policy.manual_trim_db, "manual_trim_db")?;
    ensure_finite(policy.headroom_ceiling_dbfs, "headroom_ceiling_dbfs")?;

    if policy.coherence_factor < 0.0 || policy.coherence_factor > 1.0 {
        return Err(LfeBassSpecError::InvalidCoherenceFactor);
    }
    if policy.in_band_lfe_offset_db < MIN_LFE_OFFSET_DB
        || policy.in_band_lfe_offset_db > MAX_LFE_OFFSET_DB
    {
        return Err(LfeBassSpecError::InvalidLfeOffset);
    }
    if policy.manual_trim_db < MIN_MANUAL_TRIM_DB || policy.manual_trim_db > MAX_MANUAL_TRIM_DB {
        return Err(LfeBassSpecError::InvalidManualTrim);
    }
    if policy.headroom_ceiling_dbfs < MIN_CEILING_DBFS
        || policy.headroom_ceiling_dbfs > MAX_CEILING_DBFS
    {
        return Err(LfeBassSpecError::InvalidHeadroomCeiling);
    }
    if policy.enabled_channels.is_empty() {
        return Err(LfeBassSpecError::EmptyEnabledChannels);
    }

    let layout_channels = policy.layout.main_channels();
    let mut active_channels = BTreeSet::new();
    for &ch in &policy.enabled_channels {
        if !layout_channels.contains(&ch) {
            return Err(LfeBassSpecError::ChannelNotInLayout { channel: ch });
        }
        if ch.is_height() && !policy.include_height_channels {
            continue;
        }
        active_channels.insert(ch);
    }

    if active_channels.is_empty() {
        return Err(LfeBassSpecError::EmptyEnabledChannels);
    }

    let count = active_channels.len();
    let divisor = effective_sum_divisor(count, policy.summation_mode, policy.coherence_factor);
    let sum_attenuation_db = normalize_zero(-linear_to_db(divisor));
    let lfe_playback_compensation_db = normalize_zero(-policy.in_band_lfe_offset_db);
    let total_redirect_trim_db =
        normalize_zero(sum_attenuation_db + lfe_playback_compensation_db + policy.manual_trim_db);
    let per_channel_linear = db_to_linear(total_redirect_trim_db);

    let mut channel_gains_db = BTreeMap::new();
    let mut channel_gains_linear = BTreeMap::new();
    for &ch in &active_channels {
        channel_gains_db.insert(ch, total_redirect_trim_db);
        channel_gains_linear.insert(ch, per_channel_linear);
    }

    let direct_lfe_gain_linear = if policy.include_direct_lfe_input {
        1.0
    } else {
        0.0
    };

    let worst_coherent_linear = (count as f64) * per_channel_linear + direct_lfe_gain_linear;
    let worst_case_coherent_peak_db = linear_to_db(worst_coherent_linear);

    let uncorrelated_power =
        (count as f64) * per_channel_linear * per_channel_linear + direct_lfe_gain_linear;
    let expected_uncorrelated_rms_db = linear_to_db(uncorrelated_power.sqrt());

    let headroom_margin_db =
        normalize_zero(policy.headroom_ceiling_dbfs - worst_case_coherent_peak_db);
    let exceeds_headroom_ceiling = worst_case_coherent_peak_db > policy.headroom_ceiling_dbfs;

    let mut hash = FNV1A_OFFSET_BASIS;
    hash_bytes(&mut hash, &[policy.layout.code_byte()]);
    hash_bytes(&mut hash, &[policy.summation_mode.code_byte()]);
    hash_bytes(
        &mut hash,
        &policy.crossover.crossover_hz.to_bits().to_le_bytes(),
    );
    hash_bytes(
        &mut hash,
        &policy.crossover.sample_rate_hz.to_bits().to_le_bytes(),
    );
    hash_bytes(&mut hash, &total_redirect_trim_db.to_bits().to_le_bytes());
    hash_bytes(&mut hash, &direct_lfe_gain_linear.to_bits().to_le_bytes());
    hash_bytes(&mut hash, &(count as u64).to_le_bytes());
    for &ch in &active_channels {
        hash_bytes(&mut hash, &[ch.code_byte()]);
    }

    Ok(LfeCompensationPlan {
        layout: policy.layout,
        crossover: policy.crossover,
        summation_mode: policy.summation_mode,
        redirect_channel_count: count,
        sum_attenuation_db,
        lfe_playback_compensation_db,
        total_redirect_trim_db,
        channel_gains_db,
        channel_gains_linear,
        direct_lfe_gain_linear,
        worst_case_coherent_peak_db,
        expected_uncorrelated_rms_db,
        headroom_margin_db,
        exceeds_headroom_ceiling,
        deterministic_fingerprint: hash,
    })
}

pub fn audit_signal_sum(
    plan: &LfeCompensationPlan,
    channel_levels_linear: &BTreeMap<MainSpeakerId, f64>,
    direct_lfe_level_linear: f64,
    headroom_ceiling_dbfs: f64,
) -> Result<LfeSummationAudit, LfeBassSpecError> {
    ensure_finite(direct_lfe_level_linear, "direct_lfe_level_linear")?;
    ensure_finite(headroom_ceiling_dbfs, "headroom_ceiling_dbfs")?;
    if direct_lfe_level_linear < 0.0 {
        return Err(LfeBassSpecError::NegativeSignalLevel {
            field: "direct_lfe_level_linear",
        });
    }
    if headroom_ceiling_dbfs < MIN_CEILING_DBFS || headroom_ceiling_dbfs > MAX_CEILING_DBFS {
        return Err(LfeBassSpecError::InvalidHeadroomCeiling);
    }

    let mut coherent_sum = direct_lfe_level_linear * plan.direct_lfe_gain_linear;
    let mut power_sum = coherent_sum * coherent_sum;
    let mut active_redirect_channels = 0_usize;

    for (&ch, &level) in channel_levels_linear {
        ensure_finite(level, "channel_level_linear")?;
        if level < 0.0 {
            return Err(LfeBassSpecError::NegativeSignalLevel {
                field: "channel_level_linear",
            });
        }
        if let Some(&gain) = plan.channel_gains_linear.get(&ch) {
            let scaled = level * gain;
            coherent_sum += scaled;
            power_sum += scaled * scaled;
            if scaled > 0.0 {
                active_redirect_channels += 1;
            }
        }
    }

    let coherent_peak_dbfs = linear_to_db(coherent_sum);
    let uncorrelated_rms_dbfs = linear_to_db(power_sum.sqrt());
    let headroom_margin_db = normalize_zero(headroom_ceiling_dbfs - coherent_peak_dbfs);
    let exceeds_ceiling = coherent_peak_dbfs > headroom_ceiling_dbfs;

    Ok(LfeSummationAudit {
        coherent_peak_dbfs,
        uncorrelated_rms_dbfs,
        headroom_margin_db,
        exceeds_ceiling,
        active_redirect_channels,
    })
}

#[cfg(test)]
mod tests;
