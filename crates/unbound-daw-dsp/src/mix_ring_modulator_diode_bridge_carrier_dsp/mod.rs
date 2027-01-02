#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const TAU: f64 = PI * 2.0;
const HALF_PI: f64 = PI * 0.5;
const LN2: f64 = core::f64::consts::LN_2;
const FIR_TAPS: usize = 31;
const FIR_HALF: usize = FIR_TAPS / 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingModError {
    InvalidSampleRate,
    InvalidCarrierFrequency,
    InvalidCarrierDrive,
    InvalidModulatorDrive,
    InvalidDiodeThreshold,
    InvalidDiodeLinearRegion,
    InvalidDiodeSlope,
    InvalidDiodeAsymmetry,
    InvalidCarrierSymmetry,
    InvalidTransformerSaturation,
    InvalidTransformerHpf,
    InvalidMix,
    InvalidOutputGain,
    InvalidSmoothingMs,
    BufferLengthMismatch,
}

impl fmt::Display for RingModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间且为有限值",
            Self::InvalidCarrierFrequency => "载波频率无效，必须为有限正数且低于奈奎斯特频率",
            Self::InvalidCarrierDrive => "载波驱动无效，必须在 0.05 至 12.0 之间",
            Self::InvalidModulatorDrive => "调制输入驱动无效，必须在 0.05 至 12.0 之间",
            Self::InvalidDiodeThreshold => "二极管导通阈值无效，必须在 0.01 至 2.0 之间",
            Self::InvalidDiodeLinearRegion => "二极管线性区电压无效，必须大于导通阈值且不超过 4.0",
            Self::InvalidDiodeSlope => "二极管正向斜率无效，必须在 0.05 至 3.0 之间",
            Self::InvalidDiodeAsymmetry => "二极管桥臂失配度无效，必须在 -0.5 至 0.5 之间",
            Self::InvalidCarrierSymmetry => "载波直流偏移对称度无效，必须在 -1.0 至 1.0 之间",
            Self::InvalidTransformerSaturation => "变压器磁饱和强度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidTransformerHpf => {
                "变压器隔直高通截止频率无效，必须在 5.0 至 200.0 Hz 之间"
            }
            Self::InvalidMix => "干湿比无效，必须在 0.0 至 1.0 之间",
            Self::InvalidOutputGain => "输出增益无效，必须在 0.0 至 4.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须在 0.0 至 200.0 ms 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierWaveform {
    Sine,
    Triangle,
    SoftSquare,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
    X8,
}

impl OversamplingFactor {
    pub fn as_usize(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiodeBridgeRingModConfig {
    pub sample_rate: f64,
    pub carrier_freq_hz: f64,
    pub carrier_waveform: CarrierWaveform,
    pub carrier_drive: f64,
    pub modulator_drive: f64,
    pub diode_vb: f64,
    pub diode_vl: f64,
    pub diode_slope: f64,
    pub diode_asymmetry: f64,
    pub carrier_symmetry: f64,
    pub transformer_sat: f64,
    pub transformer_hpf_hz: f64,
    pub oversampling: OversamplingFactor,
    pub mix: f64,
    pub output_gain: f64,
    pub smoothing_ms: f64,
}

impl Default for DiodeBridgeRingModConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            carrier_freq_hz: 440.0,
            carrier_waveform: CarrierWaveform::Sine,
            carrier_drive: 1.0,
            modulator_drive: 1.0,
            diode_vb: 0.25,
            diode_vl: 1.15,
            diode_slope: 0.65,
            diode_asymmetry: 0.0,
            carrier_symmetry: 0.0,
            transformer_sat: 0.15,
            transformer_hpf_hz: 18.0,
            oversampling: OversamplingFactor::X4,
            mix: 1.0,
            output_gain: 1.0,
            smoothing_ms: 8.0,
        }
    }
}

impl DiodeBridgeRingModConfig {
    pub fn validate(&self) -> Result<(), RingModError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < 8_000.0
            || self.sample_rate > 384_000.0
        {
            return Err(RingModError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate * 0.5;
        if !self.carrier_freq_hz.is_finite()
            || self.carrier_freq_hz < 0.01
            || self.carrier_freq_hz >= nyquist
        {
            return Err(RingModError::InvalidCarrierFrequency);
        }
        if !self.carrier_drive.is_finite() || self.carrier_drive < 0.05 || self.carrier_drive > 12.0
        {
            return Err(RingModError::InvalidCarrierDrive);
        }
        if !self.modulator_drive.is_finite()
            || self.modulator_drive < 0.05
            || self.modulator_drive > 12.0
        {
            return Err(RingModError::InvalidModulatorDrive);
        }
        if !self.diode_vb.is_finite() || self.diode_vb < 0.01 || self.diode_vb > 2.0 {
            return Err(RingModError::InvalidDiodeThreshold);
        }
        if !self.diode_vl.is_finite() || self.diode_vl <= self.diode_vb || self.diode_vl > 4.0 {
            return Err(RingModError::InvalidDiodeLinearRegion);
        }
        if !self.diode_slope.is_finite() || self.diode_slope < 0.05 || self.diode_slope > 3.0 {
            return Err(RingModError::InvalidDiodeSlope);
        }
        if !self.diode_asymmetry.is_finite()
            || self.diode_asymmetry < -0.5
            || self.diode_asymmetry > 0.5
        {
            return Err(RingModError::InvalidDiodeAsymmetry);
        }
        if !self.carrier_symmetry.is_finite()
            || self.carrier_symmetry < -1.0
            || self.carrier_symmetry > 1.0
        {
            return Err(RingModError::InvalidCarrierSymmetry);
        }
        if !self.transformer_sat.is_finite()
            || self.transformer_sat < 0.0
            || self.transformer_sat > 1.0
        {
            return Err(RingModError::InvalidTransformerSaturation);
        }
        if !self.transformer_hpf_hz.is_finite()
            || self.transformer_hpf_hz < 5.0
            || self.transformer_hpf_hz > 200.0
        {
            return Err(RingModError::InvalidTransformerHpf);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(RingModError::InvalidMix);
        }
        if !self.output_gain.is_finite() || self.output_gain < 0.0 || self.output_gain > 4.0 {
            return Err(RingModError::InvalidOutputGain);
        }
        if !self.smoothing_ms.is_finite() || self.smoothing_ms < 0.0 || self.smoothing_ms > 200.0 {
            return Err(RingModError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidebandPair {
    pub upper_hz: f64,
    pub lower_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingModSnapshot {
    pub carrier_phase: f64,
    pub carrier_freq_hz: f64,
    pub input_peak: f64,
    pub output_peak: f64,
    pub dc_bleed_estimate: f64,
    pub oversampling_factor: usize,
    pub processed_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate: f64, smoothing_ms: f64) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        s.set_time_ms(sample_rate, smoothing_ms);
        s
    }

    fn set_time_ms(&mut self, sample_rate: f64, smoothing_ms: f64) {
        if smoothing_ms <= 0.0 {
            self.coeff = 1.0;
        } else {
            let tau_samples = sample_rate * (smoothing_ms * 0.001);
            self.coeff = clamp_f64(1.0 - exp_f64(-1.0 / max_f64(tau_samples, 1.0)), 0.0, 1.0);
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn next(&mut self) -> f64 {
        self.current += (self.target - self.current) * self.coeff;
        self.current
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    coeff: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        let coeff = exp_f64(-TAU * clamp_f64(cutoff_hz, 5.0, sample_rate * 0.25) / sample_rate);
        Self {
            coeff,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn set_cutoff(&mut self, sample_rate: f64, cutoff_hz: f64) {
        self.coeff = exp_f64(-TAU * clamp_f64(cutoff_hz, 5.0, sample_rate * 0.25) / sample_rate);
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.coeff * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct FirLowpass {
    coeffs: [f64; FIR_TAPS],
    buffer: [f64; FIR_TAPS],
    write_idx: usize,
}

impl FirLowpass {
    fn new(cutoff_norm: f64) -> Self {
        let mut coeffs = [0.0; FIR_TAPS];
        let fc = clamp_f64(cutoff_norm, 0.02, 0.48);
        let center = FIR_HALF as f64;
        let mut sum = 0.0;

        let mut i = 0usize;
        while i < FIR_TAPS {
            let n = i as f64 - center;
            let sinc = if abs_f64(n) < 1e-12 {
                2.0 * fc
            } else {
                sin_f64(TAU * fc * n) / (PI * n)
            };
            let w_ratio = i as f64 / (FIR_TAPS - 1) as f64;
            let window = 0.42 - 0.5 * cos_f64(TAU * w_ratio) + 0.08 * cos_f64(2.0 * TAU * w_ratio);
            let h = sinc * window;
            coeffs[i] = h;
            sum += h;
            i += 1;
        }

        if abs_f64(sum) > 1e-12 {
            let inv = 1.0 / sum;
            let mut j = 0usize;
            while j < FIR_TAPS {
                coeffs[j] *= inv;
                j += 1;
            }
        }

        Self {
            coeffs,
            buffer: [0.0; FIR_TAPS],
            write_idx: 0,
        }
    }

    fn process(&mut self, sample: f64) -> f64 {
        self.buffer[self.write_idx] = sample;
        let mut acc = 0.0;
        let mut idx = self.write_idx;
        let mut k = 0usize;
        while k < FIR_TAPS {
            acc += self.buffer[idx] * self.coeffs[k];
            if idx == 0 {
                idx = FIR_TAPS - 1;
            } else {
                idx -= 1;
            }
            k += 1;
        }
        self.write_idx += 1;
        if self.write_idx >= FIR_TAPS {
            self.write_idx = 0;
        }
        acc
    }

    fn reset(&mut self) {
        self.buffer = [0.0; FIR_TAPS];
        self.write_idx = 0;
    }
}

#[derive(Debug, Clone)]
struct ChannelState {
    up_filter: FirLowpass,
    down_filter: FirLowpass,
    ext_up_filter: FirLowpass,
    dc_blocker: DcBlocker,
}

impl ChannelState {
    fn new(sample_rate: f64, hpf_hz: f64, os: OversamplingFactor) -> Self {
        let cutoff = match os {
            OversamplingFactor::X1 => 0.45,
            OversamplingFactor::X2 => 0.22,
            OversamplingFactor::X4 => 0.11,
            OversamplingFactor::X8 => 0.055,
        };
        Self {
            up_filter: FirLowpass::new(cutoff),
            down_filter: FirLowpass::new(cutoff),
            ext_up_filter: FirLowpass::new(cutoff),
            dc_blocker: DcBlocker::new(sample_rate, hpf_hz),
        }
    }

    fn reset(&mut self) {
        self.up_filter.reset();
        self.down_filter.reset();
        self.ext_up_filter.reset();
        self.dc_blocker.reset();
    }
}

#[derive(Debug, Clone)]
pub struct DiodeBridgeRingMod {
    config: DiodeBridgeRingModConfig,
    phase: f64,
    freq_smoother: OnePoleSmoother,
    carrier_drive_smoother: OnePoleSmoother,
    mod_drive_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    gain_smoother: OnePoleSmoother,
    left: ChannelState,
    right: ChannelState,
    norm_scale: f64,
    input_peak: f64,
    output_peak: f64,
    dc_bleed_est: f64,
    processed_samples: u64,
}

impl DiodeBridgeRingMod {
    pub fn new(config: DiodeBridgeRingModConfig) -> Result<Self, RingModError> {
        config.validate()?;
        let norm_scale = compute_bridge_norm(config.diode_vb, config.diode_vl, config.diode_slope);
        let os_sr = config.sample_rate;
        Ok(Self {
            config,
            phase: 0.0,
            freq_smoother: OnePoleSmoother::new(config.carrier_freq_hz, os_sr, config.smoothing_ms),
            carrier_drive_smoother: OnePoleSmoother::new(
                config.carrier_drive,
                os_sr,
                config.smoothing_ms,
            ),
            mod_drive_smoother: OnePoleSmoother::new(
                config.modulator_drive,
                os_sr,
                config.smoothing_ms,
            ),
            mix_smoother: OnePoleSmoother::new(config.mix, os_sr, config.smoothing_ms),
            gain_smoother: OnePoleSmoother::new(config.output_gain, os_sr, config.smoothing_ms),
            left: ChannelState::new(
                config.sample_rate,
                config.transformer_hpf_hz,
                config.oversampling,
            ),
            right: ChannelState::new(
                config.sample_rate,
                config.transformer_hpf_hz,
                config.oversampling,
            ),
            norm_scale,
            input_peak: 0.0,
            output_peak: 0.0,
            dc_bleed_est: 0.0,
            processed_samples: 0,
        })
    }

    pub fn config(&self) -> &DiodeBridgeRingModConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: DiodeBridgeRingModConfig) -> Result<(), RingModError> {
        config.validate()?;
        let os_changed = config.oversampling != self.config.oversampling;
        let sr_changed = abs_f64(config.sample_rate - self.config.sample_rate) > 1e-9;

        self.norm_scale = compute_bridge_norm(config.diode_vb, config.diode_vl, config.diode_slope);
        self.freq_smoother
            .set_time_ms(config.sample_rate, config.smoothing_ms);
        self.carrier_drive_smoother
            .set_time_ms(config.sample_rate, config.smoothing_ms);
        self.mod_drive_smoother
            .set_time_ms(config.sample_rate, config.smoothing_ms);
        self.mix_smoother
            .set_time_ms(config.sample_rate, config.smoothing_ms);
        self.gain_smoother
            .set_time_ms(config.sample_rate, config.smoothing_ms);

        self.freq_smoother.set_target(config.carrier_freq_hz);
        self.carrier_drive_smoother.set_target(config.carrier_drive);
        self.mod_drive_smoother.set_target(config.modulator_drive);
        self.mix_smoother.set_target(config.mix);
        self.gain_smoother.set_target(config.output_gain);

        if os_changed || sr_changed {
            self.left = ChannelState::new(
                config.sample_rate,
                config.transformer_hpf_hz,
                config.oversampling,
            );
            self.right = ChannelState::new(
                config.sample_rate,
                config.transformer_hpf_hz,
                config.oversampling,
            );
        } else {
            self.left
                .dc_blocker
                .set_cutoff(config.sample_rate, config.transformer_hpf_hz);
            self.right
                .dc_blocker
                .set_cutoff(config.sample_rate, config.transformer_hpf_hz);
        }

        self.config = config;
        Ok(())
    }

    pub fn set_carrier_freq(&mut self, freq_hz: f64) -> Result<(), RingModError> {
        let nyquist = self.config.sample_rate * 0.5;
        if !freq_hz.is_finite() || freq_hz < 0.01 || freq_hz >= nyquist {
            return Err(RingModError::InvalidCarrierFrequency);
        }
        self.config.carrier_freq_hz = freq_hz;
        self.freq_smoother.set_target(freq_hz);
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), RingModError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(RingModError::InvalidMix);
        }
        self.config.mix = mix;
        self.mix_smoother.set_target(mix);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.freq_smoother.snap(self.config.carrier_freq_hz);
        self.carrier_drive_smoother.snap(self.config.carrier_drive);
        self.mod_drive_smoother.snap(self.config.modulator_drive);
        self.mix_smoother.snap(self.config.mix);
        self.gain_smoother.snap(self.config.output_gain);
        self.left.reset();
        self.right.reset();
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.dc_bleed_est = 0.0;
        self.processed_samples = 0;
    }

    pub fn sidebands_for(&self, modulator_freq_hz: f64) -> SidebandPair {
        let fc = self.config.carrier_freq_hz;
        let fm = abs_f64(modulator_freq_hz);
        SidebandPair {
            upper_hz: fm + fc,
            lower_hz: abs_f64(fm - fc),
        }
    }

    pub fn snapshot(&self) -> RingModSnapshot {
        RingModSnapshot {
            carrier_phase: self.phase,
            carrier_freq_hz: self.freq_smoother.current,
            input_peak: self.input_peak,
            output_peak: self.output_peak,
            dc_bleed_estimate: self.dc_bleed_est,
            oversampling_factor: self.config.oversampling.as_usize(),
            processed_samples: self.processed_samples,
        }
    }

    pub fn eval_bridge(&self, modulator: f64, carrier: f64) -> f64 {
        let asym = self.config.diode_asymmetry;
        let vb = self.config.diode_vb;
        let vl = self.config.diode_vl;
        let h = self.config.diode_slope;
        let vb_p = max_f64(0.005, vb * (1.0 + asym));
        let vb_n = max_f64(0.005, vb * (1.0 - asym));
        let vl_p = max_f64(vb_p + 0.02, vl * (1.0 + asym * 0.5));
        let vl_n = max_f64(vb_n + 0.02, vl * (1.0 - asym * 0.5));

        let c_eff = carrier + self.config.carrier_symmetry * 0.5;
        let raw = diode_bridge_core(modulator, c_eff, vb_p, vb_n, vl_p, vl_n, h);
        raw * self.norm_scale
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.process_internal(input, 0.0, false)
    }

    pub fn process_sample_external(&mut self, input: f64, external_carrier: f64) -> f64 {
        self.process_internal(input, external_carrier, true)
    }

    pub fn process_stereo(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let clean_l = sanitize_sample(in_l);
        let clean_r = sanitize_sample(in_r);
        let fc = self.freq_smoother.next();
        let c_drive = self.carrier_drive_smoother.next();
        let m_drive = self.mod_drive_smoother.next();
        let mix = self.mix_smoother.next();
        let out_gain = self.gain_smoother.next();

        let os = self.config.oversampling.as_usize();
        let os_sr = self.config.sample_rate * os as f64;
        let dt = clamp_f64(fc / os_sr, 0.0, 0.49);

        let (wet_l, wet_r) = if os == 1 {
            let carrier = self.next_carrier_sample(dt) * c_drive;
            let raw_l = self.eval_bridge(clean_l * m_drive, carrier);
            let raw_r = self.eval_bridge(clean_r * m_drive, carrier);
            (
                apply_transformer(raw_l, self.config.transformer_sat),
                apply_transformer(raw_r, self.config.transformer_sat),
            )
        } else {
            let mut sub_l = 0.0;
            let mut sub_r = 0.0;
            let mut k = 0usize;
            while k < os {
                let up_in_l = if k == 0 { clean_l * os as f64 } else { 0.0 };
                let up_in_r = if k == 0 { clean_r * os as f64 } else { 0.0 };
                let filt_l = self.left.up_filter.process(up_in_l);
                let filt_r = self.right.up_filter.process(up_in_r);
                let carrier = self.next_carrier_sample(dt) * c_drive;
                let raw_l = self.eval_bridge(filt_l * m_drive, carrier);
                let raw_r = self.eval_bridge(filt_r * m_drive, carrier);
                let sat_l = apply_transformer(raw_l, self.config.transformer_sat);
                let sat_r = apply_transformer(raw_r, self.config.transformer_sat);
                sub_l = self.left.down_filter.process(sat_l);
                sub_r = self.right.down_filter.process(sat_r);
                k += 1;
            }
            (sub_l, sub_r)
        };

        let dc_l = self.left.dc_blocker.process(wet_l);
        let dc_r = self.right.dc_blocker.process(wet_r);
        let out_l = (clean_l * (1.0 - mix) + dc_l * mix) * out_gain;
        let out_r = (clean_r * (1.0 - mix) + dc_r * mix) * out_gain;

        let in_mag = max_f64(abs_f64(clean_l), abs_f64(clean_r));
        let out_mag = max_f64(abs_f64(out_l), abs_f64(out_r));
        self.record_metrics(in_mag, out_mag, dc_l);
        (out_l, out_r)
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) -> Result<(), RingModError> {
        if input.len() != output.len() {
            return Err(RingModError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_external(
        &mut self,
        input: &[f64],
        external_carrier: &[f64],
        output: &mut [f64],
    ) -> Result<(), RingModError> {
        if input.len() != output.len() || input.len() != external_carrier.len() {
            return Err(RingModError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < input.len() {
            output[i] = self.process_sample_external(input[i], external_carrier[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), RingModError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(RingModError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < in_l.len() {
            let (l, r) = self.process_stereo(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
            i += 1;
        }
        Ok(())
    }

    fn process_internal(&mut self, input: f64, external_carrier: f64, use_external: bool) -> f64 {
        let clean_in = sanitize_sample(input);
        let clean_ext = sanitize_sample(external_carrier);
        let fc = self.freq_smoother.next();
        let c_drive = self.carrier_drive_smoother.next();
        let m_drive = self.mod_drive_smoother.next();
        let mix = self.mix_smoother.next();
        let out_gain = self.gain_smoother.next();

        let os = self.config.oversampling.as_usize();
        let os_sr = self.config.sample_rate * os as f64;
        let dt = clamp_f64(fc / os_sr, 0.0, 0.49);

        let wet = if os == 1 {
            let carrier =
                if use_external || self.config.carrier_waveform == CarrierWaveform::External {
                    clean_ext * c_drive
                } else {
                    self.next_carrier_sample(dt) * c_drive
                };
            let raw = self.eval_bridge(clean_in * m_drive, carrier);
            apply_transformer(raw, self.config.transformer_sat)
        } else {
            let mut sub = 0.0;
            let mut k = 0usize;
            while k < os {
                let up_in = if k == 0 { clean_in * os as f64 } else { 0.0 };
                let filt_in = self.left.up_filter.process(up_in);
                let carrier =
                    if use_external || self.config.carrier_waveform == CarrierWaveform::External {
                        let up_ext = if k == 0 { clean_ext * os as f64 } else { 0.0 };
                        self.left.ext_up_filter.process(up_ext) * c_drive
                    } else {
                        self.next_carrier_sample(dt) * c_drive
                    };
                let raw = self.eval_bridge(filt_in * m_drive, carrier);
                let sat = apply_transformer(raw, self.config.transformer_sat);
                sub = self.left.down_filter.process(sat);
                k += 1;
            }
            sub
        };

        let dc_clean = self.left.dc_blocker.process(wet);
        let output = (clean_in * (1.0 - mix) + dc_clean * mix) * out_gain;
        self.record_metrics(abs_f64(clean_in), abs_f64(output), dc_clean);
        output
    }

    fn next_carrier_sample(&mut self, dt: f64) -> f64 {
        let p = self.phase;
        let sample = match self.config.carrier_waveform {
            CarrierWaveform::Sine => sin_f64(TAU * p),
            CarrierWaveform::Triangle => {
                let tri = if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    4.0 * p - 4.0
                };
                tri
            }
            CarrierWaveform::SoftSquare => {
                let sq = if p < 0.5 { 1.0 } else { -1.0 };
                let blep = poly_blep(p, dt) - poly_blep(wrap_unit(p + 0.5), dt);
                tanh_f64((sq + blep) * 1.45) / tanh_f64(1.45)
            }
            CarrierWaveform::External => 0.0,
        };
        self.phase = wrap_unit(p + dt);
        sample
    }

    fn record_metrics(&mut self, in_mag: f64, out_mag: f64, wet_sample: f64) {
        if in_mag > self.input_peak {
            self.input_peak = in_mag;
        }
        if out_mag > self.output_peak {
            self.output_peak = out_mag;
        }
        self.dc_bleed_est += (wet_sample - self.dc_bleed_est) * 0.002;
        self.processed_samples = self.processed_samples.saturating_add(1);
    }
}

pub fn diode_conduction(x: f64, vb: f64, vl: f64, h: f64) -> f64 {
    if x <= vb {
        0.0
    } else if x <= vl {
        let diff = x - vb;
        let span = max_f64(vl - vb, 1e-6);
        h * (diff * diff) / (2.0 * span)
    } else {
        h * (x - vl + 0.5 * (vl - vb))
    }
}

fn diode_bridge_core(
    modulator: f64,
    carrier: f64,
    vb_p: f64,
    vb_n: f64,
    vl_p: f64,
    vl_n: f64,
    h: f64,
) -> f64 {
    let u1 = modulator + carrier;
    let u2 = modulator - carrier;
    let d1_pos = diode_conduction(u1, vb_p, vl_p, h);
    let d1_neg = diode_conduction(-u1, vb_n, vl_n, h);
    let d2_pos = diode_conduction(u2, vb_p, vl_p, h);
    let d2_neg = diode_conduction(-u2, vb_n, vl_n, h);
    (d1_pos + d1_neg) - (d2_pos + d2_neg)
}

fn compute_bridge_norm(vb: f64, vl: f64, h: f64) -> f64 {
    let ref_out = diode_bridge_core(1.0, 1.0, vb, vb, vl, vl, h);
    if abs_f64(ref_out) > 1e-9 {
        1.0 / abs_f64(ref_out)
    } else {
        1.0
    }
}

fn apply_transformer(x: f64, sat: f64) -> f64 {
    if sat <= 1e-9 {
        x
    } else {
        let drive = 1.0 + sat * 2.5;
        let norm = tanh_f64(drive);
        if abs_f64(norm) > 1e-9 {
            tanh_f64(x * drive) / norm
        } else {
            x
        }
    }
}

fn poly_blep(t: f64, dt: f64) -> f64 {
    if dt <= 1e-9 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        clamp_f64(x, -16.0, 16.0)
    } else {
        0.0
    }
}

fn wrap_unit(x: f64) -> f64 {
    let mut y = x - floor_f64(x);
    if y >= 1.0 {
        y -= 1.0;
    }
    if y < 0.0 {
        y += 1.0;
    }
    y
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k = floor_f64(clamped / LN2 + 0.5);
    let r = clamped - k * LN2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0);
    let mut ki = k as i32;
    let mut pow2 = 1.0;
    if ki > 0 {
        while ki > 0 {
            let step = if ki > 30 { 30 } else { ki };
            pow2 *= (1u64 << step) as f64;
            ki -= step;
        }
    } else if ki < 0 {
        let mut neg = -ki;
        while neg > 0 {
            let step = if neg > 30 { 30 } else { neg };
            pow2 /= (1u64 << step) as f64;
            neg -= step;
        }
    }
    poly * pow2
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        1.0
    } else if x < -18.0 {
        -1.0
    } else {
        let e2 = exp_f64(2.0 * x);
        (e2 - 1.0) / (e2 + 1.0)
    }
}

fn sin_f64(x: f64) -> f64 {
    let mut y = x - floor_f64((x + PI) / TAU) * TAU;
    if y > HALF_PI {
        y = PI - y;
    } else if y < -HALF_PI {
        y = -PI - y;
    }
    let y2 = y * y;
    let y3 = y * y2;
    let y5 = y3 * y2;
    let y7 = y5 * y2;
    let y9 = y7 * y2;
    let y11 = y9 * y2;
    let y13 = y11 * y2;
    let y15 = y13 * y2;
    y - y3 * (1.0 / 6.0) + y5 * (1.0 / 120.0) - y7 * (1.0 / 5040.0) + y9 * (1.0 / 362880.0)
        - y11 * (1.0 / 39916800.0)
        + y13 * (1.0 / 6227020800.0)
        - y15 * (1.0 / 1307674368000.0)
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI)
}

#[cfg(test)]
mod tests;
