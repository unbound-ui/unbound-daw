pub mod copy;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::ab_loudness_hud_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_ACTIVE_SLOT_PREFIX, COPY_BTN_BYPASS, COPY_BTN_RESET,
    COPY_BTN_SWITCH_A, COPY_BTN_SWITCH_B, COPY_COL_DELTA, COPY_COL_METRIC, COPY_COL_SLOT_A,
    COPY_COL_SLOT_B, COPY_COL_STATUS, COPY_COMP_EFFECTIVE_LABEL, COPY_COMP_LIMIT_LABEL,
    COPY_COMP_MANUAL_LABEL, COPY_COMP_RAW_LABEL, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
    COPY_SECTION_COMPENSATION, COPY_SECTION_CONTROLS, COPY_SECTION_TABLE, COPY_STATUS_ALIGNED,
    COPY_STATUS_OFFSET, COPY_STATUS_READY, active_slot_label, compensation_status_label,
    format_loudness_value, format_range_value, format_signed_value, match_mode_label,
    match_toggle_label, row_kind_label, severity_label,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub const AB_LOUDNESS_HUD_MAX_PRIMITIVES: usize = 256;
pub const AB_COMPARISON_ROW_COUNT: usize = 6;
pub const DEFAULT_MAX_COMPENSATION_DB: f32 = 12.0;
pub const ALIGNED_DELTA_THRESHOLD_DB: f32 = 0.5;
pub const MILD_DELTA_THRESHOLD_DB: f32 = 2.0;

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

pub const KEY_AB_LOUDNESS_HUD_ROOT: u64 = canvas_key("daw_ab_loudness_hud_root");
pub const KEY_AB_LOUDNESS_HUD_CANVAS: u64 = canvas_key("daw_ab_loudness_hud_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AbSlot {
    #[default]
    SlotA,
    SlotB,
}

impl AbSlot {
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::SlotA => 0,
            Self::SlotB => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoudnessMatchMode {
    #[default]
    Matched,
    Bypassed,
    LockedA,
    LockedB,
}

impl LoudnessMatchMode {
    pub const ALL: [Self; 4] = [Self::Matched, Self::Bypassed, Self::LockedA, Self::LockedB];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Matched => Self::LockedA,
            Self::LockedA => Self::LockedB,
            Self::LockedB => Self::Bypassed,
            Self::Bypassed => Self::Matched,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeltaSeverity {
    Aligned,
    MildDrift,
    LargeOffset,
}

impl DeltaSeverity {
    #[must_use]
    pub fn from_delta(delta_db: f32) -> Self {
        let abs_delta = if delta_db.is_finite() {
            delta_db.abs()
        } else {
            0.0
        };
        if abs_delta <= ALIGNED_DELTA_THRESHOLD_DB {
            Self::Aligned
        } else if abs_delta <= MILD_DELTA_THRESHOLD_DB {
            Self::MildDrift
        } else {
            Self::LargeOffset
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbComparisonRowKind {
    Integrated,
    ShortTerm,
    Momentary,
    TruePeak,
    LoudnessRange,
    CrestFactor,
}

impl AbComparisonRowKind {
    pub const ALL: [Self; AB_COMPARISON_ROW_COUNT] = [
        Self::Integrated,
        Self::ShortTerm,
        Self::Momentary,
        Self::TruePeak,
        Self::LoudnessRange,
        Self::CrestFactor,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbMeasurementSnapshot {
    pub integrated_lufs: f32,
    pub short_term_lufs: f32,
    pub momentary_lufs: f32,
    pub true_peak_dbtp: f32,
    pub loudness_range_lu: f32,
    pub crest_factor_db: f32,
}

impl AbMeasurementSnapshot {
    #[must_use]
    pub const fn zeroed() -> Self {
        Self {
            integrated_lufs: -23.0,
            short_term_lufs: -23.0,
            momentary_lufs: -23.0,
            true_peak_dbtp: -3.0,
            loudness_range_lu: 0.0,
            crest_factor_db: 0.0,
        }
    }

    #[must_use]
    pub fn value_for(self, kind: AbComparisonRowKind) -> f32 {
        match kind {
            AbComparisonRowKind::Integrated => self.integrated_lufs,
            AbComparisonRowKind::ShortTerm => self.short_term_lufs,
            AbComparisonRowKind::Momentary => self.momentary_lufs,
            AbComparisonRowKind::TruePeak => self.true_peak_dbtp,
            AbComparisonRowKind::LoudnessRange => self.loudness_range_lu,
            AbComparisonRowKind::CrestFactor => self.crest_factor_db,
        }
    }
}

impl Default for AbMeasurementSnapshot {
    fn default() -> Self {
        Self::zeroed()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbDeltaRow {
    pub kind: AbComparisonRowKind,
    pub slot_a_value: f32,
    pub slot_b_value: f32,
    pub delta_b_minus_a: f32,
    pub severity: DeltaSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbLoudnessHudColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub meter_track: Rgba8,
    pub meter_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_digits: Rgba8,
}

impl AbLoudnessHudColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            lcd_bg: tokens.lcd.background,
            lcd_digits: tokens.lcd.primary_digits,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbLoudnessHudHitTarget {
    SlotA,
    SlotB,
    MatchToggle,
    BypassToggle,
    Reset,
    Row(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AbLoudnessHudAction {
    SelectSlot(AbSlot),
    ToggleSlot,
    SetMatchEnabled(bool),
    ToggleMatch,
    CycleMatchMode,
    SetManualOffsetDb(f32),
    UpdateMeasurements {
        slot_a: AbMeasurementSnapshot,
        slot_b: AbMeasurementSnapshot,
    },
    SelectRow(usize),
    ResetMeasurements,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbLoudnessHudState {
    pub theme_id: DawThemeId,
    pub active_slot: AbSlot,
    pub match_mode: LoudnessMatchMode,
    pub match_enabled: bool,
    pub slot_a: AbMeasurementSnapshot,
    pub slot_b: AbMeasurementSnapshot,
    pub manual_offset_db: f32,
    pub max_compensation_db: f32,
    pub selected_row: Option<usize>,
    pub last_action_count: u64,
}

impl Default for AbLoudnessHudState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            active_slot: AbSlot::SlotA,
            match_mode: LoudnessMatchMode::Matched,
            match_enabled: true,
            slot_a: AbMeasurementSnapshot {
                integrated_lufs: -14.2,
                short_term_lufs: -13.8,
                momentary_lufs: -12.9,
                true_peak_dbtp: -1.1,
                loudness_range_lu: 6.4,
                crest_factor_db: 11.2,
            },
            slot_b: AbMeasurementSnapshot {
                integrated_lufs: -16.8,
                short_term_lufs: -16.1,
                momentary_lufs: -15.4,
                true_peak_dbtp: -2.4,
                loudness_range_lu: 7.8,
                crest_factor_db: 13.0,
            },
            manual_offset_db: 0.0,
            max_compensation_db: DEFAULT_MAX_COMPENSATION_DB,
            selected_row: Some(0),
            last_action_count: 0,
        }
    }
}

fn sanitize_finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

impl AbLoudnessHudState {
    #[must_use]
    pub fn delta_rows(&self) -> [AbDeltaRow; AB_COMPARISON_ROW_COUNT] {
        let mut rows = [AbDeltaRow {
            kind: AbComparisonRowKind::Integrated,
            slot_a_value: 0.0,
            slot_b_value: 0.0,
            delta_b_minus_a: 0.0,
            severity: DeltaSeverity::Aligned,
        }; AB_COMPARISON_ROW_COUNT];

        for (idx, kind) in AbComparisonRowKind::ALL.into_iter().enumerate() {
            let a = sanitize_finite(self.slot_a.value_for(kind));
            let b = sanitize_finite(self.slot_b.value_for(kind));
            let delta = sanitize_finite(b - a);
            rows[idx] = AbDeltaRow {
                kind,
                slot_a_value: a,
                slot_b_value: b,
                delta_b_minus_a: delta,
                severity: DeltaSeverity::from_delta(delta),
            };
        }

        rows
    }

    #[must_use]
    pub fn raw_compensation_gain_db(&self) -> f32 {
        let a = sanitize_finite(self.slot_a.integrated_lufs);
        let b = sanitize_finite(self.slot_b.integrated_lufs);
        let manual = sanitize_finite(self.manual_offset_db);
        match self.match_mode {
            LoudnessMatchMode::Bypassed => 0.0,
            LoudnessMatchMode::Matched => match self.active_slot {
                AbSlot::SlotA => manual,
                AbSlot::SlotB => sanitize_finite((a - b) + manual),
            },
            LoudnessMatchMode::LockedA => sanitize_finite((a - b) + manual),
            LoudnessMatchMode::LockedB => sanitize_finite((b - a) + manual),
        }
    }

    #[must_use]
    pub fn safe_max_compensation_db(&self) -> f32 {
        let limit = sanitize_finite(self.max_compensation_db).abs();
        if limit < 1.0 {
            DEFAULT_MAX_COMPENSATION_DB
        } else {
            limit
        }
    }

    #[must_use]
    pub fn effective_compensation_gain_db(&self) -> f32 {
        if !self.match_enabled || self.match_mode == LoudnessMatchMode::Bypassed {
            return 0.0;
        }
        let limit = self.safe_max_compensation_db();
        self.raw_compensation_gain_db().clamp(-limit, limit)
    }

    #[must_use]
    pub fn is_compensation_clamped(&self) -> bool {
        if !self.match_enabled || self.match_mode == LoudnessMatchMode::Bypassed {
            return false;
        }
        let limit = self.safe_max_compensation_db();
        self.raw_compensation_gain_db().abs() > limit
    }

    #[must_use]
    pub fn compensation_bar_ratio(&self) -> f32 {
        let limit = self.safe_max_compensation_db();
        ((self.effective_compensation_gain_db() / limit) * 0.5 + 0.5).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn overall_delta_severity(&self) -> DeltaSeverity {
        let delta = sanitize_finite(self.slot_b.integrated_lufs - self.slot_a.integrated_lufs);
        DeltaSeverity::from_delta(delta)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbLoudnessHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub table_rect: Rect,
    pub table_header_rect: Rect,
    pub row_rects: [Rect; AB_COMPARISON_ROW_COUNT],
    pub compensation_rect: Rect,
    pub controls_rect: Rect,
    pub slot_a_btn_rect: Rect,
    pub slot_b_btn_rect: Rect,
    pub match_toggle_btn_rect: Rect,
    pub bypass_btn_rect: Rect,
    pub reset_btn_rect: Rect,
}

impl AbLoudnessHudLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(320.0);

        let header_h = 56.0;
        let controls_h = 62.0;
        let compensation_h = 108.0;
        let min_table_h = 180.0;
        let available_table_h =
            rect.size.y - pad * 2.0 - gap * 3.0 - header_h - compensation_h - controls_h;
        let table_h = available_table_h.max(min_table_h);

        let header_rect = Rect::new(inner_x, rect.origin.y + pad, inner_w, header_h);
        let table_rect = Rect::new(inner_x, header_rect.origin.y + header_h + gap, inner_w, table_h);

        let table_title_h = 30.0;
        let table_col_header_h = 24.0;
        let table_header_rect = Rect::new(
            table_rect.origin.x + 10.0,
            table_rect.origin.y + table_title_h,
            (table_rect.size.x - 20.0).max(200.0),
            table_col_header_h,
        );

        let rows_start_y = table_header_rect.origin.y + table_header_rect.size.y + 4.0;
        let rows_avail_h = (table_rect.size.y - (rows_start_y - table_rect.origin.y) - 10.0)
            .max(AB_COMPARISON_ROW_COUNT as f32 * 18.0);
        let row_h = (rows_avail_h / AB_COMPARISON_ROW_COUNT as f32).max(18.0);
        let mut row_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); AB_COMPARISON_ROW_COUNT];
        for (idx, slot) in row_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                table_header_rect.origin.x,
                rows_start_y + row_h * idx as f32,
                table_header_rect.size.x,
                (row_h - 2.0).max(16.0),
            );
        }

        let compensation_rect = Rect::new(
            inner_x,
            table_rect.origin.y + table_rect.size.y + gap,
            inner_w,
            compensation_h,
        );

        let controls_rect = Rect::new(
            inner_x,
            compensation_rect.origin.y + compensation_rect.size.y + gap,
            inner_w,
            controls_h,
        );

        let btn_gap = 8.0;
        let btn_pad_x = 12.0;
        let btn_w = ((controls_rect.size.x - btn_pad_x * 2.0 - btn_gap * 4.0) / 5.0).max(48.0);
        let btn_h = 30.0;
        let btn_y = controls_rect.origin.y + 24.0;
        let bx = controls_rect.origin.x + btn_pad_x;

        let slot_a_btn_rect = Rect::new(bx, btn_y, btn_w, btn_h);
        let slot_b_btn_rect = Rect::new(bx + (btn_w + btn_gap), btn_y, btn_w, btn_h);
        let match_toggle_btn_rect = Rect::new(bx + (btn_w + btn_gap) * 2.0, btn_y, btn_w, btn_h);
        let bypass_btn_rect = Rect::new(bx + (btn_w + btn_gap) * 3.0, btn_y, btn_w, btn_h);
        let reset_btn_rect = Rect::new(bx + (btn_w + btn_gap) * 4.0, btn_y, btn_w, btn_h);

        Self {
            root_rect: rect,
            header_rect,
            table_rect,
            table_header_rect,
            row_rects,
            compensation_rect,
            controls_rect,
            slot_a_btn_rect,
            slot_b_btn_rect,
            match_toggle_btn_rect,
            bypass_btn_rect,
            reset_btn_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbLoudnessHudRenderStats {
    pub header_primitives: usize,
    pub table_primitives: usize,
    pub compensation_primitives: usize,
    pub controls_primitives: usize,
    pub total_primitives: usize,
}

fn point_in_rect(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test(layout: &AbLoudnessHudLayout, point: Vec2) -> Option<AbLoudnessHudHitTarget> {
    if point_in_rect(layout.slot_a_btn_rect, point) {
        return Some(AbLoudnessHudHitTarget::SlotA);
    }
    if point_in_rect(layout.slot_b_btn_rect, point) {
        return Some(AbLoudnessHudHitTarget::SlotB);
    }
    if point_in_rect(layout.match_toggle_btn_rect, point) {
        return Some(AbLoudnessHudHitTarget::MatchToggle);
    }
    if point_in_rect(layout.bypass_btn_rect, point) {
        return Some(AbLoudnessHudHitTarget::BypassToggle);
    }
    if point_in_rect(layout.reset_btn_rect, point) {
        return Some(AbLoudnessHudHitTarget::Reset);
    }
    for (idx, row_rect) in layout.row_rects.iter().enumerate() {
        if point_in_rect(*row_rect, point) {
            return Some(AbLoudnessHudHitTarget::Row(idx));
        }
    }
    None
}

#[must_use]
pub fn normalize_viewport(viewport_size: Vec2) -> Rect {
    Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(460.0),
    )
}

#[must_use]
pub fn hit_test_viewport(viewport_size: Vec2, point: Vec2) -> Option<AbLoudnessHudHitTarget> {
    let layout = AbLoudnessHudLayout::compute(normalize_viewport(viewport_size));
    hit_test(&layout, point)
}

pub fn apply_ab_loudness_hud_action(
    state: &mut AbLoudnessHudState,
    action: AbLoudnessHudAction,
) {
    match action {
        AbLoudnessHudAction::SelectSlot(slot) => {
            state.active_slot = slot;
        }
        AbLoudnessHudAction::ToggleSlot => {
            state.active_slot = state.active_slot.toggle();
        }
        AbLoudnessHudAction::SetMatchEnabled(enabled) => {
            state.match_enabled = enabled;
            if enabled && state.match_mode == LoudnessMatchMode::Bypassed {
                state.match_mode = LoudnessMatchMode::Matched;
            }
        }
        AbLoudnessHudAction::ToggleMatch => {
            state.match_enabled = !state.match_enabled;
            if state.match_enabled && state.match_mode == LoudnessMatchMode::Bypassed {
                state.match_mode = LoudnessMatchMode::Matched;
            }
        }
        AbLoudnessHudAction::CycleMatchMode => {
            state.match_mode = state.match_mode.next();
            state.match_enabled = state.match_mode != LoudnessMatchMode::Bypassed;
        }
        AbLoudnessHudAction::SetManualOffsetDb(offset_db) => {
            let limit = state.safe_max_compensation_db();
            state.manual_offset_db = sanitize_finite(offset_db).clamp(-limit, limit);
        }
        AbLoudnessHudAction::UpdateMeasurements { slot_a, slot_b } => {
            state.slot_a = slot_a;
            state.slot_b = slot_b;
        }
        AbLoudnessHudAction::SelectRow(idx) => {
            if idx < AB_COMPARISON_ROW_COUNT {
                state.selected_row = Some(idx);
            }
        }
        AbLoudnessHudAction::ResetMeasurements => {
            state.slot_a = AbMeasurementSnapshot::zeroed();
            state.slot_b = AbMeasurementSnapshot::zeroed();
            state.manual_offset_db = 0.0;
            state.selected_row = Some(0);
        }
    }
    state.last_action_count = state.last_action_count.saturating_add(1);
}

pub fn handle_hit(state: &mut AbLoudnessHudState, target: AbLoudnessHudHitTarget) -> bool {
    match target {
        AbLoudnessHudHitTarget::SlotA => {
            apply_ab_loudness_hud_action(state, AbLoudnessHudAction::SelectSlot(AbSlot::SlotA));
        }
        AbLoudnessHudHitTarget::SlotB => {
            apply_ab_loudness_hud_action(state, AbLoudnessHudAction::SelectSlot(AbSlot::SlotB));
        }
        AbLoudnessHudHitTarget::MatchToggle => {
            apply_ab_loudness_hud_action(state, AbLoudnessHudAction::ToggleMatch);
        }
        AbLoudnessHudHitTarget::BypassToggle => {
            apply_ab_loudness_hud_action(state, AbLoudnessHudAction::CycleMatchMode);
        }
        AbLoudnessHudHitTarget::Reset => {
            apply_ab_loudness_hud_action(state, AbLoudnessHudAction::ResetMeasurements);
        }
        AbLoudnessHudHitTarget::Row(idx) => {
            apply_ab_loudness_hud_action(state, AbLoudnessHudAction::SelectRow(idx));
        }
    }
    true
}

pub fn handle_pointer_click(
    state: &mut AbLoudnessHudState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<AbLoudnessHudHitTarget> {
    let target = hit_test_viewport(viewport_size, point)?;
    let _ = handle_hit(state, target);
    Some(target)
}

fn severity_color(severity: DeltaSeverity, colors: &AbLoudnessHudColors) -> Rgba8 {
    match severity {
        DeltaSeverity::Aligned => colors.status_success,
        DeltaSeverity::MildDrift => colors.status_warning,
        DeltaSeverity::LargeOffset => colors.status_error,
    }
}

fn format_row_value(kind: AbComparisonRowKind, value: f32) -> String {
    match kind {
        AbComparisonRowKind::Integrated
        | AbComparisonRowKind::ShortTerm
        | AbComparisonRowKind::Momentary => format_loudness_value(value),
        AbComparisonRowKind::TruePeak | AbComparisonRowKind::CrestFactor => {
            format_signed_value(value)
        }
        AbComparisonRowKind::LoudnessRange => format_range_value(value),
    }
}

fn push_header(
    state: &AbLoudnessHudState,
    rect: Rect,
    colors: &AbLoudnessHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let severity = state.overall_delta_severity();
    let badge_color = severity_color(severity, colors);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: AbLoudnessHudColors::draw2d(colors.panel_bg),
        stroke: AbLoudnessHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 260.0, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        AbLoudnessHudColors::draw2d(colors.text_primary),
    ));

    let subtitle = match severity {
        DeltaSeverity::Aligned => COPY_STATUS_ALIGNED,
        DeltaSeverity::MildDrift => COPY_STATUS_READY,
        DeltaSeverity::LargeOffset => COPY_STATUS_OFFSET,
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x - 240.0).max(160.0),
            16.0,
        ),
        if state.last_action_count == 0 {
            COPY_PANEL_SUBTITLE
        } else {
            subtitle
        },
        10.5,
        AbLoudnessHudColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 192.0;
    let badge_h = 28.0;
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - badge_w - 12.0,
        rect.origin.y + (rect.size.y - badge_h) * 0.5,
        badge_w,
        badge_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: AbLoudnessHudColors::draw2d(colors.card_bg),
        stroke: AbLoudnessHudColors::draw2d(badge_color),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 6.0,
            badge_rect.size.x - 16.0,
            16.0,
        ),
        format!(
            "{}：{}",
            COPY_ACTIVE_SLOT_PREFIX,
            active_slot_label(state.active_slot)
        ),
        11.0,
        AbLoudnessHudColors::draw2d(badge_color),
    ));

    cmds.len().saturating_sub(start)
}

fn push_delta_table(
    state: &AbLoudnessHudState,
    layout: &AbLoudnessHudLayout,
    colors: &AbLoudnessHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let table = layout.table_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: table,
        radii: [8.0; 4],
        fill: AbLoudnessHudColors::draw2d(colors.panel_bg),
        stroke: AbLoudnessHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(table.origin.x + 12.0, table.origin.y + 8.0, 220.0, 16.0),
        COPY_SECTION_TABLE,
        12.0,
        AbLoudnessHudColors::draw2d(colors.text_primary),
    ));

    let hdr = layout.table_header_rect;
    cmds.push(Draw2dCommand::Rect {
        rect: hdr,
        fill: AbLoudnessHudColors::draw2d(colors.card_bg),
        stroke: AbLoudnessHudColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let col_ratios = [0.0_f32, 0.24, 0.44, 0.64, 0.84];
    let col_widths = [0.24_f32, 0.20, 0.20, 0.20, 0.16];
    let col_titles = [
        COPY_COL_METRIC,
        COPY_COL_SLOT_A,
        COPY_COL_SLOT_B,
        COPY_COL_DELTA,
        COPY_COL_STATUS,
    ];
    for (idx, title) in col_titles.into_iter().enumerate() {
        let cx = hdr.origin.x + hdr.size.x * col_ratios[idx] + 6.0;
        let cw = (hdr.size.x * col_widths[idx] - 8.0).max(32.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(cx, hdr.origin.y + 4.0, cw, 16.0),
            title,
            10.5,
            AbLoudnessHudColors::draw2d(colors.text_secondary),
        ));
    }

    let rows = state.delta_rows();
    for (idx, row) in rows.into_iter().enumerate() {
        let r = layout.row_rects[idx];
        let is_selected = state.selected_row == Some(idx);
        let fill = if is_selected {
            colors.accent_soft
        } else if idx % 2 == 0 {
            colors.canvas_bg
        } else {
            colors.card_bg
        };
        let stroke = if is_selected {
            colors.accent_primary
        } else {
            colors.divider
        };
        let row_sev_color = severity_color(row.severity, colors);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: r,
            radii: [3.0; 4],
            fill: AbLoudnessHudColors::draw2d(fill),
            stroke: AbLoudnessHudColors::draw2d(stroke),
            stroke_width: if is_selected { 1.2 } else { 0.6 },
            opacity: 1.0,
        });

        let ty = r.origin.y + (r.size.y - 14.0) * 0.5;
        let cells = [
            (row_kind_label(row.kind).to_string(), colors.text_primary),
            (
                format_row_value(row.kind, row.slot_a_value),
                colors.text_secondary,
            ),
            (
                format_row_value(row.kind, row.slot_b_value),
                colors.text_secondary,
            ),
            (format_signed_value(row.delta_b_minus_a), row_sev_color),
            (severity_label(row.severity).to_string(), row_sev_color),
        ];

        for (c_idx, (text, color)) in cells.into_iter().enumerate() {
            let cx = r.origin.x + r.size.x * col_ratios[c_idx] + 6.0;
            let cw = (r.size.x * col_widths[c_idx] - 8.0).max(32.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(cx, ty, cw, 14.0),
                text,
                10.5,
                AbLoudnessHudColors::draw2d(color),
            ));
        }
    }

    cmds.len().saturating_sub(start)
}

fn push_compensation_panel(
    state: &AbLoudnessHudState,
    rect: Rect,
    colors: &AbLoudnessHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let raw_db = state.raw_compensation_gain_db();
    let eff_db = state.effective_compensation_gain_db();
    let clamped = state.is_compensation_clamped();
    let status_text = compensation_status_label(
        state.match_enabled && state.match_mode != LoudnessMatchMode::Bypassed,
        clamped,
    );
    let accent = if !state.match_enabled || state.match_mode == LoudnessMatchMode::Bypassed {
        colors.text_disabled
    } else if clamped {
        colors.status_warning
    } else {
        colors.meter_green
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: AbLoudnessHudColors::draw2d(colors.panel_bg),
        stroke: AbLoudnessHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 180.0, 16.0),
        COPY_SECTION_COMPENSATION,
        12.0,
        AbLoudnessHudColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 240.0,
            rect.origin.y + 8.0,
            228.0,
            16.0,
        ),
        format!("{} · {}", match_mode_label(state.match_mode), status_text),
        10.5,
        AbLoudnessHudColors::draw2d(accent),
    ));

    let lcd_rect = Rect::new(rect.origin.x + 12.0, rect.origin.y + 30.0, 188.0, 40.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [5.0; 4],
        fill: AbLoudnessHudColors::draw2d(colors.lcd_bg),
        stroke: AbLoudnessHudColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 10.0,
            lcd_rect.origin.y + 4.0,
            lcd_rect.size.x - 20.0,
            12.0,
        ),
        COPY_COMP_EFFECTIVE_LABEL,
        9.5,
        AbLoudnessHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 10.0,
            lcd_rect.origin.y + 18.0,
            lcd_rect.size.x - 20.0,
            18.0,
        ),
        format_signed_value(eff_db),
        14.0,
        AbLoudnessHudColors::draw2d(colors.lcd_digits),
    ));

    let meter_x = lcd_rect.origin.x + lcd_rect.size.x + 14.0;
    let meter_w = (rect.size.x - (meter_x - rect.origin.x) - 12.0).max(100.0);
    let bar_rect = Rect::new(meter_x, rect.origin.y + 40.0, meter_w, 18.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [4.0; 4],
        fill: AbLoudnessHudColors::draw2d(colors.meter_track),
        stroke: AbLoudnessHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_x = bar_rect.origin.x + bar_rect.size.x * 0.5;
    let marker_x = bar_rect.origin.x + bar_rect.size.x * state.compensation_bar_ratio();
    let fill_left = center_x.min(marker_x);
    let fill_w = (marker_x - center_x).abs().max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fill_left, bar_rect.origin.y + 2.0, fill_w, bar_rect.size.y - 4.0),
        radii: [3.0; 4],
        fill: AbLoudnessHudColors::draw2d(accent),
        stroke: AbLoudnessHudColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, bar_rect.origin.y - 3.0),
        end: Vec2::new(center_x, bar_rect.origin.y + bar_rect.size.y + 3.0),
        color: AbLoudnessHudColors::draw2d(colors.text_primary),
        width: 1.5,
        opacity: 1.0,
    });

    let info_y = rect.origin.y + 78.0;
    let info_items = [
        format!("{}：{}", COPY_COMP_RAW_LABEL, format_signed_value(raw_db)),
        format!(
            "{}：{}",
            COPY_COMP_MANUAL_LABEL,
            format_signed_value(state.manual_offset_db)
        ),
        format!(
            "{}：±{:.1} 分贝",
            COPY_COMP_LIMIT_LABEL,
            state.safe_max_compensation_db()
        ),
    ];
    let info_w = ((rect.size.x - 24.0) / 3.0).max(80.0);
    for (idx, label) in info_items.into_iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0 + info_w * idx as f32,
                info_y,
                info_w - 6.0,
                16.0,
            ),
            label,
            10.5,
            AbLoudnessHudColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.len().saturating_sub(start)
}

fn push_button(
    rect: Rect,
    label: &str,
    active: bool,
    accent: Rgba8,
    colors: &AbLoudnessHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active { accent } else { colors.card_bg };
    let stroke = if active {
        accent
    } else {
        colors.border_strong
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: AbLoudnessHudColors::draw2d(fill),
        stroke: AbLoudnessHudColors::draw2d(stroke),
        stroke_width: if active { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y - 14.0) * 0.5,
            (rect.size.x - 12.0).max(24.0),
            14.0,
        ),
        label,
        11.0,
        AbLoudnessHudColors::draw2d(text_color),
    ));
}

fn push_controls(
    state: &AbLoudnessHudState,
    layout: &AbLoudnessHudLayout,
    colors: &AbLoudnessHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let rect = layout.controls_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: AbLoudnessHudColors::draw2d(colors.panel_bg),
        stroke: AbLoudnessHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 5.0, 220.0, 14.0),
        COPY_SECTION_CONTROLS,
        11.0,
        AbLoudnessHudColors::draw2d(colors.text_secondary),
    ));

    push_button(
        layout.slot_a_btn_rect,
        COPY_BTN_SWITCH_A,
        state.active_slot == AbSlot::SlotA,
        colors.accent_primary,
        colors,
        cmds,
    );
    push_button(
        layout.slot_b_btn_rect,
        COPY_BTN_SWITCH_B,
        state.active_slot == AbSlot::SlotB,
        colors.accent_primary,
        colors,
        cmds,
    );
    push_button(
        layout.match_toggle_btn_rect,
        match_toggle_label(state.match_enabled),
        state.match_enabled && state.match_mode != LoudnessMatchMode::Bypassed,
        colors.status_success,
        colors,
        cmds,
    );
    push_button(
        layout.bypass_btn_rect,
        COPY_BTN_BYPASS,
        state.match_mode == LoudnessMatchMode::Bypassed,
        colors.status_warning,
        colors,
        cmds,
    );
    push_button(
        layout.reset_btn_rect,
        COPY_BTN_RESET,
        false,
        colors.meter_red,
        colors,
        cmds,
    );

    cmds.len().saturating_sub(start)
}

pub struct AbLoudnessHudView;

impl AbLoudnessHudView {
    pub fn render_with_stats(
        ctx: &mut Vec<Draw2dCommand>,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &AbLoudnessHudState,
    ) -> AbLoudnessHudRenderStats {
        let start = ctx.len();
        let layout = AbLoudnessHudLayout::compute(rect);
        let colors = AbLoudnessHudColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: AbLoudnessHudColors::draw2d(colors.canvas_bg),
            stroke: AbLoudnessHudColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header(state, layout.header_rect, &colors, ctx);
        let table_primitives = push_delta_table(state, &layout, &colors, ctx);
        let compensation_primitives =
            push_compensation_panel(state, layout.compensation_rect, &colors, ctx);
        let controls_primitives = push_controls(state, &layout, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start);
        debug_assert!(total_primitives <= AB_LOUDNESS_HUD_MAX_PRIMITIVES);

        AbLoudnessHudRenderStats {
            header_primitives,
            table_primitives,
            compensation_primitives,
            controls_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_ab_loudness_hud_commands(
    state: &AbLoudnessHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = normalize_viewport(viewport_size);
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(128);
    let _ = AbLoudnessHudView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_ab_loudness_hud_view(
    state: &AbLoudnessHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = normalize_viewport(viewport_size);
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = AbLoudnessHudColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(128);
    let stats = AbLoudnessHudView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_AB_LOUDNESS_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_AB_LOUDNESS_HUD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_AB_LOUDNESS_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_AB_LOUDNESS_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
