#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = 3.14159265358979323846;
const LN2: f64 = 0.69314718055994530942;
const INV_LN2: f64 = 1.44269504088896340736;
const LN10_DIV_20: f64 = 0.11512925464970228420;
const HALFBAND_TAPS: usize = 15;
const HALFBAND_COEFFS: [f64; HALFBAND_TAPS] = [
    -0.00807403396191012,
    0.0,
    0.04422548394815505,
    0.0,
    -0.1151114569262381,
    0.0,
    0.32896000693999317,
    0.5,
    0.32896000693999317,
    0.0,
    -0.1151114569262381,
    0.0,
    0.04422548394815505,
    0.0,
    -0.00807403396191012,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeShaperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidBiasOffset,
    InvalidBiasDriftAmount,
    InvalidBiasSagMs,
    InvalidAsymmetry,
    InvalidDryWet,
    InvalidOutputTrimDb,
    InvalidDcBlockHz,
    BufferLengthMismatch,
}

impl TriodeShaperError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且在 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidDriveDb => "驱动增益必须为有限数值且在 0.0 dB 至 36.0 dB 范围内",
            Self::InvalidBiasOffset => "静态栅偏置必须为有限数值且在 -0.75 至 0.75 范围内",
            Self::InvalidBiasDriftAmount => "偏置漂移量必须为有限数值且在 0.0 至 1.0 范围内",
            Self::InvalidBiasSagMs => {
                "偏置漂移时间常数必须为有限数值且在 5.0 ms 至 500.0 ms 范围内"
            }
            Self::InvalidAsymmetry => "不对称系数必须为有限数值且在 0.0 至 1.0 范围内",
            Self::InvalidDryWet => "干湿比混合系数必须为有限数值且在 0.0 至 1.0 范围内",
            Self::InvalidOutputTrimDb => {
                "输出补偿增益必须为有限数值且在 -24.0 dB 至 24.0 dB 范围内"
            }
            Self::InvalidDcBlockHz => {
                "直流隔直截止频率必须为有限数值且在 5.0 Hz 至 120.0 Hz 范围内"
            }
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for TriodeShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeShaperConfig {
    pub sample_rate_hz: f64,
    pub drive_db: f64,
    pub bias_offset: f64,
    pub bias_drift_amount: f64,
    pub bias_sag_ms: f64,
    pub asymmetry: f64,
    pub dry_wet: f64,
    pub output_trim_db: f64,
    pub dc_block_hz: f64,
    pub oversampling_2x: bool,
    pub dc_block_enabled: bool,
}

impl Default for TriodeShaperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            drive_db: 12.0,
            bias_offset: 0.12,
            bias_drift_amount: 0.35,
            bias_sag_ms: 45.0,
            asymmetry: 0.45,
            dry_wet: 1.0,
            output_trim_db: 0.0,
            dc_block_hz: 20.0,
            oversampling_2x: true,
            dc_block_enabled: true,
        }
    }
}

impl TriodeShaperConfig {
    pub fn warm_bus(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            drive_db: 6.0,
            bias_offset: 0.08,
            bias_drift_amount: 0.2,
            bias_sag_ms: 60.0,
            asymmetry: 0.3,
            dry_wet: 0.65,
            output_trim_db: -1.5,
            dc_block_hz: 18.0,
            oversampling_2x: true,
            dc_block_enabled: true,
        }
    }

    pub fn vocal_presence(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            drive_db: 10.0,
            bias_offset: 0.18,
            bias_drift_amount: 0.35,
            bias_sag_ms: 35.0,
            asymmetry: 0.55,
            dry_wet: 0.8,
            output_trim_db: -2.0,
            dc_block_hz: 24.0,
            oversampling_2x: true,
            dc_block_enabled: true,
        }
    }

    pub fn drum_crunch(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            drive_db: 18.0,
            bias_offset: 0.24,
            bias_drift_amount: 0.65,
            bias_sag_ms: 25.0,
            asymmetry: 0.72,
            dry_wet: 0.9,
            output_trim_db: -4.0,
            dc_block_hz: 20.0,
            oversampling_2x: true,
            dc_block_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), TriodeShaperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(TriodeShaperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite() || self.drive_db < 0.0 || self.drive_db > 36.0 {
            return Err(TriodeShaperError::InvalidDriveDb);
        }
        if !self.bias_offset.is_finite() || self.bias_offset < -0.75 || self.bias_offset > 0.75 {
            return Err(TriodeShaperError::InvalidBiasOffset);
        }
        if !self.bias_drift_amount.is_finite()
            || self.bias_drift_amount < 0.0
            || self.bias_drift_amount > 1.0
        {
            return Err(TriodeShaperError::InvalidBiasDriftAmount);
        }
        if !self.bias_sag_ms.is_finite() || self.bias_sag_ms < 5.0 || self.bias_sag_ms > 500.0 {
            return Err(TriodeShaperError::InvalidBiasSagMs);
        }
        if !self.asymmetry.is_finite() || self.asymmetry < 0.0 || self.asymmetry > 1.0 {
            return Err(TriodeShaperError::InvalidAsymmetry);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(TriodeShaperError::InvalidDryWet);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -24.0
            || self.output_trim_db > 24.0
        {
            return Err(TriodeShaperError::InvalidOutputTrimDb);
        }
        if !self.dc_block_hz.is_finite() || self.dc_block_hz < 5.0 || self.dc_block_hz > 120.0 {
            return Err(TriodeShaperError::InvalidDcBlockHz);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeTelemetry {
    pub input_peak: f64,
    pub output_peak: f64,
    pub current_bias_shift: f64,
    pub dc_estimate: f64,
    pub asymmetry_excursion: f64,
    pub samples_processed: u64,
}

impl Default for TriodeTelemetry {
    fn default() -> Self {
        Self {
            input_peak: 0.0,
            output_peak: 0.0,
            current_bias_shift: 0.0,
            dc_estimate: 0.0,
            asymmetry_excursion: 0.0,
            samples_processed: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfbandFir {
    history: [f64; HALFBAND_TAPS],
    write_idx: usize,
}

impl HalfbandFir {
    fn new() -> Self {
        Self {
            history: [0.0; HALFBAND_TAPS],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.history = [0.0; HALFBAND_TAPS];
        self.write_idx = 0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let clean = sanitize_sample(input);
        self.history[self.write_idx] = clean;
        let mut acc = 0.0;
        let mut idx = self.write_idx;
        let mut tap = 0;
        while tap < HALFBAND_TAPS {
            let coeff = HALFBAND_COEFFS[tap];
            if coeff != 0.0 {
                acc += coeff * self.history[idx];
            }
            if idx == 0 {
                idx = HALFBAND_TAPS - 1;
            } else {
                idx -= 1;
            }
            tap += 1;
        }
        self.write_idx += 1;
        if self.write_idx == HALFBAND_TAPS {
            self.write_idx = 0;
        }
        acc
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut blocker = Self {
            coeff: 0.995,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        blocker.update(sample_rate_hz, cutoff_hz);
        blocker
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        self.coeff = exp_f64(-omega).clamp(0.90, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let clean = sanitize_sample(input);
        let y = clean - self.prev_in + self.coeff * self.prev_out;
        self.prev_in = clean;
        self.prev_out = sanitize_sample(y);
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TriodeWaveshaperDsp {
    config: TriodeShaperConfig,
    drive_linear: f64,
    trim_linear: f64,
    bias_attack_coeff: f64,
    bias_release_coeff: f64,
    bias_state: f64,
    up_fir: HalfbandFir,
    down_fir: HalfbandFir,
    dry_delay: [f64; HALFBAND_TAPS],
    dry_delay_idx: usize,
    dc_blocker: DcBlocker,
    dc_tracker: f64,
    dc_tracker_coeff: f64,
    telemetry: TriodeTelemetry,
}

impl TriodeWaveshaperDsp {
    pub fn new(config: TriodeShaperConfig) -> Result<Self, TriodeShaperError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            drive_linear: 1.0,
            trim_linear: 1.0,
            bias_attack_coeff: 0.01,
            bias_release_coeff: 0.001,
            bias_state: 0.0,
            up_fir: HalfbandFir::new(),
            down_fir: HalfbandFir::new(),
            dry_delay: [0.0; HALFBAND_TAPS],
            dry_delay_idx: 0,
            dc_blocker: DcBlocker::new(config.sample_rate_hz, config.dc_block_hz),
            dc_tracker: 0.0,
            dc_tracker_coeff: 0.001,
            telemetry: TriodeTelemetry::default(),
        };
        dsp.recompute_coefficients();
        Ok(dsp)
    }

    pub fn config(&self) -> TriodeShaperConfig {
        self.config
    }

    pub fn set_config(&mut self, config: TriodeShaperConfig) -> Result<(), TriodeShaperError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.bias_state = 0.0;
        self.up_fir.reset();
        self.down_fir.reset();
        self.dry_delay = [0.0; HALFBAND_TAPS];
        self.dry_delay_idx = 0;
        self.dc_blocker.reset();
        self.dc_tracker = 0.0;
        self.telemetry = TriodeTelemetry::default();
    }

    pub fn latency_samples(&self) -> usize {
        if self.config.oversampling_2x {
            HALFBAND_TAPS - 1
        } else {
            0
        }
    }

    pub fn telemetry(&self) -> TriodeTelemetry {
        self.telemetry
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry_in = sanitize_sample(input);
        let in_abs = dry_in.abs();
        if in_abs > self.telemetry.input_peak {
            self.telemetry.input_peak = in_abs;
        }

        let (wet_core, aligned_dry) = if self.config.oversampling_2x {
            let s0 = self.up_fir.process(dry_in * 2.0);
            let s1 = self.up_fir.process(0.0);
            let w0 = self.process_triode_stage(s0);
            let w1 = self.process_triode_stage(s1);
            let _d0 = self.down_fir.process(w0);
            let d1 = self.down_fir.process(w1);
            let delayed = self.push_dry_delay(dry_in);
            (d1, delayed)
        } else {
            let w = self.process_triode_stage(dry_in);
            (w, dry_in)
        };

        let dc_cleaned = if self.config.dc_block_enabled {
            self.dc_blocker.process(wet_core)
        } else {
            wet_core
        };

        self.dc_tracker += self.dc_tracker_coeff * (dc_cleaned - self.dc_tracker);

        let mixed = aligned_dry * (1.0 - self.config.dry_wet) + dc_cleaned * self.config.dry_wet;
        let out = sanitize_sample(mixed * self.trim_linear);
        let out_abs = out.abs();
        if out_abs > self.telemetry.output_peak {
            self.telemetry.output_peak = out_abs;
        }
        self.telemetry.current_bias_shift = -self.bias_state * self.config.bias_drift_amount;
        self.telemetry.dc_estimate = self.dc_tracker;
        self.telemetry.samples_processed = self.telemetry.samples_processed.saturating_add(1);
        out
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), TriodeShaperError> {
        if input.len() != output.len() {
            return Err(TriodeShaperError::BufferLengthMismatch);
        }
        for (dst, src) in output.iter_mut().zip(input.iter()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    fn recompute_coefficients(&mut self) {
        self.drive_linear = db_to_linear(self.config.drive_db);
        self.trim_linear = db_to_linear(self.config.output_trim_db);
        let internal_rate = if self.config.oversampling_2x {
            self.config.sample_rate_hz * 2.0
        } else {
            self.config.sample_rate_hz
        };
        let release_tau_s = self.config.bias_sag_ms * 0.001;
        let attack_tau_s = (release_tau_s * 0.15).max(0.0015);
        self.bias_attack_coeff =
            (1.0 - exp_f64(-1.0 / (attack_tau_s * internal_rate))).clamp(0.0, 1.0);
        self.bias_release_coeff =
            (1.0 - exp_f64(-1.0 / (release_tau_s * internal_rate))).clamp(0.0, 1.0);
        self.dc_blocker
            .update(self.config.sample_rate_hz, self.config.dc_block_hz);
        self.dc_tracker_coeff =
            (1.0 - exp_f64(-1.0 / (0.1 * self.config.sample_rate_hz))).clamp(0.0, 1.0);
    }

    fn push_dry_delay(&mut self, sample: f64) -> f64 {
        let delay_len = HALFBAND_TAPS - 1;
        let read_idx = (self.dry_delay_idx + HALFBAND_TAPS - delay_len) % HALFBAND_TAPS;
        let delayed = self.dry_delay[read_idx];
        self.dry_delay[self.dry_delay_idx] = sample;
        self.dry_delay_idx = (self.dry_delay_idx + 1) % HALFBAND_TAPS;
        delayed
    }

    fn process_triode_stage(&mut self, sample: f64) -> f64 {
        let driven = sanitize_sample(sample * self.drive_linear);
        let conduction = (driven + self.config.bias_offset - 0.15).max(0.0).min(4.0);
        let coeff = if conduction > self.bias_state {
            self.bias_attack_coeff
        } else {
            self.bias_release_coeff
        };
        self.bias_state += coeff * (conduction - self.bias_state);
        self.bias_state = self.bias_state.clamp(0.0, 0.85);

        let effective_bias = (self.config.bias_offset
            - self.bias_state * self.config.bias_drift_amount)
            .clamp(-0.85, 0.85);
        let asym = self.config.asymmetry;
        let quiescent = triode_curve(effective_bias, asym);
        let shaped = triode_curve(driven + effective_bias, asym) - quiescent;
        let excursion = (triode_curve(driven + effective_bias, asym)
            + triode_curve(-driven + effective_bias, asym)
            - 2.0 * quiescent)
            .abs();
        if excursion > self.telemetry.asymmetry_excursion {
            self.telemetry.asymmetry_excursion = excursion;
        }
        sanitize_sample(shaped)
    }
}

fn triode_curve(x: f64, asymmetry: f64) -> f64 {
    let x_clamped = x.clamp(-16.0, 16.0);
    if x_clamped >= 0.0 {
        let pos_k = 1.0 + asymmetry * 0.75;
        let soft = tanh_f64(x_clamped * pos_k) / pos_k;
        let even_blend = 1.0 - asymmetry * 0.25 * tanh_f64(x_clamped * 0.5);
        soft * even_blend + 0.08 * asymmetry * tanh_f64(x_clamped * x_clamped * 0.35)
    } else {
        let neg_k = 1.0 - asymmetry * 0.35;
        let inv_neg_k = 1.0 / neg_k.max(0.5);
        tanh_f64(x_clamped * neg_k) * inv_neg_k
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        x.clamp(-32.0, 32.0)
    } else {
        0.0
    }
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN10_DIV_20)
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let abs_x = x.abs();
    let e = exp_f64(-2.0 * abs_x);
    let mag = (1.0 - e) / (1.0 + e);
    if x < 0.0 { -mag } else { mag }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = x.clamp(-60.0, 60.0);
    let k_float = xc * INV_LN2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = xc - (k as f64) * LN2;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0 + r * (1.0 / 5040.0 + r * (1.0 / 40320.0))))))));
    let scale_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(scale_bits)
}

#[cfg(test)]
mod tests;
