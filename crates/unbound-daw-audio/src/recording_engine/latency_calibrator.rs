use std::f64::consts::{PI, TAU};

use super::RecordingEngineError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatencyCalibrationResult {
    pub round_trip_frames: u32,
    pub fractional_frames: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopbackLatencyCalibrator {
    sample_rate_hz: u32,
    probe_len: usize,
}

impl LoopbackLatencyCalibrator {
    pub fn new(sample_rate_hz: u32, probe_len: usize) -> Result<Self, RecordingEngineError> {
        if !(8_000..=192_000).contains(&sample_rate_hz) {
            return Err(RecordingEngineError::InvalidSampleRate { sample_rate_hz });
        }
        if probe_len < 64 {
            return Err(RecordingEngineError::InvalidProbeLength { length: probe_len });
        }
        Ok(Self {
            sample_rate_hz,
            probe_len,
        })
    }

    #[must_use]
    pub fn generate_probe_signal(&self) -> Vec<f32> {
        let sr = f64::from(self.sample_rate_hz);
        let duration = (self.probe_len as f64) / sr;
        let f0 = 300.0_f64;
        let f1 = (sr * 0.35).min(12_000.0);
        let k = (f1 - f0) / duration.max(1e-6);

        let mut out = Vec::with_capacity(self.probe_len);
        for i in 0..self.probe_len {
            let t = (i as f64) / sr;
            let phase = TAU * (f0 * t + 0.5 * k * t * t);
            let window = 0.5 * (1.0 - (TAU * (i as f64) / (self.probe_len as f64)).cos());
            let gauss =
                (-0.5 * (((i as f64) / (self.probe_len as f64) - 0.5) / 0.28).powi(2)).exp();
            let sample = 0.85 * window * gauss * phase.sin();
            out.push(sample as f32);
        }
        out
    }

    pub fn measure_round_trip_latency(
        &self,
        probe: &[f32],
        recorded: &[f32],
        max_lag_frames: usize,
    ) -> Result<LatencyCalibrationResult, RecordingEngineError> {
        if probe.len() < 64 {
            return Err(RecordingEngineError::InvalidProbeLength {
                length: probe.len(),
            });
        }
        if recorded.len() < probe.len() {
            return Err(RecordingEngineError::RecordingTooShort {
                recorded_len: recorded.len(),
                probe_len: probe.len(),
            });
        }

        let probe_energy: f64 = probe
            .iter()
            .map(|&s| {
                let v = f64::from(s);
                v * v
            })
            .sum();
        if probe_energy <= 1e-12 {
            return Err(RecordingEngineError::ZeroEnergyProbe);
        }

        let limit_lag = max_lag_frames.min(recorded.len() - probe.len());
        let mut prefix_sq = vec![0.0_f64; recorded.len() + 1];
        for (idx, &s) in recorded.iter().enumerate() {
            let v = if s.is_finite() { f64::from(s) } else { 0.0 };
            prefix_sq[idx + 1] = prefix_sq[idx] + v * v;
        }

        let mut scores = Vec::with_capacity(limit_lag + 1);
        let mut best_lag = 0_usize;
        let mut best_ncc = -1.0_f64;

        for lag in 0..=limit_lag {
            let seg_energy = (prefix_sq[lag + probe.len()] - prefix_sq[lag]).max(1e-18);
            let mut dot = 0.0_f64;
            for j in 0..probe.len() {
                dot += f64::from(probe[j]) * f64::from(recorded[lag + j]);
            }
            let ncc = dot / (probe_energy * seg_energy).sqrt();
            scores.push(ncc);
            if ncc > best_ncc {
                best_ncc = ncc;
                best_lag = lag;
            }
        }

        let fractional_lag = if best_lag > 0 && best_lag < limit_lag {
            let y0 = scores[best_lag - 1];
            let y1 = scores[best_lag];
            let y2 = scores[best_lag + 1];
            let denom = 2.0 * (2.0 * y1 - y0 - y2);
            if denom.abs() > 1e-12 {
                let shift = ((y2 - y0) / denom).clamp(-0.5, 0.5);
                (best_lag as f64) + shift
            } else {
                best_lag as f64
            }
        } else {
            best_lag as f64
        };

        let rounded = fractional_lag.round().max(0.0) as u32;
        let _ = PI;
        Ok(LatencyCalibrationResult {
            round_trip_frames: rounded,
            fractional_frames: fractional_lag.max(0.0),
            confidence: best_ncc.clamp(0.0, 1.0),
        })
    }
}

#[must_use]
pub fn apply_latency_compensation(
    recorded_l: &[f32],
    recorded_r: &[f32],
    offset_frames: i64,
) -> (Vec<f32>, Vec<f32>, usize, usize) {
    let len = recorded_l.len().min(recorded_r.len());
    if offset_frames >= 0 {
        let trim = (offset_frames as usize).min(len);
        (
            recorded_l[trim..len].to_vec(),
            recorded_r[trim..len].to_vec(),
            trim,
            0,
        )
    } else {
        let prepend = offset_frames.unsigned_abs() as usize;
        let mut out_l = vec![0.0_f32; prepend + len];
        let mut out_r = vec![0.0_f32; prepend + len];
        out_l[prepend..].copy_from_slice(&recorded_l[..len]);
        out_r[prepend..].copy_from_slice(&recorded_r[..len]);
        (out_l, out_r, 0, prepend)
    }
}
