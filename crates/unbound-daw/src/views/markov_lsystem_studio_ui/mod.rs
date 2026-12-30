pub mod copy;
pub mod evolution_bar;
pub mod lsystem_editor_view;
pub mod markov_matrix_view;
pub mod theme_adapter;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::markov_lsystem_studio_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_SCALE_DORIAN, COPY_SCALE_MAJOR, COPY_SCALE_MINOR,
    COPY_SCALE_PENTATONIC, COPY_STUDIO_SUBTITLE, COPY_STUDIO_TITLE,
};
use crate::views::markov_lsystem_studio_ui::evolution_bar::{
    EvolutionBarLayout, push_evolution_bar_commands,
};
use crate::views::markov_lsystem_studio_ui::lsystem_editor_view::{
    LSystemEditorLayout, push_lsystem_editor_commands,
};
use crate::views::markov_lsystem_studio_ui::markov_matrix_view::{
    MarkovMatrixLayout, push_markov_matrix_commands, rect_contains,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use theme_adapter::MarkovLSystemColors;

pub const MARKOV_LSYSTEM_STUDIO_MAX_PRIMITIVES: usize = 1050;
pub const EUCLIDEAN_WHEEL_BUDGET_REFERENCE: usize = 1300;
pub const POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const POLYRHYTHM_STUDIO_FRAME_CEILING: usize = 2400;

pub const HEADER_BAR_MAX_PRIMITIVES: usize = 60;
pub const MARKOV_MATRIX_MAX_PRIMITIVES: usize = 380;
pub const LSYSTEM_EDITOR_MAX_PRIMITIVES: usize = 320;
pub const EVOLUTION_BAR_MAX_PRIMITIVES: usize = 240;

pub const MAX_MARKOV_STATES: usize = 16;
pub const MARKOV_VISIBLE_WINDOW: usize = 8;
pub const MAX_VISIBLE_LSYSTEM_RULES: usize = 8;
pub const MIN_LSYSTEM_DEPTH: u8 = 1;
pub const MAX_LSYSTEM_DEPTH: u8 = 6;

const fn canvas_key(name: &str) -> u64 {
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

pub const KEY_MARKOV_LSYSTEM_ROOT: u64 = canvas_key("daw_markov_lsystem_studio_root");
pub const KEY_MARKOV_LSYSTEM_CANVAS: u64 = canvas_key("daw_markov_lsystem_studio_canvas");

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkovOrderMode {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TurtleMappingMode {
    IntervalStep,
    CircleOfFifths,
    ChordArpeggio,
    RhythmicDuration,
}

impl TurtleMappingMode {
    pub const ALL: [Self; 4] = [
        Self::IntervalStep,
        Self::CircleOfFifths,
        Self::ChordArpeggio,
        Self::RhythmicDuration,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VariationSlotId {
    A,
    B,
    C,
    D,
}

impl VariationSlotId {
    pub const ALL: [Self; 4] = [Self::A, Self::B, Self::C, Self::D];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedFreezeMaskVm {
    pub freeze_rhythm: bool,
    pub freeze_pitch: bool,
    pub freeze_velocity: bool,
    pub freeze_probability: bool,
}

impl SeedFreezeMaskVm {
    #[must_use]
    pub const fn none() -> Self {
        Self {
            freeze_rhythm: false,
            freeze_pitch: false,
            freeze_velocity: false,
            freeze_probability: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LSystemRuleVm {
    pub predecessor: char,
    pub successor: String,
    pub probability: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContourStepVm {
    pub pitch: u8,
    pub accent: bool,
    pub is_rest: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VariationSnapshotVm {
    pub seed: u64,
    pub temperature: f32,
    pub mutation_rate: f32,
    pub lsystem_depth: u8,
    pub freeze_mask: SeedFreezeMaskVm,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarkovLSystemProps {
    pub theme_id: DawThemeId,
    pub markov_order: MarkovOrderMode,
    pub matrix_page_offset: usize,
    pub matrix_weights: [[f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES],
    pub selected_matrix_row: usize,
    pub selected_matrix_col: usize,
    pub active_from_state: usize,
    pub active_to_state: usize,
    pub temperature: f32,
    pub lsystem_axiom: String,
    pub lsystem_depth: u8,
    pub turtle_mapping: TurtleMappingMode,
    pub lsystem_rules: Vec<LSystemRuleVm>,
    pub expanded_contour: Vec<ContourStepVm>,
    pub lsystem_cursor_index: usize,
    pub master_seed: u64,
    pub freeze_mask: SeedFreezeMaskVm,
    pub mutation_rate: f32,
    pub evolution_cycle_bars: u8,
    pub harmony_snap_enabled: bool,
    pub active_scale_index: usize,
    pub active_scale_label: &'static str,
    pub variation_slot: VariationSlotId,
    pub snapshots: BTreeMap<VariationSlotId, VariationSnapshotVm>,
    pub baked_clip_count: u32,
}

const SCALE_PRESETS: [&str; 4] = [
    COPY_SCALE_DORIAN,
    COPY_SCALE_MINOR,
    COPY_SCALE_MAJOR,
    COPY_SCALE_PENTATONIC,
];

impl MarkovLSystemProps {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        let mut matrix_weights = [[0.0f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES];
        for (r, row) in matrix_weights.iter_mut().enumerate() {
            let next_a = (r + 1) % MAX_MARKOV_STATES;
            let next_b = (r + 3) % MAX_MARKOV_STATES;
            let next_c = (r + 5) % MAX_MARKOV_STATES;
            let next_d = (r + 7) % MAX_MARKOV_STATES;
            row[r] = 0.10;
            row[next_a] = 0.42;
            row[next_b] = 0.24;
            row[next_c] = 0.16;
            row[next_d] = 0.08;
        }

        let lsystem_rules = vec![
            LSystemRuleVm {
                predecessor: 'F',
                successor: "F+G[-F]".to_string(),
                probability: 0.90,
                enabled: true,
            },
            LSystemRuleVm {
                predecessor: 'G',
                successor: "G-F+!F".to_string(),
                probability: 0.85,
                enabled: true,
            },
            LSystemRuleVm {
                predecessor: 'A',
                successor: "F>F<G".to_string(),
                probability: 0.75,
                enabled: true,
            },
            LSystemRuleVm {
                predecessor: 'B',
                successor: "[+F-G].".to_string(),
                probability: 0.65,
                enabled: true,
            },
            LSystemRuleVm {
                predecessor: 'C',
                successor: "F!+F-G".to_string(),
                probability: 0.80,
                enabled: true,
            },
            LSystemRuleVm {
                predecessor: 'D',
                successor: "G.F+F".to_string(),
                probability: 0.55,
                enabled: false,
            },
            LSystemRuleVm {
                predecessor: 'E',
                successor: "[++F]<G".to_string(),
                probability: 0.70,
                enabled: true,
            },
            LSystemRuleVm {
                predecessor: 'H',
                successor: "F-G+!A".to_string(),
                probability: 0.60,
                enabled: true,
            },
        ];

        let mut expanded_contour = Vec::with_capacity(32);
        let pitch_pattern: [u8; 16] = [
            60, 62, 65, 67, 69, 67, 65, 62, 64, 67, 72, 74, 72, 69, 67, 64,
        ];
        for idx in 0..32 {
            let pitch = pitch_pattern[idx % pitch_pattern.len()];
            let is_rest = idx % 7 == 5;
            let accent = idx % 4 == 0;
            expanded_contour.push(ContourStepVm {
                pitch,
                accent,
                is_rest,
            });
        }

        let initial_freeze = SeedFreezeMaskVm {
            freeze_rhythm: true,
            freeze_pitch: false,
            freeze_velocity: false,
            freeze_probability: true,
        };
        let mut snapshots = BTreeMap::new();
        snapshots.insert(
            VariationSlotId::A,
            VariationSnapshotVm {
                seed: 0x9E37_79B9_7F4A_7C15,
                temperature: 1.15,
                mutation_rate: 0.28,
                lsystem_depth: 4,
                freeze_mask: initial_freeze,
            },
        );
        snapshots.insert(
            VariationSlotId::B,
            VariationSnapshotVm {
                seed: 0xD1B5_4A32_D192_ED03,
                temperature: 1.65,
                mutation_rate: 0.52,
                lsystem_depth: 5,
                freeze_mask: SeedFreezeMaskVm {
                    freeze_rhythm: true,
                    freeze_pitch: true,
                    freeze_velocity: false,
                    freeze_probability: false,
                },
            },
        );
        snapshots.insert(
            VariationSlotId::C,
            VariationSnapshotVm {
                seed: 0x94D0_49BB_1331_11EB,
                temperature: 0.72,
                mutation_rate: 0.14,
                lsystem_depth: 3,
                freeze_mask: SeedFreezeMaskVm::none(),
            },
        );
        snapshots.insert(
            VariationSlotId::D,
            VariationSnapshotVm {
                seed: 0xBF58_476D_1CE4_E5B9,
                temperature: 2.35,
                mutation_rate: 0.76,
                lsystem_depth: 6,
                freeze_mask: SeedFreezeMaskVm {
                    freeze_rhythm: false,
                    freeze_pitch: false,
                    freeze_velocity: true,
                    freeze_probability: true,
                },
            },
        );

        Self {
            theme_id,
            markov_order: MarkovOrderMode::FirstOrder,
            matrix_page_offset: 0,
            matrix_weights,
            selected_matrix_row: 2,
            selected_matrix_col: 3,
            active_from_state: 2,
            active_to_state: 5,
            temperature: 1.15,
            lsystem_axiom: "F+G-F".to_string(),
            lsystem_depth: 4,
            turtle_mapping: TurtleMappingMode::IntervalStep,
            lsystem_rules,
            expanded_contour,
            lsystem_cursor_index: 9,
            master_seed: 0x9E37_79B9_7F4A_7C15,
            freeze_mask: initial_freeze,
            mutation_rate: 0.28,
            evolution_cycle_bars: 4,
            harmony_snap_enabled: true,
            active_scale_index: 0,
            active_scale_label: SCALE_PRESETS[0],
            variation_slot: VariationSlotId::A,
            snapshots,
            baked_clip_count: 1,
        }
    }

    #[must_use]
    pub fn matrix_weight(&self, row: usize, col: usize) -> f32 {
        if row < MAX_MARKOV_STATES && col < MAX_MARKOV_STATES {
            self.matrix_weights[row][col]
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn row_weight_sum(&self, row: usize) -> f32 {
        if row >= MAX_MARKOV_STATES {
            return 0.0;
        }
        self.matrix_weights[row]
            .iter()
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .sum()
    }

    pub fn normalize_row(&mut self, row: usize) {
        if row >= MAX_MARKOV_STATES {
            return;
        }
        let sum = self.row_weight_sum(row);
        if sum <= 1e-6 {
            let uniform = 1.0 / MAX_MARKOV_STATES as f32;
            self.matrix_weights[row].fill(uniform);
            return;
        }
        for cell in &mut self.matrix_weights[row] {
            let clamped = if cell.is_finite() && *cell > 0.0 {
                *cell
            } else {
                0.0
            };
            *cell = clamped / sum;
        }
    }

    pub fn normalize_all_rows(&mut self) {
        for row in 0..MAX_MARKOV_STATES {
            self.normalize_row(row);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MarkovLSystemAction {
    SetTheme(DawThemeId),
    ToggleMarkovOrder,
    SetMatrixPageOffset(usize),
    SelectMatrixCell {
        row: usize,
        col: usize,
    },
    DragMatrixCellWeight {
        row: usize,
        col: usize,
        delta: f32,
    },
    SetMatrixCellWeight {
        row: usize,
        col: usize,
        weight: f32,
    },
    NormalizeMatrixRow(usize),
    NormalizeAllMatrixRows,
    SetTemperature(f32),
    SetActiveTransition {
        from: usize,
        to: usize,
    },
    SetLSystemDepth(u8),
    StepLSystemDepth(i8),
    SetTurtleMapping(TurtleMappingMode),
    ToggleRuleEnabled(usize),
    AddRule {
        predecessor: char,
        successor: String,
    },
    RemoveRule(usize),
    SetLSystemCursor(usize),
    RerollSeed,
    SetMasterSeed(u64),
    ToggleFreezeRhythm,
    ToggleFreezePitch,
    ToggleFreezeVelocity,
    ToggleFreezeProbability,
    SetMutationRate(f32),
    SetEvolutionCycleBars(u8),
    StepEvolutionCycleBars(i8),
    ToggleHarmonySnap,
    CycleHarmonyScale,
    SelectVariationSlot(VariationSlotId),
    BakeToMidiClip,
}

#[must_use]
pub const fn next_deterministic_seed(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    let next = z ^ (z >> 31);
    if next == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        next
    }
}

pub fn apply_markov_lsystem_action(state: &mut MarkovLSystemProps, action: &MarkovLSystemAction) {
    match action {
        MarkovLSystemAction::SetTheme(theme) => {
            state.theme_id = *theme;
        }
        MarkovLSystemAction::ToggleMarkovOrder => {
            state.markov_order = match state.markov_order {
                MarkovOrderMode::FirstOrder => MarkovOrderMode::SecondOrder,
                MarkovOrderMode::SecondOrder => MarkovOrderMode::FirstOrder,
            };
        }
        MarkovLSystemAction::SetMatrixPageOffset(offset) => {
            state.matrix_page_offset = if *offset >= MARKOV_VISIBLE_WINDOW {
                MARKOV_VISIBLE_WINDOW
            } else {
                0
            };
        }
        MarkovLSystemAction::SelectMatrixCell { row, col } => {
            if *row < MAX_MARKOV_STATES && *col < MAX_MARKOV_STATES {
                state.selected_matrix_row = *row;
                state.selected_matrix_col = *col;
            }
        }
        MarkovLSystemAction::DragMatrixCellWeight { row, col, delta } => {
            if *row < MAX_MARKOV_STATES && *col < MAX_MARKOV_STATES && delta.is_finite() {
                state.selected_matrix_row = *row;
                state.selected_matrix_col = *col;
                let updated = (state.matrix_weights[*row][*col] + *delta).clamp(0.0, 1.0);
                state.matrix_weights[*row][*col] = updated;
            }
        }
        MarkovLSystemAction::SetMatrixCellWeight { row, col, weight } => {
            if *row < MAX_MARKOV_STATES && *col < MAX_MARKOV_STATES && weight.is_finite() {
                state.selected_matrix_row = *row;
                state.selected_matrix_col = *col;
                state.matrix_weights[*row][*col] = weight.clamp(0.0, 1.0);
            }
        }
        MarkovLSystemAction::NormalizeMatrixRow(row) => {
            state.normalize_row(*row);
        }
        MarkovLSystemAction::NormalizeAllMatrixRows => {
            state.normalize_all_rows();
        }
        MarkovLSystemAction::SetTemperature(temp) => {
            if temp.is_finite() {
                state.temperature = temp.clamp(0.05, 4.0);
            }
        }
        MarkovLSystemAction::SetActiveTransition { from, to } => {
            if *from < MAX_MARKOV_STATES && *to < MAX_MARKOV_STATES {
                state.active_from_state = *from;
                state.active_to_state = *to;
            }
        }
        MarkovLSystemAction::SetLSystemDepth(depth) => {
            state.lsystem_depth = (*depth).clamp(MIN_LSYSTEM_DEPTH, MAX_LSYSTEM_DEPTH);
        }
        MarkovLSystemAction::StepLSystemDepth(delta) => {
            let next = (state.lsystem_depth as i16 + *delta as i16)
                .clamp(MIN_LSYSTEM_DEPTH as i16, MAX_LSYSTEM_DEPTH as i16);
            state.lsystem_depth = next as u8;
        }
        MarkovLSystemAction::SetTurtleMapping(mode) => {
            state.turtle_mapping = *mode;
        }
        MarkovLSystemAction::ToggleRuleEnabled(index) => {
            if let Some(rule) = state.lsystem_rules.get_mut(*index) {
                rule.enabled = !rule.enabled;
            }
        }
        MarkovLSystemAction::AddRule {
            predecessor,
            successor,
        } => {
            if state.lsystem_rules.len() < MAX_VISIBLE_LSYSTEM_RULES && !successor.is_empty() {
                state.lsystem_rules.push(LSystemRuleVm {
                    predecessor: *predecessor,
                    successor: successor.clone(),
                    probability: 0.75,
                    enabled: true,
                });
            }
        }
        MarkovLSystemAction::RemoveRule(index) => {
            if state.lsystem_rules.len() > 1 && *index < state.lsystem_rules.len() {
                state.lsystem_rules.remove(*index);
            }
        }
        MarkovLSystemAction::SetLSystemCursor(index) => {
            if !state.expanded_contour.is_empty() {
                state.lsystem_cursor_index = *index % state.expanded_contour.len();
            }
        }
        MarkovLSystemAction::RerollSeed => {
            state.master_seed = next_deterministic_seed(state.master_seed);
        }
        MarkovLSystemAction::SetMasterSeed(seed) => {
            state.master_seed = if *seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                *seed
            };
        }
        MarkovLSystemAction::ToggleFreezeRhythm => {
            state.freeze_mask.freeze_rhythm = !state.freeze_mask.freeze_rhythm;
        }
        MarkovLSystemAction::ToggleFreezePitch => {
            state.freeze_mask.freeze_pitch = !state.freeze_mask.freeze_pitch;
        }
        MarkovLSystemAction::ToggleFreezeVelocity => {
            state.freeze_mask.freeze_velocity = !state.freeze_mask.freeze_velocity;
        }
        MarkovLSystemAction::ToggleFreezeProbability => {
            state.freeze_mask.freeze_probability = !state.freeze_mask.freeze_probability;
        }
        MarkovLSystemAction::SetMutationRate(rate) => {
            if rate.is_finite() {
                state.mutation_rate = rate.clamp(0.0, 1.0);
            }
        }
        MarkovLSystemAction::SetEvolutionCycleBars(bars) => {
            state.evolution_cycle_bars = (*bars).clamp(1, 32);
        }
        MarkovLSystemAction::StepEvolutionCycleBars(delta) => {
            let next = (state.evolution_cycle_bars as i16 + *delta as i16).clamp(1, 32);
            state.evolution_cycle_bars = next as u8;
        }
        MarkovLSystemAction::ToggleHarmonySnap => {
            state.harmony_snap_enabled = !state.harmony_snap_enabled;
        }
        MarkovLSystemAction::CycleHarmonyScale => {
            state.active_scale_index = (state.active_scale_index + 1) % SCALE_PRESETS.len();
            state.active_scale_label = SCALE_PRESETS[state.active_scale_index];
        }
        MarkovLSystemAction::SelectVariationSlot(slot) => {
            state.snapshots.insert(
                state.variation_slot,
                VariationSnapshotVm {
                    seed: state.master_seed,
                    temperature: state.temperature,
                    mutation_rate: state.mutation_rate,
                    lsystem_depth: state.lsystem_depth,
                    freeze_mask: state.freeze_mask,
                },
            );
            state.variation_slot = *slot;
            if let Some(target) = state.snapshots.get(slot).copied() {
                state.master_seed = target.seed;
                state.temperature = target.temperature;
                state.mutation_rate = target.mutation_rate;
                state.lsystem_depth = target
                    .lsystem_depth
                    .clamp(MIN_LSYSTEM_DEPTH, MAX_LSYSTEM_DEPTH);
                state.freeze_mask = target.freeze_mask;
            }
        }
        MarkovLSystemAction::BakeToMidiClip => {
            state.baked_clip_count = state.baked_clip_count.saturating_add(1);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkovLSystemLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub markov_rect: Rect,
    pub lsystem_rect: Rect,
    pub evolution_rect: Rect,
}

impl MarkovLSystemLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = rect.origin.x + pad;
        let inner_y = rect.origin.y + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(600.0);
        let inner_h = (rect.size.y - pad * 2.0).max(460.0);

        let header_h = 54.0;
        let evo_h = 118.0;
        let header_rect = Rect::new(inner_x, inner_y, inner_w, header_h);
        let evolution_rect = Rect::new(inner_x, inner_y + inner_h - evo_h, inner_w, evo_h);

        let mid_y = header_rect.origin.y + header_rect.size.y + gap;
        let mid_h = (evolution_rect.origin.y - gap - mid_y).max(240.0);
        let left_w = ((inner_w - gap) * 0.53).floor();
        let right_w = (inner_w - gap - left_w).max(240.0);

        let markov_rect = Rect::new(inner_x, mid_y, left_w, mid_h);
        let lsystem_rect = Rect::new(inner_x + left_w + gap, mid_y, right_w, mid_h);

        Self {
            root_rect: rect,
            header_rect,
            markov_rect,
            lsystem_rect,
            evolution_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkovLSystemHitTarget {
    MarkovOrderToggle,
    MarkovPageLow,
    MarkovPageHigh,
    MarkovNormalizeRow,
    MarkovNormalizeAll,
    MarkovCell { row: usize, col: usize },
    MarkovTemperatureTrack,
    LSystemDepthDec,
    LSystemDepthInc,
    LSystemAddRule,
    LSystemTurtleMode(TurtleMappingMode),
    LSystemRuleToggle(usize),
    LSystemRuleRemove(usize),
    SeedReroll,
    FreezeRhythm,
    FreezePitch,
    FreezeVelocity,
    FreezeProbability,
    VariationSlot(VariationSlotId),
    MutationRateTrack,
    EvolutionCycleDec,
    EvolutionCycleInc,
    HarmonySnapToggle,
    BakeToMidiClip,
}

#[must_use]
pub fn hit_test_markov_lsystem(
    state: &MarkovLSystemProps,
    viewport_rect: Rect,
    point: Vec2,
) -> Option<MarkovLSystemHitTarget> {
    let layout = MarkovLSystemLayoutMetrics::compute(viewport_rect);

    let markov = MarkovMatrixLayout::compute(layout.markov_rect);
    if rect_contains(markov.order_btn_rect, point) {
        return Some(MarkovLSystemHitTarget::MarkovOrderToggle);
    }
    if rect_contains(markov.page_low_rect, point) {
        return Some(MarkovLSystemHitTarget::MarkovPageLow);
    }
    if rect_contains(markov.page_high_rect, point) {
        return Some(MarkovLSystemHitTarget::MarkovPageHigh);
    }
    if rect_contains(markov.normalize_row_rect, point) {
        return Some(MarkovLSystemHitTarget::MarkovNormalizeRow);
    }
    if rect_contains(markov.normalize_all_rect, point) {
        return Some(MarkovLSystemHitTarget::MarkovNormalizeAll);
    }
    if rect_contains(markov.temp_track_rect, point) {
        return Some(MarkovLSystemHitTarget::MarkovTemperatureTrack);
    }
    if let Some((local_r, local_c)) = markov.hit_cell(point) {
        let offset = if state.matrix_page_offset >= MARKOV_VISIBLE_WINDOW {
            MARKOV_VISIBLE_WINDOW
        } else {
            0
        };
        return Some(MarkovLSystemHitTarget::MarkovCell {
            row: (offset + local_r).min(MAX_MARKOV_STATES - 1),
            col: (offset + local_c).min(MAX_MARKOV_STATES - 1),
        });
    }

    let lsys = LSystemEditorLayout::compute(layout.lsystem_rect);
    if rect_contains(lsys.depth_dec_rect, point) {
        return Some(MarkovLSystemHitTarget::LSystemDepthDec);
    }
    if rect_contains(lsys.depth_inc_rect, point) {
        return Some(MarkovLSystemHitTarget::LSystemDepthInc);
    }
    if rect_contains(lsys.add_rule_rect, point) {
        return Some(MarkovLSystemHitTarget::LSystemAddRule);
    }
    for (idx, mode) in TurtleMappingMode::ALL.iter().enumerate() {
        if rect_contains(lsys.turtle_mode_rects[idx], point) {
            return Some(MarkovLSystemHitTarget::LSystemTurtleMode(*mode));
        }
    }
    let visible_rules = state.lsystem_rules.len().min(MAX_VISIBLE_LSYSTEM_RULES);
    for idx in 0..visible_rules {
        if rect_contains(lsys.rule_toggle_rect(idx), point) {
            return Some(MarkovLSystemHitTarget::LSystemRuleToggle(idx));
        }
        if rect_contains(lsys.rule_remove_rect(idx), point) {
            return Some(MarkovLSystemHitTarget::LSystemRuleRemove(idx));
        }
    }

    let evo = EvolutionBarLayout::compute(layout.evolution_rect);
    if rect_contains(evo.reroll_btn_rect, point) {
        return Some(MarkovLSystemHitTarget::SeedReroll);
    }
    if rect_contains(evo.freeze_rhythm_rect, point) {
        return Some(MarkovLSystemHitTarget::FreezeRhythm);
    }
    if rect_contains(evo.freeze_pitch_rect, point) {
        return Some(MarkovLSystemHitTarget::FreezePitch);
    }
    if rect_contains(evo.freeze_velocity_rect, point) {
        return Some(MarkovLSystemHitTarget::FreezeVelocity);
    }
    if rect_contains(evo.freeze_prob_rect, point) {
        return Some(MarkovLSystemHitTarget::FreezeProbability);
    }
    for (idx, slot) in VariationSlotId::ALL.iter().enumerate() {
        if rect_contains(evo.snapshot_rects[idx], point) {
            return Some(MarkovLSystemHitTarget::VariationSlot(*slot));
        }
    }
    if rect_contains(evo.mutation_track_rect, point) {
        return Some(MarkovLSystemHitTarget::MutationRateTrack);
    }
    if rect_contains(evo.evo_dec_rect, point) {
        return Some(MarkovLSystemHitTarget::EvolutionCycleDec);
    }
    if rect_contains(evo.evo_inc_rect, point) {
        return Some(MarkovLSystemHitTarget::EvolutionCycleInc);
    }
    if rect_contains(evo.harmony_snap_rect, point) {
        return Some(MarkovLSystemHitTarget::HarmonySnapToggle);
    }
    if rect_contains(evo.bake_cta_rect, point) {
        return Some(MarkovLSystemHitTarget::BakeToMidiClip);
    }

    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkovLSystemRenderStats {
    pub header_primitives: usize,
    pub markov_primitives: usize,
    pub lsystem_primitives: usize,
    pub evolution_primitives: usize,
    pub total_primitives: usize,
}

pub struct MarkovLSystemStudioView;

impl MarkovLSystemStudioView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &MarkovLSystemProps,
    ) -> MarkovLSystemRenderStats {
        let start_len = ctx.len();
        let layout = MarkovLSystemLayoutMetrics::compute(rect);
        let colors = MarkovLSystemColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: MarkovLSystemColors::draw2d(colors.canvas_bg),
            stroke: MarkovLSystemColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_bar_commands(state, layout.header_rect, &colors, ctx);
        let markov_primitives =
            push_markov_matrix_commands(state, layout.markov_rect, &colors, ctx);
        let lsystem_primitives =
            push_lsystem_editor_commands(state, layout.lsystem_rect, &colors, ctx);
        let evolution_primitives =
            push_evolution_bar_commands(state, layout.evolution_rect, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= MARKOV_LSYSTEM_STUDIO_MAX_PRIMITIVES);

        MarkovLSystemRenderStats {
            header_primitives,
            markov_primitives,
            lsystem_primitives,
            evolution_primitives,
            total_primitives,
        }
    }
}

fn push_header_bar_commands(
    state: &MarkovLSystemProps,
    rect: Rect,
    colors: &MarkovLSystemColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.panel_bg),
        stroke: MarkovLSystemColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 320.0, 20.0),
        COPY_STUDIO_TITLE,
        14.5,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x * 0.60).max(280.0),
            16.0,
        ),
        COPY_STUDIO_SUBTITLE,
        10.0,
        MarkovLSystemColors::draw2d(colors.text_secondary),
    ));

    let theme_badge_rect = Rect::new(
        rect.origin.x + rect.size.x - 146.0,
        rect.origin.y + 13.0,
        132.0,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_badge_rect,
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.card_bg),
        stroke: MarkovLSystemColors::draw2d(colors.accent_primary),
        stroke_width: 1.1,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            theme_badge_rect.origin.x + 10.0,
            theme_badge_rect.origin.y + 6.0,
            theme_badge_rect.size.x - 20.0,
            15.0,
        ),
        state.theme_id.display_name(),
        10.0,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= HEADER_BAR_MAX_PRIMITIVES);
    count
}

#[must_use]
pub fn build_markov_lsystem_studio_commands(
    state: &MarkovLSystemProps,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = MarkovLSystemStudioView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_markov_lsystem_studio_view(
    state: &MarkovLSystemProps,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = MarkovLSystemColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = MarkovLSystemStudioView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_MARKOV_LSYSTEM_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MARKOV_LSYSTEM_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_MARKOV_LSYSTEM_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_MARKOV_LSYSTEM_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
