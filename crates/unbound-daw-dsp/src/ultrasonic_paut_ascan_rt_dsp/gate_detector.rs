use super::config::MeasurementGateRt;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GatePeakReading {
    pub triggered: bool,
    pub peak_amplitude_linear: f32,
    pub peak_sample_index: usize,
    pub tof_microseconds: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PautAscanTelemetry {
    pub gate_a: GatePeakReading,
    pub gate_b: GatePeakReading,
    pub coupling_lost: bool,
    pub max_ascan_amplitude: f32,
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[inline]
pub(crate) fn update_gate_peak(
    gate: &MeasurementGateRt,
    reading: &mut GatePeakReading,
    sample_index: usize,
    amplitude: f32,
    sample_rate_mhz: f32,
) {
    if !gate.enabled {
        return;
    }
    if sample_index < gate.start_sample || sample_index >= gate.end_sample {
        return;
    }
    if amplitude > reading.peak_amplitude_linear {
        reading.peak_amplitude_linear = amplitude;
        reading.peak_sample_index = sample_index;
        reading.tof_microseconds = (sample_index as f32) / sample_rate_mhz;
    }
    if reading.peak_amplitude_linear >= gate.threshold_linear {
        reading.triggered = true;
    }
}
