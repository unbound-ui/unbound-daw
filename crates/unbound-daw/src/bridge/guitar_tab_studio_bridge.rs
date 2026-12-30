use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::guitar_fretboard_model::{
    self as core_model, GuitarTabStudioProjectState, GuitarTuningPreset as CoreTuningPreset,
    InstrumentStringKind as CoreInstrumentKind, StringTuningProfile as CoreTuningProfile,
};
use unbound_daw_dsp::guitar_strum_articulation_dsp::{
    ArticulationModulatorParams as DspArticulationParams, GuitarDspTelemetry,
    PickDirection as DspPickDirection, StrumHumanizeParams as DspStrumParams,
};

use crate::views::guitar_fretboard_canvas_ui::{
    FretPosition as W4FretPosition, GuitarFretboardCanvasState,
    GuitarTuningPreset as W4TuningPreset, InstrumentStringKind as W4InstrumentKind,
    StringTuningProfile as W4TuningProfile,
};
use crate::views::guitar_tablature_editor_ui::{
    ArticulationModulatorParams as W5ArticulationParams, GuitarTablatureEditorState,
    PickDirection as W5PickDirection, StrumHumanizeParams as W5StrumParams,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingAuditionTrigger {
    pub string_index: u8,
    pub fret: u8,
    pub midi_pitch: u8,
    pub velocity_u7: u8,
}

pub struct GuitarTabLockFreeBridge {
    active_string_mask: AtomicU8,
    bend_semitones_bits: AtomicU32,
    sympathetic_energy_bits: AtomicU32,
    palm_mute_attenuation_bits: AtomicU32,
    peak_level_bits: AtomicU32,
    telemetry_generation: AtomicU64,
    pending_audition_packed: AtomicU64,
}

impl Default for GuitarTabLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl GuitarTabLockFreeBridge {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active_string_mask: AtomicU8::new(0),
            bend_semitones_bits: AtomicU32::new(0),
            sympathetic_energy_bits: AtomicU32::new(0),
            palm_mute_attenuation_bits: AtomicU32::new(0),
            peak_level_bits: AtomicU32::new(0),
            telemetry_generation: AtomicU64::new(0),
            pending_audition_packed: AtomicU64::new(0),
        }
    }

    pub fn publish_telemetry(&self, telemetry: GuitarDspTelemetry) {
        self.active_string_mask
            .store(telemetry.active_string_mask, Ordering::Relaxed);
        self.bend_semitones_bits.store(
            sanitize_f32(telemetry.current_bend_semitones).to_bits(),
            Ordering::Relaxed,
        );
        self.sympathetic_energy_bits.store(
            sanitize_f32(telemetry.sympathetic_energy).to_bits(),
            Ordering::Relaxed,
        );
        self.palm_mute_attenuation_bits.store(
            sanitize_f32(telemetry.palm_mute_attenuation_db).to_bits(),
            Ordering::Relaxed,
        );
        self.peak_level_bits.store(
            sanitize_f32(telemetry.peak_level).to_bits(),
            Ordering::Relaxed,
        );
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn read_telemetry(&self) -> (u64, GuitarDspTelemetry) {
        let generation = self.telemetry_generation.load(Ordering::Acquire);
        let snap = GuitarDspTelemetry {
            active_string_mask: self.active_string_mask.load(Ordering::Relaxed),
            current_bend_semitones: f32::from_bits(
                self.bend_semitones_bits.load(Ordering::Relaxed),
            ),
            sympathetic_energy: f32::from_bits(
                self.sympathetic_energy_bits.load(Ordering::Relaxed),
            ),
            palm_mute_attenuation_db: f32::from_bits(
                self.palm_mute_attenuation_bits.load(Ordering::Relaxed),
            ),
            peak_level: f32::from_bits(self.peak_level_bits.load(Ordering::Relaxed)),
        };
        (generation, snap)
    }

    pub fn post_audition_trigger(&self, trigger: PendingAuditionTrigger) {
        let packed = (1_u64 << 32)
            | (u64::from(trigger.string_index) << 24)
            | (u64::from(trigger.fret) << 16)
            | (u64::from(trigger.midi_pitch.min(127)) << 8)
            | u64::from(trigger.velocity_u7.clamp(1, 127));
        self.pending_audition_packed
            .store(packed, Ordering::Release);
    }

    #[must_use]
    pub fn take_audition_trigger(&self) -> Option<PendingAuditionTrigger> {
        let packed = self.pending_audition_packed.swap(0, Ordering::AcqRel);
        if (packed >> 32) == 0 {
            return None;
        }
        Some(PendingAuditionTrigger {
            string_index: ((packed >> 24) & 0xFF) as u8,
            fret: ((packed >> 16) & 0xFF) as u8,
            midi_pitch: ((packed >> 8) & 0xFF) as u8,
            velocity_u7: (packed & 0xFF) as u8,
        })
    }
}

#[must_use]
pub const fn dsp_strum_from_w5(params: W5StrumParams) -> DspStrumParams {
    let pick_direction = match params.pick_direction {
        W5PickDirection::Downstroke => DspPickDirection::Downstroke,
        W5PickDirection::Upstroke => DspPickDirection::Upstroke,
        W5PickDirection::Alternate => DspPickDirection::Alternate,
        W5PickDirection::Fingerstyle => DspPickDirection::Fingerstyle,
    };
    DspStrumParams {
        strum_spread_ms: params.strum_spread_ms,
        acceleration_curve: params.acceleration_curve,
        timing_jitter_ms: params.timing_jitter_ms,
        velocity_jitter: params.velocity_jitter,
        pick_angle_brightness: params.pick_angle_brightness,
        pick_direction,
    }
}

#[must_use]
pub const fn dsp_articulation_from_w5(params: W5ArticulationParams) -> DspArticulationParams {
    DspArticulationParams {
        sympathetic_resonance_mix: params.sympathetic_resonance_mix,
        sympathetic_decay_seconds: params.sympathetic_decay_seconds,
        palm_mute_depth: params.palm_mute_depth,
        bend_semitones: params.bend_semitones,
        vibrato_depth_cents: params.vibrato_depth_cents,
        vibrato_rate_hz: params.vibrato_rate_hz,
        slide_glide_ms: params.slide_glide_ms,
    }
}

#[must_use]
pub fn w4_tuning_from_core(profile: &CoreTuningProfile) -> W4TuningProfile {
    let kind = match profile.kind {
        CoreInstrumentKind::GuitarSix => W4InstrumentKind::GuitarSix,
        CoreInstrumentKind::GuitarSeven => W4InstrumentKind::GuitarSeven,
        CoreInstrumentKind::GuitarEight => W4InstrumentKind::GuitarEight,
        CoreInstrumentKind::BassFour => W4InstrumentKind::BassFour,
        CoreInstrumentKind::BassFive => W4InstrumentKind::BassFive,
        CoreInstrumentKind::BassSix => W4InstrumentKind::BassSix,
    };
    let preset = profile.preset.map(|p| match p {
        CoreTuningPreset::StandardSix => W4TuningPreset::StandardSix,
        CoreTuningPreset::DropD => W4TuningPreset::DropD,
        CoreTuningPreset::Dadgad => W4TuningPreset::Dadgad,
        CoreTuningPreset::OpenG => W4TuningPreset::OpenG,
        CoreTuningPreset::OpenD => W4TuningPreset::OpenD,
        CoreTuningPreset::HalfStepDown => W4TuningPreset::HalfStepDown,
        CoreTuningPreset::SevenStringStandard => W4TuningPreset::SevenStringStandard,
        CoreTuningPreset::SevenStringDropA => W4TuningPreset::SevenStringDropA,
        CoreTuningPreset::EightStringStandard => W4TuningPreset::EightStringStandard,
        CoreTuningPreset::BassFourStandard => W4TuningPreset::BassFourStandard,
        CoreTuningPreset::BassFiveStandard => W4TuningPreset::BassFiveStandard,
        CoreTuningPreset::BassSixStandard => W4TuningPreset::BassSixStandard,
    });
    W4TuningProfile {
        kind,
        preset,
        name_zh: profile.name_zh.clone(),
        open_midi_pitches: profile.open_midi_pitches.clone(),
        fret_count: profile.fret_count,
        capo_fret: profile.capo_fret,
    }
}

#[must_use]
pub fn core_tuning_from_w4(profile: &W4TuningProfile) -> CoreTuningProfile {
    let kind = match profile.kind {
        W4InstrumentKind::GuitarSix => CoreInstrumentKind::GuitarSix,
        W4InstrumentKind::GuitarSeven => CoreInstrumentKind::GuitarSeven,
        W4InstrumentKind::GuitarEight => CoreInstrumentKind::GuitarEight,
        W4InstrumentKind::BassFour => CoreInstrumentKind::BassFour,
        W4InstrumentKind::BassFive => CoreInstrumentKind::BassFive,
        W4InstrumentKind::BassSix => CoreInstrumentKind::BassSix,
    };
    let preset = profile.preset.map(|p| match p {
        W4TuningPreset::StandardSix => CoreTuningPreset::StandardSix,
        W4TuningPreset::DropD => CoreTuningPreset::DropD,
        W4TuningPreset::Dadgad => CoreTuningPreset::Dadgad,
        W4TuningPreset::OpenG => CoreTuningPreset::OpenG,
        W4TuningPreset::OpenD => CoreTuningPreset::OpenD,
        W4TuningPreset::HalfStepDown => CoreTuningPreset::HalfStepDown,
        W4TuningPreset::SevenStringStandard => CoreTuningPreset::SevenStringStandard,
        W4TuningPreset::SevenStringDropA => CoreTuningPreset::SevenStringDropA,
        W4TuningPreset::EightStringStandard => CoreTuningPreset::EightStringStandard,
        W4TuningPreset::BassFourStandard => CoreTuningPreset::BassFourStandard,
        W4TuningPreset::BassFiveStandard => CoreTuningPreset::BassFiveStandard,
        W4TuningPreset::BassSixStandard => CoreTuningPreset::BassSixStandard,
    });
    CoreTuningProfile {
        kind,
        preset,
        name_zh: profile.name_zh.clone(),
        open_midi_pitches: profile.open_midi_pitches.clone(),
        fret_count: profile.fret_count,
        capo_fret: profile.capo_fret,
    }
}

pub fn sync_views_from_guitar_project_state(
    project_state: &GuitarTabStudioProjectState,
    track_key: &str,
    fretboard: &mut GuitarFretboardCanvasState,
    tablature: &mut GuitarTablatureEditorState,
) {
    let profile = project_state
        .track_configs
        .get(track_key)
        .cloned()
        .unwrap_or_else(|| CoreTuningProfile::from_preset(CoreTuningPreset::StandardSix));
    fretboard.tuning = w4_tuning_from_core(&profile);
    tablature.string_count = profile.open_midi_pitches.len().clamp(4, 8) as u8;
    tablature.capo_fret = profile.capo_fret.min(12);
    tablature.string_labels = profile
        .open_midi_pitches
        .iter()
        .map(|&midi| {
            core_model::pitch_class_name(midi % 12, core_model::EnharmonicSpelling::Sharp)
                .to_string()
        })
        .collect();
}

pub fn feed_telemetry_to_fretboard(
    telemetry: &GuitarDspTelemetry,
    fretboard: &mut GuitarFretboardCanvasState,
) {
    if telemetry.active_string_mask == 0 {
        return;
    }
    let count = fretboard.tuning.string_count().min(8);
    for s in 0..count {
        if (telemetry.active_string_mask & (1_u8 << s)) != 0 {
            let fret = fretboard
                .active_chord_positions
                .get(&(s as u8))
                .copied()
                .unwrap_or(fretboard.tuning.capo_fret);
            fretboard.auditioning_position = Some(W4FretPosition {
                string_index: s as u8,
                fret,
            });
            break;
        }
    }
}

#[inline]
fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}
