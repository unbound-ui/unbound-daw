use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, PI};
use std::fmt;

const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 200.0;
const MIN_LFE_LOWPASS_HZ: f64 = 80.0;
const MAX_LFE_LOWPASS_HZ: f64 = 120.0;
const MIN_GAIN_DB: f64 = -60.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_SUB_DELAY_MS: f64 = 0.0;
const MAX_SUB_DELAY_MS: f64 = 50.0;
const TARGET_STREAM_LOUDNESS_LKFS: f64 = -18.0;
const TARGET_TRUE_PEAK_DBTP: f64 = -1.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

const SUPPORTED_SAMPLE_RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedLayout {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl BedLayout {
    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn has_lfe(self) -> bool {
        !matches!(self, Self::Stereo20)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0 立体声",
            Self::Surround51 => "5.1 环绕声",
            Self::Atmos712 => "7.1.2 杜比全景声床",
            Self::Atmos714 => "7.1.4 杜比全景声床",
            Self::Atmos914 => "9.1.4 杜比全景声床",
            Self::Atmos916 => "9.1.6 杜比全景声床",
        }
    }

    pub fn channels(self) -> Vec<SpeakerChannel> {
        match self {
            Self::Stereo20 => vec![SpeakerChannel::L, SpeakerChannel::R],
            Self::Surround51 => vec![
                SpeakerChannel::L,
                SpeakerChannel::R,
                SpeakerChannel::C,
                SpeakerChannel::Lfe,
                SpeakerChannel::Ls,
                SpeakerChannel::Rs,
            ],
            Self::Atmos712 => vec![
                SpeakerChannel::L,
                SpeakerChannel::R,
                SpeakerChannel::C,
                SpeakerChannel::Lfe,
                SpeakerChannel::Ls,
                SpeakerChannel::Rs,
                SpeakerChannel::Lrs,
                SpeakerChannel::Rrs,
                SpeakerChannel::Ltm,
                SpeakerChannel::Rtm,
            ],
            Self::Atmos714 => vec![
                SpeakerChannel::L,
                SpeakerChannel::R,
                SpeakerChannel::C,
                SpeakerChannel::Lfe,
                SpeakerChannel::Ls,
                SpeakerChannel::Rs,
                SpeakerChannel::Lrs,
                SpeakerChannel::Rrs,
                SpeakerChannel::Ltf,
                SpeakerChannel::Rtf,
                SpeakerChannel::Ltr,
                SpeakerChannel::Rtr,
            ],
            Self::Atmos914 => vec![
                SpeakerChannel::L,
                SpeakerChannel::R,
                SpeakerChannel::C,
                SpeakerChannel::Lfe,
                SpeakerChannel::Ls,
                SpeakerChannel::Rs,
                SpeakerChannel::Lrs,
                SpeakerChannel::Rrs,
                SpeakerChannel::Lw,
                SpeakerChannel::Rw,
                SpeakerChannel::Ltf,
                SpeakerChannel::Rtf,
                SpeakerChannel::Ltr,
                SpeakerChannel::Rtr,
            ],
            Self::Atmos916 => vec![
                SpeakerChannel::L,
                SpeakerChannel::R,
                SpeakerChannel::C,
                SpeakerChannel::Lfe,
                SpeakerChannel::Ls,
                SpeakerChannel::Rs,
                SpeakerChannel::Lrs,
                SpeakerChannel::Rrs,
                SpeakerChannel::Lw,
                SpeakerChannel::Rw,
                SpeakerChannel::Ltf,
                SpeakerChannel::Rtf,
                SpeakerChannel::Ltm,
                SpeakerChannel::Rtm,
                SpeakerChannel::Ltr,
                SpeakerChannel::Rtr,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerChannel {
    L,
    R,
    C,
    Lfe,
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

impl SpeakerChannel {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Lw => "Lw",
            Self::Rw => "Rw",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltm => "Ltm",
            Self::Rtm => "Rtm",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BassChannelMode {
    Large,
    Small,
    LfeOnly,
    Bypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossoverSlope {
    Lr2_12dB,
    Lr4_24dB,
    Lr8_48dB,
    Bw3_18dB,
}

impl CrossoverSlope {
    pub fn order(self) -> u8 {
        match self {
            Self::Lr2_12dB => 2,
            Self::Bw3_18dB => 3,
            Self::Lr4_24dB => 4,
            Self::Lr8_48dB => 8,
        }
    }

    pub fn db_per_octave(self) -> u8 {
        self.order() * 6
    }

    pub fn phase_shift_deg_at_cutoff(self) -> f64 {
        match self {
            Self::Lr2_12dB => 180.0,
            Self::Bw3_18dB => 270.0,
            Self::Lr4_24dB => 360.0,
            Self::Lr8_48dB => 720.0,
        }
    }

    pub fn section_count(self) -> usize {
        match self {
            Self::Lr2_12dB => 1,
            Self::Bw3_18dB | Self::Lr4_24dB => 2,
            Self::Lr8_48dB => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfeGainPreset {
    Zero,
    Plus10dB,
    Custom(f64),
}

impl LfeGainPreset {
    pub fn gain_db(self) -> f64 {
        match self {
            Self::Zero => 0.0,
            Self::Plus10dB => 10.0,
            Self::Custom(db) => db,
        }
    }

    pub fn linear_gain(self) -> f64 {
        db_to_linear(self.gain_db())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Polarity {
    Normal,
    Inverted,
}

impl Polarity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BassMgmtError {
    InvalidSampleRate(u32),
    InvalidCutoffHz {
        min_hz: f64,
        max_hz: f64,
        actual_hz: f64,
    },
    InvalidLfeLowPassHz {
        min_hz: f64,
        max_hz: f64,
        actual_hz: f64,
    },
    InvalidGainDb(f64),
    InvalidSubDelayMs(f64),
    InvalidBudgetUs(f64),
    UnsupportedChannelForLayout {
        layout: BedLayout,
        channel: SpeakerChannel,
    },
    LfeModeMismatch {
        channel: SpeakerChannel,
        mode: BassChannelMode,
    },
    NyquistExceeded {
        cutoff_hz: f64,
        sample_rate_hz: u32,
    },
    InvalidHistoryCapacity,
}

impl fmt::Display for BassMgmtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "不支持的采样率 {sr} Hz，仅支持 44100/48000/88200/96000 Hz"
                )
            }
            Self::InvalidCutoffHz {
                min_hz,
                max_hz,
                actual_hz,
            } => write!(
                f,
                "分频点 {actual_hz:.2} Hz 超出有效范围 [{min_hz:.2}, {max_hz:.2}] Hz"
            ),
            Self::InvalidLfeLowPassHz {
                min_hz,
                max_hz,
                actual_hz,
            } => write!(
                f,
                "低频效果声道低通截止频率 {actual_hz:.2} Hz 超出有效范围 [{min_hz:.2}, {max_hz:.2}] Hz"
            ),
            Self::InvalidGainDb(db) => write!(
                f,
                "低频效果声道增益 {db:.2} dB 无效，必须为有限值且位于 [{MIN_GAIN_DB:.1}, {MAX_GAIN_DB:.1}] dB"
            ),
            Self::InvalidSubDelayMs(ms) => write!(
                f,
                "超低音延时 {ms:.3} ms 无效，必须为有限值且位于 [{MIN_SUB_DELAY_MS:.1}, {MAX_SUB_DELAY_MS:.1}] ms"
            ),
            Self::InvalidBudgetUs(us) => {
                write!(f, "实时耗时预算 {us:.2} 微秒无效，必须为正有限值")
            }
            Self::UnsupportedChannelForLayout { layout, channel } => write!(
                f,
                "声场布局 {} 不包含声道 {}",
                layout.label(),
                channel.code()
            ),
            Self::LfeModeMismatch { channel, mode } => {
                write!(f, "声道 {} 与低频管理模式 {mode:?} 不兼容", channel.code())
            }
            Self::NyquistExceeded {
                cutoff_hz,
                sample_rate_hz,
            } => write!(
                f,
                "截止频率 {cutoff_hz:.2} Hz 达到或超过采样率 {sample_rate_hz} Hz 的奈奎斯特频率"
            ),
            Self::InvalidHistoryCapacity => write!(f, "变更历史容量必须大于 0"),
        }
    }
}

impl Error for BassMgmtError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn butterworth_lowpass(
        cutoff_hz: f64,
        sample_rate_hz: u32,
        q: f64,
    ) -> Result<Self, BassMgmtError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_nyquist(cutoff_hz, sample_rate_hz)?;
        if !q.is_finite() || q <= 0.0 {
            return Err(BassMgmtError::InvalidCutoffHz {
                min_hz: MIN_CROSSOVER_HZ,
                max_hz: MAX_CROSSOVER_HZ,
                actual_hz: cutoff_hz,
            });
        }
        let w0 = 2.0 * PI * cutoff_hz / (sample_rate_hz as f64);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b1 = (1.0 - cos_w0) / a0;
        Ok(Self {
            b0: b1 * 0.5,
            b1,
            b2: b1 * 0.5,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        })
    }

    pub fn butterworth_highpass(
        cutoff_hz: f64,
        sample_rate_hz: u32,
        q: f64,
    ) -> Result<Self, BassMgmtError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_nyquist(cutoff_hz, sample_rate_hz)?;
        if !q.is_finite() || q <= 0.0 {
            return Err(BassMgmtError::InvalidCutoffHz {
                min_hz: MIN_CROSSOVER_HZ,
                max_hz: MAX_CROSSOVER_HZ,
                actual_hz: cutoff_hz,
            });
        }
        let w0 = 2.0 * PI * cutoff_hz / (sample_rate_hz as f64);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = ((1.0 + cos_w0) * 0.5) / a0;
        Ok(Self {
            b0,
            b1: (-(1.0 + cos_w0)) / a0,
            b2: b0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        })
    }

    pub fn eval_complex(self, freq_hz: f64, sample_rate_hz: u32) -> (f64, f64) {
        let w = 2.0 * PI * freq_hz / (sample_rate_hz as f64);
        let c1 = w.cos();
        let s1 = -w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = -(2.0 * w).sin();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let denom = den_re * den_re + den_im * den_im;
        if denom <= f64::EPSILON {
            return (0.0, 0.0);
        }
        (
            (num_re * den_re + num_im * den_im) / denom,
            (num_im * den_re - num_re * den_im) / denom,
        )
    }

    pub fn magnitude_db(self, freq_hz: f64, sample_rate_hz: u32) -> f64 {
        let (re, im) = self.eval_complex(freq_hz, sample_rate_hz);
        let mag = (re * re + im * im).sqrt().max(1e-12);
        20.0 * mag.log10()
    }

    pub fn process_sample(self, sample: f64, z1: &mut f64, z2: &mut f64) -> f64 {
        let out = self.b0 * sample + *z1;
        *z1 = self.b1 * sample - self.a1 * out + *z2;
        *z2 = self.b2 * sample - self.a2 * out;
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lr4CrossoverSpec {
    pub cutoff_hz: f64,
    pub sample_rate_hz: u32,
    lowpass_section: BiquadCoeffs,
    highpass_section: BiquadCoeffs,
}

impl Lr4CrossoverSpec {
    pub fn new(cutoff_hz: f64, sample_rate_hz: u32) -> Result<Self, BassMgmtError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_cutoff(cutoff_hz)?;
        validate_nyquist(cutoff_hz, sample_rate_hz)?;
        let lowpass_section =
            BiquadCoeffs::butterworth_lowpass(cutoff_hz, sample_rate_hz, FRAC_1_SQRT_2)?;
        let highpass_section =
            BiquadCoeffs::butterworth_highpass(cutoff_hz, sample_rate_hz, FRAC_1_SQRT_2)?;
        Ok(Self {
            cutoff_hz,
            sample_rate_hz,
            lowpass_section,
            highpass_section,
        })
    }

    pub fn lowpass_coeffs(self) -> BiquadCoeffs {
        self.lowpass_section
    }

    pub fn highpass_coeffs(self) -> BiquadCoeffs {
        self.highpass_section
    }

    pub fn sum_magnitude_db(self, freq_hz: f64) -> f64 {
        let (lp_re, lp_im) = self
            .lowpass_section
            .eval_complex(freq_hz, self.sample_rate_hz);
        let lp2_re = lp_re * lp_re - lp_im * lp_im;
        let lp2_im = 2.0 * lp_re * lp_im;
        let (hp_re, hp_im) = self
            .highpass_section
            .eval_complex(freq_hz, self.sample_rate_hz);
        let hp2_re = hp_re * hp_re - hp_im * hp_im;
        let hp2_im = 2.0 * hp_re * hp_im;
        let sum_re = lp2_re + hp2_re;
        let sum_im = lp2_im + hp2_im;
        let mag = (sum_re * sum_re + sum_im * sum_im).sqrt().max(1e-12);
        20.0 * mag.log10()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubDelaySpec {
    pub delay_ms: f64,
    pub sample_rate_hz: u32,
    pub polarity: Polarity,
}

impl SubDelaySpec {
    pub fn new(
        delay_ms: f64,
        sample_rate_hz: u32,
        polarity: Polarity,
    ) -> Result<Self, BassMgmtError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_sub_delay(delay_ms)?;
        Ok(Self {
            delay_ms,
            sample_rate_hz,
            polarity,
        })
    }

    pub fn exact_delay_samples(self) -> f64 {
        self.delay_ms * 0.001 * (self.sample_rate_hz as f64)
    }

    pub fn delay_samples(self) -> usize {
        self.exact_delay_samples().round().max(0.0) as usize
    }

    pub fn phase_deg_at(self, freq_hz: f64) -> f64 {
        let delay_phase = -360.0 * freq_hz * (self.delay_ms * 0.001);
        match self.polarity {
            Polarity::Normal => delay_phase,
            Polarity::Inverted => delay_phase + 180.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelRouteEntry {
    pub channel: SpeakerChannel,
    pub mode: BassChannelMode,
    pub redirect_to_sub: bool,
    pub highpass_enabled: bool,
    pub gain_db: f64,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassMgmtConfig {
    pub layout: BedLayout,
    pub sample_rate_hz: u32,
    pub crossover_hz: f64,
    pub slope: CrossoverSlope,
    pub lfe_lowpass_hz: f64,
    pub lfe_gain_preset: LfeGainPreset,
    pub sub_delay_ms: f64,
    pub sub_polarity: Polarity,
    pub channel_modes: BTreeMap<SpeakerChannel, BassChannelMode>,
}

impl BassMgmtConfig {
    pub fn default_for_layout(
        layout: BedLayout,
        sample_rate_hz: u32,
    ) -> Result<Self, BassMgmtError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut channel_modes = BTreeMap::new();
        for ch in layout.channels() {
            let mode = if ch.is_lfe() {
                BassChannelMode::LfeOnly
            } else {
                BassChannelMode::Small
            };
            channel_modes.insert(ch, mode);
        }
        Ok(Self {
            layout,
            sample_rate_hz,
            crossover_hz: 80.0,
            slope: CrossoverSlope::Lr4_24dB,
            lfe_lowpass_hz: 120.0,
            lfe_gain_preset: LfeGainPreset::Zero,
            sub_delay_ms: 0.0,
            sub_polarity: Polarity::Normal,
            channel_modes,
        })
    }

    pub fn validate(&self) -> Result<(), BassMgmtError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_cutoff(self.crossover_hz)?;
        validate_lfe_lowpass(self.lfe_lowpass_hz)?;
        validate_nyquist(self.crossover_hz, self.sample_rate_hz)?;
        validate_nyquist(self.lfe_lowpass_hz, self.sample_rate_hz)?;
        validate_gain_db(self.lfe_gain_preset.gain_db())?;
        validate_sub_delay(self.sub_delay_ms)?;
        let allowed = self.layout.channels();
        for (&ch, &mode) in &self.channel_modes {
            if !allowed.contains(&ch) {
                return Err(BassMgmtError::UnsupportedChannelForLayout {
                    layout: self.layout,
                    channel: ch,
                });
            }
            if ch.is_lfe() && mode != BassChannelMode::LfeOnly && mode != BassChannelMode::Bypass {
                return Err(BassMgmtError::LfeModeMismatch { channel: ch, mode });
            }
            if !ch.is_lfe() && mode == BassChannelMode::LfeOnly {
                return Err(BassMgmtError::LfeModeMismatch { channel: ch, mode });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassMgmtRoutingPlan {
    pub layout: BedLayout,
    pub sample_rate_hz: u32,
    pub crossover_hz: f64,
    pub slope: CrossoverSlope,
    pub lfe_lowpass_hz: f64,
    pub target_loudness_lkfs: f64,
    pub target_true_peak_dbtp: f64,
    pub lfe_headroom_db: f64,
    pub entries: BTreeMap<SpeakerChannel, ChannelRouteEntry>,
    pub sub_delay: SubDelaySpec,
    pub digest_fnv1a64: u64,
}

impl BassMgmtRoutingPlan {
    pub fn build(config: &BassMgmtConfig) -> Result<Self, BassMgmtError> {
        config.validate()?;
        let mut entries = BTreeMap::new();
        let lfe_db = config.lfe_gain_preset.gain_db();
        let lfe_lin = db_to_linear(lfe_db);
        for ch in config.layout.channels() {
            let default_mode = if ch.is_lfe() {
                BassChannelMode::LfeOnly
            } else {
                BassChannelMode::Large
            };
            let mode = *config.channel_modes.get(&ch).unwrap_or(&default_mode);
            let (redirect_to_sub, highpass_enabled, gain_db, gain_linear) = match mode {
                BassChannelMode::Large => (false, false, 0.0, 1.0),
                BassChannelMode::Small => (true, true, 0.0, 1.0),
                BassChannelMode::LfeOnly => (true, false, lfe_db, lfe_lin),
                BassChannelMode::Bypass => (false, false, 0.0, 1.0),
            };
            entries.insert(
                ch,
                ChannelRouteEntry {
                    channel: ch,
                    mode,
                    redirect_to_sub,
                    highpass_enabled,
                    gain_db,
                    gain_linear,
                },
            );
        }
        let sub_delay = SubDelaySpec::new(
            config.sub_delay_ms,
            config.sample_rate_hz,
            config.sub_polarity,
        )?;
        let lfe_headroom_db = (TARGET_TRUE_PEAK_DBTP - lfe_db).min(TARGET_TRUE_PEAK_DBTP);
        let digest_fnv1a64 = compute_plan_digest(config, &entries, sub_delay);
        Ok(Self {
            layout: config.layout,
            sample_rate_hz: config.sample_rate_hz,
            crossover_hz: config.crossover_hz,
            slope: config.slope,
            lfe_lowpass_hz: config.lfe_lowpass_hz,
            target_loudness_lkfs: TARGET_STREAM_LOUDNESS_LKFS,
            target_true_peak_dbtp: TARGET_TRUE_PEAK_DBTP,
            lfe_headroom_db,
            entries,
            sub_delay,
            digest_fnv1a64,
        })
    }

    pub fn redirected_channels(&self) -> Vec<SpeakerChannel> {
        self.entries
            .values()
            .filter(|e| e.redirect_to_sub)
            .map(|e| e.channel)
            .collect()
    }

    pub fn highpassed_channels(&self) -> Vec<SpeakerChannel> {
        self.entries
            .values()
            .filter(|e| e.highpass_enabled)
            .map(|e| e.channel)
            .collect()
    }

    pub fn estimated_rt_cost_us(&self, block_frames: u32) -> f64 {
        let active_sections = self
            .entries
            .values()
            .filter(|e| e.highpass_enabled || e.redirect_to_sub)
            .count()
            * self.slope.section_count();
        let ops = (active_sections as f64) * (block_frames as f64) * 5.0;
        ops * 0.004 + (self.sub_delay.delay_samples() > 0) as u8 as f64 * 1.5
    }

    pub fn rt_budget_limit_us(sample_rate_hz: u32, block_frames: u32) -> Option<f64> {
        match (sample_rate_hz, block_frames) {
            (48_000, 128) => Some(203.0),
            (48_000, 64) => Some(101.0),
            (96_000, 128) => Some(101.0),
            (96_000, 64) => Some(50.0),
            _ => None,
        }
    }

    pub fn fits_rt_budget(&self, block_frames: u32) -> Result<bool, BassMgmtError> {
        let limit = Self::rt_budget_limit_us(self.sample_rate_hz, block_frames)
            .ok_or(BassMgmtError::InvalidBudgetUs(block_frames as f64))?;
        Ok(self.estimated_rt_cost_us(block_frames) <= limit)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConfigChangeKind {
    CutoffChanged {
        from_hz: f64,
        to_hz: f64,
    },
    ModeChanged {
        channel: SpeakerChannel,
        from: BassChannelMode,
        to: BassChannelMode,
    },
    LfeGainChanged {
        from_db: f64,
        to_db: f64,
    },
    SubPolarityToggled {
        from: Polarity,
        to: Polarity,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigChangeEvent {
    pub seq: u64,
    pub kind: ConfigChangeKind,
    pub digest_after: u64,
}

#[derive(Debug, Clone)]
pub struct BassMgmtSession {
    config: BassMgmtConfig,
    plan: BassMgmtRoutingPlan,
    history: VecDeque<ConfigChangeEvent>,
    max_history: usize,
    next_seq: u64,
}

impl BassMgmtSession {
    pub fn new(config: BassMgmtConfig, max_history: usize) -> Result<Self, BassMgmtError> {
        if max_history == 0 {
            return Err(BassMgmtError::InvalidHistoryCapacity);
        }
        let plan = BassMgmtRoutingPlan::build(&config)?;
        Ok(Self {
            config,
            plan,
            history: VecDeque::with_capacity(max_history),
            max_history,
            next_seq: 1,
        })
    }

    pub fn plan(&self) -> &BassMgmtRoutingPlan {
        &self.plan
    }

    pub fn config(&self) -> &BassMgmtConfig {
        &self.config
    }

    pub fn history(&self) -> &VecDeque<ConfigChangeEvent> {
        &self.history
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    pub fn set_crossover_hz(&mut self, to_hz: f64) -> Result<(), BassMgmtError> {
        let from_hz = self.config.crossover_hz;
        let mut next = self.config.clone();
        next.crossover_hz = to_hz;
        let plan = BassMgmtRoutingPlan::build(&next)?;
        self.config = next;
        self.plan = plan;
        self.record_event(ConfigChangeKind::CutoffChanged { from_hz, to_hz });
        Ok(())
    }

    pub fn set_channel_mode(
        &mut self,
        channel: SpeakerChannel,
        to: BassChannelMode,
    ) -> Result<(), BassMgmtError> {
        let from = *self
            .config
            .channel_modes
            .get(&channel)
            .unwrap_or(&BassChannelMode::Large);
        let mut next = self.config.clone();
        next.channel_modes.insert(channel, to);
        let plan = BassMgmtRoutingPlan::build(&next)?;
        self.config = next;
        self.plan = plan;
        self.record_event(ConfigChangeKind::ModeChanged { channel, from, to });
        Ok(())
    }

    pub fn set_lfe_gain_preset(&mut self, preset: LfeGainPreset) -> Result<(), BassMgmtError> {
        let from_db = self.config.lfe_gain_preset.gain_db();
        let to_db = preset.gain_db();
        let mut next = self.config.clone();
        next.lfe_gain_preset = preset;
        let plan = BassMgmtRoutingPlan::build(&next)?;
        self.config = next;
        self.plan = plan;
        self.record_event(ConfigChangeKind::LfeGainChanged { from_db, to_db });
        Ok(())
    }

    pub fn toggle_sub_polarity(&mut self) -> Result<Polarity, BassMgmtError> {
        let from = self.config.sub_polarity;
        let to = from.toggled();
        let mut next = self.config.clone();
        next.sub_polarity = to;
        let plan = BassMgmtRoutingPlan::build(&next)?;
        self.config = next;
        self.plan = plan;
        self.record_event(ConfigChangeKind::SubPolarityToggled { from, to });
        Ok(to)
    }

    fn record_event(&mut self, kind: ConfigChangeKind) {
        if self.history.len() == self.max_history {
            self.history.pop_front();
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.history.push_back(ConfigChangeEvent {
            seq,
            kind,
            digest_after: self.plan.digest_fnv1a64,
        });
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), BassMgmtError> {
    if SUPPORTED_SAMPLE_RATES.contains(&sample_rate_hz) {
        Ok(())
    } else {
        Err(BassMgmtError::InvalidSampleRate(sample_rate_hz))
    }
}

fn validate_cutoff(cutoff_hz: f64) -> Result<(), BassMgmtError> {
    if cutoff_hz.is_finite() && (MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&cutoff_hz) {
        Ok(())
    } else {
        Err(BassMgmtError::InvalidCutoffHz {
            min_hz: MIN_CROSSOVER_HZ,
            max_hz: MAX_CROSSOVER_HZ,
            actual_hz: cutoff_hz,
        })
    }
}

fn validate_lfe_lowpass(cutoff_hz: f64) -> Result<(), BassMgmtError> {
    if cutoff_hz.is_finite() && (MIN_LFE_LOWPASS_HZ..=MAX_LFE_LOWPASS_HZ).contains(&cutoff_hz) {
        Ok(())
    } else {
        Err(BassMgmtError::InvalidLfeLowPassHz {
            min_hz: MIN_LFE_LOWPASS_HZ,
            max_hz: MAX_LFE_LOWPASS_HZ,
            actual_hz: cutoff_hz,
        })
    }
}

fn validate_nyquist(cutoff_hz: f64, sample_rate_hz: u32) -> Result<(), BassMgmtError> {
    let nyquist = (sample_rate_hz as f64) * 0.5;
    if cutoff_hz.is_finite() && cutoff_hz > 0.0 && cutoff_hz < nyquist {
        Ok(())
    } else {
        Err(BassMgmtError::NyquistExceeded {
            cutoff_hz,
            sample_rate_hz,
        })
    }
}

fn validate_gain_db(gain_db: f64) -> Result<(), BassMgmtError> {
    if gain_db.is_finite() && (MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        Ok(())
    } else {
        Err(BassMgmtError::InvalidGainDb(gain_db))
    }
}

fn validate_sub_delay(delay_ms: f64) -> Result<(), BassMgmtError> {
    if delay_ms.is_finite() && (MIN_SUB_DELAY_MS..=MAX_SUB_DELAY_MS).contains(&delay_ms) {
        Ok(())
    } else {
        Err(BassMgmtError::InvalidSubDelayMs(delay_ms))
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_plan_digest(
    config: &BassMgmtConfig,
    entries: &BTreeMap<SpeakerChannel, ChannelRouteEntry>,
    sub_delay: SubDelaySpec,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv1a_update(h, config.layout.label().as_bytes());
    h = fnv1a_update(h, &config.sample_rate_hz.to_le_bytes());
    h = fnv1a_update(h, &config.crossover_hz.to_bits().to_le_bytes());
    h = fnv1a_update(h, &[config.slope.order(), config.slope.db_per_octave()]);
    h = fnv1a_update(h, &config.lfe_lowpass_hz.to_bits().to_le_bytes());
    h = fnv1a_update(h, &config.lfe_gain_preset.gain_db().to_bits().to_le_bytes());
    h = fnv1a_update(h, &sub_delay.delay_ms.to_bits().to_le_bytes());
    h = fnv1a_update(h, &[u8::from(sub_delay.polarity == Polarity::Inverted)]);
    for entry in entries.values() {
        h = fnv1a_update(h, entry.channel.code().as_bytes());
        h = fnv1a_update(
            h,
            &[
                u8::from(entry.redirect_to_sub),
                u8::from(entry.highpass_enabled),
            ],
        );
        h = fnv1a_update(h, &entry.gain_db.to_bits().to_le_bytes());
    }
    h
}

#[cfg(test)]
mod tests;
