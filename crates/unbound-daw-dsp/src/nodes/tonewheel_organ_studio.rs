use std::ops::Range;

use unbound_daw_core::tonewheel_organ_model::{
    ORGAN_DRAWBAR_MAX_STEP, OrganEngineState, OrganManualKind, OrganStudioState,
    PercussionHarmonic, RotaryCabinetModel, RotarySpeedMode, ScannerVibratoMode,
    TonewheelModelKind,
};

use crate::BLOCK_FRAMES;
use crate::numeric_stability::sanitize_and_flush_f32;
use crate::tonewheel_rotary_dsp::{
    DspOrganRotaryParams, DspRotaryCabinet, DspRotarySpeed, DspScannerMode, DspTonewheelModel,
    ORGAN_DSP_MIDI_BASE, OrganRotaryMeterSnapshot, TonewheelRotaryDsp,
};

const fn fnv1a_64_const(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

const HASH_TONEWHEEL_MODEL: u64 = fnv1a_64_const(b"tonewheel_model");
const HASH_SCANNER_MODE: u64 = fnv1a_64_const(b"scanner_mode");
const HASH_ROTARY_SPEED: u64 = fnv1a_64_const(b"rotary_speed");
const HASH_CABINET_MODEL: u64 = fnv1a_64_const(b"cabinet_model");
const HASH_DRAWBAR_0: u64 = fnv1a_64_const(b"drawbar_0");
const HASH_DRAWBAR_1: u64 = fnv1a_64_const(b"drawbar_1");
const HASH_DRAWBAR_2: u64 = fnv1a_64_const(b"drawbar_2");
const HASH_DRAWBAR_3: u64 = fnv1a_64_const(b"drawbar_3");
const HASH_DRAWBAR_4: u64 = fnv1a_64_const(b"drawbar_4");
const HASH_DRAWBAR_5: u64 = fnv1a_64_const(b"drawbar_5");
const HASH_DRAWBAR_6: u64 = fnv1a_64_const(b"drawbar_6");
const HASH_DRAWBAR_7: u64 = fnv1a_64_const(b"drawbar_7");
const HASH_DRAWBAR_8: u64 = fnv1a_64_const(b"drawbar_8");
const HASH_TUBE_DRIVE_DB: u64 = fnv1a_64_const(b"tube_drive_db");
const HASH_SWELL_PEDAL: u64 = fnv1a_64_const(b"swell_pedal");
const HASH_KEY_CLICK_LEVEL: u64 = fnv1a_64_const(b"key_click_level");
const HASH_TONEWHEEL_LEAKAGE: u64 = fnv1a_64_const(b"tonewheel_leakage");
const HASH_CROSSOVER_HZ: u64 = fnv1a_64_const(b"crossover_hz");
const HASH_MIC_ANGLE_DEG: u64 = fnv1a_64_const(b"mic_angle_deg");
const HASH_WET_MIX: u64 = fnv1a_64_const(b"wet_mix");
const HASH_OUTPUT_TRIM_DB: u64 = fnv1a_64_const(b"output_trim_db");

#[must_use]
pub const fn map_tonewheel_model(model: TonewheelModelKind) -> DspTonewheelModel {
    match model {
        TonewheelModelKind::Vintage1958B3 => DspTonewheelModel::Vintage1958B3,
        TonewheelModelKind::Clean1965A100 => DspTonewheelModel::Clean1965A100,
        TonewheelModelKind::MellowC3 => DspTonewheelModel::MellowC3,
        TonewheelModelKind::StudioModernEqual => DspTonewheelModel::StudioModernEqual,
    }
}

#[must_use]
pub const fn map_scanner_mode(mode: ScannerVibratoMode) -> DspScannerMode {
    match mode {
        ScannerVibratoMode::Off => DspScannerMode::Off,
        ScannerVibratoMode::Vibrato1 => DspScannerMode::Vibrato1,
        ScannerVibratoMode::Vibrato2 => DspScannerMode::Vibrato2,
        ScannerVibratoMode::Vibrato3 => DspScannerMode::Vibrato3,
        ScannerVibratoMode::Chorus1 => DspScannerMode::Chorus1,
        ScannerVibratoMode::Chorus2 => DspScannerMode::Chorus2,
        ScannerVibratoMode::Chorus3 => DspScannerMode::Chorus3,
    }
}

#[must_use]
pub const fn map_rotary_speed(speed: RotarySpeedMode) -> DspRotarySpeed {
    match speed {
        RotarySpeedMode::BrakeStop => DspRotarySpeed::BrakeStop,
        RotarySpeedMode::ChoraleSlow => DspRotarySpeed::ChoraleSlow,
        RotarySpeedMode::TremoloFast => DspRotarySpeed::TremoloFast,
    }
}

#[must_use]
pub const fn map_rotary_cabinet(model: RotaryCabinetModel) -> DspRotaryCabinet {
    match model {
        RotaryCabinetModel::Classic122Wood => DspRotaryCabinet::Classic122Wood,
        RotaryCabinetModel::Studio147Bright => DspRotaryCabinet::Studio147Bright,
        RotaryCabinetModel::DirectLineBypass => DspRotaryCabinet::DirectLineBypass,
    }
}

#[must_use]
pub fn core_engine_to_dsp_params(
    engine: &OrganEngineState,
    active_manual: OrganManualKind,
) -> DspOrganRotaryParams {
    let drawbars = match active_manual {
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
    let scanner_enabled = match active_manual {
        OrganManualKind::Upper => engine.scanner_upper_enabled,
        OrganManualKind::Lower => engine.scanner_lower_enabled,
        OrganManualKind::Pedal => false,
    };
    DspOrganRotaryParams {
        tonewheel_model: map_tonewheel_model(engine.tonewheel_model),
        upper_drawbars: drawbars,
        percussion_enabled: engine.percussion.enabled && active_manual == OrganManualKind::Upper,
        percussion_third: engine.percussion.harmonic == PercussionHarmonic::Third,
        percussion_fast: engine.percussion.fast_decay,
        percussion_soft: engine.percussion.soft_volume,
        scanner_mode: map_scanner_mode(engine.scanner_mode),
        scanner_enabled,
        key_click_level: engine.key_click_level,
        tonewheel_leakage: engine.tonewheel_leakage,
        tube_drive_db: engine.tube_drive_db,
        swell_pedal: engine.swell_pedal,
        cabinet: map_rotary_cabinet(engine.rotary.model),
        rotary_speed: map_rotary_speed(engine.rotary.speed_mode),
        horn_slow_rpm: engine.rotary.horn_slow_rpm,
        horn_fast_rpm: engine.rotary.horn_fast_rpm,
        drum_slow_rpm: engine.rotary.drum_slow_rpm,
        drum_fast_rpm: engine.rotary.drum_fast_rpm,
        horn_accel_sec: engine.rotary.horn_accel_sec,
        horn_decel_sec: engine.rotary.horn_decel_sec,
        drum_accel_sec: engine.rotary.drum_accel_sec,
        drum_decel_sec: engine.rotary.drum_decel_sec,
        crossover_hz: engine.rotary.crossover_hz,
        mic_angle_deg: engine.rotary.mic_angle_deg,
        mic_distance_m: engine.rotary.mic_distance_m,
        room_reflection: engine.rotary.room_reflection,
        wet_mix: engine.rotary.wet_mix,
        output_trim_db: engine.output_trim_db,
    }
}

#[must_use]
pub fn core_studio_to_dsp_params(studio: &OrganStudioState) -> DspOrganRotaryParams {
    core_engine_to_dsp_params(studio.active_engine(), studio.active_manual)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OrganMidiEvent {
    NoteOn {
        frame_offset: usize,
        midi_note: u8,
        velocity: f32,
    },
    NoteOff {
        frame_offset: usize,
        midi_note: u8,
    },
    ControlChange {
        frame_offset: usize,
        controller: u8,
        value_u7: u8,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfflineOrganRenderResult {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub final_telemetry: OrganRotaryMeterSnapshot,
}

#[derive(Debug, Clone)]
pub struct TonewheelOrganStudioProcessor {
    dsp: TonewheelRotaryDsp,
    params: DspOrganRotaryParams,
    held_notes: [bool; 128],
    last_telemetry: OrganRotaryMeterSnapshot,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
}

impl TonewheelOrganStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() {
            (sample_rate_hz as f32).clamp(22_050.0, 192_000.0)
        } else {
            48_000.0
        };
        let params = DspOrganRotaryParams::default();
        let mut dsp = TonewheelRotaryDsp::new(sr);
        dsp.update_params(&params);
        let last_telemetry = dsp.meter_snapshot();
        Self {
            dsp,
            params,
            held_notes: [false; 128],
            last_telemetry,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[must_use]
    pub fn from_core_state(sample_rate_hz: f64, state: &OrganStudioState) -> Self {
        let mut processor = Self::new(sample_rate_hz);
        processor.apply_core_studio_state(state);
        processor
    }

    pub fn apply_core_studio_state(&mut self, state: &OrganStudioState) {
        let params = core_studio_to_dsp_params(state);
        self.update_dsp_params(&params);
    }

    pub fn update_dsp_params(&mut self, params: &DspOrganRotaryParams) {
        self.params = *params;
        self.dsp.update_params(&self.params);
    }

    #[must_use]
    pub const fn params(&self) -> &DspOrganRotaryParams {
        &self.params
    }

    pub fn reset(&mut self) {
        self.dsp.reset();
        self.held_notes = [false; 128];
        self.last_telemetry = self.dsp.meter_snapshot();
    }

    pub fn note_on(&mut self, pitch: u8, velocity: f64) {
        let vel = if velocity.is_finite() {
            (velocity as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if vel <= 0.0 {
            self.note_off(pitch);
            return;
        }
        let clamped_pitch = pitch.clamp(ORGAN_DSP_MIDI_BASE, ORGAN_DSP_MIDI_BASE + 60);
        self.held_notes[usize::from(clamped_pitch)] = true;
        self.dsp.note_on(clamped_pitch, vel);
    }

    pub fn note_off(&mut self, pitch: u8) {
        let clamped_pitch = pitch.clamp(ORGAN_DSP_MIDI_BASE, ORGAN_DSP_MIDI_BASE + 60);
        self.held_notes[usize::from(clamped_pitch)] = false;
        self.dsp.note_off(clamped_pitch);
    }

    pub fn all_notes_off(&mut self) {
        for note in ORGAN_DSP_MIDI_BASE..=(ORGAN_DSP_MIDI_BASE + 60) {
            if self.held_notes[usize::from(note)] {
                self.dsp.note_off(note);
                self.held_notes[usize::from(note)] = false;
            }
        }
    }

    pub fn control_change(&mut self, controller: u8, value_u7: u8) {
        let clamped = value_u7.min(127);
        match controller {
            11 => {
                let swell = f32::from(clamped) / 127.0;
                self.params.swell_pedal = swell;
                self.dsp.set_swell_pedal(swell);
            }
            1 => {
                let speed = if clamped < 24 {
                    DspRotarySpeed::BrakeStop
                } else if clamped < 84 {
                    DspRotarySpeed::ChoraleSlow
                } else {
                    DspRotarySpeed::TremoloFast
                };
                self.params.rotary_speed = speed;
                self.dsp.set_rotary_speed(speed);
            }
            _ => {}
        }
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        self.held_notes.iter().filter(|&&held| held).count()
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> OrganRotaryMeterSnapshot {
        self.last_telemetry
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        let matched = match param_hash {
            HASH_DRAWBAR_0 => {
                self.params.upper_drawbars[0] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_DRAWBAR_1 => {
                self.params.upper_drawbars[1] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_DRAWBAR_2 => {
                self.params.upper_drawbars[2] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_DRAWBAR_3 => {
                self.params.upper_drawbars[3] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_DRAWBAR_4 => {
                self.params.upper_drawbars[4] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_DRAWBAR_5 => {
                self.params.upper_drawbars[5] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_DRAWBAR_6 => {
                self.params.upper_drawbars[6] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_DRAWBAR_7 => {
                self.params.upper_drawbars[7] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_DRAWBAR_8 => {
                self.params.upper_drawbars[8] =
                    v.round().clamp(0.0, f32::from(ORGAN_DRAWBAR_MAX_STEP)) as u8;
                true
            }
            HASH_TUBE_DRIVE_DB => {
                self.params.tube_drive_db = v.clamp(0.0, 24.0);
                true
            }
            HASH_SWELL_PEDAL => {
                self.params.swell_pedal = v.clamp(0.0, 1.0);
                true
            }
            HASH_KEY_CLICK_LEVEL => {
                self.params.key_click_level = v.clamp(0.0, 1.0);
                true
            }
            HASH_TONEWHEEL_LEAKAGE => {
                self.params.tonewheel_leakage = v.clamp(0.0, 1.0);
                true
            }
            HASH_CROSSOVER_HZ => {
                self.params.crossover_hz = v.clamp(500.0, 1200.0);
                true
            }
            HASH_MIC_ANGLE_DEG => {
                self.params.mic_angle_deg = v.clamp(30.0, 180.0);
                true
            }
            HASH_WET_MIX => {
                self.params.wet_mix = v.clamp(0.0, 1.0);
                true
            }
            HASH_OUTPUT_TRIM_DB => {
                self.params.output_trim_db = v.clamp(-24.0, 12.0);
                true
            }
            _ => false,
        };
        if matched {
            self.dsp.update_params(&self.params);
        }
        matched
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        let matched = match param_hash {
            HASH_TONEWHEEL_MODEL => {
                self.params.tonewheel_model = match index {
                    0 => DspTonewheelModel::Vintage1958B3,
                    1 => DspTonewheelModel::Clean1965A100,
                    2 => DspTonewheelModel::MellowC3,
                    _ => DspTonewheelModel::StudioModernEqual,
                };
                true
            }
            HASH_SCANNER_MODE => {
                self.params.scanner_mode = match index {
                    0 => DspScannerMode::Off,
                    1 => DspScannerMode::Vibrato1,
                    2 => DspScannerMode::Vibrato2,
                    3 => DspScannerMode::Vibrato3,
                    4 => DspScannerMode::Chorus1,
                    5 => DspScannerMode::Chorus2,
                    _ => DspScannerMode::Chorus3,
                };
                self.params.scanner_enabled = self.params.scanner_mode != DspScannerMode::Off;
                true
            }
            HASH_ROTARY_SPEED => {
                self.params.rotary_speed = match index {
                    0 => DspRotarySpeed::BrakeStop,
                    1 => DspRotarySpeed::ChoraleSlow,
                    _ => DspRotarySpeed::TremoloFast,
                };
                true
            }
            HASH_CABINET_MODEL => {
                self.params.cabinet = match index {
                    0 => DspRotaryCabinet::Classic122Wood,
                    1 => DspRotaryCabinet::Studio147Bright,
                    _ => DspRotaryCabinet::DirectLineBypass,
                };
                true
            }
            _ => false,
        };
        if matched {
            self.dsp.update_params(&self.params);
        }
        matched
    }

    pub fn process_range(&mut self, out_l: &mut [f32], out_r: &mut [f32], range: Range<usize>) {
        let max_len = out_l.len().min(out_r.len());
        let start = range.start.min(max_len);
        let end = range.end.min(max_len);
        if start >= end {
            return;
        }
        let mut cursor = start;
        while cursor < end {
            let chunk = (end - cursor).min(BLOCK_FRAMES);
            self.dsp.process_block(
                &[],
                &[],
                &mut self.scratch_l[..chunk],
                &mut self.scratch_r[..chunk],
            );
            for i in 0..chunk {
                out_l[cursor + i] = sanitize_and_flush_f32(self.scratch_l[i]);
                out_r[cursor + i] = sanitize_and_flush_f32(self.scratch_r[i]);
            }
            cursor += chunk;
        }
        self.last_telemetry = self.dsp.meter_snapshot();
    }

    pub fn process_range_f64(&mut self, out_l: &mut [f64], out_r: &mut [f64], range: Range<usize>) {
        let max_len = out_l.len().min(out_r.len());
        let start = range.start.min(max_len);
        let end = range.end.min(max_len);
        if start >= end {
            return;
        }
        let mut cursor = start;
        while cursor < end {
            let chunk = (end - cursor).min(BLOCK_FRAMES);
            self.dsp.process_block(
                &[],
                &[],
                &mut self.scratch_l[..chunk],
                &mut self.scratch_r[..chunk],
            );
            for i in 0..chunk {
                out_l[cursor + i] = f64::from(sanitize_and_flush_f32(self.scratch_l[i]));
                out_r[cursor + i] = f64::from(sanitize_and_flush_f32(self.scratch_r[i]));
            }
            cursor += chunk;
        }
        self.last_telemetry = self.dsp.meter_snapshot();
    }

    pub fn process_block_stereo(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> OrganRotaryMeterSnapshot {
        let len = out_l.len().min(out_r.len());
        self.process_range(out_l, out_r, 0..len);
        self.last_telemetry
    }

    #[must_use]
    pub fn render_offline_stereo(
        &mut self,
        events: &[OrganMidiEvent],
        total_frames: usize,
    ) -> OfflineOrganRenderResult {
        let mut left = vec![0.0_f32; total_frames];
        let mut right = vec![0.0_f32; total_frames];
        let mut cursor = 0usize;
        while cursor < total_frames {
            let next_boundary = events
                .iter()
                .filter_map(|ev| {
                    let offset = match *ev {
                        OrganMidiEvent::NoteOn { frame_offset, .. }
                        | OrganMidiEvent::NoteOff { frame_offset, .. }
                        | OrganMidiEvent::ControlChange { frame_offset, .. } => frame_offset,
                    };
                    if offset > cursor && offset < total_frames {
                        Some(offset)
                    } else {
                        None
                    }
                })
                .min()
                .unwrap_or(total_frames);

            for ev in events {
                match *ev {
                    OrganMidiEvent::NoteOn {
                        frame_offset,
                        midi_note,
                        velocity,
                    } if frame_offset == cursor => {
                        self.note_on(midi_note, f64::from(velocity));
                    }
                    OrganMidiEvent::NoteOff {
                        frame_offset,
                        midi_note,
                    } if frame_offset == cursor => {
                        self.note_off(midi_note);
                    }
                    OrganMidiEvent::ControlChange {
                        frame_offset,
                        controller,
                        value_u7,
                    } if frame_offset == cursor => {
                        self.control_change(controller, value_u7);
                    }
                    _ => {}
                }
            }

            let span = next_boundary.saturating_sub(cursor);
            if span > 0 {
                self.process_range(&mut left, &mut right, cursor..next_boundary);
                cursor = next_boundary;
            } else {
                break;
            }
        }
        OfflineOrganRenderResult {
            left,
            right,
            final_telemetry: self.last_telemetry,
        }
    }
}
