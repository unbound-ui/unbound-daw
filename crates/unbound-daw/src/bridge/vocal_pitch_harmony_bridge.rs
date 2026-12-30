use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::id::TrackId;
use unbound_daw_core::vocal_harmony_model::{MAX_HARMONY_VOICES, VocalHarmonyStudioState};
use unbound_daw_core::vocal_pitch_blob_model::{
    DEFAULT_MAJOR_SCALE_MASK_12, HarmonyVoiceSlotConfig, MAX_Q12, VOCAL_HARMONY_VOICE_COUNT,
    VocalPitchBlob, VocalPitchHarmonyDocument,
};
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::vocal_formant_psola_dsp::{
    FORMANT_ENVELOPE_BINS, HarmonyVoiceDspParams, VOCAL_PSOLA_VOICE_COUNT, VocalFormantPsolaEngine,
    VocalFormantPsolaParams, VocalFormantTelemetry,
};
use unbound_daw_dsp::vocal_harmony_engine_dsp::{
    BreathProtectionConfig, HumanizeConfig, VocalHarmonyConfig, VocalHarmonyTelemetrySnapshot,
    VoiceParams,
};

use crate::views::vocal_choir_stage_ui::{
    VocalChoirStageAction, VocalChoirStageUiState, apply_stage_action,
};
use crate::views::vocal_harmony_console_ui::{
    ConsoleScalePreset, VOCAL_CONSOLE_VOICE_COUNT, VocalHarmonyConsoleAction,
    VocalHarmonyConsoleState, apply_console_action,
};
use crate::views::vocal_harmony_mixer_ui::{VocalHarmonyMixerAction, VocalHarmonyMixerState};
use crate::views::vocal_pitch_blob_canvas_ui::{
    BlobCanvasItem, HarmonyOverlayBlob, VocalPitchBlobCanvasAction, VocalPitchBlobCanvasState,
    apply_vocal_pitch_blob_action,
};

fn db_to_linear_f32(db: f32) -> f32 {
    if !db.is_finite() || db <= -60.0 {
        0.0
    } else {
        10.0_f32.powf(db.clamp(-60.0, 12.0) / 20.0)
    }
}

fn q12_to_unit(q12: u16) -> f32 {
    (f32::from(q12.min(MAX_Q12)) / f32::from(MAX_Q12)).clamp(0.0, 1.0)
}

fn unit_to_q12(unit: f32) -> u16 {
    let clamped = if unit.is_finite() {
        unit.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (clamped * f32::from(MAX_Q12)).round() as u16
}

fn scale_mask_for_preset(preset: ConsoleScalePreset) -> u16 {
    match preset {
        ConsoleScalePreset::Major => DEFAULT_MAJOR_SCALE_MASK_12,
        ConsoleScalePreset::NaturalMinor => 0x05AD,
        ConsoleScalePreset::PentatonicMajor => 0x0295,
        ConsoleScalePreset::Dorian => 0x06AD,
        ConsoleScalePreset::Chromatic => 0x0FFF,
    }
}

fn preset_for_scale_mask(mask: u16) -> ConsoleScalePreset {
    match mask & 0x0FFF {
        0x05AD => ConsoleScalePreset::NaturalMinor,
        0x0295 => ConsoleScalePreset::PentatonicMajor,
        0x06AD => ConsoleScalePreset::Dorian,
        0x0FFF => ConsoleScalePreset::Chromatic,
        _ => ConsoleScalePreset::Major,
    }
}

fn voice_slot_to_dsp(slot: &HarmonyVoiceSlotConfig, audible: bool) -> HarmonyVoiceDspParams {
    let gain_db = f32::from(slot.gain_db_q8) / 256.0;
    let pan = (f32::from(slot.pan_q12) / f32::from(MAX_Q12)).clamp(-1.0, 1.0);
    let micro_delay_ms = (f32::from(slot.micro_delay_ms_q4) / 16.0).clamp(0.0, 60.0);
    HarmonyVoiceDspParams {
        enabled: audible,
        pitch_shift_cents: (f32::from(slot.interval_semitones) * 100.0).clamp(-2400.0, 2400.0),
        formant_shift_cents: f32::from(slot.formant_shift_cents).clamp(-1200.0, 1200.0),
        gain_linear: if audible {
            db_to_linear_f32(gain_db).clamp(0.0, 2.0)
        } else {
            0.0
        },
        pan,
        micro_delay_ms,
    }
}

#[must_use]
pub fn build_dsp_params_from_vocal_doc(
    doc: &VocalPitchHarmonyDocument,
    lead_blob: Option<&VocalPitchBlob>,
) -> VocalFormantPsolaParams {
    let strength = q12_to_unit(doc.macro_ctrl.correction_strength_q12);
    let sibilance_sens = q12_to_unit(doc.macro_ctrl.sibilance_sensitivity_q12);

    let (lead_pitch_cents, lead_formant_cents, lead_gain) = match lead_blob {
        Some(blob) => {
            let delta = (blob.target_midi_cents - blob.detected_midi_cents) as f32 * strength
                + f32::from(blob.pitch_drift_cents);
            let formant = f32::from(blob.formant_shift_cents);
            let gain = db_to_linear_f32(f32::from(blob.gain_db_q8) / 256.0).clamp(0.0, 2.0);
            (
                delta.clamp(-2400.0, 2400.0),
                formant.clamp(-1200.0, 1200.0),
                gain,
            )
        }
        None => (0.0, 0.0, 1.0),
    };

    let mut voices = [HarmonyVoiceDspParams::default(); VOCAL_PSOLA_VOICE_COUNT];
    for idx in 0..VOCAL_HARMONY_VOICE_COUNT.min(VOCAL_PSOLA_VOICE_COUNT) {
        let audible = doc.effective_voice_audible(idx);
        voices[idx] = voice_slot_to_dsp(&doc.voices[idx], audible);
    }

    VocalFormantPsolaParams {
        lead_pitch_shift_cents: lead_pitch_cents,
        lead_formant_shift_cents: lead_formant_cents,
        formant_preserve_amount: 0.92,
        unvoiced_passthrough_amount: (0.45 + 0.50 * sibilance_sens).clamp(0.0, 1.0),
        sibilance_zcr_threshold: (0.24 - 0.12 * sibilance_sens).clamp(0.06, 0.35),
        sibilance_hfr_threshold: (0.42 - 0.18 * sibilance_sens).clamp(0.12, 0.65),
        lead_gain_linear: lead_gain,
        dry_wet: 1.0,
        voices,
    }
}

struct AtomicVoiceSlot {
    enabled: AtomicBool,
    pitch_cents_bits: AtomicU32,
    formant_cents_bits: AtomicU32,
    gain_linear_bits: AtomicU32,
    pan_bits: AtomicU32,
    micro_delay_ms_bits: AtomicU32,
}

impl AtomicVoiceSlot {
    fn new() -> Self {
        let d = HarmonyVoiceDspParams::default();
        Self {
            enabled: AtomicBool::new(d.enabled),
            pitch_cents_bits: AtomicU32::new(d.pitch_shift_cents.to_bits()),
            formant_cents_bits: AtomicU32::new(d.formant_shift_cents.to_bits()),
            gain_linear_bits: AtomicU32::new(d.gain_linear.to_bits()),
            pan_bits: AtomicU32::new(d.pan.to_bits()),
            micro_delay_ms_bits: AtomicU32::new(d.micro_delay_ms.to_bits()),
        }
    }

    fn store(&self, v: &HarmonyVoiceDspParams) {
        self.enabled.store(v.enabled, Ordering::Relaxed);
        self.pitch_cents_bits
            .store(v.pitch_shift_cents.to_bits(), Ordering::Relaxed);
        self.formant_cents_bits
            .store(v.formant_shift_cents.to_bits(), Ordering::Relaxed);
        self.gain_linear_bits
            .store(v.gain_linear.to_bits(), Ordering::Relaxed);
        self.pan_bits.store(v.pan.to_bits(), Ordering::Relaxed);
        self.micro_delay_ms_bits
            .store(v.micro_delay_ms.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> HarmonyVoiceDspParams {
        HarmonyVoiceDspParams {
            enabled: self.enabled.load(Ordering::Relaxed),
            pitch_shift_cents: f32::from_bits(self.pitch_cents_bits.load(Ordering::Relaxed)),
            formant_shift_cents: f32::from_bits(self.formant_cents_bits.load(Ordering::Relaxed)),
            gain_linear: f32::from_bits(self.gain_linear_bits.load(Ordering::Relaxed)),
            pan: f32::from_bits(self.pan_bits.load(Ordering::Relaxed)),
            micro_delay_ms: f32::from_bits(self.micro_delay_ms_bits.load(Ordering::Relaxed)),
        }
    }
}

struct AtomicVocalTelemetrySlot {
    detected_f0_bits: AtomicU32,
    target_f0_bits: AtomicU32,
    unvoiced_mask_bits: AtomicU32,
    lead_rms_bits: AtomicU32,
    voice_rms_bits: [AtomicU32; VOCAL_PSOLA_VOICE_COUNT],
    formant_env_bits: [AtomicU32; FORMANT_ENVELOPE_BINS],
}

impl AtomicVocalTelemetrySlot {
    fn new() -> Self {
        let d = VocalFormantTelemetry::default();
        Self {
            detected_f0_bits: AtomicU32::new(d.detected_f0_hz.to_bits()),
            target_f0_bits: AtomicU32::new(d.target_f0_hz.to_bits()),
            unvoiced_mask_bits: AtomicU32::new(d.unvoiced_passthrough_mask.to_bits()),
            lead_rms_bits: AtomicU32::new(d.lead_rms.to_bits()),
            voice_rms_bits: core::array::from_fn(|i| AtomicU32::new(d.voice_rms[i].to_bits())),
            formant_env_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.formant_envelope[i].to_bits())
            }),
        }
    }

    fn store(&self, frame: &VocalFormantTelemetry) {
        self.detected_f0_bits
            .store(frame.detected_f0_hz.to_bits(), Ordering::Relaxed);
        self.target_f0_bits
            .store(frame.target_f0_hz.to_bits(), Ordering::Relaxed);
        self.unvoiced_mask_bits
            .store(frame.unvoiced_passthrough_mask.to_bits(), Ordering::Relaxed);
        self.lead_rms_bits
            .store(frame.lead_rms.to_bits(), Ordering::Relaxed);
        for i in 0..VOCAL_PSOLA_VOICE_COUNT {
            self.voice_rms_bits[i].store(frame.voice_rms[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..FORMANT_ENVELOPE_BINS {
            self.formant_env_bits[i].store(frame.formant_envelope[i].to_bits(), Ordering::Relaxed);
        }
    }

    fn load(&self) -> VocalFormantTelemetry {
        VocalFormantTelemetry {
            detected_f0_hz: f32::from_bits(self.detected_f0_bits.load(Ordering::Relaxed)),
            target_f0_hz: f32::from_bits(self.target_f0_bits.load(Ordering::Relaxed)),
            unvoiced_passthrough_mask: f32::from_bits(
                self.unvoiced_mask_bits.load(Ordering::Relaxed),
            ),
            lead_rms: f32::from_bits(self.lead_rms_bits.load(Ordering::Relaxed)),
            voice_rms: core::array::from_fn(|i| {
                f32::from_bits(self.voice_rms_bits[i].load(Ordering::Relaxed))
            }),
            formant_envelope: core::array::from_fn(|i| {
                f32::from_bits(self.formant_env_bits[i].load(Ordering::Relaxed))
            }),
        }
    }
}

pub struct VocalPitchHarmonyLockFreeBridge {
    param_generation: AtomicU64,
    applied_generation: AtomicU64,
    lead_pitch_bits: AtomicU32,
    lead_formant_bits: AtomicU32,
    formant_preserve_bits: AtomicU32,
    unvoiced_passthrough_bits: AtomicU32,
    sibilance_zcr_bits: AtomicU32,
    sibilance_hfr_bits: AtomicU32,
    lead_gain_bits: AtomicU32,
    dry_wet_bits: AtomicU32,
    voices: [AtomicVoiceSlot; VOCAL_PSOLA_VOICE_COUNT],
    telemetry_active_slot: AtomicU8,
    telemetry_generation: AtomicU64,
    telemetry_slots: [AtomicVocalTelemetrySlot; 2],
}

impl Default for VocalPitchHarmonyLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl VocalPitchHarmonyLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let d = VocalFormantPsolaParams::default();
        Self {
            param_generation: AtomicU64::new(0),
            applied_generation: AtomicU64::new(0),
            lead_pitch_bits: AtomicU32::new(d.lead_pitch_shift_cents.to_bits()),
            lead_formant_bits: AtomicU32::new(d.lead_formant_shift_cents.to_bits()),
            formant_preserve_bits: AtomicU32::new(d.formant_preserve_amount.to_bits()),
            unvoiced_passthrough_bits: AtomicU32::new(d.unvoiced_passthrough_amount.to_bits()),
            sibilance_zcr_bits: AtomicU32::new(d.sibilance_zcr_threshold.to_bits()),
            sibilance_hfr_bits: AtomicU32::new(d.sibilance_hfr_threshold.to_bits()),
            lead_gain_bits: AtomicU32::new(d.lead_gain_linear.to_bits()),
            dry_wet_bits: AtomicU32::new(d.dry_wet.to_bits()),
            voices: core::array::from_fn(|_| AtomicVoiceSlot::new()),
            telemetry_active_slot: AtomicU8::new(0),
            telemetry_generation: AtomicU64::new(0),
            telemetry_slots: [
                AtomicVocalTelemetrySlot::new(),
                AtomicVocalTelemetrySlot::new(),
            ],
        }
    }

    pub fn publish_params(&self, params: &VocalFormantPsolaParams) -> u64 {
        self.lead_pitch_bits
            .store(params.lead_pitch_shift_cents.to_bits(), Ordering::Relaxed);
        self.lead_formant_bits
            .store(params.lead_formant_shift_cents.to_bits(), Ordering::Relaxed);
        self.formant_preserve_bits
            .store(params.formant_preserve_amount.to_bits(), Ordering::Relaxed);
        self.unvoiced_passthrough_bits.store(
            params.unvoiced_passthrough_amount.to_bits(),
            Ordering::Relaxed,
        );
        self.sibilance_zcr_bits
            .store(params.sibilance_zcr_threshold.to_bits(), Ordering::Relaxed);
        self.sibilance_hfr_bits
            .store(params.sibilance_hfr_threshold.to_bits(), Ordering::Relaxed);
        self.lead_gain_bits
            .store(params.lead_gain_linear.to_bits(), Ordering::Relaxed);
        self.dry_wet_bits
            .store(params.dry_wet.to_bits(), Ordering::Relaxed);
        for i in 0..VOCAL_PSOLA_VOICE_COUNT {
            self.voices[i].store(&params.voices[i]);
        }
        self.param_generation
            .fetch_add(1, Ordering::Release)
            .saturating_add(1)
    }

    pub fn publish_document(
        &self,
        doc: &VocalPitchHarmonyDocument,
        lead_blob: Option<&VocalPitchBlob>,
    ) -> u64 {
        let params = build_dsp_params_from_vocal_doc(doc, lead_blob);
        self.publish_params(&params)
    }

    pub fn apply_pending_params_rt(&self, engine: &mut VocalFormantPsolaEngine) -> bool {
        let target_gen = self.param_generation.load(Ordering::Acquire);
        let applied_gen = self.applied_generation.load(Ordering::Relaxed);
        if target_gen == applied_gen {
            return false;
        }
        let params = VocalFormantPsolaParams {
            lead_pitch_shift_cents: f32::from_bits(self.lead_pitch_bits.load(Ordering::Relaxed)),
            lead_formant_shift_cents: f32::from_bits(
                self.lead_formant_bits.load(Ordering::Relaxed),
            ),
            formant_preserve_amount: f32::from_bits(
                self.formant_preserve_bits.load(Ordering::Relaxed),
            ),
            unvoiced_passthrough_amount: f32::from_bits(
                self.unvoiced_passthrough_bits.load(Ordering::Relaxed),
            ),
            sibilance_zcr_threshold: f32::from_bits(
                self.sibilance_zcr_bits.load(Ordering::Relaxed),
            ),
            sibilance_hfr_threshold: f32::from_bits(
                self.sibilance_hfr_bits.load(Ordering::Relaxed),
            ),
            lead_gain_linear: f32::from_bits(self.lead_gain_bits.load(Ordering::Relaxed)),
            dry_wet: f32::from_bits(self.dry_wet_bits.load(Ordering::Relaxed)),
            voices: core::array::from_fn(|i| self.voices[i].load()),
        };
        engine.set_params(&params);
        self.applied_generation.store(target_gen, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, frame: &VocalFormantTelemetry) {
        let current = self.telemetry_active_slot.load(Ordering::Relaxed) & 1;
        let next = current ^ 1;
        self.telemetry_slots[usize::from(next)].store(frame);
        self.telemetry_active_slot.store(next, Ordering::Release);
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> VocalFormantTelemetry {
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

pub fn sync_views_from_vocal_doc(
    doc: &VocalPitchHarmonyDocument,
    track_id: TrackId,
    sample_rate_hz: f32,
    bpm: f32,
    canvas: &mut VocalPitchBlobCanvasState,
    console: &mut VocalHarmonyConsoleState,
) {
    let frames_per_beat = (sample_rate_hz.max(8_000.0) * 60.0 / bpm.clamp(20.0, 300.0)).max(1.0);

    canvas.root_pc = doc.macro_ctrl.root_pc;
    canvas.scale_mask_12 = doc.macro_ctrl.scale_mask_12;

    if let Some(blobs) = doc.blobs_by_track.get(&track_id)
        && !blobs.is_empty()
    {
        let prev_selected = canvas.selected_blob_id;
        canvas.blobs.clear();
        for b in blobs {
            let duration_frames = b.duration_frames().max(1) as f32;
            canvas.blobs.push(BlobCanvasItem {
                blob_id: b.blob_id,
                start_beat: b.start_frame.get() as f32 / frames_per_beat,
                duration_beats: (duration_frames / frames_per_beat).max(0.08),
                detected_midi: b.detected_midi_cents as f32 / 100.0,
                target_midi: b.target_midi_cents as f32 / 100.0,
                drift_cents: f32::from(b.pitch_drift_cents),
                vibrato_depth_pct: f32::from(b.vibrato_depth_pct),
                formant_shift_cents: f32::from(b.formant_shift_cents),
                leading_sibilance_ratio: (b.breath_sibilance_split.leading_unvoiced_frames as f32
                    / duration_frames)
                    .clamp(0.0, 0.45),
                trailing_breath_ratio: (b.breath_sibilance_split.trailing_breath_frames as f32
                    / duration_frames)
                    .clamp(0.0, 0.45),
                locked: b.locked,
            });
        }
        canvas.selected_blob_id = prev_selected
            .filter(|id| canvas.blobs.iter().any(|b| b.blob_id == *id))
            .or_else(|| canvas.blobs.first().map(|b| b.blob_id));

        canvas.harmony_overlays.clear();
        for (v_idx, slot) in doc.voices.iter().enumerate() {
            if !doc.effective_voice_audible(v_idx) {
                continue;
            }
            for item in &canvas.blobs {
                canvas.harmony_overlays.push(HarmonyOverlayBlob {
                    voice_index: v_idx as u8,
                    start_beat: item.start_beat,
                    duration_beats: item.duration_beats,
                    target_midi: (item.target_midi + f32::from(slot.interval_semitones))
                        .clamp(24.0, 108.0),
                });
            }
        }
    }

    console.root_pc = doc.macro_ctrl.root_pc;
    console.scale_preset = preset_for_scale_mask(doc.macro_ctrl.scale_mask_12);
    console.correction_strength_pct =
        (q12_to_unit(doc.macro_ctrl.correction_strength_q12) * 100.0).round() as u8;
    console.retune_speed_ms = doc.macro_ctrl.retune_speed_ms.min(200);
    console.vibrato_preserve_pct =
        (q12_to_unit(doc.macro_ctrl.vibrato_preserve_q12) * 100.0).round() as u8;
    console.natural_drift_pct =
        (q12_to_unit(doc.macro_ctrl.natural_drift_q12) * 100.0).round() as u8;
    console.sibilance_sensitivity_pct =
        (q12_to_unit(doc.macro_ctrl.sibilance_sensitivity_q12) * 100.0).round() as u8;

    for idx in 0..VOCAL_CONSOLE_VOICE_COUNT.min(VOCAL_HARMONY_VOICE_COUNT) {
        let src = &doc.voices[idx];
        let dst = &mut console.voices[idx];
        dst.enabled = src.enabled;
        dst.mute = src.mute;
        dst.solo = src.solo;
        dst.interval_semitones = src.interval_semitones.clamp(-12, 12);
        dst.formant_shift_cents = src.formant_shift_cents;
        dst.gain_db = (f32::from(src.gain_db_q8) / 256.0).clamp(-24.0, 6.0);
        dst.pan = (f32::from(src.pan_q12) / f32::from(MAX_Q12)).clamp(-1.0, 1.0);
    }

    console.align_panel.time_tightness_pct =
        (q12_to_unit(doc.align_cfg.time_tightness_q12) * 100.0).round() as u8;
    console.align_panel.pitch_tightness_pct =
        (q12_to_unit(doc.align_cfg.pitch_tightness_q12) * 100.0).round() as u8;
}

pub fn feed_telemetry_to_vocal_views(
    frame: &VocalFormantTelemetry,
    console: &mut VocalHarmonyConsoleState,
) {
    console.lead_meter_level = if frame.lead_rms.is_finite() {
        frame.lead_rms.clamp(0.0, 1.0)
    } else {
        0.0
    };
    for idx in 0..VOCAL_CONSOLE_VOICE_COUNT.min(VOCAL_PSOLA_VOICE_COUNT) {
        console.voices[idx].meter_level = if frame.voice_rms[idx].is_finite() {
            frame.voice_rms[idx].clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
}

pub fn dispatch_blob_canvas_action_bridged(
    doc: &mut VocalPitchHarmonyDocument,
    track_id: TrackId,
    canvas: &mut VocalPitchBlobCanvasState,
    console: &mut VocalHarmonyConsoleState,
    bridge: &VocalPitchHarmonyLockFreeBridge,
    action: &VocalPitchBlobCanvasAction,
) {
    apply_vocal_pitch_blob_action(canvas, action);
    if let Some(selected_item) = canvas.selected_blob()
        && let Some(track_blobs) = doc.blobs_by_track.get_mut(&track_id)
        && let Some(model_blob) = track_blobs
            .iter_mut()
            .find(|b| b.blob_id == selected_item.blob_id)
        && !model_blob.locked
    {
        model_blob.target_midi_cents = (selected_item.target_midi * 100.0).round() as i32;
        model_blob.pitch_drift_cents = selected_item.drift_cents.round() as i16;
        model_blob.vibrato_depth_pct = selected_item.vibrato_depth_pct.round().max(0.0) as u16;
        model_blob.formant_shift_cents = selected_item.formant_shift_cents.round() as i16;
        model_blob.clamp_valid();
    }
    let selected_id = canvas.selected_blob_id;
    let active_blob = doc.blobs_by_track.get(&track_id).and_then(|list| {
        selected_id
            .and_then(|id| list.iter().find(|b| b.blob_id == id))
            .or_else(|| list.first())
    });
    let _ = console.lead_meter_level;
    bridge.publish_document(doc, active_blob);
}

pub fn dispatch_harmony_console_action_bridged(
    doc: &mut VocalPitchHarmonyDocument,
    track_id: TrackId,
    canvas: &mut VocalPitchBlobCanvasState,
    console: &mut VocalHarmonyConsoleState,
    bridge: &VocalPitchHarmonyLockFreeBridge,
    action: &VocalHarmonyConsoleAction,
) {
    apply_console_action(console, action);
    doc.macro_ctrl.root_pc = console.root_pc % 12;
    doc.macro_ctrl.scale_mask_12 = scale_mask_for_preset(console.scale_preset);
    doc.macro_ctrl.correction_strength_q12 =
        unit_to_q12(f32::from(console.correction_strength_pct) / 100.0);
    doc.macro_ctrl.retune_speed_ms = console.retune_speed_ms;
    doc.macro_ctrl.vibrato_preserve_q12 =
        unit_to_q12(f32::from(console.vibrato_preserve_pct) / 100.0);
    doc.macro_ctrl.natural_drift_q12 = unit_to_q12(f32::from(console.natural_drift_pct) / 100.0);
    doc.macro_ctrl.sibilance_sensitivity_q12 =
        unit_to_q12(f32::from(console.sibilance_sensitivity_pct) / 100.0);

    for idx in 0..VOCAL_CONSOLE_VOICE_COUNT.min(VOCAL_HARMONY_VOICE_COUNT) {
        let src = &console.voices[idx];
        let dst = &mut doc.voices[idx];
        dst.enabled = src.enabled;
        dst.mute = src.mute;
        dst.solo = src.solo;
        dst.interval_semitones = src.interval_semitones;
        dst.formant_shift_cents = src.formant_shift_cents;
        dst.gain_db_q8 = (src.gain_db * 256.0).round() as i16;
        dst.pan_q12 = (src.pan * f32::from(MAX_Q12)).round() as i16;
    }

    doc.align_cfg.time_tightness_q12 =
        unit_to_q12(f32::from(console.align_panel.time_tightness_pct) / 100.0);
    doc.align_cfg.pitch_tightness_q12 =
        unit_to_q12(f32::from(console.align_panel.pitch_tightness_pct) / 100.0);
    doc.clamp_valid();

    canvas.root_pc = doc.macro_ctrl.root_pc;
    canvas.scale_mask_12 = doc.macro_ctrl.scale_mask_12;

    let selected_id = canvas.selected_blob_id;
    let active_blob = doc.blobs_by_track.get(&track_id).and_then(|list| {
        selected_id
            .and_then(|id| list.iter().find(|b| b.blob_id == id))
            .or_else(|| list.first())
    });
    bridge.publish_document(doc, active_blob);
}

#[must_use]
pub fn build_choir_dsp_config_from_studio_state(
    studio: &VocalHarmonyStudioState,
    lead_reference_midi: u8,
) -> VocalHarmonyConfig {
    let wet = (f64::from(studio.dry_wet_q12) / 4096.0).clamp(0.0, 1.0);
    let dry = if studio.lead_dry_passthrough {
        1.0
    } else {
        (1.0 - wet).clamp(0.0, 1.0)
    };
    let mut config = VocalHarmonyConfig {
        dry_mix: dry,
        wet_mix: wet,
        lead_dry_protect: studio.lead_dry_passthrough,
        breath_protection: BreathProtectionConfig {
            enabled: studio.breath_protection.enabled,
            sibilance_bypass_amount: (f64::from(studio.breath_protection.sibilance_bypass_q8)
                / 255.0)
                .clamp(0.0, 1.0),
            sibilance_threshold: 0.32,
            breath_floor_dbfs: f64::from(studio.breath_protection.breath_floor_dbfs_q8) / 256.0,
            unvoiced_dry_mix: (f64::from(studio.breath_protection.unvoiced_dry_mix_q8) / 255.0)
                .clamp(0.0, 1.0),
        },
        humanize: HumanizeConfig {
            pitch_cents_spread: f64::from(studio.humanize.pitch_cents_spread),
            timing_ms_spread: f64::from(studio.humanize.timing_ms_spread),
            formant_drift_cents: f64::from(studio.humanize.formant_drift_cents),
            mod_rate_hz: 0.85,
            seed: RenderSeed::new(studio.humanize.seed),
        },
        ..VocalHarmonyConfig::default()
    };

    for (slot, dst) in config
        .voices
        .iter_mut()
        .enumerate()
        .take(MAX_HARMONY_VOICES)
    {
        let slot_u8 = slot as u8;
        if let Some(src) = studio.voice(slot_u8) {
            let target_midi = (i16::from(lead_reference_midi) + i16::from(src.interval_semitones))
                .clamp(0, 127) as u8;
            *dst = VoiceParams {
                enabled: src.enabled,
                mute: src.mute,
                solo: src.solo,
                pitch_shift_cents: f64::from(src.interval_semitones) * 100.0
                    + f64::from(src.detune_cents),
                formant_shift_cents: f64::from(src.formant_shift_cents),
                throat_length_ratio: f64::from(src.throat_ratio_f32()),
                pan: f64::from(src.pan_f32()),
                depth: f64::from(src.depth_f32()),
                gain_db: f64::from(src.gain_dbfs_f32()),
                micro_delay_ms: f64::from(src.micro_delay_ms_f32()),
                target_midi_note: target_midi,
            };
        } else {
            dst.enabled = false;
        }
    }

    config.normalized()
}

pub fn sync_choir_views_from_studio_state(
    studio: &VocalHarmonyStudioState,
    telemetry: &VocalHarmonyTelemetrySnapshot,
    choir_stage: &mut VocalChoirStageUiState,
    choir_mixer: &mut VocalHarmonyMixerState,
) {
    let theme_id = choir_stage.theme_id;
    let selected = choir_stage.selected_voice_slot;
    choir_mixer.studio = studio.clamped();
    choir_mixer.telemetry = *telemetry;
    *choir_stage = VocalChoirStageUiState::from_studio_state_and_telemetry(
        theme_id,
        &choir_mixer.studio,
        telemetry,
        selected,
    );
}

#[must_use]
pub fn dispatch_choir_stage_action_bridged(
    studio: &mut VocalHarmonyStudioState,
    choir_stage: &mut VocalChoirStageUiState,
    choir_mixer: &mut VocalHarmonyMixerState,
    action: &VocalChoirStageAction,
) -> VocalHarmonyConfig {
    apply_stage_action(choir_stage, action);
    match *action {
        VocalChoirStageAction::SelectVoice(slot) => {
            if usize::from(slot) < MAX_HARMONY_VOICES {
                choir_mixer.selected_voice_slot = slot;
            }
        }
        VocalChoirStageAction::SelectLeadCenter => {}
        VocalChoirStageAction::MoveVoiceStage {
            slot,
            pan_norm,
            depth_norm,
        } => {
            if let Some(voice) = studio.voices.get_mut(&slot) {
                if pan_norm.is_finite() {
                    voice.pan_q12 = (pan_norm.clamp(-1.0, 1.0) * 4096.0).round() as i16;
                }
                if depth_norm.is_finite() {
                    voice.depth_q12 = (depth_norm.clamp(0.0, 1.0) * 4096.0).round() as u16;
                }
                voice.clamp_valid();
            }
            if usize::from(slot) < MAX_HARMONY_VOICES {
                choir_mixer.selected_voice_slot = slot;
            }
        }
        VocalChoirStageAction::ToggleBreathProtection => {
            studio.breath_protection.enabled = choir_stage.protection.enabled;
        }
    }
    studio.clamp_valid();
    choir_mixer.studio = studio.clone();
    choir_mixer.refresh_demo_telemetry();
    build_choir_dsp_config_from_studio_state(studio, choir_mixer.lead_reference_midi)
}

#[must_use]
pub fn dispatch_choir_mixer_action_bridged(
    studio: &mut VocalHarmonyStudioState,
    choir_stage: &mut VocalChoirStageUiState,
    choir_mixer: &mut VocalHarmonyMixerState,
    action: &VocalHarmonyMixerAction,
) -> VocalHarmonyConfig {
    let next_mixer = choir_mixer.apply_action(action);
    *studio = next_mixer.studio.clone();
    let telemetry = next_mixer.telemetry;
    let selected = Some(next_mixer.selected_voice_slot);
    let theme_id = choir_stage.theme_id;
    *choir_mixer = next_mixer;
    *choir_stage = VocalChoirStageUiState::from_studio_state_and_telemetry(
        theme_id, studio, &telemetry, selected,
    );
    build_choir_dsp_config_from_studio_state(studio, choir_mixer.lead_reference_midi)
}
