use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::model::{MidiNote, Project};
use unbound_daw_core::orchestral_divisi::{
    ConflictSeverity, DEFAULT_CROSSING_MIN_DURATION_TICKS, DivisiError, DivisiSplitResult,
    DivisiStrategy, DivisiVoiceTarget, MAX_DIVISI_TARGETS, VoicingConflict,
    audit_orchestral_voicing, split_chord_texture,
};
use unbound_daw_core::orchestral_ensemble::{
    InstrumentFamily, OrchestralEnsembleError, OrchestralEnsembleState, PitchZoneStatus,
    SeatingLayoutStyle, SectionSlot, apply_seating_layout, clamp_stage_position,
    find_instrument_spec, load_ensemble_from_project, save_ensemble_to_project,
};
use unbound_daw_dsp::orchestral_stage_dsp::{
    ExpressionControlFrame, MicMixLevels, OrchestralStageDsp, SectionStagePlacement,
    StageAcousticTelemetry, compute_decca_center_delay_ms, compute_earliest_reflection_ms,
};

pub const EXPRESSION_HISTORY_LEN: usize = 32;
pub const DEFAULT_ORCHESTRAL_PRESET_ID: &str = "classical_double_winds";
pub const DEFAULT_KEYSWITCH_BASE_STRINGS: u8 = 24;
pub const DEFAULT_KEYSWITCH_BASE_WOODWINDS: u8 = 36;
pub const DEFAULT_KEYSWITCH_BASE_BRASS: u8 = 48;
pub const DEFAULT_KEYSWITCH_BASE_PERCUSSION: u8 = 60;

const ORDERED_FAMILIES: [InstrumentFamily; 4] = [
    InstrumentFamily::Strings,
    InstrumentFamily::Woodwinds,
    InstrumentFamily::Brass,
    InstrumentFamily::Percussion,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrchestrationBridgeError {
    Ensemble(OrchestralEnsembleError),
    Divisi(DivisiError),
    SectionNotFound {
        section_id: String,
    },
    UnknownInstrument {
        instrument_id: String,
    },
    ArticulationUnavailable {
        section_id: String,
        articulation_label_zh: String,
    },
    InvalidPitch {
        pitch: u8,
    },
    NonFiniteGain {
        section_id: String,
    },
}

impl From<OrchestralEnsembleError> for OrchestrationBridgeError {
    fn from(value: OrchestralEnsembleError) -> Self {
        Self::Ensemble(value)
    }
}

impl From<DivisiError> for OrchestrationBridgeError {
    fn from(value: DivisiError) -> Self {
        Self::Divisi(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrchestrationArticulationKind {
    Sustain,
    Legato,
    Staccato,
    Spiccato,
    Pizzicato,
    Tremolo,
    Marcato,
    FlutterTongue,
    StoppedHorn,
    Roll,
}

impl OrchestrationArticulationKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Sustain => "长音持续",
            Self::Legato => "连奏",
            Self::Staccato => "断奏",
            Self::Spiccato => "跳弓",
            Self::Pizzicato => "拨奏",
            Self::Tremolo => "震音",
            Self::Marcato => "重音强奏",
            Self::FlutterTongue => "花舌音",
            Self::StoppedHorn => "闭音圆号",
            Self::Roll => "滚奏",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationSwitchMapping {
    pub articulation: OrchestrationArticulationKind,
    pub label_zh: &'static str,
    pub keyswitch_pitch: u8,
    pub midi_channel: u8,
    pub cc1_default: f32,
    pub cc11_default: f32,
    pub vibrato_depth_default: f32,
    pub vibrato_rate_hz: f32,
    pub short_attack_hint: bool,
}

impl ArticulationSwitchMapping {
    pub fn to_expression_frame(&self, cc7_volume: f32) -> ExpressionControlFrame {
        ExpressionControlFrame {
            cc1_dynamics: sanitize_unit(self.cc1_default, 0.72),
            cc11_expression: sanitize_unit(self.cc11_default, 0.85),
            cc7_volume: sanitize_unit(cc7_volume, 1.0),
            vibrato_depth: sanitize_unit(self.vibrato_depth_default, 0.0),
            vibrato_rate_hz: sanitize_finite(self.vibrato_rate_hz, 5.2).clamp(3.5, 7.5),
        }
        .sanitized()
    }
}

pub fn default_articulation_mappings_for_family(
    family: InstrumentFamily,
) -> Vec<ArticulationSwitchMapping> {
    match family {
        InstrumentFamily::Strings => vec![
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Sustain,
                label_zh: OrchestrationArticulationKind::Sustain.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_STRINGS,
                midi_channel: 0,
                cc1_default: 0.68,
                cc11_default: 0.88,
                vibrato_depth_default: 0.42,
                vibrato_rate_hz: 5.4,
                short_attack_hint: false,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Legato,
                label_zh: OrchestrationArticulationKind::Legato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_STRINGS + 1,
                midi_channel: 0,
                cc1_default: 0.74,
                cc11_default: 0.92,
                vibrato_depth_default: 0.50,
                vibrato_rate_hz: 5.6,
                short_attack_hint: false,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Spiccato,
                label_zh: OrchestrationArticulationKind::Spiccato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_STRINGS + 2,
                midi_channel: 0,
                cc1_default: 0.78,
                cc11_default: 0.80,
                vibrato_depth_default: 0.05,
                vibrato_rate_hz: 5.0,
                short_attack_hint: true,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Pizzicato,
                label_zh: OrchestrationArticulationKind::Pizzicato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_STRINGS + 3,
                midi_channel: 0,
                cc1_default: 0.60,
                cc11_default: 0.82,
                vibrato_depth_default: 0.0,
                vibrato_rate_hz: 4.5,
                short_attack_hint: true,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Tremolo,
                label_zh: OrchestrationArticulationKind::Tremolo.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_STRINGS + 4,
                midi_channel: 0,
                cc1_default: 0.82,
                cc11_default: 0.90,
                vibrato_depth_default: 0.25,
                vibrato_rate_hz: 6.2,
                short_attack_hint: false,
            },
        ],
        InstrumentFamily::Woodwinds => vec![
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Sustain,
                label_zh: OrchestrationArticulationKind::Sustain.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_WOODWINDS,
                midi_channel: 1,
                cc1_default: 0.64,
                cc11_default: 0.85,
                vibrato_depth_default: 0.30,
                vibrato_rate_hz: 5.1,
                short_attack_hint: false,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Legato,
                label_zh: OrchestrationArticulationKind::Legato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_WOODWINDS + 1,
                midi_channel: 1,
                cc1_default: 0.70,
                cc11_default: 0.90,
                vibrato_depth_default: 0.36,
                vibrato_rate_hz: 5.3,
                short_attack_hint: false,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Staccato,
                label_zh: OrchestrationArticulationKind::Staccato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_WOODWINDS + 2,
                midi_channel: 1,
                cc1_default: 0.75,
                cc11_default: 0.78,
                vibrato_depth_default: 0.0,
                vibrato_rate_hz: 4.8,
                short_attack_hint: true,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::FlutterTongue,
                label_zh: OrchestrationArticulationKind::FlutterTongue.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_WOODWINDS + 3,
                midi_channel: 1,
                cc1_default: 0.84,
                cc11_default: 0.88,
                vibrato_depth_default: 0.22,
                vibrato_rate_hz: 6.5,
                short_attack_hint: false,
            },
        ],
        InstrumentFamily::Brass => vec![
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Sustain,
                label_zh: OrchestrationArticulationKind::Sustain.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_BRASS,
                midi_channel: 2,
                cc1_default: 0.72,
                cc11_default: 0.88,
                vibrato_depth_default: 0.16,
                vibrato_rate_hz: 4.9,
                short_attack_hint: false,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Marcato,
                label_zh: OrchestrationArticulationKind::Marcato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_BRASS + 1,
                midi_channel: 2,
                cc1_default: 0.92,
                cc11_default: 0.96,
                vibrato_depth_default: 0.08,
                vibrato_rate_hz: 5.0,
                short_attack_hint: true,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Staccato,
                label_zh: OrchestrationArticulationKind::Staccato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_BRASS + 2,
                midi_channel: 2,
                cc1_default: 0.86,
                cc11_default: 0.84,
                vibrato_depth_default: 0.0,
                vibrato_rate_hz: 4.8,
                short_attack_hint: true,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::StoppedHorn,
                label_zh: OrchestrationArticulationKind::StoppedHorn.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_BRASS + 3,
                midi_channel: 2,
                cc1_default: 0.78,
                cc11_default: 0.82,
                vibrato_depth_default: 0.0,
                vibrato_rate_hz: 4.6,
                short_attack_hint: false,
            },
        ],
        InstrumentFamily::Percussion => vec![
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Staccato,
                label_zh: OrchestrationArticulationKind::Staccato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_PERCUSSION,
                midi_channel: 3,
                cc1_default: 0.80,
                cc11_default: 0.90,
                vibrato_depth_default: 0.0,
                vibrato_rate_hz: 4.5,
                short_attack_hint: true,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Marcato,
                label_zh: OrchestrationArticulationKind::Marcato.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_PERCUSSION + 1,
                midi_channel: 3,
                cc1_default: 0.95,
                cc11_default: 1.0,
                vibrato_depth_default: 0.0,
                vibrato_rate_hz: 4.5,
                short_attack_hint: true,
            },
            ArticulationSwitchMapping {
                articulation: OrchestrationArticulationKind::Roll,
                label_zh: OrchestrationArticulationKind::Roll.label_zh(),
                keyswitch_pitch: DEFAULT_KEYSWITCH_BASE_PERCUSSION + 2,
                midi_channel: 3,
                cc1_default: 0.72,
                cc11_default: 0.88,
                vibrato_depth_default: 0.0,
                vibrato_rate_hz: 4.5,
                short_attack_hint: false,
            },
        ],
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrchestrationFamilySummary {
    pub family: InstrumentFamily,
    pub label_zh: &'static str,
    pub section_count: usize,
    pub total_players: u32,
    pub total_desks: u32,
    pub section_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RangeAlertCounts {
    pub safe_count: usize,
    pub extreme_low_warning_count: usize,
    pub extreme_high_warning_count: usize,
    pub out_of_range_low_count: usize,
    pub out_of_range_high_count: usize,
    pub unknown_instrument_count: usize,
}

impl RangeAlertCounts {
    pub fn record(&mut self, status: PitchZoneStatus) {
        match status {
            PitchZoneStatus::Safe => self.safe_count = self.safe_count.saturating_add(1),
            PitchZoneStatus::ExtremeLowWarning => {
                self.extreme_low_warning_count = self.extreme_low_warning_count.saturating_add(1);
            }
            PitchZoneStatus::ExtremeHighWarning => {
                self.extreme_high_warning_count = self.extreme_high_warning_count.saturating_add(1);
            }
            PitchZoneStatus::OutOfRangeLow => {
                self.out_of_range_low_count = self.out_of_range_low_count.saturating_add(1);
            }
            PitchZoneStatus::OutOfRangeHigh => {
                self.out_of_range_high_count = self.out_of_range_high_count.saturating_add(1);
            }
        }
    }

    pub fn merge(&mut self, other: &Self) {
        self.safe_count = self.safe_count.saturating_add(other.safe_count);
        self.extreme_low_warning_count = self
            .extreme_low_warning_count
            .saturating_add(other.extreme_low_warning_count);
        self.extreme_high_warning_count = self
            .extreme_high_warning_count
            .saturating_add(other.extreme_high_warning_count);
        self.out_of_range_low_count = self
            .out_of_range_low_count
            .saturating_add(other.out_of_range_low_count);
        self.out_of_range_high_count = self
            .out_of_range_high_count
            .saturating_add(other.out_of_range_high_count);
        self.unknown_instrument_count = self
            .unknown_instrument_count
            .saturating_add(other.unknown_instrument_count);
    }

    pub fn total_checked(&self) -> usize {
        self.safe_count
            .saturating_add(self.extreme_low_warning_count)
            .saturating_add(self.extreme_high_warning_count)
            .saturating_add(self.out_of_range_low_count)
            .saturating_add(self.out_of_range_high_count)
            .saturating_add(self.unknown_instrument_count)
    }

    pub fn total_warnings(&self) -> usize {
        self.extreme_low_warning_count
            .saturating_add(self.extreme_high_warning_count)
    }

    pub fn total_errors(&self) -> usize {
        self.out_of_range_low_count
            .saturating_add(self.out_of_range_high_count)
            .saturating_add(self.unknown_instrument_count)
    }

    pub fn has_alerts(&self) -> bool {
        self.total_warnings() > 0 || self.total_errors() > 0
    }

    pub fn summary_zh(&self) -> String {
        if !self.has_alerts() {
            format!("音域检测正常（共 {} 个音符）", self.total_checked())
        } else {
            format!(
                "音域告警：严重越界 {} 处，极端音区警示 {} 处，安全 {} 处",
                self.total_errors(),
                self.total_warnings(),
                self.safe_count
            )
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionCurveSnapshot {
    pub cc1_dynamics: f32,
    pub cc11_expression: f32,
    pub cc7_volume: f32,
    pub vibrato_depth: f32,
    pub vibrato_rate_hz: f32,
    pub cc1_history: [f32; EXPRESSION_HISTORY_LEN],
    pub cc11_history: [f32; EXPRESSION_HISTORY_LEN],
    pub active_articulation_zh: &'static str,
    pub decca_center_delay_ms: f32,
    pub early_reflection_ms: f32,
    pub sync_sequence: u64,
}

impl Default for ExpressionCurveSnapshot {
    fn default() -> Self {
        Self {
            cc1_dynamics: 0.72,
            cc11_expression: 0.88,
            cc7_volume: 1.0,
            vibrato_depth: 0.35,
            vibrato_rate_hz: 5.2,
            cc1_history: [0.72; EXPRESSION_HISTORY_LEN],
            cc11_history: [0.88; EXPRESSION_HISTORY_LEN],
            active_articulation_zh: OrchestrationArticulationKind::Sustain.label_zh(),
            decca_center_delay_ms: 0.0,
            early_reflection_ms: 0.0,
            sync_sequence: 0,
        }
    }
}

impl ExpressionCurveSnapshot {
    pub fn push_sample(&mut self, frame: ExpressionControlFrame) {
        let clean = frame.sanitized();
        self.cc1_dynamics = clean.cc1_dynamics;
        self.cc11_expression = clean.cc11_expression;
        self.cc7_volume = clean.cc7_volume;
        self.vibrato_depth = clean.vibrato_depth;
        self.vibrato_rate_hz = clean.vibrato_rate_hz;
        self.cc1_history.rotate_left(1);
        self.cc11_history.rotate_left(1);
        self.cc1_history[EXPRESSION_HISTORY_LEN - 1] = clean.cc1_dynamics;
        self.cc11_history[EXPRESSION_HISTORY_LEN - 1] = clean.cc11_expression;
        self.sync_sequence = self.sync_sequence.saturating_add(1);
    }

    pub fn to_expression_frame(&self) -> ExpressionControlFrame {
        ExpressionControlFrame {
            cc1_dynamics: self.cc1_dynamics,
            cc11_expression: self.cc11_expression,
            cc7_volume: self.cc7_volume,
            vibrato_depth: self.vibrato_depth,
            vibrato_rate_hz: self.vibrato_rate_hz,
        }
        .sanitized()
    }
}

#[derive(Debug)]
pub struct OrchestrationAtomicSync {
    cc1_bits: AtomicU32,
    cc11_bits: AtomicU32,
    cc7_bits: AtomicU32,
    vibrato_depth_bits: AtomicU32,
    vibrato_rate_bits: AtomicU32,
    close_gain_bits: AtomicU32,
    decca_gain_bits: AtomicU32,
    outrigger_gain_bits: AtomicU32,
    ambient_gain_bits: AtomicU32,
    hall_decay_bits: AtomicU32,
    stereo_width_bits: AtomicU32,
    decca_delay_ms_bits: AtomicU32,
    early_reflection_ms_bits: AtomicU32,
    range_warning_count: AtomicU32,
    range_error_count: AtomicU32,
    active_keyswitch_pitch: AtomicU8,
    sync_sequence: AtomicU64,
}

impl Default for OrchestrationAtomicSync {
    fn default() -> Self {
        Self::new()
    }
}

impl OrchestrationAtomicSync {
    pub fn new() -> Self {
        let expr = ExpressionControlFrame::default();
        let mix = MicMixLevels::default();
        Self {
            cc1_bits: AtomicU32::new(expr.cc1_dynamics.to_bits()),
            cc11_bits: AtomicU32::new(expr.cc11_expression.to_bits()),
            cc7_bits: AtomicU32::new(expr.cc7_volume.to_bits()),
            vibrato_depth_bits: AtomicU32::new(expr.vibrato_depth.to_bits()),
            vibrato_rate_bits: AtomicU32::new(expr.vibrato_rate_hz.to_bits()),
            close_gain_bits: AtomicU32::new(mix.close_gain.to_bits()),
            decca_gain_bits: AtomicU32::new(mix.decca_tree_gain.to_bits()),
            outrigger_gain_bits: AtomicU32::new(mix.outrigger_gain.to_bits()),
            ambient_gain_bits: AtomicU32::new(mix.ambient_gain.to_bits()),
            hall_decay_bits: AtomicU32::new(mix.hall_decay_seconds.to_bits()),
            stereo_width_bits: AtomicU32::new(mix.stereo_width.to_bits()),
            decca_delay_ms_bits: AtomicU32::new(0.0_f32.to_bits()),
            early_reflection_ms_bits: AtomicU32::new(0.0_f32.to_bits()),
            range_warning_count: AtomicU32::new(0),
            range_error_count: AtomicU32::new(0),
            active_keyswitch_pitch: AtomicU8::new(DEFAULT_KEYSWITCH_BASE_STRINGS),
            sync_sequence: AtomicU64::new(0),
        }
    }

    pub fn push_expression(&self, frame: ExpressionControlFrame) {
        let clean = frame.sanitized();
        self.cc1_bits
            .store(clean.cc1_dynamics.to_bits(), Ordering::Relaxed);
        self.cc11_bits
            .store(clean.cc11_expression.to_bits(), Ordering::Relaxed);
        self.cc7_bits
            .store(clean.cc7_volume.to_bits(), Ordering::Relaxed);
        self.vibrato_depth_bits
            .store(clean.vibrato_depth.to_bits(), Ordering::Relaxed);
        self.vibrato_rate_bits
            .store(clean.vibrato_rate_hz.to_bits(), Ordering::Relaxed);
        self.sync_sequence.fetch_add(1, Ordering::Release);
    }

    pub fn load_expression(&self) -> ExpressionControlFrame {
        let _ = self.sync_sequence.load(Ordering::Acquire);
        ExpressionControlFrame {
            cc1_dynamics: f32::from_bits(self.cc1_bits.load(Ordering::Relaxed)),
            cc11_expression: f32::from_bits(self.cc11_bits.load(Ordering::Relaxed)),
            cc7_volume: f32::from_bits(self.cc7_bits.load(Ordering::Relaxed)),
            vibrato_depth: f32::from_bits(self.vibrato_depth_bits.load(Ordering::Relaxed)),
            vibrato_rate_hz: f32::from_bits(self.vibrato_rate_bits.load(Ordering::Relaxed)),
        }
        .sanitized()
    }

    pub fn push_mic_mix(&self, mix: MicMixLevels) {
        let clean = mix.sanitized();
        self.close_gain_bits
            .store(clean.close_gain.to_bits(), Ordering::Relaxed);
        self.decca_gain_bits
            .store(clean.decca_tree_gain.to_bits(), Ordering::Relaxed);
        self.outrigger_gain_bits
            .store(clean.outrigger_gain.to_bits(), Ordering::Relaxed);
        self.ambient_gain_bits
            .store(clean.ambient_gain.to_bits(), Ordering::Relaxed);
        self.hall_decay_bits
            .store(clean.hall_decay_seconds.to_bits(), Ordering::Relaxed);
        self.stereo_width_bits
            .store(clean.stereo_width.to_bits(), Ordering::Relaxed);
        self.sync_sequence.fetch_add(1, Ordering::Release);
    }

    pub fn load_mic_mix(&self) -> MicMixLevels {
        let _ = self.sync_sequence.load(Ordering::Acquire);
        MicMixLevels {
            close_gain: f32::from_bits(self.close_gain_bits.load(Ordering::Relaxed)),
            decca_tree_gain: f32::from_bits(self.decca_gain_bits.load(Ordering::Relaxed)),
            outrigger_gain: f32::from_bits(self.outrigger_gain_bits.load(Ordering::Relaxed)),
            ambient_gain: f32::from_bits(self.ambient_gain_bits.load(Ordering::Relaxed)),
            hall_decay_seconds: f32::from_bits(self.hall_decay_bits.load(Ordering::Relaxed)),
            stereo_width: f32::from_bits(self.stereo_width_bits.load(Ordering::Relaxed)),
        }
        .sanitized()
    }

    pub fn publish_acoustic_telemetry(&self, telemetry: StageAcousticTelemetry) {
        let decca_ms = sanitize_finite(telemetry.decca_center_delay_ms, 0.0).max(0.0);
        let er_ms = sanitize_finite(telemetry.early_reflection_ms, 0.0).max(0.0);
        self.decca_delay_ms_bits
            .store(decca_ms.to_bits(), Ordering::Relaxed);
        self.early_reflection_ms_bits
            .store(er_ms.to_bits(), Ordering::Relaxed);
        self.sync_sequence.fetch_add(1, Ordering::Release);
    }

    pub fn load_acoustic_delays_ms(&self) -> (f32, f32) {
        let _ = self.sync_sequence.load(Ordering::Acquire);
        (
            f32::from_bits(self.decca_delay_ms_bits.load(Ordering::Relaxed)),
            f32::from_bits(self.early_reflection_ms_bits.load(Ordering::Relaxed)),
        )
    }

    pub fn publish_range_counts(&self, counts: &RangeAlertCounts) {
        let warnings = counts.total_warnings().min(u32::MAX as usize) as u32;
        let errors = counts.total_errors().min(u32::MAX as usize) as u32;
        self.range_warning_count.store(warnings, Ordering::Relaxed);
        self.range_error_count.store(errors, Ordering::Relaxed);
        self.sync_sequence.fetch_add(1, Ordering::Release);
    }

    pub fn load_range_counts(&self) -> (u32, u32) {
        let _ = self.sync_sequence.load(Ordering::Acquire);
        (
            self.range_warning_count.load(Ordering::Relaxed),
            self.range_error_count.load(Ordering::Relaxed),
        )
    }

    pub fn push_keyswitch_pitch(&self, pitch: u8) {
        self.active_keyswitch_pitch
            .store(pitch.min(127), Ordering::Relaxed);
        self.sync_sequence.fetch_add(1, Ordering::Release);
    }

    pub fn load_keyswitch_pitch(&self) -> u8 {
        let _ = self.sync_sequence.load(Ordering::Acquire);
        self.active_keyswitch_pitch.load(Ordering::Relaxed)
    }

    pub fn sync_sequence(&self) -> u64 {
        self.sync_sequence.load(Ordering::Acquire)
    }

    pub fn apply_to_stage_dsp(&self, dsp: &mut OrchestralStageDsp, section_count: usize) {
        let expr = self.load_expression();
        let mix = self.load_mic_mix();
        dsp.set_mic_mix(mix);
        for idx in 0..section_count {
            dsp.set_section_expression(idx, expr);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrchestrationBridgeSnapshot {
    pub active_preset_id: String,
    pub layout_style: SeatingLayoutStyle,
    pub layout_label_zh: &'static str,
    pub total_sections: usize,
    pub total_players: u32,
    pub family_summaries: Vec<OrchestrationFamilySummary>,
    pub range_alerts: RangeAlertCounts,
    pub voicing_conflict_count: usize,
    pub expression: ExpressionCurveSnapshot,
    pub mic_mix: MicMixLevels,
    pub status_summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct OrchestrationStudioBridge {
    ensemble: OrchestralEnsembleState,
    section_mute_gains: BTreeMap<String, f32>,
    section_articulations: BTreeMap<String, Vec<ArticulationSwitchMapping>>,
    active_articulations: BTreeMap<String, OrchestrationArticulationKind>,
    section_range_alerts: BTreeMap<String, RangeAlertCounts>,
    last_voicing_conflicts: Vec<VoicingConflict>,
    expression_snapshot: ExpressionCurveSnapshot,
    mic_mix: MicMixLevels,
}

impl OrchestrationStudioBridge {
    pub fn new_default() -> Result<Self, OrchestralEnsembleError> {
        Self::from_preset(DEFAULT_ORCHESTRAL_PRESET_ID)
    }

    pub fn from_preset(preset_id: &str) -> Result<Self, OrchestralEnsembleError> {
        let ensemble = OrchestralEnsembleState::from_preset(preset_id)?;
        Ok(Self::from_ensemble_state(ensemble))
    }

    pub fn from_ensemble_state(ensemble: OrchestralEnsembleState) -> Self {
        let mut section_mute_gains = BTreeMap::new();
        let mut section_articulations = BTreeMap::new();
        let mut active_articulations = BTreeMap::new();
        for slot in &ensemble.sections {
            section_mute_gains.insert(slot.section_id.clone(), 1.0);
            let mappings = default_articulation_mappings_for_family(slot.family);
            if let Some(first) = mappings.first() {
                active_articulations.insert(slot.section_id.clone(), first.articulation);
            }
            section_articulations.insert(slot.section_id.clone(), mappings);
        }
        let mut bridge = Self {
            ensemble,
            section_mute_gains,
            section_articulations,
            active_articulations,
            section_range_alerts: BTreeMap::new(),
            last_voicing_conflicts: Vec::new(),
            expression_snapshot: ExpressionCurveSnapshot::default(),
            mic_mix: MicMixLevels::default(),
        };
        bridge.refresh_acoustic_preview_delays();
        bridge
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, OrchestralEnsembleError> {
        let loaded = load_ensemble_from_project(project)?;
        Ok(loaded.map(Self::from_ensemble_state))
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), OrchestralEnsembleError> {
        save_ensemble_to_project(project, &self.ensemble)
    }

    pub fn ensemble(&self) -> &OrchestralEnsembleState {
        &self.ensemble
    }

    pub fn apply_layout(&mut self, style: SeatingLayoutStyle) {
        apply_seating_layout(&mut self.ensemble, style);
        self.refresh_acoustic_preview_delays();
    }

    pub fn move_section(
        &mut self,
        section_id: &str,
        stage_x_meters: f32,
        stage_y_meters: f32,
    ) -> Result<SectionStagePlacement, OrchestrationBridgeError> {
        let (clamped_x, clamped_y) =
            clamp_stage_position(section_id, stage_x_meters, stage_y_meters)?;
        let slot = self.ensemble.section_mut(section_id).ok_or_else(|| {
            OrchestrationBridgeError::SectionNotFound {
                section_id: section_id.to_owned(),
            }
        })?;
        slot.stage_x_meters = clamped_x;
        slot.stage_y_meters = clamped_y;
        let gain = self
            .section_mute_gains
            .get(section_id)
            .copied()
            .unwrap_or(1.0);
        self.refresh_acoustic_preview_delays();
        Ok(SectionStagePlacement {
            stage_x_meters: clamped_x,
            stage_y_meters: clamped_y,
            solo_or_mute_gain: gain,
        }
        .sanitized())
    }

    pub fn set_section_mute_gain(
        &mut self,
        section_id: &str,
        gain: f32,
    ) -> Result<(), OrchestrationBridgeError> {
        if !gain.is_finite() {
            return Err(OrchestrationBridgeError::NonFiniteGain {
                section_id: section_id.to_owned(),
            });
        }
        if self.ensemble.section(section_id).is_none() {
            return Err(OrchestrationBridgeError::SectionNotFound {
                section_id: section_id.to_owned(),
            });
        }
        self.section_mute_gains
            .insert(section_id.to_owned(), gain.clamp(0.0, 2.0));
        Ok(())
    }

    pub fn family_summaries(&self) -> Vec<OrchestrationFamilySummary> {
        let mut summaries = Vec::with_capacity(ORDERED_FAMILIES.len());
        for family in ORDERED_FAMILIES {
            let mut section_ids = Vec::new();
            let mut total_players = 0_u32;
            let mut total_desks = 0_u32;
            for slot in &self.ensemble.sections {
                if slot.family == family {
                    section_ids.push(slot.section_id.clone());
                    total_players = total_players.saturating_add(u32::from(slot.players));
                    total_desks = total_desks.saturating_add(u32::from(slot.desks));
                }
            }
            summaries.push(OrchestrationFamilySummary {
                family,
                label_zh: family.display_name_zh(),
                section_count: section_ids.len(),
                total_players,
                total_desks,
                section_ids,
            });
        }
        summaries
    }

    pub fn sections_in_family(&self, family: InstrumentFamily) -> Vec<&SectionSlot> {
        self.ensemble
            .sections
            .iter()
            .filter(|slot| slot.family == family)
            .collect()
    }

    pub fn switch_section_articulation(
        &mut self,
        section_id: &str,
        articulation: OrchestrationArticulationKind,
    ) -> Result<ArticulationSwitchMapping, OrchestrationBridgeError> {
        let mappings = self.section_articulations.get(section_id).ok_or_else(|| {
            OrchestrationBridgeError::SectionNotFound {
                section_id: section_id.to_owned(),
            }
        })?;
        let selected = mappings
            .iter()
            .find(|item| item.articulation == articulation)
            .cloned()
            .ok_or_else(|| OrchestrationBridgeError::ArticulationUnavailable {
                section_id: section_id.to_owned(),
                articulation_label_zh: articulation.label_zh().to_owned(),
            })?;
        self.active_articulations
            .insert(section_id.to_owned(), articulation);
        let next_frame = selected.to_expression_frame(self.expression_snapshot.cc7_volume);
        self.expression_snapshot.active_articulation_zh = selected.label_zh;
        self.expression_snapshot.push_sample(next_frame);
        Ok(selected)
    }

    pub fn lookup_articulation_by_keyswitch(
        &self,
        section_id: &str,
        keyswitch_pitch: u8,
    ) -> Option<&ArticulationSwitchMapping> {
        let mappings = self.section_articulations.get(section_id)?;
        mappings
            .iter()
            .find(|item| item.keyswitch_pitch == keyswitch_pitch)
    }

    pub fn active_articulation(&self, section_id: &str) -> Option<OrchestrationArticulationKind> {
        self.active_articulations.get(section_id).copied()
    }

    pub fn articulation_mappings(&self, section_id: &str) -> Option<&[ArticulationSwitchMapping]> {
        self.section_articulations
            .get(section_id)
            .map(Vec::as_slice)
    }

    pub fn audit_section_sounding_pitches(
        &mut self,
        section_id: &str,
        sounding_pitches: &[u8],
    ) -> Result<RangeAlertCounts, OrchestrationBridgeError> {
        let instrument_id = self
            .ensemble
            .section(section_id)
            .map(|slot| slot.instrument_id.clone())
            .ok_or_else(|| OrchestrationBridgeError::SectionNotFound {
                section_id: section_id.to_owned(),
            })?;
        let spec = find_instrument_spec(&instrument_id).ok_or_else(|| {
            OrchestrationBridgeError::UnknownInstrument {
                instrument_id: instrument_id.clone(),
            }
        })?;
        let mut counts = RangeAlertCounts::default();
        for &pitch in sounding_pitches {
            if pitch > 127 {
                return Err(OrchestrationBridgeError::InvalidPitch { pitch });
            }
            counts.record(spec.classify_sounding_pitch(pitch));
        }
        self.section_range_alerts
            .insert(section_id.to_owned(), counts);
        Ok(counts)
    }

    pub fn audit_section_written_pitches(
        &mut self,
        section_id: &str,
        written_pitches: &[u8],
    ) -> Result<RangeAlertCounts, OrchestrationBridgeError> {
        let instrument_id = self
            .ensemble
            .section(section_id)
            .map(|slot| slot.instrument_id.clone())
            .ok_or_else(|| OrchestrationBridgeError::SectionNotFound {
                section_id: section_id.to_owned(),
            })?;
        let spec = find_instrument_spec(&instrument_id).ok_or_else(|| {
            OrchestrationBridgeError::UnknownInstrument {
                instrument_id: instrument_id.clone(),
            }
        })?;
        let mut counts = RangeAlertCounts::default();
        for &written in written_pitches {
            match spec.written_to_sounding(written) {
                Ok(sounding) => counts.record(spec.classify_sounding_pitch(sounding)),
                Err(_) => {
                    let computed = i16::from(written) + i16::from(spec.transposition_semitones);
                    if computed < 0 {
                        counts.record(PitchZoneStatus::OutOfRangeLow);
                    } else {
                        counts.record(PitchZoneStatus::OutOfRangeHigh);
                    }
                }
            }
        }
        self.section_range_alerts
            .insert(section_id.to_owned(), counts);
        Ok(counts)
    }

    pub fn total_range_alerts(&self) -> RangeAlertCounts {
        let mut total = RangeAlertCounts::default();
        for counts in self.section_range_alerts.values() {
            total.merge(counts);
        }
        total
    }

    pub fn build_divisi_targets(&self) -> Vec<DivisiVoiceTarget> {
        let mut targets = Vec::new();
        for (idx, slot) in self.ensemble.sections.iter().enumerate() {
            if targets.len() >= MAX_DIVISI_TARGETS {
                break;
            }
            let Some(spec) = find_instrument_spec(&slot.instrument_id) else {
                continue;
            };
            targets.push(DivisiVoiceTarget {
                section_id: slot.section_id.clone(),
                display_name_zh: slot.label_zh.clone(),
                rank_order: idx as u16,
                players: slot.players,
                desks: slot.desks,
                playable_min: spec.playable_min,
                safe_min: spec.safe_min,
                safe_max: spec.safe_max,
                playable_max: spec.playable_max,
            });
        }
        targets
    }

    pub fn build_stage_placements(&self) -> Vec<SectionStagePlacement> {
        self.ensemble
            .sections
            .iter()
            .map(|slot| {
                let gain = self
                    .section_mute_gains
                    .get(&slot.section_id)
                    .copied()
                    .unwrap_or(1.0);
                SectionStagePlacement {
                    stage_x_meters: slot.stage_x_meters,
                    stage_y_meters: slot.stage_y_meters,
                    solo_or_mute_gain: gain,
                }
                .sanitized()
            })
            .collect()
    }

    pub fn split_and_audit_notes(
        &mut self,
        source_notes: &[MidiNote],
        strategy: DivisiStrategy,
        crossing_min_duration_ticks: u64,
    ) -> Result<(DivisiSplitResult, Vec<VoicingConflict>), DivisiError> {
        let targets = self.build_divisi_targets();
        let split = split_chord_texture(source_notes, &targets, strategy)?;
        let min_ticks = if crossing_min_duration_ticks == 0 {
            DEFAULT_CROSSING_MIN_DURATION_TICKS
        } else {
            crossing_min_duration_ticks
        };
        let conflicts = audit_orchestral_voicing(&split.assigned_notes, &targets, min_ticks);
        self.last_voicing_conflicts = conflicts.clone();
        Ok((split, conflicts))
    }

    pub fn last_voicing_conflicts(&self) -> &[VoicingConflict] {
        &self.last_voicing_conflicts
    }

    pub fn voicing_conflict_error_count(&self) -> usize {
        self.last_voicing_conflicts
            .iter()
            .filter(|conflict| conflict.severity == ConflictSeverity::Error)
            .count()
    }

    pub fn update_macro_expression(&mut self, frame: ExpressionControlFrame) {
        self.expression_snapshot.push_sample(frame);
    }

    pub fn set_mic_mix(&mut self, mix: MicMixLevels) {
        self.mic_mix = mix.sanitized();
    }

    pub fn mic_mix(&self) -> MicMixLevels {
        self.mic_mix
    }

    pub fn expression_snapshot(&self) -> &ExpressionCurveSnapshot {
        &self.expression_snapshot
    }

    pub fn sync_to_atomics(&self, sync: &OrchestrationAtomicSync) {
        sync.push_expression(self.expression_snapshot.to_expression_frame());
        sync.push_mic_mix(self.mic_mix);
        sync.publish_range_counts(&self.total_range_alerts());
    }

    pub fn snapshot(&self) -> OrchestrationBridgeSnapshot {
        let family_summaries = self.family_summaries();
        let range_alerts = self.total_range_alerts();
        let layout_label_zh = self.ensemble.layout_style.display_name_zh();
        let total_players = self.ensemble.total_players();
        let total_sections = self.ensemble.sections.len();
        let status_summary_zh = format!(
            "当前编制：{} 个声部 / {} 位乐手（{}）· {}",
            total_sections,
            total_players,
            layout_label_zh,
            range_alerts.summary_zh()
        );
        OrchestrationBridgeSnapshot {
            active_preset_id: self.ensemble.active_preset_id.clone(),
            layout_style: self.ensemble.layout_style,
            layout_label_zh,
            total_sections,
            total_players,
            family_summaries,
            range_alerts,
            voicing_conflict_count: self.last_voicing_conflicts.len(),
            expression: self.expression_snapshot.clone(),
            mic_mix: self.mic_mix,
            status_summary_zh,
        }
    }

    fn refresh_acoustic_preview_delays(&mut self) {
        if let Some(first) = self.ensemble.sections.first() {
            let placement = SectionStagePlacement {
                stage_x_meters: first.stage_x_meters,
                stage_y_meters: first.stage_y_meters,
                solo_or_mute_gain: 1.0,
            }
            .sanitized();
            self.expression_snapshot.decca_center_delay_ms =
                compute_decca_center_delay_ms(placement);
            self.expression_snapshot.early_reflection_ms =
                compute_earliest_reflection_ms(placement);
        }
    }
}

fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn sanitize_unit(value: f32, fallback: f32) -> f32 {
    sanitize_finite(value, fallback).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::id::NoteId;
    use unbound_daw_core::model::{MidiPitch, MidiVelocity};
    use unbound_daw_core::timebase::{Tick, TickDuration};

    fn make_bridge() -> OrchestrationStudioBridge {
        match OrchestrationStudioBridge::new_default() {
            Ok(bridge) => bridge,
            Err(err) => {
                assert!(false, "初始化默认管弦桥接失败: {err}");
                unreachable!()
            }
        }
    }

    fn make_note(id: u64, start: u64, duration: u64, pitch: u8, velocity: u8) -> MidiNote {
        let note_id = match NoteId::new(id) {
            Ok(value) => value,
            Err(_) => {
                assert!(false, "音符编号无效");
                unreachable!()
            }
        };
        let dur = match TickDuration::new(duration) {
            Ok(value) => value,
            Err(_) => {
                assert!(false, "音符时值无效");
                unreachable!()
            }
        };
        let midi_pitch = match MidiPitch::new(pitch) {
            Ok(value) => value,
            Err(_) => {
                assert!(false, "音高值无效");
                unreachable!()
            }
        };
        let midi_vel = match MidiVelocity::new(velocity) {
            Ok(value) => value,
            Err(_) => {
                assert!(false, "力度值无效");
                unreachable!()
            }
        };
        MidiNote {
            id: note_id,
            start_offset: Tick::new(start),
            duration: dur,
            pitch: midi_pitch,
            velocity: midi_vel,
            extra_fields: BTreeMap::new(),
        }
    }

    #[test]
    fn family_grouping_covers_all_four_families() {
        let bridge = make_bridge();
        let summaries = bridge.family_summaries();
        assert_eq!(summaries.len(), 4);
        assert_eq!(summaries[0].label_zh, "弦乐组");
        assert_eq!(summaries[1].label_zh, "木管组");
        assert_eq!(summaries[2].label_zh, "铜管组");
        assert_eq!(summaries[3].label_zh, "打击乐组");
        let total_players: u32 = summaries.iter().map(|item| item.total_players).sum();
        assert_eq!(total_players, bridge.ensemble().total_players());
        assert!(summaries[0].section_count >= 5);
    }

    #[test]
    fn switching_seating_layout_updates_label_and_delays() {
        let mut bridge = make_bridge();
        assert_eq!(bridge.snapshot().layout_label_zh, "美式摆位");
        let before_delay = bridge.expression_snapshot().decca_center_delay_ms;
        bridge.apply_layout(SeatingLayoutStyle::German);
        assert_eq!(bridge.snapshot().layout_label_zh, "德式摆位");
        assert!(before_delay >= 0.0);
        assert!(bridge.expression_snapshot().early_reflection_ms >= 0.0);
    }

    #[test]
    fn articulation_switch_updates_expression_history() {
        let mut bridge = make_bridge();
        let first_id = bridge.ensemble().sections[0].section_id.clone();
        let switched =
            bridge.switch_section_articulation(&first_id, OrchestrationArticulationKind::Spiccato);
        assert!(switched.is_ok());
        if let Ok(mapping) = switched {
            assert_eq!(mapping.label_zh, "跳弓");
            assert!(mapping.short_attack_hint);
            assert_eq!(
                bridge.active_articulation(&first_id),
                Some(OrchestrationArticulationKind::Spiccato)
            );
            assert_eq!(bridge.expression_snapshot().active_articulation_zh, "跳弓");
            assert_eq!(bridge.expression_snapshot().sync_sequence, 1);
            let found = bridge.lookup_articulation_by_keyswitch(&first_id, mapping.keyswitch_pitch);
            assert!(found.is_some());
        }
    }

    #[test]
    fn articulation_switch_rejects_unavailable_technique_for_family() {
        let mut bridge = make_bridge();
        let strings = bridge.sections_in_family(InstrumentFamily::Strings);
        assert!(!strings.is_empty());
        let violin_id = strings[0].section_id.clone();
        let result =
            bridge.switch_section_articulation(&violin_id, OrchestrationArticulationKind::Roll);
        assert!(matches!(
            result,
            Err(OrchestrationBridgeError::ArticulationUnavailable { .. })
        ));
    }

    #[test]
    fn range_alert_counts_classify_safe_warning_and_error() {
        let mut bridge = make_bridge();
        let strings = bridge.sections_in_family(InstrumentFamily::Strings);
        assert!(!strings.is_empty());
        let section_id = strings[0].section_id.clone();
        let counts = bridge.audit_section_sounding_pitches(&section_id, &[20, 60, 72, 120]);
        assert!(counts.is_ok());
        if let Ok(result) = counts {
            assert_eq!(result.total_checked(), 4);
            assert!(result.total_errors() >= 2);
            assert!(result.has_alerts());
            assert!(result.summary_zh().contains("音域告警"));
        }
        let total = bridge.total_range_alerts();
        assert_eq!(total.total_checked(), 4);
    }

    #[test]
    fn written_pitch_transposition_audit_detects_out_of_bounds() {
        let mut bridge = make_bridge();
        let woodwinds = bridge.sections_in_family(InstrumentFamily::Woodwinds);
        assert!(!woodwinds.is_empty());
        let target_id = woodwinds[0].section_id.clone();
        let counts = bridge.audit_section_written_pitches(&target_id, &[0, 64, 126]);
        assert!(counts.is_ok());
        if let Ok(result) = counts {
            assert_eq!(result.total_checked(), 3);
            assert!(result.has_alerts());
        }
    }

    #[test]
    fn divisi_split_and_conflict_audit_runs_deterministically() {
        let mut bridge = make_bridge();
        let notes = vec![
            make_note(1, 0, 960, 76, 92),
            make_note(2, 0, 960, 67, 88),
            make_note(3, 0, 960, 60, 84),
            make_note(4, 0, 960, 48, 90),
        ];
        let result = bridge.split_and_audit_notes(&notes, DivisiStrategy::SectionAutoVoicing, 240);
        assert!(result.is_ok());
        if let Ok((split, conflicts)) = result {
            assert!(!split.assigned_notes.is_empty());
            assert_eq!(bridge.last_voicing_conflicts().len(), conflicts.len());
            assert!(bridge.voicing_conflict_error_count() <= conflicts.len());
        }
    }

    #[test]
    fn expression_snapshot_clamps_non_finite_and_out_of_range_values() {
        let mut bridge = make_bridge();
        bridge.update_macro_expression(ExpressionControlFrame {
            cc1_dynamics: f32::NAN,
            cc11_expression: 1.8,
            cc7_volume: -0.4,
            vibrato_depth: f32::INFINITY,
            vibrato_rate_hz: 12.0,
        });
        let snap = bridge.expression_snapshot();
        assert!((0.0..=1.0).contains(&snap.cc1_dynamics));
        assert_eq!(snap.cc11_expression, 1.0);
        assert_eq!(snap.cc7_volume, 0.0);
        assert!((0.0..=1.0).contains(&snap.vibrato_depth));
        assert_eq!(snap.vibrato_rate_hz, 7.5);
    }

    #[test]
    fn atomic_sync_roundtrips_expression_mix_delays_and_counts() {
        let mut bridge = make_bridge();
        let first_id = bridge.ensemble().sections[0].section_id.clone();
        let _ = bridge.audit_section_sounding_pitches(&first_id, &[10, 64, 125]);
        bridge.update_macro_expression(ExpressionControlFrame {
            cc1_dynamics: 0.44,
            cc11_expression: 0.77,
            cc7_volume: 0.91,
            vibrato_depth: 0.28,
            vibrato_rate_hz: 5.8,
        });
        bridge.set_mic_mix(MicMixLevels {
            close_gain: 0.4,
            decca_tree_gain: 0.9,
            outrigger_gain: 0.5,
            ambient_gain: 0.3,
            hall_decay_seconds: 2.2,
            stereo_width: 1.15,
        });
        let sync = OrchestrationAtomicSync::new();
        bridge.sync_to_atomics(&sync);
        sync.publish_acoustic_telemetry(StageAcousticTelemetry {
            decca_center_delay_ms: 14.5,
            early_reflection_ms: 21.0,
            close_peak_db: -6.0,
            decca_peak_db: -4.0,
            outrigger_peak_db: -8.0,
            ambient_peak_db: -12.0,
        });
        let expr = sync.load_expression();
        let mix = sync.load_mic_mix();
        let (decca_ms, er_ms) = sync.load_acoustic_delays_ms();
        let (_warnings, errors) = sync.load_range_counts();
        assert!((expr.cc1_dynamics - 0.44).abs() < 1e-6);
        assert!((mix.hall_decay_seconds - 2.2).abs() < 1e-6);
        assert!((decca_ms - 14.5).abs() < 1e-6);
        assert!((er_ms - 21.0).abs() < 1e-6);
        assert!(errors >= 2);
        assert!(sync.sync_sequence() >= 4);
    }

    #[test]
    fn move_section_and_mute_gain_propagate_to_stage_placements() {
        let mut bridge = make_bridge();
        let first_id = bridge.ensemble().sections[0].section_id.clone();
        let moved = bridge.move_section(&first_id, 99.0, -5.0);
        assert!(moved.is_ok());
        if let Ok(placement) = moved {
            assert_eq!(placement.stage_x_meters, 10.0);
            assert_eq!(placement.stage_y_meters, 0.0);
        }
        assert!(bridge.set_section_mute_gain(&first_id, 0.5).is_ok());
        assert!(matches!(
            bridge.set_section_mute_gain(&first_id, f32::NAN),
            Err(OrchestrationBridgeError::NonFiniteGain { .. })
        ));
        let placements = bridge.build_stage_placements();
        assert!((placements[0].solo_or_mute_gain - 0.5).abs() < 1e-6);
    }
}
