use std::f64::consts::TAU;

use crate::smoother::{ParamSmoother, flush_denormal};

use super::DspScannerMode;

const SCANNER_STAGES: usize = 9;
const SCANNER_RATE_HZ: f64 = 6.8;

#[derive(Debug, Clone)]
pub struct ScannerVibratoUnit {
    phase: f64,
    phase_inc: f64,
    ap_coeff: f64,
    ap_x1: [f64; SCANNER_STAGES],
    ap_y1: [f64; SCANNER_STAGES],
    wet_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    dry_mix_smoother: ParamSmoother,
}

impl ScannerVibratoUnit {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(8_000.0);
        let cutoff_hz = 1350.0_f64.min(sr * 0.4);
        let tan_w = (std::f64::consts::PI * cutoff_hz / sr).tan();
        let ap_coeff = ((tan_w - 1.0) / (tan_w + 1.0)).clamp(-0.98, 0.98);
        Self {
            phase: 0.0,
            phase_inc: TAU * SCANNER_RATE_HZ / sr,
            ap_coeff,
            ap_x1: [0.0; SCANNER_STAGES],
            ap_y1: [0.0; SCANNER_STAGES],
            wet_smoother: ParamSmoother::new(0.0, 8.0, sr),
            depth_smoother: ParamSmoother::new(0.0, 8.0, sr),
            dry_mix_smoother: ParamSmoother::new(1.0, 8.0, sr),
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.ap_x1 = [0.0; SCANNER_STAGES];
        self.ap_y1 = [0.0; SCANNER_STAGES];
        self.wet_smoother.reset(self.wet_smoother.target());
        self.depth_smoother.reset(self.depth_smoother.target());
        self.dry_mix_smoother.reset(self.dry_mix_smoother.target());
    }

    pub fn set_mode(&mut self, mode: DspScannerMode, enabled: bool) {
        if !enabled || mode == DspScannerMode::Off {
            self.wet_smoother.set_target(0.0);
            self.depth_smoother.set_target(0.0);
            self.dry_mix_smoother.set_target(1.0);
            return;
        }
        let (depth, is_chorus) = match mode {
            DspScannerMode::Off => (0.0, false),
            DspScannerMode::Vibrato1 => (3.0, false),
            DspScannerMode::Vibrato2 => (6.0, false),
            DspScannerMode::Vibrato3 => (9.0, false),
            DspScannerMode::Chorus1 => (3.0, true),
            DspScannerMode::Chorus2 => (6.0, true),
            DspScannerMode::Chorus3 => (9.0, true),
        };
        self.depth_smoother.set_target(depth);
        if is_chorus {
            self.wet_smoother.set_target(0.55);
            self.dry_mix_smoother.set_target(0.55);
        } else {
            self.wet_smoother.set_target(1.0);
            self.dry_mix_smoother.set_target(0.0);
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let mut taps = [0.0_f64; SCANNER_STAGES + 1];
        taps[0] = input;
        let a = self.ap_coeff;
        let mut stage_in = input;
        let mut i = 0;
        while i < SCANNER_STAGES {
            let y = flush_denormal(a * stage_in + self.ap_x1[i] - a * self.ap_y1[i]);
            self.ap_x1[i] = stage_in;
            self.ap_y1[i] = y;
            taps[i + 1] = y;
            stage_in = y;
            i += 1;
        }

        let scan_pos = 0.5 * (1.0 - self.phase.cos());
        let next_phase = self.phase + self.phase_inc;
        self.phase = if next_phase >= TAU {
            next_phase - TAU
        } else {
            next_phase
        };

        let depth = self.depth_smoother.next();
        let wet_gain = self.wet_smoother.next();
        let dry_gain = self.dry_mix_smoother.next();

        let tap_pos = (scan_pos * depth).clamp(0.0, SCANNER_STAGES as f64);
        let idx0 = (tap_pos.floor() as usize).min(SCANNER_STAGES);
        let idx1 = (idx0 + 1).min(SCANNER_STAGES);
        let frac = tap_pos - (idx0 as f64);
        let scanned = taps[idx0] + (taps[idx1] - taps[idx0]) * frac;

        flush_denormal(input * dry_gain + scanned * wet_gain)
    }
}
