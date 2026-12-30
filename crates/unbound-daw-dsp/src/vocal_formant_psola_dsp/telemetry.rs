use crate::smoother::DENORMAL_FLUSH_THRESHOLD;

pub const VOCAL_PSOLA_VOICE_COUNT: usize = 4;
pub const FORMANT_ENVELOPE_BINS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonyVoiceDspParams {
    pub enabled: bool,
    pub pitch_shift_cents: f32,
    pub formant_shift_cents: f32,
    pub gain_linear: f32,
    pub pan: f32,
    pub micro_delay_ms: f32,
}

impl Default for HarmonyVoiceDspParams {
    fn default() -> Self {
        Self {
            enabled: false,
            pitch_shift_cents: 0.0,
            formant_shift_cents: 0.0,
            gain_linear: 0.5,
            pan: 0.0,
            micro_delay_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalFormantPsolaParams {
    pub lead_pitch_shift_cents: f32,
    pub lead_formant_shift_cents: f32,
    pub formant_preserve_amount: f32,
    pub unvoiced_passthrough_amount: f32,
    pub sibilance_zcr_threshold: f32,
    pub sibilance_hfr_threshold: f32,
    pub lead_gain_linear: f32,
    pub dry_wet: f32,
    pub voices: [HarmonyVoiceDspParams; VOCAL_PSOLA_VOICE_COUNT],
}

impl Default for VocalFormantPsolaParams {
    fn default() -> Self {
        Self {
            lead_pitch_shift_cents: 0.0,
            lead_formant_shift_cents: 0.0,
            formant_preserve_amount: 1.0,
            unvoiced_passthrough_amount: 0.85,
            sibilance_zcr_threshold: 0.16,
            sibilance_hfr_threshold: 0.32,
            lead_gain_linear: 1.0,
            dry_wet: 1.0,
            voices: [HarmonyVoiceDspParams::default(); VOCAL_PSOLA_VOICE_COUNT],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalFormantTelemetry {
    pub detected_f0_hz: f32,
    pub target_f0_hz: f32,
    pub unvoiced_passthrough_mask: f32,
    pub lead_rms: f32,
    pub voice_rms: [f32; VOCAL_PSOLA_VOICE_COUNT],
    pub formant_envelope: [f32; FORMANT_ENVELOPE_BINS],
}

impl Default for VocalFormantTelemetry {
    fn default() -> Self {
        Self {
            detected_f0_hz: 0.0,
            target_f0_hz: 0.0,
            unvoiced_passthrough_mask: 0.0,
            lead_rms: 0.0,
            voice_rms: [0.0; VOCAL_PSOLA_VOICE_COUNT],
            formant_envelope: [0.0; FORMANT_ENVELOPE_BINS],
        }
    }
}

#[inline]
pub(crate) fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let abs_f64 = (value as f64).abs();
    if abs_f64 < DENORMAL_FLUSH_THRESHOLD || value.abs() < DENORMAL_FLUSH_THRESHOLD as f32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub(crate) fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub(crate) fn sanitize_param(value: f32, min_v: f32, max_v: f32, fallback: f32) -> f64 {
    let base = if value.is_finite() { value } else { fallback };
    base.clamp(min_v, max_v) as f64
}

#[inline]
pub(crate) fn soft_limit_f64(x: f64) -> f64 {
    let clean = sanitize_f64(x);
    let threshold = 0.95;
    let abs_x = clean.abs();
    if abs_x <= threshold {
        clean
    } else {
        let excess = abs_x - threshold;
        let compressed = threshold + 0.5 * (excess / 0.5).tanh();
        compressed.copysign(clean)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct TelemetryTracker {
    rms_alpha: f64,
    lead_sq_ema: f64,
    voice_sq_ema: [f64; VOCAL_PSOLA_VOICE_COUNT],
    detected_f0_hz: f32,
    target_f0_hz: f32,
    unvoiced_passthrough_mask: f32,
    formant_envelope: [f32; FORMANT_ENVELOPE_BINS],
}

impl TelemetryTracker {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let tau_samples = (0.020 * sample_rate_hz.max(8000.0)).max(1.0);
        let rms_alpha = (1.0 - (-1.0 / tau_samples).exp()).clamp(1e-5, 1.0);
        Self {
            rms_alpha,
            lead_sq_ema: 0.0,
            voice_sq_ema: [0.0; VOCAL_PSOLA_VOICE_COUNT],
            detected_f0_hz: 0.0,
            target_f0_hz: 0.0,
            unvoiced_passthrough_mask: 0.0,
            formant_envelope: [0.0; FORMANT_ENVELOPE_BINS],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.lead_sq_ema = 0.0;
        self.voice_sq_ema = [0.0; VOCAL_PSOLA_VOICE_COUNT];
        self.detected_f0_hz = 0.0;
        self.target_f0_hz = 0.0;
        self.unvoiced_passthrough_mask = 0.0;
        self.formant_envelope = [0.0; FORMANT_ENVELOPE_BINS];
    }

    #[inline]
    pub(crate) fn update_sample(
        &mut self,
        lead_sample: f64,
        voice_samples: &[f64; VOCAL_PSOLA_VOICE_COUNT],
        detected_f0_hz: f64,
        lead_pitch_ratio: f64,
        unvoiced_mask: f64,
    ) {
        let lead_sq = sanitize_f64(lead_sample * lead_sample);
        self.lead_sq_ema =
            sanitize_f64(self.lead_sq_ema + (lead_sq - self.lead_sq_ema) * self.rms_alpha);
        for i in 0..VOCAL_PSOLA_VOICE_COUNT {
            let v_sq = sanitize_f64(voice_samples[i] * voice_samples[i]);
            self.voice_sq_ema[i] =
                sanitize_f64(self.voice_sq_ema[i] + (v_sq - self.voice_sq_ema[i]) * self.rms_alpha);
        }
        let f0 = if detected_f0_hz.is_finite() && detected_f0_hz >= 0.0 {
            detected_f0_hz
        } else {
            0.0
        };
        self.detected_f0_hz = sanitize_f32(f0 as f32);
        self.target_f0_hz = sanitize_f32((f0 * lead_pitch_ratio.clamp(0.25, 4.0)) as f32);
        self.unvoiced_passthrough_mask = sanitize_f32(unvoiced_mask.clamp(0.0, 1.0) as f32);
    }

    pub(crate) fn update_formant_envelope(&mut self, bins: &[f32; FORMANT_ENVELOPE_BINS]) {
        for (dst, &src) in self.formant_envelope.iter_mut().zip(bins.iter()) {
            *dst = sanitize_f32(src.max(0.0));
        }
    }

    pub(crate) fn snapshot(&self) -> VocalFormantTelemetry {
        let mut voice_rms = [0.0_f32; VOCAL_PSOLA_VOICE_COUNT];
        for i in 0..VOCAL_PSOLA_VOICE_COUNT {
            voice_rms[i] = sanitize_f32(self.voice_sq_ema[i].max(0.0).sqrt() as f32);
        }
        VocalFormantTelemetry {
            detected_f0_hz: self.detected_f0_hz,
            target_f0_hz: self.target_f0_hz,
            unvoiced_passthrough_mask: self.unvoiced_passthrough_mask,
            lead_rms: sanitize_f32(self.lead_sq_ema.max(0.0).sqrt() as f32),
            voice_rms,
            formant_envelope: self.formant_envelope,
        }
    }
}
