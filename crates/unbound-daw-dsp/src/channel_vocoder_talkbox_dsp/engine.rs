use super::{
    DspVocoderMode, DspVocoderParams, VOCODER_DSP_MAX_BANDS, VocoderMeterSnapshot,
    carrier_synth::VocoderCarrierSynth, lpc_talkbox::LpcTalkboxCore, sanitize_f32_to_f64,
    sanitize_f64, sanitize_f64_to_f32, sibilance_guard::UnvoicedSibilanceGuard, soft_limit,
    svf_bank::VocoderSvfBank,
};

#[derive(Debug, Clone, Copy)]
pub struct ChannelVocoderTalkboxDsp {
    sample_rate: f64,
    params: DspVocoderParams,
    svf_bank: VocoderSvfBank,
    lpc_talkbox: LpcTalkboxCore,
    carrier_synth: VocoderCarrierSynth,
    sibilance_guard: UnvoicedSibilanceGuard,
    peak_release: f64,
    output_peak_l: f64,
    output_peak_r: f64,
}

impl ChannelVocoderTalkboxDsp {
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            f64::from(sample_rate).clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let params = DspVocoderParams::default();
        let mut dsp = Self {
            sample_rate: sr,
            params,
            svf_bank: VocoderSvfBank::new(sr),
            lpc_talkbox: LpcTalkboxCore::new(sr),
            carrier_synth: VocoderCarrierSynth::new(sr),
            sibilance_guard: UnvoicedSibilanceGuard::new(sr),
            peak_release: (-1.0 / (0.120 * sr)).exp(),
            output_peak_l: 0.0,
            output_peak_r: 0.0,
        };
        dsp.update_params(&params);
        dsp
    }

    pub fn reset(&mut self) {
        self.svf_bank.reset();
        self.lpc_talkbox.reset();
        self.carrier_synth.reset();
        self.sibilance_guard.reset();
        self.output_peak_l = 0.0;
        self.output_peak_r = 0.0;
    }

    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        self.carrier_synth.note_on(midi_note, velocity);
    }

    pub fn note_off(&mut self, midi_note: u8) {
        self.carrier_synth.note_off(midi_note);
    }

    pub fn update_params(&mut self, params: &DspVocoderParams) {
        let mut clean = *params;
        let nyquist_guard = (self.sample_rate * 0.45) as f32;
        clean.active_bands = clean.active_bands.clamp(4, VOCODER_DSP_MAX_BANDS);
        clean.scale_mode = clean.scale_mode.min(2);
        clean.min_hz = sanitize_clamped_f32(clean.min_hz, 20.0, nyquist_guard * 0.5, 80.0);
        clean.max_hz = sanitize_clamped_f32(
            clean.max_hz,
            (clean.min_hz * 1.5).min(nyquist_guard),
            nyquist_guard,
            12_000.0,
        );
        clean.env_attack_ms = sanitize_clamped_f32(clean.env_attack_ms, 0.5, 500.0, 8.0);
        clean.env_release_ms = sanitize_clamped_f32(clean.env_release_ms, 2.0, 2_000.0, 60.0);
        clean.formant_shift_semitones =
            sanitize_clamped_f32(clean.formant_shift_semitones, -24.0, 24.0, 0.0);
        clean.bandwidth_scale = sanitize_clamped_f32(clean.bandwidth_scale, 0.25, 4.0, 1.0);
        clean.lpc_order = clean.lpc_order.clamp(8, 16);
        clean.sibilance_sensitivity =
            sanitize_clamped_f32(clean.sibilance_sensitivity, 0.0, 1.0, 0.5);
        clean.sibilance_level_linear =
            sanitize_clamped_f32(clean.sibilance_level_linear, 0.0, 2.0, 0.35);
        clean.carrier_octave_shift = clean.carrier_octave_shift.clamp(-3, 3);
        clean.carrier_detune_cents =
            sanitize_clamped_f32(clean.carrier_detune_cents, 0.0, 100.0, 12.0);
        clean.carrier_pulse_width =
            sanitize_clamped_f32(clean.carrier_pulse_width, 0.05, 0.95, 0.5);
        clean.carrier_stereo_spread =
            sanitize_clamped_f32(clean.carrier_stereo_spread, 0.0, 1.0, 0.5);
        clean.carrier_level_linear =
            sanitize_clamped_f32(clean.carrier_level_linear, 0.0, 4.0, 0.8);
        for idx in 0..VOCODER_DSP_MAX_BANDS {
            clean.band_gain_linear[idx] =
                sanitize_clamped_f32(clean.band_gain_linear[idx], 0.0, 4.0, 1.0);
            clean.band_pan[idx] = sanitize_clamped_f32(clean.band_pan[idx], -1.0, 1.0, 0.0);
        }
        clean.dry_wet_mix = sanitize_clamped_f32(clean.dry_wet_mix, 0.0, 1.0, 1.0);
        clean.output_trim_linear = sanitize_clamped_f32(clean.output_trim_linear, 0.0, 4.0, 1.0);

        self.params = clean;
        self.svf_bank.update_params(&self.params);
        self.lpc_talkbox.set_order(self.params.lpc_order);
        self.carrier_synth.update_params(&self.params);
        self.sibilance_guard.update_params(&self.params);
    }

    pub fn process_block(
        &mut self,
        mod_l: &[f32],
        mod_r: &[f32],
        ext_carrier_l: &[f32],
        ext_carrier_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = mod_l
            .len()
            .min(mod_r.len())
            .min(ext_carrier_l.len())
            .min(ext_carrier_r.len())
            .min(out_l.len())
            .min(out_r.len());

        let mix = f64::from(self.params.dry_wet_mix);
        let dry_gain = 1.0 - mix;
        let trim = f64::from(self.params.output_trim_linear);
        let mode = self.params.mode;

        for idx in 0..frames {
            let ml = sanitize_f32_to_f64(mod_l[idx]);
            let mr = sanitize_f32_to_f64(mod_r[idx]);
            let el = sanitize_f32_to_f64(ext_carrier_l[idx]);
            let er = sanitize_f32_to_f64(ext_carrier_r[idx]);

            let (car_l, car_r) = self.carrier_synth.next_sample(el, er);
            let mod_mono = sanitize_f64(0.5 * (ml + mr));

            let (core_l, core_r) = if mode == DspVocoderMode::LpcTalkbox {
                self.lpc_talkbox.process_sample(mod_mono, car_l, car_r)
            } else {
                self.svf_bank.process_sample(mod_mono, car_l, car_r)
            };

            let (sib_l, sib_r) = self.sibilance_guard.process_sample(mod_mono);
            let wet_l = core_l + sib_l;
            let wet_r = core_r + sib_r;

            let mixed_l = soft_limit((ml * dry_gain + wet_l * mix) * trim);
            let mixed_r = soft_limit((mr * dry_gain + wet_r * mix) * trim);

            let out_sample_l = sanitize_f64_to_f32(mixed_l);
            let out_sample_r = sanitize_f64_to_f32(mixed_r);
            out_l[idx] = out_sample_l;
            out_r[idx] = out_sample_r;

            let abs_l = mixed_l.abs();
            let abs_r = mixed_r.abs();
            self.output_peak_l = sanitize_f64(abs_l.max(self.output_peak_l * self.peak_release));
            self.output_peak_r = sanitize_f64(abs_r.max(self.output_peak_r * self.peak_release));
        }
    }

    pub fn meter_snapshot(&self) -> VocoderMeterSnapshot {
        let mut snap = VocoderMeterSnapshot::default();
        self.svf_bank.write_meter_db(
            &mut snap.modulator_band_db,
            &mut snap.carrier_band_db,
            &mut snap.output_band_db,
        );
        snap.lpc_envelope_db = self.lpc_talkbox.envelope_db();
        snap.formant_peaks_hz = self.lpc_talkbox.formant_peaks_hz();
        snap.sibilance_activity = self.sibilance_guard.activity();
        snap.active_carrier_voices = self.carrier_synth.active_voices();
        snap.output_peak_l = sanitize_f64_to_f32(self.output_peak_l);
        snap.output_peak_r = sanitize_f64_to_f32(self.output_peak_r);
        snap
    }
}

#[inline]
fn sanitize_clamped_f32(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}
