pub const ANAFILT_W4_MAX_PRIMITIVES: usize = 1300;
pub const ANAFILT_CANVAS_NODE_COUNT: usize = 4;
pub const ANAFILT_CANVAS_RESPONSE_BINS: usize = 128;
pub const ANAFILT_CANVAS_STEP_COUNT: usize = 16;
pub const ANAFILT_CANVAS_MOD_POINTS: usize = 64;

pub const ANAFILT_MIN_FREQ_HZ: f32 = 20.0;
pub const ANAFILT_MAX_FREQ_HZ: f32 = 20_000.0;
pub const ANAFILT_MIN_DB: f32 = -24.0;
pub const ANAFILT_MAX_DB: f32 = 24.0;
pub const ANAFILT_MIN_RESONANCE: f32 = 0.0;
pub const ANAFILT_MAX_RESONANCE: f32 = 0.99;
pub const ANAFILT_MIN_VOWEL_MORPH: f32 = 0.0;
pub const ANAFILT_MAX_VOWEL_MORPH: f32 = 4.0;

const fn canvas_ui_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_ANAFILT_CANVAS_ROOT: u64 = canvas_ui_key("anafilt_response_canvas_root");
pub const KEY_ANAFILT_CANVAS_DRAW: u64 = canvas_ui_key("anafilt_response_canvas_draw");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterCanvasNodeState {
    pub enabled: bool,
    pub cutoff_hz: f32,
    pub effective_cutoff_hz: f32,
    pub resonance: f32,
    pub gain_db: f32,
    pub vowel_morph: f32,
}

impl Default for FilterCanvasNodeState {
    fn default() -> Self {
        Self {
            enabled: true,
            cutoff_hz: 1_200.0,
            effective_cutoff_hz: 1_450.0,
            resonance: 0.42,
            gain_db: 0.0,
            vowel_morph: 1.5,
        }
    }
}

impl FilterCanvasNodeState {
    #[must_use]
    pub fn sanitized(self) -> Self {
        let cutoff = if self.cutoff_hz.is_finite() {
            self.cutoff_hz
                .clamp(ANAFILT_MIN_FREQ_HZ, ANAFILT_MAX_FREQ_HZ)
        } else {
            1_000.0
        };
        let eff = if self.effective_cutoff_hz.is_finite() {
            self.effective_cutoff_hz
                .clamp(ANAFILT_MIN_FREQ_HZ, ANAFILT_MAX_FREQ_HZ)
        } else {
            cutoff
        };
        let res = if self.resonance.is_finite() {
            self.resonance
                .clamp(ANAFILT_MIN_RESONANCE, ANAFILT_MAX_RESONANCE)
        } else {
            0.0
        };
        let gain = if self.gain_db.is_finite() {
            self.gain_db.clamp(ANAFILT_MIN_DB, ANAFILT_MAX_DB)
        } else {
            0.0
        };
        let vowel = if self.vowel_morph.is_finite() {
            self.vowel_morph
                .clamp(ANAFILT_MIN_VOWEL_MORPH, ANAFILT_MAX_VOWEL_MORPH)
        } else {
            0.0
        };
        Self {
            enabled: self.enabled,
            cutoff_hz: cutoff,
            effective_cutoff_hz: eff,
            resonance: res,
            gain_db: gain,
            vowel_morph: vowel,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalogFilterCanvasViewState {
    pub selected_node: u8,
    pub active_step: u8,
    pub step_seq_enabled: bool,
    pub envelope_level: f32,
    pub lfo_value: f32,
    pub input_peak_l: f32,
    pub input_peak_r: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
    pub nodes: [FilterCanvasNodeState; ANAFILT_CANVAS_NODE_COUNT],
    pub combined_response_db: [f32; ANAFILT_CANVAS_RESPONSE_BINS],
    pub step_values: [f32; ANAFILT_CANVAS_STEP_COUNT],
    pub mod_preview: [f32; ANAFILT_CANVAS_MOD_POINTS],
}

impl Default for AnalogFilterCanvasViewState {
    fn default() -> Self {
        Self::full_load_showcase()
    }
}

impl AnalogFilterCanvasViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        let nodes = [
            FilterCanvasNodeState {
                enabled: true,
                cutoff_hz: 110.0,
                effective_cutoff_hz: 145.0,
                resonance: 0.36,
                gain_db: 4.5,
                vowel_morph: 0.65,
            },
            FilterCanvasNodeState {
                enabled: true,
                cutoff_hz: 680.0,
                effective_cutoff_hz: 960.0,
                resonance: 0.68,
                gain_db: 7.2,
                vowel_morph: 1.75,
            },
            FilterCanvasNodeState {
                enabled: true,
                cutoff_hz: 2_600.0,
                effective_cutoff_hz: 2_050.0,
                resonance: 0.54,
                gain_db: -3.5,
                vowel_morph: 2.40,
            },
            FilterCanvasNodeState {
                enabled: true,
                cutoff_hz: 7_800.0,
                effective_cutoff_hz: 9_400.0,
                resonance: 0.78,
                gain_db: 5.8,
                vowel_morph: 3.15,
            },
        ];

        let mut combined_response_db = [0.0_f32; ANAFILT_CANVAS_RESPONSE_BINS];
        for (i, slot) in combined_response_db.iter_mut().enumerate() {
            let norm = i as f32 / (ANAFILT_CANVAS_RESPONSE_BINS - 1) as f32;
            let hz = norm_to_freq_hz(norm);
            let mut db = 0.0_f32;
            for node in &nodes {
                if !node.enabled {
                    continue;
                }
                let oct = (hz / node.cutoff_hz).log2();
                let peak_width = (0.95 - node.resonance * 0.65).max(0.18);
                let bell = (-(oct * oct) / (2.0 * peak_width * peak_width)).exp();
                db += node.gain_db * 0.65 * bell + node.resonance * 10.5 * bell;
            }
            if hz > 9_500.0 {
                let roll = (hz / 9_500.0).log2().max(0.0);
                db -= roll * 14.0;
            }
            *slot = db.clamp(ANAFILT_MIN_DB, ANAFILT_MAX_DB);
        }

        let step_values = [
            0.78, 0.42, -0.25, 0.64, 0.92, 0.18, -0.58, -0.32, 0.55, 0.84, 0.28, -0.45, 0.71, 0.35,
            -0.68, 0.16,
        ];

        let mut mod_preview = [0.0_f32; ANAFILT_CANVAS_MOD_POINTS];
        for (i, slot) in mod_preview.iter_mut().enumerate() {
            let t = i as f32 / (ANAFILT_CANVAS_MOD_POINTS - 1) as f32;
            let wave = (t * std::f32::consts::TAU * 2.0).sin() * 0.58
                + (t * std::f32::consts::TAU * 5.0 + 0.6).cos() * 0.28;
            *slot = wave.clamp(-1.0, 1.0);
        }

        Self {
            selected_node: 1,
            active_step: 4,
            step_seq_enabled: true,
            envelope_level: 0.68,
            lfo_value: 0.42,
            input_peak_l: 0.74,
            input_peak_r: 0.69,
            output_peak_l: 0.86,
            output_peak_r: 0.81,
            nodes,
            combined_response_db,
            step_values,
            mod_preview,
        }
    }

    #[must_use]
    pub fn clamped_selected_node(&self) -> usize {
        usize::from(self.selected_node).min(ANAFILT_CANVAS_NODE_COUNT - 1)
    }

    #[must_use]
    pub fn clamped_active_step(&self) -> usize {
        usize::from(self.active_step).min(ANAFILT_CANVAS_STEP_COUNT - 1)
    }

    #[must_use]
    pub fn selected_vowel_morph(&self) -> f32 {
        self.nodes[self.clamped_selected_node()]
            .sanitized()
            .vowel_morph
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnalogFilterCanvasAction {
    SelectNode(u8),
    DragNodeCutoffResonance {
        node_index: u8,
        cutoff_hz: f32,
        resonance: f32,
    },
    SetStepValue {
        step_index: u8,
        value: f32,
    },
    DragVowelMorph(f32),
}

pub fn apply_analog_filter_canvas_action(
    state: &mut AnalogFilterCanvasViewState,
    action: AnalogFilterCanvasAction,
) {
    match action {
        AnalogFilterCanvasAction::SelectNode(idx) => {
            state.selected_node = idx.min((ANAFILT_CANVAS_NODE_COUNT - 1) as u8);
        }
        AnalogFilterCanvasAction::DragNodeCutoffResonance {
            node_index,
            cutoff_hz,
            resonance,
        } => {
            let idx = usize::from(node_index).min(ANAFILT_CANVAS_NODE_COUNT - 1);
            state.selected_node = idx as u8;
            let clamped_hz = if cutoff_hz.is_finite() {
                cutoff_hz.clamp(ANAFILT_MIN_FREQ_HZ, ANAFILT_MAX_FREQ_HZ)
            } else {
                state.nodes[idx].cutoff_hz
            };
            let clamped_res = if resonance.is_finite() {
                resonance.clamp(ANAFILT_MIN_RESONANCE, ANAFILT_MAX_RESONANCE)
            } else {
                state.nodes[idx].resonance
            };
            state.nodes[idx].cutoff_hz = clamped_hz;
            state.nodes[idx].effective_cutoff_hz = clamped_hz;
            state.nodes[idx].resonance = clamped_res;
        }
        AnalogFilterCanvasAction::SetStepValue { step_index, value } => {
            let idx = usize::from(step_index).min(ANAFILT_CANVAS_STEP_COUNT - 1);
            let clamped = if value.is_finite() {
                value.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            state.step_values[idx] = clamped;
        }
        AnalogFilterCanvasAction::DragVowelMorph(morph) => {
            let idx = state.clamped_selected_node();
            let clamped = if morph.is_finite() {
                morph.clamp(ANAFILT_MIN_VOWEL_MORPH, ANAFILT_MAX_VOWEL_MORPH)
            } else {
                0.0
            };
            state.nodes[idx].vowel_morph = clamped;
        }
    }
}

#[must_use]
pub fn freq_hz_to_norm(hz: f32) -> f32 {
    let clamped = if hz.is_finite() {
        hz.clamp(ANAFILT_MIN_FREQ_HZ, ANAFILT_MAX_FREQ_HZ)
    } else {
        ANAFILT_MIN_FREQ_HZ
    };
    let min_ln = ANAFILT_MIN_FREQ_HZ.ln();
    let max_ln = ANAFILT_MAX_FREQ_HZ.ln();
    ((clamped.ln() - min_ln) / (max_ln - min_ln)).clamp(0.0, 1.0)
}

#[must_use]
pub fn norm_to_freq_hz(norm: f32) -> f32 {
    let t = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let min_ln = ANAFILT_MIN_FREQ_HZ.ln();
    let max_ln = ANAFILT_MAX_FREQ_HZ.ln();
    (min_ln + t * (max_ln - min_ln)).exp()
}
