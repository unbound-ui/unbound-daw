use std::collections::{BTreeMap, BTreeSet};

const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 200.0;
const DEFAULT_CROSSOVER_HZ: f64 = 80.0;
const MIN_LFE_LPF_HZ: f64 = 60.0;
const MAX_LFE_LPF_HZ: f64 = 200.0;
const DEFAULT_LFE_LPF_HZ: f64 = 120.0;
const MIN_SEND_GAIN_DB: f64 = -96.0;
const MAX_SEND_GAIN_DB: f64 = 12.0;
const MIN_REDIRECT_GAIN_DB: f64 = -24.0;
const MAX_REDIRECT_GAIN_DB: f64 = 6.0;
const MIN_LFE_TRIM_DB: f64 = -24.0;
const MAX_LFE_TRIM_DB: f64 = 12.0;
const MIN_SUB_SUM_LIMIT_DB: f64 = -12.0;
const MAX_SUB_SUM_LIMIT_DB: f64 = 0.0;
const MAX_DELAY_MS: f64 = 50.0;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const CINEMA_LFE_OFFSET_DB: f64 = 10.0;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const SQRT_HALF: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedLayoutKind {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl BedLayoutKind {
    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn has_lfe(self) -> bool {
        !matches!(self, Self::Stereo20)
    }

    pub fn channels(self) -> &'static [SpeakerChannelId] {
        match self {
            Self::Stereo20 => &[SpeakerChannelId::L, SpeakerChannelId::R],
            Self::Surround51 => &[
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
            ],
            Self::Atmos712 => &[
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
                SpeakerChannelId::Lrs,
                SpeakerChannelId::Rrs,
                SpeakerChannelId::Ltf,
                SpeakerChannelId::Rtf,
            ],
            Self::Atmos714 => &[
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
                SpeakerChannelId::Lrs,
                SpeakerChannelId::Rrs,
                SpeakerChannelId::Ltf,
                SpeakerChannelId::Rtf,
                SpeakerChannelId::Ltr,
                SpeakerChannelId::Rtr,
            ],
            Self::Atmos914 => &[
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
                SpeakerChannelId::Lrs,
                SpeakerChannelId::Rrs,
                SpeakerChannelId::Lw,
                SpeakerChannelId::Rw,
                SpeakerChannelId::Ltf,
                SpeakerChannelId::Rtf,
                SpeakerChannelId::Ltr,
                SpeakerChannelId::Rtr,
            ],
            Self::Atmos916 => &[
                SpeakerChannelId::L,
                SpeakerChannelId::R,
                SpeakerChannelId::C,
                SpeakerChannelId::Lfe,
                SpeakerChannelId::Ls,
                SpeakerChannelId::Rs,
                SpeakerChannelId::Lrs,
                SpeakerChannelId::Rrs,
                SpeakerChannelId::Lw,
                SpeakerChannelId::Rw,
                SpeakerChannelId::Ltf,
                SpeakerChannelId::Rtf,
                SpeakerChannelId::Ltm,
                SpeakerChannelId::Rtm,
                SpeakerChannelId::Ltr,
                SpeakerChannelId::Rtr,
            ],
        }
    }

    pub fn contains(self, channel: SpeakerChannelId) -> bool {
        self.channels().contains(&channel)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Atmos712 => "全景声 7.1.2",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos914 => "全景声 9.1.4",
            Self::Atmos916 => "全景声 9.1.6",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Stereo20 => 1,
            Self::Surround51 => 2,
            Self::Atmos712 => 3,
            Self::Atmos714 => 4,
            Self::Atmos914 => 5,
            Self::Atmos916 => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerChannelId {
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

impl SpeakerChannelId {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::L => 0,
            Self::R => 1,
            Self::C => 2,
            Self::Lfe => 3,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossoverTopology {
    Butterworth12,
    Butterworth24,
    LinkwitzRiley24,
    LinkwitzRiley48,
}

impl CrossoverTopology {
    pub fn slope_db_per_octave(self) -> u8 {
        match self {
            Self::Butterworth12 => 12,
            Self::Butterworth24 => 24,
            Self::LinkwitzRiley24 => 24,
            Self::LinkwitzRiley48 => 48,
        }
    }

    pub fn filter_order(self) -> u8 {
        match self {
            Self::Butterworth12 => 2,
            Self::Butterworth24 => 4,
            Self::LinkwitzRiley24 => 4,
            Self::LinkwitzRiley48 => 8,
        }
    }

    pub fn stage_count(self) -> usize {
        match self {
            Self::Butterworth12 => 1,
            Self::Butterworth24 => 2,
            Self::LinkwitzRiley24 => 2,
            Self::LinkwitzRiley48 => 4,
        }
    }

    pub fn stage_q_factors(self) -> &'static [f64] {
        match self {
            Self::Butterworth12 => &[SQRT_HALF],
            Self::Butterworth24 => &[0.541_196_100_146_197, 1.306_562_964_876_376_6],
            Self::LinkwitzRiley24 => &[SQRT_HALF, SQRT_HALF],
            Self::LinkwitzRiley48 => &[
                0.541_196_100_146_197,
                0.541_196_100_146_197,
                1.306_562_964_876_376_6,
                1.306_562_964_876_376_6,
            ],
        }
    }

    pub fn crossover_gain_db(self) -> f64 {
        match self {
            Self::Butterworth12 | Self::Butterworth24 => -3.010_299_956_639_812,
            Self::LinkwitzRiley24 | Self::LinkwitzRiley48 => -6.020_599_913_279_624,
        }
    }

    pub fn is_phase_coherent_sum(self) -> bool {
        matches!(self, Self::LinkwitzRiley24 | Self::LinkwitzRiley48)
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Butterworth12 => 1,
            Self::Butterworth24 => 2,
            Self::LinkwitzRiley24 => 3,
            Self::LinkwitzRiley48 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerSizeMode {
    Large,
    Small,
    RedirectOnly,
}

impl SpeakerSizeMode {
    pub fn code_id(self) -> u8 {
        match self {
            Self::Large => 0,
            Self::Small => 1,
            Self::RedirectOnly => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfePlaybackGainStandard {
    Unity0Db,
    CinemaPlus10Db,
    ConsumerTrim,
}

impl LfePlaybackGainStandard {
    pub fn offset_db(self) -> f64 {
        match self {
            Self::Unity0Db | Self::ConsumerTrim => 0.0,
            Self::CinemaPlus10Db => CINEMA_LFE_OFFSET_DB,
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Unity0Db => 0,
            Self::CinemaPlus10Db => 1,
            Self::ConsumerTrim => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelLfeSendConfig {
    pub channel: SpeakerChannelId,
    pub send_enabled: bool,
    pub send_gain_db: f64,
    pub pre_fader: bool,
    pub phase_inverted: bool,
}

impl ChannelLfeSendConfig {
    pub fn disabled(channel: SpeakerChannelId) -> Self {
        Self {
            channel,
            send_enabled: false,
            send_gain_db: 0.0,
            pre_fader: false,
            phase_inverted: false,
        }
    }

    pub fn enabled(channel: SpeakerChannelId, send_gain_db: f64, pre_fader: bool) -> Self {
        Self {
            channel,
            send_enabled: true,
            send_gain_db,
            pre_fader,
            phase_inverted: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelBassMgmtPolicy {
    pub channel: SpeakerChannelId,
    pub size_mode: SpeakerSizeMode,
    pub crossover_hz: f64,
    pub redirect_gain_db: f64,
    pub delay_compensation_ms: f64,
}

impl ChannelBassMgmtPolicy {
    pub fn large(channel: SpeakerChannelId) -> Self {
        Self {
            channel,
            size_mode: SpeakerSizeMode::Large,
            crossover_hz: DEFAULT_CROSSOVER_HZ,
            redirect_gain_db: 0.0,
            delay_compensation_ms: 0.0,
        }
    }

    pub fn small(channel: SpeakerChannelId, crossover_hz: f64) -> Self {
        Self {
            channel,
            size_mode: SpeakerSizeMode::Small,
            crossover_hz,
            redirect_gain_db: 0.0,
            delay_compensation_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeBassManagementConfig {
    pub layout: BedLayoutKind,
    pub sample_rate_hz: u32,
    pub crossover_topology: CrossoverTopology,
    pub global_crossover_hz: f64,
    pub lfe_lpf_enabled: bool,
    pub lfe_lpf_hz: f64,
    pub lfe_gain_standard: LfePlaybackGainStandard,
    pub lfe_trim_db: f64,
    pub sub_sum_limit_db: f64,
    pub channel_sends: BTreeMap<SpeakerChannelId, ChannelLfeSendConfig>,
    pub channel_policies: BTreeMap<SpeakerChannelId, ChannelBassMgmtPolicy>,
    pub sub_polarity_inverted: bool,
    pub solo_lfe_only: bool,
    pub bypass_all: bool,
}

impl LfeBassManagementConfig {
    pub fn default_for_layout(layout: BedLayoutKind, sample_rate_hz: u32) -> Self {
        let mut channel_policies = BTreeMap::new();
        let mut channel_sends = BTreeMap::new();
        for &channel in layout.channels() {
            if channel.is_lfe() {
                continue;
            }
            let size_mode = if layout.has_lfe() {
                SpeakerSizeMode::Small
            } else {
                SpeakerSizeMode::Large
            };
            channel_policies.insert(
                channel,
                ChannelBassMgmtPolicy {
                    channel,
                    size_mode,
                    crossover_hz: DEFAULT_CROSSOVER_HZ,
                    redirect_gain_db: 0.0,
                    delay_compensation_ms: 0.0,
                },
            );
            channel_sends.insert(channel, ChannelLfeSendConfig::disabled(channel));
        }

        Self {
            layout,
            sample_rate_hz,
            crossover_topology: CrossoverTopology::LinkwitzRiley24,
            global_crossover_hz: DEFAULT_CROSSOVER_HZ,
            lfe_lpf_enabled: true,
            lfe_lpf_hz: DEFAULT_LFE_LPF_HZ,
            lfe_gain_standard: LfePlaybackGainStandard::Unity0Db,
            lfe_trim_db: 0.0,
            sub_sum_limit_db: 0.0,
            channel_sends,
            channel_policies,
            sub_polarity_inverted: false,
            solo_lfe_only: false,
            bypass_all: false,
        }
    }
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
pub struct ResolvedBassMgmtRoute {
    pub channel: SpeakerChannelId,
    pub main_path_active: bool,
    pub main_hpf_hz: Option<f64>,
    pub sub_redirect_linear: f64,
    pub lfe_send_linear: f64,
    pub lfe_send_pre_fader: bool,
    pub combined_sub_linear: f64,
    pub main_delay_samples: u32,
    pub sub_delay_samples: u32,
    pub group_delay_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeBassManagementPlan {
    pub layout: BedLayoutKind,
    pub sample_rate_hz: u32,
    pub crossover_topology: CrossoverTopology,
    pub routes: BTreeMap<SpeakerChannelId, ResolvedBassMgmtRoute>,
    pub lfe_direct_linear: f64,
    pub lfe_lpf_active_hz: Option<f64>,
    pub sub_polarity_sign: f64,
    pub worst_case_sub_sum_linear: f64,
    pub worst_case_sub_sum_db: f64,
    pub headroom_margin_db: f64,
    pub headroom_warning: bool,
    pub attenuation_scale_linear: f64,
    pub deterministic_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LfeBassMgmtError {
    ChannelNotInLayout {
        channel: SpeakerChannelId,
        layout: BedLayoutKind,
    },
    LfeCannotRedirectToSelf,
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    CrossoverOutOfRange {
        value_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    LfeLpfOutOfRange {
        value_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    GainOutOfRange {
        field: &'static str,
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    DelayOutOfRange {
        channel: SpeakerChannelId,
        delay_ms: f64,
        max_ms: f64,
    },
    NyquistViolation {
        freq_hz: f64,
        sample_rate_hz: u32,
    },
    StereoLayoutHasNoLfeChannel,
}

impl LfeBassMgmtError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::ChannelNotInLayout { .. } => "所选声道不属于当前环绕声床布局",
            Self::LfeCannotRedirectToSelf => "LFE 低频效果声道不可配置为自身重定向或发送源",
            Self::UnsupportedSampleRate { .. } => {
                "采样率超出支持范围（需在 44100 Hz 至 192000 Hz 之间）"
            }
            Self::NonFiniteParameter { .. } => "路由参数包含非法数值（NaN 或无穷大）",
            Self::CrossoverOutOfRange { .. } => "低频管理分频频率超出允许范围（40 Hz 至 200 Hz）",
            Self::LfeLpfOutOfRange { .. } => "LFE 低通滤波频率超出允许范围（60 Hz 至 200 Hz）",
            Self::GainOutOfRange { .. } => "增益或衰减参数超出安全范围",
            Self::DelayOutOfRange { .. } => "声道延迟补偿超出允许范围（0 ms 至 50 ms）",
            Self::NyquistViolation { .. } => "滤波频率超过当前采样率奈奎斯特安全上限",
            Self::StereoLayoutHasNoLfeChannel => "立体声 2.0 布局不包含 LFE 低频效果声道",
        }
    }
}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    let clean = sanitize_f64(db);
    if clean <= -120.0 {
        0.0
    } else {
        sanitize_f64(10.0_f64.powf(clean / 20.0))
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clean = sanitize_f64(linear).abs();
    if clean <= 1e-12 {
        -120.0
    } else {
        sanitize_f64(20.0 * clean.log10())
    }
}

pub fn biquad_lowpass_coeffs(freq_hz: f64, q: f64, sample_rate_hz: u32) -> BiquadCoeffs {
    let sr = f64::from(sample_rate_hz.max(1));
    let fc = sanitize_f64(freq_hz).clamp(1.0, 0.45 * sr);
    let safe_q = sanitize_f64(q).max(0.1);
    let omega = core::f64::consts::TAU * fc / sr;
    let sin_w = omega.sin();
    let cos_w = omega.cos();
    let alpha = sin_w / (2.0 * safe_q);
    let inv_a0 = 1.0 / (1.0 + alpha);

    BiquadCoeffs {
        b0: sanitize_f64(((1.0 - cos_w) * 0.5) * inv_a0),
        b1: sanitize_f64((1.0 - cos_w) * inv_a0),
        b2: sanitize_f64(((1.0 - cos_w) * 0.5) * inv_a0),
        a1: sanitize_f64((-2.0 * cos_w) * inv_a0),
        a2: sanitize_f64((1.0 - alpha) * inv_a0),
    }
}

pub fn biquad_highpass_coeffs(freq_hz: f64, q: f64, sample_rate_hz: u32) -> BiquadCoeffs {
    let sr = f64::from(sample_rate_hz.max(1));
    let fc = sanitize_f64(freq_hz).clamp(1.0, 0.45 * sr);
    let safe_q = sanitize_f64(q).max(0.1);
    let omega = core::f64::consts::TAU * fc / sr;
    let sin_w = omega.sin();
    let cos_w = omega.cos();
    let alpha = sin_w / (2.0 * safe_q);
    let inv_a0 = 1.0 / (1.0 + alpha);

    BiquadCoeffs {
        b0: sanitize_f64(((1.0 + cos_w) * 0.5) * inv_a0),
        b1: sanitize_f64(-(1.0 + cos_w) * inv_a0),
        b2: sanitize_f64(((1.0 + cos_w) * 0.5) * inv_a0),
        a1: sanitize_f64((-2.0 * cos_w) * inv_a0),
        a2: sanitize_f64((1.0 - alpha) * inv_a0),
    }
}

pub fn crossover_magnitude_db_at(
    freq_hz: f64,
    crossover_hz: f64,
    topology: CrossoverTopology,
    is_highpass: bool,
) -> f64 {
    let f = sanitize_f64(freq_hz).max(1e-3);
    let fc = sanitize_f64(crossover_hz).max(1e-3);
    let ratio = if is_highpass { fc / f } else { f / fc };
    let mag_sq = match topology {
        CrossoverTopology::Butterworth12 => 1.0 / (1.0 + ratio.powi(4)),
        CrossoverTopology::Butterworth24 => 1.0 / (1.0 + ratio.powi(8)),
        CrossoverTopology::LinkwitzRiley24 => {
            let bw2_sq = 1.0 / (1.0 + ratio.powi(4));
            bw2_sq * bw2_sq
        }
        CrossoverTopology::LinkwitzRiley48 => {
            let bw4_sq = 1.0 / (1.0 + ratio.powi(8));
            bw4_sq * bw4_sq
        }
    };
    linear_to_db(mag_sq.sqrt())
}

pub fn evaluate_sum_flatness_error_db(
    freq_hz: f64,
    crossover_hz: f64,
    topology: CrossoverTopology,
) -> f64 {
    let lp_db = crossover_magnitude_db_at(freq_hz, crossover_hz, topology, false);
    let hp_db = crossover_magnitude_db_at(freq_hz, crossover_hz, topology, true);
    let lp_mag = db_to_linear(lp_db);
    let hp_mag = db_to_linear(hp_db);
    let summed_mag = if topology.is_phase_coherent_sum() {
        lp_mag + hp_mag
    } else {
        (lp_mag * lp_mag + hp_mag * hp_mag).sqrt()
    };
    sanitize_f64(linear_to_db(summed_mag))
}

fn validate_finite(value: f64, field: &'static str) -> Result<f64, LfeBassMgmtError> {
    if value.is_finite() {
        Ok(sanitize_f64(value))
    } else {
        Err(LfeBassMgmtError::NonFiniteParameter { field })
    }
}

fn validate_freq(
    value_hz: f64,
    min_hz: f64,
    max_hz: f64,
    sample_rate_hz: u32,
    is_lfe_lpf: bool,
    field: &'static str,
) -> Result<f64, LfeBassMgmtError> {
    let clean = validate_finite(value_hz, field)?;
    if clean < min_hz || clean > max_hz {
        return Err(if is_lfe_lpf {
            LfeBassMgmtError::LfeLpfOutOfRange {
                value_hz: clean,
                min_hz,
                max_hz,
            }
        } else {
            LfeBassMgmtError::CrossoverOutOfRange {
                value_hz: clean,
                min_hz,
                max_hz,
            }
        });
    }
    let nyquist_guard = 0.45 * f64::from(sample_rate_hz);
    if clean >= nyquist_guard {
        return Err(LfeBassMgmtError::NyquistViolation {
            freq_hz: clean,
            sample_rate_hz,
        });
    }
    Ok(clean)
}

fn validate_gain(
    value_db: f64,
    min_db: f64,
    max_db: f64,
    field: &'static str,
) -> Result<f64, LfeBassMgmtError> {
    let clean = validate_finite(value_db, field)?;
    if clean < min_db || clean > max_db {
        return Err(LfeBassMgmtError::GainOutOfRange {
            field,
            value_db: clean,
            min_db,
            max_db,
        });
    }
    Ok(clean)
}

fn estimate_group_delay_ms(crossover_hz: f64, topology: CrossoverTopology) -> f64 {
    let fc = sanitize_f64(crossover_hz).max(MIN_CROSSOVER_HZ);
    let order = f64::from(topology.filter_order());
    let delay_sec = (order * 0.18) / fc;
    sanitize_f64(delay_sec * 1000.0)
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    fnv1a_update_bytes(hash, &sanitize_f64(value).to_bits().to_le_bytes());
}

fn compute_plan_fingerprint(
    config: &LfeBassManagementConfig,
    routes: &BTreeMap<SpeakerChannelId, ResolvedBassMgmtRoute>,
    lfe_direct_linear: f64,
    sub_polarity_sign: f64,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, &[config.layout.code_id()]);
    fnv1a_update_bytes(&mut hash, &config.sample_rate_hz.to_le_bytes());
    fnv1a_update_bytes(&mut hash, &[config.crossover_topology.code_id()]);
    fnv1a_update_f64(&mut hash, config.global_crossover_hz);
    fnv1a_update_bytes(&mut hash, &[u8::from(config.lfe_lpf_enabled)]);
    fnv1a_update_f64(&mut hash, config.lfe_lpf_hz);
    fnv1a_update_bytes(&mut hash, &[config.lfe_gain_standard.code_id()]);
    fnv1a_update_f64(&mut hash, config.lfe_trim_db);
    fnv1a_update_f64(&mut hash, config.sub_sum_limit_db);
    fnv1a_update_bytes(&mut hash, &[u8::from(config.sub_polarity_inverted)]);
    fnv1a_update_bytes(&mut hash, &[u8::from(config.solo_lfe_only)]);
    fnv1a_update_bytes(&mut hash, &[u8::from(config.bypass_all)]);
    fnv1a_update_f64(&mut hash, lfe_direct_linear);
    fnv1a_update_f64(&mut hash, sub_polarity_sign);
    for (channel, route) in routes {
        fnv1a_update_bytes(&mut hash, &[channel.code_id()]);
        fnv1a_update_bytes(&mut hash, &[u8::from(route.main_path_active)]);
        match route.main_hpf_hz {
            Some(hz) => {
                fnv1a_update_bytes(&mut hash, &[1]);
                fnv1a_update_f64(&mut hash, hz);
            }
            None => fnv1a_update_bytes(&mut hash, &[0]),
        }
        fnv1a_update_f64(&mut hash, route.sub_redirect_linear);
        fnv1a_update_f64(&mut hash, route.lfe_send_linear);
        fnv1a_update_bytes(&mut hash, &[u8::from(route.lfe_send_pre_fader)]);
        fnv1a_update_f64(&mut hash, route.combined_sub_linear);
        fnv1a_update_bytes(&mut hash, &route.main_delay_samples.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &route.sub_delay_samples.to_le_bytes());
    }
    hash
}

pub fn build_lfe_bass_management_plan(
    config: &LfeBassManagementConfig,
) -> Result<LfeBassManagementPlan, LfeBassMgmtError> {
    if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(LfeBassMgmtError::UnsupportedSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }

    let global_fc = validate_freq(
        config.global_crossover_hz,
        MIN_CROSSOVER_HZ,
        MAX_CROSSOVER_HZ,
        config.sample_rate_hz,
        false,
        "global_crossover_hz",
    )?;

    let lfe_lpf_hz = validate_freq(
        config.lfe_lpf_hz,
        MIN_LFE_LPF_HZ,
        MAX_LFE_LPF_HZ,
        config.sample_rate_hz,
        true,
        "lfe_lpf_hz",
    )?;

    let lfe_trim_db = validate_gain(
        config.lfe_trim_db,
        MIN_LFE_TRIM_DB,
        MAX_LFE_TRIM_DB,
        "lfe_trim_db",
    )?;

    let sub_sum_limit_db = validate_gain(
        config.sub_sum_limit_db,
        MIN_SUB_SUM_LIMIT_DB,
        MAX_SUB_SUM_LIMIT_DB,
        "sub_sum_limit_db",
    )?;

    if !config.layout.has_lfe() {
        let has_active_send = config.channel_sends.values().any(|s| s.send_enabled);
        let has_redirect_policy = config
            .channel_policies
            .values()
            .any(|p| !matches!(p.size_mode, SpeakerSizeMode::Large));
        if has_active_send || has_redirect_policy || config.solo_lfe_only {
            return Err(LfeBassMgmtError::StereoLayoutHasNoLfeChannel);
        }
    }

    for (&channel, send) in &config.channel_sends {
        if channel.is_lfe() || send.channel.is_lfe() {
            return Err(LfeBassMgmtError::LfeCannotRedirectToSelf);
        }
        if !config.layout.contains(channel) || !config.layout.contains(send.channel) {
            return Err(LfeBassMgmtError::ChannelNotInLayout {
                channel,
                layout: config.layout,
            });
        }
        validate_gain(
            send.send_gain_db,
            MIN_SEND_GAIN_DB,
            MAX_SEND_GAIN_DB,
            "send_gain_db",
        )?;
    }

    for (&channel, policy) in &config.channel_policies {
        if channel.is_lfe() || policy.channel.is_lfe() {
            return Err(LfeBassMgmtError::LfeCannotRedirectToSelf);
        }
        if !config.layout.contains(channel) || !config.layout.contains(policy.channel) {
            return Err(LfeBassMgmtError::ChannelNotInLayout {
                channel,
                layout: config.layout,
            });
        }
        validate_freq(
            policy.crossover_hz,
            MIN_CROSSOVER_HZ,
            MAX_CROSSOVER_HZ,
            config.sample_rate_hz,
            false,
            "channel_crossover_hz",
        )?;
        validate_gain(
            policy.redirect_gain_db,
            MIN_REDIRECT_GAIN_DB,
            MAX_REDIRECT_GAIN_DB,
            "redirect_gain_db",
        )?;
        let delay_ms = validate_finite(policy.delay_compensation_ms, "delay_compensation_ms")?;
        if delay_ms < 0.0 || delay_ms > MAX_DELAY_MS {
            return Err(LfeBassMgmtError::DelayOutOfRange {
                channel,
                delay_ms,
                max_ms: MAX_DELAY_MS,
            });
        }
    }

    let sub_polarity_sign = if config.sub_polarity_inverted {
        -1.0
    } else {
        1.0
    };

    let lfe_direct_linear = if !config.layout.has_lfe() || config.bypass_all {
        if config.layout.has_lfe() { 1.0 } else { 0.0 }
    } else {
        let total_lfe_db = config.lfe_gain_standard.offset_db() + lfe_trim_db;
        sanitize_f64(db_to_linear(total_lfe_db) * sub_polarity_sign)
    };

    let lfe_lpf_active_hz =
        if config.layout.has_lfe() && config.lfe_lpf_enabled && !config.bypass_all {
            Some(lfe_lpf_hz)
        } else {
            None
        };

    let mut routes = BTreeMap::new();
    let mut worst_case_sum_abs = lfe_direct_linear.abs();

    for &channel in config.layout.channels() {
        if channel.is_lfe() {
            continue;
        }

        let policy = config
            .channel_policies
            .get(&channel)
            .copied()
            .unwrap_or_else(|| ChannelBassMgmtPolicy {
                channel,
                size_mode: if config.layout.has_lfe() {
                    SpeakerSizeMode::Small
                } else {
                    SpeakerSizeMode::Large
                },
                crossover_hz: global_fc,
                redirect_gain_db: 0.0,
                delay_compensation_ms: 0.0,
            });

        let send = config
            .channel_sends
            .get(&channel)
            .copied()
            .unwrap_or_else(|| ChannelLfeSendConfig::disabled(channel));

        let route = if config.bypass_all {
            ResolvedBassMgmtRoute {
                channel,
                main_path_active: !config.solo_lfe_only,
                main_hpf_hz: None,
                sub_redirect_linear: 0.0,
                lfe_send_linear: 0.0,
                lfe_send_pre_fader: send.pre_fader,
                combined_sub_linear: 0.0,
                main_delay_samples: 0,
                sub_delay_samples: 0,
                group_delay_ms: 0.0,
            }
        } else {
            let effective_fc = if policy.crossover_hz > 0.0 {
                policy.crossover_hz
            } else {
                global_fc
            };
            let main_delay_samples = ((policy.delay_compensation_ms / 1000.0)
                * f64::from(config.sample_rate_hz))
            .round()
            .max(0.0) as u32;
            let (main_path_active, main_hpf_hz, sub_redirect_linear, group_delay_ms) =
                match policy.size_mode {
                    SpeakerSizeMode::Large => (!config.solo_lfe_only, None, 0.0, 0.0),
                    SpeakerSizeMode::Small => (
                        !config.solo_lfe_only,
                        Some(effective_fc),
                        db_to_linear(policy.redirect_gain_db),
                        estimate_group_delay_ms(effective_fc, config.crossover_topology),
                    ),
                    SpeakerSizeMode::RedirectOnly => (
                        false,
                        None,
                        db_to_linear(policy.redirect_gain_db),
                        estimate_group_delay_ms(effective_fc, config.crossover_topology),
                    ),
                };

            let send_sign = if send.phase_inverted { -1.0 } else { 1.0 };
            let lfe_send_linear = if send.send_enabled {
                sanitize_f64(db_to_linear(send.send_gain_db) * send_sign)
            } else {
                0.0
            };

            let combined_sub_linear =
                sanitize_f64((sub_redirect_linear + lfe_send_linear) * sub_polarity_sign);
            let sub_delay_samples = if combined_sub_linear.abs() > 0.0 {
                main_delay_samples
            } else {
                0
            };

            ResolvedBassMgmtRoute {
                channel,
                main_path_active,
                main_hpf_hz,
                sub_redirect_linear,
                lfe_send_linear,
                lfe_send_pre_fader: send.pre_fader,
                combined_sub_linear,
                main_delay_samples,
                sub_delay_samples,
                group_delay_ms,
            }
        };

        worst_case_sum_abs = sanitize_f64(worst_case_sum_abs + route.combined_sub_linear.abs());
        routes.insert(channel, route);
    }

    let worst_case_sub_sum_db = linear_to_db(worst_case_sum_abs);
    let headroom_margin_db = sanitize_f64(sub_sum_limit_db - worst_case_sub_sum_db);
    let headroom_warning = worst_case_sum_abs > db_to_linear(sub_sum_limit_db);
    let attenuation_scale_linear = if headroom_warning && worst_case_sum_abs > 0.0 {
        sanitize_f64(db_to_linear(sub_sum_limit_db) / worst_case_sum_abs)
    } else {
        1.0
    };

    let deterministic_fingerprint =
        compute_plan_fingerprint(config, &routes, lfe_direct_linear, sub_polarity_sign);

    Ok(LfeBassManagementPlan {
        layout: config.layout,
        sample_rate_hz: config.sample_rate_hz,
        crossover_topology: config.crossover_topology,
        routes,
        lfe_direct_linear,
        lfe_lpf_active_hz,
        sub_polarity_sign,
        worst_case_sub_sum_linear: worst_case_sum_abs,
        worst_case_sub_sum_db,
        headroom_margin_db,
        headroom_warning,
        attenuation_scale_linear,
        deterministic_fingerprint,
    })
}

pub fn audit_bass_management_config(config: &LfeBassManagementConfig) -> BTreeSet<String> {
    let mut warnings = BTreeSet::new();
    if config.layout.has_lfe() && !config.lfe_lpf_enabled {
        warnings
            .insert("已关闭 LFE 低通滤波器，可能导致高于 120 Hz 的高频泄漏至超低音".to_string());
    }
    if matches!(
        config.lfe_gain_standard,
        LfePlaybackGainStandard::CinemaPlus10Db
    ) {
        warnings.insert("已启用影院 +10 dB LFE 回放增益，请确认监听端未重复叠加增益".to_string());
    }
    if !config.crossover_topology.is_phase_coherent_sum() {
        warnings.insert(
            "当前分频拓扑在分频点不具备严格同相叠加特性，建议优先使用 Linkwitz-Riley 24 dB/oct"
                .to_string(),
        );
    }
    if let Ok(plan) = build_lfe_bass_management_plan(config)
        && plan.headroom_warning
    {
        warnings.insert(
            "最坏情况超低音叠加电平超出余量上限，建议启用自动衰减或下调发送增益".to_string(),
        );
    }
    warnings
}

#[cfg(test)]
mod tests;
