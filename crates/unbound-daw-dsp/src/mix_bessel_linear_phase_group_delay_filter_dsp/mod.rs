#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_STAGES: usize = 4;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = 2.0 * PI;
const LN2: f64 = core::f64::consts::LN_2;
const LN10: f64 = core::f64::consts::LN_10;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.49;
const MIN_CUTOFF_HZ: f64 = 1.0e-3;
const MIN_SAMPLE_RATE_HZ: f64 = 1.0;

const BESSEL_ORDER2_W3DB: f64 = 1.361_654_128_716_130_8;
const BESSEL_ORDER4_W3DB: f64 = 2.113_917_674_904_216;
const BESSEL_ORDER6_W3DB: f64 = 2.703_395_061_202_922_3;
const BESSEL_ORDER8_W3DB: f64 = 3.179_617_237_510_651_5;

const BESSEL_ORDER2_UNIT_DELAY_POLES: [AnalogPolePair; 1] = [AnalogPolePair {
    real: -1.5,
    imag: 0.866_025_403_784_438_6,
}];

const BESSEL_ORDER4_UNIT_DELAY_POLES: [AnalogPolePair; 2] = [
    AnalogPolePair {
        real: -2.103_789_397_179_628,
        imag: 2.657_418_041_856_752_6,
    },
    AnalogPolePair {
        real: -2.896_210_602_820_372,
        imag: 0.867_234_128_934_502,
    },
];

const BESSEL_ORDER6_UNIT_DELAY_POLES: [AnalogPolePair; 3] = [
    AnalogPolePair {
        real: -2.515_932_247_810_816_6,
        imag: 4.492_672_953_653_946,
    },
    AnalogPolePair {
        real: -3.735_708_356_325_808,
        imag: 2.626_272_311_447_124_7,
    },
    AnalogPolePair {
        real: -4.248_359_395_863_357,
        imag: 0.867_509_673_231_352_1,
    },
];

const BESSEL_ORDER8_UNIT_DELAY_POLES: [AnalogPolePair; 4] = [
    AnalogPolePair {
        real: -2.838_983_948_897_632_7,
        imag: 6.353_911_298_604_877,
    },
    AnalogPolePair {
        real: -4.368_289_217_202_387,
        imag: 4.414_442_500_471_672,
    },
    AnalogPolePair {
        real: -5.204_840_790_636_704_5,
        imag: 2.616_175_152_642_839,
    },
    AnalogPolePair {
        real: -5.587_886_043_263_149,
        imag: 0.867_614_445_352_703_8,
    },
];

const BESSEL_ORDER2_NORM_POLES: [AnalogPolePair; 1] = [AnalogPolePair {
    real: -1.101_601_330_592_161_5,
    imag: 0.636_009_824_757_034_3,
}];

const BESSEL_ORDER4_NORM_POLES: [AnalogPolePair; 2] = [
    AnalogPolePair {
        real: -0.995_208_764_350_273_5,
        imag: 1.257_105_739_454_666,
    },
    AnalogPolePair {
        real: -1.370_067_830_551_444_2,
        imag: 0.410_249_717_493_751_2,
    },
];

const BESSEL_ORDER6_NORM_POLES: [AnalogPolePair; 3] = [
    AnalogPolePair {
        real: -0.930_656_522_946_856_7,
        imag: 1.661_863_268_942_591_6,
    },
    AnalogPolePair {
        real: -1.381_858_097_596_560_6,
        imag: 0.971_471_890_711_570_5,
    },
    AnalogPolePair {
        real: -1.571_490_403_616_028,
        imag: 0.320_896_374_222_618_7,
    },
];

const BESSEL_ORDER8_NORM_POLES: [AnalogPolePair; 4] = [
    AnalogPolePair {
        real: -0.892_869_718_847_132_8,
        imag: 1.998_325_843_641_295_2,
    },
    AnalogPolePair {
        real: -1.373_841_217_637_364_4,
        imag: 1.388_356_575_877_597,
    },
    AnalogPolePair {
        real: -1.636_939_418_126_823_8,
        imag: 0.822_795_625_139_793_2,
    },
    AnalogPolePair {
        real: -1.757_408_400_401_663,
        imag: 0.272_867_575_102_205_2,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BesselFilterMode {
    LowPass,
    HighPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BesselFilterOrder {
    Order2,
    Order4,
    Order6,
    Order8,
}

impl BesselFilterOrder {
    pub fn order_number(self) -> usize {
        match self {
            Self::Order2 => 2,
            Self::Order4 => 4,
            Self::Order6 => 6,
            Self::Order8 => 8,
        }
    }

    pub fn stage_count(self) -> usize {
        self.order_number() / 2
    }

    pub fn minus_3db_scale(self) -> f64 {
        match self {
            Self::Order2 => BESSEL_ORDER2_W3DB,
            Self::Order4 => BESSEL_ORDER4_W3DB,
            Self::Order6 => BESSEL_ORDER6_W3DB,
            Self::Order8 => BESSEL_ORDER8_W3DB,
        }
    }

    pub fn unit_delay_pole_pairs(self) -> &'static [AnalogPolePair] {
        match self {
            Self::Order2 => &BESSEL_ORDER2_UNIT_DELAY_POLES,
            Self::Order4 => &BESSEL_ORDER4_UNIT_DELAY_POLES,
            Self::Order6 => &BESSEL_ORDER6_UNIT_DELAY_POLES,
            Self::Order8 => &BESSEL_ORDER8_UNIT_DELAY_POLES,
        }
    }

    pub fn normalized_pole_pairs(self) -> &'static [AnalogPolePair] {
        match self {
            Self::Order2 => &BESSEL_ORDER2_NORM_POLES,
            Self::Order4 => &BESSEL_ORDER4_NORM_POLES,
            Self::Order6 => &BESSEL_ORDER6_NORM_POLES,
            Self::Order8 => &BESSEL_ORDER8_NORM_POLES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BesselFilterError {
    InvalidSampleRate,
    InvalidCutoffFrequency,
    StereoLengthMismatch,
    InvalidProbeRange,
    InvalidProbeCount,
    InvalidStepSamples,
}

impl fmt::Display for BesselFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须为有限正数且不低于 1 Hz"),
            Self::InvalidCutoffFrequency => {
                write!(f, "截止频率必须为有限正数且处于有效奈奎斯特范围内")
            }
            Self::StereoLengthMismatch => write!(f, "立体声左右声道缓冲区长度不一致"),
            Self::InvalidProbeRange => write!(f, "群延迟检测频率范围无效"),
            Self::InvalidProbeCount => write!(f, "群延迟检测采样点数必须至少为 2"),
            Self::InvalidStepSamples => write!(f, "阶跃响应测量采样数必须至少为 16"),
        }
    }
}

impl core::error::Error for BesselFilterError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalogPolePair {
    pub real: f64,
    pub imag: f64,
}

impl AnalogPolePair {
    pub fn omega_p(self) -> f64 {
        sqrt_f64(self.real * self.real + self.imag * self.imag)
    }

    pub fn q_factor(self) -> f64 {
        let wp = self.omega_p();
        let denom = -2.0 * self.real;
        if denom <= 0.0 || !denom.is_finite() {
            0.5
        } else {
            wp / denom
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

impl BiquadCoeffs {
    pub fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn frequency_response(self, omega_rad: f64) -> (f64, f64) {
        let (s1, c1) = sin_cos_f64(omega_rad);
        let (s2, c2) = sin_cos_f64(2.0 * omega_rad);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        complex_div((num_re, num_im), (den_re, den_im))
    }

    pub fn magnitude_at(self, omega_rad: f64) -> f64 {
        let (re, im) = self.frequency_response(omega_rad);
        sqrt_f64(re * re + im * im)
    }

    pub fn phase_rad_at(self, omega_rad: f64) -> f64 {
        let (re, im) = self.frequency_response(omega_rad);
        atan2_f64(im, re)
    }

    pub fn group_delay_samples_at(self, omega_rad: f64) -> f64 {
        let (s1, c1) = sin_cos_f64(omega_rad);
        let (s2, c2) = sin_cos_f64(2.0 * omega_rad);

        let b_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let b_im = -(self.b1 * s1 + self.b2 * s2);
        let db_re = self.b1 * c1 + 2.0 * self.b2 * c2;
        let db_im = -(self.b1 * s1 + 2.0 * self.b2 * s2);

        let a_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let a_im = -(self.a1 * s1 + self.a2 * s2);
        let da_re = self.a1 * c1 + 2.0 * self.a2 * c2;
        let da_im = -(self.a1 * s1 + 2.0 * self.a2 * s2);

        let b_ratio = complex_div((db_re, db_im), (b_re, b_im)).0;
        let a_ratio = complex_div((da_re, da_im), (a_re, a_im)).0;
        let delay = b_ratio - a_ratio;
        if delay.is_finite() { delay } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f64, coeffs: BiquadCoeffs) -> f64 {
        let (y, _, _) = self.process_sample_tracked(input, coeffs);
        y
    }

    fn process_sample_tracked(&mut self, input: f64, coeffs: BiquadCoeffs) -> (f64, u64, u64) {
        let (x, mut nf_hits, mut dn_hits) = sanitize_sample(input);
        let (y, nf_y, dn_y) = sanitize_sample(coeffs.b0 * x + self.z1);
        nf_hits += nf_y;
        dn_hits += dn_y;

        let (z1_clean, nf_1, dn_1) = sanitize_sample(coeffs.b1 * x - coeffs.a1 * y + self.z2);
        let (z2_clean, nf_2, dn_2) = sanitize_sample(coeffs.b2 * x - coeffs.a2 * y);
        nf_hits += nf_1 + nf_2;
        dn_hits += dn_1 + dn_2;

        if nf_hits > 0 {
            self.reset();
            (0.0, nf_hits, dn_hits)
        } else {
            self.z1 = z1_clean;
            self.z2 = z2_clean;
            (y, 0, dn_hits)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BesselFilterConfig {
    pub mode: BesselFilterMode,
    pub order: BesselFilterOrder,
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
}

impl BesselFilterConfig {
    pub fn new(
        mode: BesselFilterMode,
        order: BesselFilterOrder,
        sample_rate_hz: f64,
        cutoff_hz: f64,
    ) -> Self {
        Self {
            mode,
            order,
            sample_rate_hz,
            cutoff_hz,
        }
    }

    pub fn validate(&self) -> Result<(), BesselFilterError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ {
            return Err(BesselFilterError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(BesselFilterError::InvalidCutoffFrequency);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupDelayMetrics {
    pub min_samples: f64,
    pub max_samples: f64,
    pub mean_samples: f64,
    pub spread_samples: f64,
    pub spread_percent: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub mean_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepResponseMetrics {
    pub peak: f64,
    pub steady_state: f64,
    pub overshoot_ratio: f64,
    pub overshoot_percent: f64,
    pub settle_samples: usize,
}

#[derive(Debug, Clone)]
pub struct BesselGroupDelayFilter {
    config: BesselFilterConfig,
    stage_count: usize,
    coeffs: [BiquadCoeffs; MAX_STAGES],
    state_left: [BiquadState; MAX_STAGES],
    state_right: [BiquadState; MAX_STAGES],
    denormal_flushed_count: u64,
    non_finite_sanitized_count: u64,
}

impl BesselGroupDelayFilter {
    pub fn new(config: BesselFilterConfig) -> Result<Self, BesselFilterError> {
        config.validate()?;
        let mut coeffs = [BiquadCoeffs::bypass(); MAX_STAGES];
        let stage_count = design_sos_cascade(config, &mut coeffs);
        Ok(Self {
            config,
            stage_count,
            coeffs,
            state_left: [BiquadState::default(); MAX_STAGES],
            state_right: [BiquadState::default(); MAX_STAGES],
            denormal_flushed_count: 0,
            non_finite_sanitized_count: 0,
        })
    }

    pub fn config(&self) -> BesselFilterConfig {
        self.config
    }

    pub fn stage_count(&self) -> usize {
        self.stage_count
    }

    pub fn active_coeffs(&self) -> &[BiquadCoeffs] {
        &self.coeffs[..self.stage_count]
    }

    pub fn set_params(&mut self, config: BesselFilterConfig) -> Result<(), BesselFilterError> {
        config.validate()?;
        let topology_changed = config.mode != self.config.mode
            || config.order != self.config.order
            || (config.sample_rate_hz - self.config.sample_rate_hz).abs() > f64::EPSILON;
        self.stage_count = design_sos_cascade(config, &mut self.coeffs);
        self.config = config;
        if topology_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), BesselFilterError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        self.set_params(next)
    }

    pub fn reset(&mut self) {
        for state in &mut self.state_left {
            state.reset();
        }
        for state in &mut self.state_right {
            state.reset();
        }
    }

    pub fn reset_counters(&mut self) {
        self.denormal_flushed_count = 0;
        self.non_finite_sanitized_count = 0;
    }

    pub fn denormal_flushed_count(&self) -> u64 {
        self.denormal_flushed_count
    }

    pub fn non_finite_sanitized_count(&self) -> u64 {
        self.non_finite_sanitized_count
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let mut sample = input;
        for idx in 0..self.stage_count {
            let (out, nf_hits, dn_hits) =
                self.state_left[idx].process_sample_tracked(sample, self.coeffs[idx]);
            self.non_finite_sanitized_count += nf_hits;
            self.denormal_flushed_count += dn_hits;
            sample = out;
        }
        sample
    }

    pub fn process_stereo_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let mut l = left;
        let mut r = right;
        for idx in 0..self.stage_count {
            let coeff = self.coeffs[idx];
            let (l_out, l_nf, l_dn) = self.state_left[idx].process_sample_tracked(l, coeff);
            let (r_out, r_nf, r_dn) = self.state_right[idx].process_sample_tracked(r, coeff);
            self.non_finite_sanitized_count += l_nf + r_nf;
            self.denormal_flushed_count += l_dn + r_dn;
            l = l_out;
            r = r_out;
        }
        (l, r)
    }

    pub fn process_block_mono(&mut self, samples: &mut [f64]) {
        for sample in samples {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), BesselFilterError> {
        if left.len() != right.len() {
            return Err(BesselFilterError::StereoLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_block_mono_f32(&mut self, samples: &mut [f32]) {
        for sample in samples {
            let out = self.process_sample(f64::from(*sample));
            *sample = out as f32;
        }
    }

    pub fn process_block_stereo_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BesselFilterError> {
        if left.len() != right.len() {
            return Err(BesselFilterError::StereoLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(f64::from(*l), f64::from(*r));
            *l = out_l as f32;
            *r = out_r as f32;
        }
        Ok(())
    }

    pub fn magnitude_at(&self, freq_hz: f64) -> f64 {
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut mag = 1.0;
        for idx in 0..self.stage_count {
            mag *= self.coeffs[idx].magnitude_at(omega);
        }
        mag
    }

    pub fn magnitude_db_at(&self, freq_hz: f64) -> f64 {
        let mag = self.magnitude_at(freq_hz);
        if mag <= DENORMAL_THRESHOLD {
            -600.0
        } else {
            20.0 * log10_f64(mag)
        }
    }

    pub fn phase_rad_at(&self, freq_hz: f64) -> f64 {
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut phase = 0.0;
        for idx in 0..self.stage_count {
            phase += self.coeffs[idx].phase_rad_at(omega);
        }
        phase
    }

    pub fn group_delay_samples_at(&self, freq_hz: f64) -> f64 {
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut delay = 0.0;
        for idx in 0..self.stage_count {
            delay += self.coeffs[idx].group_delay_samples_at(omega);
        }
        delay
    }

    pub fn group_delay_ms_at(&self, freq_hz: f64) -> f64 {
        1000.0 * self.group_delay_samples_at(freq_hz) / self.config.sample_rate_hz
    }

    pub fn group_delay_flatness(
        &self,
        low_hz: f64,
        high_hz: f64,
        points: usize,
    ) -> Result<GroupDelayMetrics, BesselFilterError> {
        let nyquist = 0.5 * self.config.sample_rate_hz;
        if !low_hz.is_finite()
            || !high_hz.is_finite()
            || low_hz < 0.0
            || high_hz <= low_hz
            || high_hz >= nyquist
        {
            return Err(BesselFilterError::InvalidProbeRange);
        }
        if points < 2 {
            return Err(BesselFilterError::InvalidProbeCount);
        }

        let mut min_samples = f64::INFINITY;
        let mut max_samples = f64::NEG_INFINITY;
        let mut sum_samples = 0.0;
        let step = (high_hz - low_hz) / (points - 1) as f64;

        for idx in 0..points {
            let freq = low_hz + step * idx as f64;
            let delay = self.group_delay_samples_at(freq);
            if delay < min_samples {
                min_samples = delay;
            }
            if delay > max_samples {
                max_samples = delay;
            }
            sum_samples += delay;
        }

        let mean_samples = sum_samples / points as f64;
        let spread_samples = max_samples - min_samples;
        let spread_percent = if mean_samples.abs() > DENORMAL_THRESHOLD {
            100.0 * spread_samples / mean_samples.abs()
        } else {
            0.0
        };
        let to_ms = 1000.0 / self.config.sample_rate_hz;

        Ok(GroupDelayMetrics {
            min_samples,
            max_samples,
            mean_samples,
            spread_samples,
            spread_percent,
            min_ms: min_samples * to_ms,
            max_ms: max_samples * to_ms,
            mean_ms: mean_samples * to_ms,
        })
    }

    pub fn measure_step_overshoot(
        &self,
        max_samples: usize,
    ) -> Result<StepResponseMetrics, BesselFilterError> {
        if max_samples < 16 {
            return Err(BesselFilterError::InvalidStepSamples);
        }

        let mut probe = Self::new(self.config)?;
        let mut peak = 0.0;
        let mut last = 0.0;
        let mut last_outside_band = 0usize;
        let steady_target = match self.config.mode {
            BesselFilterMode::LowPass => 1.0,
            BesselFilterMode::HighPass => 0.0,
        };
        let settle_band = 0.02;

        for idx in 0..max_samples {
            let y = probe.process_sample(1.0);
            if y > peak {
                peak = y;
            }
            if (y - steady_target).abs() > settle_band {
                last_outside_band = idx + 1;
            }
            last = y;
        }

        let overshoot_ratio = if peak > 1.0 { peak - 1.0 } else { 0.0 };

        Ok(StepResponseMetrics {
            peak,
            steady_state: last,
            overshoot_ratio,
            overshoot_percent: overshoot_ratio * 100.0,
            settle_samples: last_outside_band,
        })
    }
}

fn design_sos_cascade(config: BesselFilterConfig, out: &mut [BiquadCoeffs; MAX_STAGES]) -> usize {
    for slot in out.iter_mut() {
        *slot = BiquadCoeffs::bypass();
    }

    let poles = config.order.normalized_pole_pairs();
    let k = tan_f64(PI * config.cutoff_hz / config.sample_rate_hz);

    for (idx, pole) in poles.iter().enumerate() {
        let wp = pole.omega_p();
        let qp = pole.q_factor();
        out[idx] = match config.mode {
            BesselFilterMode::LowPass => {
                let g = wp * k;
                let g2 = g * g;
                let inv_a0 = 1.0 / (1.0 + g / qp + g2);
                BiquadCoeffs {
                    b0: g2 * inv_a0,
                    b1: 2.0 * g2 * inv_a0,
                    b2: g2 * inv_a0,
                    a1: 2.0 * (g2 - 1.0) * inv_a0,
                    a2: (1.0 - g / qp + g2) * inv_a0,
                }
            }
            BesselFilterMode::HighPass => {
                let g = k / wp;
                let g2 = g * g;
                let inv_a0 = 1.0 / (1.0 + g / qp + g2);
                BiquadCoeffs {
                    b0: inv_a0,
                    b1: -2.0 * inv_a0,
                    b2: inv_a0,
                    a1: 2.0 * (g2 - 1.0) * inv_a0,
                    a2: (1.0 - g / qp + g2) * inv_a0,
                }
            }
        };
    }

    poles.len()
}

fn sanitize_sample(value: f64) -> (f64, u64, u64) {
    if !value.is_finite() {
        (0.0, 1, 0)
    } else if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
        (0.0, 0, 1)
    } else {
        (value, 0, 0)
    }
}

fn complex_div(num: (f64, f64), den: (f64, f64)) -> (f64, f64) {
    let norm = den.0 * den.0 + den.1 * den.1;
    if norm <= DENORMAL_THRESHOLD || !norm.is_finite() {
        (0.0, 0.0)
    } else {
        (
            (num.0 * den.0 + num.1 * den.1) / norm,
            (num.1 * den.0 - num.0 * den.1) / norm,
        )
    }
}

fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let bits = value.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = exp / 2;
    let guess_bits = ((half_exp + 1023) as u64) << 52;
    let mut x = f64::from_bits(guess_bits).max(1.0e-150);
    for _ in 0..8 {
        x = 0.5 * (x + value / x);
    }
    x
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let mut x = angle % TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }

    let half_pi = 0.5 * PI;
    let (r, sin_sign, cos_sign, swap) = if x > half_pi {
        (PI - x, 1.0, -1.0, false)
    } else if x < -half_pi {
        (-PI - x, 1.0, -1.0, false)
    } else {
        (x, 1.0, 1.0, false)
    };

    let (u, s_sign, c_sign, do_swap) = if r > 0.25 * PI {
        (half_pi - r, sin_sign, cos_sign, true)
    } else if r < -0.25 * PI {
        (-half_pi - r, -sin_sign, cos_sign, true)
    } else {
        (r, sin_sign, cos_sign, swap)
    };

    let u2 = u * u;
    let mut s_term = u;
    let mut s_sum = u;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;

    for n in 1..=9 {
        let f = (2 * n) as f64;
        s_term *= -u2 / (f * (f + 1.0));
        s_sum += s_term;
        c_term *= -u2 / ((f - 1.0) * f);
        c_sum += c_term;
    }

    if do_swap {
        let s_out = s_sign * c_sum;
        let c_out = if r < -0.25 * PI {
            -c_sign * s_sum
        } else {
            c_sign * s_sum
        };
        (s_out, c_out)
    } else {
        (s_sign * s_sum, c_sign * c_sum)
    }
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if c.abs() <= DENORMAL_THRESHOLD {
        if s >= 0.0 { 1.0e15 } else { -1.0e15 }
    } else {
        s / c
    }
}

fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            0.5 * PI
        } else {
            -0.5 * PI
        };
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut v = x.abs();
    let inverted = if v > 1.0 {
        v = 1.0 / v;
        true
    } else {
        false
    };
    let offset = if v > 0.267_949_192_431_122_7 {
        let sqrt3 = 1.732_050_807_568_877_2;
        v = (sqrt3 * v - 1.0) / (sqrt3 + v);
        PI / 6.0
    } else {
        0.0
    };

    let v2 = v * v;
    let mut term = v;
    let mut sum = v;
    for k in 1..=12 {
        term *= -v2;
        sum += term / (2 * k + 1) as f64;
    }

    let reduced = offset + sum;
    let mag = if inverted {
        0.5 * PI - reduced
    } else {
        reduced
    };
    sign * mag
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_f64(y / x) + PI
        } else {
            atan_f64(y / x) - PI
        }
    } else if y > 0.0 {
        0.5 * PI
    } else if y < 0.0 {
        -0.5 * PI
    } else {
        0.0
    }
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    for k in 1..=14 {
        term *= t2;
        sum += term / (2 * k + 1) as f64;
    }
    exp as f64 * LN2 + 2.0 * sum
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN10
}

#[cfg(test)]
mod tests;
