use unbound_ui::math::Rect;

use crate::views::granular_mod_matrix_ui::copy::{
    COPY_STATUS_CLEARED, COPY_STATUS_DELETED, COPY_STATUS_FORMANT_OFF, COPY_STATUS_FORMANT_ON,
    COPY_STATUS_INVERTED, COPY_STATUS_PAGE_ONE, COPY_STATUS_PAGE_TWO, COPY_STATUS_READY,
    COPY_STATUS_RESET, COPY_STATUS_SLOT_UPDATED, COPY_STATUS_WINDOW_UPDATED, default_macro_name,
    format_macro_selected_status,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const GRANULAR_MOD_MATRIX_MAX_PRIMITIVES: usize = 1050;
pub const WAVETABLE_GRAIN_CANVAS_BUDGET_PRIMITIVES: usize = 1300;
pub const GRANULAR_SYNTH_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const HEADER_BAR_MAX_PRIMITIVES: usize = 40;
pub const MACRO_PANEL_MAX_PRIMITIVES: usize = 240;
pub const MACRO_CARD_MAX_PRIMITIVES: usize = 28;
pub const MATRIX_PANEL_MAX_PRIMITIVES: usize = 680;
pub const FOOTER_BAR_MAX_PRIMITIVES: usize = 90;

pub const MACRO_COUNT: usize = 8;
pub const MOD_SLOT_COUNT: usize = 16;
pub const SLOTS_PER_PAGE: usize = 8;

#[must_use]
pub const fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GrainWindowKind {
    #[default]
    Hann,
    Tukey,
    Blackman,
    Gaussian,
}

impl GrainWindowKind {
    pub const ALL: [Self; 4] = [Self::Hann, Self::Tukey, Self::Blackman, Self::Gaussian];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModSource {
    #[default]
    Macro1,
    Macro2,
    Macro3,
    Macro4,
    Macro5,
    Macro6,
    Macro7,
    Macro8,
    Env1,
    Env2,
    Lfo1,
    Lfo2,
    Velocity,
    Aftertouch,
    RandomDrift,
}

impl ModSource {
    pub const ALL: [Self; 15] = [
        Self::Macro1,
        Self::Macro2,
        Self::Macro3,
        Self::Macro4,
        Self::Macro5,
        Self::Macro6,
        Self::Macro7,
        Self::Macro8,
        Self::Env1,
        Self::Env2,
        Self::Lfo1,
        Self::Lfo2,
        Self::Velocity,
        Self::Aftertouch,
        Self::RandomDrift,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Macro1 => 0,
            Self::Macro2 => 1,
            Self::Macro3 => 2,
            Self::Macro4 => 3,
            Self::Macro5 => 4,
            Self::Macro6 => 5,
            Self::Macro7 => 6,
            Self::Macro8 => 7,
            Self::Env1 => 8,
            Self::Env2 => 9,
            Self::Lfo1 => 10,
            Self::Lfo2 => 11,
            Self::Velocity => 12,
            Self::Aftertouch => 13,
            Self::RandomDrift => 14,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    #[must_use]
    pub const fn macro_index(self) -> Option<usize> {
        match self {
            Self::Macro1 => Some(0),
            Self::Macro2 => Some(1),
            Self::Macro3 => Some(2),
            Self::Macro4 => Some(3),
            Self::Macro5 => Some(4),
            Self::Macro6 => Some(5),
            Self::Macro7 => Some(6),
            Self::Macro8 => Some(7),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModTarget {
    #[default]
    WavetablePosition,
    GrainDensity,
    PositionSpray,
    GrainDuration,
    PitchOffset,
    WindowSlope,
    FormantShift,
    PanSpread,
}

impl ModTarget {
    pub const ALL: [Self; 8] = [
        Self::WavetablePosition,
        Self::GrainDensity,
        Self::PositionSpray,
        Self::GrainDuration,
        Self::PitchOffset,
        Self::WindowSlope,
        Self::FormantShift,
        Self::PanSpread,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::WavetablePosition => 0,
            Self::GrainDensity => 1,
            Self::PositionSpray => 2,
            Self::GrainDuration => 3,
            Self::PitchOffset => 4,
            Self::WindowSlope => 5,
            Self::FormantShift => 6,
            Self::PanSpread => 7,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatrixPage {
    #[default]
    FirstHalf,
    SecondHalf,
}

impl MatrixPage {
    #[must_use]
    pub const fn start_index(self) -> usize {
        match self {
            Self::FirstHalf => 0,
            Self::SecondHalf => SLOTS_PER_PAGE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobSlot {
    pub index: usize,
    pub name: String,
    pub value_norm: f32,
}

impl MacroKnobSlot {
    #[must_use]
    pub fn sanitized_value(&self) -> f32 {
        if self.value_norm.is_finite() {
            self.value_norm.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModMatrixSlot {
    pub slot_index: usize,
    pub enabled: bool,
    pub source: ModSource,
    pub target: ModTarget,
    pub depth: f32,
    pub live_activity: f32,
}

impl ModMatrixSlot {
    #[must_use]
    pub fn sanitized_depth(&self) -> f32 {
        if self.depth.is_finite() {
            self.depth.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn sanitized_activity(&self) -> f32 {
        if self.live_activity.is_finite() {
            self.live_activity.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrainQuickSummary {
    pub density_hz: f32,
    pub position_spray: f32,
    pub pitch_semitones: f32,
    pub window_kind: GrainWindowKind,
    pub formant_preserve: bool,
}

impl Default for GrainQuickSummary {
    fn default() -> Self {
        Self {
            density_hz: 64.0,
            position_spray: 0.36,
            pitch_semitones: 0.0,
            window_kind: GrainWindowKind::Hann,
            formant_preserve: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GranularModMatrixState {
    pub theme_id: DawThemeId,
    pub selected_macro: usize,
    pub active_page: MatrixPage,
    pub summary: GrainQuickSummary,
    pub macros: [MacroKnobSlot; MACRO_COUNT],
    pub slots: [ModMatrixSlot; MOD_SLOT_COUNT],
    pub status_note: String,
}

impl Default for GranularModMatrixState {
    fn default() -> Self {
        Self::demo_full_load(DawThemeId::Dark)
    }
}

impl GranularModMatrixState {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        let macro_values: [f32; MACRO_COUNT] = [0.74, 0.58, 0.42, 0.65, 0.30, 0.82, 0.51, 0.68];
        let macros = std::array::from_fn(|index| MacroKnobSlot {
            index,
            name: String::from(default_macro_name(index)),
            value_norm: macro_values[index],
        });
        let slots = Self::default_slots();
        Self {
            theme_id,
            selected_macro: 0,
            active_page: MatrixPage::FirstHalf,
            summary: GrainQuickSummary {
                density_hz: 96.0,
                position_spray: 0.44,
                pitch_semitones: 3.5,
                window_kind: GrainWindowKind::Tukey,
                formant_preserve: true,
            },
            macros,
            slots,
            status_note: String::from(COPY_STATUS_READY),
        }
    }

    #[must_use]
    pub fn default_slots() -> [ModMatrixSlot; MOD_SLOT_COUNT] {
        let presets: [(ModSource, ModTarget, f32, f32); MOD_SLOT_COUNT] = [
            (ModSource::Macro1, ModTarget::GrainDensity, 0.72, 0.88),
            (ModSource::Macro1, ModTarget::GrainDuration, -0.38, 0.64),
            (ModSource::Macro2, ModTarget::PositionSpray, 0.65, 0.76),
            (ModSource::Macro3, ModTarget::WavetablePosition, 0.84, 0.92),
            (ModSource::Macro4, ModTarget::PitchOffset, -0.45, 0.58),
            (ModSource::Macro5, ModTarget::WindowSlope, 0.52, 0.49),
            (ModSource::Macro6, ModTarget::FormantShift, -0.60, 0.81),
            (ModSource::Macro7, ModTarget::PanSpread, 0.78, 0.70),
            (ModSource::Macro8, ModTarget::GrainDuration, 0.62, 0.66),
            (ModSource::Env1, ModTarget::WavetablePosition, 0.56, 0.84),
            (ModSource::Env2, ModTarget::FormantShift, -0.34, 0.55),
            (ModSource::Lfo1, ModTarget::PositionSpray, 0.48, 0.73),
            (ModSource::Lfo2, ModTarget::PanSpread, -0.71, 0.68),
            (ModSource::Velocity, ModTarget::GrainDensity, 0.40, 0.62),
            (ModSource::Aftertouch, ModTarget::PitchOffset, 0.28, 0.44),
            (ModSource::RandomDrift, ModTarget::WindowSlope, -0.25, 0.51),
        ];
        std::array::from_fn(|slot_index| {
            let (source, target, depth, live_activity) = presets[slot_index];
            ModMatrixSlot {
                slot_index,
                enabled: true,
                source,
                target,
                depth,
                live_activity,
            }
        })
    }

    #[must_use]
    pub fn active_slot_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.enabled && slot.sanitized_depth().abs() > 0.001)
            .count()
    }

    #[must_use]
    pub fn bound_target_count(&self, macro_index: usize) -> usize {
        self.slots
            .iter()
            .filter(|slot| {
                slot.enabled
                    && slot.source.macro_index() == Some(macro_index)
                    && slot.sanitized_depth().abs() > 0.001
            })
            .count()
    }

    #[must_use]
    pub fn slot_matches_selected_macro(&self, slot: &ModMatrixSlot) -> bool {
        slot.source.macro_index() == Some(self.selected_macro)
    }

    #[must_use]
    pub const fn visible_slot_start(&self) -> usize {
        self.active_page.start_index()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GranularModMatrixAction {
    SelectMacro(usize),
    SetMacroValue { macro_index: usize, value_norm: f32 },
    DragMacroDelta { macro_index: usize, delta_norm: f32 },
    SetMatrixPage(MatrixPage),
    ToggleSlotEnabled(usize),
    CycleSlotSource(usize),
    CycleSlotTarget(usize),
    SetSlotDepth { slot_index: usize, depth: f32 },
    InvertSlotPolarity(usize),
    DeleteSlot(usize),
    SelectWindowKind(GrainWindowKind),
    ToggleFormantPreserve,
    ClearAllRoutes,
    ResetDefaultRoutes,
}

pub fn apply_granular_mod_matrix_action(
    state: &mut GranularModMatrixState,
    action: &GranularModMatrixAction,
) {
    match *action {
        GranularModMatrixAction::SelectMacro(macro_index) => {
            if macro_index < MACRO_COUNT {
                state.selected_macro = macro_index;
                let count = state.bound_target_count(macro_index);
                state.status_note = format_macro_selected_status(macro_index, count);
            }
        }
        GranularModMatrixAction::SetMacroValue {
            macro_index,
            value_norm,
        } => {
            if let Some(slot) = state.macros.get_mut(macro_index) {
                let safe = if value_norm.is_finite() {
                    value_norm.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                slot.value_norm = safe;
                state.selected_macro = macro_index;
                let count = state.bound_target_count(macro_index);
                state.status_note = format_macro_selected_status(macro_index, count);
            }
        }
        GranularModMatrixAction::DragMacroDelta {
            macro_index,
            delta_norm,
        } => {
            if let Some(slot) = state.macros.get_mut(macro_index) {
                let delta = if delta_norm.is_finite() {
                    delta_norm
                } else {
                    0.0
                };
                slot.value_norm = (slot.sanitized_value() + delta).clamp(0.0, 1.0);
                state.selected_macro = macro_index;
                let count = state.bound_target_count(macro_index);
                state.status_note = format_macro_selected_status(macro_index, count);
            }
        }
        GranularModMatrixAction::SetMatrixPage(page) => {
            state.active_page = page;
            state.status_note = String::from(match page {
                MatrixPage::FirstHalf => COPY_STATUS_PAGE_ONE,
                MatrixPage::SecondHalf => COPY_STATUS_PAGE_TWO,
            });
        }
        GranularModMatrixAction::ToggleSlotEnabled(slot_index) => {
            if let Some(slot) = state.slots.get_mut(slot_index) {
                slot.enabled = !slot.enabled;
                state.status_note = String::from(COPY_STATUS_SLOT_UPDATED);
            }
        }
        GranularModMatrixAction::CycleSlotSource(slot_index) => {
            if let Some(slot) = state.slots.get_mut(slot_index) {
                slot.source = slot.source.next();
                state.status_note = String::from(COPY_STATUS_SLOT_UPDATED);
            }
        }
        GranularModMatrixAction::CycleSlotTarget(slot_index) => {
            if let Some(slot) = state.slots.get_mut(slot_index) {
                slot.target = slot.target.next();
                state.status_note = String::from(COPY_STATUS_SLOT_UPDATED);
            }
        }
        GranularModMatrixAction::SetSlotDepth { slot_index, depth } => {
            if let Some(slot) = state.slots.get_mut(slot_index) {
                let safe = if depth.is_finite() {
                    depth.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                slot.depth = safe;
                if safe.abs() > 0.001 {
                    slot.enabled = true;
                }
                state.status_note = String::from(COPY_STATUS_SLOT_UPDATED);
            }
        }
        GranularModMatrixAction::InvertSlotPolarity(slot_index) => {
            if let Some(slot) = state.slots.get_mut(slot_index) {
                slot.depth = (-slot.sanitized_depth()).clamp(-1.0, 1.0);
                state.status_note = String::from(COPY_STATUS_INVERTED);
            }
        }
        GranularModMatrixAction::DeleteSlot(slot_index) => {
            if let Some(slot) = state.slots.get_mut(slot_index) {
                slot.enabled = false;
                slot.depth = 0.0;
                slot.live_activity = 0.0;
                state.status_note = String::from(COPY_STATUS_DELETED);
            }
        }
        GranularModMatrixAction::SelectWindowKind(kind) => {
            state.summary.window_kind = kind;
            state.status_note = String::from(COPY_STATUS_WINDOW_UPDATED);
        }
        GranularModMatrixAction::ToggleFormantPreserve => {
            state.summary.formant_preserve = !state.summary.formant_preserve;
            state.status_note = String::from(if state.summary.formant_preserve {
                COPY_STATUS_FORMANT_ON
            } else {
                COPY_STATUS_FORMANT_OFF
            });
        }
        GranularModMatrixAction::ClearAllRoutes => {
            for slot in &mut state.slots {
                slot.enabled = false;
                slot.depth = 0.0;
                slot.live_activity = 0.0;
            }
            state.status_note = String::from(COPY_STATUS_CLEARED);
        }
        GranularModMatrixAction::ResetDefaultRoutes => {
            state.slots = GranularModMatrixState::default_slots();
            state.status_note = String::from(COPY_STATUS_RESET);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModMatrixRowLayout {
    pub row_rect: Rect,
    pub enable_rect: Rect,
    pub source_rect: Rect,
    pub target_rect: Rect,
    pub depth_bar_rect: Rect,
    pub live_dot_rect: Rect,
    pub invert_rect: Rect,
    pub delete_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularModMatrixLayoutMetrics {
    pub bounds: Rect,
    pub header_rect: Rect,
    pub clear_btn_rect: Rect,
    pub reset_btn_rect: Rect,
    pub macro_panel_rect: Rect,
    pub macro_card_rects: [Rect; MACRO_COUNT],
    pub matrix_panel_rect: Rect,
    pub page_first_rect: Rect,
    pub page_second_rect: Rect,
    pub matrix_rows: [ModMatrixRowLayout; SLOTS_PER_PAGE],
    pub footer_rect: Rect,
    pub window_pill_rects: [Rect; 4],
    pub formant_toggle_rect: Rect,
}

impl GranularModMatrixLayoutMetrics {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = bounds.origin.x + pad;
        let inner_w = (bounds.size.x - pad * 2.0).max(640.0);

        let header_h = 54.0;
        let footer_h = 52.0;
        let header_rect = Rect::new(inner_x, bounds.origin.y + pad, inner_w, header_h);
        let footer_y = bounds.origin.y + bounds.size.y - pad - footer_h;
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, footer_h);

        let btn_h = 28.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let reset_w = 82.0;
        let clear_w = 82.0;
        let reset_btn_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - 10.0 - reset_w,
            btn_y,
            reset_w,
            btn_h,
        );
        let clear_btn_rect = Rect::new(
            reset_btn_rect.origin.x - 8.0 - clear_w,
            btn_y,
            clear_w,
            btn_h,
        );

        let mid_y = header_rect.origin.y + header_h + gap;
        let mid_h = (footer_y - gap - mid_y).max(320.0);
        let macro_h = (mid_h * 0.41).clamp(186.0, 272.0);
        let macro_panel_rect = Rect::new(inner_x, mid_y, inner_w, macro_h);

        let matrix_y = macro_panel_rect.origin.y + macro_panel_rect.size.y + gap;
        let matrix_h = (footer_y - gap - matrix_y).max(200.0);
        let matrix_panel_rect = Rect::new(inner_x, matrix_y, inner_w, matrix_h);

        let card_pad_x = 12.0;
        let card_top = macro_panel_rect.origin.y + 34.0;
        let card_avail_h = (macro_panel_rect.size.y - 44.0).max(120.0);
        let card_gap_x = 10.0;
        let card_gap_y = 8.0;
        let card_w =
            ((macro_panel_rect.size.x - card_pad_x * 2.0 - card_gap_x * 3.0) / 4.0).max(120.0);
        let card_h = ((card_avail_h - card_gap_y) / 2.0).max(56.0);
        let macro_card_rects = std::array::from_fn(|index| {
            let row = index / 4;
            let col = index % 4;
            Rect::new(
                macro_panel_rect.origin.x + card_pad_x + (col as f32) * (card_w + card_gap_x),
                card_top + (row as f32) * (card_h + card_gap_y),
                card_w,
                card_h,
            )
        });

        let page_btn_w = 102.0;
        let page_btn_h = 24.0;
        let page_btn_y = matrix_panel_rect.origin.y + 8.0;
        let page_second_rect = Rect::new(
            matrix_panel_rect.origin.x + matrix_panel_rect.size.x - 12.0 - page_btn_w,
            page_btn_y,
            page_btn_w,
            page_btn_h,
        );
        let page_first_rect = Rect::new(
            page_second_rect.origin.x - 8.0 - page_btn_w,
            page_btn_y,
            page_btn_w,
            page_btn_h,
        );

        let rows_top = matrix_panel_rect.origin.y + 56.0;
        let rows_avail_h = (matrix_panel_rect.size.y - 66.0).max(160.0);
        let row_gap = 4.0;
        let row_h = ((rows_avail_h - row_gap * 7.0) / (SLOTS_PER_PAGE as f32)).max(20.0);
        let row_x = matrix_panel_rect.origin.x + 12.0;
        let row_w = (matrix_panel_rect.size.x - 24.0).max(520.0);

        let matrix_rows = std::array::from_fn(|vis_idx| {
            let y = rows_top + (vis_idx as f32) * (row_h + row_gap);
            let row_rect = Rect::new(row_x, y, row_w, row_h);
            let ctrl_h = (row_h - 6.0).max(16.0);
            let ctrl_y = y + (row_h - ctrl_h) * 0.5;

            let enable_x = row_x + 36.0;
            let enable_w = 36.0;
            let source_x = enable_x + enable_w + 10.0;
            let source_w = (row_w * 0.145).clamp(108.0, 156.0);
            let target_x = source_x + source_w + 24.0;
            let target_w = (row_w * 0.145).clamp(108.0, 156.0);

            let delete_w = 48.0;
            let invert_w = 48.0;
            let delete_x = row_x + row_w - 8.0 - delete_w;
            let invert_x = delete_x - 6.0 - invert_w;
            let live_dot_w = 28.0;
            let live_dot_x = invert_x - 10.0 - live_dot_w;

            let depth_x = target_x + target_w + 14.0;
            let depth_w = (live_dot_x - 12.0 - depth_x).max(120.0);

            ModMatrixRowLayout {
                row_rect,
                enable_rect: Rect::new(enable_x, ctrl_y, enable_w, ctrl_h),
                source_rect: Rect::new(source_x, ctrl_y, source_w, ctrl_h),
                target_rect: Rect::new(target_x, ctrl_y, target_w, ctrl_h),
                depth_bar_rect: Rect::new(depth_x, ctrl_y, depth_w, ctrl_h),
                live_dot_rect: Rect::new(live_dot_x, ctrl_y, live_dot_w, ctrl_h),
                invert_rect: Rect::new(invert_x, ctrl_y, invert_w, ctrl_h),
                delete_rect: Rect::new(delete_x, ctrl_y, delete_w, ctrl_h),
            }
        });

        let pill_h = 28.0;
        let pill_y = footer_rect.origin.y + (footer_h - pill_h) * 0.5;
        let pill_start_x = footer_rect.origin.x + 86.0;
        let pill_w = 82.0;
        let pill_gap = 8.0;
        let window_pill_rects = std::array::from_fn(|index| {
            Rect::new(
                pill_start_x + (index as f32) * (pill_w + pill_gap),
                pill_y,
                pill_w,
                pill_h,
            )
        });
        let formant_x = window_pill_rects[3].origin.x + window_pill_rects[3].size.x + 16.0;
        let formant_toggle_rect = Rect::new(formant_x, pill_y, 148.0, pill_h);

        Self {
            bounds,
            header_rect,
            clear_btn_rect,
            reset_btn_rect,
            macro_panel_rect,
            macro_card_rects,
            matrix_panel_rect,
            page_first_rect,
            page_second_rect,
            matrix_rows,
            footer_rect,
            window_pill_rects,
            formant_toggle_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GranularModMatrixRenderStats {
    pub header_primitives: usize,
    pub macro_primitives: usize,
    pub max_macro_card_primitives: usize,
    pub matrix_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}
