use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::electric_piano_model::{
    AbSlot, ElectricPianoEngineState, ElectricPianoModelError, ElectricPianoModelKind,
    ElectricPianoStudioState, PickupSwitchMode, TremoloMode,
};
use unbound_daw_core::electric_piano_studio_bridge::{
    apply_commercial_preset_to_state, save_project_electric_piano_state,
};
use unbound_daw_core::model::Project;
use unbound_daw_dsp::electric_piano_dsp::{
    DspEpnoModel, DspPickupSwitch, DspTremoloMode, EPNO_DSP_HARMONIC_BINS,
    ElectricPianoMeterSnapshot, ElectricPianoRtParams,
};
use unbound_daw_dsp::nodes::electric_piano_studio::{
    ElectricPianoStudioProcessor, core_studio_state_to_rt_params,
};

use crate::views::epno_pickup_action_canvas_ui::{
    EpnoCanvasIntent, EpnoCanvasModelKind, EpnoCanvasTelemetry, EpnoPickupCanvasState,
    apply_epno_canvas_intent,
};
use crate::views::epno_voicing_console_ui::{
    EPNO_PRESET_COUNT, EpnoAbSlot, EpnoConsoleIntent, EpnoConsoleState, EpnoKnobId, EpnoModelKind,
    EpnoPickupSwitchMode, EpnoTremoloMode, EpnoVoicingSlotState, apply_epno_console_intent,
};

pub struct ElectricPianoLockFreeBridge {
    param_gen: AtomicU64,
    applied_gen: AtomicU64,
    model: AtomicU32,
    horizontal_offset: AtomicU32,
    vertical_distance: AtomicU32,
    pickup_bias: AtomicU32,
    switch_mode: AtomicU32,
    hammer_hardness: AtomicU32,
    bell_mix: AtomicU32,
    damper_noise_level: AtomicU32,
    mechanical_click: AtomicU32,
    velocity_curve: AtomicU32,
    key_release_decay_ms: AtomicU32,
    drive_db: AtomicU32,
    bass_db: AtomicU32,
    treble_db: AtomicU32,
    tremolo_mode: AtomicU32,
    tremolo_rate_hz: AtomicU32,
    tremolo_depth: AtomicU32,
    stereo_spread: AtomicU32,
    decay_scale: AtomicU32,
    stereo_width: AtomicU32,
    tuning_cents: AtomicU32,
    output_trim_db: AtomicU32,
    sustain_pedal_down: AtomicBool,
    telemetry_gen: AtomicU64,
    tel_tine_displacement: AtomicU32,
    tel_harmonic_levels: [AtomicU32; EPNO_DSP_HARMONIC_BINS],
    tel_tremolo_phase_rad: AtomicU32,
    tel_active_voices: AtomicU32,
    tel_bark_intensity: AtomicU32,
    tel_output_peak_l: AtomicU32,
    tel_output_peak_r: AtomicU32,
}

impl Default for ElectricPianoLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ElectricPianoLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let defaults = ElectricPianoRtParams::default();
        let bridge = Self {
            param_gen: AtomicU64::new(0),
            applied_gen: AtomicU64::new(0),
            model: AtomicU32::new(dsp_model_to_u32(defaults.model)),
            horizontal_offset: AtomicU32::new(defaults.horizontal_offset.to_bits()),
            vertical_distance: AtomicU32::new(defaults.vertical_distance.to_bits()),
            pickup_bias: AtomicU32::new(defaults.pickup_bias.to_bits()),
            switch_mode: AtomicU32::new(dsp_switch_to_u32(defaults.switch_mode)),
            hammer_hardness: AtomicU32::new(defaults.hammer_hardness.to_bits()),
            bell_mix: AtomicU32::new(defaults.bell_mix.to_bits()),
            damper_noise_level: AtomicU32::new(defaults.damper_noise_level.to_bits()),
            mechanical_click: AtomicU32::new(defaults.mechanical_click.to_bits()),
            velocity_curve: AtomicU32::new(defaults.velocity_curve.to_bits()),
            key_release_decay_ms: AtomicU32::new(defaults.key_release_decay_ms.to_bits()),
            drive_db: AtomicU32::new(defaults.drive_db.to_bits()),
            bass_db: AtomicU32::new(defaults.bass_db.to_bits()),
            treble_db: AtomicU32::new(defaults.treble_db.to_bits()),
            tremolo_mode: AtomicU32::new(dsp_tremolo_to_u32(defaults.tremolo_mode)),
            tremolo_rate_hz: AtomicU32::new(defaults.tremolo_rate_hz.to_bits()),
            tremolo_depth: AtomicU32::new(defaults.tremolo_depth.to_bits()),
            stereo_spread: AtomicU32::new(defaults.stereo_spread.to_bits()),
            decay_scale: AtomicU32::new(defaults.decay_scale.to_bits()),
            stereo_width: AtomicU32::new(defaults.stereo_width.to_bits()),
            tuning_cents: AtomicU32::new(defaults.tuning_cents.to_bits()),
            output_trim_db: AtomicU32::new(defaults.output_trim_db.to_bits()),
            sustain_pedal_down: AtomicBool::new(false),
            telemetry_gen: AtomicU64::new(0),
            tel_tine_displacement: AtomicU32::new(0.0_f32.to_bits()),
            tel_harmonic_levels: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            tel_tremolo_phase_rad: AtomicU32::new(0.0_f32.to_bits()),
            tel_active_voices: AtomicU32::new(0),
            tel_bark_intensity: AtomicU32::new(0.0_f32.to_bits()),
            tel_output_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            tel_output_peak_r: AtomicU32::new(0.0_f32.to_bits()),
        };
        let _ = bridge.publish_rt_params(defaults, false);
        bridge
    }

    pub fn publish_studio_state(
        &self,
        state: &ElectricPianoStudioState,
        sustain_pedal_down: bool,
    ) -> u64 {
        let mut clean = state.clone();
        clean.sanitize();
        let params = core_studio_state_to_rt_params(&clean);
        self.publish_rt_params(params, sustain_pedal_down)
    }

    pub fn publish_rt_params(
        &self,
        params: ElectricPianoRtParams,
        sustain_pedal_down: bool,
    ) -> u64 {
        self.model
            .store(dsp_model_to_u32(params.model), Ordering::Relaxed);
        self.horizontal_offset
            .store(params.horizontal_offset.to_bits(), Ordering::Relaxed);
        self.vertical_distance
            .store(params.vertical_distance.to_bits(), Ordering::Relaxed);
        self.pickup_bias
            .store(params.pickup_bias.to_bits(), Ordering::Relaxed);
        self.switch_mode
            .store(dsp_switch_to_u32(params.switch_mode), Ordering::Relaxed);
        self.hammer_hardness
            .store(params.hammer_hardness.to_bits(), Ordering::Relaxed);
        self.bell_mix
            .store(params.bell_mix.to_bits(), Ordering::Relaxed);
        self.damper_noise_level
            .store(params.damper_noise_level.to_bits(), Ordering::Relaxed);
        self.mechanical_click
            .store(params.mechanical_click.to_bits(), Ordering::Relaxed);
        self.velocity_curve
            .store(params.velocity_curve.to_bits(), Ordering::Relaxed);
        self.key_release_decay_ms
            .store(params.key_release_decay_ms.to_bits(), Ordering::Relaxed);
        self.drive_db
            .store(params.drive_db.to_bits(), Ordering::Relaxed);
        self.bass_db
            .store(params.bass_db.to_bits(), Ordering::Relaxed);
        self.treble_db
            .store(params.treble_db.to_bits(), Ordering::Relaxed);
        self.tremolo_mode
            .store(dsp_tremolo_to_u32(params.tremolo_mode), Ordering::Relaxed);
        self.tremolo_rate_hz
            .store(params.tremolo_rate_hz.to_bits(), Ordering::Relaxed);
        self.tremolo_depth
            .store(params.tremolo_depth.to_bits(), Ordering::Relaxed);
        self.stereo_spread
            .store(params.stereo_spread.to_bits(), Ordering::Relaxed);
        self.decay_scale
            .store(params.decay_scale.to_bits(), Ordering::Relaxed);
        self.stereo_width
            .store(params.stereo_width.to_bits(), Ordering::Relaxed);
        self.tuning_cents
            .store(params.tuning_cents.to_bits(), Ordering::Relaxed);
        self.output_trim_db
            .store(params.output_trim_db.to_bits(), Ordering::Relaxed);
        self.sustain_pedal_down
            .store(sustain_pedal_down, Ordering::Relaxed);
        self.param_gen.fetch_add(1, Ordering::Release) + 1
    }

    pub fn apply_pending_params_rt(&self, processor: &mut ElectricPianoStudioProcessor) -> bool {
        let latest = self.param_gen.load(Ordering::Acquire);
        let applied = self.applied_gen.load(Ordering::Relaxed);
        if latest == applied {
            return false;
        }
        let params = ElectricPianoRtParams {
            model: u32_to_dsp_model(self.model.load(Ordering::Relaxed)),
            horizontal_offset: f32::from_bits(self.horizontal_offset.load(Ordering::Relaxed)),
            vertical_distance: f32::from_bits(self.vertical_distance.load(Ordering::Relaxed)),
            pickup_bias: f32::from_bits(self.pickup_bias.load(Ordering::Relaxed)),
            switch_mode: u32_to_dsp_switch(self.switch_mode.load(Ordering::Relaxed)),
            hammer_hardness: f32::from_bits(self.hammer_hardness.load(Ordering::Relaxed)),
            bell_mix: f32::from_bits(self.bell_mix.load(Ordering::Relaxed)),
            damper_noise_level: f32::from_bits(self.damper_noise_level.load(Ordering::Relaxed)),
            mechanical_click: f32::from_bits(self.mechanical_click.load(Ordering::Relaxed)),
            velocity_curve: f32::from_bits(self.velocity_curve.load(Ordering::Relaxed)),
            key_release_decay_ms: f32::from_bits(self.key_release_decay_ms.load(Ordering::Relaxed)),
            drive_db: f32::from_bits(self.drive_db.load(Ordering::Relaxed)),
            bass_db: f32::from_bits(self.bass_db.load(Ordering::Relaxed)),
            treble_db: f32::from_bits(self.treble_db.load(Ordering::Relaxed)),
            tremolo_mode: u32_to_dsp_tremolo(self.tremolo_mode.load(Ordering::Relaxed)),
            tremolo_rate_hz: f32::from_bits(self.tremolo_rate_hz.load(Ordering::Relaxed)),
            tremolo_depth: f32::from_bits(self.tremolo_depth.load(Ordering::Relaxed)),
            stereo_spread: f32::from_bits(self.stereo_spread.load(Ordering::Relaxed)),
            decay_scale: f32::from_bits(self.decay_scale.load(Ordering::Relaxed)),
            stereo_width: f32::from_bits(self.stereo_width.load(Ordering::Relaxed)),
            tuning_cents: f32::from_bits(self.tuning_cents.load(Ordering::Relaxed)),
            output_trim_db: f32::from_bits(self.output_trim_db.load(Ordering::Relaxed)),
        };
        processor.apply_rt_params(params);
        processor.set_sustain_pedal(self.sustain_pedal_down.load(Ordering::Relaxed));
        self.applied_gen.store(latest, Ordering::Release);
        true
    }

    pub fn publish_telemetry_rt(&self, snap: &ElectricPianoMeterSnapshot) -> u64 {
        self.tel_tine_displacement
            .store(snap.tine_displacement.to_bits(), Ordering::Relaxed);
        for (dst, &val) in self
            .tel_harmonic_levels
            .iter()
            .zip(snap.harmonic_levels.iter())
        {
            dst.store(val.to_bits(), Ordering::Relaxed);
        }
        self.tel_tremolo_phase_rad
            .store(snap.tremolo_phase_rad.to_bits(), Ordering::Relaxed);
        self.tel_active_voices
            .store(u32::from(snap.active_voices), Ordering::Relaxed);
        self.tel_bark_intensity
            .store(snap.bark_intensity.to_bits(), Ordering::Relaxed);
        self.tel_output_peak_l
            .store(snap.output_peak_l.to_bits(), Ordering::Relaxed);
        self.tel_output_peak_r
            .store(snap.output_peak_r.to_bits(), Ordering::Relaxed);
        self.telemetry_gen.fetch_add(1, Ordering::Release) + 1
    }

    #[must_use]
    pub fn read_telemetry(&self) -> ElectricPianoMeterSnapshot {
        let _ = self.telemetry_gen.load(Ordering::Acquire);
        let harmonic_levels = std::array::from_fn(|i| {
            f32::from_bits(self.tel_harmonic_levels[i].load(Ordering::Relaxed))
        });
        ElectricPianoMeterSnapshot {
            tine_displacement: f32::from_bits(self.tel_tine_displacement.load(Ordering::Relaxed)),
            harmonic_levels,
            tremolo_phase_rad: f32::from_bits(self.tel_tremolo_phase_rad.load(Ordering::Relaxed)),
            active_voices: self.tel_active_voices.load(Ordering::Relaxed).min(32) as u8,
            bark_intensity: f32::from_bits(self.tel_bark_intensity.load(Ordering::Relaxed)),
            output_peak_l: f32::from_bits(self.tel_output_peak_l.load(Ordering::Relaxed)),
            output_peak_r: f32::from_bits(self.tel_output_peak_r.load(Ordering::Relaxed)),
        }
    }

    #[must_use]
    pub fn param_generation(&self) -> u64 {
        self.param_gen.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_gen.load(Ordering::Acquire)
    }
}

pub fn sync_views_from_core_state(
    state: &ElectricPianoStudioState,
    canvas: &mut EpnoPickupCanvasState,
    console: &mut EpnoConsoleState,
) {
    let active = state.active_engine();
    canvas.model = map_core_model_to_canvas(active.model);
    canvas.horizontal_offset = active.pickup.horizontal_offset;
    canvas.vertical_distance = active.pickup.vertical_distance;
    canvas.pickup_bias = active.pickup.pickup_bias;
    canvas.velocity_curve = active.action.velocity_curve;
    canvas.hammer_hardness = active.action.hammer_hardness;
    canvas.tremolo_depth = active.preamp.tremolo_depth;
    canvas.tremolo_rate_hz = active.preamp.tremolo_rate_hz;
    canvas.stereo_spread = active.preamp.stereo_spread;
    canvas.telemetry.bark_intensity = canvas.computed_bark_intensity();

    console.active_slot = map_core_slot_to_console(state.active_slot);
    let keep_sustain_a = console.slot_a.sustain_pedal_down;
    let keep_sustain_b = console.slot_b.sustain_pedal_down;
    console.slot_a = engine_to_console_slot(&state.slot_a, keep_sustain_a);
    console.slot_b = engine_to_console_slot(&state.slot_b, keep_sustain_b);
    console.audition_note = state.selected_preview_note.clamp(21, 108);
}

pub fn apply_telemetry_to_canvas(
    snap: &ElectricPianoMeterSnapshot,
    canvas: &mut EpnoPickupCanvasState,
) {
    canvas.telemetry = EpnoCanvasTelemetry {
        tine_displacement: snap.tine_displacement,
        harmonic_levels: snap.harmonic_levels,
        tremolo_phase_rad: snap.tremolo_phase_rad,
        active_voices: snap.active_voices,
        bark_intensity: snap.bark_intensity,
        output_peak_l: snap.output_peak_l,
        output_peak_r: snap.output_peak_r,
    }
    .sanitized();
}

pub fn dispatch_canvas_intent_to_core(
    state: &mut ElectricPianoStudioState,
    canvas: &mut EpnoPickupCanvasState,
    console: &mut EpnoConsoleState,
    intent: EpnoCanvasIntent,
) {
    apply_epno_canvas_intent(canvas, intent);
    let engine = state.active_engine_mut();
    match intent {
        EpnoCanvasIntent::DragPickupCrosshair { .. } | EpnoCanvasIntent::ResetPickupGeometry => {
            engine.pickup.horizontal_offset = canvas.horizontal_offset;
            engine.pickup.vertical_distance = canvas.vertical_distance;
        }
        EpnoCanvasIntent::SelectModel(model) => {
            engine.model = map_canvas_model_to_core(model);
        }
        EpnoCanvasIntent::SetVelocityCurve(_) => {
            engine.action.velocity_curve = canvas.velocity_curve;
        }
    }
    state.sanitize();
    sync_views_from_core_state(state, canvas, console);
}

pub fn dispatch_console_intent_to_core(
    state: &mut ElectricPianoStudioState,
    canvas: &mut EpnoPickupCanvasState,
    console: &mut EpnoConsoleState,
    intent: EpnoConsoleIntent,
) {
    apply_epno_console_intent(console, intent);
    match intent {
        EpnoConsoleIntent::SelectModel(model) => {
            state.active_engine_mut().model = map_console_model_to_core(model);
        }
        EpnoConsoleIntent::SelectCategory(_)
        | EpnoConsoleIntent::SelectPreset(_)
        | EpnoConsoleIntent::StepPreset(_) => {
            let preset_id = (console.active().active_preset_index % EPNO_PRESET_COUNT) as u16 + 1;
            let _ = apply_commercial_preset_to_state(state, preset_id);
        }
        EpnoConsoleIntent::SwitchAbSlot(slot) => {
            state.switch_slot(map_console_slot_to_core(slot));
        }
        EpnoConsoleIntent::CopyActiveSlotToOther => {
            state.copy_active_to_inactive();
        }
        EpnoConsoleIntent::SelectPickupSwitch(mode) => {
            state.active_engine_mut().pickup.switch_mode = map_console_switch_to_core(mode);
        }
        EpnoConsoleIntent::SelectTremoloMode(mode) => {
            state.active_engine_mut().preamp.tremolo_mode = map_console_tremolo_to_core(mode);
        }
        EpnoConsoleIntent::ToggleSustainPedal => {}
        EpnoConsoleIntent::TriggerAuditionNote(note) => {
            state.selected_preview_note = note.clamp(21, 108);
        }
        EpnoConsoleIntent::SetKnobValue { knob, .. } | EpnoConsoleIntent::ResetKnob(knob) => {
            let val = console.active().knob_value(knob);
            let engine = state.active_engine_mut();
            match knob {
                EpnoKnobId::HammerHardness => engine.action.hammer_hardness = val,
                EpnoKnobId::BellMix => engine.action.bell_mix = val,
                EpnoKnobId::DamperNoise => engine.action.damper_noise_level = val,
                EpnoKnobId::PreampDriveDb => engine.preamp.drive_db = val,
                EpnoKnobId::TremoloRateHz => engine.preamp.tremolo_rate_hz = val,
                EpnoKnobId::TremoloDepth => engine.preamp.tremolo_depth = val,
            }
        }
    }
    state.sanitize();
    sync_views_from_core_state(state, canvas, console);
}

pub fn persist_studio_state_and_publish(
    project: &mut Project,
    state: &ElectricPianoStudioState,
    sustain_pedal_down: bool,
    bridge: &ElectricPianoLockFreeBridge,
) -> Result<u64, ElectricPianoModelError> {
    let checksum = save_project_electric_piano_state(project, state)?;
    let _ = bridge.publish_studio_state(state, sustain_pedal_down);
    Ok(checksum)
}

fn engine_to_console_slot(
    engine: &ElectricPianoEngineState,
    sustain_pedal_down: bool,
) -> EpnoVoicingSlotState {
    let preset_idx = if engine.active_preset_id > 0 {
        usize::from(engine.active_preset_id - 1) % EPNO_PRESET_COUNT
    } else {
        0
    };
    EpnoVoicingSlotState {
        model: map_core_model_to_console(engine.model),
        active_category: preset_idx / 4,
        active_preset_index: preset_idx,
        pickup_switch: map_core_switch_to_console(engine.pickup.switch_mode),
        tremolo_mode: map_core_tremolo_to_console(engine.preamp.tremolo_mode),
        sustain_pedal_down,
        hammer_hardness: EpnoKnobId::HammerHardness.clamp(engine.action.hammer_hardness),
        bell_mix: EpnoKnobId::BellMix.clamp(engine.action.bell_mix),
        damper_noise: EpnoKnobId::DamperNoise.clamp(engine.action.damper_noise_level),
        preamp_drive_db: EpnoKnobId::PreampDriveDb.clamp(engine.preamp.drive_db),
        tremolo_rate_hz: EpnoKnobId::TremoloRateHz.clamp(engine.preamp.tremolo_rate_hz),
        tremolo_depth: EpnoKnobId::TremoloDepth.clamp(engine.preamp.tremolo_depth),
    }
}

const fn dsp_model_to_u32(v: DspEpnoModel) -> u32 {
    match v {
        DspEpnoModel::Stage1973Tine => 0,
        DspEpnoModel::MarkI1978Bark => 1,
        DspEpnoModel::Reed200AClassic => 2,
        DspEpnoModel::ClavinetD6Funk => 3,
    }
}

const fn u32_to_dsp_model(v: u32) -> DspEpnoModel {
    match v {
        0 => DspEpnoModel::Stage1973Tine,
        1 => DspEpnoModel::MarkI1978Bark,
        2 => DspEpnoModel::Reed200AClassic,
        _ => DspEpnoModel::ClavinetD6Funk,
    }
}

const fn dsp_switch_to_u32(v: DspPickupSwitch) -> u32 {
    match v {
        DspPickupSwitch::FullPass => 0,
        DspPickupSwitch::LowCut => 1,
        DspPickupSwitch::MidScoop => 2,
        DspPickupSwitch::BrightBoost => 3,
    }
}

const fn u32_to_dsp_switch(v: u32) -> DspPickupSwitch {
    match v {
        0 => DspPickupSwitch::FullPass,
        1 => DspPickupSwitch::LowCut,
        2 => DspPickupSwitch::MidScoop,
        _ => DspPickupSwitch::BrightBoost,
    }
}

const fn dsp_tremolo_to_u32(v: DspTremoloMode) -> u32 {
    match v {
        DspTremoloMode::Off => 0,
        DspTremoloMode::MonoBiasTremolo => 1,
        DspTremoloMode::StereoAutoPan => 2,
        DspTremoloMode::HarmonicTremolo => 3,
    }
}

const fn u32_to_dsp_tremolo(v: u32) -> DspTremoloMode {
    match v {
        0 => DspTremoloMode::Off,
        1 => DspTremoloMode::MonoBiasTremolo,
        2 => DspTremoloMode::StereoAutoPan,
        _ => DspTremoloMode::HarmonicTremolo,
    }
}

const fn map_core_model_to_canvas(v: ElectricPianoModelKind) -> EpnoCanvasModelKind {
    match v {
        ElectricPianoModelKind::Stage1973Tine => EpnoCanvasModelKind::Stage1973Tine,
        ElectricPianoModelKind::MarkI1978Bark => EpnoCanvasModelKind::MarkI1978Bark,
        ElectricPianoModelKind::Reed200AClassic => EpnoCanvasModelKind::Reed200AClassic,
        ElectricPianoModelKind::ClavinetD6Funk => EpnoCanvasModelKind::ClavinetD6Funk,
    }
}

const fn map_canvas_model_to_core(v: EpnoCanvasModelKind) -> ElectricPianoModelKind {
    match v {
        EpnoCanvasModelKind::Stage1973Tine => ElectricPianoModelKind::Stage1973Tine,
        EpnoCanvasModelKind::MarkI1978Bark => ElectricPianoModelKind::MarkI1978Bark,
        EpnoCanvasModelKind::Reed200AClassic => ElectricPianoModelKind::Reed200AClassic,
        EpnoCanvasModelKind::ClavinetD6Funk => ElectricPianoModelKind::ClavinetD6Funk,
    }
}

const fn map_core_model_to_console(v: ElectricPianoModelKind) -> EpnoModelKind {
    match v {
        ElectricPianoModelKind::Stage1973Tine => EpnoModelKind::Stage1973Tine,
        ElectricPianoModelKind::MarkI1978Bark => EpnoModelKind::MarkI1978Bark,
        ElectricPianoModelKind::Reed200AClassic => EpnoModelKind::Reed200AClassic,
        ElectricPianoModelKind::ClavinetD6Funk => EpnoModelKind::ClavinetD6Funk,
    }
}

const fn map_console_model_to_core(v: EpnoModelKind) -> ElectricPianoModelKind {
    match v {
        EpnoModelKind::Stage1973Tine => ElectricPianoModelKind::Stage1973Tine,
        EpnoModelKind::MarkI1978Bark => ElectricPianoModelKind::MarkI1978Bark,
        EpnoModelKind::Reed200AClassic => ElectricPianoModelKind::Reed200AClassic,
        EpnoModelKind::ClavinetD6Funk => ElectricPianoModelKind::ClavinetD6Funk,
    }
}

const fn map_core_slot_to_console(v: AbSlot) -> EpnoAbSlot {
    match v {
        AbSlot::SlotA => EpnoAbSlot::SlotA,
        AbSlot::SlotB => EpnoAbSlot::SlotB,
    }
}

const fn map_console_slot_to_core(v: EpnoAbSlot) -> AbSlot {
    match v {
        EpnoAbSlot::SlotA => AbSlot::SlotA,
        EpnoAbSlot::SlotB => AbSlot::SlotB,
    }
}

const fn map_core_switch_to_console(v: PickupSwitchMode) -> EpnoPickupSwitchMode {
    match v {
        PickupSwitchMode::FullPass => EpnoPickupSwitchMode::FullPass,
        PickupSwitchMode::LowCut => EpnoPickupSwitchMode::LowCut,
        PickupSwitchMode::MidScoop => EpnoPickupSwitchMode::MidScoop,
        PickupSwitchMode::BrightBoost => EpnoPickupSwitchMode::BrightBoost,
    }
}

const fn map_console_switch_to_core(v: EpnoPickupSwitchMode) -> PickupSwitchMode {
    match v {
        EpnoPickupSwitchMode::FullPass => PickupSwitchMode::FullPass,
        EpnoPickupSwitchMode::LowCut => PickupSwitchMode::LowCut,
        EpnoPickupSwitchMode::MidScoop => PickupSwitchMode::MidScoop,
        EpnoPickupSwitchMode::BrightBoost => PickupSwitchMode::BrightBoost,
    }
}

const fn map_core_tremolo_to_console(v: TremoloMode) -> EpnoTremoloMode {
    match v {
        TremoloMode::Off => EpnoTremoloMode::Off,
        TremoloMode::MonoBiasTremolo => EpnoTremoloMode::MonoBiasTremolo,
        TremoloMode::StereoAutoPan => EpnoTremoloMode::StereoAutoPan,
        TremoloMode::HarmonicTremolo => EpnoTremoloMode::HarmonicTremolo,
    }
}

const fn map_console_tremolo_to_core(v: EpnoTremoloMode) -> TremoloMode {
    match v {
        EpnoTremoloMode::Off => TremoloMode::Off,
        EpnoTremoloMode::MonoBiasTremolo => TremoloMode::MonoBiasTremolo,
        EpnoTremoloMode::StereoAutoPan => TremoloMode::StereoAutoPan,
        EpnoTremoloMode::HarmonicTremolo => TremoloMode::HarmonicTremolo,
    }
}
