use core::fmt;

pub const DSP_PRPD_PHASE_BINS: usize = 72;
pub const DSP_PRPD_CHARGE_BINS: usize = 32;
pub const DSP_MAX_SENSORS: usize = 4;
pub const DSP_TDOA_HISTORY_LEN: usize = 256;
pub const DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspGridFreq {
    Hz50,
    Hz60,
}

impl DspGridFreq {
    pub const fn hz(self) -> f32 {
        match self {
            Self::Hz50 => 50.0,
            Self::Hz60 => 60.0,
        }
    }

    pub const fn hz_f64(self) -> f64 {
        match self {
            Self::Hz50 => 50.0,
            Self::Hz60 => 60.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdUltrasonicParams {
    pub grid_freq: DspGridFreq,
    pub highpass_hz: f32,
    pub lowpass_hz: f32,
    pub noise_gate_mv: f32,
    pub min_pulse_separation_us: f32,
    pub calibration_pc_per_mv: f32,
    pub phase_offset_deg: f32,
    pub max_charge_pc: f32,
    pub decay_factor: f32,
}

impl Default for PdUltrasonicParams {
    fn default() -> Self {
        Self {
            grid_freq: DspGridFreq::Hz50,
            highpass_hz: 20_000.0,
            lowpass_hz: 60_000.0,
            noise_gate_mv: 5.0,
            min_pulse_separation_us: 200.0,
            calibration_pc_per_mv: 1.0,
            phase_offset_deg: 0.0,
            max_charge_pc: 1_000.0,
            decay_factor: 0.9999,
        }
    }
}

impl PdUltrasonicParams {
    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), PdDspError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz < 1_000.0 {
            return Err(PdDspError::InvalidSampleRate);
        }
        let values = [
            self.highpass_hz,
            self.lowpass_hz,
            self.noise_gate_mv,
            self.min_pulse_separation_us,
            self.calibration_pc_per_mv,
            self.phase_offset_deg,
            self.max_charge_pc,
            self.decay_factor,
        ];
        if values.iter().any(|v| !v.is_finite()) {
            return Err(PdDspError::NonFiniteParameter);
        }
        let nyquist = sample_rate_hz * 0.45;
        if self.highpass_hz < 20.0
            || self.lowpass_hz > nyquist
            || self.lowpass_hz <= self.highpass_hz
        {
            return Err(PdDspError::InvalidPassbandRange);
        }
        if self.calibration_pc_per_mv <= 0.0 || self.max_charge_pc <= 0.0 {
            return Err(PdDspError::InvalidCalibrationValue);
        }
        if !(0.0..=1.0).contains(&self.decay_factor) {
            return Err(PdDspError::InvalidDecayFactor);
        }
        Ok(())
    }

    pub fn sanitized(&self, sample_rate_hz: f32) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 1_000.0 {
            sample_rate_hz
        } else {
            192_000.0
        };
        let max_freq = (sr * 0.45).max(100.0);
        let hp_raw = sanitize_finite(self.highpass_hz, 20_000.0);
        let hp = hp_raw.clamp(20.0, (max_freq - 20.0).max(20.0));
        let lp_raw = sanitize_finite(self.lowpass_hz, 60_000.0);
        let lp = lp_raw.clamp((hp + 10.0).min(max_freq), max_freq);
        let gate = sanitize_finite(self.noise_gate_mv, 5.0).max(0.0);
        let sep = sanitize_finite(self.min_pulse_separation_us, 200.0).clamp(10.0, 20_000.0);
        let cal = sanitize_finite(self.calibration_pc_per_mv, 1.0).clamp(0.001, 100_000.0);
        let offset = wrap_phase_deg(sanitize_finite(self.phase_offset_deg, 0.0));
        let max_q = sanitize_finite(self.max_charge_pc, 1_000.0).clamp(1.0, 1_000_000.0);
        let decay = sanitize_finite(self.decay_factor, 0.9999).clamp(0.0, 1.0);
        Self {
            grid_freq: self.grid_freq,
            highpass_hz: hp,
            lowpass_hz: lp,
            noise_gate_mv: gate,
            min_pulse_separation_us: sep,
            calibration_pc_per_mv: cal,
            phase_offset_deg: offset,
            max_charge_pc: max_q,
            decay_factor: decay,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdPulseEvent {
    pub phase_deg: f32,
    pub apparent_charge_pc: f32,
    pub peak_mv: f32,
    pub energy_ratio: f32,
    pub sensor_index: u8,
}

impl Default for PdPulseEvent {
    fn default() -> Self {
        Self {
            phase_deg: 0.0,
            apparent_charge_pc: 0.0,
            peak_mv: 0.0,
            energy_ratio: 0.0,
            sensor_index: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdTelemetrySnapshot {
    pub instantaneous_phase_deg: f32,
    pub noise_floor_mv: f32,
    pub peak_apparent_charge_pc: f32,
    pub pulse_rate_pps: f32,
    pub positive_half_peak_pc: f32,
    pub negative_half_peak_pc: f32,
    pub active_sensor_peaks_mv: [f32; DSP_MAX_SENSORS],
    pub sensor_tdoa_us: [f32; DSP_MAX_SENSORS],
    pub prpd_grid: [u32; DSP_PRPD_PHASE_BINS * DSP_PRPD_CHARGE_BINS],
    pub last_pulse: PdPulseEvent,
}

impl Default for PdTelemetrySnapshot {
    fn default() -> Self {
        Self {
            instantaneous_phase_deg: 0.0,
            noise_floor_mv: 0.0,
            peak_apparent_charge_pc: 0.0,
            pulse_rate_pps: 0.0,
            positive_half_peak_pc: 0.0,
            negative_half_peak_pc: 0.0,
            active_sensor_peaks_mv: [0.0; DSP_MAX_SENSORS],
            sensor_tdoa_us: [0.0; DSP_MAX_SENSORS],
            prpd_grid: [0; DSP_PRPD_PHASE_BINS * DSP_PRPD_CHARGE_BINS],
            last_pulse: PdPulseEvent::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdDspError {
    InvalidSampleRate,
    NonFiniteParameter,
    InvalidPassbandRange,
    InvalidCalibrationValue,
    InvalidDecayFactor,
}

impl fmt::Display for PdDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效或低于 1000 Hz",
            Self::NonFiniteParameter => "参数包含非有限数值",
            Self::InvalidPassbandRange => "带通滤波截止频率范围无效",
            Self::InvalidCalibrationValue => "局放校准系数或最大视在电荷量必须为正数",
            Self::InvalidDecayFactor => "衰减系数必须位于 0 到 1 之间",
        };
        f.write_str(msg)
    }
}

impl std::error::Error for PdDspError {}

#[inline]
pub fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn sanitize_finite(x: f32, fallback: f32) -> f32 {
    if x.is_finite() { x } else { fallback }
}

#[inline]
pub fn wrap_phase_deg(deg: f32) -> f32 {
    if !deg.is_finite() {
        return 0.0;
    }
    let m = deg.rem_euclid(360.0);
    if m >= 360.0 { 0.0 } else { m }
}

#[inline]
pub fn wrap_phase_deg_f64(deg: f64) -> f64 {
    if !deg.is_finite() {
        return 0.0;
    }
    let m = deg.rem_euclid(360.0);
    if m >= 360.0 { 0.0 } else { m }
}
