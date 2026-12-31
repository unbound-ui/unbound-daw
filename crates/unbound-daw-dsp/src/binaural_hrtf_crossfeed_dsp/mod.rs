#[cfg(test)]
mod tests;

use core::f64::consts::PI;
use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MIN_HEAD_RADIUS_M: f64 = 0.05;
pub const MAX_HEAD_RADIUS_M: f64 = 0.14;
pub const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
pub const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
pub const MIN_CROSSFEED_CUTOFF_HZ: f64 = 150.0;
pub const MAX_CROSSFEED_CUTOFF_HZ: f64 = 4_000.0;
pub const MIN_SPEAKER_ANGLE_DEG: f64 = 5.0;
pub const MAX_SPEAKER_ANGLE_DEG: f64 = 60.0;
pub const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
pub const MAX_OUTPUT_GAIN_DB: f64 = 12.0;
pub const DENORMAL_THRESHOLD: f64 = 1.0e-20;
pub const OUTPUT_CEILING: f64 = 4.0;
pub const MAX_ITD_DELAY_SAMPLES: usize = 512;
pub const MAX_CROSSFEED_DELAY_SAMPLES: usize = 512;
pub const MAX_REFLECTION_SAMPLES: usize = 1024;
const SMOOTHING_TIME_MS: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorRoutingMode {
    Bypass,
    BinauralHrtf,
    NearFieldCrossfeed,
    AutoInterlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfeedPreset {
    StudioNearField,
    BauerBs2b,
    ChuMoy,
    WideRoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub const fn reflection_send(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.08,
            Self::Mid => 0.16,
            Self::Far => 0.26,
        }
    }

    pub const fn distance_attenuation(self) -> f64 {
        match self {
            Self::Off => 1.0,
            Self::Near => 1.0,
            Self::Mid => 0.89,
            Self::Far => 0.78,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinauralCrossfeedError {
    InvalidSampleRate,
    NonFiniteParameter,
    HeadRadiusOutOfRange,
    AzimuthOutOfRange,
    ElevationOutOfRange,
    CrossfeedAmountOutOfRange,
    CutoffOutOfRange,
    SpeakerAngleOutOfRange,
    BlockLengthMismatch,
    DelayCapacityExceeded,
    OutputGainOutOfRange,
}

impl BinauralCrossfeedError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出有效范围（8000 Hz 至 384000 Hz）",
            Self::NonFiniteParameter => "参数包含非法数值（NaN 或无穷大）",
            Self::HeadRadiusOutOfRange => "头模半径超出有效范围（0.05 m 至 0.14 m）",
            Self::AzimuthOutOfRange => "方位角超出有效范围（-180° 至 180°）",
            Self::ElevationOutOfRange => "仰角超出有效范围（-45° 至 90°）",
            Self::CrossfeedAmountOutOfRange => "交叉馈送强度超出有效范围（0.0 至 1.0）",
            Self::CutoffOutOfRange => "头影滤波截止频率超出有效范围（150 Hz 至 4000 Hz）",
            Self::SpeakerAngleOutOfRange => "近场扬声器半张角超出有效范围（5° 至 60°）",
            Self::BlockLengthMismatch => "输入与输出缓冲长度不一致",
            Self::DelayCapacityExceeded => "延迟线容量不足以容纳当前采样率下的 ITD 延迟",
            Self::OutputGainOutOfRange => "输出补偿增益超出有效范围（-24 dB 至 12 dB）",
        }
    }
}

impl fmt::Display for BinauralCrossfeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for BinauralCrossfeedError {}

#[inline]
pub fn flush_denormal(x: f64) -> f64 {
    if x == 0.0 || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn sanitize_sample(x: f64) -> (f64, bool) {
    if !x.is_finite() {
        return (0.0, true);
    }
    let cleaned = flush_denormal(x);
    if cleaned > OUTPUT_CEILING {
        (OUTPUT_CEILING, false)
    } else if cleaned < -OUTPUT_CEILING {
        (-OUTPUT_CEILING, false)
    } else if cleaned == 0.0 {
        (0.0, false)
    } else {
        (cleaned, false)
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[inline]
pub fn woodworth_schlosberg_itd_seconds(
    azimuth_rad: f64,
    elevation_rad: f64,
    head_radius_m: f64,
    speed_of_sound_mps: f64,
) -> f64 {
    if !azimuth_rad.is_finite()
        || !elevation_rad.is_finite()
        || !head_radius_m.is_finite()
        || !speed_of_sound_mps.is_finite()
        || speed_of_sound_mps <= 0.0
    {
        return 0.0;
    }
    let lateral = (azimuth_rad.sin() * elevation_rad.cos()).clamp(-1.0, 1.0);
    let abs_lat = lateral.abs();
    let angle = abs_lat.asin();
    let magnitude = (head_radius_m / speed_of_sound_mps) * (abs_lat + angle);
    if lateral >= 0.0 {
        magnitude
    } else {
        -magnitude
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldCrossfeedConfig {
    pub speaker_angle_deg: f64,
    pub crossfeed_amount: f64,
    pub cutoff_hz: f64,
    pub allpass_compensation: bool,
}

impl NearFieldCrossfeedConfig {
    pub const fn from_preset(preset: CrossfeedPreset) -> Self {
        match preset {
            CrossfeedPreset::StudioNearField => Self {
                speaker_angle_deg: 30.0,
                crossfeed_amount: 0.28,
                cutoff_hz: 700.0,
                allpass_compensation: true,
            },
            CrossfeedPreset::BauerBs2b => Self {
                speaker_angle_deg: 30.0,
                crossfeed_amount: 0.35,
                cutoff_hz: 700.0,
                allpass_compensation: true,
            },
            CrossfeedPreset::ChuMoy => Self {
                speaker_angle_deg: 30.0,
                crossfeed_amount: 0.30,
                cutoff_hz: 650.0,
                allpass_compensation: false,
            },
            CrossfeedPreset::WideRoom => Self {
                speaker_angle_deg: 45.0,
                crossfeed_amount: 0.22,
                cutoff_hz: 850.0,
                allpass_compensation: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), BinauralCrossfeedError> {
        if !self.speaker_angle_deg.is_finite()
            || !self.crossfeed_amount.is_finite()
            || !self.cutoff_hz.is_finite()
        {
            return Err(BinauralCrossfeedError::NonFiniteParameter);
        }
        if !(MIN_SPEAKER_ANGLE_DEG..=MAX_SPEAKER_ANGLE_DEG).contains(&self.speaker_angle_deg) {
            return Err(BinauralCrossfeedError::SpeakerAngleOutOfRange);
        }
        if !(0.0..=1.0).contains(&self.crossfeed_amount) {
            return Err(BinauralCrossfeedError::CrossfeedAmountOutOfRange);
        }
        if !(MIN_CROSSFEED_CUTOFF_HZ..=MAX_CROSSFEED_CUTOFF_HZ).contains(&self.cutoff_hz) {
            return Err(BinauralCrossfeedError::CutoffOutOfRange);
        }
        Ok(())
    }
}

impl Default for NearFieldCrossfeedConfig {
    fn default() -> Self {
        Self::from_preset(CrossfeedPreset::StudioNearField)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralHrtfConfig {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub head_radius_m: f64,
    pub distance_mode: BinauralDistanceMode,
}

impl BinauralHrtfConfig {
    pub fn validate(&self) -> Result<(), BinauralCrossfeedError> {
        if !self.azimuth_deg.is_finite()
            || !self.elevation_deg.is_finite()
            || !self.head_radius_m.is_finite()
        {
            return Err(BinauralCrossfeedError::NonFiniteParameter);
        }
        if !(-180.0..=180.0).contains(&self.azimuth_deg) {
            return Err(BinauralCrossfeedError::AzimuthOutOfRange);
        }
        if !(-45.0..=90.0).contains(&self.elevation_deg) {
            return Err(BinauralCrossfeedError::ElevationOutOfRange);
        }
        if !(MIN_HEAD_RADIUS_M..=MAX_HEAD_RADIUS_M).contains(&self.head_radius_m) {
            return Err(BinauralCrossfeedError::HeadRadiusOutOfRange);
        }
        Ok(())
    }
}

impl Default for BinauralHrtfConfig {
    fn default() -> Self {
        Self {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            distance_mode: BinauralDistanceMode::Near,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorTelemetry {
    pub mode: MonitorRoutingMode,
    pub crossfeed_auto_bypassed: bool,
    pub left_rms: f32,
    pub right_rms: f32,
    pub peak_abs: f32,
    pub itd_samples: f64,
    pub sanitized_event_count: u64,
    pub processed_frames: u64,
}

impl Default for MonitorTelemetry {
    fn default() -> Self {
        Self {
            mode: MonitorRoutingMode::NearFieldCrossfeed,
            crossfeed_auto_bypassed: false,
            left_rms: 0.0,
            right_rms: 0.0,
            peak_abs: 0.0,
            itd_samples: 0.0,
            sanitized_event_count: 0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FractionalDelayLine<const N: usize> {
    buffer: [f64; N],
    write_pos: usize,
}

impl<const N: usize> FractionalDelayLine<N> {
    pub const fn new() -> Self {
        Self {
            buffer: [0.0; N],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    pub fn push(&mut self, sample: f64) {
        let idx = self.write_pos % N;
        self.buffer[idx] = flush_denormal(sample);
        self.write_pos = (idx + 1) % N;
    }

    #[inline]
    pub fn read_lagrange4(&self, delay_samples: f64) -> f64 {
        let max_delay = (N.saturating_sub(5)) as f64;
        let clamped = delay_samples.clamp(2.0, max_delay);
        let d_floor = clamped.floor();
        let frac = clamped - d_floor;
        let base_delay = d_floor as usize;
        let read_center = (self.write_pos + N - base_delay) % N;

        let y0 = self.buffer[(read_center + N - 2) % N];
        let y1 = self.buffer[(read_center + N - 1) % N];
        let y2 = self.buffer[read_center];
        let y3 = self.buffer[(read_center + 1) % N];
        let y4 = self.buffer[(read_center + 2) % N];

        let x = frac - 0.0;
        let c0 = (x - 1.0) * (x - 2.0) * (x - 3.0) * (x - 4.0) / 24.0;
        let c1 = -x * (x - 2.0) * (x - 3.0) * (x - 4.0) / 6.0;
        let c2 = x * (x - 1.0) * (x - 3.0) * (x - 4.0) / 4.0;
        let c3 = -x * (x - 1.0) * (x - 2.0) * (x - 4.0) / 6.0;
        let c4 = x * (x - 1.0) * (x - 2.0) * (x - 3.0) / 24.0;

        flush_denormal(c0 * y4 + c1 * y3 + c2 * y2 + c3 * y1 + c4 * y0)
    }

    #[inline]
    pub fn read_linear(&self, delay_samples: f64) -> f64 {
        let max_delay = (N.saturating_sub(2)) as f64;
        let clamped = delay_samples.clamp(0.0, max_delay);
        let d_floor = clamped.floor();
        let frac = clamped - d_floor;
        let base = d_floor as usize;
        let idx0 = (self.write_pos + N - 1 - base) % N;
        let idx1 = (idx0 + N - 1) % N;
        let s0 = self.buffer[idx0];
        let s1 = self.buffer[idx1];
        flush_denormal(s0 + frac * (s1 - s0))
    }
}

impl<const N: usize> Default for FractionalDelayLine<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BrownDudaHeadShadow {
    a0: f64,
    a1: f64,
    b1: f64,
    x1: f64,
    y1: f64,
}

impl BrownDudaHeadShadow {
    pub const fn new() -> Self {
        Self {
            a0: 1.0,
            a1: 0.0,
            b1: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    pub fn configure(&mut self, sample_rate: f64, theta_rad: f64, head_radius_m: f64) {
        let theta = theta_rad.clamp(0.0, PI);
        let theta0 = 150.0_f64.to_radians();
        let alpha_min = 0.1;
        let alpha = (1.0 + alpha_min * 0.5) + (1.0 - alpha_min * 0.5) * (theta / theta0 * PI).cos();
        let omega0 = DEFAULT_SPEED_OF_SOUND_MPS / head_radius_m.max(MIN_HEAD_RADIUS_M);
        let k = omega0 / sample_rate.max(MIN_SAMPLE_RATE_HZ);
        let inv = 1.0 / (k + 1.0);
        self.a0 = (alpha + k) * inv;
        self.a1 = (k - alpha) * inv;
        self.b1 = (1.0 - k) * inv;
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.a0 * x + self.a1 * self.x1 + self.b1 * self.y1;
        self.x1 = flush_denormal(x);
        self.y1 = flush_denormal(y);
        self.y1
    }
}

impl Default for BrownDudaHeadShadow {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OnePoleLowpass {
    coeff: f64,
    state: f64,
}

impl OnePoleLowpass {
    pub const fn new() -> Self {
        Self {
            coeff: 0.1,
            state: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }

    pub fn set_cutoff(&mut self, sample_rate: f64, cutoff_hz: f64) {
        let clamped_hz = cutoff_hz.clamp(1.0, sample_rate * 0.45);
        self.coeff = 1.0 - (-2.0 * PI * clamped_hz / sample_rate).exp();
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.state + self.coeff * (x - self.state);
        self.state = flush_denormal(y);
        self.state
    }
}

impl Default for OnePoleLowpass {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FirstOrderAllpass {
    coeff: f64,
    x1: f64,
    y1: f64,
}

impl FirstOrderAllpass {
    pub const fn new() -> Self {
        Self {
            coeff: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    pub fn set_break_freq(&mut self, sample_rate: f64, freq_hz: f64) {
        let clamped = freq_hz.clamp(20.0, sample_rate * 0.45);
        let t = (PI * clamped / sample_rate).tan();
        self.coeff = (t - 1.0) / (t + 1.0);
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.coeff * x + self.x1 - self.coeff * self.y1;
        self.x1 = flush_denormal(x);
        self.y1 = flush_denormal(y);
        self.y1
    }
}

impl Default for FirstOrderAllpass {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    pub const fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn set_peaking(&mut self, sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) {
        let f = freq_hz.clamp(20.0, sample_rate * 0.45);
        let q_safe = q.clamp(0.1, 20.0);
        let a = 10.0_f64.powf(gain_db * 0.025);
        let omega = 2.0 * PI * f / sample_rate;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q_safe);

        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;
        self.b0 = (1.0 + alpha * a) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = (1.0 - alpha * a) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha / a) * inv_a0;
    }

    pub fn set_high_shelf(&mut self, sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) {
        let f = freq_hz.clamp(20.0, sample_rate * 0.45);
        let q_safe = q.clamp(0.1, 10.0);
        let a = 10.0_f64.powf(gain_db * 0.025);
        let omega = 2.0 * PI * f / sample_rate;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let sqrt_a = a.sqrt();
        let alpha = sin_w / (2.0 * q_safe);

        let ap1 = a + 1.0;
        let am1 = a - 1.0;
        let two_sqrt_a_alpha = 2.0 * sqrt_a * alpha;

        let a0 = ap1 - am1 * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = (a * (ap1 + am1 * cos_w + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (-2.0 * a * (am1 + ap1 * cos_w)) * inv_a0;
        self.b2 = (a * (ap1 + am1 * cos_w - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (2.0 * (am1 - ap1 * cos_w)) * inv_a0;
        self.a2 = (ap1 - am1 * cos_w - two_sqrt_a_alpha) * inv_a0;
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        flush_denormal(y)
    }
}

impl Default for BiquadFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PinnaFilterBank {
    stages: [BiquadFilter; 3],
}

impl PinnaFilterBank {
    pub const fn new() -> Self {
        Self {
            stages: [BiquadFilter::new(); 3],
        }
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    pub fn configure(&mut self, sample_rate: f64, elevation_deg: f64, front_factor: f64) {
        let elev_norm = ((elevation_deg + 45.0) / 135.0).clamp(0.0, 1.0);
        let front = front_factor.clamp(-1.0, 1.0);

        let notch_freq = 6_200.0 + elev_norm * 3_400.0;
        let notch_gain = -6.5 + elev_norm * 2.0 - front * 1.5;

        let peak_freq = 3_100.0 + front * 600.0;
        let peak_gain = 2.5 + front * 1.8;

        let upper_freq = 10_200.0 + elev_norm * 2_200.0;
        let upper_gain = -3.0 + elev_norm * 4.5;

        self.stages[0].set_peaking(sample_rate, peak_freq, 1.8, peak_gain);
        self.stages[1].set_peaking(sample_rate, notch_freq, 4.0, notch_gain);
        self.stages[2].set_peaking(sample_rate, upper_freq, 3.2, upper_gain);
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let s0 = self.stages[0].process(x);
        let s1 = self.stages[1].process(s0);
        self.stages[2].process(s1)
    }
}

impl Default for PinnaFilterBank {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
struct HrtfEarChannel {
    delay: FractionalDelayLine<MAX_ITD_DELAY_SAMPLES>,
    shadow: BrownDudaHeadShadow,
    pinna: PinnaFilterBank,
    reflection: FractionalDelayLine<MAX_REFLECTION_SAMPLES>,
}

impl HrtfEarChannel {
    const fn new() -> Self {
        Self {
            delay: FractionalDelayLine::new(),
            shadow: BrownDudaHeadShadow::new(),
            pinna: PinnaFilterBank::new(),
            reflection: FractionalDelayLine::new(),
        }
    }

    fn reset(&mut self) {
        self.delay.reset();
        self.shadow.reset();
        self.pinna.reset();
        self.reflection.reset();
    }

    #[inline]
    fn process(
        &mut self,
        input: f64,
        delay_samples: f64,
        refl_samples: f64,
        refl_send: f64,
    ) -> f64 {
        self.delay.push(input);
        let delayed = self.delay.read_lagrange4(delay_samples);
        let shadowed = self.shadow.process(delayed);
        let filtered = self.pinna.process(shadowed);
        self.reflection.push(filtered);
        let early = self.reflection.read_linear(refl_samples);
        flush_denormal(filtered + refl_send * early)
    }
}

#[derive(Debug, Clone, Copy)]
struct NearFieldCrossfeedState {
    delay_l_to_r: FractionalDelayLine<MAX_CROSSFEED_DELAY_SAMPLES>,
    delay_r_to_l: FractionalDelayLine<MAX_CROSSFEED_DELAY_SAMPLES>,
    lp_l_to_r: OnePoleLowpass,
    lp_r_to_l: OnePoleLowpass,
    allpass_l: FirstOrderAllpass,
    allpass_r: FirstOrderAllpass,
    direct_shelf_l: BiquadFilter,
    direct_shelf_r: BiquadFilter,
}

impl NearFieldCrossfeedState {
    const fn new() -> Self {
        Self {
            delay_l_to_r: FractionalDelayLine::new(),
            delay_r_to_l: FractionalDelayLine::new(),
            lp_l_to_r: OnePoleLowpass::new(),
            lp_r_to_l: OnePoleLowpass::new(),
            allpass_l: FirstOrderAllpass::new(),
            allpass_r: FirstOrderAllpass::new(),
            direct_shelf_l: BiquadFilter::new(),
            direct_shelf_r: BiquadFilter::new(),
        }
    }

    fn reset(&mut self) {
        self.delay_l_to_r.reset();
        self.delay_r_to_l.reset();
        self.lp_l_to_r.reset();
        self.lp_r_to_l.reset();
        self.allpass_l.reset();
        self.allpass_r.reset();
        self.direct_shelf_l.reset();
        self.direct_shelf_r.reset();
    }

    fn configure(
        &mut self,
        sample_rate: f64,
        config: &NearFieldCrossfeedConfig,
        head_radius_m: f64,
    ) {
        self.lp_l_to_r.set_cutoff(sample_rate, config.cutoff_hz);
        self.lp_r_to_l.set_cutoff(sample_rate, config.cutoff_hz);
        self.allpass_l.set_break_freq(sample_rate, config.cutoff_hz);
        self.allpass_r.set_break_freq(sample_rate, config.cutoff_hz);

        let shelf_boost_db = 1.6 * config.crossfeed_amount;
        self.direct_shelf_l
            .set_high_shelf(sample_rate, config.cutoff_hz, 0.707, shelf_boost_db);
        self.direct_shelf_r
            .set_high_shelf(sample_rate, config.cutoff_hz, 0.707, shelf_boost_db);

        let _ = head_radius_m;
    }

    #[inline]
    fn process(
        &mut self,
        in_l: f64,
        in_r: f64,
        itd_samples: f64,
        cross_gain: f64,
        direct_gain: f64,
        use_allpass: bool,
    ) -> (f64, f64) {
        self.delay_l_to_r.push(in_l);
        self.delay_r_to_l.push(in_r);

        let cross_from_l = self
            .lp_l_to_r
            .process(self.delay_l_to_r.read_linear(itd_samples));
        let cross_from_r = self
            .lp_r_to_l
            .process(self.delay_r_to_l.read_linear(itd_samples));

        let direct_l = self.direct_shelf_l.process(in_l);
        let direct_r = self.direct_shelf_r.process(in_r);

        let out_l_raw = direct_gain * direct_l + cross_gain * cross_from_r;
        let out_r_raw = direct_gain * direct_r + cross_gain * cross_from_l;

        if use_allpass {
            (
                flush_denormal(self.allpass_l.process(out_l_raw)),
                flush_denormal(self.allpass_r.process(out_r_raw)),
            )
        } else {
            (flush_denormal(out_l_raw), flush_denormal(out_r_raw))
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BinauralHrtfCrossfeedProcessor {
    sample_rate: f64,
    mode: MonitorRoutingMode,
    binaural_active_interlock: bool,
    hrtf_config: BinauralHrtfConfig,
    crossfeed_config: NearFieldCrossfeedConfig,
    output_gain_db: f64,
    target_output_gain: f64,
    current_output_gain: f64,
    smooth_coeff: f64,
    target_delay_l: f64,
    target_delay_r: f64,
    current_delay_l: f64,
    current_delay_r: f64,
    target_cross_itd: f64,
    current_cross_itd: f64,
    target_cross_gain: f64,
    current_cross_gain: f64,
    target_direct_gain: f64,
    current_direct_gain: f64,
    target_refl_send: f64,
    current_refl_send: f64,
    refl_delay_l: f64,
    refl_delay_r: f64,
    ear_l: HrtfEarChannel,
    ear_r: HrtfEarChannel,
    crossfeed: NearFieldCrossfeedState,
    telemetry: MonitorTelemetry,
}

impl BinauralHrtfCrossfeedProcessor {
    pub fn new(sample_rate: f64) -> Result<Self, BinauralCrossfeedError> {
        if !sample_rate.is_finite() {
            return Err(BinauralCrossfeedError::NonFiniteParameter);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate) {
            return Err(BinauralCrossfeedError::InvalidSampleRate);
        }

        let smooth_coeff = 1.0 - (-1.0 / (sample_rate * SMOOTHING_TIME_MS * 0.001)).exp();
        let hrtf_config = BinauralHrtfConfig::default();
        let crossfeed_config = NearFieldCrossfeedConfig::default();

        let mut proc_state = Self {
            sample_rate,
            mode: MonitorRoutingMode::NearFieldCrossfeed,
            binaural_active_interlock: false,
            hrtf_config,
            crossfeed_config,
            output_gain_db: 0.0,
            target_output_gain: 1.0,
            current_output_gain: 1.0,
            smooth_coeff,
            target_delay_l: 4.0,
            target_delay_r: 4.0,
            current_delay_l: 4.0,
            current_delay_r: 4.0,
            target_cross_itd: 0.0,
            current_cross_itd: 0.0,
            target_cross_gain: 0.0,
            current_cross_gain: 0.0,
            target_direct_gain: 1.0,
            current_direct_gain: 1.0,
            target_refl_send: hrtf_config.distance_mode.reflection_send(),
            current_refl_send: hrtf_config.distance_mode.reflection_send(),
            refl_delay_l: (sample_rate * 0.0073).clamp(1.0, (MAX_REFLECTION_SAMPLES - 3) as f64),
            refl_delay_r: (sample_rate * 0.0091).clamp(1.0, (MAX_REFLECTION_SAMPLES - 3) as f64),
            ear_l: HrtfEarChannel::new(),
            ear_r: HrtfEarChannel::new(),
            crossfeed: NearFieldCrossfeedState::new(),
            telemetry: MonitorTelemetry::default(),
        };

        proc_state.recompute_hrtf_params()?;
        proc_state.recompute_crossfeed_params()?;
        proc_state.snap_smoothed_params();
        Ok(proc_state)
    }

    pub const fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub const fn configured_mode(&self) -> MonitorRoutingMode {
        self.mode
    }

    pub const fn crossfeed_auto_bypassed(&self) -> bool {
        match self.mode {
            MonitorRoutingMode::BinauralHrtf => true,
            MonitorRoutingMode::AutoInterlock => self.binaural_active_interlock,
            MonitorRoutingMode::Bypass | MonitorRoutingMode::NearFieldCrossfeed => false,
        }
    }

    pub const fn effective_mode(&self) -> MonitorRoutingMode {
        match self.mode {
            MonitorRoutingMode::AutoInterlock => {
                if self.binaural_active_interlock {
                    MonitorRoutingMode::BinauralHrtf
                } else {
                    MonitorRoutingMode::NearFieldCrossfeed
                }
            }
            other => other,
        }
    }

    pub fn set_mode(&mut self, mode: MonitorRoutingMode) {
        self.mode = mode;
        self.telemetry.mode = self.effective_mode();
        self.telemetry.crossfeed_auto_bypassed = self.crossfeed_auto_bypassed();
    }

    pub fn set_binaural_monitor_active(&mut self, active: bool) {
        self.binaural_active_interlock = active;
        self.telemetry.mode = self.effective_mode();
        self.telemetry.crossfeed_auto_bypassed = self.crossfeed_auto_bypassed();
    }

    pub fn set_hrtf_config(
        &mut self,
        config: BinauralHrtfConfig,
    ) -> Result<(), BinauralCrossfeedError> {
        config.validate()?;
        self.hrtf_config = config;
        self.recompute_hrtf_params()
    }

    pub fn set_binaural_source(
        &mut self,
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_mode: BinauralDistanceMode,
    ) -> Result<(), BinauralCrossfeedError> {
        let next = BinauralHrtfConfig {
            azimuth_deg,
            elevation_deg,
            head_radius_m: self.hrtf_config.head_radius_m,
            distance_mode,
        };
        self.set_hrtf_config(next)
    }

    pub fn set_crossfeed_config(
        &mut self,
        config: NearFieldCrossfeedConfig,
    ) -> Result<(), BinauralCrossfeedError> {
        config.validate()?;
        self.crossfeed_config = config;
        self.recompute_crossfeed_params()
    }

    pub fn apply_crossfeed_preset(
        &mut self,
        preset: CrossfeedPreset,
    ) -> Result<(), BinauralCrossfeedError> {
        let config = NearFieldCrossfeedConfig::from_preset(preset);
        self.set_crossfeed_config(config)
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), BinauralCrossfeedError> {
        if !gain_db.is_finite() {
            return Err(BinauralCrossfeedError::NonFiniteParameter);
        }
        if !(MIN_OUTPUT_GAIN_DB..=MAX_OUTPUT_GAIN_DB).contains(&gain_db) {
            return Err(BinauralCrossfeedError::OutputGainOutOfRange);
        }
        self.output_gain_db = gain_db;
        self.target_output_gain = db_to_linear(gain_db);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.ear_l.reset();
        self.ear_r.reset();
        self.crossfeed.reset();
        self.snap_smoothed_params();
        self.telemetry.left_rms = 0.0;
        self.telemetry.right_rms = 0.0;
        self.telemetry.peak_abs = 0.0;
        self.telemetry.sanitized_event_count = 0;
        self.telemetry.processed_frames = 0;
    }

    pub const fn telemetry(&self) -> MonitorTelemetry {
        self.telemetry
    }

    pub const fn hrtf_config(&self) -> BinauralHrtfConfig {
        self.hrtf_config
    }

    pub const fn crossfeed_config(&self) -> NearFieldCrossfeedConfig {
        self.crossfeed_config
    }

    fn snap_smoothed_params(&mut self) {
        self.current_output_gain = self.target_output_gain;
        self.current_delay_l = self.target_delay_l;
        self.current_delay_r = self.target_delay_r;
        self.current_cross_itd = self.target_cross_itd;
        self.current_cross_gain = self.target_cross_gain;
        self.current_direct_gain = self.target_direct_gain;
        self.current_refl_send = self.target_refl_send;
    }

    fn recompute_hrtf_params(&mut self) -> Result<(), BinauralCrossfeedError> {
        let az_rad = self.hrtf_config.azimuth_deg.to_radians();
        let el_rad = self.hrtf_config.elevation_deg.to_radians();
        let itd_sec = woodworth_schlosberg_itd_seconds(
            az_rad,
            el_rad,
            self.hrtf_config.head_radius_m,
            DEFAULT_SPEED_OF_SOUND_MPS,
        );
        let itd_samples = itd_sec * self.sample_rate;
        let base_delay = 4.0;
        let max_allowed = (MAX_ITD_DELAY_SAMPLES.saturating_sub(6)) as f64;
        if base_delay + itd_samples.abs() > max_allowed {
            return Err(BinauralCrossfeedError::DelayCapacityExceeded);
        }

        if itd_samples >= 0.0 {
            self.target_delay_l = base_delay + itd_samples;
            self.target_delay_r = base_delay;
        } else {
            self.target_delay_l = base_delay;
            self.target_delay_r = base_delay - itd_samples;
        }

        let front_factor = az_rad.cos();
        let theta_l = (PI * 0.5 + az_rad.sin().asin()).clamp(0.0, PI);
        let theta_r = (PI * 0.5 - az_rad.sin().asin()).clamp(0.0, PI);
        self.ear_l
            .shadow
            .configure(self.sample_rate, theta_l, self.hrtf_config.head_radius_m);
        self.ear_r
            .shadow
            .configure(self.sample_rate, theta_r, self.hrtf_config.head_radius_m);
        self.ear_l.pinna.configure(
            self.sample_rate,
            self.hrtf_config.elevation_deg,
            front_factor,
        );
        self.ear_r.pinna.configure(
            self.sample_rate,
            self.hrtf_config.elevation_deg,
            front_factor,
        );

        self.target_refl_send = self.hrtf_config.distance_mode.reflection_send();
        self.telemetry.itd_samples = itd_samples;
        Ok(())
    }

    fn recompute_crossfeed_params(&mut self) -> Result<(), BinauralCrossfeedError> {
        let angle_rad = self.crossfeed_config.speaker_angle_deg.to_radians();
        let itd_sec = woodworth_schlosberg_itd_seconds(
            angle_rad,
            0.0,
            self.hrtf_config.head_radius_m,
            DEFAULT_SPEED_OF_SOUND_MPS,
        )
        .abs();
        let itd_samples = itd_sec * self.sample_rate;
        let max_allowed = (MAX_CROSSFEED_DELAY_SAMPLES.saturating_sub(4)) as f64;
        if itd_samples > max_allowed {
            return Err(BinauralCrossfeedError::DelayCapacityExceeded);
        }

        self.target_cross_itd = itd_samples;
        let amount = self.crossfeed_config.crossfeed_amount;
        let norm = 1.0 / (1.0 + amount * amount).sqrt();
        self.target_cross_gain = amount * norm;
        self.target_direct_gain = norm;

        self.crossfeed.configure(
            self.sample_rate,
            &self.crossfeed_config,
            self.hrtf_config.head_radius_m,
        );
        Ok(())
    }

    #[inline]
    fn step_smoothers(&mut self) {
        let c = self.smooth_coeff;
        self.current_output_gain += c * (self.target_output_gain - self.current_output_gain);
        self.current_delay_l += c * (self.target_delay_l - self.current_delay_l);
        self.current_delay_r += c * (self.target_delay_r - self.current_delay_r);
        self.current_cross_itd += c * (self.target_cross_itd - self.current_cross_itd);
        self.current_cross_gain += c * (self.target_cross_gain - self.current_cross_gain);
        self.current_direct_gain += c * (self.target_direct_gain - self.current_direct_gain);
        self.current_refl_send += c * (self.target_refl_send - self.current_refl_send);
    }

    #[inline]
    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (in_l, san_l) = sanitize_sample(left);
        let (in_r, san_r) = sanitize_sample(right);
        if san_l || san_r {
            self.telemetry.sanitized_event_count =
                self.telemetry.sanitized_event_count.saturating_add(1);
        }

        self.step_smoothers();
        let active_mode = self.effective_mode();
        let (raw_l, raw_r) = match active_mode {
            MonitorRoutingMode::Bypass => (in_l, in_r),
            MonitorRoutingMode::BinauralHrtf => {
                let mono =
                    0.5 * (in_l + in_r) * self.hrtf_config.distance_mode.distance_attenuation();
                let out_l = self.ear_l.process(
                    mono,
                    self.current_delay_l,
                    self.refl_delay_l,
                    self.current_refl_send,
                );
                let out_r = self.ear_r.process(
                    mono,
                    self.current_delay_r,
                    self.refl_delay_r,
                    self.current_refl_send,
                );
                (out_l, out_r)
            }
            MonitorRoutingMode::NearFieldCrossfeed => self.crossfeed.process(
                in_l,
                in_r,
                self.current_cross_itd,
                self.current_cross_gain,
                self.current_direct_gain,
                self.crossfeed_config.allpass_compensation,
            ),
            MonitorRoutingMode::AutoInterlock => (in_l, in_r),
        };

        let (out_l, post_san_l) = sanitize_sample(raw_l * self.current_output_gain);
        let (out_r, post_san_r) = sanitize_sample(raw_r * self.current_output_gain);
        if post_san_l || post_san_r {
            self.telemetry.sanitized_event_count =
                self.telemetry.sanitized_event_count.saturating_add(1);
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<MonitorTelemetry, BinauralCrossfeedError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(BinauralCrossfeedError::BlockLengthMismatch);
        }

        let mut sum_sq_l = 0.0_f64;
        let mut sum_sq_r = 0.0_f64;
        let mut peak = 0.0_f64;

        for idx in 0..len {
            let (yl, yr) = self.process_sample(in_l[idx], in_r[idx]);
            out_l[idx] = yl;
            out_r[idx] = yr;
            sum_sq_l += yl * yl;
            sum_sq_r += yr * yr;
            let abs_l = yl.abs();
            let abs_r = yr.abs();
            if abs_l > peak {
                peak = abs_l;
            }
            if abs_r > peak {
                peak = abs_r;
            }
        }

        if len > 0 {
            let inv_n = 1.0 / (len as f64);
            self.telemetry.left_rms = (sum_sq_l * inv_n).sqrt() as f32;
            self.telemetry.right_rms = (sum_sq_r * inv_n).sqrt() as f32;
        } else {
            self.telemetry.left_rms = 0.0;
            self.telemetry.right_rms = 0.0;
        }
        self.telemetry.peak_abs = peak as f32;
        self.telemetry.mode = self.effective_mode();
        self.telemetry.crossfeed_auto_bypassed = self.crossfeed_auto_bypassed();
        Ok(self.telemetry)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<MonitorTelemetry, BinauralCrossfeedError> {
        let len = left.len();
        if right.len() != len {
            return Err(BinauralCrossfeedError::BlockLengthMismatch);
        }

        let mut sum_sq_l = 0.0_f64;
        let mut sum_sq_r = 0.0_f64;
        let mut peak = 0.0_f64;

        for idx in 0..len {
            let (yl, yr) = self.process_sample(left[idx], right[idx]);
            left[idx] = yl;
            right[idx] = yr;
            sum_sq_l += yl * yl;
            sum_sq_r += yr * yr;
            let abs_l = yl.abs();
            let abs_r = yr.abs();
            if abs_l > peak {
                peak = abs_l;
            }
            if abs_r > peak {
                peak = abs_r;
            }
        }

        if len > 0 {
            let inv_n = 1.0 / (len as f64);
            self.telemetry.left_rms = (sum_sq_l * inv_n).sqrt() as f32;
            self.telemetry.right_rms = (sum_sq_r * inv_n).sqrt() as f32;
        } else {
            self.telemetry.left_rms = 0.0;
            self.telemetry.right_rms = 0.0;
        }
        self.telemetry.peak_abs = peak as f32;
        self.telemetry.mode = self.effective_mode();
        self.telemetry.crossfeed_auto_bypassed = self.crossfeed_auto_bypassed();
        Ok(self.telemetry)
    }
}
