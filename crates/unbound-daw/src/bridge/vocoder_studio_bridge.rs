use std::sync::atomic::{AtomicBool, AtomicI8, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::channel_vocoder_model::{
    AbSlot, BandCountPreset, BandScaleDistribution, CarrierSourceKind, UnvoicedSibilanceMode,
    VOCODER_MAX_BANDS, VocoderBandStripConfig, VocoderEngineMode, VocoderStudioState,
};
use unbound_daw_core::vocoder_studio_bridge::{
    apply_commercial_preset_to_studio, commercial_preset_name_zh, plan_studio_filterbank,
    predict_studio_formant_curve,
};
use unbound_daw_dsp::channel_vocoder_talkbox_dsp::{
    ChannelVocoderTalkboxDsp, DspCarrierSource, DspSibilanceMode, DspVocoderMode, DspVocoderParams,
    VOCODER_DSP_LPC_ENVELOPE_BINS, VOCODER_DSP_MAX_BANDS, VocoderMeterSnapshot,
};

use crate::views::vocoder_carrier_console_ui::{
    CONSOLE_PRESET_COUNT, VocoderConsoleAction, VocoderConsoleViewState,
    apply_vocoder_console_action,
};
use crate::views::vocoder_filterbank_canvas_ui::{
    VOCODER_CANVAS_LPC_BINS, VOCODER_CANVAS_MAX_BANDS, VocoderCanvasAction, VocoderCanvasViewState,
    apply_vocoder_canvas_action,
};

fn db_to_linear_f32(db: f32) -> f32 {
    if !db.is_finite() || db <= -60.0 {
        0.0
    } else {
        10.0_f32.powf(db.clamp(-60.0, 12.0) / 20.0)
    }
}

fn mode_to_dsp(mode: VocoderEngineMode) -> DspVocoderMode {
    match mode {
        VocoderEngineMode::AnalogFilterBank => DspVocoderMode::AnalogFilterBank,
        VocoderEngineMode::ModernErbBank => DspVocoderMode::ModernErbBank,
        VocoderEngineMode::LpcTalkbox => DspVocoderMode::LpcTalkbox,
        VocoderEngineMode::SpectralCrossSynth => DspVocoderMode::SpectralCrossSynth,
    }
}

fn mode_to_u8(mode: VocoderEngineMode) -> u8 {
    match mode {
        VocoderEngineMode::AnalogFilterBank => 0,
        VocoderEngineMode::ModernErbBank => 1,
        VocoderEngineMode::LpcTalkbox => 2,
        VocoderEngineMode::SpectralCrossSynth => 3,
    }
}

fn mode_from_u8(index: u8) -> VocoderEngineMode {
    match index {
        0 => VocoderEngineMode::AnalogFilterBank,
        1 => VocoderEngineMode::ModernErbBank,
        2 => VocoderEngineMode::LpcTalkbox,
        _ => VocoderEngineMode::SpectralCrossSynth,
    }
}

fn dsp_mode_to_u8(mode: DspVocoderMode) -> u8 {
    match mode {
        DspVocoderMode::AnalogFilterBank => 0,
        DspVocoderMode::ModernErbBank => 1,
        DspVocoderMode::LpcTalkbox => 2,
        DspVocoderMode::SpectralCrossSynth => 3,
    }
}

fn dsp_mode_from_u8(index: u8) -> DspVocoderMode {
    match index {
        0 => DspVocoderMode::AnalogFilterBank,
        1 => DspVocoderMode::ModernErbBank,
        2 => DspVocoderMode::LpcTalkbox,
        _ => DspVocoderMode::SpectralCrossSynth,
    }
}

fn scale_to_u8(scale: BandScaleDistribution) -> u8 {
    match scale {
        BandScaleDistribution::AnalogLog => 0,
        BandScaleDistribution::BarkPerceptual => 1,
        BandScaleDistribution::ErbModern => 2,
    }
}

fn band_preset_to_u8(preset: BandCountPreset) -> u8 {
    match preset {
        BandCountPreset::Bands8 => 0,
        BandCountPreset::Bands16 => 1,
        BandCountPreset::Bands24 => 2,
        BandCountPreset::Bands32 => 3,
    }
}

fn band_preset_from_u8(index: u8) -> BandCountPreset {
    match index {
        0 => BandCountPreset::Bands8,
        1 => BandCountPreset::Bands16,
        2 => BandCountPreset::Bands24,
        _ => BandCountPreset::Bands32,
    }
}

fn carrier_to_dsp(source: CarrierSourceKind) -> DspCarrierSource {
    match source {
        CarrierSourceKind::PolySaw => DspCarrierSource::PolySaw,
        CarrierSourceKind::PolyPulsePwm => DspCarrierSource::PolyPulsePwm,
        CarrierSourceKind::SuperSaw => DspCarrierSource::SuperSaw,
        CarrierSourceKind::ChoirNoise => DspCarrierSource::ChoirNoise,
        CarrierSourceKind::ExternalSidechain => DspCarrierSource::ExternalSidechain,
    }
}

fn carrier_to_u8(source: CarrierSourceKind) -> u8 {
    match source {
        CarrierSourceKind::PolySaw => 0,
        CarrierSourceKind::PolyPulsePwm => 1,
        CarrierSourceKind::SuperSaw => 2,
        CarrierSourceKind::ChoirNoise => 3,
        CarrierSourceKind::ExternalSidechain => 4,
    }
}

fn carrier_from_u8(index: u8) -> CarrierSourceKind {
    match index {
        0 => CarrierSourceKind::PolySaw,
        1 => CarrierSourceKind::PolyPulsePwm,
        2 => CarrierSourceKind::SuperSaw,
        3 => CarrierSourceKind::ChoirNoise,
        _ => CarrierSourceKind::ExternalSidechain,
    }
}

fn dsp_carrier_to_u8(source: DspCarrierSource) -> u8 {
    match source {
        DspCarrierSource::PolySaw => 0,
        DspCarrierSource::PolyPulsePwm => 1,
        DspCarrierSource::SuperSaw => 2,
        DspCarrierSource::ChoirNoise => 3,
        DspCarrierSource::ExternalSidechain => 4,
    }
}

fn dsp_carrier_from_u8(index: u8) -> DspCarrierSource {
    match index {
        0 => DspCarrierSource::PolySaw,
        1 => DspCarrierSource::PolyPulsePwm,
        2 => DspCarrierSource::SuperSaw,
        3 => DspCarrierSource::ChoirNoise,
        _ => DspCarrierSource::ExternalSidechain,
    }
}

fn sibilance_to_dsp(mode: UnvoicedSibilanceMode) -> DspSibilanceMode {
    match mode {
        UnvoicedSibilanceMode::Off => DspSibilanceMode::Off,
        UnvoicedSibilanceMode::NoiseInjection => DspSibilanceMode::NoiseInjection,
        UnvoicedSibilanceMode::HighPassDryBypass => DspSibilanceMode::HighPassDryBypass,
    }
}

fn sibilance_to_u8(mode: UnvoicedSibilanceMode) -> u8 {
    match mode {
        UnvoicedSibilanceMode::Off => 0,
        UnvoicedSibilanceMode::NoiseInjection => 1,
        UnvoicedSibilanceMode::HighPassDryBypass => 2,
    }
}

fn sibilance_from_u8(index: u8) -> UnvoicedSibilanceMode {
    match index {
        0 => UnvoicedSibilanceMode::Off,
        1 => UnvoicedSibilanceMode::NoiseInjection,
        _ => UnvoicedSibilanceMode::HighPassDryBypass,
    }
}

fn dsp_sibilance_to_u8(mode: DspSibilanceMode) -> u8 {
    match mode {
        DspSibilanceMode::Off => 0,
        DspSibilanceMode::NoiseInjection => 1,
        DspSibilanceMode::HighPassDryBypass => 2,
    }
}

fn dsp_sibilance_from_u8(index: u8) -> DspSibilanceMode {
    match index {
        0 => DspSibilanceMode::Off,
        1 => DspSibilanceMode::NoiseInjection,
        _ => DspSibilanceMode::HighPassDryBypass,
    }
}

#[must_use]
pub fn build_dsp_params_from_vocoder_state(studio: &VocoderStudioState) -> DspVocoderParams {
    let eng = studio.active_engine();
    let active_bands = eng.band_count.as_usize().min(VOCODER_DSP_MAX_BANDS);
    let any_solo = eng.bands[..active_bands].iter().any(|b| b.solo);

    let mut band_gain_linear = [1.0_f32; VOCODER_DSP_MAX_BANDS];
    let mut band_pan = [0.0_f32; VOCODER_DSP_MAX_BANDS];
    let mut band_mute = [false; VOCODER_DSP_MAX_BANDS];

    for idx in 0..VOCODER_MAX_BANDS.min(VOCODER_DSP_MAX_BANDS) {
        let strip = eng.bands[idx];
        band_gain_linear[idx] = db_to_linear_f32(strip.gain_db).clamp(0.0, 4.0);
        band_pan[idx] = if strip.pan.is_finite() {
            strip.pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        band_mute[idx] = strip.mute || (any_solo && !strip.solo);
    }

    DspVocoderParams {
        mode: mode_to_dsp(eng.mode),
        active_bands,
        scale_mode: scale_to_u8(eng.scale_distribution),
        min_hz: eng.min_hz.clamp(40.0, 500.0),
        max_hz: eng.max_hz.clamp(2000.0, 16_000.0),
        env_attack_ms: eng.env_attack_ms.clamp(0.5, 80.0),
        env_release_ms: eng.env_release_ms.clamp(5.0, 400.0),
        formant_shift_semitones: eng.formant_shift_semitones.clamp(-12.0, 12.0),
        bandwidth_scale: eng.bandwidth_scale.clamp(0.25, 2.0),
        freeze_enabled: eng.freeze_enabled,
        lpc_order: usize::from(eng.lpc_order).clamp(8, 16),
        sibilance_mode: sibilance_to_dsp(eng.sibilance_mode),
        sibilance_sensitivity: eng.sibilance_sensitivity.clamp(0.0, 1.0),
        sibilance_level_linear: db_to_linear_f32(eng.sibilance_level_db).clamp(0.0, 2.0),
        carrier_source: carrier_to_dsp(eng.carrier.source),
        carrier_octave_shift: eng.carrier.octave_shift.clamp(-2, 2),
        carrier_detune_cents: eng.carrier.detune_cents.clamp(0.0, 50.0),
        carrier_pulse_width: eng.carrier.pulse_width.clamp(0.05, 0.95),
        carrier_stereo_spread: eng.carrier.stereo_spread.clamp(0.0, 1.0),
        carrier_chord_hold: eng.carrier.chord_hold,
        carrier_level_linear: db_to_linear_f32(eng.carrier.level_db).clamp(0.0, 2.0),
        band_gain_linear,
        band_pan,
        band_mute,
        dry_wet_mix: eng.dry_wet_mix.clamp(0.0, 1.0),
        output_trim_linear: db_to_linear_f32(eng.output_trim_db).clamp(0.0, 2.0),
    }
}

struct AtomicVocoderTelemetrySlot {
    modulator_band_db: [AtomicU32; VOCODER_DSP_MAX_BANDS],
    carrier_band_db: [AtomicU32; VOCODER_DSP_MAX_BANDS],
    output_band_db: [AtomicU32; VOCODER_DSP_MAX_BANDS],
    lpc_envelope_db: [AtomicU32; VOCODER_DSP_LPC_ENVELOPE_BINS],
    formant_peaks_hz: [AtomicU32; 4],
    sibilance_activity: AtomicU32,
    active_carrier_voices: AtomicU8,
    output_peak_l: AtomicU32,
    output_peak_r: AtomicU32,
}

impl AtomicVocoderTelemetrySlot {
    fn new() -> Self {
        let d = VocoderMeterSnapshot::default();
        Self {
            modulator_band_db: core::array::from_fn(|i| {
                AtomicU32::new(d.modulator_band_db[i].to_bits())
            }),
            carrier_band_db: core::array::from_fn(|i| {
                AtomicU32::new(d.carrier_band_db[i].to_bits())
            }),
            output_band_db: core::array::from_fn(|i| AtomicU32::new(d.output_band_db[i].to_bits())),
            lpc_envelope_db: core::array::from_fn(|i| {
                AtomicU32::new(d.lpc_envelope_db[i].to_bits())
            }),
            formant_peaks_hz: core::array::from_fn(|i| {
                AtomicU32::new(d.formant_peaks_hz[i].to_bits())
            }),
            sibilance_activity: AtomicU32::new(d.sibilance_activity.to_bits()),
            active_carrier_voices: AtomicU8::new(d.active_carrier_voices),
            output_peak_l: AtomicU32::new(d.output_peak_l.to_bits()),
            output_peak_r: AtomicU32::new(d.output_peak_r.to_bits()),
        }
    }

    fn store(&self, snap: &VocoderMeterSnapshot) {
        for i in 0..VOCODER_DSP_MAX_BANDS {
            self.modulator_band_db[i].store(snap.modulator_band_db[i].to_bits(), Ordering::Relaxed);
            self.carrier_band_db[i].store(snap.carrier_band_db[i].to_bits(), Ordering::Relaxed);
            self.output_band_db[i].store(snap.output_band_db[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..VOCODER_DSP_LPC_ENVELOPE_BINS {
            self.lpc_envelope_db[i].store(snap.lpc_envelope_db[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..4 {
            self.formant_peaks_hz[i].store(snap.formant_peaks_hz[i].to_bits(), Ordering::Relaxed);
        }
        self.sibilance_activity
            .store(snap.sibilance_activity.to_bits(), Ordering::Relaxed);
        self.active_carrier_voices
            .store(snap.active_carrier_voices, Ordering::Relaxed);
        self.output_peak_l
            .store(snap.output_peak_l.to_bits(), Ordering::Relaxed);
        self.output_peak_r
            .store(snap.output_peak_r.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> VocoderMeterSnapshot {
        VocoderMeterSnapshot {
            modulator_band_db: core::array::from_fn(|i| {
                f32::from_bits(self.modulator_band_db[i].load(Ordering::Relaxed))
            }),
            carrier_band_db: core::array::from_fn(|i| {
                f32::from_bits(self.carrier_band_db[i].load(Ordering::Relaxed))
            }),
            output_band_db: core::array::from_fn(|i| {
                f32::from_bits(self.output_band_db[i].load(Ordering::Relaxed))
            }),
            lpc_envelope_db: core::array::from_fn(|i| {
                f32::from_bits(self.lpc_envelope_db[i].load(Ordering::Relaxed))
            }),
            formant_peaks_hz: core::array::from_fn(|i| {
                f32::from_bits(self.formant_peaks_hz[i].load(Ordering::Relaxed))
            }),
            sibilance_activity: f32::from_bits(self.sibilance_activity.load(Ordering::Relaxed)),
            active_carrier_voices: self.active_carrier_voices.load(Ordering::Relaxed),
            output_peak_l: f32::from_bits(self.output_peak_l.load(Ordering::Relaxed)),
            output_peak_r: f32::from_bits(self.output_peak_r.load(Ordering::Relaxed)),
        }
    }
}

pub struct VocoderStudioLockFreeBridge {
    param_generation: AtomicU64,
    applied_generation: AtomicU64,
    mode: AtomicU8,
    active_bands: AtomicU8,
    scale_mode: AtomicU8,
    min_hz_bits: AtomicU32,
    max_hz_bits: AtomicU32,
    env_attack_bits: AtomicU32,
    env_release_bits: AtomicU32,
    formant_shift_bits: AtomicU32,
    bandwidth_scale_bits: AtomicU32,
    freeze_enabled: AtomicBool,
    lpc_order: AtomicU8,
    sibilance_mode: AtomicU8,
    sibilance_sens_bits: AtomicU32,
    sibilance_level_bits: AtomicU32,
    carrier_source: AtomicU8,
    carrier_octave: AtomicI8,
    carrier_detune_bits: AtomicU32,
    carrier_pw_bits: AtomicU32,
    carrier_spread_bits: AtomicU32,
    carrier_chord_hold: AtomicBool,
    carrier_level_bits: AtomicU32,
    band_gain_bits: [AtomicU32; VOCODER_DSP_MAX_BANDS],
    band_pan_bits: [AtomicU32; VOCODER_DSP_MAX_BANDS],
    band_mute: [AtomicBool; VOCODER_DSP_MAX_BANDS],
    dry_wet_bits: AtomicU32,
    output_trim_bits: AtomicU32,
    telemetry_active_slot: AtomicU8,
    telemetry_generation: AtomicU64,
    telemetry_slots: [AtomicVocoderTelemetrySlot; 2],
}

impl Default for VocoderStudioLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl VocoderStudioLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let d = DspVocoderParams::default();
        Self {
            param_generation: AtomicU64::new(0),
            applied_generation: AtomicU64::new(0),
            mode: AtomicU8::new(dsp_mode_to_u8(d.mode)),
            active_bands: AtomicU8::new(d.active_bands as u8),
            scale_mode: AtomicU8::new(d.scale_mode),
            min_hz_bits: AtomicU32::new(d.min_hz.to_bits()),
            max_hz_bits: AtomicU32::new(d.max_hz.to_bits()),
            env_attack_bits: AtomicU32::new(d.env_attack_ms.to_bits()),
            env_release_bits: AtomicU32::new(d.env_release_ms.to_bits()),
            formant_shift_bits: AtomicU32::new(d.formant_shift_semitones.to_bits()),
            bandwidth_scale_bits: AtomicU32::new(d.bandwidth_scale.to_bits()),
            freeze_enabled: AtomicBool::new(d.freeze_enabled),
            lpc_order: AtomicU8::new(d.lpc_order as u8),
            sibilance_mode: AtomicU8::new(dsp_sibilance_to_u8(d.sibilance_mode)),
            sibilance_sens_bits: AtomicU32::new(d.sibilance_sensitivity.to_bits()),
            sibilance_level_bits: AtomicU32::new(d.sibilance_level_linear.to_bits()),
            carrier_source: AtomicU8::new(dsp_carrier_to_u8(d.carrier_source)),
            carrier_octave: AtomicI8::new(d.carrier_octave_shift),
            carrier_detune_bits: AtomicU32::new(d.carrier_detune_cents.to_bits()),
            carrier_pw_bits: AtomicU32::new(d.carrier_pulse_width.to_bits()),
            carrier_spread_bits: AtomicU32::new(d.carrier_stereo_spread.to_bits()),
            carrier_chord_hold: AtomicBool::new(d.carrier_chord_hold),
            carrier_level_bits: AtomicU32::new(d.carrier_level_linear.to_bits()),
            band_gain_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.band_gain_linear[i].to_bits())
            }),
            band_pan_bits: core::array::from_fn(|i| AtomicU32::new(d.band_pan[i].to_bits())),
            band_mute: core::array::from_fn(|i| AtomicBool::new(d.band_mute[i])),
            dry_wet_bits: AtomicU32::new(d.dry_wet_mix.to_bits()),
            output_trim_bits: AtomicU32::new(d.output_trim_linear.to_bits()),
            telemetry_active_slot: AtomicU8::new(0),
            telemetry_generation: AtomicU64::new(0),
            telemetry_slots: [
                AtomicVocoderTelemetrySlot::new(),
                AtomicVocoderTelemetrySlot::new(),
            ],
        }
    }

    pub fn publish_params(&self, p: &DspVocoderParams) -> u64 {
        self.mode.store(dsp_mode_to_u8(p.mode), Ordering::Relaxed);
        self.active_bands.store(
            p.active_bands.min(VOCODER_DSP_MAX_BANDS) as u8,
            Ordering::Relaxed,
        );
        self.scale_mode.store(p.scale_mode, Ordering::Relaxed);
        self.min_hz_bits
            .store(p.min_hz.to_bits(), Ordering::Relaxed);
        self.max_hz_bits
            .store(p.max_hz.to_bits(), Ordering::Relaxed);
        self.env_attack_bits
            .store(p.env_attack_ms.to_bits(), Ordering::Relaxed);
        self.env_release_bits
            .store(p.env_release_ms.to_bits(), Ordering::Relaxed);
        self.formant_shift_bits
            .store(p.formant_shift_semitones.to_bits(), Ordering::Relaxed);
        self.bandwidth_scale_bits
            .store(p.bandwidth_scale.to_bits(), Ordering::Relaxed);
        self.freeze_enabled
            .store(p.freeze_enabled, Ordering::Relaxed);
        self.lpc_order.store(p.lpc_order as u8, Ordering::Relaxed);
        self.sibilance_mode
            .store(dsp_sibilance_to_u8(p.sibilance_mode), Ordering::Relaxed);
        self.sibilance_sens_bits
            .store(p.sibilance_sensitivity.to_bits(), Ordering::Relaxed);
        self.sibilance_level_bits
            .store(p.sibilance_level_linear.to_bits(), Ordering::Relaxed);
        self.carrier_source
            .store(dsp_carrier_to_u8(p.carrier_source), Ordering::Relaxed);
        self.carrier_octave
            .store(p.carrier_octave_shift, Ordering::Relaxed);
        self.carrier_detune_bits
            .store(p.carrier_detune_cents.to_bits(), Ordering::Relaxed);
        self.carrier_pw_bits
            .store(p.carrier_pulse_width.to_bits(), Ordering::Relaxed);
        self.carrier_spread_bits
            .store(p.carrier_stereo_spread.to_bits(), Ordering::Relaxed);
        self.carrier_chord_hold
            .store(p.carrier_chord_hold, Ordering::Relaxed);
        self.carrier_level_bits
            .store(p.carrier_level_linear.to_bits(), Ordering::Relaxed);
        for i in 0..VOCODER_DSP_MAX_BANDS {
            self.band_gain_bits[i].store(p.band_gain_linear[i].to_bits(), Ordering::Relaxed);
            self.band_pan_bits[i].store(p.band_pan[i].to_bits(), Ordering::Relaxed);
            self.band_mute[i].store(p.band_mute[i], Ordering::Relaxed);
        }
        self.dry_wet_bits
            .store(p.dry_wet_mix.to_bits(), Ordering::Relaxed);
        self.output_trim_bits
            .store(p.output_trim_linear.to_bits(), Ordering::Relaxed);
        self.param_generation
            .fetch_add(1, Ordering::Release)
            .saturating_add(1)
    }

    pub fn publish_studio_state(&self, studio: &VocoderStudioState) -> u64 {
        let params = build_dsp_params_from_vocoder_state(studio);
        self.publish_params(&params)
    }

    pub fn apply_pending_params_rt(&self, dsp: &mut ChannelVocoderTalkboxDsp) -> bool {
        let target_gen = self.param_generation.load(Ordering::Acquire);
        let applied_gen = self.applied_generation.load(Ordering::Relaxed);
        if target_gen == applied_gen {
            return false;
        }
        let params = DspVocoderParams {
            mode: dsp_mode_from_u8(self.mode.load(Ordering::Relaxed)),
            active_bands: usize::from(self.active_bands.load(Ordering::Relaxed)).clamp(8, 32),
            scale_mode: self.scale_mode.load(Ordering::Relaxed),
            min_hz: f32::from_bits(self.min_hz_bits.load(Ordering::Relaxed)),
            max_hz: f32::from_bits(self.max_hz_bits.load(Ordering::Relaxed)),
            env_attack_ms: f32::from_bits(self.env_attack_bits.load(Ordering::Relaxed)),
            env_release_ms: f32::from_bits(self.env_release_bits.load(Ordering::Relaxed)),
            formant_shift_semitones: f32::from_bits(
                self.formant_shift_bits.load(Ordering::Relaxed),
            ),
            bandwidth_scale: f32::from_bits(self.bandwidth_scale_bits.load(Ordering::Relaxed)),
            freeze_enabled: self.freeze_enabled.load(Ordering::Relaxed),
            lpc_order: usize::from(self.lpc_order.load(Ordering::Relaxed)).clamp(8, 16),
            sibilance_mode: dsp_sibilance_from_u8(self.sibilance_mode.load(Ordering::Relaxed)),
            sibilance_sensitivity: f32::from_bits(self.sibilance_sens_bits.load(Ordering::Relaxed)),
            sibilance_level_linear: f32::from_bits(
                self.sibilance_level_bits.load(Ordering::Relaxed),
            ),
            carrier_source: dsp_carrier_from_u8(self.carrier_source.load(Ordering::Relaxed)),
            carrier_octave_shift: self.carrier_octave.load(Ordering::Relaxed),
            carrier_detune_cents: f32::from_bits(self.carrier_detune_bits.load(Ordering::Relaxed)),
            carrier_pulse_width: f32::from_bits(self.carrier_pw_bits.load(Ordering::Relaxed)),
            carrier_stereo_spread: f32::from_bits(self.carrier_spread_bits.load(Ordering::Relaxed)),
            carrier_chord_hold: self.carrier_chord_hold.load(Ordering::Relaxed),
            carrier_level_linear: f32::from_bits(self.carrier_level_bits.load(Ordering::Relaxed)),
            band_gain_linear: core::array::from_fn(|i| {
                f32::from_bits(self.band_gain_bits[i].load(Ordering::Relaxed))
            }),
            band_pan: core::array::from_fn(|i| {
                f32::from_bits(self.band_pan_bits[i].load(Ordering::Relaxed))
            }),
            band_mute: core::array::from_fn(|i| self.band_mute[i].load(Ordering::Relaxed)),
            dry_wet_mix: f32::from_bits(self.dry_wet_bits.load(Ordering::Relaxed)),
            output_trim_linear: f32::from_bits(self.output_trim_bits.load(Ordering::Relaxed)),
        };
        dsp.update_params(&params);
        self.applied_generation.store(target_gen, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, snap: &VocoderMeterSnapshot) {
        let current = self.telemetry_active_slot.load(Ordering::Relaxed) & 1;
        let next = current ^ 1;
        self.telemetry_slots[usize::from(next)].store(snap);
        self.telemetry_active_slot.store(next, Ordering::Release);
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> VocoderMeterSnapshot {
        let active = self.telemetry_active_slot.load(Ordering::Acquire) & 1;
        self.telemetry_slots[usize::from(active)].load()
    }

    #[must_use]
    pub fn param_generation(&self) -> u64 {
        self.param_generation.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_generation.load(Ordering::Acquire)
    }
}

pub fn sync_views_from_vocoder_state(
    studio: &VocoderStudioState,
    sample_rate_hz: f64,
    canvas: &mut VocoderCanvasViewState,
    console: &mut VocoderConsoleViewState,
) {
    let eng = studio.active_engine();
    let plan = plan_studio_filterbank(studio, sample_rate_hz);
    let formant_curve = predict_studio_formant_curve(studio, sample_rate_hz);

    let active_bands = eng.band_count.as_usize().min(VOCODER_CANVAS_MAX_BANDS);
    canvas.active_bands = active_bands;
    canvas.selected_band =
        usize::from(studio.selected_band).min(active_bands.saturating_sub(1)) as u8;
    canvas.freeze_enabled = eng.freeze_enabled;
    canvas.formant_shift_semitones = eng.formant_shift_semitones;
    canvas.bandwidth_scale = eng.bandwidth_scale;
    canvas.formant_map_y = formant_curve;

    for idx in 0..VOCODER_CANVAS_MAX_BANDS {
        let src = eng.bands[idx];
        let dst = &mut canvas.bands[idx];
        if idx < plan.active_bands && plan.bands[idx].center_hz.is_finite() {
            dst.center_hz = plan.bands[idx].center_hz as f32;
        }
        dst.gain_db = src.gain_db;
        dst.mute = src.mute;
        dst.solo = src.solo;
    }

    console.active_mode_index = mode_to_u8(eng.mode);
    console.active_band_preset_index = band_preset_to_u8(eng.band_count);
    console.active_carrier_index = carrier_to_u8(eng.carrier.source);
    console.active_sibilance_index = sibilance_to_u8(eng.sibilance_mode);
    console.active_ab_slot = match studio.active_slot {
        AbSlot::SlotA => 0,
        AbSlot::SlotB => 1,
    };
    let preset_idx = usize::from(eng.active_preset_id) % CONSOLE_PRESET_COUNT;
    console.active_preset_id = preset_idx as u16;
    console.active_category_index = (preset_idx / 4) as u8;
    console.active_preset_name_zh = commercial_preset_name_zh(eng.active_preset_id).to_owned();
    console.carrier_octave_shift = eng.carrier.octave_shift;
    console.chord_hold_enabled = eng.carrier.chord_hold;
    console.freeze_enabled = eng.freeze_enabled;
    console.env_attack_ms = eng.env_attack_ms;
    console.env_release_ms = eng.env_release_ms;
    console.formant_shift_semitones = eng.formant_shift_semitones;
    console.bandwidth_scale = eng.bandwidth_scale;
    console.sibilance_sensitivity = eng.sibilance_sensitivity;
    console.dry_wet_mix = eng.dry_wet_mix;
}

pub fn feed_telemetry_to_vocoder_views(
    snap: &VocoderMeterSnapshot,
    canvas: &mut VocoderCanvasViewState,
) {
    canvas.sibilance_activity = if snap.sibilance_activity.is_finite() {
        snap.sibilance_activity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    for i in 0..VOCODER_CANVAS_MAX_BANDS.min(VOCODER_DSP_MAX_BANDS) {
        canvas.bands[i].modulator_db = if snap.modulator_band_db[i].is_finite() {
            snap.modulator_band_db[i].clamp(-60.0, 0.0)
        } else {
            -60.0
        };
        canvas.bands[i].carrier_db = if snap.carrier_band_db[i].is_finite() {
            snap.carrier_band_db[i].clamp(-60.0, 0.0)
        } else {
            -60.0
        };
        canvas.bands[i].output_db = if snap.output_band_db[i].is_finite() {
            snap.output_band_db[i].clamp(-60.0, 0.0)
        } else {
            -60.0
        };
    }
    for i in 0..VOCODER_CANVAS_LPC_BINS.min(VOCODER_DSP_LPC_ENVELOPE_BINS) {
        canvas.lpc_envelope_db[i] = if snap.lpc_envelope_db[i].is_finite() {
            snap.lpc_envelope_db[i].clamp(-60.0, 0.0)
        } else {
            -60.0
        };
    }
    for i in 0..4 {
        canvas.formant_peaks_hz[i] = if snap.formant_peaks_hz[i].is_finite() {
            snap.formant_peaks_hz[i].clamp(0.0, 12_000.0)
        } else {
            0.0
        };
    }
}

pub fn dispatch_vocoder_canvas_action_bridged(
    studio: &mut VocoderStudioState,
    canvas: &mut VocoderCanvasViewState,
    console: &mut VocoderConsoleViewState,
    bridge: &VocoderStudioLockFreeBridge,
    sample_rate_hz: f64,
    action: VocoderCanvasAction,
) {
    apply_vocoder_canvas_action(canvas, action);
    let max_idx = studio
        .active_engine()
        .band_count
        .as_usize()
        .saturating_sub(1);
    match action {
        VocoderCanvasAction::SelectBand(idx) => {
            studio.selected_band = usize::from(idx).min(max_idx) as u8;
        }
        VocoderCanvasAction::SetBandGainDb {
            band_index,
            gain_db,
        } => {
            let idx = usize::from(band_index).min(max_idx);
            studio.selected_band = idx as u8;
            studio.active_engine_mut().bands[idx].gain_db = gain_db;
        }
        VocoderCanvasAction::ToggleBandMute(idx) => {
            let i = usize::from(idx).min(max_idx);
            studio.active_engine_mut().bands[i].mute = canvas.bands[i].mute;
            studio.active_engine_mut().bands[i].solo = canvas.bands[i].solo;
        }
        VocoderCanvasAction::ToggleBandSolo(idx) => {
            let i = usize::from(idx).min(max_idx);
            studio.active_engine_mut().bands[i].solo = canvas.bands[i].solo;
            studio.active_engine_mut().bands[i].mute = canvas.bands[i].mute;
        }
        VocoderCanvasAction::DragFormantShift(st) => {
            studio.active_engine_mut().formant_shift_semitones = st;
        }
        VocoderCanvasAction::ToggleFreeze => {
            studio.active_engine_mut().freeze_enabled = canvas.freeze_enabled;
        }
    }
    studio.sanitize();
    sync_views_from_vocoder_state(studio, sample_rate_hz, canvas, console);
    bridge.publish_studio_state(studio);
}

pub fn dispatch_vocoder_console_action_bridged(
    studio: &mut VocoderStudioState,
    canvas: &mut VocoderCanvasViewState,
    console: &mut VocoderConsoleViewState,
    bridge: &VocoderStudioLockFreeBridge,
    sample_rate_hz: f64,
    action: VocoderConsoleAction,
) {
    apply_vocoder_console_action(console, action);
    match action {
        VocoderConsoleAction::SetEngineMode(m) => {
            studio.active_engine_mut().mode = mode_from_u8(m);
        }
        VocoderConsoleAction::SetBandCountPreset(b) => {
            studio.active_engine_mut().band_count = band_preset_from_u8(b);
        }
        VocoderConsoleAction::SetCarrierSource(c) => {
            studio.active_engine_mut().carrier.source = carrier_from_u8(c);
        }
        VocoderConsoleAction::SetSibilanceMode(s) => {
            studio.active_engine_mut().sibilance_mode = sibilance_from_u8(s);
        }
        VocoderConsoleAction::SetCarrierOctave(oct) => {
            studio.active_engine_mut().carrier.octave_shift = oct;
        }
        VocoderConsoleAction::ToggleChordHold => {
            let eng = studio.active_engine_mut();
            eng.carrier.chord_hold = !eng.carrier.chord_hold;
        }
        VocoderConsoleAction::ToggleFreeze => {
            let eng = studio.active_engine_mut();
            eng.freeze_enabled = !eng.freeze_enabled;
        }
        VocoderConsoleAction::ResetBandMatrix => {
            let eng = studio.active_engine_mut();
            eng.bands = [VocoderBandStripConfig::default(); VOCODER_MAX_BANDS];
            eng.freeze_enabled = false;
            eng.formant_shift_semitones = 0.0;
            eng.bandwidth_scale = 1.0;
        }
        VocoderConsoleAction::SetEnvAttackMs(v) => {
            studio.active_engine_mut().env_attack_ms = v;
        }
        VocoderConsoleAction::SetEnvReleaseMs(v) => {
            studio.active_engine_mut().env_release_ms = v;
        }
        VocoderConsoleAction::SetFormantShiftSemitones(v) => {
            studio.active_engine_mut().formant_shift_semitones = v;
        }
        VocoderConsoleAction::SetBandwidthScale(v) => {
            studio.active_engine_mut().bandwidth_scale = v;
        }
        VocoderConsoleAction::SetSibilanceSensitivity(v) => {
            studio.active_engine_mut().sibilance_sensitivity = v;
        }
        VocoderConsoleAction::SetDryWetMix(v) => {
            studio.active_engine_mut().dry_wet_mix = v;
        }
        VocoderConsoleAction::SwitchAbSlot(slot) => {
            studio.switch_slot(if slot % 2 == 0 {
                AbSlot::SlotA
            } else {
                AbSlot::SlotB
            });
        }
        VocoderConsoleAction::CopyActiveSlotToOther => {
            studio.copy_active_to_inactive();
        }
        VocoderConsoleAction::SelectCategory(_)
        | VocoderConsoleAction::SelectPreset(_)
        | VocoderConsoleAction::StepPreset(_) => {
            let _ = apply_commercial_preset_to_studio(studio, console.active_preset_id);
        }
    }
    studio.sanitize();
    sync_views_from_vocoder_state(studio, sample_rate_hz, canvas, console);
    bridge.publish_studio_state(studio);
}
