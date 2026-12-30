use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};

use crate::views::modular_patchbay_canvas_ui::copy::{
    COPY_DOMAIN_AUDIO, COPY_DOMAIN_CV_BIPOLAR, COPY_DOMAIN_CV_UNIPOLAR, COPY_DOMAIN_GATE,
    COPY_DOMAIN_PITCH, COPY_DOMAIN_TRIGGER, COPY_KNOB_ATTACK, COPY_KNOB_BIAS, COPY_KNOB_CH1,
    COPY_KNOB_CH2, COPY_KNOB_CUTOFF, COPY_KNOB_DECAY, COPY_KNOB_DEPTH, COPY_KNOB_DRIVE,
    COPY_KNOB_FREQ, COPY_KNOB_GAIN, COPY_KNOB_MASTER, COPY_KNOB_NOISE, COPY_KNOB_PWM,
    COPY_KNOB_RATE, COPY_KNOB_RELEASE, COPY_KNOB_RESONANCE, COPY_KNOB_SHAPE, COPY_KNOB_SLEW,
    COPY_KNOB_SUSTAIN, COPY_MODULE_AMPLIFIER, COPY_MODULE_ENVELOPE, COPY_MODULE_FILTER,
    COPY_MODULE_LFO, COPY_MODULE_MIXER, COPY_MODULE_OSCILLATOR, COPY_MODULE_SAMPLE_HOLD,
    COPY_MODULE_TITLE_ADSR, COPY_MODULE_TITLE_LFO, COPY_MODULE_TITLE_MIXER, COPY_MODULE_TITLE_SH,
    COPY_MODULE_TITLE_VCA, COPY_MODULE_TITLE_VCF, COPY_MODULE_TITLE_VCO, COPY_PORT_AUDIO_IN,
    COPY_PORT_AUDIO_OUT, COPY_PORT_BP_OUT, COPY_PORT_CUTOFF_IN, COPY_PORT_CV_IN, COPY_PORT_ENV_OUT,
    COPY_PORT_FB_IN, COPY_PORT_FM_IN, COPY_PORT_GATE_IN, COPY_PORT_IN_A, COPY_PORT_IN_B,
    COPY_PORT_LFO_BI_OUT, COPY_PORT_LFO_UNI_OUT, COPY_PORT_LP_OUT, COPY_PORT_MIX_OUT,
    COPY_PORT_PITCH_IN, COPY_PORT_SAW_OUT, COPY_PORT_STEP_OUT, COPY_PORT_SYNC_IN,
    COPY_PORT_TRIG_IN, COPY_STATUS_CABLE_DRAG, COPY_STATUS_CABLE_SELECTED,
    COPY_STATUS_FEEDBACK_TOGGLED, COPY_STATUS_KNOB_ADJUSTED, COPY_STATUS_MODULE_SELECTED,
    COPY_STATUS_READY,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const RACK_ROW_COUNT: usize = 2;
pub const RACK_TOTAL_HP: u8 = 84;
pub const CABLE_BEZIER_SEGMENTS: usize = 18;
pub const MODULAR_PATCHBAY_MAX_PRIMITIVES: usize = 1350;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignalDomain {
    Audio,
    PitchVOct,
    Gate,
    Trigger,
    CvBipolar,
    CvUnipolar,
}

impl SignalDomain {
    pub const ALL: [Self; 6] = [
        Self::Audio,
        Self::PitchVOct,
        Self::Gate,
        Self::Trigger,
        Self::CvBipolar,
        Self::CvUnipolar,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => COPY_DOMAIN_AUDIO,
            Self::PitchVOct => COPY_DOMAIN_PITCH,
            Self::Gate => COPY_DOMAIN_GATE,
            Self::Trigger => COPY_DOMAIN_TRIGGER,
            Self::CvBipolar => COPY_DOMAIN_CV_BIPOLAR,
            Self::CvUnipolar => COPY_DOMAIN_CV_UNIPOLAR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleKind {
    Vco,
    Vcf,
    Adsr,
    Lfo,
    Vca,
    SampleAndHold,
    Mixer,
}

impl ModuleKind {
    #[must_use]
    pub const fn category_label_zh(self) -> &'static str {
        match self {
            Self::Vco => COPY_MODULE_OSCILLATOR,
            Self::Vcf => COPY_MODULE_FILTER,
            Self::Adsr => COPY_MODULE_ENVELOPE,
            Self::Lfo => COPY_MODULE_LFO,
            Self::Vca => COPY_MODULE_AMPLIFIER,
            Self::SampleAndHold => COPY_MODULE_SAMPLE_HOLD,
            Self::Mixer => COPY_MODULE_MIXER,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CableVisualState {
    Default,
    Hovered,
    Selected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KnobState {
    pub knob_id: u32,
    pub label: &'static str,
    pub normalized: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortSpec {
    pub port_id: u32,
    pub label: &'static str,
    pub direction: PortDirection,
    pub domain: SignalDomain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortTelemetry {
    pub peak: f32,
    pub rms: f32,
}

impl Default for PortTelemetry {
    fn default() -> Self {
        Self {
            peak: 0.0,
            rms: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScopeTelemetry {
    pub samples: Vec<f32>,
    pub peak: f32,
    pub rms: f32,
}

impl Default for ScopeTelemetry {
    fn default() -> Self {
        Self {
            samples: Vec::new(),
            peak: 0.0,
            rms: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulePanelState {
    pub module_id: u32,
    pub kind: ModuleKind,
    pub title: &'static str,
    pub row: usize,
    pub hp_offset: u8,
    pub hp_width: u8,
    pub active_led: bool,
    pub knobs: Vec<KnobState>,
    pub ports: Vec<PortSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PatchCableState {
    pub cable_id: u32,
    pub from_module: u32,
    pub from_port: u32,
    pub to_module: u32,
    pub to_port: u32,
    pub domain: SignalDomain,
    pub feedback_delay_edge: bool,
    pub visual_state: CableVisualState,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragCablePreview {
    pub from_module: u32,
    pub from_port: u32,
    pub domain: SignalDomain,
    pub cursor: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModuleMovePreview {
    pub module_id: u32,
    pub target_row: usize,
    pub target_hp_offset: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModularPatchbayIntent {
    SelectModule(u32),
    MoveModulePreview {
        module_id: u32,
        target_row: usize,
        target_hp_offset: u8,
    },
    CommitModuleMove(u32),
    StartCableDrag {
        from_module: u32,
        from_port: u32,
        domain: SignalDomain,
        cursor: Vec2,
    },
    UpdateCableDrag(Vec2),
    CompleteCableDrag {
        to_module: u32,
        to_port: u32,
    },
    CancelCableDrag,
    SelectCable(u32),
    RemoveCable(u32),
    HoverPort {
        module_id: u32,
        port_id: u32,
    },
    HoverCable(u32),
    ClearHover,
    ToggleFeedbackHighlight,
    AdjustKnob {
        module_id: u32,
        knob_id: u32,
        normalized: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModularPatchbayRenderStats {
    pub chrome_primitives: usize,
    pub rack_primitives: usize,
    pub module_primitives: usize,
    pub cable_primitives: usize,
    pub scope_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModularPatchbayState {
    pub theme_id: DawThemeId,
    pub modules: Vec<ModulePanelState>,
    pub cables: Vec<PatchCableState>,
    pub port_telemetry: BTreeMap<(u32, u32), PortTelemetry>,
    pub scope: ScopeTelemetry,
    pub selected_module: Option<u32>,
    pub selected_cable: Option<u32>,
    pub hovered_port: Option<(u32, u32)>,
    pub hovered_cable: Option<u32>,
    pub drag_cable: Option<DragCablePreview>,
    pub module_move_preview: Option<ModuleMovePreview>,
    pub highlight_feedback_edges: bool,
    pub status_message: &'static str,
    next_cable_id: u32,
}

impl ModularPatchbayState {
    #[must_use]
    pub fn default_idle(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            modules: build_showcase_modules(),
            cables: Vec::new(),
            port_telemetry: BTreeMap::new(),
            scope: ScopeTelemetry {
                samples: vec![0.0; 48],
                peak: 0.0,
                rms: 0.0,
            },
            selected_module: None,
            selected_cable: None,
            hovered_port: None,
            hovered_cable: None,
            drag_cable: None,
            module_move_preview: None,
            highlight_feedback_edges: true,
            status_message: COPY_STATUS_READY,
            next_cable_id: 100,
        }
    }

    #[must_use]
    pub fn eurorack_showcase(theme_id: DawThemeId) -> Self {
        let modules = build_showcase_modules();
        let cables = vec![
            PatchCableState {
                cable_id: 1,
                from_module: 4,
                from_port: 41,
                to_module: 1,
                to_port: 11,
                domain: SignalDomain::PitchVOct,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Default,
            },
            PatchCableState {
                cable_id: 2,
                from_module: 1,
                from_port: 13,
                to_module: 2,
                to_port: 21,
                domain: SignalDomain::Audio,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Selected,
            },
            PatchCableState {
                cable_id: 3,
                from_module: 1,
                from_port: 14,
                to_module: 7,
                to_port: 71,
                domain: SignalDomain::Audio,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Default,
            },
            PatchCableState {
                cable_id: 4,
                from_module: 3,
                from_port: 33,
                to_module: 2,
                to_port: 22,
                domain: SignalDomain::CvUnipolar,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Default,
            },
            PatchCableState {
                cable_id: 5,
                from_module: 4,
                from_port: 42,
                to_module: 3,
                to_port: 31,
                domain: SignalDomain::Gate,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Default,
            },
            PatchCableState {
                cable_id: 6,
                from_module: 4,
                from_port: 42,
                to_module: 6,
                to_port: 61,
                domain: SignalDomain::Trigger,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Default,
            },
            PatchCableState {
                cable_id: 7,
                from_module: 2,
                from_port: 23,
                to_module: 5,
                to_port: 51,
                domain: SignalDomain::Audio,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Default,
            },
            PatchCableState {
                cable_id: 8,
                from_module: 3,
                from_port: 33,
                to_module: 5,
                to_port: 52,
                domain: SignalDomain::CvUnipolar,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Default,
            },
            PatchCableState {
                cable_id: 9,
                from_module: 6,
                from_port: 62,
                to_module: 1,
                to_port: 12,
                domain: SignalDomain::CvBipolar,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Hovered,
            },
            PatchCableState {
                cable_id: 10,
                from_module: 5,
                from_port: 53,
                to_module: 7,
                to_port: 72,
                domain: SignalDomain::Audio,
                feedback_delay_edge: false,
                visual_state: CableVisualState::Default,
            },
            PatchCableState {
                cable_id: 11,
                from_module: 7,
                from_port: 74,
                to_module: 2,
                to_port: 22,
                domain: SignalDomain::CvBipolar,
                feedback_delay_edge: true,
                visual_state: CableVisualState::Default,
            },
        ];

        let mut port_telemetry = BTreeMap::new();
        let active_levels = [
            ((1, 11), 0.52, 0.34),
            ((1, 12), 0.68, 0.44),
            ((1, 13), 0.91, 0.62),
            ((1, 14), 0.78, 0.51),
            ((2, 21), 0.88, 0.59),
            ((2, 22), 0.64, 0.41),
            ((2, 23), 0.74, 0.49),
            ((3, 31), 0.95, 0.50),
            ((3, 33), 0.82, 0.54),
            ((4, 41), 0.60, 0.42),
            ((4, 42), 0.92, 0.48),
            ((5, 51), 0.73, 0.47),
            ((5, 52), 0.80, 0.52),
            ((5, 53), 0.84, 0.55),
            ((6, 61), 0.89, 0.31),
            ((6, 62), 0.66, 0.43),
            ((7, 71), 0.76, 0.50),
            ((7, 72), 0.85, 0.57),
            ((7, 74), 0.71, 0.45),
        ];
        for (key, peak, rms) in active_levels {
            port_telemetry.insert(key, PortTelemetry { peak, rms });
        }

        let scope = build_showcase_scope();

        Self {
            theme_id,
            modules,
            cables,
            port_telemetry,
            scope,
            selected_module: Some(2),
            selected_cable: Some(2),
            hovered_port: Some((1, 13)),
            hovered_cable: Some(9),
            drag_cable: None,
            module_move_preview: None,
            highlight_feedback_edges: true,
            status_message: COPY_STATUS_READY,
            next_cable_id: 200,
        }
    }

    #[must_use]
    pub fn full_load_stress_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::eurorack_showcase(theme_id);
        state.modules = build_stress_modules();
        state.cables = build_stress_cables();
        state.drag_cable = Some(DragCablePreview {
            from_module: 1,
            from_port: 13,
            domain: SignalDomain::Audio,
            cursor: Vec2::new(920.0, 560.0),
        });
        for m in &state.modules {
            for p in &m.ports {
                state
                    .port_telemetry
                    .entry((m.module_id, p.port_id))
                    .or_insert(PortTelemetry {
                        peak: 0.72,
                        rms: 0.46,
                    });
            }
        }
        state
    }

    #[must_use]
    pub fn feedback_edge_count(&self) -> usize {
        self.cables.iter().filter(|c| c.feedback_delay_edge).count()
    }
}

fn build_showcase_scope() -> ScopeTelemetry {
    let sample_count = 64usize;
    let mut samples = Vec::with_capacity(sample_count);
    let mut sum_sq = 0.0_f32;
    let mut peak = 0.0_f32;
    for i in 0..sample_count {
        let t = i as f32 / (sample_count.saturating_sub(1)) as f32;
        let phase = t * std::f32::consts::TAU * 3.0;
        let val =
            (phase.sin() * 0.62 + (phase * 2.0 + 0.4).sin() * 0.24 + (phase * 3.0).cos() * 0.12)
                .clamp(-1.0, 1.0);
        peak = peak.max(val.abs());
        sum_sq += val * val;
        samples.push(val);
    }
    let rms = (sum_sq / sample_count as f32).sqrt();
    ScopeTelemetry { samples, peak, rms }
}

fn build_showcase_modules() -> Vec<ModulePanelState> {
    vec![
        ModulePanelState {
            module_id: 1,
            kind: ModuleKind::Vco,
            title: COPY_MODULE_TITLE_VCO,
            row: 0,
            hp_offset: 0,
            hp_width: 24,
            active_led: true,
            knobs: vec![
                KnobState {
                    knob_id: 1,
                    label: COPY_KNOB_FREQ,
                    normalized: 0.58,
                },
                KnobState {
                    knob_id: 2,
                    label: COPY_KNOB_SHAPE,
                    normalized: 0.72,
                },
                KnobState {
                    knob_id: 3,
                    label: COPY_KNOB_PWM,
                    normalized: 0.44,
                },
            ],
            ports: vec![
                PortSpec {
                    port_id: 11,
                    label: COPY_PORT_PITCH_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::PitchVOct,
                },
                PortSpec {
                    port_id: 12,
                    label: COPY_PORT_FM_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::CvBipolar,
                },
                PortSpec {
                    port_id: 13,
                    label: COPY_PORT_AUDIO_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::Audio,
                },
                PortSpec {
                    port_id: 14,
                    label: COPY_PORT_SAW_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::Audio,
                },
            ],
        },
        ModulePanelState {
            module_id: 2,
            kind: ModuleKind::Vcf,
            title: COPY_MODULE_TITLE_VCF,
            row: 0,
            hp_offset: 24,
            hp_width: 22,
            active_led: true,
            knobs: vec![
                KnobState {
                    knob_id: 1,
                    label: COPY_KNOB_CUTOFF,
                    normalized: 0.64,
                },
                KnobState {
                    knob_id: 2,
                    label: COPY_KNOB_RESONANCE,
                    normalized: 0.48,
                },
                KnobState {
                    knob_id: 3,
                    label: COPY_KNOB_DRIVE,
                    normalized: 0.35,
                },
            ],
            ports: vec![
                PortSpec {
                    port_id: 21,
                    label: COPY_PORT_AUDIO_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::Audio,
                },
                PortSpec {
                    port_id: 22,
                    label: COPY_PORT_CUTOFF_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::CvUnipolar,
                },
                PortSpec {
                    port_id: 23,
                    label: COPY_PORT_LP_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::Audio,
                },
                PortSpec {
                    port_id: 24,
                    label: COPY_PORT_BP_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::Audio,
                },
            ],
        },
        ModulePanelState {
            module_id: 3,
            kind: ModuleKind::Adsr,
            title: COPY_MODULE_TITLE_ADSR,
            row: 0,
            hp_offset: 46,
            hp_width: 20,
            active_led: true,
            knobs: vec![
                KnobState {
                    knob_id: 1,
                    label: COPY_KNOB_ATTACK,
                    normalized: 0.18,
                },
                KnobState {
                    knob_id: 2,
                    label: COPY_KNOB_DECAY,
                    normalized: 0.52,
                },
                KnobState {
                    knob_id: 3,
                    label: COPY_KNOB_SUSTAIN,
                    normalized: 0.68,
                },
                KnobState {
                    knob_id: 4,
                    label: COPY_KNOB_RELEASE,
                    normalized: 0.42,
                },
            ],
            ports: vec![
                PortSpec {
                    port_id: 31,
                    label: COPY_PORT_GATE_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::Gate,
                },
                PortSpec {
                    port_id: 32,
                    label: COPY_PORT_TRIG_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::Trigger,
                },
                PortSpec {
                    port_id: 33,
                    label: COPY_PORT_ENV_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::CvUnipolar,
                },
            ],
        },
        ModulePanelState {
            module_id: 4,
            kind: ModuleKind::Lfo,
            title: COPY_MODULE_TITLE_LFO,
            row: 0,
            hp_offset: 66,
            hp_width: 18,
            active_led: true,
            knobs: vec![
                KnobState {
                    knob_id: 1,
                    label: COPY_KNOB_RATE,
                    normalized: 0.39,
                },
                KnobState {
                    knob_id: 2,
                    label: COPY_KNOB_DEPTH,
                    normalized: 0.77,
                },
            ],
            ports: vec![
                PortSpec {
                    port_id: 41,
                    label: COPY_PORT_LFO_BI_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::PitchVOct,
                },
                PortSpec {
                    port_id: 42,
                    label: COPY_PORT_SYNC_IN,
                    direction: PortDirection::Output,
                    domain: SignalDomain::Gate,
                },
                PortSpec {
                    port_id: 43,
                    label: COPY_PORT_LFO_UNI_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::CvUnipolar,
                },
            ],
        },
        ModulePanelState {
            module_id: 5,
            kind: ModuleKind::Vca,
            title: COPY_MODULE_TITLE_VCA,
            row: 1,
            hp_offset: 0,
            hp_width: 24,
            active_led: true,
            knobs: vec![
                KnobState {
                    knob_id: 1,
                    label: COPY_KNOB_GAIN,
                    normalized: 0.81,
                },
                KnobState {
                    knob_id: 2,
                    label: COPY_KNOB_BIAS,
                    normalized: 0.22,
                },
            ],
            ports: vec![
                PortSpec {
                    port_id: 51,
                    label: COPY_PORT_AUDIO_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::Audio,
                },
                PortSpec {
                    port_id: 52,
                    label: COPY_PORT_CV_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::CvUnipolar,
                },
                PortSpec {
                    port_id: 53,
                    label: COPY_PORT_MIX_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::Audio,
                },
            ],
        },
        ModulePanelState {
            module_id: 6,
            kind: ModuleKind::SampleAndHold,
            title: COPY_MODULE_TITLE_SH,
            row: 1,
            hp_offset: 24,
            hp_width: 24,
            active_led: true,
            knobs: vec![
                KnobState {
                    knob_id: 1,
                    label: COPY_KNOB_NOISE,
                    normalized: 0.61,
                },
                KnobState {
                    knob_id: 2,
                    label: COPY_KNOB_SLEW,
                    normalized: 0.29,
                },
            ],
            ports: vec![
                PortSpec {
                    port_id: 61,
                    label: COPY_PORT_TRIG_IN,
                    direction: PortDirection::Input,
                    domain: SignalDomain::Trigger,
                },
                PortSpec {
                    port_id: 62,
                    label: COPY_PORT_STEP_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::CvBipolar,
                },
            ],
        },
        ModulePanelState {
            module_id: 7,
            kind: ModuleKind::Mixer,
            title: COPY_MODULE_TITLE_MIXER,
            row: 1,
            hp_offset: 48,
            hp_width: 36,
            active_led: true,
            knobs: vec![
                KnobState {
                    knob_id: 1,
                    label: COPY_KNOB_CH1,
                    normalized: 0.66,
                },
                KnobState {
                    knob_id: 2,
                    label: COPY_KNOB_CH2,
                    normalized: 0.78,
                },
                KnobState {
                    knob_id: 3,
                    label: COPY_KNOB_MASTER,
                    normalized: 0.86,
                },
            ],
            ports: vec![
                PortSpec {
                    port_id: 71,
                    label: COPY_PORT_IN_A,
                    direction: PortDirection::Input,
                    domain: SignalDomain::Audio,
                },
                PortSpec {
                    port_id: 72,
                    label: COPY_PORT_IN_B,
                    direction: PortDirection::Input,
                    domain: SignalDomain::Audio,
                },
                PortSpec {
                    port_id: 73,
                    label: COPY_PORT_MIX_OUT,
                    direction: PortDirection::Output,
                    domain: SignalDomain::Audio,
                },
                PortSpec {
                    port_id: 74,
                    label: COPY_PORT_FB_IN,
                    direction: PortDirection::Output,
                    domain: SignalDomain::CvBipolar,
                },
            ],
        },
    ]
}

fn build_stress_modules() -> Vec<ModulePanelState> {
    let mut modules = Vec::with_capacity(14);
    let kinds = [
        (ModuleKind::Vco, COPY_MODULE_TITLE_VCO),
        (ModuleKind::Vcf, COPY_MODULE_TITLE_VCF),
        (ModuleKind::Adsr, COPY_MODULE_TITLE_ADSR),
        (ModuleKind::Lfo, COPY_MODULE_TITLE_LFO),
        (ModuleKind::Vca, COPY_MODULE_TITLE_VCA),
        (ModuleKind::SampleAndHold, COPY_MODULE_TITLE_SH),
        (ModuleKind::Mixer, COPY_MODULE_TITLE_MIXER),
    ];
    for row in 0..RACK_ROW_COUNT {
        for col in 0..7usize {
            let id = (row * 7 + col + 1) as u32;
            let (kind, title) = kinds[(row + col) % kinds.len()];
            modules.push(ModulePanelState {
                module_id: id,
                kind,
                title,
                row,
                hp_offset: (col as u8) * 12,
                hp_width: 12,
                active_led: true,
                knobs: vec![
                    KnobState {
                        knob_id: 1,
                        label: COPY_KNOB_FREQ,
                        normalized: 0.4 + (col as f32 * 0.08).min(0.55),
                    },
                    KnobState {
                        knob_id: 2,
                        label: COPY_KNOB_DEPTH,
                        normalized: 0.65,
                    },
                ],
                ports: vec![
                    PortSpec {
                        port_id: id * 10 + 1,
                        label: COPY_PORT_AUDIO_IN,
                        direction: PortDirection::Input,
                        domain: SignalDomain::Audio,
                    },
                    PortSpec {
                        port_id: id * 10 + 2,
                        label: COPY_PORT_CV_IN,
                        direction: PortDirection::Input,
                        domain: SignalDomain::CvBipolar,
                    },
                    PortSpec {
                        port_id: id * 10 + 3,
                        label: COPY_PORT_MIX_OUT,
                        direction: PortDirection::Output,
                        domain: SignalDomain::ALL[(row + col) % SignalDomain::ALL.len()],
                    },
                ],
            });
        }
    }
    modules
}

fn build_stress_cables() -> Vec<PatchCableState> {
    let mut cables = Vec::with_capacity(18);
    for i in 0..18usize {
        let from_module = (i % 14 + 1) as u32;
        let to_module = ((i * 3 + 4) % 14 + 1) as u32;
        let domain = SignalDomain::ALL[i % SignalDomain::ALL.len()];
        cables.push(PatchCableState {
            cable_id: (i + 1) as u32,
            from_module,
            from_port: from_module * 10 + 3,
            to_module,
            to_port: to_module * 10 + 1 + (i as u32 % 2),
            domain,
            feedback_delay_edge: i % 5 == 0,
            visual_state: if i == 2 {
                CableVisualState::Selected
            } else if i == 7 {
                CableVisualState::Hovered
            } else {
                CableVisualState::Default
            },
        });
    }
    cables
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModuleLayoutRect {
    pub module_id: u32,
    pub rect: Rect,
    pub header_rect: Rect,
    pub knob_centers: BTreeMap<u32, Vec2>,
    pub knob_radius: f32,
    pub port_centers: BTreeMap<u32, Vec2>,
    pub port_radius: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModularPatchbayLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub scope_rect: Rect,
    pub legend_rect: Rect,
    pub feedback_badge_rect: Rect,
    pub rack_row_rects: [Rect; RACK_ROW_COUNT],
    pub status_bar_rect: Rect,
    pub module_rects: BTreeMap<u32, ModuleLayoutRect>,
}

impl ModularPatchbayLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2, state: &ModularPatchbayState) -> Self {
        let width = viewport_size.x.max(960.0);
        let height = viewport_size.y.max(640.0);
        let pad = 16.0;
        let gap = 12.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_h = 74.0;
        let status_h = 34.0;
        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);
        let scope_w = (width * 0.28).clamp(240.0, 340.0);
        let scope_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - scope_w - 10.0,
            header_rect.origin.y + 8.0,
            scope_w,
            header_h - 16.0,
        );
        let feedback_badge_rect = Rect::new(
            scope_rect.origin.x - 122.0,
            header_rect.origin.y + 12.0,
            110.0,
            24.0,
        );
        let legend_rect = Rect::new(
            header_rect.origin.x + 280.0,
            header_rect.origin.y + 42.0,
            (scope_rect.origin.x - header_rect.origin.x - 294.0).max(200.0),
            24.0,
        );

        let status_bar_rect = Rect::new(pad, height - pad - status_h, width - pad * 2.0, status_h);

        let rack_top = header_rect.origin.y + header_rect.size.y + gap;
        let rack_total_h = (status_bar_rect.origin.y - gap - rack_top).max(360.0);
        let row_gap = 16.0;
        let row_h = (rack_total_h - row_gap) / RACK_ROW_COUNT as f32;
        let rack_row_rects = [
            Rect::new(pad, rack_top, width - pad * 2.0, row_h),
            Rect::new(pad, rack_top + row_h + row_gap, width - pad * 2.0, row_h),
        ];

        let mut module_rects = BTreeMap::new();
        for module in &state.modules {
            let row_idx = module.row.min(RACK_ROW_COUNT - 1);
            let row_rect = rack_row_rects[row_idx];
            let inner_x = row_rect.origin.x + 8.0;
            let inner_w = row_rect.size.x - 16.0;
            let rail_h = 12.0;
            let panel_y = row_rect.origin.y + rail_h;
            let panel_h = (row_rect.size.y - rail_h * 2.0).max(120.0);

            let hp_unit = inner_w / f32::from(RACK_TOTAL_HP);
            let mx = inner_x + f32::from(module.hp_offset) * hp_unit + 2.0;
            let mw = (f32::from(module.hp_width) * hp_unit - 4.0).max(60.0);
            let rect = Rect::new(mx, panel_y, mw, panel_h);
            let header_rect = Rect::new(mx, panel_y, mw, 26.0);

            let mut knob_centers = BTreeMap::new();
            let knob_count = module.knobs.len();
            let knob_cols = knob_count.clamp(1, 2);
            let knob_rows = knob_count.div_ceil(knob_cols).max(1);
            let knob_zone_top = panel_y + 42.0;
            let knob_zone_h = (panel_h * 0.42).max(58.0);
            let knob_radius = if mw < 120.0 { 13.0 } else { 17.0 };

            for (idx, knob) in module.knobs.iter().enumerate() {
                let c = idx % knob_cols;
                let r = idx / knob_cols;
                let cols_in_row = if r + 1 == knob_rows && knob_count % knob_cols != 0 {
                    knob_count % knob_cols
                } else {
                    knob_cols
                };
                let step_x = mw / (cols_in_row as f32 + 1.0);
                let step_y = knob_zone_h / (knob_rows as f32);
                let kx = mx + step_x * (c as f32 + 1.0);
                let ky = knob_zone_top + step_y * (r as f32 + 0.5);
                knob_centers.insert(knob.knob_id, Vec2::new(kx, ky));
            }

            let mut port_centers = BTreeMap::new();
            let port_count = module.ports.len();
            let port_y = panel_y + panel_h - 32.0;
            let port_radius = if mw < 120.0 { 7.5 } else { 9.0 };
            if port_count > 0 {
                let step_x = mw / (port_count as f32 + 1.0);
                for (idx, port) in module.ports.iter().enumerate() {
                    let px = mx + step_x * (idx as f32 + 1.0);
                    port_centers.insert(port.port_id, Vec2::new(px, port_y));
                }
            }

            module_rects.insert(
                module.module_id,
                ModuleLayoutRect {
                    module_id: module.module_id,
                    rect,
                    header_rect,
                    knob_centers,
                    knob_radius,
                    port_centers,
                    port_radius,
                },
            );
        }

        Self {
            root_rect,
            header_rect,
            scope_rect,
            legend_rect,
            feedback_badge_rect,
            rack_row_rects,
            status_bar_rect,
            module_rects,
        }
    }

    #[must_use]
    pub fn port_center(&self, module_id: u32, port_id: u32) -> Option<Vec2> {
        self.module_rects
            .get(&module_id)
            .and_then(|m| m.port_centers.get(&port_id).copied())
    }
}

#[must_use]
pub fn compute_cable_bezier_points(
    start: Vec2,
    end: Vec2,
    gravity_factor: f32,
    segments: usize,
) -> Vec<Vec2> {
    let segs = segments.max(4);
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let dist = (dx * dx + dy * dy).sqrt();
    let sag = (26.0 + dist * 0.24) * gravity_factor.clamp(0.4, 2.0);
    let lateral = if dx.abs() < 40.0 { 24.0 } else { dx * 0.14 };

    let c1 = Vec2::new(start.x + lateral, start.y + sag);
    let c2 = Vec2::new(end.x - lateral, end.y + sag);

    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let inv = 1.0 - t;
        let w0 = inv * inv * inv;
        let w1 = 3.0 * inv * inv * t;
        let w2 = 3.0 * inv * t * t;
        let w3 = t * t * t;
        let x = w0 * start.x + w1 * c1.x + w2 * c2.x + w3 * end.x;
        let y = w0 * start.y + w1 * c1.y + w2 * c2.y + w3 * end.y;
        pts.push(Vec2::new(x, y));
    }
    pts
}

#[must_use]
pub fn hit_test_port(layout: &ModularPatchbayLayout, pointer: Vec2) -> Option<(u32, u32)> {
    for (&module_id, ml) in &layout.module_rects {
        let hit_r = ml.port_radius + 7.0;
        let hit_r_sq = hit_r * hit_r;
        for (&port_id, &center) in &ml.port_centers {
            let dx = pointer.x - center.x;
            let dy = pointer.y - center.y;
            if dx * dx + dy * dy <= hit_r_sq {
                return Some((module_id, port_id));
            }
        }
    }
    None
}

#[must_use]
pub fn hit_test_cable(
    layout: &ModularPatchbayLayout,
    state: &ModularPatchbayState,
    pointer: Vec2,
    tolerance: f32,
) -> Option<u32> {
    let tol_sq = tolerance.max(4.0) * tolerance.max(4.0);
    for cable in state.cables.iter().rev() {
        let Some(start) = layout.port_center(cable.from_module, cable.from_port) else {
            continue;
        };
        let Some(end) = layout.port_center(cable.to_module, cable.to_port) else {
            continue;
        };
        let grav = if cable.feedback_delay_edge { 1.25 } else { 1.0 };
        let pts = compute_cable_bezier_points(start, end, grav, CABLE_BEZIER_SEGMENTS);
        for window in pts.windows(2) {
            if point_to_segment_dist_sq(pointer, window[0], window[1]) <= tol_sq {
                return Some(cable.cable_id);
            }
        }
    }
    None
}

#[must_use]
pub fn hit_test_module(layout: &ModularPatchbayLayout, pointer: Vec2) -> Option<u32> {
    for (&module_id, ml) in &layout.module_rects {
        if rect_contains(ml.rect, pointer.x, pointer.y) {
            return Some(module_id);
        }
    }
    None
}

pub fn apply_intent(state: &mut ModularPatchbayState, intent: &ModularPatchbayIntent) {
    match intent {
        ModularPatchbayIntent::SelectModule(module_id) => {
            state.selected_module = Some(*module_id);
            state.status_message = COPY_STATUS_MODULE_SELECTED;
        }
        ModularPatchbayIntent::MoveModulePreview {
            module_id,
            target_row,
            target_hp_offset,
        } => {
            state.selected_module = Some(*module_id);
            state.module_move_preview = Some(ModuleMovePreview {
                module_id: *module_id,
                target_row: (*target_row).min(RACK_ROW_COUNT - 1),
                target_hp_offset: (*target_hp_offset).min(RACK_TOTAL_HP.saturating_sub(8)),
            });
            state.status_message = COPY_STATUS_MODULE_SELECTED;
        }
        ModularPatchbayIntent::CommitModuleMove(module_id) => {
            if let Some(preview) = state.module_move_preview.take()
                && preview.module_id == *module_id
                && let Some(module) = state.modules.iter_mut().find(|m| m.module_id == *module_id)
            {
                let max_offset = RACK_TOTAL_HP.saturating_sub(module.hp_width);
                module.row = preview.target_row.min(RACK_ROW_COUNT - 1);
                module.hp_offset = preview.target_hp_offset.min(max_offset);
            }
            state.status_message = COPY_STATUS_READY;
        }
        ModularPatchbayIntent::StartCableDrag {
            from_module,
            from_port,
            domain,
            cursor,
        } => {
            state.drag_cable = Some(DragCablePreview {
                from_module: *from_module,
                from_port: *from_port,
                domain: *domain,
                cursor: *cursor,
            });
            state.status_message = COPY_STATUS_CABLE_DRAG;
        }
        ModularPatchbayIntent::UpdateCableDrag(cursor) => {
            if let Some(drag) = state.drag_cable.as_mut() {
                drag.cursor = *cursor;
            }
        }
        ModularPatchbayIntent::CompleteCableDrag { to_module, to_port } => {
            if let Some(drag) = state.drag_cable.take()
                && !(drag.from_module == *to_module && drag.from_port == *to_port)
            {
                let id = state.next_cable_id;
                state.next_cable_id = state.next_cable_id.saturating_add(1);
                state.cables.push(PatchCableState {
                    cable_id: id,
                    from_module: drag.from_module,
                    from_port: drag.from_port,
                    to_module: *to_module,
                    to_port: *to_port,
                    domain: drag.domain,
                    feedback_delay_edge: false,
                    visual_state: CableVisualState::Selected,
                });
                state.selected_cable = Some(id);
                refresh_cable_states(state);
                state.status_message = COPY_STATUS_CABLE_SELECTED;
            } else {
                state.status_message = COPY_STATUS_READY;
            }
        }
        ModularPatchbayIntent::CancelCableDrag => {
            state.drag_cable = None;
            state.status_message = COPY_STATUS_READY;
        }
        ModularPatchbayIntent::SelectCable(cable_id) => {
            state.selected_cable = Some(*cable_id);
            refresh_cable_states(state);
            state.status_message = COPY_STATUS_CABLE_SELECTED;
        }
        ModularPatchbayIntent::RemoveCable(cable_id) => {
            state.cables.retain(|c| c.cable_id != *cable_id);
            if state.selected_cable == Some(*cable_id) {
                state.selected_cable = None;
            }
            if state.hovered_cable == Some(*cable_id) {
                state.hovered_cable = None;
            }
            state.status_message = COPY_STATUS_READY;
        }
        ModularPatchbayIntent::HoverPort { module_id, port_id } => {
            state.hovered_port = Some((*module_id, *port_id));
        }
        ModularPatchbayIntent::HoverCable(cable_id) => {
            state.hovered_cable = Some(*cable_id);
            refresh_cable_states(state);
        }
        ModularPatchbayIntent::ClearHover => {
            state.hovered_port = None;
            state.hovered_cable = None;
            refresh_cable_states(state);
        }
        ModularPatchbayIntent::ToggleFeedbackHighlight => {
            state.highlight_feedback_edges = !state.highlight_feedback_edges;
            state.status_message = COPY_STATUS_FEEDBACK_TOGGLED;
        }
        ModularPatchbayIntent::AdjustKnob {
            module_id,
            knob_id,
            normalized,
        } => {
            if let Some(module) = state.modules.iter_mut().find(|m| m.module_id == *module_id)
                && let Some(knob) = module.knobs.iter_mut().find(|k| k.knob_id == *knob_id)
            {
                knob.normalized = normalized.clamp(0.0, 1.0);
                state.status_message = COPY_STATUS_KNOB_ADJUSTED;
            }
        }
    }
}

fn refresh_cable_states(state: &mut ModularPatchbayState) {
    for cable in &mut state.cables {
        if state.selected_cable == Some(cable.cable_id) {
            cable.visual_state = CableVisualState::Selected;
        } else if state.hovered_cable == Some(cable.cable_id) {
            cable.visual_state = CableVisualState::Hovered;
        } else {
            cable.visual_state = CableVisualState::Default;
        }
    }
}

fn point_to_segment_dist_sq(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-6 {
        let dx = p.x - a.x;
        let dy = p.y - a.y;
        return dx * dx + dy * dy;
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.x + abx * t;
    let proj_y = a.y + aby * t;
    let dx = p.x - proj_x;
    let dy = p.y - proj_y;
    dx * dx + dy * dy
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
