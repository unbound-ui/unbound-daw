pub mod copy;
pub mod geometry;
pub mod lane_strip;
pub mod theme_adapter;
pub mod wheel_canvas;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::{UI_COPY_CATALOG, UiCopyEntry};
pub use geometry::{
    HitTarget, LaneRingGeometry, WheelLayout, bjorklund_pattern, clamp_rotation, hit_test_wheel,
    polar_point, rotate_pattern, step_angle_rad,
};
pub use lane_strip::render_lane_strip;
pub use theme_adapter::{WheelThemeColors, blend_rgba8, wheel_contrast_pairs, wheel_lane_color};
pub use wheel_canvas::render_euclidean_wheel_canvas;

pub const EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES: usize = 1300;
pub const MAX_WHEEL_LANES: usize = 8;
pub const MAX_WHEEL_STEPS: usize = 64;
pub const MIN_WHEEL_STEPS: usize = 1;
pub const MAX_RATCHET_MULT: u8 = 4;
pub const MIN_RATCHET_MULT: u8 = 1;
pub const MAX_METER_TERM: u8 = 32;
pub const MIN_METER_TERM: u8 = 1;
pub const MAX_MICRO_TIMING_MS: f32 = 35.0;

pub const KEY_EUCLIDEAN_WHEEL_ROOT: u64 = ui_key("euclidean_polyrhythm_wheel.root");
pub const KEY_EUCLIDEAN_WHEEL_CANVAS: u64 = ui_key("euclidean_polyrhythm_wheel.canvas");

#[must_use]
pub const fn ui_key(name: &str) -> u64 {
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
pub struct PolymeterRatioDto {
    pub numerator: u8,
    pub denominator: u8,
}

impl PolymeterRatioDto {
    #[must_use]
    pub const fn new(numerator: u8, denominator: u8) -> Self {
        let num = if numerator == 0 {
            1
        } else if numerator > MAX_METER_TERM {
            MAX_METER_TERM
        } else {
            numerator
        };
        let den = if denominator == 0 {
            1
        } else if denominator > MAX_METER_TERM {
            MAX_METER_TERM
        } else {
            denominator
        };
        Self {
            numerator: num,
            denominator: den,
        }
    }

    #[must_use]
    pub fn label(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EuclideanLaneDto {
    pub lane_index: usize,
    pub name: String,
    pub steps: usize,
    pub pulses: usize,
    pub rotation: usize,
    pub ratio: PolymeterRatioDto,
    pub default_probability: f32,
    pub step_probabilities: Vec<f32>,
    pub step_micro_timing_ms: Vec<f32>,
    pub ratchet: u8,
    pub muted: bool,
    pub solo: bool,
    pub current_step: usize,
    pub normalized_phase: f32,
    pub pulse_hit_flash: f32,
    pub pitch_label: String,
}

impl EuclideanLaneDto {
    #[must_use]
    pub fn new_default(
        lane_index: usize,
        name: &str,
        steps: usize,
        pulses: usize,
        rotation: usize,
        ratio: PolymeterRatioDto,
        pitch_label: &str,
    ) -> Self {
        let clamped_steps = steps.clamp(MIN_WHEEL_STEPS, MAX_WHEEL_STEPS);
        let clamped_pulses = pulses.min(clamped_steps);
        let clamped_rot = clamp_rotation(rotation, clamped_steps);
        let mut probs = vec![0.92; clamped_steps];
        for (idx, prob) in probs.iter_mut().enumerate() {
            let mod_val = ((idx + lane_index * 3) % 5) as f32;
            *prob = (0.55 + mod_val * 0.11).clamp(0.25, 1.0);
        }
        Self {
            lane_index: lane_index.min(MAX_WHEEL_LANES.saturating_sub(1)),
            name: name.to_string(),
            steps: clamped_steps,
            pulses: clamped_pulses,
            rotation: clamped_rot,
            ratio,
            default_probability: 0.85,
            step_probabilities: probs,
            step_micro_timing_ms: vec![0.0; clamped_steps],
            ratchet: 1,
            muted: false,
            solo: false,
            current_step: 0,
            normalized_phase: 0.0,
            pulse_hit_flash: 0.0,
            pitch_label: pitch_label.to_string(),
        }
    }

    #[must_use]
    pub fn active_pattern(&self) -> Vec<bool> {
        let base = bjorklund_pattern(self.pulses, self.steps);
        rotate_pattern(&base, self.rotation)
    }

    #[must_use]
    pub fn step_probability(&self, step: usize) -> f32 {
        self.step_probabilities
            .get(step)
            .copied()
            .unwrap_or(self.default_probability)
            .clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn step_offset_ms(&self, step: usize) -> f32 {
        self.step_micro_timing_ms
            .get(step)
            .copied()
            .unwrap_or(0.0)
            .clamp(-MAX_MICRO_TIMING_MS, MAX_MICRO_TIMING_MS)
    }

    pub fn ensure_step_buffers(&mut self) {
        self.steps = self.steps.clamp(MIN_WHEEL_STEPS, MAX_WHEEL_STEPS);
        self.pulses = self.pulses.min(self.steps);
        self.rotation = clamp_rotation(self.rotation, self.steps);
        self.ratchet = self.ratchet.clamp(MIN_RATCHET_MULT, MAX_RATCHET_MULT);
        self.step_probabilities
            .resize(self.steps, self.default_probability.clamp(0.0, 1.0));
        self.step_micro_timing_ms.resize(self.steps, 0.0);
        if self.steps > 0 {
            self.current_step %= self.steps;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EuclideanWheelProps {
    pub theme_id: DawThemeId,
    pub bpm: f32,
    pub variation_slot: u8,
    pub playing: bool,
    pub selected_lane: usize,
    pub selected_step: usize,
    pub master_phase: f32,
    pub active_note_count: u16,
    pub lanes: Vec<EuclideanLaneDto>,
}

impl Default for EuclideanWheelProps {
    fn default() -> Self {
        Self::demo_studio(DawThemeId::Dark)
    }
}

impl EuclideanWheelProps {
    #[must_use]
    pub fn demo_studio(theme_id: DawThemeId) -> Self {
        let mut lanes = vec![
            EuclideanLaneDto::new_default(
                0,
                copy::COPY_LANE_0,
                16,
                5,
                0,
                PolymeterRatioDto::new(4, 4),
                "C1",
            ),
            EuclideanLaneDto::new_default(
                1,
                copy::COPY_LANE_1,
                16,
                7,
                2,
                PolymeterRatioDto::new(4, 4),
                "D1",
            ),
            EuclideanLaneDto::new_default(
                2,
                copy::COPY_LANE_2,
                12,
                5,
                1,
                PolymeterRatioDto::new(3, 4),
                "F#1",
            ),
            EuclideanLaneDto::new_default(
                3,
                copy::COPY_LANE_3,
                8,
                3,
                0,
                PolymeterRatioDto::new(5, 8),
                "C2",
            ),
            EuclideanLaneDto::new_default(
                4,
                copy::COPY_LANE_4,
                15,
                6,
                3,
                PolymeterRatioDto::new(7, 8),
                "G2",
            ),
            EuclideanLaneDto::new_default(
                5,
                copy::COPY_LANE_5,
                11,
                4,
                2,
                PolymeterRatioDto::new(11, 16),
                "C3",
            ),
            EuclideanLaneDto::new_default(
                6,
                copy::COPY_LANE_6,
                13,
                5,
                4,
                PolymeterRatioDto::new(5, 4),
                "E3",
            ),
            EuclideanLaneDto::new_default(
                7,
                copy::COPY_LANE_7,
                9,
                4,
                1,
                PolymeterRatioDto::new(9, 16),
                "A3",
            ),
        ];

        for (idx, lane) in lanes.iter_mut().enumerate() {
            lane.current_step = (idx * 2 + 1) % lane.steps.max(1);
            lane.normalized_phase = (lane.current_step as f32 + 0.35) / lane.steps.max(1) as f32;
            lane.pulse_hit_flash = if idx % 2 == 0 { 0.85 } else { 0.32 };
            if idx == 0 {
                lane.ratchet = 2;
            } else if idx == 4 {
                lane.ratchet = 3;
            }
            for step in 0..lane.steps {
                let wave = ((step as f32 * 0.7 + idx as f32 * 1.1).sin()) * 14.0;
                if let Some(slot) = lane.step_micro_timing_ms.get_mut(step) {
                    *slot = wave.clamp(-MAX_MICRO_TIMING_MS, MAX_MICRO_TIMING_MS);
                }
            }
        }
        if let Some(lane6) = lanes.get_mut(6) {
            lane6.muted = true;
        }

        Self {
            theme_id,
            bpm: 124.0,
            variation_slot: 0,
            playing: true,
            selected_lane: 1,
            selected_step: 2,
            master_phase: 0.28,
            active_note_count: 14,
            lanes,
        }
    }

    #[must_use]
    pub fn worst_case_8x64(theme_id: DawThemeId) -> Self {
        let mut lanes = Vec::with_capacity(MAX_WHEEL_LANES);
        for idx in 0..MAX_WHEEL_LANES {
            let mut lane = EuclideanLaneDto::new_default(
                idx,
                copy::lane_default_name(idx),
                MAX_WHEEL_STEPS,
                MAX_WHEEL_STEPS,
                idx,
                PolymeterRatioDto::new((idx as u8) + 3, 8),
                copy::lane_default_pitch(idx),
            );
            lane.current_step = (idx * 7) % MAX_WHEEL_STEPS;
            lane.normalized_phase = lane.current_step as f32 / MAX_WHEEL_STEPS as f32;
            lane.pulse_hit_flash = 0.9;
            lane.ratchet = ((idx % 4) as u8) + 1;
            for step in 0..MAX_WHEEL_STEPS {
                if let Some(slot) = lane.step_micro_timing_ms.get_mut(step) {
                    *slot = if step % 2 == 0 { 12.0 } else { -12.0 };
                }
            }
            lanes.push(lane);
        }

        Self {
            theme_id,
            bpm: 132.0,
            variation_slot: 2,
            playing: true,
            selected_lane: 0,
            selected_step: 0,
            master_phase: 0.62,
            active_note_count: 64,
            lanes,
        }
    }

    #[must_use]
    pub fn active_lane(&self) -> Option<&EuclideanLaneDto> {
        self.lanes
            .get(self.selected_lane)
            .or_else(|| self.lanes.first())
    }

    #[must_use]
    pub fn total_active_pulses(&self) -> usize {
        self.lanes.iter().map(|lane| lane.pulses).sum()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EuclideanWheelAction {
    SelectLane(usize),
    SelectStep {
        lane_index: usize,
        step_index: usize,
    },
    SetSteps {
        lane_index: usize,
        steps: usize,
    },
    SetPulses {
        lane_index: usize,
        pulses: usize,
    },
    SetRotation {
        lane_index: usize,
        rotation: usize,
    },
    CycleStepProbability {
        lane_index: usize,
        step_index: usize,
    },
    SetStepProbability {
        lane_index: usize,
        step_index: usize,
        probability: f32,
    },
    SetPolymeterRatio {
        lane_index: usize,
        numerator: u8,
        denominator: u8,
    },
    SetRatchet {
        lane_index: usize,
        ratchet: u8,
    },
    ToggleMute(usize),
    ToggleSolo(usize),
    SelectVariationSlot(u8),
}

pub fn apply_wheel_action(props: &mut EuclideanWheelProps, action: EuclideanWheelAction) {
    match action {
        EuclideanWheelAction::SelectLane(lane_index) => {
            if !props.lanes.is_empty() {
                let idx = lane_index.min(props.lanes.len().saturating_sub(1));
                props.selected_lane = idx;
                if let Some(lane) = props.lanes.get(idx) {
                    props.selected_step = props.selected_step.min(lane.steps.saturating_sub(1));
                }
            }
        }
        EuclideanWheelAction::SelectStep {
            lane_index,
            step_index,
        } => {
            if let Some(lane) = props.lanes.get(lane_index) {
                props.selected_lane = lane_index;
                props.selected_step = step_index.min(lane.steps.saturating_sub(1));
            }
        }
        EuclideanWheelAction::SetSteps { lane_index, steps } => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.steps = steps.clamp(MIN_WHEEL_STEPS, MAX_WHEEL_STEPS);
                lane.ensure_step_buffers();
                if props.selected_lane == lane_index {
                    props.selected_step = props.selected_step.min(lane.steps.saturating_sub(1));
                }
            }
        }
        EuclideanWheelAction::SetPulses { lane_index, pulses } => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.pulses = pulses.min(lane.steps);
            }
        }
        EuclideanWheelAction::SetRotation {
            lane_index,
            rotation,
        } => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.rotation = clamp_rotation(rotation, lane.steps);
            }
        }
        EuclideanWheelAction::CycleStepProbability {
            lane_index,
            step_index,
        } => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.ensure_step_buffers();
                let idx = step_index.min(lane.steps.saturating_sub(1));
                if let Some(prob) = lane.step_probabilities.get_mut(idx) {
                    *prob = next_probability_tier(*prob);
                }
                props.selected_lane = lane_index;
                props.selected_step = idx;
            }
        }
        EuclideanWheelAction::SetStepProbability {
            lane_index,
            step_index,
            probability,
        } => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.ensure_step_buffers();
                let idx = step_index.min(lane.steps.saturating_sub(1));
                if let Some(prob) = lane.step_probabilities.get_mut(idx) {
                    *prob = if probability.is_finite() {
                        probability.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                }
            }
        }
        EuclideanWheelAction::SetPolymeterRatio {
            lane_index,
            numerator,
            denominator,
        } => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.ratio = PolymeterRatioDto::new(numerator, denominator);
            }
        }
        EuclideanWheelAction::SetRatchet {
            lane_index,
            ratchet,
        } => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.ratchet = ratchet.clamp(MIN_RATCHET_MULT, MAX_RATCHET_MULT);
            }
        }
        EuclideanWheelAction::ToggleMute(lane_index) => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.muted = !lane.muted;
            }
        }
        EuclideanWheelAction::ToggleSolo(lane_index) => {
            if let Some(lane) = props.lanes.get_mut(lane_index) {
                lane.solo = !lane.solo;
            }
        }
        EuclideanWheelAction::SelectVariationSlot(slot) => {
            props.variation_slot = slot % 4;
        }
    }
}

#[must_use]
fn next_probability_tier(current: f32) -> f32 {
    if current < 0.20 {
        0.50
    } else if current < 0.65 {
        0.75
    } else if current < 0.90 {
        1.00
    } else {
        0.00
    }
}

#[derive(Debug, Clone, Default)]
pub struct EuclideanPolyrhythmWheelView;

impl EuclideanPolyrhythmWheelView {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    #[must_use]
    pub fn render_commands(
        &self,
        props: &EuclideanWheelProps,
        tokens: &StudioThemeTokens,
        width: f32,
        height: f32,
    ) -> Vec<Draw2dCommand> {
        render_euclidean_wheel_canvas(props, tokens, width, height)
    }

    pub fn build(
        &self,
        props: &EuclideanWheelProps,
        tokens: &StudioThemeTokens,
        width: f32,
        height: f32,
        view: &mut ViewBuilder<'_>,
    ) {
        build_euclidean_wheel_view(props, tokens, width, height, view);
    }
}

pub fn build_euclidean_wheel_view(
    props: &EuclideanWheelProps,
    tokens: &StudioThemeTokens,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let layout = WheelLayout::compute(width, height);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.width))
        .height(Dim::px(layout.height))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    view.container(KEY_EUCLIDEAN_WHEEL_ROOT, root_desc, |root| {
        let cmds = render_euclidean_wheel_canvas(props, tokens, layout.width, layout.height);
        root.canvas_draw_list(
            KEY_EUCLIDEAN_WHEEL_CANVAS,
            Some(Vec2::new(layout.width, layout.height)),
            cmds,
        );
        root.declare_semantic(
            KEY_EUCLIDEAN_WHEEL_CANVAS,
            Role::Group,
            copy::COPY_ACC_CANVAS,
        );
    });
    view.declare_semantic(KEY_EUCLIDEAN_WHEEL_ROOT, Role::Group, copy::COPY_ACC_ROOT);
}
