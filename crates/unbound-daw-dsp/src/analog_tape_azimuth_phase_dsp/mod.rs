use core::error::Error;
use core::f32::consts::PI;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 128;
const BASE_LATENCY_SAMPLES: f32 = 2.0;
const MAX_AZIMUTH_ARCMIN: f32 = 120.0;
const MAX_PHASE_TRIM_RAD: f32 = PI;
const MAX_COMB_COMP_DB: f32 = 6.0;
const CORR_HALF_LAG: usize = 8;
const CORR_LEN: usize = CORR_HALF_LAG * 2 + 1;
const SUBNORMAL_THRESHOLD: f32 = 1.1754944e-38;
const ARCMIN_TO_RAD: f32 = PI / (180.0 * 60.0);
const IPS_TO_MPS: f32 = 0.0254;
const EPS: f32 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AzimuthPhaseError {
    InvalidSampleRate,
    InvalidTapeSpeed,
    InvalidTrackSpacing,
    InvalidAzimuthAngle,
    InvalidMix,
    InvalidSmoothing,
    InvalidPhaseTrim,
    InvalidCombCompensation,
    DelayOutOfRange,
    InvalidProbeFrequency,
    BufferLengthMismatch,
}

impl AzimuthPhaseError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidTapeSpeed => "磁带走带速度必须为有限正数",
            Self::InvalidTrackSpacing => "磁轨间距必须为有限正数",
            Self::InvalidAzimuthAngle => "方位角偏移超出有效范围",
            Self::InvalidMix => "干湿混合比例必须在零到一之间",
            Self::InvalidSmoothing => "平滑系数必须在零到一之间",
            Self::InvalidPhaseTrim => "相位微调角度超出有效范围",
            Self::InvalidCombCompensation => "高频梳状滤波补偿增益超出有效范围",
            Self::DelayOutOfRange => "方位角偏移延迟超出缓冲区上限",
            Self::InvalidProbeFrequency => "探测频率必须为有限正数",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for AzimuthPhaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for AzimuthPhaseError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TapeSpeed {
    Ips3_75,
    Ips7_5,
    Ips15,
    Ips30,
    CustomIps(f32),
}

impl TapeSpeed {
    pub fn inches_per_second(self) -> Result<f32, AzimuthPhaseError> {
        let ips = match self {
            Self::Ips3_75 => 3.75,
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
            Self::CustomIps(value) => value,
        };
        if !ips.is_finite() || ips <= 0.0 {
            return Err(AzimuthPhaseError::InvalidTapeSpeed);
        }
        Ok(ips)
    }

    pub fn meters_per_second(self) -> Result<f32, AzimuthPhaseError> {
        Ok(self.inches_per_second()? * IPS_TO_MPS)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AzimuthPhaseConfig {
    pub sample_rate_hz: f32,
    pub tape_speed: TapeSpeed,
    pub track_spacing_mm: f32,
    pub azimuth_error_arcmin: f32,
    pub correction_enabled: bool,
    pub invert_right_polarity: bool,
    pub dry_wet_mix: f32,
    pub delay_smoothing: f32,
    pub allpass_phase_trim_rad: f32,
    pub comb_compensation_db: f32,
    pub auto_azimuth_tracking: bool,
    pub bypass: bool,
}

impl Default for AzimuthPhaseConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            tape_speed: TapeSpeed::Ips15,
            track_spacing_mm: 2.0,
            azimuth_error_arcmin: 0.0,
            correction_enabled: true,
            invert_right_polarity: false,
            dry_wet_mix: 1.0,
            delay_smoothing: 0.05,
            allpass_phase_trim_rad: 0.0,
            comb_compensation_db: 0.0,
            auto_azimuth_tracking: false,
            bypass: false,
        }
    }
}

impl AzimuthPhaseConfig {
    pub fn validate(&self) -> Result<(), AzimuthPhaseError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(AzimuthPhaseError::InvalidSampleRate);
        }
        let _ = self.tape_speed.meters_per_second()?;
        if !self.track_spacing_mm.is_finite() || self.track_spacing_mm <= 0.0 {
            return Err(AzimuthPhaseError::InvalidTrackSpacing);
        }
        if !self.azimuth_error_arcmin.is_finite()
            || abs_f32(self.azimuth_error_arcmin) > MAX_AZIMUTH_ARCMIN
        {
            return Err(AzimuthPhaseError::InvalidAzimuthAngle);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(AzimuthPhaseError::InvalidMix);
        }
        if !self.delay_smoothing.is_finite()
            || self.delay_smoothing < 0.0
            || self.delay_smoothing > 1.0
        {
            return Err(AzimuthPhaseError::InvalidSmoothing);
        }
        if !self.allpass_phase_trim_rad.is_finite()
            || abs_f32(self.allpass_phase_trim_rad) > MAX_PHASE_TRIM_RAD
        {
            return Err(AzimuthPhaseError::InvalidPhaseTrim);
        }
        if !self.comb_compensation_db.is_finite()
            || self.comb_compensation_db < 0.0
            || self.comb_compensation_db > MAX_COMB_COMP_DB
        {
            return Err(AzimuthPhaseError::InvalidCombCompensation);
        }
        let delay = compute_azimuth_delay_samples(
            self.sample_rate_hz,
            self.tape_speed,
            self.track_spacing_mm,
            self.azimuth_error_arcmin,
        )?;
        let max_allowed = (MAX_DELAY_SAMPLES as f32) - BASE_LATENCY_SAMPLES - 3.0;
        if abs_f32(delay) > max_allowed {
            return Err(AzimuthPhaseError::DelayOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombAnalysis {
    pub delay_seconds: f32,
    pub delay_samples: f32,
    pub first_null_hz: f32,
    pub mono_sum_gain_at_probe: f32,
    pub mono_sum_loss_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AzimuthPhaseTelemetry {
    pub estimated_delay_samples: f32,
    pub applied_delay_samples: f32,
    pub first_comb_null_hz: f32,
    pub correlation: f32,
    pub mono_hf_loss_db: f32,
    pub sanitized_samples: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone)]
pub struct AzimuthPhaseProcessor {
    config: AzimuthPhaseConfig,
    left_buf: [f32; MAX_DELAY_SAMPLES],
    right_buf: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    current_delay_samples: f32,
    estimated_delay_samples: f32,
    corr_lags: [f32; CORR_LEN],
    corr_num: f32,
    corr_den_l: f32,
    corr_den_r: f32,
    ap_x1_l: f32,
    ap_y1_l: f32,
    ap_x1_r: f32,
    ap_y1_r: f32,
    hf_prev_l: f32,
    hf_prev_r: f32,
    sanitized_samples: u64,
    processed_frames: u64,
}

impl AzimuthPhaseProcessor {
    pub fn new(config: AzimuthPhaseConfig) -> Result<Self, AzimuthPhaseError> {
        config.validate()?;
        let initial_delay = compute_azimuth_delay_samples(
            config.sample_rate_hz,
            config.tape_speed,
            config.track_spacing_mm,
            config.azimuth_error_arcmin,
        )?;
        Ok(Self {
            config,
            left_buf: [0.0; MAX_DELAY_SAMPLES],
            right_buf: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            current_delay_samples: initial_delay,
            estimated_delay_samples: initial_delay,
            corr_lags: [0.0; CORR_LEN],
            corr_num: 0.0,
            corr_den_l: 0.0,
            corr_den_r: 0.0,
            ap_x1_l: 0.0,
            ap_y1_l: 0.0,
            ap_x1_r: 0.0,
            ap_y1_r: 0.0,
            hf_prev_l: 0.0,
            hf_prev_r: 0.0,
            sanitized_samples: 0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> AzimuthPhaseConfig {
        self.config
    }

    pub fn set_config(&mut self, config: AzimuthPhaseConfig) -> Result<(), AzimuthPhaseError> {
        config.validate()?;
        let sample_rate_changed =
            abs_f32(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-3;
        self.config = config;
        if sample_rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn set_azimuth_error_arcmin(&mut self, arcmin: f32) -> Result<(), AzimuthPhaseError> {
        let mut next = self.config;
        next.azimuth_error_arcmin = arcmin;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_buf = [0.0; MAX_DELAY_SAMPLES];
        self.right_buf = [0.0; MAX_DELAY_SAMPLES];
        self.write_idx = 0;
        self.current_delay_samples = 0.0;
        self.estimated_delay_samples = 0.0;
        self.corr_lags = [0.0; CORR_LEN];
        self.corr_num = 0.0;
        self.corr_den_l = 0.0;
        self.corr_den_r = 0.0;
        self.ap_x1_l = 0.0;
        self.ap_y1_l = 0.0;
        self.ap_x1_r = 0.0;
        self.ap_y1_r = 0.0;
        self.hf_prev_l = 0.0;
        self.hf_prev_r = 0.0;
        self.sanitized_samples = 0;
        self.processed_frames = 0;
    }

    pub fn target_delay_samples(&self) -> Result<f32, AzimuthPhaseError> {
        compute_azimuth_delay_samples(
            self.config.sample_rate_hz,
            self.config.tape_speed,
            self.config.track_spacing_mm,
            self.config.azimuth_error_arcmin,
        )
    }

    pub fn analyze_comb(&self, probe_freq_hz: f32) -> Result<CombAnalysis, AzimuthPhaseError> {
        if !probe_freq_hz.is_finite() || probe_freq_hz <= 0.0 {
            return Err(AzimuthPhaseError::InvalidProbeFrequency);
        }
        let delay_samples = self.target_delay_samples()?;
        let delay_seconds = delay_samples / self.config.sample_rate_hz;
        let abs_delay_seconds = abs_f32(delay_seconds);
        let first_null_hz = if abs_delay_seconds > EPS {
            0.5 / abs_delay_seconds
        } else {
            f32::INFINITY
        };
        let gain = abs_f32(cos_f32(PI * probe_freq_hz * abs_delay_seconds));
        let loss_db = if gain > 1.0e-6 {
            20.0 * log10_f32(gain)
        } else {
            -120.0
        };
        Ok(CombAnalysis {
            delay_seconds,
            delay_samples,
            first_null_hz,
            mono_sum_gain_at_probe: gain,
            mono_sum_loss_db: loss_db,
        })
    }

    pub fn process_sample(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = self.sanitize(left_in);
        let dry_r = self.sanitize(right_in);
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            return (dry_l, dry_r);
        }

        self.left_buf[self.write_idx] = dry_l;
        self.right_buf[self.write_idx] = dry_r;

        self.update_delay_tracker(dry_l, dry_r);

        let configured_delay = match compute_azimuth_delay_samples(
            self.config.sample_rate_hz,
            self.config.tape_speed,
            self.config.track_spacing_mm,
            self.config.azimuth_error_arcmin,
        ) {
            Ok(v) => v,
            Err(_) => 0.0,
        };

        let target_delay = if self.config.auto_azimuth_tracking {
            self.estimated_delay_samples
        } else {
            configured_delay
        };

        let alpha = clamp_f32(self.config.delay_smoothing, 0.0, 1.0);
        if alpha <= 0.0 {
            self.current_delay_samples = target_delay;
        } else {
            self.current_delay_samples += alpha * (target_delay - self.current_delay_samples);
        }

        let max_delay_mag = (MAX_DELAY_SAMPLES as f32) - BASE_LATENCY_SAMPLES - 3.0;
        let clamped_delay = clamp_f32(self.current_delay_samples, -max_delay_mag, max_delay_mag);

        let (left_delay, right_delay) = if self.config.correction_enabled {
            if clamped_delay >= 0.0 {
                (BASE_LATENCY_SAMPLES + clamped_delay, BASE_LATENCY_SAMPLES)
            } else {
                (BASE_LATENCY_SAMPLES, BASE_LATENCY_SAMPLES - clamped_delay)
            }
        } else if clamped_delay >= 0.0 {
            (BASE_LATENCY_SAMPLES, BASE_LATENCY_SAMPLES + clamped_delay)
        } else {
            (BASE_LATENCY_SAMPLES - clamped_delay, BASE_LATENCY_SAMPLES)
        };

        let mut wet_l = read_lagrange(&self.left_buf, self.write_idx, left_delay);
        let mut wet_r = read_lagrange(&self.right_buf, self.write_idx, right_delay);

        if abs_f32(self.config.allpass_phase_trim_rad) > 1.0e-6 {
            let ap_coeff = tan_f32(0.25 * self.config.allpass_phase_trim_rad);
            let a = clamp_f32(ap_coeff, -0.85, 0.85);
            let next_y_r = a * wet_r + self.ap_x1_r - a * self.ap_y1_r;
            self.ap_x1_r = wet_r;
            self.ap_y1_r = next_y_r;
            wet_r = next_y_r;
            let next_y_l = -a * wet_l + self.ap_x1_l + a * self.ap_y1_l;
            self.ap_x1_l = wet_l;
            self.ap_y1_l = next_y_l;
            wet_l = next_y_l;
        }

        if self.config.comb_compensation_db > 1.0e-5 {
            let boost_lin = pow10_f32(self.config.comb_compensation_db / 20.0) - 1.0;
            let hf_l = wet_l - self.hf_prev_l;
            let hf_r = wet_r - self.hf_prev_r;
            self.hf_prev_l = wet_l;
            self.hf_prev_r = wet_r;
            wet_l += 0.5 * boost_lin * hf_l;
            wet_r += 0.5 * boost_lin * hf_r;
        }

        if self.config.invert_right_polarity {
            wet_r = -wet_r;
        }

        self.write_idx = (self.write_idx + 1) % MAX_DELAY_SAMPLES;

        self.update_correlation_metrics(wet_l, wet_r);

        let mix = clamp_f32(self.config.dry_wet_mix, 0.0, 1.0);
        let out_l = self.sanitize(dry_l + mix * (wet_l - dry_l));
        let out_r = self.sanitize(dry_r + mix * (wet_r - dry_r));
        (out_l, out_r)
    }

    pub fn process_buffer(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<usize, AzimuthPhaseError> {
        if left.len() != right.len() {
            return Err(AzimuthPhaseError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(left.len())
    }

    pub fn telemetry(&self) -> AzimuthPhaseTelemetry {
        let den = sqrt_f32(self.corr_den_l * self.corr_den_r);
        let correlation = if den > EPS {
            clamp_f32(self.corr_num / den, -1.0, 1.0)
        } else {
            1.0
        };
        let delay_seconds = abs_f32(self.current_delay_samples) / self.config.sample_rate_hz;
        let first_comb_null_hz = if delay_seconds > EPS {
            0.5 / delay_seconds
        } else {
            f32::INFINITY
        };
        let probe_hz = 10_000.0_f32.min(0.45 * self.config.sample_rate_hz);
        let gain = abs_f32(cos_f32(PI * probe_hz * delay_seconds));
        let mono_hf_loss_db = if gain > 1.0e-6 {
            20.0 * log10_f32(gain)
        } else {
            -120.0
        };
        AzimuthPhaseTelemetry {
            estimated_delay_samples: self.estimated_delay_samples,
            applied_delay_samples: self.current_delay_samples,
            first_comb_null_hz,
            correlation,
            mono_hf_loss_db,
            sanitized_samples: self.sanitized_samples,
            processed_frames: self.processed_frames,
        }
    }

    fn sanitize(&mut self, value: f32) -> f32 {
        if !value.is_finite() || (value != 0.0 && abs_f32(value) < SUBNORMAL_THRESHOLD) {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            return 0.0;
        }
        value
    }

    fn update_delay_tracker(&mut self, left: f32, right: f32) {
        if !self.config.auto_azimuth_tracking {
            return;
        }
        let decay = 0.992_f32;
        let drive = 1.0 - decay;
        let mut best_idx = CORR_HALF_LAG;
        let mut best_val = -1.0e30_f32;

        for lag_idx in 0..CORR_LEN {
            let lag = lag_idx as isize - CORR_HALF_LAG as isize;
            let prod = if lag >= 0 {
                let offset = lag as usize;
                let r_idx = (self.write_idx + MAX_DELAY_SAMPLES - offset) % MAX_DELAY_SAMPLES;
                left * self.right_buf[r_idx]
            } else {
                let offset = (-lag) as usize;
                let l_idx = (self.write_idx + MAX_DELAY_SAMPLES - offset) % MAX_DELAY_SAMPLES;
                self.left_buf[l_idx] * right
            };
            self.corr_lags[lag_idx] = self.corr_lags[lag_idx] * decay + drive * prod;
            if self.corr_lags[lag_idx] > best_val {
                best_val = self.corr_lags[lag_idx];
                best_idx = lag_idx;
            }
        }

        let mut est = best_idx as f32 - CORR_HALF_LAG as f32;
        if best_idx > 0 && best_idx + 1 < CORR_LEN {
            let y0 = self.corr_lags[best_idx - 1];
            let y1 = self.corr_lags[best_idx];
            let y2 = self.corr_lags[best_idx + 1];
            let denom = y0 - 2.0 * y1 + y2;
            if abs_f32(denom) > EPS {
                let delta = clamp_f32(0.5 * (y0 - y2) / denom, -0.5, 0.5);
                est += delta;
            }
        }
        let max_mag = (MAX_DELAY_SAMPLES as f32) - BASE_LATENCY_SAMPLES - 3.0;
        self.estimated_delay_samples = clamp_f32(est, -max_mag, max_mag);
    }

    fn update_correlation_metrics(&mut self, left: f32, right: f32) {
        let decay = 0.99_f32;
        let drive = 1.0 - decay;
        self.corr_num = self.corr_num * decay + drive * (left * right);
        self.corr_den_l = self.corr_den_l * decay + drive * (left * left);
        self.corr_den_r = self.corr_den_r * decay + drive * (right * right);
    }
}

pub fn compute_azimuth_delay_seconds(
    tape_speed: TapeSpeed,
    track_spacing_mm: f32,
    azimuth_error_arcmin: f32,
) -> Result<f32, AzimuthPhaseError> {
    let speed_mps = tape_speed.meters_per_second()?;
    if !track_spacing_mm.is_finite() || track_spacing_mm <= 0.0 {
        return Err(AzimuthPhaseError::InvalidTrackSpacing);
    }
    if !azimuth_error_arcmin.is_finite() || abs_f32(azimuth_error_arcmin) > MAX_AZIMUTH_ARCMIN {
        return Err(AzimuthPhaseError::InvalidAzimuthAngle);
    }
    let spacing_m = track_spacing_mm * 0.001;
    let angle_rad = azimuth_error_arcmin * ARCMIN_TO_RAD;
    Ok(spacing_m * tan_f32(angle_rad) / speed_mps)
}

pub fn compute_azimuth_delay_samples(
    sample_rate_hz: f32,
    tape_speed: TapeSpeed,
    track_spacing_mm: f32,
    azimuth_error_arcmin: f32,
) -> Result<f32, AzimuthPhaseError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(AzimuthPhaseError::InvalidSampleRate);
    }
    let seconds =
        compute_azimuth_delay_seconds(tape_speed, track_spacing_mm, azimuth_error_arcmin)?;
    Ok(seconds * sample_rate_hz)
}

fn read_lagrange(buf: &[f32; MAX_DELAY_SAMPLES], write_idx: usize, delay: f32) -> f32 {
    let clamped = clamp_f32(delay, 1.0, (MAX_DELAY_SAMPLES as f32) - 3.0);
    let int_part = floor_f32(clamped) as usize;
    let frac = clamped - int_part as f32;

    let idx_m1 = (write_idx + MAX_DELAY_SAMPLES - (int_part - 1)) % MAX_DELAY_SAMPLES;
    let idx_0 = (write_idx + MAX_DELAY_SAMPLES - int_part) % MAX_DELAY_SAMPLES;
    let idx_1 = (write_idx + MAX_DELAY_SAMPLES - (int_part + 1)) % MAX_DELAY_SAMPLES;
    let idx_2 = (write_idx + MAX_DELAY_SAMPLES - (int_part + 2)) % MAX_DELAY_SAMPLES;

    let xm1 = buf[idx_m1];
    let x0 = buf[idx_0];
    let x1 = buf[idx_1];
    let x2 = buf[idx_2];

    let c0 = -frac * (frac - 1.0) * (frac - 2.0) / 6.0;
    let c1 = (frac + 1.0) * (frac - 1.0) * (frac - 2.0) / 2.0;
    let c2 = -(frac + 1.0) * frac * (frac - 2.0) / 2.0;
    let c3 = (frac + 1.0) * frac * (frac - 1.0) / 6.0;

    c0 * xm1 + c1 * x0 + c2 * x1 + c3 * x2
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn wrap_pi(mut x: f32) -> f32 {
    let two_pi = 2.0 * PI;
    while x > PI {
        x -= two_pi;
    }
    while x < -PI {
        x += two_pi;
    }
    x
}

fn sin_f32(x: f32) -> f32 {
    let mut t = wrap_pi(x);
    if t > 0.5 * PI {
        t = PI - t;
    } else if t < -0.5 * PI {
        t = -PI - t;
    }
    let t2 = t * t;
    t * (1.0 + t2 * (-1.0 / 6.0 + t2 * (1.0 / 120.0 + t2 * (-1.0 / 5040.0 + t2 / 362_880.0))))
}

fn cos_f32(x: f32) -> f32 {
    sin_f32(x + 0.5 * PI)
}

fn tan_f32(x: f32) -> f32 {
    let c = cos_f32(x);
    if abs_f32(c) < EPS {
        if sin_f32(x) >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        sin_f32(x) / c
    }
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..12 {
        let next = 0.5 * (g + x / g);
        if abs_f32(next - g) <= 1.0e-7 * g {
            return next;
        }
        g = next;
    }
    g
}

fn ln_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return -120.0;
    }
    let mut v = x;
    let mut k = 0_i32;
    while v > 2.0 {
        v *= 0.5;
        k += 1;
    }
    while v < 0.5 {
        v *= 2.0;
        k -= 1;
    }
    let y = (v - 1.0) / (v + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 3_u32;
    while n <= 15 {
        term *= y2;
        sum += term / (n as f32);
        n += 2;
    }
    2.0 * sum + (k as f32) * core::f32::consts::LN_2
}

fn log10_f32(x: f32) -> f32 {
    ln_f32(x) / core::f32::consts::LN_10
}

fn exp_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -20.0, 20.0);
    let mut term = 1.0_f32;
    let mut sum = 1.0_f32;
    for i in 1..18 {
        term *= clamped / (i as f32);
        sum += term;
    }
    sum
}

fn pow10_f32(x: f32) -> f32 {
    exp_f32(x * core::f32::consts::LN_10)
}
