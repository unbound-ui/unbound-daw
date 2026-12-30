pub mod copy;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::macro_builder_ui::copy::{
    COPY_ADD_STEP, COPY_CONTINUE_ON_ERROR, COPY_DELETE_STEP, COPY_EMPTY_MACROS, COPY_EMPTY_STEPS,
    COPY_GUARDS_TITLE, COPY_GUARD_SCOPE, COPY_GUARD_SELECTION, COPY_GUARD_STOPPED,
    COPY_GUARD_TRACK_COUNT, COPY_MOVE_DOWN, COPY_MOVE_UP, COPY_SCOPE_ARRANGE, COPY_SCOPE_GLOBAL,
    COPY_SCOPE_MIXER, COPY_SCOPE_PIANO_ROLL, COPY_SCOPE_STUDIO, COPY_SCOPE_TRANSPORT,
    COPY_SIDEBAR_TITLE, COPY_STEPS_TITLE, COPY_STEP_DISABLED, COPY_STEP_ENABLED,
    COPY_VALIDATION_TITLE, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, COPY_WARNING_BADGE,
    format_guard_count_zh, format_step_count_zh, format_step_index_zh, format_validation_count_zh,
    theme_name_zh,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MACRO_BUILDER_PRIMITIVE_BUDGET: usize = 1150;
pub const MAX_VISIBLE_MACROS: usize = 8;
pub const MAX_VISIBLE_STEPS: usize = 16;
pub const MAX_VISIBLE_GUARDS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroBuilderScope {
    Global,
    Arrange,
    Mixer,
    PianoRoll,
    Transport,
    Studio,
}

impl MacroBuilderScope {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Global => COPY_SCOPE_GLOBAL,
            Self::Arrange => COPY_SCOPE_ARRANGE,
            Self::Mixer => COPY_SCOPE_MIXER,
            Self::PianoRoll => COPY_SCOPE_PIANO_ROLL,
            Self::Transport => COPY_SCOPE_TRANSPORT,
            Self::Studio => COPY_SCOPE_STUDIO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroGuardBadge {
    RequiresSelection,
    RequiresStoppedTransport,
    RequiresTrackCountAtLeast(u32),
    RequiresScope(MacroBuilderScope),
}

impl MacroGuardBadge {
    #[must_use]
    pub fn label_zh(self) -> String {
        match self {
            Self::RequiresSelection => COPY_GUARD_SELECTION.to_string(),
            Self::RequiresStoppedTransport => COPY_GUARD_STOPPED.to_string(),
            Self::RequiresTrackCountAtLeast(n) => format!("{COPY_GUARD_TRACK_COUNT} >= {n}"),
            Self::RequiresScope(scope) => format!("{COPY_GUARD_SCOPE}: {}", scope.label_zh()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroSummaryItem {
    pub macro_id: String,
    pub name: String,
    pub scope: MacroBuilderScope,
    pub enabled: bool,
    pub step_count: usize,
    pub guard_count: usize,
    pub warning_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroStepItem {
    pub step_id: String,
    pub label: String,
    pub command_id: String,
    pub param_summary: String,
    pub enabled: bool,
    pub continue_on_error: bool,
    pub has_warning: bool,
    pub warning_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroBuilderViewSnapshot {
    pub theme_id: DawThemeId,
    pub macros: Vec<MacroSummaryItem>,
    pub selected_macro_index: usize,
    pub steps: Vec<MacroStepItem>,
    pub selected_step_index: Option<usize>,
    pub guards: Vec<MacroGuardBadge>,
    pub validation_messages: Vec<String>,
    pub macro_scroll_offset: usize,
    pub step_scroll_offset: usize,
}

impl Default for MacroBuilderViewSnapshot {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            macros: vec![
                MacroSummaryItem {
                    macro_id: "macro-vocal-prep".to_string(),
                    name: "人声轨道预备".to_string(),
                    scope: MacroBuilderScope::Arrange,
                    enabled: true,
                    step_count: 3,
                    guard_count: 2,
                    warning_count: 0,
                },
                MacroSummaryItem {
                    macro_id: "macro-mix-bounce".to_string(),
                    name: "混音母带导出前检".to_string(),
                    scope: MacroBuilderScope::Mixer,
                    enabled: true,
                    step_count: 2,
                    guard_count: 1,
                    warning_count: 1,
                },
            ],
            selected_macro_index: 0,
            steps: vec![
                MacroStepItem {
                    step_id: "step-1".to_string(),
                    label: "选中目标音轨".to_string(),
                    command_id: "track.select_group".to_string(),
                    param_summary: "组别: 人声".to_string(),
                    enabled: true,
                    continue_on_error: false,
                    has_warning: false,
                    warning_text: String::new(),
                },
                MacroStepItem {
                    step_id: "step-2".to_string(),
                    label: "启用降噪插槽".to_string(),
                    command_id: "fx.toggle_slot".to_string(),
                    param_summary: "插槽: 1".to_string(),
                    enabled: true,
                    continue_on_error: true,
                    has_warning: false,
                    warning_text: String::new(),
                },
                MacroStepItem {
                    step_id: "step-3".to_string(),
                    label: "归零电平推子".to_string(),
                    command_id: "mixer.set_gain".to_string(),
                    param_summary: "增益: 0.0 分贝".to_string(),
                    enabled: false,
                    continue_on_error: false,
                    has_warning: false,
                    warning_text: String::new(),
                },
            ],
            selected_step_index: Some(0),
            guards: vec![
                MacroGuardBadge::RequiresSelection,
                MacroGuardBadge::RequiresStoppedTransport,
            ],
            validation_messages: Vec::new(),
            macro_scroll_offset: 0,
            step_scroll_offset: 0,
        }
    }
}

impl MacroBuilderViewSnapshot {
    #[must_use]
    pub fn empty(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            macros: Vec::new(),
            selected_macro_index: 0,
            steps: Vec::new(),
            selected_step_index: None,
            guards: Vec::new(),
            validation_messages: Vec::new(),
            macro_scroll_offset: 0,
            step_scroll_offset: 0,
        }
    }

    pub fn select_macro(&mut self, index: usize) -> bool {
        if index >= self.macros.len() {
            return false;
        }
        self.selected_macro_index = index;
        true
    }

    pub fn toggle_macro_enabled(&mut self, index: usize) -> Option<bool> {
        let item = self.macros.get_mut(index)?;
        item.enabled = !item.enabled;
        Some(item.enabled)
    }

    pub fn select_step(&mut self, index: usize) -> bool {
        if index >= self.steps.len() {
            return false;
        }
        self.selected_step_index = Some(index);
        true
    }

    pub fn toggle_step_enabled(&mut self, index: usize) -> Option<bool> {
        let step = self.steps.get_mut(index)?;
        step.enabled = !step.enabled;
        Some(step.enabled)
    }

    pub fn move_step_up(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.steps.len() {
            return false;
        }
        self.steps.swap(index, index - 1);
        if self.selected_step_index == Some(index) {
            self.selected_step_index = Some(index - 1);
        } else if self.selected_step_index == Some(index - 1) {
            self.selected_step_index = Some(index);
        }
        true
    }

    pub fn move_step_down(&mut self, index: usize) -> bool {
        if index.saturating_add(1) >= self.steps.len() {
            return false;
        }
        self.steps.swap(index, index + 1);
        if self.selected_step_index == Some(index) {
            self.selected_step_index = Some(index + 1);
        } else if self.selected_step_index == Some(index + 1) {
            self.selected_step_index = Some(index);
        }
        true
    }

    pub fn remove_step(&mut self, index: usize) -> Option<MacroStepItem> {
        if index >= self.steps.len() {
            return None;
        }
        let removed = self.steps.remove(index);
        self.selected_step_index = if self.steps.is_empty() {
            None
        } else {
            self.selected_step_index
                .map(|sel| sel.min(self.steps.len() - 1))
        };
        Some(removed)
    }

    pub fn add_step(&mut self, step: MacroStepItem) {
        self.steps.push(step);
        self.selected_step_index = Some(self.steps.len() - 1);
    }

    #[must_use]
    pub fn total_warning_count(&self) -> usize {
        let step_warnings = self.steps.iter().filter(|s| s.has_warning).count();
        self.validation_messages
            .len()
            .saturating_add(step_warnings)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroBuilderColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub border_control: Rgba8,
    pub focus_ring: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub meter_track_bg: Rgba8,
}

impl MacroBuilderColors {
    #[must_use]
    pub fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            border_control: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: tokens.status.error_soft,
            meter_track_bg: tokens.acoustic_meter.track_bg,
        }
    }

    #[must_use]
    pub fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }

    #[must_use]
    pub fn best_readable_text_on(&self, bg: Rgba8) -> Rgba8 {
        let candidates = [
            self.text_primary,
            self.text_on_accent,
            self.canvas_bg,
            self.panel_bg,
        ];
        let mut best = candidates[0];
        let mut best_ratio = contrast_ratio(best, bg);
        let mut idx = 1usize;
        while idx < candidates.len() {
            let ratio = contrast_ratio(candidates[idx], bg);
            if ratio > best_ratio {
                best = candidates[idx];
                best_ratio = ratio;
            }
            idx += 1;
        }
        best
    }

    #[must_use]
    pub fn audit_contrast(&self) -> bool {
        let body_min = self.theme_id.min_body_contrast_ratio();
        contrast_ratio(self.text_primary, self.panel_bg) >= body_min
            && contrast_ratio(self.text_primary, self.card_bg) >= body_min
            && contrast_ratio(self.text_primary, self.canvas_bg) >= body_min
            && contrast_ratio(
                self.best_readable_text_on(self.accent_primary),
                self.accent_primary,
            ) >= body_min
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroBuilderHit {
    MacroListItem(usize),
    MacroToggle(usize),
    AddStepButton,
    StepCard(usize),
    StepToggle(usize),
    StepMoveUp(usize),
    StepMoveDown(usize),
    StepDelete(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacroItemLayout {
    pub macro_index: usize,
    pub row_rect: Rect,
    pub toggle_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepCardLayout {
    pub step_index: usize,
    pub card_rect: Rect,
    pub toggle_rect: Rect,
    pub move_up_rect: Rect,
    pub move_down_rect: Rect,
    pub delete_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBuilderLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub sidebar_rect: Rect,
    pub steps_panel_rect: Rect,
    pub add_step_rect: Rect,
    pub status_bar_rect: Rect,
    pub macro_items: Vec<MacroItemLayout>,
    pub step_cards: Vec<StepCardLayout>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroBuilderRenderReport {
    pub chrome_primitives: usize,
    pub sidebar_primitives: usize,
    pub step_list_primitives: usize,
    pub status_primitives: usize,
    pub total_primitives: usize,
}

#[must_use]
fn safe_dim(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

#[must_use]
fn safe_origin(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

#[must_use]
fn rect_contains(rect: Rect, point: Vec2) -> bool {
    if rect.size.x <= 0.0 || rect.size.y <= 0.0 {
        return false;
    }
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

impl MacroBuilderLayout {
    #[must_use]
    pub fn compute(bounds: Rect, snapshot: &MacroBuilderViewSnapshot) -> Self {
        let ox = safe_origin(bounds.origin.x);
        let oy = safe_origin(bounds.origin.y);
        let w = safe_dim(bounds.size.x);
        let h = safe_dim(bounds.size.y);
        let root_rect = Rect::new(ox, oy, w, h);

        let pad = (w.min(h) * 0.02).clamp(0.0, 12.0);
        let gap = (w.min(h) * 0.015).clamp(0.0, 10.0);
        let inner_w = (w - pad * 2.0).max(0.0);

        let header_h = if h >= 220.0 {
            (h * 0.10).clamp(28.0, 48.0)
        } else {
            (h * 0.18).clamp(0.0, 26.0)
        };
        let status_h = if h >= 220.0 {
            (h * 0.08).clamp(24.0, 38.0)
        } else {
            (h * 0.14).clamp(0.0, 22.0)
        };

        let header_rect = Rect::new(ox + pad, oy + pad, inner_w, header_h);
        let status_y = (oy + h - pad - status_h).max(oy + pad + header_h);
        let status_bar_rect = Rect::new(ox + pad, status_y, inner_w, status_h);

        let body_y = oy + pad + header_h + gap;
        let body_h = (status_y - gap - body_y).max(0.0);

        let sidebar_w = if inner_w >= 420.0 {
            (inner_w * 0.28).clamp(150.0, 260.0)
        } else {
            0.0
        };
        let sidebar_rect = Rect::new(ox + pad, body_y, sidebar_w, body_h);

        let steps_x = if sidebar_w > 0.0 {
            ox + pad + sidebar_w + gap
        } else {
            ox + pad
        };
        let steps_w = (ox + pad + inner_w - steps_x).max(0.0);
        let steps_panel_rect = Rect::new(steps_x, body_y, steps_w, body_h);

        let add_btn_w = 80.0_f32.min((steps_w - 20.0).max(0.0));
        let add_btn_h = 22.0_f32.min((body_h * 0.2).max(0.0));
        let add_step_rect = if add_btn_w > 24.0 && add_btn_h > 12.0 {
            Rect::new(
                steps_panel_rect.origin.x + steps_w - add_btn_w - 10.0,
                steps_panel_rect.origin.y + 7.0,
                add_btn_w,
                add_btn_h,
            )
        } else {
            Rect::new(0.0, 0.0, 0.0, 0.0)
        };

        let mut macro_items = Vec::new();
        if sidebar_w > 40.0 && body_h > 44.0 {
            let list_x = sidebar_rect.origin.x + 8.0;
            let list_y = sidebar_rect.origin.y + 32.0;
            let list_w = (sidebar_rect.size.x - 16.0).max(0.0);
            let row_h = 44.0_f32;
            let row_gap = 6.0_f32;
            let start = snapshot.macro_scroll_offset.min(snapshot.macros.len());
            let end = snapshot
                .macros
                .len()
                .min(start.saturating_add(MAX_VISIBLE_MACROS));
            let mut slot = 0usize;
            let mut idx = start;
            while idx < end {
                let y = list_y + slot as f32 * (row_h + row_gap);
                if y + row_h <= sidebar_rect.origin.y + sidebar_rect.size.y - 6.0 {
                    let row_rect = Rect::new(list_x, y, list_w, row_h);
                    let toggle_w = 34.0_f32.min((list_w * 0.26).max(0.0));
                    let toggle_h = 18.0_f32;
                    let toggle_rect = Rect::new(
                        row_rect.origin.x + row_rect.size.x - toggle_w - 8.0,
                        row_rect.origin.y + (row_rect.size.y - toggle_h) * 0.5,
                        toggle_w,
                        toggle_h,
                    );
                    macro_items.push(MacroItemLayout {
                        macro_index: idx,
                        row_rect,
                        toggle_rect,
                    });
                }
                slot += 1;
                idx += 1;
            }
        }

        let mut step_cards = Vec::new();
        if steps_w > 60.0 && body_h > 50.0 {
            let list_x = steps_panel_rect.origin.x + 10.0;
            let list_y = steps_panel_rect.origin.y + 38.0;
            let list_w = (steps_panel_rect.size.x - 20.0).max(0.0);
            let card_gap = 8.0_f32;
            let card_h = 62.0_f32;
            let start = snapshot.step_scroll_offset.min(snapshot.steps.len());
            let end = snapshot
                .steps
                .len()
                .min(start.saturating_add(MAX_VISIBLE_STEPS));
            let mut slot = 0usize;
            let mut idx = start;
            while idx < end {
                let y = list_y + slot as f32 * (card_h + card_gap);
                if y + card_h <= steps_panel_rect.origin.y + steps_panel_rect.size.y - 8.0 {
                    let card_rect = Rect::new(list_x, y, list_w, card_h);
                    let btn_h = 22.0_f32;
                    let btn_y = y + (card_h - btn_h) * 0.5;
                    let del_w = 40.0_f32.min((list_w * 0.12).max(20.0));
                    let move_w = 40.0_f32.min((list_w * 0.12).max(20.0));
                    let toggle_w = 44.0_f32.min((list_w * 0.14).max(24.0));
                    let ctrl_gap = 6.0_f32;

                    let del_x = list_x + list_w - del_w - 8.0;
                    let down_x = del_x - ctrl_gap - move_w;
                    let up_x = down_x - ctrl_gap - move_w;
                    let toggle_x = up_x - ctrl_gap - toggle_w;

                    step_cards.push(StepCardLayout {
                        step_index: idx,
                        card_rect,
                        toggle_rect: Rect::new(toggle_x, btn_y, toggle_w, btn_h),
                        move_up_rect: Rect::new(up_x, btn_y, move_w, btn_h),
                        move_down_rect: Rect::new(down_x, btn_y, move_w, btn_h),
                        delete_rect: Rect::new(del_x, btn_y, del_w, btn_h),
                    });
                }
                slot += 1;
                idx += 1;
            }
        }

        Self {
            root_rect,
            header_rect,
            sidebar_rect,
            steps_panel_rect,
            add_step_rect,
            status_bar_rect,
            macro_items,
            step_cards,
        }
    }

    #[must_use]
    pub fn hit_test(&self, point: Vec2) -> Option<MacroBuilderHit> {
        if !rect_contains(self.root_rect, point) {
            return None;
        }
        if rect_contains(self.add_step_rect, point) {
            return Some(MacroBuilderHit::AddStepButton);
        }
        for card in &self.step_cards {
            if rect_contains(card.toggle_rect, point) {
                return Some(MacroBuilderHit::StepToggle(card.step_index));
            }
            if rect_contains(card.move_up_rect, point) {
                return Some(MacroBuilderHit::StepMoveUp(card.step_index));
            }
            if rect_contains(card.move_down_rect, point) {
                return Some(MacroBuilderHit::StepMoveDown(card.step_index));
            }
            if rect_contains(card.delete_rect, point) {
                return Some(MacroBuilderHit::StepDelete(card.step_index));
            }
            if rect_contains(card.card_rect, point) {
                return Some(MacroBuilderHit::StepCard(card.step_index));
            }
        }
        for item in &self.macro_items {
            if rect_contains(item.toggle_rect, point) {
                return Some(MacroBuilderHit::MacroToggle(item.macro_index));
            }
            if rect_contains(item.row_rect, point) {
                return Some(MacroBuilderHit::MacroListItem(item.macro_index));
            }
        }
        None
    }
}

fn push_chrome(
    draw: &mut Vec<Draw2dCommand>,
    layout: &MacroBuilderLayout,
    snapshot: &MacroBuilderViewSnapshot,
    colors: &MacroBuilderColors,
) -> usize {
    let start_len = draw.len();
    let root = layout.root_rect;
    let hr = layout.header_rect;
    if root.size.x <= 1.0 || root.size.y <= 1.0 {
        return 0;
    }

    draw.push(Draw2dCommand::Rect {
        rect: root,
        fill: MacroBuilderColors::draw2d(colors.canvas_bg),
        stroke: MacroBuilderColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    if hr.size.x >= 40.0 && hr.size.y >= 12.0 {
        draw.push(Draw2dCommand::RoundedRect {
            rect: hr,
            radii: [7.0; 4],
            fill: MacroBuilderColors::draw2d(colors.panel_bg),
            stroke: MacroBuilderColors::draw2d(colors.border_strong),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        draw.push(Draw2dCommand::text(
            Rect::new(
                hr.origin.x + 12.0,
                hr.origin.y + 4.0,
                (hr.size.x - 130.0).max(20.0),
                (hr.size.y * 0.5).max(10.0),
            ),
            COPY_VIEW_TITLE,
            (hr.size.y * 0.34).clamp(9.0, 14.0),
            MacroBuilderColors::draw2d(colors.text_primary),
        ));

        if hr.size.y >= 32.0 && hr.size.x >= 280.0 {
            draw.push(Draw2dCommand::text(
                Rect::new(
                    hr.origin.x + 12.0,
                    hr.origin.y + hr.size.y * 0.54,
                    (hr.size.x - 140.0).max(40.0),
                    (hr.size.y * 0.4).max(10.0),
                ),
                COPY_VIEW_SUBTITLE,
                9.5,
                MacroBuilderColors::draw2d(colors.text_secondary),
            ));
        }

        if hr.size.x >= 180.0 {
            let pill_w = 88.0_f32.min(hr.size.x * 0.32);
            let pill_h = (hr.size.y * 0.62).clamp(14.0, 24.0);
            let pill = Rect::new(
                hr.origin.x + hr.size.x - pill_w - 10.0,
                hr.origin.y + (hr.size.y - pill_h) * 0.5,
                pill_w,
                pill_h,
            );
            let pill_fg = colors.best_readable_text_on(colors.accent_primary);
            draw.push(Draw2dCommand::RoundedRect {
                rect: pill,
                radii: [5.0; 4],
                fill: MacroBuilderColors::draw2d(colors.accent_primary),
                stroke: MacroBuilderColors::draw2d(colors.focus_ring),
                stroke_width: 0.9,
                opacity: 1.0,
            });
            draw.push(Draw2dCommand::text(
                Rect::new(
                    pill.origin.x + 6.0,
                    pill.origin.y + 3.0,
                    (pill_w - 12.0).max(8.0),
                    (pill_h - 6.0).max(8.0),
                ),
                theme_name_zh(snapshot.theme_id),
                9.5,
                MacroBuilderColors::draw2d(pill_fg),
            ));
        }
    }

    draw.len().saturating_sub(start_len)
}

fn push_sidebar(
    draw: &mut Vec<Draw2dCommand>,
    layout: &MacroBuilderLayout,
    snapshot: &MacroBuilderViewSnapshot,
    colors: &MacroBuilderColors,
) -> usize {
    let start_len = draw.len();
    let sr = layout.sidebar_rect;
    if sr.size.x <= 40.0 || sr.size.y <= 32.0 {
        return 0;
    }

    draw.push(Draw2dCommand::RoundedRect {
        rect: sr,
        radii: [8.0; 4],
        fill: MacroBuilderColors::draw2d(colors.panel_bg),
        stroke: MacroBuilderColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    draw.push(Draw2dCommand::text(
        Rect::new(sr.origin.x + 10.0, sr.origin.y + 8.0, sr.size.x - 20.0, 18.0),
        COPY_SIDEBAR_TITLE,
        11.0,
        MacroBuilderColors::draw2d(colors.text_primary),
    ));

    if snapshot.macros.is_empty() {
        draw.push(Draw2dCommand::text(
            Rect::new(
                sr.origin.x + 10.0,
                sr.origin.y + 42.0,
                (sr.size.x - 20.0).max(16.0),
                20.0,
            ),
            COPY_EMPTY_MACROS,
            10.0,
            MacroBuilderColors::draw2d(colors.text_secondary),
        ));
        return draw.len().saturating_sub(start_len);
    }

    for item_layout in &layout.macro_items {
        if let Some(item) = snapshot.macros.get(item_layout.macro_index) {
            let selected = item_layout.macro_index == snapshot.selected_macro_index;
            let fill = if selected {
                colors.selection_fill
            } else {
                colors.card_bg
            };
            let stroke = if selected {
                colors.selection_border
            } else if item.warning_count > 0 {
                colors.status_warning
            } else {
                colors.border_subtle
            };

            draw.push(Draw2dCommand::RoundedRect {
                rect: item_layout.row_rect,
                radii: [6.0; 4],
                fill: MacroBuilderColors::draw2d(fill),
                stroke: MacroBuilderColors::draw2d(stroke),
                stroke_width: if selected { 1.4 } else { 0.9 },
                opacity: if item.enabled { 1.0 } else { 0.72 },
            });

            let text_w = (item_layout.row_rect.size.x - item_layout.toggle_rect.size.x - 24.0)
                .max(12.0);
            draw.push(Draw2dCommand::text(
                Rect::new(
                    item_layout.row_rect.origin.x + 8.0,
                    item_layout.row_rect.origin.y + 6.0,
                    text_w,
                    16.0,
                ),
                &item.name,
                10.5,
                MacroBuilderColors::draw2d(if item.enabled {
                    colors.text_primary
                } else {
                    colors.text_disabled
                }),
            ));

            let meta = format!(
                "{} · {}",
                item.scope.label_zh(),
                format_step_count_zh(item.step_count)
            );
            draw.push(Draw2dCommand::text(
                Rect::new(
                    item_layout.row_rect.origin.x + 8.0,
                    item_layout.row_rect.origin.y + 24.0,
                    text_w,
                    14.0,
                ),
                &meta,
                9.0,
                MacroBuilderColors::draw2d(colors.text_secondary),
            ));

            let track_fill = if item.enabled {
                colors.status_success
            } else {
                colors.meter_track_bg
            };
            draw.push(Draw2dCommand::RoundedRect {
                rect: item_layout.toggle_rect,
                radii: [9.0; 4],
                fill: MacroBuilderColors::draw2d(track_fill),
                stroke: MacroBuilderColors::draw2d(colors.border_control),
                stroke_width: 0.8,
                opacity: 1.0,
            });
            let knob_size = (item_layout.toggle_rect.size.y - 4.0).max(6.0);
            let knob_x = if item.enabled {
                item_layout.toggle_rect.origin.x + item_layout.toggle_rect.size.x - knob_size - 2.0
            } else {
                item_layout.toggle_rect.origin.x + 2.0
            };
            draw.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    knob_x,
                    item_layout.toggle_rect.origin.y + 2.0,
                    knob_size,
                    knob_size,
                ),
                radii: [knob_size * 0.5; 4],
                fill: MacroBuilderColors::draw2d(colors.text_on_accent),
                stroke: MacroBuilderColors::draw2d(colors.border_subtle),
                stroke_width: 0.5,
                opacity: 1.0,
            });
        }
    }

    draw.len().saturating_sub(start_len)
}

fn push_step_list(
    draw: &mut Vec<Draw2dCommand>,
    layout: &MacroBuilderLayout,
    snapshot: &MacroBuilderViewSnapshot,
    colors: &MacroBuilderColors,
) -> usize {
    let start_len = draw.len();
    let pr = layout.steps_panel_rect;
    if pr.size.x <= 40.0 || pr.size.y <= 32.0 {
        return 0;
    }

    draw.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: MacroBuilderColors::draw2d(colors.panel_bg),
        stroke: MacroBuilderColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_title = format!("{}（{}）", COPY_STEPS_TITLE, format_step_count_zh(snapshot.steps.len()));
    draw.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + 12.0,
            pr.origin.y + 9.0,
            (pr.size.x - layout.add_step_rect.size.x - 32.0).max(20.0),
            18.0,
        ),
        &header_title,
        11.0,
        MacroBuilderColors::draw2d(colors.text_primary),
    ));

    if layout.add_step_rect.size.x > 24.0 && layout.add_step_rect.size.y > 12.0 {
        let add_fg = colors.best_readable_text_on(colors.accent_primary);
        draw.push(Draw2dCommand::RoundedRect {
            rect: layout.add_step_rect,
            radii: [5.0; 4],
            fill: MacroBuilderColors::draw2d(colors.accent_primary),
            stroke: MacroBuilderColors::draw2d(colors.focus_ring),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        draw.push(Draw2dCommand::text(
            Rect::new(
                layout.add_step_rect.origin.x + 8.0,
                layout.add_step_rect.origin.y + 4.0,
                (layout.add_step_rect.size.x - 16.0).max(8.0),
                (layout.add_step_rect.size.y - 8.0).max(8.0),
            ),
            COPY_ADD_STEP,
            9.5,
            MacroBuilderColors::draw2d(add_fg),
        ));
    }

    if snapshot.steps.is_empty() {
        draw.push(Draw2dCommand::text(
            Rect::new(
                pr.origin.x + 14.0,
                pr.origin.y + 48.0,
                (pr.size.x - 28.0).max(20.0),
                20.0,
            ),
            COPY_EMPTY_STEPS,
            10.5,
            MacroBuilderColors::draw2d(colors.text_secondary),
        ));
        return draw.len().saturating_sub(start_len);
    }

    let step_len = snapshot.steps.len();
    for card in &layout.step_cards {
        if let Some(step) = snapshot.steps.get(card.step_index) {
            let selected = snapshot.selected_step_index == Some(card.step_index);
            let card_fill = if selected {
                colors.selection_fill
            } else if step.has_warning {
                colors.status_warning_soft
            } else {
                colors.card_bg
            };
            let card_stroke = if selected {
                colors.selection_border
            } else if step.has_warning {
                colors.status_warning
            } else {
                colors.border_subtle
            };

            draw.push(Draw2dCommand::RoundedRect {
                rect: card.card_rect,
                radii: [7.0; 4],
                fill: MacroBuilderColors::draw2d(card_fill),
                stroke: MacroBuilderColors::draw2d(card_stroke),
                stroke_width: if selected { 1.5 } else { 1.0 },
                opacity: if step.enabled { 1.0 } else { 0.72 },
            });

            let badge_rect = Rect::new(card.card_rect.origin.x + 8.0, card.card_rect.origin.y + 10.0, 48.0, 20.0);
            draw.push(Draw2dCommand::RoundedRect {
                rect: badge_rect,
                radii: [4.0; 4],
                fill: MacroBuilderColors::draw2d(colors.accent_soft),
                stroke: MacroBuilderColors::draw2d(colors.border_control),
                stroke_width: 0.7,
                opacity: 1.0,
            });
            draw.push(Draw2dCommand::text(
                Rect::new(badge_rect.origin.x + 4.0, badge_rect.origin.y + 3.0, 40.0, 14.0),
                &format_step_index_zh(card.step_index),
                9.0,
                MacroBuilderColors::draw2d(colors.text_primary),
            ));

            let content_x = badge_rect.origin.x + badge_rect.size.x + 10.0;
            let content_w = (card.toggle_rect.origin.x - content_x - 10.0).max(20.0);

            draw.push(Draw2dCommand::text(
                Rect::new(content_x, card.card_rect.origin.y + 9.0, content_w, 18.0),
                &step.label,
                11.0,
                MacroBuilderColors::draw2d(if step.enabled {
                    colors.text_primary
                } else {
                    colors.text_disabled
                }),
            ));

            let detail = if step.continue_on_error {
                format!("{} · {} · {}", step.command_id, step.param_summary, COPY_CONTINUE_ON_ERROR)
            } else {
                format!("{} · {}", step.command_id, step.param_summary)
            };
            draw.push(Draw2dCommand::text(
                Rect::new(content_x, card.card_rect.origin.y + 31.0, content_w, 16.0),
                &detail,
                9.0,
                MacroBuilderColors::draw2d(colors.text_secondary),
            ));

            if step.has_warning {
                let warn_label = if step.warning_text.is_empty() {
                    COPY_WARNING_BADGE
                } else {
                    step.warning_text.as_str()
                };
                draw.push(Draw2dCommand::text(
                    Rect::new(
                        card.card_rect.origin.x + 8.0,
                        card.card_rect.origin.y + 42.0,
                        (content_x - card.card_rect.origin.x + content_w - 8.0).max(24.0),
                        14.0,
                    ),
                    warn_label,
                    8.5,
                    MacroBuilderColors::draw2d(colors.status_warning),
                ));
            }

            let toggle_fill = if step.enabled {
                colors.status_success_soft
            } else {
                colors.meter_track_bg
            };
            let toggle_stroke = if step.enabled {
                colors.status_success
            } else {
                colors.border_control
            };
            draw.push(Draw2dCommand::RoundedRect {
                rect: card.toggle_rect,
                radii: [5.0; 4],
                fill: MacroBuilderColors::draw2d(toggle_fill),
                stroke: MacroBuilderColors::draw2d(toggle_stroke),
                stroke_width: 0.9,
                opacity: 1.0,
            });
            draw.push(Draw2dCommand::text(
                Rect::new(
                    card.toggle_rect.origin.x + 4.0,
                    card.toggle_rect.origin.y + 4.0,
                    (card.toggle_rect.size.x - 8.0).max(8.0),
                    14.0,
                ),
                if step.enabled {
                    COPY_STEP_ENABLED
                } else {
                    COPY_STEP_DISABLED
                },
                9.0,
                MacroBuilderColors::draw2d(colors.text_primary),
            ));

            let can_up = card.step_index > 0;
            draw.push(Draw2dCommand::RoundedRect {
                rect: card.move_up_rect,
                radii: [4.0; 4],
                fill: MacroBuilderColors::draw2d(colors.overlay_bg),
                stroke: MacroBuilderColors::draw2d(colors.border_control),
                stroke_width: 0.8,
                opacity: if can_up { 1.0 } else { 0.45 },
            });
            draw.push(Draw2dCommand::text(
                Rect::new(
                    card.move_up_rect.origin.x + 4.0,
                    card.move_up_rect.origin.y + 4.0,
                    (card.move_up_rect.size.x - 8.0).max(8.0),
                    14.0,
                ),
                COPY_MOVE_UP,
                9.0,
                MacroBuilderColors::draw2d(if can_up {
                    colors.text_primary
                } else {
                    colors.text_disabled
                }),
            ));

            let can_down = card.step_index.saturating_add(1) < step_len;
            draw.push(Draw2dCommand::RoundedRect {
                rect: card.move_down_rect,
                radii: [4.0; 4],
                fill: MacroBuilderColors::draw2d(colors.overlay_bg),
                stroke: MacroBuilderColors::draw2d(colors.border_control),
                stroke_width: 0.8,
                opacity: if can_down { 1.0 } else { 0.45 },
            });
            draw.push(Draw2dCommand::text(
                Rect::new(
                    card.move_down_rect.origin.x + 4.0,
                    card.move_down_rect.origin.y + 4.0,
                    (card.move_down_rect.size.x - 8.0).max(8.0),
                    14.0,
                ),
                COPY_MOVE_DOWN,
                9.0,
                MacroBuilderColors::draw2d(if can_down {
                    colors.text_primary
                } else {
                    colors.text_disabled
                }),
            ));

            draw.push(Draw2dCommand::RoundedRect {
                rect: card.delete_rect,
                radii: [4.0; 4],
                fill: MacroBuilderColors::draw2d(colors.status_error_soft),
                stroke: MacroBuilderColors::draw2d(colors.status_error),
                stroke_width: 0.8,
                opacity: 1.0,
            });
            draw.push(Draw2dCommand::text(
                Rect::new(
                    card.delete_rect.origin.x + 4.0,
                    card.delete_rect.origin.y + 4.0,
                    (card.delete_rect.size.x - 8.0).max(8.0),
                    14.0,
                ),
                COPY_DELETE_STEP,
                9.0,
                MacroBuilderColors::draw2d(colors.text_primary),
            ));
        }
    }

    draw.len().saturating_sub(start_len)
}

fn push_status_bar(
    draw: &mut Vec<Draw2dCommand>,
    layout: &MacroBuilderLayout,
    snapshot: &MacroBuilderViewSnapshot,
    colors: &MacroBuilderColors,
) -> usize {
    let start_len = draw.len();
    let bar = layout.status_bar_rect;
    if bar.size.x <= 40.0 || bar.size.y <= 14.0 {
        return 0;
    }

    let warn_count = snapshot.total_warning_count();
    let bg = if warn_count > 0 {
        colors.status_warning_soft
    } else {
        colors.panel_bg
    };
    let stroke = if warn_count > 0 {
        colors.status_warning
    } else {
        colors.border_subtle
    };

    draw.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [6.0; 4],
        fill: MacroBuilderColors::draw2d(bg),
        stroke: MacroBuilderColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let guard_summary = format!("{}: {}", COPY_GUARDS_TITLE, format_guard_count_zh(snapshot.guards.len()));
    draw.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 12.0, bar.origin.y + 6.0, 140.0, 16.0),
        &guard_summary,
        9.5,
        MacroBuilderColors::draw2d(colors.text_secondary),
    ));

    let mut gx = bar.origin.x + 160.0;
    let max_guards = snapshot.guards.len().min(MAX_VISIBLE_GUARDS);
    let mut gi = 0usize;
    while gi < max_guards {
        if gx + 100.0 <= bar.origin.x + bar.size.x - 160.0 {
            let label = snapshot.guards[gi].label_zh();
            draw.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(gx, bar.origin.y + 4.0, 96.0, (bar.size.y - 8.0).max(12.0)),
                radii: [4.0; 4],
                fill: MacroBuilderColors::draw2d(colors.card_bg),
                stroke: MacroBuilderColors::draw2d(colors.border_control),
                stroke_width: 0.7,
                opacity: 1.0,
            });
            draw.push(Draw2dCommand::text(
                Rect::new(gx + 6.0, bar.origin.y + 6.0, 84.0, 14.0),
                &label,
                8.5,
                MacroBuilderColors::draw2d(colors.text_primary),
            ));
            gx += 102.0;
        }
        gi += 1;
    }

    let val_summary = format!(
        "{}: {}",
        COPY_VALIDATION_TITLE,
        format_validation_count_zh(warn_count)
    );
    draw.push(Draw2dCommand::text(
        Rect::new(
            bar.origin.x + bar.size.x - 150.0,
            bar.origin.y + 6.0,
            138.0,
            16.0,
        ),
        &val_summary,
        9.5,
        MacroBuilderColors::draw2d(if warn_count > 0 {
            colors.status_warning
        } else {
            colors.status_success
        }),
    ));

    draw.len().saturating_sub(start_len)
}

#[must_use]
pub fn render_macro_builder(
    draw: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    snapshot: &MacroBuilderViewSnapshot,
) -> (MacroBuilderLayout, MacroBuilderRenderReport) {
    let colors = MacroBuilderColors::for_theme(snapshot.theme_id);
    let layout = MacroBuilderLayout::compute(bounds, snapshot);
    let chrome_primitives = push_chrome(draw, &layout, snapshot, &colors);
    let sidebar_primitives = push_sidebar(draw, &layout, snapshot, &colors);
    let step_list_primitives = push_step_list(draw, &layout, snapshot, &colors);
    let status_primitives = push_status_bar(draw, &layout, snapshot, &colors);
    let total_primitives = chrome_primitives
        .saturating_add(sidebar_primitives)
        .saturating_add(step_list_primitives)
        .saturating_add(status_primitives);
    (
        layout,
        MacroBuilderRenderReport {
            chrome_primitives,
            sidebar_primitives,
            step_list_primitives,
            status_primitives,
            total_primitives,
        },
    )
}
