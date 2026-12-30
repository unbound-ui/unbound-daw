use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::model::Project;
use unbound_daw_core::organ_rotary_planner::COMMERCIAL_ORGAN_PRESET_COUNT;
use unbound_daw_core::tonewheel_organ_model::{
    AbSlot, ORGAN_DRAWBAR_COUNT, ORGAN_DRAWBAR_MAX_STEP, OrganManualKind, OrganModelError,
    OrganStudioState, PercussionHarmonic, RotarySpeedMode, ScannerVibratoMode, TonewheelModelKind,
};
use unbound_daw_core::tonewheel_organ_studio_bridge::{
    apply_commercial_preset_to_studio, evaluate_studio_tube_crossover_curves,
    find_commercial_preset, save_project_organ_studio_state,
};
use unbound_daw_dsp::nodes::tonewheel_organ_studio::{
    TonewheelOrganStudioProcessor, core_studio_to_dsp_params,
};
use unbound_daw_dsp::tonewheel_rotary_dsp::{DspOrganRotaryParams, OrganRotaryMeterSnapshot};

use crate::views::organ_drawbar_rotary_canvas_ui::{
    ORGAN_CANVAS_DRAWBAR_COUNT, OrganCanvasAction, OrganCanvasRotarySpeed, OrganCanvasViewState,
};
use crate::views::organ_register_console_ui::{
    OrganConsoleAction, OrganConsoleViewState, knob_default, knob_from_normalized,
};

#[derive(Debug, Default)]
pub struct TonewheelOrganStudioLockFreeBridge {
    param_generation: AtomicU64,
    applied_generation: AtomicU64,
    telemetry_generation: AtomicU64,
    drawbars_packed: AtomicU64,
    flags_packed: AtomicU32,
    tube_drive_bits: AtomicU32,
    swell_pedal_bits: AtomicU32,
    key_click_bits: AtomicU32,
    leakage_bits: AtomicU32,
    horn_accel_bits: AtomicU32,
    crossover_hz_bits: AtomicU32,
    mic_angle_bits: AtomicU32,
    wet_mix_bits: AtomicU32,
    output_trim_bits: AtomicU32,
    harmonic_bits: [AtomicU32; ORGAN_DRAWBAR_COUNT],
    horn_angle_bits: AtomicU32,
    drum_angle_bits: AtomicU32,
    horn_rpm_bits: AtomicU32,
    drum_rpm_bits: AtomicU32,
    tube_sat_bits: AtomicU32,
    active_keys: AtomicU32,
    peak_l_bits: AtomicU32,
    peak_r_bits: AtomicU32,
}

impl TonewheelOrganStudioLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let bridge = Self::default();
        bridge.publish_core_state(&OrganStudioState::default());
        bridge
    }

    pub fn publish_core_state(&self, state: &OrganStudioState) {
        let params = core_studio_to_dsp_params(state);
        self.publish_dsp_params(&params);
    }

    pub fn publish_dsp_params(&self, params: &DspOrganRotaryParams) {
        let mut drawbars: u64 = 0;
        for (i, &step) in params.upper_drawbars.iter().enumerate() {
            drawbars |= u64::from(step.min(ORGAN_DRAWBAR_MAX_STEP)) << (i * 4);
        }
        let model_bits = match params.tonewheel_model {
            unbound_daw_dsp::tonewheel_rotary_dsp::DspTonewheelModel::Vintage1958B3 => 0u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspTonewheelModel::Clean1965A100 => 1u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspTonewheelModel::MellowC3 => 2u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspTonewheelModel::StudioModernEqual => 3u32,
        };
        let speed_bits = match params.rotary_speed {
            unbound_daw_dsp::tonewheel_rotary_dsp::DspRotarySpeed::BrakeStop => 0u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspRotarySpeed::ChoraleSlow => 1u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspRotarySpeed::TremoloFast => 2u32,
        };
        let scanner_bits = match params.scanner_mode {
            unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Off => 0u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Vibrato1 => 1u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Vibrato2 => 2u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Vibrato3 => 3u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Chorus1 => 4u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Chorus2 => 5u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Chorus3 => 6u32,
        };
        let cab_bits = match params.cabinet {
            unbound_daw_dsp::tonewheel_rotary_dsp::DspRotaryCabinet::Classic122Wood => 0u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspRotaryCabinet::Studio147Bright => 1u32,
            unbound_daw_dsp::tonewheel_rotary_dsp::DspRotaryCabinet::DirectLineBypass => 2u32,
        };
        let mut flags = model_bits | (speed_bits << 2) | (scanner_bits << 4) | (cab_bits << 8);
        if params.percussion_enabled {
            flags |= 1 << 10;
        }
        if params.percussion_third {
            flags |= 1 << 11;
        }
        if params.percussion_fast {
            flags |= 1 << 12;
        }
        if params.percussion_soft {
            flags |= 1 << 13;
        }
        if params.scanner_enabled {
            flags |= 1 << 14;
        }

        self.drawbars_packed.store(drawbars, Ordering::Relaxed);
        self.flags_packed.store(flags, Ordering::Relaxed);
        self.tube_drive_bits
            .store(params.tube_drive_db.to_bits(), Ordering::Relaxed);
        self.swell_pedal_bits
            .store(params.swell_pedal.to_bits(), Ordering::Relaxed);
        self.key_click_bits
            .store(params.key_click_level.to_bits(), Ordering::Relaxed);
        self.leakage_bits
            .store(params.tonewheel_leakage.to_bits(), Ordering::Relaxed);
        self.horn_accel_bits
            .store(params.horn_accel_sec.to_bits(), Ordering::Relaxed);
        self.crossover_hz_bits
            .store(params.crossover_hz.to_bits(), Ordering::Relaxed);
        self.mic_angle_bits
            .store(params.mic_angle_deg.to_bits(), Ordering::Relaxed);
        self.wet_mix_bits
            .store(params.wet_mix.to_bits(), Ordering::Relaxed);
        self.output_trim_bits
            .store(params.output_trim_db.to_bits(), Ordering::Relaxed);
        self.param_generation.fetch_add(1, Ordering::Release);
    }

    pub fn apply_pending_params_rt(&self, processor: &mut TonewheelOrganStudioProcessor) -> bool {
        let generation = self.param_generation.load(Ordering::Acquire);
        let applied = self.applied_generation.load(Ordering::Relaxed);
        if generation == applied {
            return false;
        }
        let mut params = *processor.params();
        let drawbars = self.drawbars_packed.load(Ordering::Relaxed);
        for (i, slot) in params.upper_drawbars.iter_mut().enumerate() {
            *slot = (((drawbars >> (i * 4)) & 0xF) as u8).min(ORGAN_DRAWBAR_MAX_STEP);
        }
        let flags = self.flags_packed.load(Ordering::Relaxed);
        params.tonewheel_model = match flags & 0x3 {
            0 => unbound_daw_dsp::tonewheel_rotary_dsp::DspTonewheelModel::Vintage1958B3,
            1 => unbound_daw_dsp::tonewheel_rotary_dsp::DspTonewheelModel::Clean1965A100,
            2 => unbound_daw_dsp::tonewheel_rotary_dsp::DspTonewheelModel::MellowC3,
            _ => unbound_daw_dsp::tonewheel_rotary_dsp::DspTonewheelModel::StudioModernEqual,
        };
        params.rotary_speed = match (flags >> 2) & 0x3 {
            0 => unbound_daw_dsp::tonewheel_rotary_dsp::DspRotarySpeed::BrakeStop,
            1 => unbound_daw_dsp::tonewheel_rotary_dsp::DspRotarySpeed::ChoraleSlow,
            _ => unbound_daw_dsp::tonewheel_rotary_dsp::DspRotarySpeed::TremoloFast,
        };
        params.scanner_mode = match (flags >> 4) & 0xF {
            0 => unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Off,
            1 => unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Vibrato1,
            2 => unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Vibrato2,
            3 => unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Vibrato3,
            4 => unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Chorus1,
            5 => unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Chorus2,
            _ => unbound_daw_dsp::tonewheel_rotary_dsp::DspScannerMode::Chorus3,
        };
        params.cabinet = match (flags >> 8) & 0x3 {
            0 => unbound_daw_dsp::tonewheel_rotary_dsp::DspRotaryCabinet::Classic122Wood,
            1 => unbound_daw_dsp::tonewheel_rotary_dsp::DspRotaryCabinet::Studio147Bright,
            _ => unbound_daw_dsp::tonewheel_rotary_dsp::DspRotaryCabinet::DirectLineBypass,
        };
        params.percussion_enabled = (flags & (1 << 10)) != 0;
        params.percussion_third = (flags & (1 << 11)) != 0;
        params.percussion_fast = (flags & (1 << 12)) != 0;
        params.percussion_soft = (flags & (1 << 13)) != 0;
        params.scanner_enabled = (flags & (1 << 14)) != 0;

        params.tube_drive_db = f32::from_bits(self.tube_drive_bits.load(Ordering::Relaxed));
        params.swell_pedal = f32::from_bits(self.swell_pedal_bits.load(Ordering::Relaxed));
        params.key_click_level = f32::from_bits(self.key_click_bits.load(Ordering::Relaxed));
        params.tonewheel_leakage = f32::from_bits(self.leakage_bits.load(Ordering::Relaxed));
        params.horn_accel_sec = f32::from_bits(self.horn_accel_bits.load(Ordering::Relaxed));
        params.crossover_hz = f32::from_bits(self.crossover_hz_bits.load(Ordering::Relaxed));
        params.mic_angle_deg = f32::from_bits(self.mic_angle_bits.load(Ordering::Relaxed));
        params.wet_mix = f32::from_bits(self.wet_mix_bits.load(Ordering::Relaxed));
        params.output_trim_db = f32::from_bits(self.output_trim_bits.load(Ordering::Relaxed));

        processor.update_dsp_params(&params);
        self.applied_generation.store(generation, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, snap: &OrganRotaryMeterSnapshot) {
        for (slot, &level) in self
            .harmonic_bits
            .iter()
            .zip(snap.harmonic_bar_levels.iter())
        {
            slot.store(level.to_bits(), Ordering::Relaxed);
        }
        self.horn_angle_bits
            .store(snap.horn_angle_rad.to_bits(), Ordering::Relaxed);
        self.drum_angle_bits
            .store(snap.drum_angle_rad.to_bits(), Ordering::Relaxed);
        self.horn_rpm_bits
            .store(snap.horn_rpm.to_bits(), Ordering::Relaxed);
        self.drum_rpm_bits
            .store(snap.drum_rpm.to_bits(), Ordering::Relaxed);
        self.tube_sat_bits
            .store(snap.tube_saturation_ratio.to_bits(), Ordering::Relaxed);
        self.active_keys
            .store(u32::from(snap.active_keys), Ordering::Relaxed);
        self.peak_l_bits
            .store(snap.output_peak_l.to_bits(), Ordering::Relaxed);
        self.peak_r_bits
            .store(snap.output_peak_r.to_bits(), Ordering::Relaxed);
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> OrganRotaryMeterSnapshot {
        let _ = self.telemetry_generation.load(Ordering::Acquire);
        let harmonic_bar_levels = std::array::from_fn(|i| {
            let v = f32::from_bits(self.harmonic_bits[i].load(Ordering::Relaxed));
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        OrganRotaryMeterSnapshot {
            harmonic_bar_levels,
            horn_angle_rad: f32::from_bits(self.horn_angle_bits.load(Ordering::Relaxed)),
            drum_angle_rad: f32::from_bits(self.drum_angle_bits.load(Ordering::Relaxed)),
            horn_rpm: f32::from_bits(self.horn_rpm_bits.load(Ordering::Relaxed)),
            drum_rpm: f32::from_bits(self.drum_rpm_bits.load(Ordering::Relaxed)),
            tube_saturation_ratio: f32::from_bits(self.tube_sat_bits.load(Ordering::Relaxed)),
            active_keys: (self.active_keys.load(Ordering::Relaxed).min(61)) as u8,
            output_peak_l: f32::from_bits(self.peak_l_bits.load(Ordering::Relaxed)),
            output_peak_r: f32::from_bits(self.peak_r_bits.load(Ordering::Relaxed)),
        }
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_generation.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn param_generation(&self) -> u64 {
        self.param_generation.load(Ordering::Acquire)
    }
}

pub fn sync_views_from_core_state(
    core: &OrganStudioState,
    canvas: &mut OrganCanvasViewState,
    console: &mut OrganConsoleViewState,
) {
    let engine = core.active_engine();
    let active_drawbars = match core.active_manual {
        OrganManualKind::Upper => engine.upper_drawbars,
        OrganManualKind::Lower => engine.lower_drawbars,
        OrganManualKind::Pedal => [
            engine.pedal_drawbars[0],
            0,
            engine.pedal_drawbars[1],
            0,
            0,
            0,
            0,
            0,
            0,
        ],
    };

    canvas.drawbar_steps = active_drawbars;
    canvas.selected_drawbar =
        usize::from(core.selected_drawbar).min(ORGAN_CANVAS_DRAWBAR_COUNT - 1);
    canvas.active_manual_index = match core.active_manual {
        OrganManualKind::Upper => 0,
        OrganManualKind::Lower => 1,
        OrganManualKind::Pedal => 2,
    };
    canvas.rotary_speed = match engine.rotary.speed_mode {
        RotarySpeedMode::BrakeStop => OrganCanvasRotarySpeed::BrakeStop,
        RotarySpeedMode::ChoraleSlow => OrganCanvasRotarySpeed::ChoraleSlow,
        RotarySpeedMode::TremoloFast => OrganCanvasRotarySpeed::TremoloFast,
    };
    canvas.mic_angle_deg = engine.rotary.mic_angle_deg;
    canvas.tube_drive_db = engine.tube_drive_db;
    canvas.crossover_hz = engine.rotary.crossover_hz;

    let curves = evaluate_studio_tube_crossover_curves(engine);
    canvas.transfer_curve = curves.transfer_out;
    canvas.horn_hp_curve_db = curves.horn_hp_db;
    canvas.drum_lp_curve_db = curves.drum_lp_db;

    let preset_id = engine
        .active_preset_id
        .min((COMMERCIAL_ORGAN_PRESET_COUNT - 1) as u16);
    console.active_preset_id = preset_id;
    console.active_category_index = (preset_id / 4) as u8;
    console.active_preset_name_zh = find_commercial_preset(preset_id)
        .map_or("经典三音栓爵士", |preset| preset.name_zh)
        .to_string();
    console.active_ab_slot = match core.active_slot {
        AbSlot::SlotA => 0,
        AbSlot::SlotB => 1,
    };
    console.tonewheel_model_index = match engine.tonewheel_model {
        TonewheelModelKind::Vintage1958B3 => 0,
        TonewheelModelKind::Clean1965A100 => 1,
        TonewheelModelKind::MellowC3 => 2,
        TonewheelModelKind::StudioModernEqual => 3,
    };
    console.active_manual_index = canvas.active_manual_index;
    console.rotary_speed_index = match engine.rotary.speed_mode {
        RotarySpeedMode::BrakeStop => 0,
        RotarySpeedMode::ChoraleSlow => 1,
        RotarySpeedMode::TremoloFast => 2,
    };
    console.percussion_enabled = engine.percussion.enabled;
    console.percussion_soft = engine.percussion.soft_volume;
    console.percussion_fast = engine.percussion.fast_decay;
    console.percussion_third = engine.percussion.harmonic == PercussionHarmonic::Third;
    console.scanner_mode_index = match engine.scanner_mode {
        ScannerVibratoMode::Off => 0,
        ScannerVibratoMode::Vibrato1 => 1,
        ScannerVibratoMode::Vibrato2 => 2,
        ScannerVibratoMode::Vibrato3 => 3,
        ScannerVibratoMode::Chorus1 => 4,
        ScannerVibratoMode::Chorus2 => 5,
        ScannerVibratoMode::Chorus3 => 6,
    };
    console.scanner_upper_enabled = engine.scanner_upper_enabled;
    console.scanner_lower_enabled = engine.scanner_lower_enabled;
    console.tube_drive_db = engine.tube_drive_db;
    console.key_click_level = engine.key_click_level;
    console.tonewheel_leakage = engine.tonewheel_leakage;
    console.horn_accel_sec = engine.rotary.horn_accel_sec;
    console.mic_angle_deg = engine.rotary.mic_angle_deg;
    console.wet_mix = engine.rotary.wet_mix;
}

pub fn feed_telemetry_to_canvas(
    snap: &OrganRotaryMeterSnapshot,
    canvas: &mut OrganCanvasViewState,
) {
    for i in 0..ORGAN_CANVAS_DRAWBAR_COUNT {
        let level = snap.harmonic_bar_levels[i];
        canvas.harmonic_levels[i] = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    if snap.horn_angle_rad.is_finite() {
        canvas.horn_angle_rad = snap.horn_angle_rad;
    }
    if snap.drum_angle_rad.is_finite() {
        canvas.drum_angle_rad = snap.drum_angle_rad;
    }
    if snap.horn_rpm.is_finite() {
        canvas.horn_rpm = snap.horn_rpm.clamp(0.0, 600.0);
    }
    if snap.drum_rpm.is_finite() {
        canvas.drum_rpm = snap.drum_rpm.clamp(0.0, 600.0);
    }
    if snap.tube_saturation_ratio.is_finite() {
        canvas.tube_saturation_ratio = snap.tube_saturation_ratio.clamp(0.0, 1.0);
    }
    canvas.output_peak_l = OrganCanvasViewState::sanitized_peak(snap.output_peak_l);
    canvas.output_peak_r = OrganCanvasViewState::sanitized_peak(snap.output_peak_r);
}

pub fn dispatch_canvas_action_bridged(
    project: &mut Project,
    core: &mut OrganStudioState,
    canvas: &mut OrganCanvasViewState,
    console: &mut OrganConsoleViewState,
    bridge: &TonewheelOrganStudioLockFreeBridge,
    action: &OrganCanvasAction,
) -> Result<u64, OrganModelError> {
    match *action {
        OrganCanvasAction::SelectDrawbar(idx) => {
            core.selected_drawbar = (idx.min(ORGAN_DRAWBAR_COUNT - 1)) as u8;
        }
        OrganCanvasAction::SetDrawbarStep { index, step } => {
            let idx = index.min(ORGAN_DRAWBAR_COUNT - 1);
            let clamped = step.min(ORGAN_DRAWBAR_MAX_STEP);
            core.selected_drawbar = idx as u8;
            let manual = core.active_manual;
            let engine = core.active_engine_mut();
            match manual {
                OrganManualKind::Upper => engine.upper_drawbars[idx] = clamped,
                OrganManualKind::Lower => engine.lower_drawbars[idx] = clamped,
                OrganManualKind::Pedal => {
                    if idx == 0 {
                        engine.pedal_drawbars[0] = clamped;
                    } else if idx == 2 {
                        engine.pedal_drawbars[1] = clamped;
                    }
                }
            }
        }
        OrganCanvasAction::ToggleRotarySpeed => {
            let engine = core.active_engine_mut();
            engine.rotary.speed_mode = match engine.rotary.speed_mode {
                RotarySpeedMode::BrakeStop => RotarySpeedMode::ChoraleSlow,
                RotarySpeedMode::ChoraleSlow => RotarySpeedMode::TremoloFast,
                RotarySpeedMode::TremoloFast => RotarySpeedMode::BrakeStop,
            };
        }
        OrganCanvasAction::AdjustMicAngleDeg(deg) => {
            if deg.is_finite() {
                core.active_engine_mut().rotary.mic_angle_deg = deg.clamp(30.0, 180.0);
            }
        }
    }
    core.sanitize();
    sync_views_from_core_state(core, canvas, console);
    bridge.publish_core_state(core);
    save_project_organ_studio_state(project, core)
}

pub fn dispatch_console_action_bridged(
    project: &mut Project,
    core: &mut OrganStudioState,
    canvas: &mut OrganCanvasViewState,
    console: &mut OrganConsoleViewState,
    bridge: &TonewheelOrganStudioLockFreeBridge,
    action: &OrganConsoleAction,
) -> Result<u64, OrganModelError> {
    match *action {
        OrganConsoleAction::SelectCategory(cat) => {
            let preset_id = ((usize::from(cat) % 6) * 4) as u16;
            let _ = apply_commercial_preset_to_studio(core, preset_id);
        }
        OrganConsoleAction::PrevPreset => {
            let total = COMMERCIAL_ORGAN_PRESET_COUNT as u16;
            let cur = core.active_engine().active_preset_id % total;
            let next_id = (cur + total - 1) % total;
            let _ = apply_commercial_preset_to_studio(core, next_id);
        }
        OrganConsoleAction::NextPreset => {
            let total = COMMERCIAL_ORGAN_PRESET_COUNT as u16;
            let cur = core.active_engine().active_preset_id % total;
            let next_id = (cur + 1) % total;
            let _ = apply_commercial_preset_to_studio(core, next_id);
        }
        OrganConsoleAction::SwitchAbSlot(slot) => {
            core.switch_slot(if slot % 2 == 0 {
                AbSlot::SlotA
            } else {
                AbSlot::SlotB
            });
        }
        OrganConsoleAction::CopyActiveSlotToInactive => {
            core.copy_active_to_inactive();
        }
        OrganConsoleAction::SelectTonewheelModel(model) => {
            core.active_engine_mut().tonewheel_model = match model % 4 {
                0 => TonewheelModelKind::Vintage1958B3,
                1 => TonewheelModelKind::Clean1965A100,
                2 => TonewheelModelKind::MellowC3,
                _ => TonewheelModelKind::StudioModernEqual,
            };
        }
        OrganConsoleAction::SelectManual(manual) => {
            core.active_manual = match manual % 3 {
                0 => OrganManualKind::Upper,
                1 => OrganManualKind::Lower,
                _ => OrganManualKind::Pedal,
            };
        }
        OrganConsoleAction::SetRotarySpeed(speed) => {
            core.active_engine_mut().rotary.speed_mode = match speed % 3 {
                0 => RotarySpeedMode::BrakeStop,
                1 => RotarySpeedMode::ChoraleSlow,
                _ => RotarySpeedMode::TremoloFast,
            };
        }
        OrganConsoleAction::TogglePercussionEnabled => {
            let perc = &mut core.active_engine_mut().percussion;
            perc.enabled = !perc.enabled;
        }
        OrganConsoleAction::TogglePercussionSoft => {
            let perc = &mut core.active_engine_mut().percussion;
            perc.soft_volume = !perc.soft_volume;
        }
        OrganConsoleAction::TogglePercussionFast => {
            let perc = &mut core.active_engine_mut().percussion;
            perc.fast_decay = !perc.fast_decay;
        }
        OrganConsoleAction::TogglePercussionHarmonic => {
            let perc = &mut core.active_engine_mut().percussion;
            perc.harmonic = match perc.harmonic {
                PercussionHarmonic::Second => PercussionHarmonic::Third,
                PercussionHarmonic::Third => PercussionHarmonic::Second,
            };
        }
        OrganConsoleAction::SelectScannerMode(mode) => {
            core.active_engine_mut().scanner_mode = match mode % 7 {
                0 => ScannerVibratoMode::Off,
                1 => ScannerVibratoMode::Vibrato1,
                2 => ScannerVibratoMode::Vibrato2,
                3 => ScannerVibratoMode::Vibrato3,
                4 => ScannerVibratoMode::Chorus1,
                5 => ScannerVibratoMode::Chorus2,
                _ => ScannerVibratoMode::Chorus3,
            };
        }
        OrganConsoleAction::ToggleScannerUpper => {
            let eng = core.active_engine_mut();
            eng.scanner_upper_enabled = !eng.scanner_upper_enabled;
        }
        OrganConsoleAction::ToggleScannerLower => {
            let eng = core.active_engine_mut();
            eng.scanner_lower_enabled = !eng.scanner_lower_enabled;
        }
        OrganConsoleAction::SetKnobNormalized {
            knob_index,
            normalized,
        } => {
            let val = knob_from_normalized(knob_index, normalized);
            apply_knob_value_to_core(core, knob_index, val);
        }
        OrganConsoleAction::ResetKnob(knob_index) => {
            apply_knob_value_to_core(core, knob_index, knob_default(knob_index));
        }
    }
    core.sanitize();
    sync_views_from_core_state(core, canvas, console);
    bridge.publish_core_state(core);
    save_project_organ_studio_state(project, core)
}

fn apply_knob_value_to_core(core: &mut OrganStudioState, knob_index: u8, value: f32) {
    let eng = core.active_engine_mut();
    match knob_index % 6 {
        0 => eng.tube_drive_db = value.clamp(0.0, 24.0),
        1 => eng.key_click_level = value.clamp(0.0, 1.0),
        2 => eng.tonewheel_leakage = value.clamp(0.0, 1.0),
        3 => eng.rotary.horn_accel_sec = value.clamp(0.3, 4.0),
        4 => eng.rotary.mic_angle_deg = value.clamp(30.0, 180.0),
        _ => eng.rotary.wet_mix = value.clamp(0.0, 1.0),
    }
}
