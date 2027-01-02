use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 22_050.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_XOVER_HZ: f64 = 30.0;
const MAX_XOVER_HZ: f64 = 250.0;
const MIN_LFE_LPF_HZ: f64 = 60.0;
const MAX_LFE_LPF_HZ: f64 = 150.0;
const MIN_SUBSONIC_HPF_HZ: f64 = 10.0;
const MAX_SUBSONIC_HPF_HZ: f64 = 35.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 18.0;
const MAX_DELAY_MS: f64 = 50.0;
const DENORMAL_FLUSH_EPS: f64 = 1.0e-20;
const SPEED_OF_SOUND_MPS: f64 = 343.2;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurroundLayout {
    Stereo20,
    Surround21,
    Surround51,
    Surround71,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedChannelId {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerBassClass {
    FullRange,
    SmallManaged,
    LfeDedicated,
    HeightManaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossoverTopology {
    LinkwitzRiley2,
    LinkwitzRiley4,
    LinkwitzRiley8,
    Butterworth2,
    Butterworth4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfeStandard {
    DolbyAtmosHome,
    DolbyCinemaSmpteRp200,
    ItuRBs775Broadcast,
    StudioNearfieldFlat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubwooferBusId {
    SubPrimary,
    SubFrontLeft,
    SubFrontRight,
    SubRearLeft,
    SubRearRight,
    SubLfeDedicated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubwooferArrayTopology {
    MonoSingle,
    DualStereo,
    QuadCorner,
    DualFrontPlusDedicatedLfe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SummingLaw {
    VoltageLinear,
    EqualPowerRms,
    UnityDirect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BassManagementError {
    NonFiniteValue {
        field_zh: &'static str,
    },
    InvalidSampleRate {
        rate_millihz: i64,
    },
    InvalidCutoffFrequency {
        field_zh: &'static str,
        cutoff_millihz: i64,
        min_hz: u32,
        max_hz: u32,
    },
    SubsonicAboveLfeCutoff {
        subsonic_millihz: i64,
        lfe_lpf_millihz: i64,
    },
    OutOfRangeGainDb {
        field_zh: &'static str,
        gain_millidb: i64,
    },
    InvalidDelayMs {
        delay_micros: i64,
    },
    InvalidPhaseDegrees {
        phase_millideg: i64,
    },
    ChannelNotInLayout {
        channel_zh: &'static str,
        layout_zh: &'static str,
    },
    EmptyActiveSubwoofers,
    UnstableFilterCoefficients {
        stage_index: usize,
    },
}

impl BassManagementError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteValue { field_zh } => {
                format!("参数「{}」包含非法非有限数值（NaN 或无穷大）", field_zh)
            }
            Self::InvalidSampleRate { rate_millihz } => {
                format!(
                    "采样率 {:.3} Hz 超出有效范围（22050.0 至 384000.0 Hz）",
                    (*rate_millihz as f64) / 1000.0
                )
            }
            Self::InvalidCutoffFrequency {
                field_zh,
                cutoff_millihz,
                min_hz,
                max_hz,
            } => {
                format!(
                    "分频或截止频率「{}」为 {:.3} Hz，超出允许范围（{} 至 {} Hz 或高于奈奎斯特安全上限）",
                    field_zh,
                    (*cutoff_millihz as f64) / 1000.0,
                    min_hz,
                    max_hz
                )
            }
            Self::SubsonicAboveLfeCutoff {
                subsonic_millihz,
                lfe_lpf_millihz,
            } => {
                format!(
                    "亚音速高通截止频率 {:.3} Hz 必须低于 LFE 低通截止频率 {:.3} Hz",
                    (*subsonic_millihz as f64) / 1000.0,
                    (*lfe_lpf_millihz as f64) / 1000.0
                )
            }
            Self::OutOfRangeGainDb {
                field_zh,
                gain_millidb,
            } => {
                format!(
                    "增益参数「{}」为 {:.3} dB，超出允许范围（-24.0 至 +18.0 dB）",
                    field_zh,
                    (*gain_millidb as f64) / 1000.0
                )
            }
            Self::InvalidDelayMs { delay_micros } => {
                format!(
                    "超低音时间对齐延迟 {:.3} ms 超出允许范围（0.0 至 50.0 ms）",
                    (*delay_micros as f64) / 1000.0
                )
            }
            Self::InvalidPhaseDegrees { phase_millideg } => {
                format!(
                    "超低音全通相位微调 {:.3} 度超出允许范围（-180.0 至 +180.0 度）",
                    (*phase_millideg as f64) / 1000.0
                )
            }
            Self::ChannelNotInLayout {
                channel_zh,
                layout_zh,
            } => {
                format!(
                    "声道「{}」不属于当前环绕声布局「{}」",
                    channel_zh, layout_zh
                )
            }
            Self::EmptyActiveSubwoofers => {
                String::from("当前低音管理配置未启用任何有效超低音输出总线")
            }
            Self::UnstableFilterCoefficients { stage_index } => {
                format!(
                    "第 {} 级双二阶滤波器系数未通过朱里稳定性校验，存在发散风险",
                    stage_index + 1
                )
            }
        }
    }
}

impl fmt::Display for BassManagementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for BassManagementError {}

pub fn layout_name_zh(layout: SurroundLayout) -> &'static str {
    match layout {
        SurroundLayout::Stereo20 => "立体声 2.0",
        SurroundLayout::Surround21 => "立体声加超低音 2.1",
        SurroundLayout::Surround51 => "环绕声 5.1",
        SurroundLayout::Surround71 => "环绕声 7.1",
        SurroundLayout::Atmos712 => "全景声 7.1.2",
        SurroundLayout::Atmos714 => "全景声 7.1.4",
        SurroundLayout::Atmos914 => "全景声 9.1.4",
        SurroundLayout::Atmos916 => "全景声 9.1.6",
    }
}

pub fn channel_name_zh(channel: BedChannelId) -> &'static str {
    match channel {
        BedChannelId::L => "左主声道 (L)",
        BedChannelId::R => "右主声道 (R)",
        BedChannelId::C => "中置声道 (C)",
        BedChannelId::Lfe => "低频效果声道 (LFE)",
        BedChannelId::Ls => "左环绕声道 (Ls)",
        BedChannelId::Rs => "右环绕声道 (Rs)",
        BedChannelId::Lrs => "左后环绕声道 (Lrs)",
        BedChannelId::Rrs => "右后环绕声道 (Rrs)",
        BedChannelId::Lw => "左宽声道 (Lw)",
        BedChannelId::Rw => "右宽声道 (Rw)",
        BedChannelId::Ltf => "左前顶置声道 (Ltf)",
        BedChannelId::Rtf => "右前顶置声道 (Rtf)",
        BedChannelId::Ltm => "左中顶置声道 (Ltm)",
        BedChannelId::Rtm => "右中顶置声道 (Rtm)",
        BedChannelId::Ltr => "左后顶置声道 (Ltr)",
        BedChannelId::Rtr => "右后顶置声道 (Rtr)",
    }
}

pub fn subwoofer_bus_name_zh(bus: SubwooferBusId) -> &'static str {
    match bus {
        SubwooferBusId::SubPrimary => "主超低音总线",
        SubwooferBusId::SubFrontLeft => "左前超低音总线",
        SubwooferBusId::SubFrontRight => "右前超低音总线",
        SubwooferBusId::SubRearLeft => "左后超低音总线",
        SubwooferBusId::SubRearRight => "右后超低音总线",
        SubwooferBusId::SubLfeDedicated => "专用 LFE 超低音总线",
    }
}

pub fn layout_channels(layout: SurroundLayout) -> Vec<BedChannelId> {
    match layout {
        SurroundLayout::Stereo20 => vec![BedChannelId::L, BedChannelId::R],
        SurroundLayout::Surround21 => vec![BedChannelId::L, BedChannelId::R, BedChannelId::Lfe],
        SurroundLayout::Surround51 => vec![
            BedChannelId::L,
            BedChannelId::R,
            BedChannelId::C,
            BedChannelId::Lfe,
            BedChannelId::Ls,
            BedChannelId::Rs,
        ],
        SurroundLayout::Surround71 => vec![
            BedChannelId::L,
            BedChannelId::R,
            BedChannelId::C,
            BedChannelId::Lfe,
            BedChannelId::Ls,
            BedChannelId::Rs,
            BedChannelId::Lrs,
            BedChannelId::Rrs,
        ],
        SurroundLayout::Atmos712 => vec![
            BedChannelId::L,
            BedChannelId::R,
            BedChannelId::C,
            BedChannelId::Lfe,
            BedChannelId::Ls,
            BedChannelId::Rs,
            BedChannelId::Lrs,
            BedChannelId::Rrs,
            BedChannelId::Ltm,
            BedChannelId::Rtm,
        ],
        SurroundLayout::Atmos714 => vec![
            BedChannelId::L,
            BedChannelId::R,
            BedChannelId::C,
            BedChannelId::Lfe,
            BedChannelId::Ls,
            BedChannelId::Rs,
            BedChannelId::Lrs,
            BedChannelId::Rrs,
            BedChannelId::Ltf,
            BedChannelId::Rtf,
            BedChannelId::Ltr,
            BedChannelId::Rtr,
        ],
        SurroundLayout::Atmos914 => vec![
            BedChannelId::L,
            BedChannelId::R,
            BedChannelId::C,
            BedChannelId::Lfe,
            BedChannelId::Ls,
            BedChannelId::Rs,
            BedChannelId::Lrs,
            BedChannelId::Rrs,
            BedChannelId::Lw,
            BedChannelId::Rw,
            BedChannelId::Ltf,
            BedChannelId::Rtf,
            BedChannelId::Ltr,
            BedChannelId::Rtr,
        ],
        SurroundLayout::Atmos916 => vec![
            BedChannelId::L,
            BedChannelId::R,
            BedChannelId::C,
            BedChannelId::Lfe,
            BedChannelId::Ls,
            BedChannelId::Rs,
            BedChannelId::Lrs,
            BedChannelId::Rrs,
            BedChannelId::Lw,
            BedChannelId::Rw,
            BedChannelId::Ltf,
            BedChannelId::Rtf,
            BedChannelId::Ltm,
            BedChannelId::Rtm,
            BedChannelId::Ltr,
            BedChannelId::Rtr,
        ],
    }
}

pub fn default_bass_class(channel: BedChannelId) -> SpeakerBassClass {
    match channel {
        BedChannelId::Lfe => SpeakerBassClass::LfeDedicated,
        BedChannelId::Ltf
        | BedChannelId::Rtf
        | BedChannelId::Ltm
        | BedChannelId::Rtm
        | BedChannelId::Ltr
        | BedChannelId::Rtr => SpeakerBassClass::HeightManaged,
        _ => SpeakerBassClass::SmallManaged,
    }
}

pub fn active_subwoofer_buses(topology: SubwooferArrayTopology) -> Vec<SubwooferBusId> {
    match topology {
        SubwooferArrayTopology::MonoSingle => vec![SubwooferBusId::SubPrimary],
        SubwooferArrayTopology::DualStereo => {
            vec![SubwooferBusId::SubFrontLeft, SubwooferBusId::SubFrontRight]
        }
        SubwooferArrayTopology::QuadCorner => vec![
            SubwooferBusId::SubFrontLeft,
            SubwooferBusId::SubFrontRight,
            SubwooferBusId::SubRearLeft,
            SubwooferBusId::SubRearRight,
        ],
        SubwooferArrayTopology::DualFrontPlusDedicatedLfe => vec![
            SubwooferBusId::SubFrontLeft,
            SubwooferBusId::SubFrontRight,
            SubwooferBusId::SubLfeDedicated,
        ],
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= DENORMAL_FLUSH_EPS {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}

pub fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_EPS {
        0.0
    } else {
        value
    }
}

fn check_finite(value: f64, field_zh: &'static str) -> Result<f64, BassManagementError> {
    if value.is_finite() {
        Ok(if value == 0.0 { 0.0 } else { value })
    } else {
        Err(BassManagementError::NonFiniteValue { field_zh })
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, BassManagementError> {
    let sr = check_finite(sample_rate_hz, "采样率")?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
        return Err(BassManagementError::InvalidSampleRate {
            rate_millihz: (sr * 1000.0).round() as i64,
        });
    }
    Ok(sr)
}

fn validate_cutoff(
    cutoff_hz: f64,
    sample_rate_hz: f64,
    min_hz: f64,
    max_hz: f64,
    field_zh: &'static str,
) -> Result<f64, BassManagementError> {
    let fc = check_finite(cutoff_hz, field_zh)?;
    let nyquist_cap = sample_rate_hz * 0.45;
    if fc < min_hz || fc > max_hz || fc >= nyquist_cap {
        return Err(BassManagementError::InvalidCutoffFrequency {
            field_zh,
            cutoff_millihz: (fc * 1000.0).round() as i64,
            min_hz: min_hz as u32,
            max_hz: max_hz as u32,
        });
    }
    Ok(fc)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_stable(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
            && self.a2.abs() < 1.0
            && self.a1.abs() < 1.0 + self.a2
    }

    pub fn complex_response(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * freq_hz / sample_rate_hz;
        let c1 = w.cos();
        let s1 = -w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = -(2.0 * w).sin();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq < DENORMAL_FLUSH_EPS {
            return (0.0, 0.0);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        (re, im)
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.complex_response(freq_hz, sample_rate_hz);
        linear_to_db((re * re + im * im).sqrt())
    }
}

pub fn design_lowpass_biquad(
    cutoff_hz: f64,
    q: f64,
    sample_rate_hz: f64,
) -> Result<BiquadCoeffs, BassManagementError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let fc = check_finite(cutoff_hz, "低通截止频率")?;
    let q_val = check_finite(q, "品质因数 Q")?;
    if fc <= 0.0 || fc >= sr * 0.49 || q_val <= 0.0 {
        return Err(BassManagementError::InvalidCutoffFrequency {
            field_zh: "低通截止频率",
            cutoff_millihz: (fc * 1000.0).round() as i64,
            min_hz: 1,
            max_hz: (sr * 0.45) as u32,
        });
    }
    let w0 = 2.0 * PI * fc / sr;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * q_val);
    let a0 = 1.0 + alpha;
    let coeffs = BiquadCoeffs {
        b0: ((1.0 - cos_w0) * 0.5) / a0,
        b1: (1.0 - cos_w0) / a0,
        b2: ((1.0 - cos_w0) * 0.5) / a0,
        a1: (-2.0 * cos_w0) / a0,
        a2: (1.0 - alpha) / a0,
    };
    if !coeffs.is_stable() {
        return Err(BassManagementError::UnstableFilterCoefficients { stage_index: 0 });
    }
    Ok(coeffs)
}

pub fn design_highpass_biquad(
    cutoff_hz: f64,
    q: f64,
    sample_rate_hz: f64,
) -> Result<BiquadCoeffs, BassManagementError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let fc = check_finite(cutoff_hz, "高通截止频率")?;
    let q_val = check_finite(q, "品质因数 Q")?;
    if fc <= 0.0 || fc >= sr * 0.49 || q_val <= 0.0 {
        return Err(BassManagementError::InvalidCutoffFrequency {
            field_zh: "高通截止频率",
            cutoff_millihz: (fc * 1000.0).round() as i64,
            min_hz: 1,
            max_hz: (sr * 0.45) as u32,
        });
    }
    let w0 = 2.0 * PI * fc / sr;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * q_val);
    let a0 = 1.0 + alpha;
    let coeffs = BiquadCoeffs {
        b0: ((1.0 + cos_w0) * 0.5) / a0,
        b1: (-(1.0 + cos_w0)) / a0,
        b2: ((1.0 + cos_w0) * 0.5) / a0,
        a1: (-2.0 * cos_w0) / a0,
        a2: (1.0 - alpha) / a0,
    };
    if !coeffs.is_stable() {
        return Err(BassManagementError::UnstableFilterCoefficients { stage_index: 0 });
    }
    Ok(coeffs)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let x = flush_denormal(input);
        let y = flush_denormal(coeffs.b0 * x + self.z1);
        self.z1 = flush_denormal(coeffs.b1 * x - coeffs.a1 * y + self.z2);
        self.z2 = flush_denormal(coeffs.b2 * x - coeffs.a2 * y);
        y
    }
}

impl Default for BiquadState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BiquadCascade {
    pub stages: Vec<BiquadCoeffs>,
}

impl BiquadCascade {
    pub fn new(stages: Vec<BiquadCoeffs>) -> Result<Self, BassManagementError> {
        for (idx, stage) in stages.iter().enumerate() {
            if !stage.is_stable() {
                return Err(BassManagementError::UnstableFilterCoefficients { stage_index: idx });
            }
        }
        Ok(Self { stages })
    }

    pub fn complex_response(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let mut re = 1.0;
        let mut im = 0.0;
        for stage in &self.stages {
            let (sre, sim) = stage.complex_response(freq_hz, sample_rate_hz);
            let next_re = re * sre - im * sim;
            let next_im = re * sim + im * sre;
            re = next_re;
            im = next_im;
        }
        (re, im)
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.complex_response(freq_hz, sample_rate_hz);
        linear_to_db((re * re + im * im).sqrt())
    }

    pub fn phase_rad_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.complex_response(freq_hz, sample_rate_hz);
        im.atan2(re)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossoverPair {
    pub topology: CrossoverTopology,
    pub cutoff_hz: f64,
    pub sample_rate_hz: f64,
    pub lowpass: BiquadCascade,
    pub highpass: BiquadCascade,
    pub invert_lowpass_polarity: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverSumEvaluation {
    pub freq_hz: f64,
    pub lowpass_db: f64,
    pub highpass_db: f64,
    pub combined_sum_db: f64,
    pub phase_diff_deg: f64,
}

impl CrossoverPair {
    pub fn evaluate_at(&self, freq_hz: f64) -> CrossoverSumEvaluation {
        let (mut lre, mut lim) = self.lowpass.complex_response(freq_hz, self.sample_rate_hz);
        if self.invert_lowpass_polarity {
            lre = -lre;
            lim = -lim;
        }
        let (hre, him) = self.highpass.complex_response(freq_hz, self.sample_rate_hz);
        let lp_mag = (lre * lre + lim * lim).sqrt();
        let hp_mag = (hre * hre + him * him).sqrt();
        let sum_re = lre + hre;
        let sum_im = lim + him;
        let sum_mag = (sum_re * sum_re + sum_im * sum_im).sqrt();
        let mut phase_diff = (him.atan2(hre) - lim.atan2(lre)) * (180.0 / PI);
        while phase_diff > 180.0 {
            phase_diff -= 360.0;
        }
        while phase_diff < -180.0 {
            phase_diff += 360.0;
        }
        CrossoverSumEvaluation {
            freq_hz,
            lowpass_db: linear_to_db(lp_mag),
            highpass_db: linear_to_db(hp_mag),
            combined_sum_db: linear_to_db(sum_mag),
            phase_diff_deg: phase_diff,
        }
    }
}

fn topology_stage_qs(topology: CrossoverTopology) -> Vec<f64> {
    let sqrt_half = 0.5_f64.sqrt();
    match topology {
        CrossoverTopology::LinkwitzRiley2 => vec![0.5],
        CrossoverTopology::LinkwitzRiley4 => vec![sqrt_half, sqrt_half],
        CrossoverTopology::LinkwitzRiley8 => {
            let q1 = 1.0 / (2.0 * (PI / 8.0).cos());
            let q2 = 1.0 / (2.0 * (3.0 * PI / 8.0).cos());
            vec![q1, q2, q1, q2]
        }
        CrossoverTopology::Butterworth2 => vec![sqrt_half],
        CrossoverTopology::Butterworth4 => {
            let q1 = 1.0 / (2.0 * (PI / 8.0).cos());
            let q2 = 1.0 / (2.0 * (3.0 * PI / 8.0).cos());
            vec![q1, q2]
        }
    }
}

pub fn design_crossover_pair(
    topology: CrossoverTopology,
    cutoff_hz: f64,
    sample_rate_hz: f64,
) -> Result<CrossoverPair, BassManagementError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let fc = validate_cutoff(cutoff_hz, sr, MIN_XOVER_HZ, MAX_XOVER_HZ, "低音管理分频点")?;
    let qs = topology_stage_qs(topology);
    let mut lp_stages = Vec::with_capacity(qs.len());
    let mut hp_stages = Vec::with_capacity(qs.len());
    for q in qs {
        lp_stages.push(design_lowpass_biquad(fc, q, sr)?);
        hp_stages.push(design_highpass_biquad(fc, q, sr)?);
    }
    Ok(CrossoverPair {
        topology,
        cutoff_hz: fc,
        sample_rate_hz: sr,
        lowpass: BiquadCascade::new(lp_stages)?,
        highpass: BiquadCascade::new(hp_stages)?,
        invert_lowpass_polarity: matches!(topology, CrossoverTopology::LinkwitzRiley2),
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfeChannelConfig {
    pub standard: LfeStandard,
    pub lfe_lpf_hz: f64,
    pub subsonic_hpf_hz: f64,
    pub in_band_gain_db: f64,
    pub lfe_trim_db: f64,
    pub enable_lfe_to_sub: bool,
    pub polarity_inverted: bool,
}

impl LfeChannelConfig {
    pub fn for_standard(standard: LfeStandard) -> Self {
        match standard {
            LfeStandard::DolbyAtmosHome => Self {
                standard,
                lfe_lpf_hz: 120.0,
                subsonic_hpf_hz: 20.0,
                in_band_gain_db: 10.0,
                lfe_trim_db: 0.0,
                enable_lfe_to_sub: true,
                polarity_inverted: false,
            },
            LfeStandard::DolbyCinemaSmpteRp200 => Self {
                standard,
                lfe_lpf_hz: 120.0,
                subsonic_hpf_hz: 18.0,
                in_band_gain_db: 10.0,
                lfe_trim_db: 0.0,
                enable_lfe_to_sub: true,
                polarity_inverted: false,
            },
            LfeStandard::ItuRBs775Broadcast => Self {
                standard,
                lfe_lpf_hz: 120.0,
                subsonic_hpf_hz: 22.0,
                in_band_gain_db: 10.0,
                lfe_trim_db: 0.0,
                enable_lfe_to_sub: true,
                polarity_inverted: false,
            },
            LfeStandard::StudioNearfieldFlat => Self {
                standard,
                lfe_lpf_hz: 100.0,
                subsonic_hpf_hz: 25.0,
                in_band_gain_db: 0.0,
                lfe_trim_db: 0.0,
                enable_lfe_to_sub: true,
                polarity_inverted: false,
            },
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), BassManagementError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let lpf = validate_cutoff(
            self.lfe_lpf_hz,
            sr,
            MIN_LFE_LPF_HZ,
            MAX_LFE_LPF_HZ,
            "LFE 低通截止频率",
        )?;
        let hpf = validate_cutoff(
            self.subsonic_hpf_hz,
            sr,
            MIN_SUBSONIC_HPF_HZ,
            MAX_SUBSONIC_HPF_HZ,
            "亚音速保护高通频率",
        )?;
        if hpf >= lpf {
            return Err(BassManagementError::SubsonicAboveLfeCutoff {
                subsonic_millihz: (hpf * 1000.0).round() as i64,
                lfe_lpf_millihz: (lpf * 1000.0).round() as i64,
            });
        }
        let gain = check_finite(self.in_band_gain_db, "LFE 带内对齐增益")?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain) {
            return Err(BassManagementError::OutOfRangeGainDb {
                field_zh: "LFE 带内对齐增益",
                gain_millidb: (gain * 1000.0).round() as i64,
            });
        }
        let trim = check_finite(self.lfe_trim_db, "LFE 微调增益")?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&trim) {
            return Err(BassManagementError::OutOfRangeGainDb {
                field_zh: "LFE 微调增益",
                gain_millidb: (trim * 1000.0).round() as i64,
            });
        }
        Ok(())
    }

    pub fn effective_lfe_linear_gain(&self) -> f64 {
        if !self.enable_lfe_to_sub {
            return 0.0;
        }
        let mag = db_to_linear(self.in_band_gain_db + self.lfe_trim_db);
        if self.polarity_inverted { -mag } else { mag }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubwooferAlignment {
    pub trim_db: f64,
    pub delay_ms: f64,
    pub polarity_inverted: bool,
    pub allpass_phase_deg: f64,
}

impl Default for SubwooferAlignment {
    fn default() -> Self {
        Self {
            trim_db: 0.0,
            delay_ms: 0.0,
            polarity_inverted: false,
            allpass_phase_deg: 0.0,
        }
    }
}

impl SubwooferAlignment {
    pub fn validate(&self) -> Result<(), BassManagementError> {
        let trim = check_finite(self.trim_db, "超低音微调增益")?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&trim) {
            return Err(BassManagementError::OutOfRangeGainDb {
                field_zh: "超低音微调增益",
                gain_millidb: (trim * 1000.0).round() as i64,
            });
        }
        let delay = check_finite(self.delay_ms, "超低音延迟")?;
        if !(0.0..=MAX_DELAY_MS).contains(&delay) {
            return Err(BassManagementError::InvalidDelayMs {
                delay_micros: (delay * 1000.0).round() as i64,
            });
        }
        let phase = check_finite(self.allpass_phase_deg, "超低音相位微调")?;
        if !(-180.0..=180.0).contains(&phase) {
            return Err(BassManagementError::InvalidPhaseDegrees {
                phase_millideg: (phase * 1000.0).round() as i64,
            });
        }
        Ok(())
    }

    pub fn acoustic_distance_meters(&self) -> f64 {
        (self.delay_ms / 1000.0) * SPEED_OF_SOUND_MPS
    }

    pub fn delay_samples(&self, sample_rate_hz: f64) -> usize {
        ((self.delay_ms / 1000.0) * sample_rate_hz).round().max(0.0) as usize
    }

    pub fn linear_gain(&self) -> f64 {
        let g = db_to_linear(self.trim_db);
        if self.polarity_inverted { -g } else { g }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassManagementConfig {
    pub layout: SurroundLayout,
    pub sample_rate_hz: f64,
    pub crossover_topology: CrossoverTopology,
    pub bed_crossover_hz: f64,
    pub height_crossover_hz: f64,
    pub array_topology: SubwooferArrayTopology,
    pub summing_law: SummingLaw,
    pub lfe_config: LfeChannelConfig,
    pub channel_overrides: BTreeMap<BedChannelId, SpeakerBassClass>,
    pub subwoofer_alignments: BTreeMap<SubwooferBusId, SubwooferAlignment>,
}

impl BassManagementConfig {
    pub fn preset_atmos_studio(layout: SurroundLayout, sample_rate_hz: f64) -> Self {
        Self {
            layout,
            sample_rate_hz,
            crossover_topology: CrossoverTopology::LinkwitzRiley4,
            bed_crossover_hz: 80.0,
            height_crossover_hz: 120.0,
            array_topology: SubwooferArrayTopology::MonoSingle,
            summing_law: SummingLaw::EqualPowerRms,
            lfe_config: LfeChannelConfig::for_standard(LfeStandard::DolbyAtmosHome),
            channel_overrides: BTreeMap::new(),
            subwoofer_alignments: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelRoutingRule {
    pub channel: BedChannelId,
    pub bass_class: SpeakerBassClass,
    pub highpass_active: bool,
    pub lowpass_redirect_active: bool,
    pub crossover_hz: Option<f64>,
    pub sub_send_weights: BTreeMap<SubwooferBusId, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassManagementMatrix {
    pub layout: SurroundLayout,
    pub sample_rate_hz: f64,
    pub crossover_topology: CrossoverTopology,
    pub array_topology: SubwooferArrayTopology,
    pub summing_law: SummingLaw,
    pub lfe_config: LfeChannelConfig,
    pub active_subwoofers: Vec<SubwooferBusId>,
    pub channel_rules: BTreeMap<BedChannelId, ChannelRoutingRule>,
    pub subwoofer_alignments: BTreeMap<SubwooferBusId, SubwooferAlignment>,
    pub bed_crossover: CrossoverPair,
    pub height_crossover: CrossoverPair,
    pub lfe_lowpass: BiquadCascade,
    pub lfe_subsonic_highpass: BiquadCascade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixHeadroomAudit {
    pub managed_channel_count: usize,
    pub full_range_channel_count: usize,
    pub has_active_lfe: bool,
    pub worst_case_coherent_peak_db: BTreeMap<SubwooferBusId, f64>,
    pub uncorrelated_rms_sum_db: BTreeMap<SubwooferBusId, f64>,
    pub recommended_headroom_trim_db: f64,
    pub warnings_zh: Vec<String>,
}

fn channel_sub_distribution(
    channel: BedChannelId,
    topology: SubwooferArrayTopology,
) -> BTreeMap<SubwooferBusId, f64> {
    let mut map = BTreeMap::new();
    let inv_sqrt2 = 0.5_f64.sqrt();
    let half = 0.5;
    match topology {
        SubwooferArrayTopology::MonoSingle => {
            map.insert(SubwooferBusId::SubPrimary, 1.0);
        }
        SubwooferArrayTopology::DualStereo => match channel {
            BedChannelId::L
            | BedChannelId::Ls
            | BedChannelId::Lrs
            | BedChannelId::Lw
            | BedChannelId::Ltf
            | BedChannelId::Ltm
            | BedChannelId::Ltr => {
                map.insert(SubwooferBusId::SubFrontLeft, 1.0);
            }
            BedChannelId::R
            | BedChannelId::Rs
            | BedChannelId::Rrs
            | BedChannelId::Rw
            | BedChannelId::Rtf
            | BedChannelId::Rtm
            | BedChannelId::Rtr => {
                map.insert(SubwooferBusId::SubFrontRight, 1.0);
            }
            BedChannelId::C | BedChannelId::Lfe => {
                map.insert(SubwooferBusId::SubFrontLeft, inv_sqrt2);
                map.insert(SubwooferBusId::SubFrontRight, inv_sqrt2);
            }
        },
        SubwooferArrayTopology::QuadCorner => match channel {
            BedChannelId::L | BedChannelId::Lw | BedChannelId::Ltf => {
                map.insert(SubwooferBusId::SubFrontLeft, 1.0);
            }
            BedChannelId::R | BedChannelId::Rw | BedChannelId::Rtf => {
                map.insert(SubwooferBusId::SubFrontRight, 1.0);
            }
            BedChannelId::Ls | BedChannelId::Lrs | BedChannelId::Ltr => {
                map.insert(SubwooferBusId::SubRearLeft, 1.0);
            }
            BedChannelId::Rs | BedChannelId::Rrs | BedChannelId::Rtr => {
                map.insert(SubwooferBusId::SubRearRight, 1.0);
            }
            BedChannelId::Ltm => {
                map.insert(SubwooferBusId::SubFrontLeft, inv_sqrt2);
                map.insert(SubwooferBusId::SubRearLeft, inv_sqrt2);
            }
            BedChannelId::Rtm => {
                map.insert(SubwooferBusId::SubFrontRight, inv_sqrt2);
                map.insert(SubwooferBusId::SubRearRight, inv_sqrt2);
            }
            BedChannelId::C => {
                map.insert(SubwooferBusId::SubFrontLeft, inv_sqrt2);
                map.insert(SubwooferBusId::SubFrontRight, inv_sqrt2);
            }
            BedChannelId::Lfe => {
                map.insert(SubwooferBusId::SubFrontLeft, half);
                map.insert(SubwooferBusId::SubFrontRight, half);
                map.insert(SubwooferBusId::SubRearLeft, half);
                map.insert(SubwooferBusId::SubRearRight, half);
            }
        },
        SubwooferArrayTopology::DualFrontPlusDedicatedLfe => match channel {
            BedChannelId::Lfe => {
                map.insert(SubwooferBusId::SubLfeDedicated, 1.0);
            }
            BedChannelId::L
            | BedChannelId::Ls
            | BedChannelId::Lrs
            | BedChannelId::Lw
            | BedChannelId::Ltf
            | BedChannelId::Ltm
            | BedChannelId::Ltr => {
                map.insert(SubwooferBusId::SubFrontLeft, 1.0);
            }
            BedChannelId::R
            | BedChannelId::Rs
            | BedChannelId::Rrs
            | BedChannelId::Rw
            | BedChannelId::Rtf
            | BedChannelId::Rtm
            | BedChannelId::Rtr => {
                map.insert(SubwooferBusId::SubFrontRight, 1.0);
            }
            BedChannelId::C => {
                map.insert(SubwooferBusId::SubFrontLeft, inv_sqrt2);
                map.insert(SubwooferBusId::SubFrontRight, inv_sqrt2);
            }
        },
    }
    map
}

pub fn build_routing_matrix(
    config: &BassManagementConfig,
) -> Result<BassManagementMatrix, BassManagementError> {
    let sr = validate_sample_rate(config.sample_rate_hz)?;
    let bed_xover = design_crossover_pair(config.crossover_topology, config.bed_crossover_hz, sr)?;
    let height_xover =
        design_crossover_pair(config.crossover_topology, config.height_crossover_hz, sr)?;
    config.lfe_config.validate(sr)?;

    let active_subs = active_subwoofer_buses(config.array_topology);
    if active_subs.is_empty() {
        return Err(BassManagementError::EmptyActiveSubwoofers);
    }

    let layout_chs = layout_channels(config.layout);
    let layout_set: BTreeSet<BedChannelId> = layout_chs.iter().copied().collect();
    for ch in config.channel_overrides.keys() {
        if !layout_set.contains(ch) {
            return Err(BassManagementError::ChannelNotInLayout {
                channel_zh: channel_name_zh(*ch),
                layout_zh: layout_name_zh(config.layout),
            });
        }
    }

    let mut alignments = BTreeMap::new();
    for sub in &active_subs {
        let align = match config.subwoofer_alignments.get(sub) {
            Some(a) => {
                a.validate()?;
                *a
            }
            None => SubwooferAlignment::default(),
        };
        alignments.insert(*sub, align);
    }

    let mut redirected_count_per_sub: BTreeMap<SubwooferBusId, usize> = BTreeMap::new();
    for ch in &layout_chs {
        let class = match config.channel_overrides.get(ch) {
            Some(c) => *c,
            None => default_bass_class(*ch),
        };
        if matches!(
            class,
            SpeakerBassClass::SmallManaged | SpeakerBassClass::HeightManaged
        ) {
            let dist = channel_sub_distribution(*ch, config.array_topology);
            for sub in dist.keys() {
                let entry = redirected_count_per_sub.entry(*sub).or_insert(0);
                *entry += 1;
            }
        }
    }

    let mut channel_rules = BTreeMap::new();
    for ch in &layout_chs {
        let class = match config.channel_overrides.get(ch) {
            Some(c) => *c,
            None => default_bass_class(*ch),
        };
        let mut weights = BTreeMap::new();
        let (hp_active, lp_redirect, xover_hz) = match class {
            SpeakerBassClass::FullRange => (false, false, None),
            SpeakerBassClass::SmallManaged => {
                let raw_dist = channel_sub_distribution(*ch, config.array_topology);
                for (sub, base_w) in raw_dist {
                    let count = match redirected_count_per_sub.get(&sub) {
                        Some(n) if *n > 0 => *n as f64,
                        _ => 1.0,
                    };
                    let scale = match config.summing_law {
                        SummingLaw::VoltageLinear => 1.0 / count,
                        SummingLaw::EqualPowerRms => 1.0 / count.sqrt(),
                        SummingLaw::UnityDirect => 1.0,
                    };
                    weights.insert(sub, base_w * scale);
                }
                (true, true, Some(bed_xover.cutoff_hz))
            }
            SpeakerBassClass::HeightManaged => {
                let raw_dist = channel_sub_distribution(*ch, config.array_topology);
                for (sub, base_w) in raw_dist {
                    let count = match redirected_count_per_sub.get(&sub) {
                        Some(n) if *n > 0 => *n as f64,
                        _ => 1.0,
                    };
                    let scale = match config.summing_law {
                        SummingLaw::VoltageLinear => 1.0 / count,
                        SummingLaw::EqualPowerRms => 1.0 / count.sqrt(),
                        SummingLaw::UnityDirect => 1.0,
                    };
                    weights.insert(sub, base_w * scale);
                }
                (true, true, Some(height_xover.cutoff_hz))
            }
            SpeakerBassClass::LfeDedicated => {
                if config.lfe_config.enable_lfe_to_sub {
                    let raw_dist = channel_sub_distribution(*ch, config.array_topology);
                    for (sub, base_w) in raw_dist {
                        weights.insert(sub, base_w);
                    }
                }
                (false, config.lfe_config.enable_lfe_to_sub, None)
            }
        };
        channel_rules.insert(
            *ch,
            ChannelRoutingRule {
                channel: *ch,
                bass_class: class,
                highpass_active: hp_active,
                lowpass_redirect_active: lp_redirect,
                crossover_hz: xover_hz,
                sub_send_weights: weights,
            },
        );
    }

    let sqrt_half = 0.5_f64.sqrt();
    let lfe_lpf_stage1 = design_lowpass_biquad(config.lfe_config.lfe_lpf_hz, sqrt_half, sr)?;
    let lfe_lpf_stage2 = design_lowpass_biquad(config.lfe_config.lfe_lpf_hz, sqrt_half, sr)?;
    let lfe_lowpass = BiquadCascade::new(vec![lfe_lpf_stage1, lfe_lpf_stage2])?;

    let subsonic_stage = design_highpass_biquad(config.lfe_config.subsonic_hpf_hz, sqrt_half, sr)?;
    let lfe_subsonic_highpass = BiquadCascade::new(vec![subsonic_stage])?;

    Ok(BassManagementMatrix {
        layout: config.layout,
        sample_rate_hz: sr,
        crossover_topology: config.crossover_topology,
        array_topology: config.array_topology,
        summing_law: config.summing_law,
        lfe_config: config.lfe_config,
        active_subwoofers: active_subs,
        channel_rules,
        subwoofer_alignments: alignments,
        bed_crossover: bed_xover,
        height_crossover: height_xover,
        lfe_lowpass,
        lfe_subsonic_highpass,
    })
}

pub fn evaluate_headroom_audit(matrix: &BassManagementMatrix) -> MatrixHeadroomAudit {
    let mut managed_count = 0usize;
    let mut full_range_count = 0usize;
    let mut has_active_lfe = false;
    let mut coherent_linear: BTreeMap<SubwooferBusId, f64> = BTreeMap::new();
    let mut rms_sq: BTreeMap<SubwooferBusId, f64> = BTreeMap::new();

    for sub in &matrix.active_subwoofers {
        coherent_linear.insert(*sub, 0.0);
        rms_sq.insert(*sub, 0.0);
    }

    let lfe_gain_abs = matrix.lfe_config.effective_lfe_linear_gain().abs();

    for rule in matrix.channel_rules.values() {
        match rule.bass_class {
            SpeakerBassClass::FullRange => full_range_count += 1,
            SpeakerBassClass::SmallManaged | SpeakerBassClass::HeightManaged => {
                managed_count += 1;
                for (sub, weight) in &rule.sub_send_weights {
                    let sub_gain = match matrix.subwoofer_alignments.get(sub) {
                        Some(a) => a.linear_gain().abs(),
                        None => 1.0,
                    };
                    let eff = weight.abs() * sub_gain;
                    if let Some(v) = coherent_linear.get_mut(sub) {
                        *v += eff;
                    }
                    if let Some(v) = rms_sq.get_mut(sub) {
                        *v += eff * eff;
                    }
                }
            }
            SpeakerBassClass::LfeDedicated => {
                if rule.lowpass_redirect_active && lfe_gain_abs > DENORMAL_FLUSH_EPS {
                    has_active_lfe = true;
                    for (sub, weight) in &rule.sub_send_weights {
                        let sub_gain = match matrix.subwoofer_alignments.get(sub) {
                            Some(a) => a.linear_gain().abs(),
                            None => 1.0,
                        };
                        let eff = weight.abs() * lfe_gain_abs * sub_gain;
                        if let Some(v) = coherent_linear.get_mut(sub) {
                            *v += eff;
                        }
                        if let Some(v) = rms_sq.get_mut(sub) {
                            *v += eff * eff;
                        }
                    }
                }
            }
        }
    }

    let mut worst_case_coherent_peak_db = BTreeMap::new();
    let mut uncorrelated_rms_sum_db = BTreeMap::new();
    let mut max_peak_db = -120.0_f64;
    let mut warnings_zh = Vec::new();

    for sub in &matrix.active_subwoofers {
        let peak_lin = match coherent_linear.get(sub) {
            Some(v) => *v,
            None => 0.0,
        };
        let rms_lin = match rms_sq.get(sub) {
            Some(v) => v.sqrt(),
            None => 0.0,
        };
        let peak_db = linear_to_db(peak_lin);
        let rms_db = linear_to_db(rms_lin);
        if peak_db > max_peak_db {
            max_peak_db = peak_db;
        }
        worst_case_coherent_peak_db.insert(*sub, peak_db);
        uncorrelated_rms_sum_db.insert(*sub, rms_db);
        if peak_db > 12.0 {
            warnings_zh.push(format!(
                "{}最坏同相叠加峰值达 {:.2} dB，建议配置前级限幅或余量衰减以避免削波",
                subwoofer_bus_name_zh(*sub),
                peak_db
            ));
        }
    }

    if managed_count > 0
        && has_active_lfe
        && !matches!(
            matrix.array_topology,
            SubwooferArrayTopology::DualFrontPlusDedicatedLfe
        )
    {
        warnings_zh.push(String::from(
            "主声道重定向低频与 LFE 效果声道共享超低音总线，请确保低音炮具备足够动态余量",
        ));
    }

    let recommended_headroom_trim_db = if max_peak_db > 0.0 { -max_peak_db } else { 0.0 };

    MatrixHeadroomAudit {
        managed_channel_count: managed_count,
        full_range_channel_count: full_range_count,
        has_active_lfe,
        worst_case_coherent_peak_db,
        uncorrelated_rms_sum_db,
        recommended_headroom_trim_db,
        warnings_zh,
    }
}

pub fn generate_diagnostic_summary_zh(
    matrix: &BassManagementMatrix,
    audit: &MatrixHeadroomAudit,
) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "低音管理矩阵审计：布局「{}」，采样率 {:.1} Hz，分频点 {:.1} Hz / 顶置 {:.1} Hz",
        layout_name_zh(matrix.layout),
        matrix.sample_rate_hz,
        matrix.bed_crossover.cutoff_hz,
        matrix.height_crossover.cutoff_hz
    ));
    lines.push(format!(
        "声道统计：低音管理声道 {} 路，全频直通声道 {} 路，LFE 激活状态：{}",
        audit.managed_channel_count,
        audit.full_range_channel_count,
        if audit.has_active_lfe {
            "已启用"
        } else {
            "未启用"
        }
    ));
    lines.push(format!(
        "建议超低音汇总安全衰减余量：{:.2} dB",
        audit.recommended_headroom_trim_db
    ));
    for warning in &audit.warnings_zh {
        lines.push(format!("告警：{}", warning));
    }
    lines.join("\n")
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(hash, &normalized.to_le_bytes())
}

pub fn compute_spec_fingerprint(matrix: &BassManagementMatrix) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, &[matrix.layout as u8]);
    h = fnv1a_f64(h, matrix.sample_rate_hz);
    h = fnv1a_update(h, &[matrix.crossover_topology as u8]);
    h = fnv1a_update(h, &[matrix.array_topology as u8]);
    h = fnv1a_update(h, &[matrix.summing_law as u8]);
    h = fnv1a_f64(h, matrix.bed_crossover.cutoff_hz);
    h = fnv1a_f64(h, matrix.height_crossover.cutoff_hz);
    h = fnv1a_f64(h, matrix.lfe_config.lfe_lpf_hz);
    h = fnv1a_f64(h, matrix.lfe_config.subsonic_hpf_hz);
    h = fnv1a_f64(h, matrix.lfe_config.in_band_gain_db);
    h = fnv1a_f64(h, matrix.lfe_config.lfe_trim_db);
    h = fnv1a_update(
        h,
        &[
            u8::from(matrix.lfe_config.enable_lfe_to_sub),
            u8::from(matrix.lfe_config.polarity_inverted),
        ],
    );
    for (ch, rule) in &matrix.channel_rules {
        h = fnv1a_update(h, &[*ch as u8, rule.bass_class as u8]);
        for (sub, w) in &rule.sub_send_weights {
            h = fnv1a_update(h, &[*sub as u8]);
            h = fnv1a_f64(h, *w);
        }
    }
    for (sub, align) in &matrix.subwoofer_alignments {
        h = fnv1a_update(h, &[*sub as u8, u8::from(align.polarity_inverted)]);
        h = fnv1a_f64(h, align.trim_db);
        h = fnv1a_f64(h, align.delay_ms);
        h = fnv1a_f64(h, align.allpass_phase_deg);
    }
    h
}

#[derive(Debug, Clone)]
struct DelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    delay_samples: usize,
}

impl DelayLine {
    fn new(delay_samples: usize) -> Self {
        let cap = delay_samples.saturating_add(1).max(1);
        Self {
            buffer: vec![0.0; cap],
            write_pos: 0,
            delay_samples,
        }
    }

    fn reset(&mut self) {
        for slot in &mut self.buffer {
            *slot = 0.0;
        }
        self.write_pos = 0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let x = flush_denormal(input);
        if self.delay_samples == 0 {
            return x;
        }
        let len = self.buffer.len();
        self.buffer[self.write_pos] = x;
        let read_pos = (self.write_pos + len - self.delay_samples) % len;
        let out = self.buffer[read_pos];
        self.write_pos = (self.write_pos + 1) % len;
        flush_denormal(out)
    }
}

#[derive(Debug, Clone)]
struct ChannelFilterState {
    lp_states: Vec<BiquadState>,
    hp_states: Vec<BiquadState>,
}

impl ChannelFilterState {
    fn new(stage_count: usize) -> Self {
        Self {
            lp_states: vec![BiquadState::new(); stage_count],
            hp_states: vec![BiquadState::new(); stage_count],
        }
    }

    fn reset(&mut self) {
        for st in &mut self.lp_states {
            st.reset();
        }
        for st in &mut self.hp_states {
            st.reset();
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassManagementFrameOutput {
    pub main_outputs: BTreeMap<BedChannelId, f64>,
    pub sub_outputs: BTreeMap<SubwooferBusId, f64>,
}

#[derive(Debug, Clone)]
pub struct BassManagementProcessor {
    matrix: BassManagementMatrix,
    channel_states: BTreeMap<BedChannelId, ChannelFilterState>,
    lfe_lpf_states: Vec<BiquadState>,
    lfe_hpf_states: Vec<BiquadState>,
    sub_delays: BTreeMap<SubwooferBusId, DelayLine>,
}

impl BassManagementProcessor {
    pub fn new(matrix: BassManagementMatrix) -> Self {
        let mut channel_states = BTreeMap::new();
        for (ch, rule) in &matrix.channel_rules {
            let stages = match rule.bass_class {
                SpeakerBassClass::HeightManaged => matrix.height_crossover.lowpass.stages.len(),
                _ => matrix.bed_crossover.lowpass.stages.len(),
            };
            channel_states.insert(*ch, ChannelFilterState::new(stages));
        }
        let lfe_lpf_states = vec![BiquadState::new(); matrix.lfe_lowpass.stages.len()];
        let lfe_hpf_states = vec![BiquadState::new(); matrix.lfe_subsonic_highpass.stages.len()];
        let mut sub_delays = BTreeMap::new();
        for sub in &matrix.active_subwoofers {
            let delay_n = match matrix.subwoofer_alignments.get(sub) {
                Some(a) => a.delay_samples(matrix.sample_rate_hz),
                None => 0,
            };
            sub_delays.insert(*sub, DelayLine::new(delay_n));
        }
        Self {
            matrix,
            channel_states,
            lfe_lpf_states,
            lfe_hpf_states,
            sub_delays,
        }
    }

    pub fn reset(&mut self) {
        for state in self.channel_states.values_mut() {
            state.reset();
        }
        for st in &mut self.lfe_lpf_states {
            st.reset();
        }
        for st in &mut self.lfe_hpf_states {
            st.reset();
        }
        for delay in self.sub_delays.values_mut() {
            delay.reset();
        }
    }

    pub fn matrix(&self) -> &BassManagementMatrix {
        &self.matrix
    }

    pub fn process_frame(
        &mut self,
        input: &BTreeMap<BedChannelId, f64>,
    ) -> Result<BassManagementFrameOutput, BassManagementError> {
        for (ch, val) in input {
            if !self.matrix.channel_rules.contains_key(ch) {
                return Err(BassManagementError::ChannelNotInLayout {
                    channel_zh: channel_name_zh(*ch),
                    layout_zh: layout_name_zh(self.matrix.layout),
                });
            }
            if !val.is_finite() {
                return Err(BassManagementError::NonFiniteValue {
                    field_zh: channel_name_zh(*ch),
                });
            }
        }

        let mut main_outputs: BTreeMap<BedChannelId, f64> = BTreeMap::new();
        let mut sub_accum: BTreeMap<SubwooferBusId, f64> = BTreeMap::new();
        for sub in &self.matrix.active_subwoofers {
            sub_accum.insert(*sub, 0.0);
        }

        for (ch, rule) in &self.matrix.channel_rules {
            let sample = match input.get(ch) {
                Some(v) => flush_denormal(*v),
                None => 0.0,
            };
            match rule.bass_class {
                SpeakerBassClass::FullRange => {
                    main_outputs.insert(*ch, sample);
                }
                SpeakerBassClass::SmallManaged | SpeakerBassClass::HeightManaged => {
                    let pair = if matches!(rule.bass_class, SpeakerBassClass::HeightManaged) {
                        &self.matrix.height_crossover
                    } else {
                        &self.matrix.bed_crossover
                    };
                    let mut lp_val = sample;
                    let mut hp_val = sample;
                    if let Some(state) = self.channel_states.get_mut(ch) {
                        for (coeffs, st) in pair.lowpass.stages.iter().zip(&mut state.lp_states) {
                            lp_val = st.process_sample(coeffs, lp_val);
                        }
                        for (coeffs, st) in pair.highpass.stages.iter().zip(&mut state.hp_states) {
                            hp_val = st.process_sample(coeffs, hp_val);
                        }
                    }
                    if pair.invert_lowpass_polarity {
                        lp_val = -lp_val;
                    }
                    main_outputs.insert(*ch, flush_denormal(hp_val));
                    for (sub, w) in &rule.sub_send_weights {
                        if let Some(acc) = sub_accum.get_mut(sub) {
                            *acc = flush_denormal(*acc + lp_val * *w);
                        }
                    }
                }
                SpeakerBassClass::LfeDedicated => {
                    let mut lfe_val = sample;
                    for (coeffs, st) in self
                        .matrix
                        .lfe_lowpass
                        .stages
                        .iter()
                        .zip(&mut self.lfe_lpf_states)
                    {
                        lfe_val = st.process_sample(coeffs, lfe_val);
                    }
                    for (coeffs, st) in self
                        .matrix
                        .lfe_subsonic_highpass
                        .stages
                        .iter()
                        .zip(&mut self.lfe_hpf_states)
                    {
                        lfe_val = st.process_sample(coeffs, lfe_val);
                    }
                    let lfe_gain = self.matrix.lfe_config.effective_lfe_linear_gain();
                    let scaled = flush_denormal(lfe_val * lfe_gain);
                    main_outputs.insert(*ch, 0.0);
                    for (sub, w) in &rule.sub_send_weights {
                        if let Some(acc) = sub_accum.get_mut(sub) {
                            *acc = flush_denormal(*acc + scaled * *w);
                        }
                    }
                }
            }
        }

        let mut sub_outputs = BTreeMap::new();
        for sub in &self.matrix.active_subwoofers {
            let raw = match sub_accum.get(sub) {
                Some(v) => *v,
                None => 0.0,
            };
            let gain = match self.matrix.subwoofer_alignments.get(sub) {
                Some(a) => a.linear_gain(),
                None => 1.0,
            };
            let gained = flush_denormal(raw * gain);
            let delayed = match self.sub_delays.get_mut(sub) {
                Some(dl) => dl.process(gained),
                None => gained,
            };
            sub_outputs.insert(*sub, delayed);
        }

        Ok(BassManagementFrameOutput {
            main_outputs,
            sub_outputs,
        })
    }
}

#[cfg(test)]
mod tests;
