use serde::{Deserialize, Serialize};

use crate::smoother::{ParamSmoother, flush_denormal};

use super::bs1770_meter::Bs1770Meter;
use super::codec_predictor::Butterworth4Lowpass;
use super::platforms::{
    DeliveryPlatform, compute_platform_normalization_gain_db, platform_target_spec,
};
use super::true_peak_4x::dbtp_to_linear;

const GAIN_SMOOTH_TAU_MS: f64 = 15.0;
const PREVIEW_MIX_SMOOTH_TAU_MS: f64 = 15.0;
const DEFAULT_PREVIEW_CUTOFF_HZ: f64 = 18_500.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LiveComplianceMeterSnapshot {
    pub active_platform: Option<DeliveryPlatform>,
    pub codec_preview_enabled: bool,
    pub applied_gain_db: f64,
    pub momentary_lufs: f64,
    pub short_term_lufs: f64,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub ceiling_exceeded: bool,
}

pub struct PlatformNormSimulator {
    sample_rate_hz: u32,
    active_platform: Option<DeliveryPlatform>,
    codec_preview: bool,
    target_gain_db: f64,
    gain_smoother: ParamSmoother,
    preview_mix_smoother: ParamSmoother,
    preview_lpf_l: Butterworth4Lowpass,
    preview_lpf_r: Butterworth4Lowpass,
    meter: Bs1770Meter,
}

impl PlatformNormSimulator {
    pub fn new(sample_rate_hz: u32) -> Self {
        let safe_sr = sample_rate_hz.max(8_000);
        let sr_f = f64::from(safe_sr);
        Self {
            sample_rate_hz: safe_sr,
            active_platform: None,
            codec_preview: false,
            target_gain_db: 0.0,
            gain_smoother: ParamSmoother::new(1.0, GAIN_SMOOTH_TAU_MS, sr_f),
            preview_mix_smoother: ParamSmoother::new(0.0, PREVIEW_MIX_SMOOTH_TAU_MS, sr_f),
            preview_lpf_l: Butterworth4Lowpass::new(DEFAULT_PREVIEW_CUTOFF_HZ, sr_f),
            preview_lpf_r: Butterworth4Lowpass::new(DEFAULT_PREVIEW_CUTOFF_HZ, sr_f),
            meter: Bs1770Meter::new(safe_sr),
        }
    }

    pub fn reset(&mut self) {
        self.gain_smoother
            .reset(dbtp_to_linear(self.target_gain_db));
        self.preview_mix_smoother
            .reset(if self.codec_preview { 1.0 } else { 0.0 });
        self.preview_lpf_l.reset();
        self.preview_lpf_r.reset();
        self.meter.reset();
    }

    pub fn set_platform(
        &mut self,
        platform: Option<DeliveryPlatform>,
        measured_lufs: f64,
        codec_preview: bool,
    ) {
        self.active_platform = platform;
        let (gain_db, cutoff_hz, preview_active) = match platform {
            Some(p) => {
                let spec = platform_target_spec(p);
                let g = compute_platform_normalization_gain_db(p, measured_lufs, None);
                match spec.default_codec.cutoff_hz() {
                    Some(fc) => (g, fc, codec_preview),
                    None => (g, DEFAULT_PREVIEW_CUTOFF_HZ, false),
                }
            }
            None => (0.0, DEFAULT_PREVIEW_CUTOFF_HZ, false),
        };
        self.target_gain_db = gain_db;
        self.codec_preview = preview_active;
        self.gain_smoother.set_target(dbtp_to_linear(gain_db));
        self.preview_mix_smoother
            .set_target(if preview_active { 1.0 } else { 0.0 });
        let sr_f = f64::from(self.sample_rate_hz);
        self.preview_lpf_l = Butterworth4Lowpass::new(cutoff_hz, sr_f);
        self.preview_lpf_r = Butterworth4Lowpass::new(cutoff_hz, sr_f);
    }

    #[inline]
    fn process_sample_pair(&mut self, left: f64, right: f64) -> (f64, f64) {
        let gain = self.gain_smoother.next();
        let mix = self.preview_mix_smoother.next();
        let dry_l = if left.is_finite() {
            flush_denormal(left * gain)
        } else {
            0.0
        };
        let dry_r = if right.is_finite() {
            flush_denormal(right * gain)
        } else {
            0.0
        };
        let wet_l = self.preview_lpf_l.process(dry_l);
        let wet_r = self.preview_lpf_r.process(dry_r);
        let out_l = flush_denormal(dry_l + (wet_l - dry_l) * mix);
        let out_r = flush_denormal(dry_r + (wet_r - dry_r) * mix);
        self.meter.process_frame(out_l, out_r);
        (out_l, out_r)
    }

    pub fn process_block(&mut self, left: &mut [f64], right: &mut [f64]) {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            let (ol, or) = self.process_sample_pair(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
    }

    pub fn process_offline(&mut self, left: &mut [f64], right: &mut [f64]) {
        self.process_block(left, right);
    }

    pub fn live_snapshot(&self) -> LiveComplianceMeterSnapshot {
        let tp = self.meter.true_peak_dbtp();
        let ceiling = match self.active_platform {
            Some(p) => platform_target_spec(p).true_peak_ceiling_dbtp,
            None => -0.3,
        };
        LiveComplianceMeterSnapshot {
            active_platform: self.active_platform,
            codec_preview_enabled: self.codec_preview,
            applied_gain_db: self.target_gain_db,
            momentary_lufs: self.meter.momentary_lufs(),
            short_term_lufs: self.meter.short_term_lufs(),
            integrated_lufs: self.meter.integrated_lufs(),
            true_peak_dbtp: tp,
            ceiling_exceeded: tp > ceiling,
        }
    }
}
