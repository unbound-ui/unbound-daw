use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::granular_wavetable_model::{
    GRANMORPH_MACRO_COUNT, GRANMORPH_MAX_MOD_SLOTS, GrainWindowKind as CoreWindowKind,
    GranularMorphPatch, ModSource as CoreModSource, ModTarget as CoreModTarget,
};
use unbound_daw_core::spectral_wavetable_planner::CompiledWavetableBank;
use unbound_daw_dsp::granular_morph_dsp::{
    GRANMORPH_FORMANT_BANDS, GRANMORPH_MACRO_COUNT as DSP_MACRO_COUNT,
    GRANMORPH_MAX_GRAINS as DSP_MAX_GRAINS, GRANMORPH_MOD_SLOTS as DSP_MOD_SLOTS,
    GrainTelemetryItem, GrainWindowKind as DspWindowKind, GranMorphTelemetrySnapshot,
    GranularMorphParamBlock, GranularMorphSynthEngine, ModSlotSpec, ModSourceId, ModTargetId,
};

use crate::views::granular_mod_matrix_ui::{
    GrainWindowKind as MatrixWindowKind, GranularModMatrixAction, GranularModMatrixState,
    MACRO_COUNT, MOD_SLOT_COUNT, ModSource as MatrixModSource, ModTarget as MatrixModTarget,
    apply_granular_mod_matrix_action,
};
use crate::views::wavetable_grain_canvas_ui::{
    GrainPlayheadTelemetry, GrainWindowKindMirror, MAX_ACTIVE_GRAINS, SPECTRUM_BAND_COUNT,
    TERRAIN_SLICE_COUNT, WavetableGrainCanvasAction, WavetableGrainCanvasState,
    apply_canvas_action,
};

#[must_use]
pub fn core_window_to_dsp(kind: CoreWindowKind) -> DspWindowKind {
    match kind {
        CoreWindowKind::Hann => DspWindowKind::Hann,
        CoreWindowKind::Tukey => DspWindowKind::Tukey,
        CoreWindowKind::Blackman => DspWindowKind::Blackman,
        CoreWindowKind::Gaussian => DspWindowKind::Gaussian,
    }
}

#[must_use]
pub fn core_window_to_canvas(kind: CoreWindowKind) -> GrainWindowKindMirror {
    match kind {
        CoreWindowKind::Hann => GrainWindowKindMirror::Hann,
        CoreWindowKind::Tukey => GrainWindowKindMirror::Tukey,
        CoreWindowKind::Blackman => GrainWindowKindMirror::Blackman,
        CoreWindowKind::Gaussian => GrainWindowKindMirror::Gaussian,
    }
}

#[must_use]
pub fn canvas_window_to_core(kind: GrainWindowKindMirror) -> CoreWindowKind {
    match kind {
        GrainWindowKindMirror::Hann => CoreWindowKind::Hann,
        GrainWindowKindMirror::Tukey => CoreWindowKind::Tukey,
        GrainWindowKindMirror::Blackman => CoreWindowKind::Blackman,
        GrainWindowKindMirror::Gaussian => CoreWindowKind::Gaussian,
    }
}

#[must_use]
pub fn core_window_to_matrix(kind: CoreWindowKind) -> MatrixWindowKind {
    match kind {
        CoreWindowKind::Hann => MatrixWindowKind::Hann,
        CoreWindowKind::Tukey => MatrixWindowKind::Tukey,
        CoreWindowKind::Blackman => MatrixWindowKind::Blackman,
        CoreWindowKind::Gaussian => MatrixWindowKind::Gaussian,
    }
}

#[must_use]
pub fn matrix_window_to_core(kind: MatrixWindowKind) -> CoreWindowKind {
    match kind {
        MatrixWindowKind::Hann => CoreWindowKind::Hann,
        MatrixWindowKind::Tukey => CoreWindowKind::Tukey,
        MatrixWindowKind::Blackman => CoreWindowKind::Blackman,
        MatrixWindowKind::Gaussian => CoreWindowKind::Gaussian,
    }
}

#[must_use]
pub fn core_mod_source_to_dsp(source: CoreModSource) -> ModSourceId {
    match source {
        CoreModSource::Macro(0) => ModSourceId::Macro1,
        CoreModSource::Macro(1) => ModSourceId::Macro2,
        CoreModSource::Macro(2) => ModSourceId::Macro3,
        CoreModSource::Macro(3) => ModSourceId::Macro4,
        CoreModSource::Macro(4) => ModSourceId::Macro5,
        CoreModSource::Macro(5) => ModSourceId::Macro6,
        CoreModSource::Macro(6) => ModSourceId::Macro7,
        CoreModSource::Macro(_) => ModSourceId::Macro8,
        CoreModSource::Env1 => ModSourceId::Env1,
        CoreModSource::Env2 => ModSourceId::Env2,
        CoreModSource::Lfo1 => ModSourceId::Lfo1,
        CoreModSource::Lfo2 => ModSourceId::Lfo2,
        CoreModSource::Velocity => ModSourceId::Velocity,
        CoreModSource::Aftertouch | CoreModSource::ModWheel => ModSourceId::Aftertouch,
        CoreModSource::RandomDrift => ModSourceId::RandomDrift,
    }
}

#[must_use]
pub fn core_mod_target_to_dsp(target: CoreModTarget) -> ModTargetId {
    match target {
        CoreModTarget::WavetablePosition => ModTargetId::WavetablePos,
        CoreModTarget::GrainDensity => ModTargetId::GrainDensity,
        CoreModTarget::PositionSpray => ModTargetId::PositionSpray,
        CoreModTarget::GrainSize => ModTargetId::GrainSize,
        CoreModTarget::PitchSemitones | CoreModTarget::PitchSpray => ModTargetId::PitchOffset,
        CoreModTarget::WindowShape => ModTargetId::WindowShape,
        CoreModTarget::FormantShift | CoreModTarget::FormantScale => ModTargetId::FormantShift,
        CoreModTarget::PanSpread
        | CoreModTarget::ReverseProb
        | CoreModTarget::HarmonicTilt
        | CoreModTarget::WarpAmount => ModTargetId::PanSpread,
    }
}

#[must_use]
pub fn core_mod_source_to_matrix(source: CoreModSource) -> MatrixModSource {
    match source {
        CoreModSource::Macro(0) => MatrixModSource::Macro1,
        CoreModSource::Macro(1) => MatrixModSource::Macro2,
        CoreModSource::Macro(2) => MatrixModSource::Macro3,
        CoreModSource::Macro(3) => MatrixModSource::Macro4,
        CoreModSource::Macro(4) => MatrixModSource::Macro5,
        CoreModSource::Macro(5) => MatrixModSource::Macro6,
        CoreModSource::Macro(6) => MatrixModSource::Macro7,
        CoreModSource::Macro(_) => MatrixModSource::Macro8,
        CoreModSource::Env1 => MatrixModSource::Env1,
        CoreModSource::Env2 => MatrixModSource::Env2,
        CoreModSource::Lfo1 => MatrixModSource::Lfo1,
        CoreModSource::Lfo2 => MatrixModSource::Lfo2,
        CoreModSource::Velocity => MatrixModSource::Velocity,
        CoreModSource::Aftertouch | CoreModSource::ModWheel => MatrixModSource::Aftertouch,
        CoreModSource::RandomDrift => MatrixModSource::RandomDrift,
    }
}

#[must_use]
pub fn matrix_mod_source_to_core(source: MatrixModSource) -> CoreModSource {
    match source {
        MatrixModSource::Macro1 => CoreModSource::Macro(0),
        MatrixModSource::Macro2 => CoreModSource::Macro(1),
        MatrixModSource::Macro3 => CoreModSource::Macro(2),
        MatrixModSource::Macro4 => CoreModSource::Macro(3),
        MatrixModSource::Macro5 => CoreModSource::Macro(4),
        MatrixModSource::Macro6 => CoreModSource::Macro(5),
        MatrixModSource::Macro7 => CoreModSource::Macro(6),
        MatrixModSource::Macro8 => CoreModSource::Macro(7),
        MatrixModSource::Env1 => CoreModSource::Env1,
        MatrixModSource::Env2 => CoreModSource::Env2,
        MatrixModSource::Lfo1 => CoreModSource::Lfo1,
        MatrixModSource::Lfo2 => CoreModSource::Lfo2,
        MatrixModSource::Velocity => CoreModSource::Velocity,
        MatrixModSource::Aftertouch => CoreModSource::Aftertouch,
        MatrixModSource::RandomDrift => CoreModSource::RandomDrift,
    }
}

#[must_use]
pub fn core_mod_target_to_matrix(target: CoreModTarget) -> MatrixModTarget {
    match target {
        CoreModTarget::WavetablePosition => MatrixModTarget::WavetablePosition,
        CoreModTarget::GrainDensity => MatrixModTarget::GrainDensity,
        CoreModTarget::PositionSpray => MatrixModTarget::PositionSpray,
        CoreModTarget::GrainSize => MatrixModTarget::GrainDuration,
        CoreModTarget::PitchSemitones | CoreModTarget::PitchSpray => MatrixModTarget::PitchOffset,
        CoreModTarget::WindowShape => MatrixModTarget::WindowSlope,
        CoreModTarget::FormantShift | CoreModTarget::FormantScale => MatrixModTarget::FormantShift,
        CoreModTarget::PanSpread
        | CoreModTarget::ReverseProb
        | CoreModTarget::HarmonicTilt
        | CoreModTarget::WarpAmount => MatrixModTarget::PanSpread,
    }
}

#[must_use]
pub fn matrix_mod_target_to_core(target: MatrixModTarget) -> CoreModTarget {
    match target {
        MatrixModTarget::WavetablePosition => CoreModTarget::WavetablePosition,
        MatrixModTarget::GrainDensity => CoreModTarget::GrainDensity,
        MatrixModTarget::PositionSpray => CoreModTarget::PositionSpray,
        MatrixModTarget::GrainDuration => CoreModTarget::GrainSize,
        MatrixModTarget::PitchOffset => CoreModTarget::PitchSemitones,
        MatrixModTarget::WindowSlope => CoreModTarget::WindowShape,
        MatrixModTarget::FormantShift => CoreModTarget::FormantShift,
        MatrixModTarget::PanSpread => CoreModTarget::PanSpread,
    }
}

#[must_use]
pub fn build_dsp_param_block_from_patch(patch: &GranularMorphPatch) -> GranularMorphParamBlock {
    let clean = patch.sanitized();
    let mut macros = [0.0_f32; DSP_MACRO_COUNT];
    for (idx, knob) in clean.macro_knobs.iter().enumerate().take(DSP_MACRO_COUNT) {
        macros[idx] = knob.value as f32;
    }

    let mut mod_slots = [ModSlotSpec::default(); DSP_MOD_SLOTS];
    for (idx, slot) in clean.mod_slots.iter().enumerate().take(DSP_MOD_SLOTS) {
        let signed_depth = if slot.inverted {
            -slot.depth
        } else {
            slot.depth
        };
        mod_slots[idx] = ModSlotSpec {
            enabled: slot.enabled,
            source: core_mod_source_to_dsp(slot.source),
            target: core_mod_target_to_dsp(slot.target),
            depth: signed_depth.clamp(-1.0, 1.0) as f32,
        };
    }

    GranularMorphParamBlock {
        wavetable_pos: clean.wavetable.morph_position as f32,
        density_hz: clean.grain_cloud.density_hz as f32,
        grain_size_ms: clean.grain_cloud.grain_size_ms as f32,
        position_spray: clean.grain_cloud.position_spray as f32,
        pitch_semitones: clean.grain_cloud.pitch_semitones as f32,
        pitch_spray_cents: clean.grain_cloud.pitch_spray_cents as f32,
        pan_spread: clean.grain_cloud.pan_spread as f32,
        reverse_prob: clean.grain_cloud.reverse_prob as f32,
        window_kind: core_window_to_dsp(clean.grain_cloud.window_kind),
        window_shape: clean.grain_cloud.window_shape as f32,
        formant_enabled: clean.formant.enabled,
        formant_shift_semitones: clean.formant.shift_semitones as f32,
        formant_preserve_strength: clean.formant.preserve_strength as f32,
        energy_norm_strength: clean.grain_cloud.energy_norm as f32,
        output_gain: 0.85,
        aftertouch: 0.0,
        lfo_rates_hz: [0.6, 1.8],
        macros,
        mod_slots,
    }
}

pub fn load_compiled_bank_into_engine(
    bank: &CompiledWavetableBank,
    engine: &mut GranularMorphSynthEngine,
) {
    let count = bank.frames.len().min(bank.formant_envelopes.len());
    for idx in 0..count {
        engine.load_wavetable_frame(idx, &bank.frames[idx], &bank.formant_envelopes[idx]);
    }
}

fn dsp_window_to_u8(kind: DspWindowKind) -> u8 {
    match kind {
        DspWindowKind::Hann => 0,
        DspWindowKind::Tukey => 1,
        DspWindowKind::Blackman => 2,
        DspWindowKind::Gaussian => 3,
    }
}

fn dsp_window_from_u8(tag: u8) -> DspWindowKind {
    match tag {
        0 => DspWindowKind::Hann,
        1 => DspWindowKind::Tukey,
        2 => DspWindowKind::Blackman,
        _ => DspWindowKind::Gaussian,
    }
}

fn mod_source_id_to_u8(src: ModSourceId) -> u8 {
    match src {
        ModSourceId::None => 0,
        ModSourceId::Macro1 => 1,
        ModSourceId::Macro2 => 2,
        ModSourceId::Macro3 => 3,
        ModSourceId::Macro4 => 4,
        ModSourceId::Macro5 => 5,
        ModSourceId::Macro6 => 6,
        ModSourceId::Macro7 => 7,
        ModSourceId::Macro8 => 8,
        ModSourceId::Env1 => 9,
        ModSourceId::Env2 => 10,
        ModSourceId::Lfo1 => 11,
        ModSourceId::Lfo2 => 12,
        ModSourceId::Velocity => 13,
        ModSourceId::Aftertouch => 14,
        ModSourceId::RandomDrift => 15,
    }
}

fn mod_source_id_from_u8(tag: u8) -> ModSourceId {
    match tag {
        1 => ModSourceId::Macro1,
        2 => ModSourceId::Macro2,
        3 => ModSourceId::Macro3,
        4 => ModSourceId::Macro4,
        5 => ModSourceId::Macro5,
        6 => ModSourceId::Macro6,
        7 => ModSourceId::Macro7,
        8 => ModSourceId::Macro8,
        9 => ModSourceId::Env1,
        10 => ModSourceId::Env2,
        11 => ModSourceId::Lfo1,
        12 => ModSourceId::Lfo2,
        13 => ModSourceId::Velocity,
        14 => ModSourceId::Aftertouch,
        15 => ModSourceId::RandomDrift,
        _ => ModSourceId::None,
    }
}

fn mod_target_id_to_u8(tgt: ModTargetId) -> u8 {
    match tgt {
        ModTargetId::None => 0,
        ModTargetId::WavetablePos => 1,
        ModTargetId::GrainDensity => 2,
        ModTargetId::PositionSpray => 3,
        ModTargetId::GrainSize => 4,
        ModTargetId::PitchOffset => 5,
        ModTargetId::WindowShape => 6,
        ModTargetId::FormantShift => 7,
        ModTargetId::PanSpread => 8,
    }
}

fn mod_target_id_from_u8(tag: u8) -> ModTargetId {
    match tag {
        1 => ModTargetId::WavetablePos,
        2 => ModTargetId::GrainDensity,
        3 => ModTargetId::PositionSpray,
        4 => ModTargetId::GrainSize,
        5 => ModTargetId::PitchOffset,
        6 => ModTargetId::WindowShape,
        7 => ModTargetId::FormantShift,
        8 => ModTargetId::PanSpread,
        _ => ModTargetId::None,
    }
}

struct AtomicGrainItem {
    active: AtomicBool,
    stealing: AtomicBool,
    wavetable_pos_bits: AtomicU32,
    life_progress_bits: AtomicU32,
    window_amp_bits: AtomicU32,
    pitch_ratio_bits: AtomicU32,
    pan_bits: AtomicU32,
    reverse: AtomicBool,
}

impl AtomicGrainItem {
    fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            stealing: AtomicBool::new(false),
            wavetable_pos_bits: AtomicU32::new(0.0_f32.to_bits()),
            life_progress_bits: AtomicU32::new(0.0_f32.to_bits()),
            window_amp_bits: AtomicU32::new(0.0_f32.to_bits()),
            pitch_ratio_bits: AtomicU32::new(1.0_f32.to_bits()),
            pan_bits: AtomicU32::new(0.0_f32.to_bits()),
            reverse: AtomicBool::new(false),
        }
    }

    fn store(&self, item: &GrainTelemetryItem) {
        self.active.store(item.active, Ordering::Relaxed);
        self.stealing.store(item.stealing, Ordering::Relaxed);
        self.wavetable_pos_bits
            .store(item.wavetable_pos.to_bits(), Ordering::Relaxed);
        self.life_progress_bits
            .store(item.life_progress.to_bits(), Ordering::Relaxed);
        self.window_amp_bits
            .store(item.window_amp.to_bits(), Ordering::Relaxed);
        self.pitch_ratio_bits
            .store(item.pitch_ratio.to_bits(), Ordering::Relaxed);
        self.pan_bits.store(item.pan.to_bits(), Ordering::Relaxed);
        self.reverse.store(item.reverse, Ordering::Relaxed);
    }

    fn load(&self) -> GrainTelemetryItem {
        GrainTelemetryItem {
            active: self.active.load(Ordering::Relaxed),
            stealing: self.stealing.load(Ordering::Relaxed),
            wavetable_pos: f32::from_bits(self.wavetable_pos_bits.load(Ordering::Relaxed)),
            life_progress: f32::from_bits(self.life_progress_bits.load(Ordering::Relaxed)),
            window_amp: f32::from_bits(self.window_amp_bits.load(Ordering::Relaxed)),
            pitch_ratio: f32::from_bits(self.pitch_ratio_bits.load(Ordering::Relaxed)),
            pan: f32::from_bits(self.pan_bits.load(Ordering::Relaxed)),
            reverse: self.reverse.load(Ordering::Relaxed),
        }
    }
}

struct AtomicTelemetrySlot {
    grains: [AtomicGrainItem; DSP_MAX_GRAINS],
    current_frame_idx_bits: AtomicU32,
    spectrum_bands_bits: [AtomicU32; GRANMORPH_FORMANT_BANDS],
    active_grain_count: AtomicU8,
    norm_gain_bits: AtomicU32,
    mod_slot_readings_bits: [AtomicU32; DSP_MOD_SLOTS],
}

impl AtomicTelemetrySlot {
    fn new() -> Self {
        Self {
            grains: core::array::from_fn(|_| AtomicGrainItem::new()),
            current_frame_idx_bits: AtomicU32::new(0.0_f32.to_bits()),
            spectrum_bands_bits: core::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            active_grain_count: AtomicU8::new(0),
            norm_gain_bits: AtomicU32::new(1.0_f32.to_bits()),
            mod_slot_readings_bits: core::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
        }
    }

    fn store(&self, snap: &GranMorphTelemetrySnapshot) {
        for i in 0..DSP_MAX_GRAINS {
            self.grains[i].store(&snap.grains[i]);
        }
        self.current_frame_idx_bits
            .store(snap.current_frame_idx.to_bits(), Ordering::Relaxed);
        for i in 0..GRANMORPH_FORMANT_BANDS {
            self.spectrum_bands_bits[i].store(snap.spectrum_bands[i].to_bits(), Ordering::Relaxed);
        }
        self.active_grain_count
            .store(snap.active_grain_count, Ordering::Relaxed);
        self.norm_gain_bits
            .store(snap.norm_gain.to_bits(), Ordering::Relaxed);
        for i in 0..DSP_MOD_SLOTS {
            self.mod_slot_readings_bits[i]
                .store(snap.mod_slot_readings[i].to_bits(), Ordering::Relaxed);
        }
    }

    fn load(&self) -> GranMorphTelemetrySnapshot {
        let grains = core::array::from_fn(|i| self.grains[i].load());
        let spectrum_bands = core::array::from_fn(|i| {
            f32::from_bits(self.spectrum_bands_bits[i].load(Ordering::Relaxed))
        });
        let mod_slot_readings = core::array::from_fn(|i| {
            f32::from_bits(self.mod_slot_readings_bits[i].load(Ordering::Relaxed))
        });
        GranMorphTelemetrySnapshot {
            grains,
            current_frame_idx: f32::from_bits(self.current_frame_idx_bits.load(Ordering::Relaxed)),
            spectrum_bands,
            active_grain_count: self.active_grain_count.load(Ordering::Relaxed),
            norm_gain: f32::from_bits(self.norm_gain_bits.load(Ordering::Relaxed)),
            mod_slot_readings,
        }
    }
}

struct AtomicModSlot {
    enabled: AtomicBool,
    source_tag: AtomicU8,
    target_tag: AtomicU8,
    depth_bits: AtomicU32,
}

impl AtomicModSlot {
    fn new(spec: ModSlotSpec) -> Self {
        Self {
            enabled: AtomicBool::new(spec.enabled),
            source_tag: AtomicU8::new(mod_source_id_to_u8(spec.source)),
            target_tag: AtomicU8::new(mod_target_id_to_u8(spec.target)),
            depth_bits: AtomicU32::new(spec.depth.to_bits()),
        }
    }

    fn store(&self, spec: ModSlotSpec) {
        self.enabled.store(spec.enabled, Ordering::Relaxed);
        self.source_tag
            .store(mod_source_id_to_u8(spec.source), Ordering::Relaxed);
        self.target_tag
            .store(mod_target_id_to_u8(spec.target), Ordering::Relaxed);
        self.depth_bits
            .store(spec.depth.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> ModSlotSpec {
        ModSlotSpec {
            enabled: self.enabled.load(Ordering::Relaxed),
            source: mod_source_id_from_u8(self.source_tag.load(Ordering::Relaxed)),
            target: mod_target_id_from_u8(self.target_tag.load(Ordering::Relaxed)),
            depth: f32::from_bits(self.depth_bits.load(Ordering::Relaxed)),
        }
    }
}

pub struct GranularMorphLockFreeBridge {
    param_generation: AtomicU64,
    applied_generation: AtomicU64,
    wavetable_pos_bits: AtomicU32,
    density_hz_bits: AtomicU32,
    grain_size_ms_bits: AtomicU32,
    position_spray_bits: AtomicU32,
    pitch_semitones_bits: AtomicU32,
    pitch_spray_cents_bits: AtomicU32,
    pan_spread_bits: AtomicU32,
    reverse_prob_bits: AtomicU32,
    window_kind_tag: AtomicU8,
    window_shape_bits: AtomicU32,
    formant_enabled: AtomicBool,
    formant_shift_bits: AtomicU32,
    formant_preserve_bits: AtomicU32,
    energy_norm_bits: AtomicU32,
    output_gain_bits: AtomicU32,
    aftertouch_bits: AtomicU32,
    lfo_rate_0_bits: AtomicU32,
    lfo_rate_1_bits: AtomicU32,
    macros_bits: [AtomicU32; DSP_MACRO_COUNT],
    mod_slots: [AtomicModSlot; DSP_MOD_SLOTS],
    telemetry_active_slot: AtomicU8,
    telemetry_generation: AtomicU64,
    telemetry_slots: [AtomicTelemetrySlot; 2],
}

impl Default for GranularMorphLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl GranularMorphLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let p = GranularMorphParamBlock::default();
        Self {
            param_generation: AtomicU64::new(0),
            applied_generation: AtomicU64::new(0),
            wavetable_pos_bits: AtomicU32::new(p.wavetable_pos.to_bits()),
            density_hz_bits: AtomicU32::new(p.density_hz.to_bits()),
            grain_size_ms_bits: AtomicU32::new(p.grain_size_ms.to_bits()),
            position_spray_bits: AtomicU32::new(p.position_spray.to_bits()),
            pitch_semitones_bits: AtomicU32::new(p.pitch_semitones.to_bits()),
            pitch_spray_cents_bits: AtomicU32::new(p.pitch_spray_cents.to_bits()),
            pan_spread_bits: AtomicU32::new(p.pan_spread.to_bits()),
            reverse_prob_bits: AtomicU32::new(p.reverse_prob.to_bits()),
            window_kind_tag: AtomicU8::new(dsp_window_to_u8(p.window_kind)),
            window_shape_bits: AtomicU32::new(p.window_shape.to_bits()),
            formant_enabled: AtomicBool::new(p.formant_enabled),
            formant_shift_bits: AtomicU32::new(p.formant_shift_semitones.to_bits()),
            formant_preserve_bits: AtomicU32::new(p.formant_preserve_strength.to_bits()),
            energy_norm_bits: AtomicU32::new(p.energy_norm_strength.to_bits()),
            output_gain_bits: AtomicU32::new(p.output_gain.to_bits()),
            aftertouch_bits: AtomicU32::new(p.aftertouch.to_bits()),
            lfo_rate_0_bits: AtomicU32::new(p.lfo_rates_hz[0].to_bits()),
            lfo_rate_1_bits: AtomicU32::new(p.lfo_rates_hz[1].to_bits()),
            macros_bits: core::array::from_fn(|i| AtomicU32::new(p.macros[i].to_bits())),
            mod_slots: core::array::from_fn(|i| AtomicModSlot::new(p.mod_slots[i])),
            telemetry_active_slot: AtomicU8::new(0),
            telemetry_generation: AtomicU64::new(0),
            telemetry_slots: [AtomicTelemetrySlot::new(), AtomicTelemetrySlot::new()],
        }
    }

    pub fn publish_param_block(&self, block: &GranularMorphParamBlock) -> u64 {
        self.wavetable_pos_bits
            .store(block.wavetable_pos.to_bits(), Ordering::Relaxed);
        self.density_hz_bits
            .store(block.density_hz.to_bits(), Ordering::Relaxed);
        self.grain_size_ms_bits
            .store(block.grain_size_ms.to_bits(), Ordering::Relaxed);
        self.position_spray_bits
            .store(block.position_spray.to_bits(), Ordering::Relaxed);
        self.pitch_semitones_bits
            .store(block.pitch_semitones.to_bits(), Ordering::Relaxed);
        self.pitch_spray_cents_bits
            .store(block.pitch_spray_cents.to_bits(), Ordering::Relaxed);
        self.pan_spread_bits
            .store(block.pan_spread.to_bits(), Ordering::Relaxed);
        self.reverse_prob_bits
            .store(block.reverse_prob.to_bits(), Ordering::Relaxed);
        self.window_kind_tag
            .store(dsp_window_to_u8(block.window_kind), Ordering::Relaxed);
        self.window_shape_bits
            .store(block.window_shape.to_bits(), Ordering::Relaxed);
        self.formant_enabled
            .store(block.formant_enabled, Ordering::Relaxed);
        self.formant_shift_bits
            .store(block.formant_shift_semitones.to_bits(), Ordering::Relaxed);
        self.formant_preserve_bits
            .store(block.formant_preserve_strength.to_bits(), Ordering::Relaxed);
        self.energy_norm_bits
            .store(block.energy_norm_strength.to_bits(), Ordering::Relaxed);
        self.output_gain_bits
            .store(block.output_gain.to_bits(), Ordering::Relaxed);
        self.aftertouch_bits
            .store(block.aftertouch.to_bits(), Ordering::Relaxed);
        self.lfo_rate_0_bits
            .store(block.lfo_rates_hz[0].to_bits(), Ordering::Relaxed);
        self.lfo_rate_1_bits
            .store(block.lfo_rates_hz[1].to_bits(), Ordering::Relaxed);
        for i in 0..DSP_MACRO_COUNT {
            self.macros_bits[i].store(block.macros[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..DSP_MOD_SLOTS {
            self.mod_slots[i].store(block.mod_slots[i]);
        }
        self.param_generation
            .fetch_add(1, Ordering::Release)
            .saturating_add(1)
    }

    pub fn publish_patch(&self, patch: &GranularMorphPatch) -> u64 {
        let block = build_dsp_param_block_from_patch(patch);
        self.publish_param_block(&block)
    }

    pub fn apply_pending_params_rt(&self, dst: &mut GranularMorphParamBlock) -> bool {
        let target_gen = self.param_generation.load(Ordering::Acquire);
        let applied_gen = self.applied_generation.load(Ordering::Relaxed);
        if target_gen == applied_gen {
            return false;
        }
        dst.wavetable_pos = f32::from_bits(self.wavetable_pos_bits.load(Ordering::Relaxed));
        dst.density_hz = f32::from_bits(self.density_hz_bits.load(Ordering::Relaxed));
        dst.grain_size_ms = f32::from_bits(self.grain_size_ms_bits.load(Ordering::Relaxed));
        dst.position_spray = f32::from_bits(self.position_spray_bits.load(Ordering::Relaxed));
        dst.pitch_semitones = f32::from_bits(self.pitch_semitones_bits.load(Ordering::Relaxed));
        dst.pitch_spray_cents = f32::from_bits(self.pitch_spray_cents_bits.load(Ordering::Relaxed));
        dst.pan_spread = f32::from_bits(self.pan_spread_bits.load(Ordering::Relaxed));
        dst.reverse_prob = f32::from_bits(self.reverse_prob_bits.load(Ordering::Relaxed));
        dst.window_kind = dsp_window_from_u8(self.window_kind_tag.load(Ordering::Relaxed));
        dst.window_shape = f32::from_bits(self.window_shape_bits.load(Ordering::Relaxed));
        dst.formant_enabled = self.formant_enabled.load(Ordering::Relaxed);
        dst.formant_shift_semitones =
            f32::from_bits(self.formant_shift_bits.load(Ordering::Relaxed));
        dst.formant_preserve_strength =
            f32::from_bits(self.formant_preserve_bits.load(Ordering::Relaxed));
        dst.energy_norm_strength = f32::from_bits(self.energy_norm_bits.load(Ordering::Relaxed));
        dst.output_gain = f32::from_bits(self.output_gain_bits.load(Ordering::Relaxed));
        dst.aftertouch = f32::from_bits(self.aftertouch_bits.load(Ordering::Relaxed));
        dst.lfo_rates_hz = [
            f32::from_bits(self.lfo_rate_0_bits.load(Ordering::Relaxed)),
            f32::from_bits(self.lfo_rate_1_bits.load(Ordering::Relaxed)),
        ];
        for i in 0..DSP_MACRO_COUNT {
            dst.macros[i] = f32::from_bits(self.macros_bits[i].load(Ordering::Relaxed));
        }
        for i in 0..DSP_MOD_SLOTS {
            dst.mod_slots[i] = self.mod_slots[i].load();
        }
        self.applied_generation.store(target_gen, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, snap: &GranMorphTelemetrySnapshot) {
        let current = self.telemetry_active_slot.load(Ordering::Relaxed) & 1;
        let next = current ^ 1;
        self.telemetry_slots[usize::from(next)].store(snap);
        self.telemetry_active_slot.store(next, Ordering::Release);
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> GranMorphTelemetrySnapshot {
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

pub fn sync_views_from_patch_and_bank(
    patch: &GranularMorphPatch,
    bank: Option<&CompiledWavetableBank>,
    canvas: &mut WavetableGrainCanvasState,
    matrix: &mut GranularModMatrixState,
) {
    let clean = patch.sanitized();
    canvas.morph_position = clean.wavetable.morph_position as f32;
    canvas.formant_shift_st = clean.formant.shift_semitones as f32;
    canvas.harmonic_tilt = clean.wavetable.harmonic_tilt as f32;
    canvas.window_kind = core_window_to_canvas(clean.grain_cloud.window_kind);

    if let Some(compiled) = bank
        && !compiled.terrain_summary.is_empty()
    {
        let frame_count = compiled.terrain_summary.len();
        for (slice_idx, slice_row) in canvas
            .terrain_slices
            .iter_mut()
            .enumerate()
            .take(TERRAIN_SLICE_COUNT)
        {
            let src_frame = if TERRAIN_SLICE_COUNT <= 1 {
                0
            } else {
                (slice_idx * (frame_count - 1)) / (TERRAIN_SLICE_COUNT - 1)
            };
            if let Some(row) = compiled.terrain_summary.get(src_frame) {
                let dst_len = slice_row.len();
                let src_len = row.len();
                for (pt_idx, cell) in slice_row.iter_mut().enumerate().take(dst_len) {
                    let src_pt = if dst_len <= 1 {
                        0
                    } else {
                        (pt_idx * (src_len - 1)) / (dst_len - 1)
                    };
                    let raw = row.get(src_pt).copied().unwrap_or(0.0);
                    *cell = if raw.is_finite() {
                        raw.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                }
            }
        }
        let active_frame = ((clean.wavetable.morph_position * ((frame_count - 1) as f64)).round()
            as usize)
            .min(frame_count - 1);
        if let Some(env) = compiled.formant_envelopes.get(active_frame) {
            for (band, dst) in canvas
                .formant_envelope
                .iter_mut()
                .enumerate()
                .take(SPECTRUM_BAND_COUNT)
            {
                let val = env.get(band).copied().unwrap_or(0.0);
                *dst = if val.is_finite() {
                    val.clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
        }
    }

    matrix.summary.density_hz = clean.grain_cloud.density_hz as f32;
    matrix.summary.position_spray = clean.grain_cloud.position_spray as f32;
    matrix.summary.pitch_semitones = clean.grain_cloud.pitch_semitones as f32;
    matrix.summary.window_kind = core_window_to_matrix(clean.grain_cloud.window_kind);
    matrix.summary.formant_preserve = clean.formant.enabled;

    for (idx, macro_slot) in matrix
        .macros
        .iter_mut()
        .enumerate()
        .take(MACRO_COUNT.min(GRANMORPH_MACRO_COUNT))
    {
        if let Some(knob) = clean.macro_knobs.get(idx) {
            macro_slot.name = knob.name.clone();
            macro_slot.value_norm = knob.value as f32;
        }
    }

    for (idx, ui_slot) in matrix
        .slots
        .iter_mut()
        .enumerate()
        .take(MOD_SLOT_COUNT.min(GRANMORPH_MAX_MOD_SLOTS))
    {
        if let Some(slot) = clean.mod_slots.get(idx) {
            ui_slot.enabled = slot.enabled;
            ui_slot.source = core_mod_source_to_matrix(slot.source);
            ui_slot.target = core_mod_target_to_matrix(slot.target);
            let depth = if slot.inverted {
                -slot.depth
            } else {
                slot.depth
            };
            ui_slot.depth = depth.clamp(-1.0, 1.0) as f32;
        }
    }
}

pub fn feed_telemetry_to_studio_views(
    snap: &GranMorphTelemetrySnapshot,
    canvas: &mut WavetableGrainCanvasState,
    matrix: &mut GranularModMatrixState,
) {
    let mut active_count = 0usize;
    for idx in 0..MAX_ACTIVE_GRAINS.min(DSP_MAX_GRAINS) {
        let g = snap.grains[idx];
        if g.active {
            active_count += 1;
        }
        let pitch_st = if g.pitch_ratio.is_finite() && g.pitch_ratio > 0.001 {
            (12.0 * g.pitch_ratio.log2()).clamp(-24.0, 24.0)
        } else {
            0.0
        };
        canvas.grains[idx] = GrainPlayheadTelemetry {
            active: g.active,
            frame_pos_norm: if g.wavetable_pos.is_finite() {
                g.wavetable_pos.clamp(0.0, 1.0)
            } else {
                0.0
            },
            phase_norm: if g.life_progress.is_finite() {
                g.life_progress.clamp(0.0, 1.0)
            } else {
                0.0
            },
            life_progress: if g.life_progress.is_finite() {
                g.life_progress.clamp(0.0, 1.0)
            } else {
                0.0
            },
            window_amp: if g.window_amp.is_finite() {
                g.window_amp.clamp(0.0, 1.0)
            } else {
                0.0
            },
            pitch_offset_st: pitch_st,
            pan: if g.pan.is_finite() {
                g.pan.clamp(-1.0, 1.0)
            } else {
                0.0
            },
            reverse: g.reverse,
        };
    }
    canvas.active_grain_count = active_count.max(usize::from(snap.active_grain_count));

    for band in 0..SPECTRUM_BAND_COUNT.min(GRANMORPH_FORMANT_BANDS) {
        let v = snap.spectrum_bands[band];
        canvas.spectrum_bands[band] = if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    for idx in 0..MOD_SLOT_COUNT.min(DSP_MOD_SLOTS) {
        let r = snap.mod_slot_readings[idx];
        matrix.slots[idx].live_activity = if r.is_finite() {
            r.abs().clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
}

pub fn dispatch_canvas_action_bridged(
    patch: &mut GranularMorphPatch,
    bank: Option<&CompiledWavetableBank>,
    canvas: &mut WavetableGrainCanvasState,
    matrix: &mut GranularModMatrixState,
    bridge: &GranularMorphLockFreeBridge,
    action: &WavetableGrainCanvasAction,
) -> u64 {
    apply_canvas_action(canvas, action);
    patch.wavetable.morph_position = f64::from(canvas.morph_position);
    patch.grain_cloud.position_norm = f64::from(canvas.morph_position);
    patch.formant.shift_semitones = f64::from(canvas.formant_shift_st);
    patch.grain_cloud.window_kind = canvas_window_to_core(canvas.window_kind);
    *patch = patch.sanitized();

    sync_views_from_patch_and_bank(patch, bank, canvas, matrix);
    bridge.publish_patch(patch)
}

pub fn dispatch_matrix_action_bridged(
    patch: &mut GranularMorphPatch,
    bank: Option<&CompiledWavetableBank>,
    canvas: &mut WavetableGrainCanvasState,
    matrix: &mut GranularModMatrixState,
    bridge: &GranularMorphLockFreeBridge,
    action: &GranularModMatrixAction,
) -> u64 {
    apply_granular_mod_matrix_action(matrix, action);
    patch.grain_cloud.window_kind = matrix_window_to_core(matrix.summary.window_kind);
    patch.formant.enabled = matrix.summary.formant_preserve;

    for idx in 0..MACRO_COUNT.min(patch.macro_knobs.len()) {
        patch.macro_knobs[idx].value = f64::from(matrix.macros[idx].sanitized_value());
    }

    for idx in 0..MOD_SLOT_COUNT.min(patch.mod_slots.len()) {
        let ui_slot = &matrix.slots[idx];
        patch.mod_slots[idx].enabled = ui_slot.enabled;
        patch.mod_slots[idx].source = matrix_mod_source_to_core(ui_slot.source);
        patch.mod_slots[idx].target = matrix_mod_target_to_core(ui_slot.target);
        let d = f64::from(ui_slot.sanitized_depth());
        patch.mod_slots[idx].depth = d;
        patch.mod_slots[idx].inverted = false;
    }

    *patch = patch.sanitized();
    sync_views_from_patch_and_bank(patch, bank, canvas, matrix);
    bridge.publish_patch(patch)
}
