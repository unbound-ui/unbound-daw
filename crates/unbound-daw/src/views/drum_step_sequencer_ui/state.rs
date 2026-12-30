use serde::{Deserialize, Serialize};
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_step_sequencer_ui::copy::{
    COPY_DEFAULT_PAD_NAMES, COPY_EUCLIDEAN_CIRCULAR, COPY_EUCLIDEAN_LINEAR,
    COPY_SUBLANE_MICRO_TIMING, COPY_SUBLANE_PROBABILITY, COPY_SUBLANE_RATCHET,
    COPY_SUBLANE_VELOCITY,
};

pub type Draw2dRect = Rect;
pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const MAX_STEP_COUNT: u8 = 64;
pub const STEPS_PER_PAGE: u8 = 16;
pub const MAX_VISIBLE_ROWS: usize = 16;
pub const MAX_PRIMITIVES_PER_FRAME: usize = 1100;
pub const MIN_SWING_BP: i16 = -5000;
pub const MAX_SWING_BP: i16 = 5000;
pub const MIN_MICRO_TIMING_MS: i16 = -50;
pub const MAX_MICRO_TIMING_MS: i16 = 50;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum StepSubLaneMode {
    #[default]
    Velocity,
    Probability,
    Ratchet,
    MicroTiming,
}

impl StepSubLaneMode {
    pub const ALL: [Self; 4] = [
        Self::Velocity,
        Self::Probability,
        Self::Ratchet,
        Self::MicroTiming,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Velocity => COPY_SUBLANE_VELOCITY,
            Self::Probability => COPY_SUBLANE_PROBABILITY,
            Self::Ratchet => COPY_SUBLANE_RATCHET,
            Self::MicroTiming => COPY_SUBLANE_MICRO_TIMING,
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Velocity => 0,
            Self::Probability => 1,
            Self::Ratchet => 2,
            Self::MicroTiming => 3,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum EuclideanVisualMode {
    #[default]
    Circular,
    Linear,
}

impl EuclideanVisualMode {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Circular => COPY_EUCLIDEAN_CIRCULAR,
            Self::Linear => COPY_EUCLIDEAN_LINEAR,
        }
    }

    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Circular => Self::Linear,
            Self::Linear => Self::Circular,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepCellViewModel {
    pub active: bool,
    pub velocity: u8,
    pub probability: u8,
    pub ratchet: u8,
    pub micro_timing_ms: i16,
}

impl Default for StepCellViewModel {
    fn default() -> Self {
        Self {
            active: false,
            velocity: 100,
            probability: 100,
            ratchet: 1,
            micro_timing_ms: 0,
        }
    }
}

impl StepCellViewModel {
    #[must_use]
    pub const fn active_default() -> Self {
        Self {
            active: true,
            velocity: 112,
            probability: 100,
            ratchet: 1,
            micro_timing_ms: 0,
        }
    }

    #[must_use]
    pub fn normalized_sub_lane_value(&self, mode: StepSubLaneMode) -> f32 {
        match mode {
            StepSubLaneMode::Velocity => f32::from(self.velocity.min(127)) / 127.0,
            StepSubLaneMode::Probability => f32::from(self.probability.min(100)) / 100.0,
            StepSubLaneMode::Ratchet => f32::from(self.ratchet.clamp(1, 8)) / 8.0,
            StepSubLaneMode::MicroTiming => {
                let clamped = self
                    .micro_timing_ms
                    .clamp(MIN_MICRO_TIMING_MS, MAX_MICRO_TIMING_MS);
                f32::from(clamped) / f32::from(MAX_MICRO_TIMING_MS)
            }
        }
    }

    #[must_use]
    pub fn sub_lane_raw_value(&self, mode: StepSubLaneMode) -> i16 {
        match mode {
            StepSubLaneMode::Velocity => i16::from(self.velocity.min(127)),
            StepSubLaneMode::Probability => i16::from(self.probability.min(100)),
            StepSubLaneMode::Ratchet => i16::from(self.ratchet.clamp(1, 8)),
            StepSubLaneMode::MicroTiming => self
                .micro_timing_ms
                .clamp(MIN_MICRO_TIMING_MS, MAX_MICRO_TIMING_MS),
        }
    }

    pub fn set_sub_lane_value(&mut self, mode: StepSubLaneMode, value: i16) {
        match mode {
            StepSubLaneMode::Velocity => {
                self.velocity = value.clamp(1, 127) as u8;
            }
            StepSubLaneMode::Probability => {
                self.probability = value.clamp(0, 100) as u8;
            }
            StepSubLaneMode::Ratchet => {
                self.ratchet = value.clamp(1, 8) as u8;
            }
            StepSubLaneMode::MicroTiming => {
                self.micro_timing_ms = value.clamp(MIN_MICRO_TIMING_MS, MAX_MICRO_TIMING_MS);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepLaneRowViewModel {
    pub pad_index: u8,
    pub pad_name: String,
    pub steps: Vec<StepCellViewModel>,
    pub euclidean_pulses: Option<(u8, u8, u8)>,
    pub muted: bool,
    pub soloed: bool,
}

impl StepLaneRowViewModel {
    #[must_use]
    pub fn empty(pad_index: u8, pad_name: impl Into<String>, step_count: u8) -> Self {
        let count = normalize_step_count(step_count) as usize;
        Self {
            pad_index,
            pad_name: pad_name.into(),
            steps: vec![StepCellViewModel::default(); count],
            euclidean_pulses: None,
            muted: false,
            soloed: false,
        }
    }

    #[must_use]
    pub fn demo_kit(step_count: u8) -> Vec<Self> {
        let count = normalize_step_count(step_count) as usize;
        let mut rows = Vec::with_capacity(16);
        for (idx, name) in COPY_DEFAULT_PAD_NAMES.iter().enumerate() {
            let mut steps = vec![StepCellViewModel::default(); count];
            let euclidean = match idx {
                0 => Some((16, 4, 0)),
                1 => Some((16, 2, 4)),
                2 => Some((16, 8, 0)),
                3 => Some((16, 3, 2)),
                4 => Some((16, 5, 1)),
                _ => None,
            };
            if let Some((e_steps, e_pulses, e_rot)) = euclidean {
                let pattern = compute_euclidean_pattern(e_steps, e_pulses, e_rot);
                for (step_idx, cell) in steps.iter_mut().enumerate() {
                    let hit = pattern
                        .get(step_idx % pattern.len().max(1))
                        .copied()
                        .unwrap_or(false);
                    if hit {
                        cell.active = true;
                        cell.velocity = if step_idx % 4 == 0 { 118 } else { 96 };
                        cell.probability = if step_idx % 8 == 6 { 75 } else { 100 };
                        cell.ratchet = if idx == 2 && step_idx % 8 == 7 { 2 } else { 1 };
                        cell.micro_timing_ms = if step_idx % 2 == 1 { 6 } else { 0 };
                    }
                }
            }
            rows.push(Self {
                pad_index: idx as u8,
                pad_name: (*name).to_string(),
                steps,
                euclidean_pulses: euclidean,
                muted: false,
                soloed: false,
            });
        }
        rows
    }

    #[must_use]
    pub fn step_at(&self, step_index: usize) -> Option<&StepCellViewModel> {
        self.steps.get(step_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumStepSequencerViewState {
    pub visible_step_count: u8,
    pub page_index: u8,
    pub active_sub_lane: StepSubLaneMode,
    pub euclidean_mode: EuclideanVisualMode,
    pub selected_pad_row: u8,
    pub playhead_step: Option<u8>,
}

impl Default for DrumStepSequencerViewState {
    fn default() -> Self {
        Self {
            visible_step_count: 16,
            page_index: 0,
            active_sub_lane: StepSubLaneMode::Velocity,
            euclidean_mode: EuclideanVisualMode::Circular,
            selected_pad_row: 0,
            playhead_step: Some(0),
        }
    }
}

impl DrumStepSequencerViewState {
    #[must_use]
    pub const fn page_count(&self) -> u8 {
        let count = normalize_step_count(self.visible_step_count);
        count / STEPS_PER_PAGE
    }

    #[must_use]
    pub const fn clamped_page_index(&self) -> u8 {
        let pages = self.page_count();
        if pages == 0 {
            0
        } else if self.page_index >= pages {
            pages - 1
        } else {
            self.page_index
        }
    }

    #[must_use]
    pub const fn page_step_offset(&self) -> u8 {
        self.clamped_page_index() * STEPS_PER_PAGE
    }

    pub fn set_step_count(&mut self, step_count: u8) {
        self.visible_step_count = normalize_step_count(step_count);
        let max_page = self.page_count().saturating_sub(1);
        if self.page_index > max_page {
            self.page_index = max_page;
        }
        if let Some(playhead) = self.playhead_step
            && playhead >= self.visible_step_count
        {
            self.playhead_step = Some(playhead % self.visible_step_count);
        }
    }

    pub fn set_page_index(&mut self, page_index: u8) {
        let max_page = self.page_count().saturating_sub(1);
        self.page_index = page_index.min(max_page);
    }

    pub fn apply_action(&mut self, action: &DrumStepSequencerAction) {
        match *action {
            DrumStepSequencerAction::SetStepCount(count) => self.set_step_count(count),
            DrumStepSequencerAction::SetPageIndex(page) => self.set_page_index(page),
            DrumStepSequencerAction::SetSubLaneMode(mode) => self.active_sub_lane = mode,
            DrumStepSequencerAction::ToggleEuclideanMode => {
                self.euclidean_mode = self.euclidean_mode.toggled();
            }
            DrumStepSequencerAction::SelectPadRow(pad_index) => {
                self.selected_pad_row = pad_index;
            }
            DrumStepSequencerAction::ToggleStep { pad_index, .. }
            | DrumStepSequencerAction::EditSubLaneValue { pad_index, .. }
            | DrumStepSequencerAction::SetEuclideanParams { pad_index, .. } => {
                self.selected_pad_row = pad_index;
            }
            DrumStepSequencerAction::SetSwingBp(_)
            | DrumStepSequencerAction::SelectGrooveTemplate(_)
            | DrumStepSequencerAction::BakePatternToMidi
            | DrumStepSequencerAction::TogglePadMute(_)
            | DrumStepSequencerAction::TogglePadSolo(_) => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrumStepSequencerAction {
    SetStepCount(u8),
    SetPageIndex(u8),
    ToggleStep {
        pad_index: u8,
        step_index: u8,
    },
    SetSubLaneMode(StepSubLaneMode),
    EditSubLaneValue {
        pad_index: u8,
        step_index: u8,
        value: i16,
    },
    ToggleEuclideanMode,
    SetEuclideanParams {
        pad_index: u8,
        steps: u8,
        pulses: u8,
        rotation: u8,
    },
    SetSwingBp(i16),
    SelectGrooveTemplate(Option<u32>),
    BakePatternToMidi,
    SelectPadRow(u8),
    TogglePadMute(u8),
    TogglePadSolo(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EuclideanParamKind {
    Steps,
    Pulses,
    Rotation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumStepSequencerHitTarget {
    StepCountButton(u8),
    PageTab(u8),
    GrooveSelector,
    SwingSlider,
    BakeMidiButton,
    PadRowHeader(u8),
    PadMuteButton(u8),
    PadSoloButton(u8),
    StepCell {
        pad_index: u8,
        step_index: u8,
    },
    EuclideanModeToggle,
    EuclideanStepper {
        param: EuclideanParamKind,
        delta: i8,
    },
    EuclideanNode(u8),
    SubLaneModeTab(StepSubLaneMode),
    SubLaneBar {
        pad_index: u8,
        step_index: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitRegion {
    pub rect: Draw2dRect,
    pub target: DrumStepSequencerHitTarget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumStepSequencerLayoutMetrics {
    pub viewport: Draw2dRect,
    pub toolbar_rect: Draw2dRect,
    pub matrix_rect: Draw2dRect,
    pub euclidean_rect: Draw2dRect,
    pub sub_lane_rect: Draw2dRect,
    pub swing_slider_rect: Draw2dRect,
    pub sub_lane_plot_rect: Draw2dRect,
    pub visible_step_count: u8,
    pub page_index: u8,
    pub rendered_row_count: usize,
    pub primitive_count: usize,
    pub hit_regions: Vec<HitRegion>,
}

impl DrumStepSequencerLayoutMetrics {
    #[must_use]
    pub fn empty(viewport: Draw2dRect) -> Self {
        Self {
            viewport,
            toolbar_rect: Rect::ZERO,
            matrix_rect: Rect::ZERO,
            euclidean_rect: Rect::ZERO,
            sub_lane_rect: Rect::ZERO,
            swing_slider_rect: Rect::ZERO,
            sub_lane_plot_rect: Rect::ZERO,
            visible_step_count: 16,
            page_index: 0,
            rendered_row_count: 0,
            primitive_count: 0,
            hit_regions: Vec::new(),
        }
    }
}

#[must_use]
pub const fn normalize_step_count(step_count: u8) -> u8 {
    match step_count {
        0..=24 => 16,
        25..=48 => 32,
        _ => 64,
    }
}

#[must_use]
pub fn compute_euclidean_pattern(steps: u8, pulses: u8, rotation: u8) -> Vec<bool> {
    let n = usize::from(steps.clamp(1, MAX_STEP_COUNT));
    let k = usize::from(pulses).min(n);
    let rot = usize::from(rotation) % n;
    if k == 0 {
        return vec![false; n];
    }
    if k == n {
        return vec![true; n];
    }
    let mut groups: Vec<Vec<bool>> = Vec::with_capacity(n);
    for idx in 0..n {
        groups.push(vec![idx < k]);
    }
    let mut counts = k;
    let mut remainder = n - k;
    while remainder > 1 {
        let pair_count = counts.min(remainder);
        let tail_start = groups.len().saturating_sub(pair_count);
        let tail: Vec<Vec<bool>> = groups.drain(tail_start..).collect();
        for (dst, mut src) in groups.iter_mut().take(pair_count).zip(tail) {
            dst.append(&mut src);
        }
        let next_counts = pair_count;
        let next_remainder = counts.abs_diff(remainder);
        counts = next_counts;
        remainder = next_remainder;
    }
    let mut base: Vec<bool> = Vec::with_capacity(n);
    for group in groups {
        base.extend(group);
    }
    if base.len() != n {
        base.resize(n, false);
    }
    let mut rotated = vec![false; n];
    for (idx, &val) in base.iter().enumerate() {
        rotated[(idx + rot) % n] = val;
    }
    rotated
}

#[must_use]
pub fn map_sub_lane_pointer_y_to_value(
    plot_rect: Draw2dRect,
    pointer_y: f32,
    mode: StepSubLaneMode,
) -> i16 {
    if !plot_rect.size.y.is_finite() || plot_rect.size.y <= 1.0 || !pointer_y.is_finite() {
        return match mode {
            StepSubLaneMode::Velocity => 100,
            StepSubLaneMode::Probability => 100,
            StepSubLaneMode::Ratchet => 1,
            StepSubLaneMode::MicroTiming => 0,
        };
    }
    let ratio_from_bottom =
        (1.0 - (pointer_y - plot_rect.origin.y) / plot_rect.size.y).clamp(0.0, 1.0);
    match mode {
        StepSubLaneMode::Velocity => ((ratio_from_bottom * 126.0).round() as i16 + 1).clamp(1, 127),
        StepSubLaneMode::Probability => {
            (ratio_from_bottom * 100.0).round().clamp(0.0, 100.0) as i16
        }
        StepSubLaneMode::Ratchet => ((ratio_from_bottom * 7.0).round() as i16 + 1).clamp(1, 8),
        StepSubLaneMode::MicroTiming => {
            let bipolar = (ratio_from_bottom * 2.0 - 1.0).clamp(-1.0, 1.0);
            (bipolar * f32::from(MAX_MICRO_TIMING_MS)).round().clamp(
                f32::from(MIN_MICRO_TIMING_MS),
                f32::from(MAX_MICRO_TIMING_MS),
            ) as i16
        }
    }
}

#[must_use]
pub fn map_swing_pointer_x_to_bp(slider_rect: Draw2dRect, pointer_x: f32) -> i16 {
    if !slider_rect.size.x.is_finite() || slider_rect.size.x <= 1.0 || !pointer_x.is_finite() {
        return 0;
    }
    let t = ((pointer_x - slider_rect.origin.x) / slider_rect.size.x).clamp(0.0, 1.0);
    let bipolar = t * 2.0 - 1.0;
    (bipolar * f32::from(MAX_SWING_BP))
        .round()
        .clamp(f32::from(MIN_SWING_BP), f32::from(MAX_SWING_BP)) as i16
}
