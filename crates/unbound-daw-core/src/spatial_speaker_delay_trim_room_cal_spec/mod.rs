use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SPL_TRIM_DB: f64 = -12.0;
const MAX_SPL_TRIM_DB: f64 = 12.0;
const MIN_EQ_FREQ_HZ: f64 = 20.0;
const MAX_EQ_FREQ_HZ: f64 = 24000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerCalErrorKind {
    NonFiniteValue,
    OutOfRange,
    EmptySpeakerSet,
    MissingLayoutChannel,
    UnexpectedLayoutChannel,
    NoEnabledSpeaker,
    PositionDistanceMismatch,
    CompensationDelayBudgetExceeded,
    TrimOutOfBounds,
    HeadroomSafetyCeilingExceeded,
    SplProtectionCapExceeded,
    TooManyEqBands,
    DuplicateEqBandIndex,
    EqNyquistViolation,
    EqPositiveBoostExceeded,
    EmptyIdentifier,
    SnapshotBankFull,
    SnapshotNotFound,
    SnapshotLayoutMismatch,
    SnapshotSwitchBlockedDuringExport,
    ExportBypassContractViolation,
    ExportTransparencyCheckFailed,
}

use SpeakerCalErrorKind as E;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeakerCalError {
    pub kind: SpeakerCalErrorKind,
    pub message_zh: String,
}

impl SpeakerCalError {
    pub fn message_zh(&self) -> &str {
        &self.message_zh
    }
}

impl fmt::Display for SpeakerCalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh)
    }
}

impl std::error::Error for SpeakerCalError {}

type Res<T> = Result<T, SpeakerCalError>;

fn err(kind: SpeakerCalErrorKind, msg: impl Into<String>) -> SpeakerCalError {
    SpeakerCalError {
        kind,
        message_zh: msg.into(),
    }
}

fn fail<T>(kind: SpeakerCalErrorKind, msg: impl Into<String>) -> Res<T> {
    Err(err(kind, msg))
}

fn finite(f: &'static str, v: f64) -> Res<f64> {
    if !v.is_finite() {
        return fail(E::NonFiniteValue, format!("参数「{f}」包含非有限数值"));
    }
    Ok(if v == 0.0 { 0.0 } else { v })
}

fn rng(f: &'static str, v: f64, lo: f64, hi: f64) -> Res<f64> {
    let x = finite(f, v)?;
    if !(lo..=hi).contains(&x) {
        return fail(
            E::OutOfRange,
            format!("参数「{f}」数值 {x:.4} 超出 [{lo:.4}, {hi:.4}]"),
        );
    }
    Ok(x)
}

fn fnv_u8(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h = (*h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
}

fn fnv_f64s(h: &mut u64, vals: &[f64]) {
    for &v in vals {
        let norm = if v == 0.0 { 0.0 } else { v };
        fnv_u8(h, &norm.to_bits().to_le_bytes());
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorLayoutKind {
    Stereo20 = 1,
    Surround51 = 2,
    Atmos714 = 3,
}

impl MonitorLayoutKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Atmos714 => "全景声 7.1.4",
        }
    }

    pub fn channels(self) -> &'static [SpeakerRole] {
        use SpeakerRole as R;
        const ALL: [SpeakerRole; 12] = [
            R::Left,
            R::Right,
            R::Center,
            R::Lfe,
            R::LeftSurround,
            R::RightSurround,
            R::LeftRear,
            R::RightRear,
            R::TopFrontLeft,
            R::TopFrontRight,
            R::TopRearLeft,
            R::TopRearRight,
        ];
        match self {
            Self::Stereo20 => &ALL[..2],
            Self::Surround51 => &ALL[..6],
            Self::Atmos714 => &ALL,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerRole {
    Left = 1,
    Right = 2,
    Center = 3,
    Lfe = 4,
    LeftSurround = 5,
    RightSurround = 6,
    LeftRear = 7,
    RightRear = 8,
    TopFrontLeft = 9,
    TopFrontRight = 10,
    TopRearLeft = 11,
    TopRearRight = 12,
}

impl SpeakerRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左前主音箱",
            Self::Right => "右前主音箱",
            Self::Center => "中置音箱",
            Self::Lfe => "超低频效果音箱",
            Self::LeftSurround => "左环绕音箱",
            Self::RightSurround => "右环绕音箱",
            Self::LeftRear => "左后环绕音箱",
            Self::RightRear => "右后环绕音箱",
            Self::TopFrontLeft => "顶前左音箱",
            Self::TopFrontRight => "顶前右音箱",
            Self::TopRearLeft => "顶后左音箱",
            Self::TopRearRight => "顶后右音箱",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRateSpec {
    Hz44100,
    Hz48000,
    Hz96000,
}

impl SampleRateSpec {
    pub fn hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44100,
            Self::Hz48000 => 48000,
            Self::Hz96000 => 96000,
        }
    }

    pub fn hz_f64(self) -> f64 {
        f64::from(self.hz())
    }

    pub fn nyquist_hz(self) -> f64 {
        self.hz_f64() * 0.5
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayRoundingMode {
    NearestSample = 1,
    SubSampleFractional = 2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position3D {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl Position3D {
    pub fn new(x_m: f64, y_m: f64, z_m: f64) -> Res<Self> {
        Ok(Self {
            x_m: rng("坐标 X", x_m, -50.0, 50.0)?,
            y_m: rng("坐标 Y", y_m, -50.0, 50.0)?,
            z_m: rng("坐标 Z", z_m, -10.0, 30.0)?,
        })
    }

    pub fn origin() -> Self {
        Self {
            x_m: 0.0,
            y_m: 0.0,
            z_m: 0.0,
        }
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x_m - other.x_m;
        let dy = self.y_m - other.y_m;
        let dz = self.z_m - other.z_m;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticEnvironment {
    pub temperature_celsius: f64,
    pub relative_humidity_pct: f64,
    pub atmospheric_pressure_kpa: f64,
}

impl AcousticEnvironment {
    pub fn standard_studio() -> Self {
        Self {
            temperature_celsius: 20.0,
            relative_humidity_pct: 50.0,
            atmospheric_pressure_kpa: 101.325,
        }
    }

    pub fn validate(&self) -> Res<()> {
        let _ = rng("环境温度", self.temperature_celsius, -10.0, 50.0)?;
        let _ = rng("相对湿度", self.relative_humidity_pct, 0.0, 100.0)?;
        let _ = rng("大气压强", self.atmospheric_pressure_kpa, 70.0, 110.0)?;
        Ok(())
    }

    pub fn dry_air_speed_of_sound_mps(&self) -> Res<f64> {
        self.validate()?;
        Ok(331.3 * (1.0 + self.temperature_celsius / 273.15).sqrt())
    }

    pub fn speed_of_sound_mps(&self) -> Res<f64> {
        let c_dry = self.dry_air_speed_of_sound_mps()?;
        let t = self.temperature_celsius;
        let sat = 0.61078 * ((17.27 * t) / (t + 237.3)).exp();
        let mole = ((self.relative_humidity_pct / 100.0) * sat / self.atmospheric_pressure_kpa)
            .clamp(0.0, 0.2);
        Ok(c_dry * (1.0 + 0.16 * mole))
    }

    pub fn delay_drift_ms_for_temperature_shift(&self, distance_m: f64, target_c: f64) -> Res<f64> {
        let d = rng("传播距离", distance_m, 0.0, 30.0)?;
        let c1 = self.speed_of_sound_mps()?;
        let c2 = Self {
            temperature_celsius: target_c,
            ..*self
        }
        .speed_of_sound_mps()?;
        Ok((d / c2 - d / c1) * 1000.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerPhysicalPlacement {
    pub role: SpeakerRole,
    pub distance_m: f64,
    pub position_m: Option<Position3D>,
    pub hardware_latency_ms: f64,
    pub polarity_inverted: bool,
    pub enabled: bool,
}

impl SpeakerPhysicalPlacement {
    pub fn from_distance(role: SpeakerRole, distance_m: f64) -> Res<Self> {
        let dist = rng("音箱距离", distance_m, 0.30, 30.0)?;
        Ok(Self {
            role,
            distance_m: dist,
            position_m: None,
            hardware_latency_ms: 0.0,
            polarity_inverted: false,
            enabled: true,
        })
    }

    pub fn validate(&self, listener_pos: Position3D) -> Res<()> {
        let dist = rng("音箱距离", self.distance_m, 0.30, 30.0)?;
        let _ = rng("硬件延迟", self.hardware_latency_ms, 0.0, 25.0)?;
        if let Some(pos) = self.position_m {
            let _ = Position3D::new(pos.x_m, pos.y_m, pos.z_m)?;
            let got = pos.distance_to(listener_pos);
            if (got - dist).abs() > 0.05 {
                let lbl = self.role.label_zh();
                return fail(
                    E::PositionDistanceMismatch,
                    format!("声道「{lbl}」声明距离 {dist:.3} 米与三维坐标实测 {got:.3} 米偏差超限"),
                );
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelDelayResult {
    pub role: SpeakerRole,
    pub compensation_delay_ms: f64,
    pub integer_delay_samples: u32,
    pub fractional_delay_samples: f64,
    pub residual_timing_error_us: f64,
    pub is_reference_farthest: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelayAlignmentPlan {
    pub speed_of_sound_mps: f64,
    pub reference_channel: SpeakerRole,
    pub reference_distance_m: f64,
    pub reference_arrival_ms: f64,
    pub max_compensation_samples: u32,
    pub channels: BTreeMap<SpeakerRole, ChannelDelayResult>,
}

pub fn compute_delay_alignment_plan(
    layout: MonitorLayoutKind,
    listener_pos: Position3D,
    speakers: &BTreeMap<SpeakerRole, SpeakerPhysicalPlacement>,
    environment: &AcousticEnvironment,
    sample_rate: SampleRateSpec,
    rounding_mode: DelayRoundingMode,
    delay_buffer_budget_ms: f64,
) -> Res<DelayAlignmentPlan> {
    validate_layout_channel_keys(layout, speakers.keys().copied())?;
    let budget_ms = rng("对齐延迟上限", delay_buffer_budget_ms, 1.0, 120.0)?;
    let speed_mps = environment.speed_of_sound_mps()?;
    let sr_hz = sample_rate.hz_f64();

    let mut arrivals: BTreeMap<SpeakerRole, f64> = BTreeMap::new();
    let mut ref_ch: Option<SpeakerRole> = None;
    let (mut ref_arr_ms, mut ref_dist_m) = (-1.0_f64, 0.0_f64);

    for (&role, p) in speakers {
        p.validate(listener_pos)?;
        if !p.enabled {
            continue;
        }
        let total_ms = (p.distance_m / speed_mps) * 1000.0 + p.hardware_latency_ms;
        arrivals.insert(role, total_ms);
        if total_ms > ref_arr_ms {
            (ref_arr_ms, ref_dist_m, ref_ch) = (total_ms, p.distance_m, Some(role));
        }
    }

    let reference_channel =
        ref_ch.ok_or_else(|| err(E::NoEnabledSpeaker, "当前配置中没有启用任何监听音箱"))?;
    let mut channels = BTreeMap::new();
    let mut max_comp_samples = 0_u32;

    for (&role, &total_arrival_ms) in &arrivals {
        let comp_ms = (ref_arr_ms - total_arrival_ms).max(0.0);
        if comp_ms > budget_ms {
            let lbl = role.label_zh();
            return fail(
                E::CompensationDelayBudgetExceeded,
                format!("声道「{lbl}」所需延迟 {comp_ms:.3} ms 超出 {budget_ms:.3} ms"),
            );
        }
        let exact = (comp_ms / 1000.0) * sr_hz;
        let (int_s, frac_s, real_s) = match rounding_mode {
            DelayRoundingMode::SubSampleFractional => {
                let f = exact.floor().max(0.0);
                (f as u32, (exact - f).clamp(0.0, 1.0), exact)
            }
            DelayRoundingMode::NearestSample => {
                let r = exact.round().max(0.0);
                (r as u32, 0.0, r)
            }
        };
        max_comp_samples = max_comp_samples.max(int_s);
        channels.insert(
            role,
            ChannelDelayResult {
                role,
                compensation_delay_ms: comp_ms,
                integer_delay_samples: int_s,
                fractional_delay_samples: frac_s,
                residual_timing_error_us: ((real_s - exact) / sr_hz) * 1_000_000.0,
                is_reference_farthest: role == reference_channel,
            },
        );
    }

    Ok(DelayAlignmentPlan {
        speed_of_sound_mps: speed_mps,
        reference_channel,
        reference_distance_m: ref_dist_m,
        reference_arrival_ms: ref_arr_ms,
        max_compensation_samples: max_comp_samples,
        channels,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SplReferenceStandard {
    DolbyAtmosMusic79,
    ItuBs1116Broadcast78,
    NearfieldStudio76,
    Custom { target_spl_dbc: f64, ref_dbfs: f64 },
}

impl SplReferenceStandard {
    pub fn validate(&self) -> Res<()> {
        if let Self::Custom {
            target_spl_dbc: t,
            ref_dbfs: r,
        } = *self
        {
            let _ = rng("目标声压级", t, 60.0, 95.0)?;
            let _ = rng("参考电平", r, -30.0, -6.0)?;
        }
        Ok(())
    }

    pub fn target_spl_dbc(&self) -> f64 {
        match *self {
            Self::DolbyAtmosMusic79 => 79.0,
            Self::ItuBs1116Broadcast78 => 78.0,
            Self::NearfieldStudio76 => 76.0,
            Self::Custom { target_spl_dbc, .. } => target_spl_dbc,
        }
    }

    pub fn reference_pink_noise_dbfs(&self) -> f64 {
        match *self {
            Self::Custom { ref_dbfs, .. } => ref_dbfs,
            _ => -20.0,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match *self {
            Self::DolbyAtmosMusic79 => "杜比全景声音乐 79 dBC",
            Self::ItuBs1116Broadcast78 => "广播监听标准 78 dBC",
            Self::NearfieldStudio76 => "近场控制室 76 dBC",
            Self::Custom { .. } => "自定义声压级基准",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelSplTrimSpec {
    pub role: SpeakerRole,
    pub measured_spl_dbc: f64,
    pub manual_trim_db: f64,
    pub lfe_in_band_offset_db: f64,
    pub muted: bool,
}

impl ChannelSplTrimSpec {
    pub fn calibrated(role: SpeakerRole, measured_spl_dbc: f64) -> Res<Self> {
        let spl = rng("实测声压级", measured_spl_dbc, 40.0, 115.0)?;
        Ok(Self {
            role,
            measured_spl_dbc: spl,
            manual_trim_db: 0.0,
            lfe_in_band_offset_db: if role.is_lfe() { 10.0 } else { 0.0 },
            muted: false,
        })
    }

    pub fn validate(&self) -> Res<()> {
        let _ = rng("实测声压级", self.measured_spl_dbc, 40.0, 115.0)?;
        let trim = finite("手动微调", self.manual_trim_db)?;
        if !(MIN_SPL_TRIM_DB..=MAX_SPL_TRIM_DB).contains(&trim) {
            let lbl = self.role.label_zh();
            return fail(
                E::TrimOutOfBounds,
                format!("声道「{lbl}」微调 {trim:.2} dB 超出 ±12 dB 范围"),
            );
        }
        let lfe_max = if self.role.is_lfe() { 12.0 } else { 0.0 };
        let _ = rng("超低频偏置", self.lfe_in_band_offset_db, 0.0, lfe_max)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadroomSafetyPolicy {
    pub min_trim_db: f64,
    pub max_trim_db: f64,
    pub safety_ceiling_dbfs: f64,
    pub max_positive_eq_boost_db: f64,
    pub auto_global_attenuation_enabled: bool,
    pub protect_max_spl_dbc: f64,
}

impl HeadroomSafetyPolicy {
    pub fn studio_default() -> Self {
        Self {
            min_trim_db: MIN_SPL_TRIM_DB,
            max_trim_db: MAX_SPL_TRIM_DB,
            safety_ceiling_dbfs: -1.0,
            max_positive_eq_boost_db: 6.0,
            auto_global_attenuation_enabled: true,
            protect_max_spl_dbc: 105.0,
        }
    }

    pub fn validate(&self) -> Res<()> {
        let lo = rng("微调下限", self.min_trim_db, MIN_SPL_TRIM_DB, 0.0)?;
        let hi = rng("微调上限", self.max_trim_db, 0.0, MAX_SPL_TRIM_DB)?;
        if lo > hi {
            return fail(
                E::OutOfRange,
                format!("微调下限 {lo:.2} dB 不得高于上限 {hi:.2} dB"),
            );
        }
        let _ = rng("净空上限", self.safety_ceiling_dbfs, -12.0, -0.1)?;
        let _ = rng("均衡提升上限", self.max_positive_eq_boost_db, 0.0, 12.0)?;
        let _ = rng("声压保护上限", self.protect_max_spl_dbc, 80.0, 110.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelGainPlan {
    pub role: SpeakerRole,
    pub applied_trim_db: f64,
    pub net_digital_gain_db: f64,
    pub net_linear_gain: f64,
    pub projected_peak_dbfs: f64,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplTrimBudgetReport {
    pub target_spl_dbc: f64,
    pub global_headroom_shift_db: f64,
    pub min_headroom_margin_db: f64,
    pub channels: BTreeMap<SpeakerRole, ChannelGainPlan>,
    pub warnings_zh: Vec<String>,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EqFilterKind {
    PeakBell = 1,
    LowShelf = 2,
    HighShelf = 3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomEqBand {
    pub band_index: u8,
    pub enabled: bool,
    pub kind: EqFilterKind,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
}

impl RoomEqBand {
    pub fn validate(&self, ch: &'static str, sr: SampleRateSpec, max_boost: f64) -> Res<()> {
        let freq = rng("均衡频点", self.freq_hz, MIN_EQ_FREQ_HZ, MAX_EQ_FREQ_HZ)?;
        let nyq = sr.nyquist_hz();
        if freq >= nyq * 0.98 {
            let m = format!("声道「{ch}」频点 {freq:.1} Hz 超出奈奎斯特 {nyq:.1} Hz");
            return fail(E::EqNyquistViolation, m);
        }
        let gain = rng("均衡增益", self.gain_db, -18.0, 12.0)?;
        if self.enabled && gain > max_boost {
            let m = format!("声道「{ch}」正向提升 {gain:.2} dB 超出 {max_boost:.2} dB");
            return fail(E::EqPositiveBoostExceeded, m);
        }
        let _ = rng("均衡 Q 值", self.q, 0.20, 24.0)?;
        Ok(())
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate: SampleRateSpec) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let sr = sample_rate.hz_f64();
        let (sin_w0, cos_w0) = (2.0 * PI * self.freq_hz / sr).sin_cos();
        let alpha = sin_w0 / (2.0 * self.q);
        let a = 10.0_f64.powf(self.gain_db / 40.0);
        let (ap, am, s) = (a + 1.0, a - 1.0, 2.0 * a.sqrt() * alpha);
        let (b, den) = match self.kind {
            EqFilterKind::PeakBell => (
                [1.0 + alpha * a, -2.0 * cos_w0, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * cos_w0, 1.0 - alpha / a],
            ),
            EqFilterKind::LowShelf | EqFilterKind::HighShelf => {
                let sg = match self.kind {
                    EqFilterKind::HighShelf => 1.0,
                    _ => -1.0,
                };
                let (c1, c2) = (sg * am * cos_w0, sg * ap * cos_w0);
                let num = [
                    a * (ap + c1 + s),
                    -2.0 * sg * a * (am + c2),
                    a * (ap + c1 - s),
                ];
                (num, [ap - c1 + s, 2.0 * sg * (am - c2), ap - c1 - s])
            }
        };
        let w = 2.0 * PI * freq_hz / sr;
        let ((sw, cw), (s2w, c2w)) = (w.sin_cos(), (2.0 * w).sin_cos());
        let eval = |c: [f64; 3]| {
            let (re, im) = (c[0] + c[1] * cw + c[2] * c2w, -c[1] * sw - c[2] * s2w);
            re * re + im * im
        };
        20.0 * (eval(b) / eval(den).max(1e-24)).sqrt().max(1e-12).log10()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelRoomEqCurve {
    pub role: SpeakerRole,
    pub bypassed: bool,
    pub bands: Vec<RoomEqBand>,
}

impl ChannelRoomEqCurve {
    pub fn flat(role: SpeakerRole) -> Self {
        Self {
            role,
            bypassed: false,
            bands: Vec::new(),
        }
    }

    pub fn validate(&self, sr: SampleRateSpec, max_boost: f64) -> Res<()> {
        let lbl = self.role.label_zh();
        if self.bands.len() > 16 {
            return fail(E::TooManyEqBands, format!("声道「{lbl}」均衡频段数超限"));
        }
        let mut seen = BTreeSet::new();
        for band in &self.bands {
            if !seen.insert(band.band_index) {
                return fail(
                    E::DuplicateEqBandIndex,
                    format!("声道「{lbl}」存在重复频段编号 {}", band.band_index),
                );
            }
            band.validate(lbl, sr, max_boost)?;
        }
        Ok(())
    }

    pub fn active_band_count(&self) -> usize {
        if self.bypassed {
            return 0;
        }
        self.bands.iter().filter(|b| b.enabled).count()
    }

    pub fn evaluate_magnitude_db_at(&self, freq_hz: f64, sr: SampleRateSpec) -> f64 {
        if self.bypassed {
            return 0.0;
        }
        self.bands
            .iter()
            .map(|b| b.magnitude_db_at(freq_hz, sr))
            .sum()
    }

    pub fn estimate_peak_boost_db(&self, sr: SampleRateSpec) -> f64 {
        if self.bypassed {
            return 0.0;
        }
        let lo = MIN_EQ_FREQ_HZ.ln();
        let hi = (sr.nyquist_hz() * 0.95).min(MAX_EQ_FREQ_HZ).ln();
        let grid = (0..=48_usize).map(|i| (lo + (i as f64 / 48.0) * (hi - lo)).exp());
        let centers = self.bands.iter().filter(|b| b.enabled).map(|b| b.freq_hz);
        grid.chain(centers)
            .map(|f| self.evaluate_magnitude_db_at(f, sr))
            .fold(0.0_f64, f64::max)
    }
}

pub fn compute_spl_trim_budget(
    layout: MonitorLayoutKind,
    trims: &BTreeMap<SpeakerRole, ChannelSplTrimSpec>,
    eq_curves: &BTreeMap<SpeakerRole, ChannelRoomEqCurve>,
    standard: SplReferenceStandard,
    policy: &HeadroomSafetyPolicy,
    sample_rate: SampleRateSpec,
    global_eq_bypass: bool,
) -> Res<SplTrimBudgetReport> {
    validate_layout_channel_keys(layout, trims.keys().copied())?;
    standard.validate()?;
    policy.validate()?;

    let target_spl = standard.target_spl_dbc();
    let ref_dbfs = standard.reference_pink_noise_dbfs();
    let mut raw: BTreeMap<SpeakerRole, (f64, f64, bool)> = BTreeMap::new();
    let (mut max_pos, mut warnings_zh) = (0.0_f64, Vec::new());

    for (&role, spec) in trims {
        spec.validate()?;
        let raw_t =
            target_spl + spec.lfe_in_band_offset_db - spec.measured_spl_dbc + spec.manual_trim_db;
        let applied = raw_t.clamp(policy.min_trim_db, policy.max_trim_db);
        if (raw_t - applied).abs() > 1e-6 {
            warnings_zh.push(format!(
                "声道「{}」微调 {raw_t:.2} dB 触及限幅",
                role.label_zh()
            ));
        }
        let eq_boost = match (global_eq_bypass, eq_curves.get(&role)) {
            (false, Some(c)) => {
                c.validate(sample_rate, policy.max_positive_eq_boost_db)?;
                c.estimate_peak_boost_db(sample_rate)
            }
            _ => 0.0,
        };
        if !spec.muted {
            max_pos = max_pos.max(applied + eq_boost);
        }
        raw.insert(role, (applied, eq_boost, spec.muted));
    }

    let shift = if policy.auto_global_attenuation_enabled {
        (policy.safety_ceiling_dbfs - max_pos).min(0.0)
    } else {
        0.0
    };
    let (mut channels, mut min_margin) = (BTreeMap::new(), f64::INFINITY);

    for (&role, &(applied, eq_boost, muted)) in &raw {
        let net_gain = applied + shift;
        let peak_dbfs = if muted { -144.0 } else { net_gain + eq_boost };
        let lbl = role.label_zh();
        if !muted && peak_dbfs > policy.safety_ceiling_dbfs + 1e-6 {
            return fail(
                E::HeadroomSafetyCeilingExceeded,
                format!("声道「{lbl}」峰值 {peak_dbfs:.2} dBFS 超限"),
            );
        }
        if !muted {
            min_margin = min_margin.min(policy.safety_ceiling_dbfs - peak_dbfs);
            let s = trims.get(&role);
            let (meas, lfe_off) = s.map_or((target_spl, 0.0), |x| {
                (x.measured_spl_dbc, x.lfe_in_band_offset_db)
            });
            let proj_spl = meas + net_gain + eq_boost - ref_dbfs;
            let cap = policy.protect_max_spl_dbc + lfe_off;
            if proj_spl > cap {
                return fail(
                    E::SplProtectionCapExceeded,
                    format!("声道「{lbl}」声压级 {proj_spl:.1} dBC 超出 {cap:.1} dBC"),
                );
            }
        }
        channels.insert(
            role,
            ChannelGainPlan {
                role,
                applied_trim_db: applied,
                net_digital_gain_db: net_gain,
                net_linear_gain: if muted { 0.0 } else { db_to_linear(net_gain) },
                projected_peak_dbfs: peak_dbfs,
                muted,
            },
        );
    }

    Ok(SplTrimBudgetReport {
        target_spl_dbc: target_spl,
        global_headroom_shift_db: shift,
        min_headroom_margin_db: if min_margin.is_finite() {
            min_margin
        } else {
            0.0
        },
        channels,
        warnings_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomCalSnapshot {
    pub snapshot_id: String,
    pub display_name_zh: String,
    pub layout: MonitorLayoutKind,
    pub listener_position_m: Position3D,
    pub environment: AcousticEnvironment,
    pub sample_rate: SampleRateSpec,
    pub rounding_mode: DelayRoundingMode,
    pub delay_buffer_budget_ms: f64,
    pub spl_standard: SplReferenceStandard,
    pub headroom_policy: HeadroomSafetyPolicy,
    pub speakers: BTreeMap<SpeakerRole, SpeakerPhysicalPlacement>,
    pub trims: BTreeMap<SpeakerRole, ChannelSplTrimSpec>,
    pub eq_curves: BTreeMap<SpeakerRole, ChannelRoomEqCurve>,
    pub global_delay_bypass: bool,
    pub global_trim_bypass: bool,
    pub global_eq_bypass: bool,
}

impl RoomCalSnapshot {
    pub fn compute_delay_plan(&self) -> Res<DelayAlignmentPlan> {
        compute_delay_alignment_plan(
            self.layout,
            self.listener_position_m,
            &self.speakers,
            &self.environment,
            self.sample_rate,
            self.rounding_mode,
            self.delay_buffer_budget_ms,
        )
    }

    pub fn compute_trim_budget(&self) -> Res<SplTrimBudgetReport> {
        compute_spl_trim_budget(
            self.layout,
            &self.trims,
            &self.eq_curves,
            self.spl_standard,
            &self.headroom_policy,
            self.sample_rate,
            self.global_eq_bypass,
        )
    }

    pub fn validate(&self) -> Res<()> {
        if self.snapshot_id.trim().is_empty() || self.display_name_zh.trim().is_empty() {
            return fail(E::EmptyIdentifier, "快照编号与名称不能为空");
        }
        let lp = self.listener_position_m;
        let _ = Position3D::new(lp.x_m, lp.y_m, lp.z_m)?;
        let _ = self.compute_delay_plan()?;
        let _ = self.compute_trim_budget()?;
        for (&role, curve) in &self.eq_curves {
            if !self.speakers.contains_key(&role) {
                let (l, r) = (self.layout.label_zh(), role.label_zh());
                return fail(
                    E::UnexpectedLayoutChannel,
                    format!("布局「{l}」不含声道「{r}」"),
                );
            }
            curve.validate(
                self.sample_rate,
                self.headroom_policy.max_positive_eq_boost_db,
            )?;
        }
        Ok(())
    }

    pub fn fnv1a_fingerprint(&self) -> u64 {
        let mut h = 0xcbf29ce484222325_u64;
        fnv_u8(&mut h, self.snapshot_id.as_bytes());
        fnv_u8(&mut h, &self.sample_rate.hz().to_le_bytes());
        fnv_u8(
            &mut h,
            &[
                self.layout as u8,
                self.rounding_mode as u8,
                u8::from(self.global_delay_bypass),
                u8::from(self.global_trim_bypass),
                u8::from(self.global_eq_bypass),
            ],
        );
        let (lp, env) = (self.listener_position_m, self.environment);
        fnv_f64s(
            &mut h,
            &[
                lp.x_m,
                lp.y_m,
                lp.z_m,
                env.temperature_celsius,
                env.relative_humidity_pct,
                env.atmospheric_pressure_kpa,
                self.delay_buffer_budget_ms,
                self.spl_standard.target_spl_dbc(),
                self.spl_standard.reference_pink_noise_dbfs(),
            ],
        );
        for (&r, s) in &self.speakers {
            fnv_u8(
                &mut h,
                &[r as u8, u8::from(s.polarity_inverted), u8::from(s.enabled)],
            );
            fnv_f64s(&mut h, &[s.distance_m, s.hardware_latency_ms]);
        }
        for (&r, t) in &self.trims {
            fnv_u8(&mut h, &[r as u8, u8::from(t.muted)]);
            fnv_f64s(
                &mut h,
                &[
                    t.measured_spl_dbc,
                    t.manual_trim_db,
                    t.lfe_in_band_offset_db,
                ],
            );
        }
        for (&r, c) in &self.eq_curves {
            fnv_u8(&mut h, &[r as u8, u8::from(c.bypassed)]);
            for b in &c.bands {
                fnv_u8(&mut h, &[b.band_index, u8::from(b.enabled), b.kind as u8]);
                fnv_f64s(&mut h, &[b.freq_hz, b.gain_db, b.q]);
            }
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProcessingContext {
    LiveMonitoring,
    RealTimeAudition,
    OfflineBounceExport,
    StemBatchExport,
    AdmBwfMasterExport,
    LoudnessMeterPreCheck,
}

impl ProcessingContext {
    pub fn is_export_or_render(self) -> bool {
        !matches!(self, Self::LiveMonitoring | Self::RealTimeAudition)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LiveMonitoring => "控制室实时监听",
            Self::RealTimeAudition => "实时试听回放",
            Self::OfflineBounceExport => "离线并轨导出",
            Self::StemBatchExport => "分轨批量导出",
            Self::AdmBwfMasterExport => "全景声 ADM/BWF 母带导出",
            Self::LoudnessMeterPreCheck => "离线响度合规预检",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassStageState {
    Active,
    UserBypassed,
    ExportAutoBypassed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportBypassContract {
    pub enforce_delay_bypass_on_export: bool,
    pub enforce_trim_bypass_on_export: bool,
    pub enforce_room_eq_bypass_on_export: bool,
    pub enforce_polarity_reset_on_export: bool,
}

impl ExportBypassContract {
    pub fn strict_default() -> Self {
        Self {
            enforce_delay_bypass_on_export: true,
            enforce_trim_bypass_on_export: true,
            enforce_room_eq_bypass_on_export: true,
            enforce_polarity_reset_on_export: true,
        }
    }

    pub fn verify_for_context(&self, ctx: ProcessingContext) -> Res<()> {
        if !ctx.is_export_or_render() {
            return Ok(());
        }
        let flags = [
            (self.enforce_delay_bypass_on_export, "对齐延迟"),
            (self.enforce_trim_bypass_on_export, "声压级微调"),
            (self.enforce_room_eq_bypass_on_export, "房间校准均衡"),
            (self.enforce_polarity_reset_on_export, "监听极性反转"),
        ];
        for (ok, stage) in flags {
            if !ok {
                return fail(
                    E::ExportBypassContractViolation,
                    format!("「{}」未旁路「{stage}」", ctx.label_zh()),
                );
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveMonitorChainState {
    pub context: ProcessingContext,
    pub delay_stage: BypassStageState,
    pub trim_stage: BypassStageState,
    pub room_eq_stage: BypassStageState,
    pub polarity_stage: BypassStageState,
    pub effective_delay_samples: BTreeMap<SpeakerRole, u32>,
    pub effective_linear_gains: BTreeMap<SpeakerRole, f64>,
    pub effective_polarity_inverted: BTreeMap<SpeakerRole, bool>,
    pub active_room_eq_bands: usize,
    pub bit_transparent_guaranteed: bool,
    pub audit_summary_zh: String,
}

pub fn evaluate_effective_monitor_chain(
    snapshot: &RoomCalSnapshot,
    context: ProcessingContext,
    contract: &ExportBypassContract,
) -> Res<EffectiveMonitorChainState> {
    snapshot.validate()?;
    contract.verify_for_context(context)?;
    let delay_plan = snapshot.compute_delay_plan()?;
    let trim_report = snapshot.compute_trim_budget()?;
    let is_exp = context.is_export_or_render();
    let stage = |byp: bool| match (is_exp, byp) {
        (true, _) => BypassStageState::ExportAutoBypassed,
        (false, true) => BypassStageState::UserBypassed,
        (false, false) => BypassStageState::Active,
    };
    let delay_stage = stage(snapshot.global_delay_bypass);
    let trim_stage = stage(snapshot.global_trim_bypass);
    let room_eq_stage = stage(snapshot.global_eq_bypass);
    let any_inv = snapshot
        .speakers
        .values()
        .any(|s| s.enabled && s.polarity_inverted);
    let polarity_stage = stage(!any_inv);

    let (mut delays, mut gains, mut polarities) =
        (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let (mut eq_bands, act) = (0_usize, BypassStageState::Active);
    for &r in snapshot.layout.channels() {
        let d = delay_plan
            .channels
            .get(&r)
            .map_or(0, |c| c.integer_delay_samples);
        let g = trim_report
            .channels
            .get(&r)
            .map_or(1.0, |c| c.net_linear_gain);
        let inv = !is_exp
            && snapshot
                .speakers
                .get(&r)
                .is_some_and(|s| s.enabled && s.polarity_inverted);
        delays.insert(r, if delay_stage == act { d } else { 0 });
        gains.insert(r, if trim_stage == act { g } else { 1.0 });
        polarities.insert(r, inv);
        if room_eq_stage == act {
            eq_bands += snapshot
                .eq_curves
                .get(&r)
                .map_or(0, ChannelRoomEqCurve::active_band_count);
        }
    }

    let bit_transparent = delays.values().all(|&d| d == 0)
        && gains.values().all(|&g| (g - 1.0).abs() <= 1e-12)
        && polarities.values().all(|&p| !p)
        && eq_bands == 0;
    let ctx_lbl = context.label_zh();
    let audit_summary_zh = if is_exp {
        format!("「{ctx_lbl}」已强制自动旁路对齐延迟、声压级微调、房间均衡与极性反转")
    } else {
        format!(
            "「{ctx_lbl}」生效：房间均衡 {eq_bands} 段，最大对齐延迟 {} 样本，净空偏移 {:.2} dB",
            delay_plan.max_compensation_samples, trim_report.global_headroom_shift_db
        )
    };

    Ok(EffectiveMonitorChainState {
        context,
        delay_stage,
        trim_stage,
        room_eq_stage,
        polarity_stage,
        effective_delay_samples: delays,
        effective_linear_gains: gains,
        effective_polarity_inverted: polarities,
        active_room_eq_bands: eq_bands,
        bit_transparent_guaranteed: bit_transparent,
        audit_summary_zh,
    })
}

pub fn verify_export_bit_transparency(s: &EffectiveMonitorChainState) -> Res<()> {
    if !s.context.is_export_or_render() {
        return Ok(());
    }
    let exp = BypassStageState::ExportAutoBypassed;
    if [
        s.delay_stage,
        s.trim_stage,
        s.room_eq_stage,
        s.polarity_stage,
    ]
    .iter()
    .any(|&st| st != exp)
    {
        return fail(E::ExportTransparencyCheckFailed, "存在未自动旁路的校准阶段");
    }
    let ok = s.effective_delay_samples.values().all(|&d| d == 0)
        && s.effective_linear_gains
            .values()
            .all(|&g| (g - 1.0).abs() <= 1e-12)
        && s.effective_polarity_inverted.values().all(|&i| !i)
        && s.active_room_eq_bands == 0
        && s.bit_transparent_guaranteed;
    if !ok {
        return fail(
            E::ExportTransparencyCheckFailed,
            "离线导出链路未满足逐比特透明条件",
        );
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotSwitchReceipt {
    pub active_snapshot_id: String,
    pub crossfade_samples: u32,
    pub max_delay_delta_samples: u32,
    pub active_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomCalSnapshotBank {
    pub snapshots: BTreeMap<String, RoomCalSnapshot>,
    pub active_snapshot_id: Option<String>,
    pub crossfade_ms: f64,
    pub switch_history: Vec<SnapshotSwitchReceipt>,
}

impl RoomCalSnapshotBank {
    pub fn new(crossfade_ms: f64) -> Res<Self> {
        Ok(Self {
            snapshots: BTreeMap::new(),
            active_snapshot_id: None,
            crossfade_ms: rng("淡变时长", crossfade_ms, 5.0, 250.0)?,
            switch_history: Vec::new(),
        })
    }

    pub fn upsert_snapshot(&mut self, snapshot: RoomCalSnapshot) -> Res<u64> {
        snapshot.validate()?;
        if !self.snapshots.contains_key(&snapshot.snapshot_id) && self.snapshots.len() >= 16 {
            return fail(E::SnapshotBankFull, "快照库已满，最多保存 16 个快照");
        }
        let fp = snapshot.fnv1a_fingerprint();
        let id = snapshot.snapshot_id.clone();
        self.snapshots.insert(id.clone(), snapshot);
        if self.active_snapshot_id.is_none() {
            self.active_snapshot_id = Some(id);
        }
        Ok(fp)
    }

    pub fn switch_to(
        &mut self,
        target_id: &str,
        context: ProcessingContext,
        allow_layout_change: bool,
    ) -> Res<SnapshotSwitchReceipt> {
        if context.is_export_or_render() {
            return fail(
                E::SnapshotSwitchBlockedDuringExport,
                format!("「{}」模式禁止切换快照", context.label_zh()),
            );
        }
        let target = self
            .snapshots
            .get(target_id)
            .ok_or_else(|| err(E::SnapshotNotFound, format!("未找到快照「{target_id}」")))?;
        target.validate()?;

        let prev_id = self.active_snapshot_id.clone();
        let t_delay = target.compute_delay_plan()?;
        let mut max_delta = t_delay.max_compensation_samples;

        if let Some(cur) = prev_id.as_ref().and_then(|id| self.snapshots.get(id)) {
            if !allow_layout_change && cur.layout != target.layout {
                let (tl, cl) = (target.layout.label_zh(), cur.layout.label_zh());
                return fail(
                    E::SnapshotLayoutMismatch,
                    format!("目标布局「{tl}」与当前「{cl}」不兼容"),
                );
            }
            let p_delay = cur.compute_delay_plan()?;
            let prev_s = |r| {
                p_delay
                    .channels
                    .get(&r)
                    .map_or(0, |p| p.integer_delay_samples)
            };
            max_delta = t_delay
                .channels
                .iter()
                .map(|(&r, c)| c.integer_delay_samples.abs_diff(prev_s(r)))
                .max()
                .unwrap_or(0);
        }

        let receipt = SnapshotSwitchReceipt {
            active_snapshot_id: target.snapshot_id.clone(),
            crossfade_samples: ((self.crossfade_ms / 1000.0) * target.sample_rate.hz_f64()).round()
                as u32,
            max_delay_delta_samples: max_delta,
            active_fingerprint: target.fnv1a_fingerprint(),
        };
        self.active_snapshot_id = Some(target.snapshot_id.clone());
        self.switch_history.push(receipt.clone());
        Ok(receipt)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomCalibrationAuditReport {
    pub snapshot_id: String,
    pub fingerprint: u64,
    pub delay_plan: DelayAlignmentPlan,
    pub effective_chain: EffectiveMonitorChainState,
    pub compliant: bool,
    pub notes_zh: Vec<String>,
}

pub fn audit_room_calibration_snapshot(
    snapshot: &RoomCalSnapshot,
    context: ProcessingContext,
    contract: &ExportBypassContract,
) -> Res<RoomCalibrationAuditReport> {
    let effective_chain = evaluate_effective_monitor_chain(snapshot, context, contract)?;
    verify_export_bit_transparency(&effective_chain)?;
    let delay_plan = snapshot.compute_delay_plan()?;
    let trim_budget = snapshot.compute_trim_budget()?;
    let ref_ch = delay_plan.reference_channel.label_zh();
    let std_lbl = snapshot.spl_standard.label_zh();
    let mut notes_zh = vec![
        format!(
            "基准声道「{ref_ch}」（{:.2} m / {:.3} ms），声速 {:.2} m/s",
            delay_plan.reference_distance_m,
            delay_plan.reference_arrival_ms,
            delay_plan.speed_of_sound_mps
        ),
        format!(
            "参考「{std_lbl}」，净空偏移 {:.2} dB，余量 {:.2} dB",
            trim_budget.global_headroom_shift_db, trim_budget.min_headroom_margin_db
        ),
        effective_chain.audit_summary_zh.clone(),
    ];
    notes_zh.extend(trim_budget.warnings_zh.iter().cloned());
    Ok(RoomCalibrationAuditReport {
        snapshot_id: snapshot.snapshot_id.clone(),
        fingerprint: snapshot.fnv1a_fingerprint(),
        delay_plan,
        effective_chain,
        compliant: true,
        notes_zh,
    })
}

fn validate_layout_channel_keys<I: IntoIterator<Item = SpeakerRole>>(
    layout: MonitorLayoutKind,
    keys: I,
) -> Res<()> {
    let provided: BTreeSet<SpeakerRole> = keys.into_iter().collect();
    if provided.is_empty() {
        return fail(E::EmptySpeakerSet, "监听音箱配置集合为空");
    }
    let expected: BTreeSet<SpeakerRole> = layout.channels().iter().copied().collect();
    let l = layout.label_zh();
    if let Some(&req) = expected.difference(&provided).next() {
        return fail(
            E::MissingLayoutChannel,
            format!("布局「{l}」缺少声道「{}」", req.label_zh()),
        );
    }
    if let Some(&extra) = provided.difference(&expected).next() {
        return fail(
            E::UnexpectedLayoutChannel,
            format!("布局「{l}」含多余声道「{}」", extra.label_zh()),
        );
    }
    Ok(())
}

fn build_snapshot(
    id: &str,
    name: &str,
    layout: MonitorLayoutKind,
    rounding: DelayRoundingMode,
    std: SplReferenceStandard,
    rows: &[(SpeakerRole, f64, f64, f64)],
    eq_specs: &[(SpeakerRole, EqFilterKind, f64, f64, f64)],
) -> Res<RoomCalSnapshot> {
    let (mut speakers, mut trims, mut eq_curves) =
        (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for &(role, dist, hw_ms, spl) in rows {
        let mut p = SpeakerPhysicalPlacement::from_distance(role, dist)?;
        p.hardware_latency_ms = hw_ms;
        speakers.insert(role, p);
        trims.insert(role, ChannelSplTrimSpec::calibrated(role, spl)?);
        eq_curves.insert(role, ChannelRoomEqCurve::flat(role));
    }
    for &(role, kind, freq_hz, gain_db, q) in eq_specs {
        if let Some(c) = eq_curves.get_mut(&role) {
            c.bands.push(RoomEqBand {
                band_index: (c.bands.len() + 1) as u8,
                enabled: true,
                kind,
                freq_hz,
                gain_db,
                q,
            });
        }
    }
    let snap = RoomCalSnapshot {
        snapshot_id: String::from(id),
        display_name_zh: String::from(name),
        layout,
        listener_position_m: Position3D::origin(),
        environment: AcousticEnvironment::standard_studio(),
        sample_rate: SampleRateSpec::Hz48000,
        rounding_mode: rounding,
        delay_buffer_budget_ms: 60.0,
        spl_standard: std,
        headroom_policy: HeadroomSafetyPolicy::studio_default(),
        speakers,
        trims,
        eq_curves,
        global_delay_bypass: false,
        global_trim_bypass: false,
        global_eq_bypass: false,
    };
    snap.validate()?;
    Ok(snap)
}

pub fn build_reference_nearfield_20_snapshot() -> Res<RoomCalSnapshot> {
    use {EqFilterKind as F, SpeakerRole as R};
    let rows = [(R::Left, 1.85, 0.0, 76.4), (R::Right, 1.92, 0.0, 75.8)];
    let eq = [
        (R::Left, F::PeakBell, 63.0, -4.2, 4.5),
        (R::Left, F::PeakBell, 145.0, 2.1, 2.2),
        (R::Right, F::PeakBell, 68.0, -3.6, 4.0),
    ];
    build_snapshot(
        "nearfield_20_main",
        "近场立体声主监听校准",
        MonitorLayoutKind::Stereo20,
        DelayRoundingMode::SubSampleFractional,
        SplReferenceStandard::NearfieldStudio76,
        &rows,
        &eq,
    )
}

pub fn build_reference_surround_51_snapshot() -> Res<RoomCalSnapshot> {
    use SpeakerRole as R;
    let rows = [
        (R::Left, 2.40, 0.0, 78.2),
        (R::Right, 2.42, 0.0, 78.5),
        (R::Center, 2.28, 0.0, 79.1),
        (R::Lfe, 2.65, 2.5, 87.4),
        (R::LeftSurround, 1.95, 0.0, 77.6),
        (R::RightSurround, 1.98, 0.0, 77.9),
    ];
    build_snapshot(
        "surround_51_broadcast",
        "环绕声 5.1 广播控制室校准",
        MonitorLayoutKind::Surround51,
        DelayRoundingMode::NearestSample,
        SplReferenceStandard::ItuBs1116Broadcast78,
        &rows,
        &[],
    )
}

pub fn build_reference_atmos_714_snapshot() -> Res<RoomCalSnapshot> {
    use {EqFilterKind as F, SpeakerRole as R};
    let rows = [
        (R::Left, 3.10, 0.4, 79.2),
        (R::Right, 3.12, 0.4, 78.9),
        (R::Center, 2.95, 0.4, 79.5),
        (R::Lfe, 3.35, 3.0, 88.2),
        (R::LeftSurround, 2.45, 0.4, 78.1),
        (R::RightSurround, 2.48, 0.4, 78.4),
        (R::LeftRear, 2.70, 0.4, 78.7),
        (R::RightRear, 2.72, 0.4, 78.5),
        (R::TopFrontLeft, 2.35, 0.4, 77.8),
        (R::TopFrontRight, 2.36, 0.4, 77.9),
        (R::TopRearLeft, 2.40, 0.4, 78.0),
        (R::TopRearRight, 2.42, 0.4, 78.2),
    ];
    let eq: Vec<_> = rows
        .iter()
        .map(|&(r, _, _, _)| match r {
            R::Lfe => (r, F::PeakBell, 48.0, -5.5, 5.0),
            _ => (r, F::HighShelf, 8000.0, -1.2, 0.71),
        })
        .collect();
    build_snapshot(
        "atmos_714_music_cal",
        "全景声 7.1.4 音乐混音校准",
        MonitorLayoutKind::Atmos714,
        DelayRoundingMode::SubSampleFractional,
        SplReferenceStandard::DolbyAtmosMusic79,
        &rows,
        &eq,
    )
}

#[cfg(test)]
mod tests;
