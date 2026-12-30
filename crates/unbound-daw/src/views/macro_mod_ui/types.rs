use std::f64::consts::TAU;

use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::audio_widgets::knob::{KnobError, KnobState};
use crate::views::macro_mod_ui::copy::{
    COPY_CURVE_EXPONENTIAL, COPY_CURVE_LINEAR, COPY_CURVE_LOGARITHMIC, COPY_CURVE_S_CURVE,
    COPY_ERR_BINDING_NOT_FOUND, COPY_ERR_EMPTY_MACRO_NAME, COPY_ERR_MACRO_NAME_TOO_LONG,
    COPY_ERR_MACRO_SLOT_OUT_OF_RANGE, COPY_ERR_MAX_BINDINGS_REACHED, COPY_ERR_NON_FINITE_VALUE,
    COPY_ERR_ROUTE_NOT_FOUND, COPY_ERR_SELF_VIA_SOURCE, COPY_ERR_SOURCE_NOT_FOUND,
    COPY_ERR_TARGET_NOT_FOUND, COPY_POLARITY_BIPOLAR, COPY_POLARITY_UNIPOLAR,
    COPY_SOURCE_KIND_ENV_FOLLOWER, COPY_SOURCE_KIND_EXPRESSION, COPY_SOURCE_KIND_LFO,
    COPY_SOURCE_KIND_MACRO, COPY_SOURCE_KIND_RANDOM_WALK, COPY_SOURCE_KIND_STEP,
    COPY_WAVE_SAMPLE_HOLD, COPY_WAVE_SAW_DOWN, COPY_WAVE_SAW_UP, COPY_WAVE_SINE, COPY_WAVE_SQUARE,
    COPY_WAVE_TRIANGLE,
};
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;

pub const TRACK_MACRO_SLOT_COUNT: usize = 8;
pub const MAX_BINDINGS_PER_MACRO: usize = 16;
pub const MAX_MACRO_NAME_CHARS: usize = 16;

pub const fn macro_mod_key(name: &str) -> u64 {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroModPalette {
    pub theme_id: StudioThemeId,
    pub mod_arc_positive: Rgba8,
    pub mod_arc_inverted: Rgba8,
    pub mod_live_dot: Rgba8,
    pub mod_live_glow: Rgba8,
    pub macro_bound_badge: Rgba8,
    pub mapping_pulse_ring: Rgba8,
    pub waveform_bg: Rgba8,
    pub waveform_grid: Rgba8,
    pub waveform_line: Rgba8,
    pub waveform_playhead: Rgba8,
    pub depth_track: Rgba8,
    pub depth_positive: Rgba8,
    pub depth_negative: Rgba8,
}

impl MacroModPalette {
    pub const fn for_theme(theme_id: StudioThemeId) -> Self {
        let base = StudioThemePalette::for_theme(theme_id);
        match theme_id {
            StudioThemeId::MidnightStudio => Self {
                theme_id,
                mod_arc_positive: base.accent.primary,
                mod_arc_inverted: base.status.warning,
                mod_live_dot: Rgba8::rgb(248, 252, 255),
                mod_live_glow: base.accent.hover,
                macro_bound_badge: base.status.success,
                mapping_pulse_ring: base.status.warning,
                waveform_bg: base.surface.sunken,
                waveform_grid: base.border.subtle,
                waveform_line: base.waveform.envelope_line,
                waveform_playhead: base.timeline.playhead,
                depth_track: base.surface.sunken,
                depth_positive: base.accent.primary,
                depth_negative: base.status.warning,
            },
            StudioThemeId::WarmAnalog => Self {
                theme_id,
                mod_arc_positive: base.accent.primary,
                mod_arc_inverted: base.status.collab_diff,
                mod_live_dot: Rgba8::rgb(255, 246, 232),
                mod_live_glow: base.accent.hover,
                macro_bound_badge: base.status.success,
                mapping_pulse_ring: base.status.warning,
                waveform_bg: base.surface.sunken,
                waveform_grid: base.border.subtle,
                waveform_line: base.waveform.envelope_line,
                waveform_playhead: base.timeline.playhead,
                depth_track: base.surface.sunken,
                depth_positive: base.accent.primary,
                depth_negative: base.status.collab_diff,
            },
            StudioThemeId::DaylightHighContrast => Self {
                theme_id,
                mod_arc_positive: base.accent.primary,
                mod_arc_inverted: base.status.error,
                mod_live_dot: base.text.primary,
                mod_live_glow: base.accent.hover,
                macro_bound_badge: base.status.success,
                mapping_pulse_ring: base.status.warning,
                waveform_bg: base.surface.sunken,
                waveform_grid: base.border.strong,
                waveform_line: base.accent.primary,
                waveform_playhead: base.status.error,
                depth_track: base.surface.sunken,
                depth_positive: base.accent.primary,
                depth_negative: base.status.error,
            },
        }
    }

    pub const fn to_draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

pub const fn studio_theme_from_theme_kind(theme: ThemeKind) -> StudioThemeId {
    match theme {
        ThemeKind::Dark => StudioThemeId::MidnightStudio,
        ThemeKind::Light => StudioThemeId::DaylightHighContrast,
        _ => StudioThemeId::MidnightStudio,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct KnobModulationOverlay {
    pub active: bool,
    pub live_norm: f64,
    pub range_min_norm: f64,
    pub range_max_norm: f64,
    pub macro_bound: bool,
    pub mapping_target_highlight: bool,
    pub inverted_range: bool,
    pub pulse_phase: f32,
}

impl KnobModulationOverlay {
    pub const fn inactive() -> Self {
        Self {
            active: false,
            live_norm: 0.0,
            range_min_norm: 0.0,
            range_max_norm: 0.0,
            macro_bound: false,
            mapping_target_highlight: false,
            inverted_range: false,
            pulse_phase: 0.0,
        }
    }

    pub fn sanitized(self) -> Self {
        let live = if self.live_norm.is_finite() {
            self.live_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let rmin = if self.range_min_norm.is_finite() {
            self.range_min_norm.clamp(0.0, 1.0)
        } else {
            live
        };
        let rmax = if self.range_max_norm.is_finite() {
            self.range_max_norm.clamp(0.0, 1.0)
        } else {
            live
        };
        let (lo, hi) = if rmin <= rmax {
            (rmin, rmax)
        } else {
            (rmax, rmin)
        };
        let phase = if self.pulse_phase.is_finite() {
            self.pulse_phase.rem_euclid(1.0)
        } else {
            0.0
        };
        Self {
            active: self.active,
            live_norm: live,
            range_min_norm: lo,
            range_max_norm: hi,
            macro_bound: self.macro_bound,
            mapping_target_highlight: self.mapping_target_highlight,
            inverted_range: self.inverted_range,
            pulse_phase: phase,
        }
    }

    pub fn effective_span(&self) -> f64 {
        let s = self.sanitized();
        (s.range_max_norm - s.range_min_norm).abs()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ModPolarity {
    #[default]
    Unipolar,
    Bipolar,
}

impl ModPolarity {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unipolar => COPY_POLARITY_UNIPOLAR,
            Self::Bipolar => COPY_POLARITY_BIPOLAR,
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Unipolar => Self::Bipolar,
            Self::Bipolar => Self::Unipolar,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ModCurveKind {
    #[default]
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
}

impl ModCurveKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Linear => COPY_CURVE_LINEAR,
            Self::Exponential => COPY_CURVE_EXPONENTIAL,
            Self::Logarithmic => COPY_CURVE_LOGARITHMIC,
            Self::SCurve => COPY_CURVE_S_CURVE,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Linear => Self::Exponential,
            Self::Exponential => Self::Logarithmic,
            Self::Logarithmic => Self::SCurve,
            Self::SCurve => Self::Linear,
        }
    }

    pub fn apply(self, x: f64) -> f64 {
        if !x.is_finite() {
            return 0.0;
        }
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        let mag = x.abs().clamp(0.0, 1.0);
        let shaped = match self {
            Self::Linear => mag,
            Self::Exponential => mag * mag,
            Self::Logarithmic => mag.sqrt(),
            Self::SCurve => mag * mag * (3.0 - 2.0 * mag),
        };
        (sign * shaped).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LfoWaveShape {
    #[default]
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

impl LfoWaveShape {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sine => COPY_WAVE_SINE,
            Self::Triangle => COPY_WAVE_TRIANGLE,
            Self::SawUp => COPY_WAVE_SAW_UP,
            Self::SawDown => COPY_WAVE_SAW_DOWN,
            Self::Square => COPY_WAVE_SQUARE,
            Self::SampleAndHold => COPY_WAVE_SAMPLE_HOLD,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Sine => Self::Triangle,
            Self::Triangle => Self::SawUp,
            Self::SawUp => Self::SawDown,
            Self::SawDown => Self::Square,
            Self::Square => Self::SampleAndHold,
            Self::SampleAndHold => Self::Sine,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModSourceKind {
    Lfo,
    EnvelopeFollower,
    StepModulator,
    Expression,
    Macro,
    RandomWalk,
}

impl ModSourceKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Lfo => COPY_SOURCE_KIND_LFO,
            Self::EnvelopeFollower => COPY_SOURCE_KIND_ENV_FOLLOWER,
            Self::StepModulator => COPY_SOURCE_KIND_STEP,
            Self::Expression => COPY_SOURCE_KIND_EXPRESSION,
            Self::Macro => COPY_SOURCE_KIND_MACRO,
            Self::RandomWalk => COPY_SOURCE_KIND_RANDOM_WALK,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBindingItem {
    pub binding_id: u64,
    pub target_widget_id: u64,
    pub node_label: String,
    pub param_label: String,
    pub range_start_norm: f64,
    pub range_end_norm: f64,
    pub curve: ModCurveKind,
    pub enabled: bool,
}

impl MacroBindingItem {
    pub fn is_inverted(&self) -> bool {
        self.range_start_norm > self.range_end_norm
    }

    pub fn evaluate_norm(&self, macro_norm: f64) -> f64 {
        let m = if macro_norm.is_finite() {
            macro_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let shaped = self.curve.apply(m).clamp(0.0, 1.0);
        let start = self.range_start_norm.clamp(0.0, 1.0);
        let end = self.range_end_norm.clamp(0.0, 1.0);
        (start + (end - start) * shaped).clamp(0.0, 1.0)
    }

    pub fn full_target_label(&self) -> String {
        format!("{} · {}", self.node_label, self.param_label)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroSlotState {
    pub slot_index: usize,
    pub label: String,
    pub knob: KnobState,
    pub bipolar_display: bool,
    pub bindings: Vec<MacroBindingItem>,
    pub rename_active: bool,
    pub rename_draft: String,
    pub rename_error: Option<String>,
}

impl MacroSlotState {
    pub fn norm(&self) -> f64 {
        self.knob.norm()
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetParamSlot {
    pub widget_id: u64,
    pub node_label: String,
    pub param_label: String,
    pub knob: KnobState,
    pub overlay: KnobModulationOverlay,
}

impl TargetParamSlot {
    pub fn full_label(&self) -> String {
        format!("{} · {}", self.node_label, self.param_label)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModSourcePreviewItem {
    pub source_id: u64,
    pub name: String,
    pub kind: ModSourceKind,
    pub wave_shape: LfoWaveShape,
    pub rate_hz: f64,
    pub phase_norm: f64,
    pub live_value: f64,
    pub steps: Vec<f64>,
    pub macro_slot_index: Option<usize>,
}

impl ModSourcePreviewItem {
    pub fn sample_waveform(&self, sample_count: usize) -> Vec<f32> {
        let count = sample_count.max(8);
        let mut out = Vec::with_capacity(count);
        for idx in 0..count {
            let t = idx as f64 / (count - 1) as f64;
            let sample = match self.kind {
                ModSourceKind::Lfo => match self.wave_shape {
                    LfoWaveShape::Sine => (t * TAU).sin(),
                    LfoWaveShape::Triangle => {
                        let p = (t + 0.25).rem_euclid(1.0);
                        if p < 0.5 {
                            4.0 * p - 1.0
                        } else {
                            3.0 - 4.0 * p
                        }
                    }
                    LfoWaveShape::SawUp => 2.0 * t - 1.0,
                    LfoWaveShape::SawDown => 1.0 - 2.0 * t,
                    LfoWaveShape::Square => {
                        if t < 0.5 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    LfoWaveShape::SampleAndHold => {
                        let bucket = ((t * 8.0).floor() as usize).min(7);
                        let pattern = [-0.7, 0.45, -0.2, 0.85, -0.55, 0.25, 0.9, -0.35];
                        pattern[bucket]
                    }
                },
                ModSourceKind::EnvelopeFollower => {
                    let attack = (t / 0.18).min(1.0);
                    let decay = (-3.2 * (t - 0.18).max(0.0)).exp();
                    (attack * decay * 2.0 - 1.0).clamp(-1.0, 1.0)
                }
                ModSourceKind::StepModulator => {
                    if self.steps.is_empty() {
                        0.0
                    } else {
                        let idx_step = ((t * self.steps.len() as f64).floor() as usize)
                            .min(self.steps.len() - 1);
                        (self.steps[idx_step].clamp(0.0, 1.0) * 2.0 - 1.0).clamp(-1.0, 1.0)
                    }
                }
                ModSourceKind::Expression => {
                    let shaped = ModCurveKind::SCurve.apply(t);
                    (shaped * 2.0 - 1.0).clamp(-1.0, 1.0)
                }
                ModSourceKind::Macro => {
                    (self.live_value.clamp(0.0, 1.0) * 2.0 - 1.0).clamp(-1.0, 1.0)
                }
                ModSourceKind::RandomWalk => {
                    let w1 = (t * TAU * 1.5 + 0.4).sin() * 0.48;
                    let w2 = (t * TAU * 3.7 + 1.1).cos() * 0.32;
                    let w3 = (t * TAU * 6.3 + 2.2).sin() * 0.16;
                    (w1 + w2 + w3).clamp(-1.0, 1.0)
                }
            };
            out.push(sample as f32);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModRouteItem {
    pub route_id: u64,
    pub source_id: u64,
    pub via_source_id: Option<u64>,
    pub target_widget_id: u64,
    pub target_label: String,
    pub depth: f64,
    pub polarity: ModPolarity,
    pub curve: ModCurveKind,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacroModViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub macro_columns: usize,
    pub macro_knob_diameter_px: f32,
    pub target_knob_diameter_px: f32,
    pub waveform_canvas_size: Vec2,
    pub depth_bar_width_px: f32,
}

impl MacroModViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = width_logical.max(640.0);
        let h = height_logical.max(480.0);
        let compact = w < 1160.0 || h < 740.0;
        let macro_columns = if compact { 4 } else { 8 };
        let macro_knob_diameter_px = if compact { 44.0 } else { 52.0 };
        let target_knob_diameter_px = if compact { 48.0 } else { 56.0 };
        let waveform_canvas_size = if compact {
            Vec2::new(220.0, 84.0)
        } else {
            Vec2::new(280.0, 96.0)
        };
        let depth_bar_width_px = if compact { 96.0 } else { 132.0 };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            macro_columns,
            macro_knob_diameter_px,
            target_knob_diameter_px,
            waveform_canvas_size,
            depth_bar_width_px,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroModError {
    Knob(KnobError),
    MacroSlotOutOfRange(usize),
    EmptyMacroName,
    MacroNameTooLong { len: usize, max: usize },
    MaxBindingsReached { slot_index: usize, max: usize },
    TargetNotFound(u64),
    BindingNotFound(u64),
    SourceNotFound(u64),
    RouteNotFound(u64),
    SelfViaSource(u64),
    NonFiniteValue(f64),
}

impl From<KnobError> for MacroModError {
    fn from(err: KnobError) -> Self {
        Self::Knob(err)
    }
}

impl MacroModError {
    pub fn chinese_message(&self) -> &'static str {
        match self {
            Self::Knob(_) | Self::NonFiniteValue(_) => COPY_ERR_NON_FINITE_VALUE,
            Self::MacroSlotOutOfRange(_) => COPY_ERR_MACRO_SLOT_OUT_OF_RANGE,
            Self::EmptyMacroName => COPY_ERR_EMPTY_MACRO_NAME,
            Self::MacroNameTooLong { .. } => COPY_ERR_MACRO_NAME_TOO_LONG,
            Self::MaxBindingsReached { .. } => COPY_ERR_MAX_BINDINGS_REACHED,
            Self::TargetNotFound(_) => COPY_ERR_TARGET_NOT_FOUND,
            Self::BindingNotFound(_) => COPY_ERR_BINDING_NOT_FOUND,
            Self::SourceNotFound(_) => COPY_ERR_SOURCE_NOT_FOUND,
            Self::RouteNotFound(_) => COPY_ERR_ROUTE_NOT_FOUND,
            Self::SelfViaSource(_) => COPY_ERR_SELF_VIA_SOURCE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroModAction {
    SetTheme(StudioThemeId),
    SelectMacroSlot(usize),
    SetMacroValueNorm {
        slot_index: usize,
        value_norm: f64,
    },
    MacroWheel {
        slot_index: usize,
        steps: f32,
        shift_held: bool,
    },
    ResetMacroSlot(usize),
    ResetAllMacros,
    ToggleMappingMode(usize),
    ExitMappingMode,
    ClickTargetKnob(u64),
    SetTargetBaseNorm {
        widget_id: u64,
        base_norm: f64,
    },
    OpenMacroRename(usize),
    UpdateMacroRenameDraft {
        slot_index: usize,
        draft: String,
    },
    CommitMacroRename {
        slot_index: usize,
        name: String,
    },
    CancelMacroRename(usize),
    AdjustBindingRange {
        slot_index: usize,
        binding_id: u64,
        range_start_norm: f64,
        range_end_norm: f64,
    },
    NudgeBindingRangeStart {
        slot_index: usize,
        binding_id: u64,
        delta: f64,
    },
    NudgeBindingRangeEnd {
        slot_index: usize,
        binding_id: u64,
        delta: f64,
    },
    InvertBindingRange {
        slot_index: usize,
        binding_id: u64,
    },
    CycleBindingCurve {
        slot_index: usize,
        binding_id: u64,
    },
    ToggleBindingEnabled {
        slot_index: usize,
        binding_id: u64,
    },
    RemoveBinding {
        slot_index: usize,
        binding_id: u64,
    },
    ToggleModDrawer,
    SelectModSource(u64),
    CycleModSourceWave(u64),
    UpdateSourceLiveValue {
        source_id: u64,
        live_value: f64,
        phase_norm: f64,
    },
    AddModRoute {
        source_id: u64,
        target_widget_id: u64,
    },
    RemoveModRoute(u64),
    SetRouteDepth {
        route_id: u64,
        depth: f64,
    },
    NudgeRouteDepth {
        route_id: u64,
        delta: f64,
    },
    ToggleRoutePolarity(u64),
    CycleRouteCurve(u64),
    ToggleRouteEnabled(u64),
    SetRouteViaSource {
        route_id: u64,
        via_source_id: Option<u64>,
    },
    CycleRouteViaSource(u64),
    AdvancePulsePhase(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroModEvent {
    MacroValueChanged {
        slot_index: usize,
        value_norm: f64,
    },
    MacroRenamed {
        slot_index: usize,
        label: String,
    },
    BindingAdded {
        slot_index: usize,
        binding_id: u64,
        target_widget_id: u64,
    },
    BindingRemoved {
        slot_index: usize,
        binding_id: u64,
    },
    RouteAdded {
        route_id: u64,
        source_id: u64,
        target_widget_id: u64,
    },
    RouteRemoved {
        route_id: u64,
    },
}
