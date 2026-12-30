use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::spectral_dynamics_model::{
    AbComparisonSlot, AuditionListenMode as CoreListenMode,
    ChannelProcessingMode as CoreChannelMode, EqFilterShape as CoreFilterShape,
    MAX_DYNAMIC_EQ_NODES, MAX_RESONANCE_WEIGHT_NODES, ResonanceCharacterMode as CoreResonanceMode,
    SpectralDynamicsCommand, SpectralDynamicsSlotState, SpectralDynamicsStudioState,
    TRANSIENT_BAND_COUNT, apply_studio_command,
};
use unbound_daw_core::spectral_dynamics_studio_bridge::apply_smart_suggestion_to_studio;
use unbound_daw_core::spectral_masking_planner::MaskingDiagnosisReport;
use unbound_daw_dsp::spectral_dynamics_dsp::{
    AuditionListenMode as DspListenMode, ChannelProcessingMode as DspChannelMode,
    DynamicEqNodeParams, EqFilterShape as DspFilterShape, MultibandTransientParams,
    ResonanceCharacterMode as DspResonanceMode, ResonanceWeightNodeParams, SPECDYN_FFT_SIZE,
    SPECDYN_MAX_EQ_NODES, SPECDYN_MAX_RESONANCE_WEIGHT_NODES, SPECDYN_TELEMETRY_BINS,
    SPECDYN_TRANSIENT_BANDS, SpectralDynamicsDspParams, SpectralDynamicsSlotParams,
    SpectralDynamicsStudioDsp, SpectralDynamicsTelemetrySnapshot, SpectralResonanceParams,
    TransientBandParams,
};

use crate::views::spectral_eq_resonance_ui::{
    COLLISION_BAND_COUNT, EqNodeDisplayVm, SpectralEqResonanceUiState, SpectralEqUiAction,
    apply_spectral_eq_action,
};
use crate::views::transient_shaper_rack_ui::{
    MAX_SUGGESTION_CARDS, SmartSuggestionCardVm, TransientShaperRackAction,
    TransientShaperRackUiState, apply_transient_shaper_action,
};

fn core_shape_to_dsp(shape: CoreFilterShape) -> DspFilterShape {
    match shape {
        CoreFilterShape::Bell => DspFilterShape::Bell,
        CoreFilterShape::LowShelf => DspFilterShape::LowShelf,
        CoreFilterShape::HighShelf => DspFilterShape::HighShelf,
        CoreFilterShape::LowCut => DspFilterShape::LowCut,
        CoreFilterShape::HighCut => DspFilterShape::HighCut,
        CoreFilterShape::TiltShelf => DspFilterShape::TiltShelf,
        CoreFilterShape::Notch => DspFilterShape::Notch,
        CoreFilterShape::BandPass => DspFilterShape::BandPass,
    }
}

fn core_channel_to_dsp(mode: CoreChannelMode) -> DspChannelMode {
    match mode {
        CoreChannelMode::Stereo => DspChannelMode::Stereo,
        CoreChannelMode::Mid => DspChannelMode::Mid,
        CoreChannelMode::Side => DspChannelMode::Side,
        CoreChannelMode::Left => DspChannelMode::Left,
        CoreChannelMode::Right => DspChannelMode::Right,
    }
}

fn core_channel_label_zh(mode: CoreChannelMode) -> &'static str {
    match mode {
        CoreChannelMode::Stereo => "立体声",
        CoreChannelMode::Mid => "中置",
        CoreChannelMode::Side => "侧翼",
        CoreChannelMode::Left => "左声道",
        CoreChannelMode::Right => "右声道",
    }
}

fn core_resonance_mode_to_dsp(mode: CoreResonanceMode) -> DspResonanceMode {
    match mode {
        CoreResonanceMode::Soft => DspResonanceMode::Soft,
        CoreResonanceMode::Hard => DspResonanceMode::Hard,
    }
}

fn core_listen_mode_to_dsp(mode: CoreListenMode) -> DspListenMode {
    match mode {
        CoreListenMode::Program => DspListenMode::Program,
        CoreListenMode::ResonanceDelta => DspListenMode::ResonanceDelta,
        CoreListenMode::TransientDelta => DspListenMode::TransientDelta,
        CoreListenMode::SustainDelta => DspListenMode::SustainDelta,
        CoreListenMode::ExternalSidechain => DspListenMode::ExternalSidechain,
    }
}

fn listen_mode_from_index(idx: u8) -> CoreListenMode {
    match idx {
        0 => CoreListenMode::Program,
        1 => CoreListenMode::ResonanceDelta,
        2 => CoreListenMode::TransientDelta,
        3 => CoreListenMode::SustainDelta,
        _ => CoreListenMode::ExternalSidechain,
    }
}

fn dsp_listen_mode_from_u8(tag: u8) -> DspListenMode {
    match tag {
        0 => DspListenMode::Program,
        1 => DspListenMode::ResonanceDelta,
        2 => DspListenMode::TransientDelta,
        3 => DspListenMode::SustainDelta,
        _ => DspListenMode::ExternalSidechain,
    }
}

fn dsp_listen_mode_to_u8(mode: DspListenMode) -> u8 {
    match mode {
        DspListenMode::Program => 0,
        DspListenMode::ResonanceDelta => 1,
        DspListenMode::TransientDelta => 2,
        DspListenMode::SustainDelta => 3,
        DspListenMode::ExternalSidechain => 4,
    }
}

fn dsp_shape_from_u8(tag: u8) -> DspFilterShape {
    match tag {
        0 => DspFilterShape::Bell,
        1 => DspFilterShape::LowShelf,
        2 => DspFilterShape::HighShelf,
        3 => DspFilterShape::LowCut,
        4 => DspFilterShape::HighCut,
        5 => DspFilterShape::TiltShelf,
        6 => DspFilterShape::Notch,
        _ => DspFilterShape::BandPass,
    }
}

fn dsp_shape_to_u8(shape: DspFilterShape) -> u8 {
    match shape {
        DspFilterShape::Bell => 0,
        DspFilterShape::LowShelf => 1,
        DspFilterShape::HighShelf => 2,
        DspFilterShape::LowCut => 3,
        DspFilterShape::HighCut => 4,
        DspFilterShape::TiltShelf => 5,
        DspFilterShape::Notch => 6,
        DspFilterShape::BandPass => 7,
    }
}

fn dsp_channel_from_u8(tag: u8) -> DspChannelMode {
    match tag {
        0 => DspChannelMode::Stereo,
        1 => DspChannelMode::Mid,
        2 => DspChannelMode::Side,
        3 => DspChannelMode::Left,
        _ => DspChannelMode::Right,
    }
}

fn dsp_channel_to_u8(mode: DspChannelMode) -> u8 {
    match mode {
        DspChannelMode::Stereo => 0,
        DspChannelMode::Mid => 1,
        DspChannelMode::Side => 2,
        DspChannelMode::Left => 3,
        DspChannelMode::Right => 4,
    }
}

fn clamp_finite(value: f64, fallback: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

fn convert_slot_to_dsp(slot: &SpectralDynamicsSlotState) -> SpectralDynamicsSlotParams {
    let mut eq_nodes = [DynamicEqNodeParams::default(); SPECDYN_MAX_EQ_NODES];
    for (idx, src) in slot.eq_nodes.iter().take(SPECDYN_MAX_EQ_NODES).enumerate() {
        eq_nodes[idx] = DynamicEqNodeParams {
            enabled: src.enabled,
            solo: src.solo,
            shape: core_shape_to_dsp(src.shape),
            channel_mode: core_channel_to_dsp(src.channel_mode),
            freq_hz: clamp_finite(src.freq_hz, 1000.0, 20.0, 20_000.0),
            static_gain_db: clamp_finite(src.static_gain_db, 0.0, -24.0, 24.0),
            q: clamp_finite(src.q, 1.0, 0.1, 24.0),
            dynamic_enabled: src.dynamic_enabled,
            dynamic_range_db: clamp_finite(src.dynamic_range_db, 0.0, -24.0, 24.0),
            threshold_db: clamp_finite(src.threshold_db, -18.0, -80.0, 12.0),
            auto_threshold: src.auto_threshold,
            knee_db: clamp_finite(src.knee_db, 3.0, 0.0, 12.0),
            attack_ms: clamp_finite(src.attack_ms, 10.0, 0.1, 250.0),
            release_ms: clamp_finite(src.release_ms, 120.0, 5.0, 2000.0),
            use_external_sidechain: src.use_external_sidechain,
        };
    }

    let mut weight_nodes =
        [ResonanceWeightNodeParams::default(); SPECDYN_MAX_RESONANCE_WEIGHT_NODES];
    for idx in 0..MAX_RESONANCE_WEIGHT_NODES.min(SPECDYN_MAX_RESONANCE_WEIGHT_NODES) {
        let w = &slot.resonance.weight_nodes[idx];
        weight_nodes[idx] = ResonanceWeightNodeParams {
            enabled: w.enabled,
            freq_hz: clamp_finite(w.freq_hz, 2500.0, 20.0, 20_000.0),
            weight_gain_db: clamp_finite(w.weight_gain_db, 0.0, -24.0, 24.0),
            q: clamp_finite(w.q, 1.2, 0.2, 12.0),
        };
    }

    let low_cut = clamp_finite(slot.resonance.low_cut_hz, 80.0, 20.0, 19_900.0);
    let high_cut = clamp_finite(
        slot.resonance.high_cut_hz,
        16_000.0,
        low_cut + 10.0,
        20_000.0,
    );

    let resonance = SpectralResonanceParams {
        enabled: slot.resonance.enabled,
        character: core_resonance_mode_to_dsp(slot.resonance.character),
        depth: clamp_finite(slot.resonance.depth, 2.5, 0.0, 10.0),
        sharpness: clamp_finite(slot.resonance.sharpness, 5.0, 0.0, 10.0),
        selectivity: clamp_finite(slot.resonance.selectivity, 5.0, 0.0, 10.0),
        attack_ms: clamp_finite(slot.resonance.attack_ms, 8.0, 0.5, 200.0),
        release_ms: clamp_finite(slot.resonance.release_ms, 80.0, 5.0, 1000.0),
        stereo_link: clamp_finite(slot.resonance.stereo_link, 0.85, 0.0, 1.0),
        low_cut_hz: low_cut,
        high_cut_hz: high_cut,
        weight_nodes,
        use_external_sidechain: slot.resonance.use_external_sidechain,
        wet_mix: clamp_finite(slot.resonance.wet_mix, 1.0, 0.0, 1.0),
    };

    let c0 = clamp_finite(slot.transient.crossover_hz[0], 180.0, 60.0, 390.0);
    let c1 = clamp_finite(
        slot.transient.crossover_hz[1],
        1200.0,
        c0.max(400.0),
        2990.0,
    );
    let c2 = clamp_finite(
        slot.transient.crossover_hz[2],
        5000.0,
        c1.max(3000.0),
        12_000.0,
    );

    let mut bands = [TransientBandParams::default(); SPECDYN_TRANSIENT_BANDS];
    for idx in 0..TRANSIENT_BAND_COUNT.min(SPECDYN_TRANSIENT_BANDS) {
        let b = &slot.transient.bands[idx];
        let sens_norm = clamp_finite(b.sensitivity, 0.5, 0.0, 1.0);
        bands[idx] = TransientBandParams {
            enabled: b.enabled,
            solo: b.solo,
            mute: b.mute,
            transient_gain_db: clamp_finite(b.transient_gain_db, 0.0, -18.0, 18.0),
            sustain_gain_db: clamp_finite(b.sustain_gain_db, 0.0, -18.0, 18.0),
            sensitivity: (0.1 + sens_norm * 9.9).clamp(0.1, 10.0),
            fast_attack_ms: clamp_finite(b.fast_attack_ms, 2.0, 0.5, 6.0),
            slow_release_ms: clamp_finite(b.slow_release_ms, 90.0, 25.0, 300.0),
        };
    }

    let transient = MultibandTransientParams {
        enabled: slot.transient.enabled,
        crossover_hz: [c0, c1, c2],
        bands,
        wet_mix: clamp_finite(slot.transient.wet_mix, 1.0, 0.0, 1.0),
    };

    let sc_hpf = clamp_finite(slot.sidechain_hpf_hz, 20.0, 20.0, 19_900.0);
    let sc_lpf = clamp_finite(slot.sidechain_lpf_hz, 20_000.0, sc_hpf + 10.0, 20_000.0);

    SpectralDynamicsSlotParams {
        eq_nodes,
        resonance,
        transient,
        sidechain_hpf_hz: sc_hpf,
        sidechain_lpf_hz: sc_lpf,
        output_trim_db: clamp_finite(slot.output_trim_db, 0.0, -24.0, 24.0),
    }
}

#[must_use]
pub fn build_dsp_params_from_studio_state(
    state: &SpectralDynamicsStudioState,
) -> SpectralDynamicsDspParams {
    SpectralDynamicsDspParams {
        slot_a: convert_slot_to_dsp(&state.slot_a),
        slot_b: convert_slot_to_dsp(&state.slot_b),
        use_slot_b: matches!(state.active_slot, AbComparisonSlot::SlotB),
        auto_gain_match: state.auto_gain_match,
        bypass: state.bypass,
        listen_mode: core_listen_mode_to_dsp(state.listen_mode),
    }
}

struct AtomicEqNodeSlot {
    enabled: AtomicBool,
    solo: AtomicBool,
    shape_tag: AtomicU8,
    channel_tag: AtomicU8,
    freq_bits: AtomicU32,
    static_gain_bits: AtomicU32,
    q_bits: AtomicU32,
    dynamic_enabled: AtomicBool,
    dynamic_range_bits: AtomicU32,
    threshold_bits: AtomicU32,
    auto_threshold: AtomicBool,
    knee_bits: AtomicU32,
    attack_bits: AtomicU32,
    release_bits: AtomicU32,
    use_external_sidechain: AtomicBool,
}

impl AtomicEqNodeSlot {
    fn new() -> Self {
        let d = DynamicEqNodeParams::default();
        Self {
            enabled: AtomicBool::new(d.enabled),
            solo: AtomicBool::new(d.solo),
            shape_tag: AtomicU8::new(dsp_shape_to_u8(d.shape)),
            channel_tag: AtomicU8::new(dsp_channel_to_u8(d.channel_mode)),
            freq_bits: AtomicU32::new((d.freq_hz as f32).to_bits()),
            static_gain_bits: AtomicU32::new((d.static_gain_db as f32).to_bits()),
            q_bits: AtomicU32::new((d.q as f32).to_bits()),
            dynamic_enabled: AtomicBool::new(d.dynamic_enabled),
            dynamic_range_bits: AtomicU32::new((d.dynamic_range_db as f32).to_bits()),
            threshold_bits: AtomicU32::new((d.threshold_db as f32).to_bits()),
            auto_threshold: AtomicBool::new(d.auto_threshold),
            knee_bits: AtomicU32::new((d.knee_db as f32).to_bits()),
            attack_bits: AtomicU32::new((d.attack_ms as f32).to_bits()),
            release_bits: AtomicU32::new((d.release_ms as f32).to_bits()),
            use_external_sidechain: AtomicBool::new(d.use_external_sidechain),
        }
    }

    fn store(&self, p: &DynamicEqNodeParams) {
        self.enabled.store(p.enabled, Ordering::Relaxed);
        self.solo.store(p.solo, Ordering::Relaxed);
        self.shape_tag
            .store(dsp_shape_to_u8(p.shape), Ordering::Relaxed);
        self.channel_tag
            .store(dsp_channel_to_u8(p.channel_mode), Ordering::Relaxed);
        self.freq_bits
            .store((p.freq_hz as f32).to_bits(), Ordering::Relaxed);
        self.static_gain_bits
            .store((p.static_gain_db as f32).to_bits(), Ordering::Relaxed);
        self.q_bits.store((p.q as f32).to_bits(), Ordering::Relaxed);
        self.dynamic_enabled
            .store(p.dynamic_enabled, Ordering::Relaxed);
        self.dynamic_range_bits
            .store((p.dynamic_range_db as f32).to_bits(), Ordering::Relaxed);
        self.threshold_bits
            .store((p.threshold_db as f32).to_bits(), Ordering::Relaxed);
        self.auto_threshold
            .store(p.auto_threshold, Ordering::Relaxed);
        self.knee_bits
            .store((p.knee_db as f32).to_bits(), Ordering::Relaxed);
        self.attack_bits
            .store((p.attack_ms as f32).to_bits(), Ordering::Relaxed);
        self.release_bits
            .store((p.release_ms as f32).to_bits(), Ordering::Relaxed);
        self.use_external_sidechain
            .store(p.use_external_sidechain, Ordering::Relaxed);
    }

    fn load(&self) -> DynamicEqNodeParams {
        DynamicEqNodeParams {
            enabled: self.enabled.load(Ordering::Relaxed),
            solo: self.solo.load(Ordering::Relaxed),
            shape: dsp_shape_from_u8(self.shape_tag.load(Ordering::Relaxed)),
            channel_mode: dsp_channel_from_u8(self.channel_tag.load(Ordering::Relaxed)),
            freq_hz: f64::from(f32::from_bits(self.freq_bits.load(Ordering::Relaxed))),
            static_gain_db: f64::from(f32::from_bits(
                self.static_gain_bits.load(Ordering::Relaxed),
            )),
            q: f64::from(f32::from_bits(self.q_bits.load(Ordering::Relaxed))),
            dynamic_enabled: self.dynamic_enabled.load(Ordering::Relaxed),
            dynamic_range_db: f64::from(f32::from_bits(
                self.dynamic_range_bits.load(Ordering::Relaxed),
            )),
            threshold_db: f64::from(f32::from_bits(self.threshold_bits.load(Ordering::Relaxed))),
            auto_threshold: self.auto_threshold.load(Ordering::Relaxed),
            knee_db: f64::from(f32::from_bits(self.knee_bits.load(Ordering::Relaxed))),
            attack_ms: f64::from(f32::from_bits(self.attack_bits.load(Ordering::Relaxed))),
            release_ms: f64::from(f32::from_bits(self.release_bits.load(Ordering::Relaxed))),
            use_external_sidechain: self.use_external_sidechain.load(Ordering::Relaxed),
        }
    }
}

struct AtomicTransientBandSlot {
    enabled: AtomicBool,
    solo: AtomicBool,
    mute: AtomicBool,
    transient_gain_bits: AtomicU32,
    sustain_gain_bits: AtomicU32,
    sensitivity_bits: AtomicU32,
    fast_attack_bits: AtomicU32,
    slow_release_bits: AtomicU32,
}

impl AtomicTransientBandSlot {
    fn new() -> Self {
        let d = TransientBandParams::default();
        Self {
            enabled: AtomicBool::new(d.enabled),
            solo: AtomicBool::new(d.solo),
            mute: AtomicBool::new(d.mute),
            transient_gain_bits: AtomicU32::new((d.transient_gain_db as f32).to_bits()),
            sustain_gain_bits: AtomicU32::new((d.sustain_gain_db as f32).to_bits()),
            sensitivity_bits: AtomicU32::new((d.sensitivity as f32).to_bits()),
            fast_attack_bits: AtomicU32::new((d.fast_attack_ms as f32).to_bits()),
            slow_release_bits: AtomicU32::new((d.slow_release_ms as f32).to_bits()),
        }
    }

    fn store(&self, b: &TransientBandParams) {
        self.enabled.store(b.enabled, Ordering::Relaxed);
        self.solo.store(b.solo, Ordering::Relaxed);
        self.mute.store(b.mute, Ordering::Relaxed);
        self.transient_gain_bits
            .store((b.transient_gain_db as f32).to_bits(), Ordering::Relaxed);
        self.sustain_gain_bits
            .store((b.sustain_gain_db as f32).to_bits(), Ordering::Relaxed);
        self.sensitivity_bits
            .store((b.sensitivity as f32).to_bits(), Ordering::Relaxed);
        self.fast_attack_bits
            .store((b.fast_attack_ms as f32).to_bits(), Ordering::Relaxed);
        self.slow_release_bits
            .store((b.slow_release_ms as f32).to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> TransientBandParams {
        TransientBandParams {
            enabled: self.enabled.load(Ordering::Relaxed),
            solo: self.solo.load(Ordering::Relaxed),
            mute: self.mute.load(Ordering::Relaxed),
            transient_gain_db: f64::from(f32::from_bits(
                self.transient_gain_bits.load(Ordering::Relaxed),
            )),
            sustain_gain_db: f64::from(f32::from_bits(
                self.sustain_gain_bits.load(Ordering::Relaxed),
            )),
            sensitivity: f64::from(f32::from_bits(
                self.sensitivity_bits.load(Ordering::Relaxed),
            )),
            fast_attack_ms: f64::from(f32::from_bits(
                self.fast_attack_bits.load(Ordering::Relaxed),
            )),
            slow_release_ms: f64::from(f32::from_bits(
                self.slow_release_bits.load(Ordering::Relaxed),
            )),
        }
    }
}

struct AtomicSlotParams {
    eq_nodes: [AtomicEqNodeSlot; SPECDYN_MAX_EQ_NODES],
    resonance_enabled: AtomicBool,
    resonance_hard: AtomicBool,
    resonance_depth_bits: AtomicU32,
    resonance_sharpness_bits: AtomicU32,
    resonance_selectivity_bits: AtomicU32,
    resonance_attack_bits: AtomicU32,
    resonance_release_bits: AtomicU32,
    resonance_stereo_link_bits: AtomicU32,
    resonance_low_cut_bits: AtomicU32,
    resonance_high_cut_bits: AtomicU32,
    resonance_ext_sc: AtomicBool,
    resonance_wet_bits: AtomicU32,
    transient_enabled: AtomicBool,
    crossover_bits: [AtomicU32; SPECDYN_TRANSIENT_BANDS - 1],
    transient_bands: [AtomicTransientBandSlot; SPECDYN_TRANSIENT_BANDS],
    transient_wet_bits: AtomicU32,
    sc_hpf_bits: AtomicU32,
    sc_lpf_bits: AtomicU32,
    output_trim_bits: AtomicU32,
}

impl AtomicSlotParams {
    fn new() -> Self {
        let d = SpectralDynamicsSlotParams::default();
        Self {
            eq_nodes: core::array::from_fn(|_| AtomicEqNodeSlot::new()),
            resonance_enabled: AtomicBool::new(d.resonance.enabled),
            resonance_hard: AtomicBool::new(matches!(
                d.resonance.character,
                DspResonanceMode::Hard
            )),
            resonance_depth_bits: AtomicU32::new((d.resonance.depth as f32).to_bits()),
            resonance_sharpness_bits: AtomicU32::new((d.resonance.sharpness as f32).to_bits()),
            resonance_selectivity_bits: AtomicU32::new((d.resonance.selectivity as f32).to_bits()),
            resonance_attack_bits: AtomicU32::new((d.resonance.attack_ms as f32).to_bits()),
            resonance_release_bits: AtomicU32::new((d.resonance.release_ms as f32).to_bits()),
            resonance_stereo_link_bits: AtomicU32::new((d.resonance.stereo_link as f32).to_bits()),
            resonance_low_cut_bits: AtomicU32::new((d.resonance.low_cut_hz as f32).to_bits()),
            resonance_high_cut_bits: AtomicU32::new((d.resonance.high_cut_hz as f32).to_bits()),
            resonance_ext_sc: AtomicBool::new(d.resonance.use_external_sidechain),
            resonance_wet_bits: AtomicU32::new((d.resonance.wet_mix as f32).to_bits()),
            transient_enabled: AtomicBool::new(d.transient.enabled),
            crossover_bits: core::array::from_fn(|i| {
                AtomicU32::new((d.transient.crossover_hz[i] as f32).to_bits())
            }),
            transient_bands: core::array::from_fn(|_| AtomicTransientBandSlot::new()),
            transient_wet_bits: AtomicU32::new((d.transient.wet_mix as f32).to_bits()),
            sc_hpf_bits: AtomicU32::new((d.sidechain_hpf_hz as f32).to_bits()),
            sc_lpf_bits: AtomicU32::new((d.sidechain_lpf_hz as f32).to_bits()),
            output_trim_bits: AtomicU32::new((d.output_trim_db as f32).to_bits()),
        }
    }

    fn store(&self, s: &SpectralDynamicsSlotParams) {
        for i in 0..SPECDYN_MAX_EQ_NODES {
            self.eq_nodes[i].store(&s.eq_nodes[i]);
        }
        self.resonance_enabled
            .store(s.resonance.enabled, Ordering::Relaxed);
        self.resonance_hard.store(
            matches!(s.resonance.character, DspResonanceMode::Hard),
            Ordering::Relaxed,
        );
        self.resonance_depth_bits
            .store((s.resonance.depth as f32).to_bits(), Ordering::Relaxed);
        self.resonance_sharpness_bits
            .store((s.resonance.sharpness as f32).to_bits(), Ordering::Relaxed);
        self.resonance_selectivity_bits.store(
            (s.resonance.selectivity as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.resonance_attack_bits
            .store((s.resonance.attack_ms as f32).to_bits(), Ordering::Relaxed);
        self.resonance_release_bits
            .store((s.resonance.release_ms as f32).to_bits(), Ordering::Relaxed);
        self.resonance_stereo_link_bits.store(
            (s.resonance.stereo_link as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.resonance_low_cut_bits
            .store((s.resonance.low_cut_hz as f32).to_bits(), Ordering::Relaxed);
        self.resonance_high_cut_bits.store(
            (s.resonance.high_cut_hz as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.resonance_ext_sc
            .store(s.resonance.use_external_sidechain, Ordering::Relaxed);
        self.resonance_wet_bits
            .store((s.resonance.wet_mix as f32).to_bits(), Ordering::Relaxed);
        self.transient_enabled
            .store(s.transient.enabled, Ordering::Relaxed);
        for i in 0..(SPECDYN_TRANSIENT_BANDS - 1) {
            self.crossover_bits[i].store(
                (s.transient.crossover_hz[i] as f32).to_bits(),
                Ordering::Relaxed,
            );
        }
        for i in 0..SPECDYN_TRANSIENT_BANDS {
            self.transient_bands[i].store(&s.transient.bands[i]);
        }
        self.transient_wet_bits
            .store((s.transient.wet_mix as f32).to_bits(), Ordering::Relaxed);
        self.sc_hpf_bits
            .store((s.sidechain_hpf_hz as f32).to_bits(), Ordering::Relaxed);
        self.sc_lpf_bits
            .store((s.sidechain_lpf_hz as f32).to_bits(), Ordering::Relaxed);
        self.output_trim_bits
            .store((s.output_trim_db as f32).to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> SpectralDynamicsSlotParams {
        let eq_nodes = core::array::from_fn(|i| self.eq_nodes[i].load());
        let resonance = SpectralResonanceParams {
            enabled: self.resonance_enabled.load(Ordering::Relaxed),
            character: if self.resonance_hard.load(Ordering::Relaxed) {
                DspResonanceMode::Hard
            } else {
                DspResonanceMode::Soft
            },
            depth: f64::from(f32::from_bits(
                self.resonance_depth_bits.load(Ordering::Relaxed),
            )),
            sharpness: f64::from(f32::from_bits(
                self.resonance_sharpness_bits.load(Ordering::Relaxed),
            )),
            selectivity: f64::from(f32::from_bits(
                self.resonance_selectivity_bits.load(Ordering::Relaxed),
            )),
            attack_ms: f64::from(f32::from_bits(
                self.resonance_attack_bits.load(Ordering::Relaxed),
            )),
            release_ms: f64::from(f32::from_bits(
                self.resonance_release_bits.load(Ordering::Relaxed),
            )),
            stereo_link: f64::from(f32::from_bits(
                self.resonance_stereo_link_bits.load(Ordering::Relaxed),
            )),
            low_cut_hz: f64::from(f32::from_bits(
                self.resonance_low_cut_bits.load(Ordering::Relaxed),
            )),
            high_cut_hz: f64::from(f32::from_bits(
                self.resonance_high_cut_bits.load(Ordering::Relaxed),
            )),
            weight_nodes: [ResonanceWeightNodeParams::default();
                SPECDYN_MAX_RESONANCE_WEIGHT_NODES],
            use_external_sidechain: self.resonance_ext_sc.load(Ordering::Relaxed),
            wet_mix: f64::from(f32::from_bits(
                self.resonance_wet_bits.load(Ordering::Relaxed),
            )),
        };
        let transient = MultibandTransientParams {
            enabled: self.transient_enabled.load(Ordering::Relaxed),
            crossover_hz: core::array::from_fn(|i| {
                f64::from(f32::from_bits(
                    self.crossover_bits[i].load(Ordering::Relaxed),
                ))
            }),
            bands: core::array::from_fn(|i| self.transient_bands[i].load()),
            wet_mix: f64::from(f32::from_bits(
                self.transient_wet_bits.load(Ordering::Relaxed),
            )),
        };
        SpectralDynamicsSlotParams {
            eq_nodes,
            resonance,
            transient,
            sidechain_hpf_hz: f64::from(f32::from_bits(self.sc_hpf_bits.load(Ordering::Relaxed))),
            sidechain_lpf_hz: f64::from(f32::from_bits(self.sc_lpf_bits.load(Ordering::Relaxed))),
            output_trim_db: f64::from(f32::from_bits(
                self.output_trim_bits.load(Ordering::Relaxed),
            )),
        }
    }
}

struct AtomicTelemetrySlot {
    main_spectrum_bits: [AtomicU32; SPECDYN_TELEMETRY_BINS],
    sidechain_spectrum_bits: [AtomicU32; SPECDYN_TELEMETRY_BINS],
    resonance_reduction_bits: [AtomicU32; SPECDYN_TELEMETRY_BINS],
    eq_node_dyn_gain_bits: [AtomicU32; SPECDYN_MAX_EQ_NODES],
    transient_activity_bits: [AtomicU32; SPECDYN_TRANSIENT_BANDS],
    sustain_activity_bits: [AtomicU32; SPECDYN_TRANSIENT_BANDS],
    auto_gain_comp_bits: AtomicU32,
    latency_samples: AtomicU32,
    peak_out_bits: AtomicU32,
}

impl AtomicTelemetrySlot {
    fn new() -> Self {
        let d = SpectralDynamicsTelemetrySnapshot::default();
        Self {
            main_spectrum_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.main_spectrum_db[i].to_bits())
            }),
            sidechain_spectrum_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.sidechain_spectrum_db[i].to_bits())
            }),
            resonance_reduction_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.resonance_reduction_db[i].to_bits())
            }),
            eq_node_dyn_gain_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.eq_node_dynamic_gain_db[i].to_bits())
            }),
            transient_activity_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.transient_activity_db[i].to_bits())
            }),
            sustain_activity_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.sustain_activity_db[i].to_bits())
            }),
            auto_gain_comp_bits: AtomicU32::new(d.auto_gain_comp_db.to_bits()),
            latency_samples: AtomicU32::new(SPECDYN_FFT_SIZE as u32),
            peak_out_bits: AtomicU32::new(d.peak_out_dbfs.to_bits()),
        }
    }

    fn store(&self, frame: &SpectralDynamicsTelemetrySnapshot) {
        for i in 0..SPECDYN_TELEMETRY_BINS {
            self.main_spectrum_bits[i]
                .store(frame.main_spectrum_db[i].to_bits(), Ordering::Relaxed);
            self.sidechain_spectrum_bits[i]
                .store(frame.sidechain_spectrum_db[i].to_bits(), Ordering::Relaxed);
            self.resonance_reduction_bits[i]
                .store(frame.resonance_reduction_db[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..SPECDYN_MAX_EQ_NODES {
            self.eq_node_dyn_gain_bits[i].store(
                frame.eq_node_dynamic_gain_db[i].to_bits(),
                Ordering::Relaxed,
            );
        }
        for i in 0..SPECDYN_TRANSIENT_BANDS {
            self.transient_activity_bits[i]
                .store(frame.transient_activity_db[i].to_bits(), Ordering::Relaxed);
            self.sustain_activity_bits[i]
                .store(frame.sustain_activity_db[i].to_bits(), Ordering::Relaxed);
        }
        self.auto_gain_comp_bits
            .store(frame.auto_gain_comp_db.to_bits(), Ordering::Relaxed);
        self.latency_samples
            .store(frame.total_latency_samples as u32, Ordering::Relaxed);
        self.peak_out_bits
            .store(frame.peak_out_dbfs.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> SpectralDynamicsTelemetrySnapshot {
        SpectralDynamicsTelemetrySnapshot {
            main_spectrum_db: core::array::from_fn(|i| {
                f32::from_bits(self.main_spectrum_bits[i].load(Ordering::Relaxed))
            }),
            sidechain_spectrum_db: core::array::from_fn(|i| {
                f32::from_bits(self.sidechain_spectrum_bits[i].load(Ordering::Relaxed))
            }),
            resonance_reduction_db: core::array::from_fn(|i| {
                f32::from_bits(self.resonance_reduction_bits[i].load(Ordering::Relaxed))
            }),
            eq_node_dynamic_gain_db: core::array::from_fn(|i| {
                f32::from_bits(self.eq_node_dyn_gain_bits[i].load(Ordering::Relaxed))
            }),
            transient_activity_db: core::array::from_fn(|i| {
                f32::from_bits(self.transient_activity_bits[i].load(Ordering::Relaxed))
            }),
            sustain_activity_db: core::array::from_fn(|i| {
                f32::from_bits(self.sustain_activity_bits[i].load(Ordering::Relaxed))
            }),
            auto_gain_comp_db: f32::from_bits(self.auto_gain_comp_bits.load(Ordering::Relaxed)),
            total_latency_samples: self.latency_samples.load(Ordering::Relaxed) as usize,
            peak_out_dbfs: f32::from_bits(self.peak_out_bits.load(Ordering::Relaxed)),
        }
    }
}

pub struct SpectralDynamicsLockFreeBridge {
    param_generation: AtomicU64,
    applied_generation: AtomicU64,
    slot_a: AtomicSlotParams,
    slot_b: AtomicSlotParams,
    use_slot_b: AtomicBool,
    auto_gain_match: AtomicBool,
    bypass: AtomicBool,
    listen_mode_tag: AtomicU8,
    telemetry_active_slot: AtomicU8,
    telemetry_generation: AtomicU64,
    telemetry_slots: [AtomicTelemetrySlot; 2],
}

impl Default for SpectralDynamicsLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl SpectralDynamicsLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            param_generation: AtomicU64::new(0),
            applied_generation: AtomicU64::new(0),
            slot_a: AtomicSlotParams::new(),
            slot_b: AtomicSlotParams::new(),
            use_slot_b: AtomicBool::new(false),
            auto_gain_match: AtomicBool::new(false),
            bypass: AtomicBool::new(false),
            listen_mode_tag: AtomicU8::new(0),
            telemetry_active_slot: AtomicU8::new(0),
            telemetry_generation: AtomicU64::new(0),
            telemetry_slots: [AtomicTelemetrySlot::new(), AtomicTelemetrySlot::new()],
        }
    }

    pub fn publish_params(&self, params: &SpectralDynamicsDspParams) -> u64 {
        self.slot_a.store(&params.slot_a);
        self.slot_b.store(&params.slot_b);
        self.use_slot_b.store(params.use_slot_b, Ordering::Relaxed);
        self.auto_gain_match
            .store(params.auto_gain_match, Ordering::Relaxed);
        self.bypass.store(params.bypass, Ordering::Relaxed);
        self.listen_mode_tag
            .store(dsp_listen_mode_to_u8(params.listen_mode), Ordering::Relaxed);
        self.param_generation
            .fetch_add(1, Ordering::Release)
            .saturating_add(1)
    }

    pub fn publish_studio_state(&self, state: &SpectralDynamicsStudioState) -> u64 {
        let params = build_dsp_params_from_studio_state(state);
        self.publish_params(&params)
    }

    pub fn apply_pending_params_rt(&self, dsp: &mut SpectralDynamicsStudioDsp) -> bool {
        let target_gen = self.param_generation.load(Ordering::Acquire);
        let applied_gen = self.applied_generation.load(Ordering::Relaxed);
        if target_gen == applied_gen {
            return false;
        }
        let params = SpectralDynamicsDspParams {
            slot_a: self.slot_a.load(),
            slot_b: self.slot_b.load(),
            use_slot_b: self.use_slot_b.load(Ordering::Relaxed),
            auto_gain_match: self.auto_gain_match.load(Ordering::Relaxed),
            bypass: self.bypass.load(Ordering::Relaxed),
            listen_mode: dsp_listen_mode_from_u8(self.listen_mode_tag.load(Ordering::Relaxed)),
        };
        if dsp.set_params(&params).is_ok() {
            self.applied_generation.store(target_gen, Ordering::Release);
            true
        } else {
            false
        }
    }

    pub fn push_dsp_telemetry_rt(&self, frame: &SpectralDynamicsTelemetrySnapshot) {
        let current = self.telemetry_active_slot.load(Ordering::Relaxed) & 1;
        let next = current ^ 1;
        self.telemetry_slots[usize::from(next)].store(frame);
        self.telemetry_active_slot.store(next, Ordering::Release);
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> SpectralDynamicsTelemetrySnapshot {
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

pub fn sync_views_from_studio_state(
    studio: &SpectralDynamicsStudioState,
    report: Option<&MaskingDiagnosisReport>,
    eq_ui: &mut SpectralEqResonanceUiState,
    rack_ui: &mut TransientShaperRackUiState,
) {
    let slot = studio.active_slot_state();
    let prev_selected = eq_ui.selected_node().map(|n| n.node_id);

    eq_ui.eq_nodes.clear();
    for (idx, node) in slot.eq_nodes.iter().take(MAX_DYNAMIC_EQ_NODES).enumerate() {
        let selected = match prev_selected {
            Some(sel) => sel == node.node_id,
            None => idx == 0,
        };
        eq_ui.eq_nodes.push(EqNodeDisplayVm {
            node_id: node.node_id,
            enabled: node.enabled,
            solo: node.solo,
            selected,
            freq_hz: node.freq_hz as f32,
            static_gain_db: node.static_gain_db as f32,
            live_dynamic_offset_db: 0.0,
            dynamic_range_db: node.dynamic_range_db as f32,
            channel_label_zh: core_channel_label_zh(node.channel_mode),
        });
    }

    eq_ui.resonance_enabled = slot.resonance.enabled;
    eq_ui.resonance_soft_mode = matches!(slot.resonance.character, CoreResonanceMode::Soft);
    eq_ui.resonance_depth_norm = (slot.resonance.depth as f32 / 10.0).clamp(0.0, 1.0);
    eq_ui.resonance_sharpness_norm = (slot.resonance.sharpness as f32 / 10.0).clamp(0.0, 1.0);
    eq_ui.resonance_selectivity_norm = (slot.resonance.selectivity as f32 / 10.0).clamp(0.0, 1.0);
    eq_ui.recompute_curves_from_nodes();

    rack_ui.shaper_enabled = slot.transient.enabled;
    for i in 0..3 {
        rack_ui.crossover_hz[i] = slot.transient.crossover_hz[i] as f32;
    }
    for i in 0..TRANSIENT_BAND_COUNT {
        rack_ui.bands[i].enabled = slot.transient.bands[i].enabled;
        rack_ui.bands[i].solo = slot.transient.bands[i].solo;
        rack_ui.bands[i].mute = slot.transient.bands[i].mute;
        rack_ui.bands[i].transient_gain_db = slot.transient.bands[i].transient_gain_db as f32;
        rack_ui.bands[i].sustain_gain_db = slot.transient.bands[i].sustain_gain_db as f32;
        rack_ui.bands[i].sensitivity_norm = slot.transient.bands[i].sensitivity as f32;
    }
    rack_ui.listen_mode_index = studio.listen_mode.tag();
    rack_ui.sidechain_hpf_hz = slot.sidechain_hpf_hz as f32;
    rack_ui.sidechain_lpf_hz = slot.sidechain_lpf_hz as f32;
    rack_ui.active_slot_b = matches!(studio.active_slot, AbComparisonSlot::SlotB);
    rack_ui.auto_gain_match = studio.auto_gain_match;
    rack_ui.bypass = studio.bypass;
    rack_ui.refresh_band_freq_labels();

    if let Some(diag) = report {
        for i in 0..COLLISION_BAND_COUNT {
            eq_ui.collision_severity[i] =
                diag.collision_bands[i].severity_norm.clamp(0.0, 1.0) as f32;
        }
        rack_ui.clarity_score_percent =
            (diag.overall_clarity_score.clamp(0.0, 100.0)).round() as u8;
        rack_ui.suggestions = diag
            .suggestions
            .iter()
            .take(MAX_SUGGESTION_CARDS)
            .map(|s| SmartSuggestionCardVm {
                suggestion_id: s.suggestion_id,
                title_zh: s.title_zh.clone(),
                summary_zh: s.rationale_zh.clone(),
                confidence_percent: (s.confidence_score.clamp(0.0, 1.0) * 100.0).round() as u8,
                applied: false,
            })
            .collect();
    }
}

pub fn feed_telemetry_to_studio_views(
    frame: &SpectralDynamicsTelemetrySnapshot,
    report: Option<&MaskingDiagnosisReport>,
    eq_ui: &mut SpectralEqResonanceUiState,
    rack_ui: &mut TransientShaperRackUiState,
) {
    for i in 0..SPECDYN_TELEMETRY_BINS {
        eq_ui.main_spectrum_db[i] = if frame.main_spectrum_db[i].is_finite() {
            frame.main_spectrum_db[i].clamp(-90.0, 0.0)
        } else {
            -90.0
        };
        eq_ui.sidechain_spectrum_db[i] = if frame.sidechain_spectrum_db[i].is_finite() {
            frame.sidechain_spectrum_db[i].clamp(-90.0, 0.0)
        } else {
            -90.0
        };
        eq_ui.resonance_reduction_db[i] = if frame.resonance_reduction_db[i].is_finite() {
            frame.resonance_reduction_db[i].clamp(-24.0, 0.0)
        } else {
            0.0
        };
    }

    for (idx, node) in eq_ui.eq_nodes.iter_mut().enumerate() {
        if idx < SPECDYN_MAX_EQ_NODES && frame.eq_node_dynamic_gain_db[idx].is_finite() {
            node.live_dynamic_offset_db = frame.eq_node_dynamic_gain_db[idx].clamp(-24.0, 24.0);
        }
    }
    eq_ui.recompute_curves_from_nodes();

    for i in 0..SPECDYN_TRANSIENT_BANDS {
        rack_ui.bands[i].live_transient_activity_db = if frame.transient_activity_db[i].is_finite()
        {
            frame.transient_activity_db[i].clamp(-24.0, 12.0)
        } else {
            0.0
        };
        rack_ui.bands[i].live_sustain_activity_db = if frame.sustain_activity_db[i].is_finite() {
            frame.sustain_activity_db[i].clamp(-24.0, 12.0)
        } else {
            0.0
        };
    }
    rack_ui.live_auto_gain_comp_db = if frame.auto_gain_comp_db.is_finite() {
        frame.auto_gain_comp_db.clamp(-12.0, 12.0)
    } else {
        0.0
    };

    if let Some(diag) = report {
        for i in 0..COLLISION_BAND_COUNT {
            eq_ui.collision_severity[i] =
                diag.collision_bands[i].severity_norm.clamp(0.0, 1.0) as f32;
        }
        rack_ui.clarity_score_percent =
            (diag.overall_clarity_score.clamp(0.0, 100.0)).round() as u8;
    }
}

pub fn dispatch_eq_ui_action_bridged(
    studio: &mut SpectralDynamicsStudioState,
    eq_ui: &mut SpectralEqResonanceUiState,
    rack_ui: &mut TransientShaperRackUiState,
    bridge: &SpectralDynamicsLockFreeBridge,
    action: SpectralEqUiAction,
    report: Option<&MaskingDiagnosisReport>,
) {
    apply_spectral_eq_action(eq_ui, &action);
    let mut resonance = studio.active_slot_state().resonance.clone();
    resonance.enabled = eq_ui.resonance_enabled;
    resonance.character = if eq_ui.resonance_soft_mode {
        CoreResonanceMode::Soft
    } else {
        CoreResonanceMode::Hard
    };
    resonance.depth = f64::from(eq_ui.resonance_depth_norm.clamp(0.0, 1.0) * 10.0);
    resonance.sharpness = f64::from(eq_ui.resonance_sharpness_norm.clamp(0.0, 1.0) * 10.0);
    resonance.selectivity = f64::from(eq_ui.resonance_selectivity_norm.clamp(0.0, 1.0) * 10.0);
    let _ = apply_studio_command(
        studio,
        SpectralDynamicsCommand::SetResonanceConfig(resonance),
    );

    if let SpectralEqUiAction::DragNode {
        node_id,
        freq_hz,
        static_gain_db,
    } = action
        && let Some(existing) = studio
            .active_slot_state()
            .eq_nodes
            .iter()
            .find(|n| n.node_id == node_id)
            .cloned()
    {
        let mut updated = existing;
        updated.freq_hz = f64::from(freq_hz).clamp(20.0, 20_000.0);
        updated.static_gain_db = f64::from(static_gain_db).clamp(-24.0, 24.0);
        let _ = apply_studio_command(studio, SpectralDynamicsCommand::UpsertEqNode(updated));
    }

    sync_views_from_studio_state(studio, report, eq_ui, rack_ui);
    bridge.publish_studio_state(studio);
}

pub fn dispatch_rack_ui_action_bridged(
    studio: &mut SpectralDynamicsStudioState,
    eq_ui: &mut SpectralEqResonanceUiState,
    rack_ui: &mut TransientShaperRackUiState,
    bridge: &SpectralDynamicsLockFreeBridge,
    action: &TransientShaperRackAction,
    report: Option<&MaskingDiagnosisReport>,
) {
    apply_transient_shaper_action(rack_ui, action);

    match action {
        TransientShaperRackAction::SwitchAbSlot(use_b) => {
            let slot = if *use_b {
                AbComparisonSlot::SlotB
            } else {
                AbComparisonSlot::SlotA
            };
            let _ = apply_studio_command(studio, SpectralDynamicsCommand::SwitchAbSlot(slot));
        }
        TransientShaperRackAction::ToggleAbSlot => {
            let slot = if rack_ui.active_slot_b {
                AbComparisonSlot::SlotB
            } else {
                AbComparisonSlot::SlotA
            };
            let _ = apply_studio_command(studio, SpectralDynamicsCommand::SwitchAbSlot(slot));
        }
        TransientShaperRackAction::CopyActiveSlotToOther => {
            let cmd = match studio.active_slot {
                AbComparisonSlot::SlotA => SpectralDynamicsCommand::CopySlotAToB,
                AbComparisonSlot::SlotB => SpectralDynamicsCommand::CopySlotBToA,
            };
            let _ = apply_studio_command(studio, cmd);
        }
        TransientShaperRackAction::ToggleAutoGainMatch => {
            let _ = apply_studio_command(
                studio,
                SpectralDynamicsCommand::SetAutoGainMatch(rack_ui.auto_gain_match),
            );
        }
        TransientShaperRackAction::ToggleBypass => {
            let _ =
                apply_studio_command(studio, SpectralDynamicsCommand::SetBypass(rack_ui.bypass));
        }
        TransientShaperRackAction::SetListenMode(_)
        | TransientShaperRackAction::CycleListenMode => {
            let _ = apply_studio_command(
                studio,
                SpectralDynamicsCommand::SetListenMode(listen_mode_from_index(
                    rack_ui.listen_mode_index,
                )),
            );
        }
        TransientShaperRackAction::ApplySuggestion(suggestion_id) => {
            if let Some(diag) = report
                && let Some(suggestion) = diag
                    .suggestions
                    .iter()
                    .find(|s| s.suggestion_id == *suggestion_id)
            {
                let _ = apply_smart_suggestion_to_studio(studio, suggestion);
            }
        }
        _ => {
            let mut transient = studio.active_slot_state().transient.clone();
            transient.enabled = rack_ui.shaper_enabled;
            for i in 0..3 {
                transient.crossover_hz[i] = f64::from(rack_ui.crossover_hz[i]);
            }
            for i in 0..TRANSIENT_BAND_COUNT {
                transient.bands[i].enabled = rack_ui.bands[i].enabled;
                transient.bands[i].solo = rack_ui.bands[i].solo;
                transient.bands[i].mute = rack_ui.bands[i].mute;
                transient.bands[i].transient_gain_db =
                    f64::from(rack_ui.bands[i].transient_gain_db);
                transient.bands[i].sustain_gain_db = f64::from(rack_ui.bands[i].sustain_gain_db);
                transient.bands[i].sensitivity =
                    f64::from(rack_ui.bands[i].sensitivity_norm).clamp(0.0, 1.0);
            }
            let _ = apply_studio_command(
                studio,
                SpectralDynamicsCommand::SetTransientConfig(transient),
            );
        }
    }

    sync_views_from_studio_state(studio, report, eq_ui, rack_ui);
    bridge.publish_studio_state(studio);
}
