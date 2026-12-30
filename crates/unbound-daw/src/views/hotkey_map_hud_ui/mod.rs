pub mod copy;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::hotkey_map_hud_ui::copy::{
    COPY_ACTION_DUPLICATE_NOTES, COPY_ACTION_OPEN_HUD, COPY_ACTION_PLAY_PAUSE,
    COPY_ACTION_QUANTIZE_NOTES, COPY_ACTION_RUN_MACRO, COPY_ACTION_SAVE_PROJECT,
    COPY_ACTION_SPLIT_CLIP, COPY_ACTION_TOGGLE_LOOP, COPY_ACTION_TOGGLE_MUTE,
    COPY_ACTION_TOGGLE_SOLO, COPY_CONFLICT_NOTE_CRITICAL, COPY_CONFLICT_NOTE_WARNING,
    COPY_CONTEXT_ALL, COPY_EMPTY_BINDINGS, COPY_FOOTER_HINT, COPY_HUD_SUBTITLE, COPY_HUD_TITLE,
    COPY_SECTION_BINDINGS, COPY_SECTION_CONTEXTS, COPY_STATUS_ACTIVE_FILTER,
    COPY_STATUS_CONFLICT_ONLY, COPY_STATUS_SELECTED, conflict_severity_label,
    format_badge_with_count, format_conflict_lamp_text, format_footer_summary,
    hotkey_context_label,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub const MAX_CONTEXT_BADGES: usize = 6;
pub const MAX_VISIBLE_BINDINGS: usize = 10;
pub const MAX_KEYCAPS_PER_BINDING: usize = 4;
pub const HOTKEY_MAP_HUD_MAX_PRIMITIVES: usize = 360;

const fn hud_key(name: &str) -> u64 {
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

pub const KEY_HOTKEY_MAP_HUD_ROOT: u64 = hud_key("daw_hotkey_map_hud_root");
pub const KEY_HOTKEY_MAP_HUD_CANVAS: u64 = hud_key("daw_hotkey_map_hud_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyContext {
    Global,
    Arrangement,
    PianoRoll,
    Mixer,
    MacroScript,
}

impl HotkeyContext {
    pub const ALL: [Self; 5] = [
        Self::Global,
        Self::Arrangement,
        Self::PianoRoll,
        Self::Mixer,
        Self::MacroScript,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    None,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub id: u32,
    pub context: HotkeyContext,
    pub action_label: String,
    pub keycaps: Vec<String>,
    pub conflict: ConflictSeverity,
    pub conflict_note: Option<String>,
}

impl HotkeyBinding {
    #[must_use]
    pub fn new(
        id: u32,
        context: HotkeyContext,
        action_label: impl Into<String>,
        keycaps: Vec<String>,
        conflict: ConflictSeverity,
        conflict_note: Option<String>,
    ) -> Self {
        Self {
            id,
            context,
            action_label: action_label.into(),
            keycaps,
            conflict,
            conflict_note,
        }
    }

    #[must_use]
    pub fn is_conflicted(&self) -> bool {
        self.conflict != ConflictSeverity::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextGroupSummary {
    pub context: HotkeyContext,
    pub binding_count: usize,
    pub conflict_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyMapHudState {
    pub theme_id: DawThemeId,
    pub active_context: Option<HotkeyContext>,
    pub selected_index: usize,
    pub hovered_index: Option<usize>,
    pub show_conflicts_only: bool,
    pub bindings: Vec<HotkeyBinding>,
}

impl Default for HotkeyMapHudState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            active_context: None,
            selected_index: 0,
            hovered_index: None,
            show_conflicts_only: false,
            bindings: default_bindings(),
        }
    }
}

#[must_use]
pub fn default_bindings() -> Vec<HotkeyBinding> {
    vec![
        HotkeyBinding::new(
            1,
            HotkeyContext::Global,
            COPY_ACTION_PLAY_PAUSE,
            vec![String::from("Space")],
            ConflictSeverity::None,
            None,
        ),
        HotkeyBinding::new(
            2,
            HotkeyContext::Global,
            COPY_ACTION_SAVE_PROJECT,
            vec![String::from("Ctrl"), String::from("S")],
            ConflictSeverity::None,
            None,
        ),
        HotkeyBinding::new(
            3,
            HotkeyContext::Arrangement,
            COPY_ACTION_SPLIT_CLIP,
            vec![String::from("Ctrl"), String::from("E")],
            ConflictSeverity::Critical,
            Some(String::from(COPY_CONFLICT_NOTE_CRITICAL)),
        ),
        HotkeyBinding::new(
            4,
            HotkeyContext::Arrangement,
            COPY_ACTION_TOGGLE_LOOP,
            vec![String::from("L")],
            ConflictSeverity::None,
            None,
        ),
        HotkeyBinding::new(
            5,
            HotkeyContext::PianoRoll,
            COPY_ACTION_QUANTIZE_NOTES,
            vec![String::from("Q")],
            ConflictSeverity::None,
            None,
        ),
        HotkeyBinding::new(
            6,
            HotkeyContext::PianoRoll,
            COPY_ACTION_DUPLICATE_NOTES,
            vec![String::from("Ctrl"), String::from("D")],
            ConflictSeverity::Warning,
            Some(String::from(COPY_CONFLICT_NOTE_WARNING)),
        ),
        HotkeyBinding::new(
            7,
            HotkeyContext::Mixer,
            COPY_ACTION_TOGGLE_MUTE,
            vec![String::from("M")],
            ConflictSeverity::None,
            None,
        ),
        HotkeyBinding::new(
            8,
            HotkeyContext::Mixer,
            COPY_ACTION_TOGGLE_SOLO,
            vec![String::from("S")],
            ConflictSeverity::None,
            None,
        ),
        HotkeyBinding::new(
            9,
            HotkeyContext::MacroScript,
            COPY_ACTION_RUN_MACRO,
            vec![String::from("Ctrl"), String::from("Shift"), String::from("R")],
            ConflictSeverity::None,
            None,
        ),
        HotkeyBinding::new(
            10,
            HotkeyContext::MacroScript,
            COPY_ACTION_OPEN_HUD,
            vec![String::from("Ctrl"), String::from("/")],
            ConflictSeverity::None,
            None,
        ),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyMapHudAction {
    SetTheme(DawThemeId),
    SetContextFilter(Option<HotkeyContext>),
    ToggleConflictsOnly,
    SelectBinding(usize),
    HoverBinding(Option<usize>),
    CycleNextBinding,
    CyclePreviousBinding,
    SetBindings(Vec<HotkeyBinding>),
    ResetFilters,
}

#[must_use]
pub fn visible_bindings(state: &HotkeyMapHudState) -> Vec<&HotkeyBinding> {
    let mut out = Vec::with_capacity(state.bindings.len().min(MAX_VISIBLE_BINDINGS));
    for binding in &state.bindings {
        if let Some(ctx) = state.active_context {
            if binding.context != ctx {
                continue;
            }
        }
        if state.show_conflicts_only && !binding.is_conflicted() {
            continue;
        }
        out.push(binding);
    }
    out
}

#[must_use]
pub fn context_summaries(bindings: &[HotkeyBinding]) -> Vec<ContextGroupSummary> {
    let mut summaries = Vec::with_capacity(HotkeyContext::ALL.len());
    for context in HotkeyContext::ALL {
        let mut binding_count = 0usize;
        let mut conflict_count = 0usize;
        for binding in bindings {
            if binding.context == context {
                binding_count += 1;
                if binding.is_conflicted() {
                    conflict_count += 1;
                }
            }
        }
        summaries.push(ContextGroupSummary {
            context,
            binding_count,
            conflict_count,
        });
    }
    summaries
}

#[must_use]
pub fn highest_conflict(bindings: &[HotkeyBinding]) -> ConflictSeverity {
    let mut highest = ConflictSeverity::None;
    for binding in bindings {
        if binding.conflict > highest {
            highest = binding.conflict;
        }
    }
    highest
}

#[must_use]
pub fn count_conflicts(bindings: &[HotkeyBinding]) -> usize {
    let mut total = 0usize;
    for binding in bindings {
        if binding.is_conflicted() {
            total += 1;
        }
    }
    total
}

fn clamp_selection(state: &mut HotkeyMapHudState) {
    let count = visible_bindings(state).len();
    if count == 0 {
        state.selected_index = 0;
        state.hovered_index = None;
    } else if state.selected_index >= count {
        state.selected_index = count - 1;
    }
    if let Some(hovered) = state.hovered_index {
        if hovered >= count {
            state.hovered_index = None;
        }
    }
}

pub fn apply_hotkey_map_action(state: &mut HotkeyMapHudState, action: HotkeyMapHudAction) -> bool {
    match action {
        HotkeyMapHudAction::SetTheme(theme_id) => {
            if state.theme_id == theme_id {
                return false;
            }
            state.theme_id = theme_id;
            true
        }
        HotkeyMapHudAction::SetContextFilter(context) => {
            if state.active_context == context {
                return false;
            }
            state.active_context = context;
            clamp_selection(state);
            true
        }
        HotkeyMapHudAction::ToggleConflictsOnly => {
            state.show_conflicts_only = !state.show_conflicts_only;
            clamp_selection(state);
            true
        }
        HotkeyMapHudAction::SelectBinding(index) => {
            let count = visible_bindings(state).len();
            if count == 0 {
                return false;
            }
            let clamped = index.min(count - 1);
            if state.selected_index == clamped {
                return false;
            }
            state.selected_index = clamped;
            true
        }
        HotkeyMapHudAction::HoverBinding(hovered) => {
            let count = visible_bindings(state).len();
            let normalized = hovered.filter(|idx| *idx < count);
            if state.hovered_index == normalized {
                return false;
            }
            state.hovered_index = normalized;
            true
        }
        HotkeyMapHudAction::CycleNextBinding => {
            let count = visible_bindings(state).len();
            if count == 0 {
                return false;
            }
            state.selected_index = (state.selected_index + 1) % count;
            true
        }
        HotkeyMapHudAction::CyclePreviousBinding => {
            let count = visible_bindings(state).len();
            if count == 0 {
                return false;
            }
            state.selected_index = if state.selected_index == 0 {
                count - 1
            } else {
                state.selected_index - 1
            };
            true
        }
        HotkeyMapHudAction::SetBindings(bindings) => {
            state.bindings = bindings;
            clamp_selection(state);
            true
        }
        HotkeyMapHudAction::ResetFilters => {
            let changed = state.active_context.is_some()
                || state.show_conflicts_only
                || state.selected_index != 0
                || state.hovered_index.is_some();
            state.active_context = None;
            state.show_conflicts_only = false;
            state.selected_index = 0;
            state.hovered_index = None;
            changed
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyMapHudColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub card_overlay: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub status_collab_diff: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
}

impl HotkeyMapHudColors {
    #[must_use]
    pub const fn from_tokens(tokens: StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            card_overlay: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            status_collab_diff: tokens.status.collab_diff,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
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

    #[must_use]
    pub const fn context_accent(&self, context: HotkeyContext) -> Rgba8 {
        match context {
            HotkeyContext::Global => self.accent_primary,
            HotkeyContext::Arrangement => self.status_success,
            HotkeyContext::PianoRoll => self.status_collab_diff,
            HotkeyContext::Mixer => self.status_warning,
            HotkeyContext::MacroScript => self.focus_ring,
        }
    }

    #[must_use]
    pub const fn conflict_accent(&self, severity: ConflictSeverity) -> Rgba8 {
        match severity {
            ConflictSeverity::None => self.status_success,
            ConflictSeverity::Warning => self.status_warning,
            ConflictSeverity::Critical => self.status_error,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HotkeyMapHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub conflict_lamp_rect: Rect,
    pub context_strip_rect: Rect,
    pub bindings_rect: Rect,
    pub footer_rect: Rect,
}

impl HotkeyMapHudLayout {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let pad = 14.0_f32;
        let gap = 10.0_f32;
        let root_rect = Rect::new(
            bounds.origin.x,
            bounds.origin.y,
            bounds.size.x.max(360.0),
            bounds.size.y.max(280.0),
        );
        let inner_x = root_rect.origin.x + pad;
        let inner_w = (root_rect.size.x - pad * 2.0).max(320.0);

        let header_h = 52.0_f32;
        let header_rect = Rect::new(inner_x, root_rect.origin.y + pad, inner_w, header_h);

        let lamp_w = (inner_w * 0.34).clamp(170.0, 290.0);
        let conflict_lamp_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - lamp_w - 10.0,
            header_rect.origin.y + 10.0,
            lamp_w,
            32.0,
        );

        let context_h = 58.0_f32;
        let context_strip_rect = Rect::new(
            inner_x,
            header_rect.origin.y + header_rect.size.y + gap,
            inner_w,
            context_h,
        );

        let footer_h = 34.0_f32;
        let footer_rect = Rect::new(
            inner_x,
            root_rect.origin.y + root_rect.size.y - pad - footer_h,
            inner_w,
            footer_h,
        );

        let bindings_y = context_strip_rect.origin.y + context_strip_rect.size.y + gap;
        let bindings_h = (footer_rect.origin.y - gap - bindings_y).max(110.0);
        let bindings_rect = Rect::new(inner_x, bindings_y, inner_w, bindings_h);

        Self {
            root_rect,
            header_rect,
            conflict_lamp_rect,
            context_strip_rect,
            bindings_rect,
            footer_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HotkeyMapHudRenderStats {
    pub root_primitives: usize,
    pub header_primitives: usize,
    pub conflict_lamp_primitives: usize,
    pub context_badge_primitives: usize,
    pub binding_row_primitives: usize,
    pub keycap_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

pub struct HotkeyMapHudView;

impl HotkeyMapHudView {
    #[must_use]
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        bounds: Rect,
        tokens: StudioThemeTokens,
        state: &HotkeyMapHudState,
    ) -> HotkeyMapHudRenderStats {
        let start_total = cmds.len();
        let colors = HotkeyMapHudColors::from_tokens(tokens);
        let layout = HotkeyMapHudLayout::compute(bounds);

        let root_start = cmds.len();
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: HotkeyMapHudColors::draw2d(colors.canvas_bg),
            stroke: HotkeyMapHudColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let root_primitives = cmds.len().saturating_sub(root_start);

        let header_primitives =
            push_header_commands(layout.header_rect, &colors, cmds);
        let conflict_lamp_primitives =
            push_conflict_lamp_commands(&state.bindings, layout.conflict_lamp_rect, &colors, cmds);
        let context_badge_primitives =
            push_context_badges(state, layout.context_strip_rect, &colors, cmds);
        let (binding_row_primitives, keycap_primitives) =
            push_binding_rows(state, layout.bindings_rect, &colors, cmds);
        let footer_primitives =
            push_footer_commands(state, layout.footer_rect, &colors, cmds);

        let total_primitives = cmds.len().saturating_sub(start_total);

        HotkeyMapHudRenderStats {
            root_primitives,
            header_primitives,
            conflict_lamp_primitives,
            context_badge_primitives,
            binding_row_primitives,
            keycap_primitives,
            footer_primitives,
            total_primitives,
        }
    }
}

fn push_header_commands(
    rect: Rect,
    colors: &HotkeyMapHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HotkeyMapHudColors::draw2d(colors.panel_bg),
        stroke: HotkeyMapHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 18.0, rect.origin.y + 26.0),
        radius: 5.5,
        fill: HotkeyMapHudColors::draw2d(colors.accent_primary),
        stroke: HotkeyMapHudColors::draw2d(colors.accent_soft),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 32.0, rect.origin.y + 8.0, 260.0, 20.0),
        COPY_HUD_TITLE,
        14.0,
        HotkeyMapHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 32.0, rect.origin.y + 29.0, 380.0, 16.0),
        COPY_HUD_SUBTITLE,
        10.0,
        HotkeyMapHudColors::draw2d(colors.text_secondary),
    ));
    cmds.len().saturating_sub(start_len)
}

fn push_conflict_lamp_commands(
    bindings: &[HotkeyBinding],
    rect: Rect,
    colors: &HotkeyMapHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let severity = highest_conflict(bindings);
    let conflict_count = count_conflicts(bindings);
    let lamp_color = colors.conflict_accent(severity);
    let bg_color = match severity {
        ConflictSeverity::None => colors.card_bg,
        ConflictSeverity::Warning | ConflictSeverity::Critical => colors.lcd_bg,
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: HotkeyMapHudColors::draw2d(bg_color),
        stroke: HotkeyMapHudColors::draw2d(lamp_color),
        stroke_width: 1.25,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 16.0, rect.origin.y + rect.size.y * 0.5),
        radius: 5.0,
        fill: HotkeyMapHudColors::draw2d(lamp_color),
        stroke: HotkeyMapHudColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 28.0,
            rect.origin.y + 8.0,
            (rect.size.x - 36.0).max(80.0),
            16.0,
        ),
        format_conflict_lamp_text(severity, conflict_count),
        10.0,
        HotkeyMapHudColors::draw2d(lamp_color),
    ));
    cmds.len().saturating_sub(start_len)
}

fn push_context_badges(
    state: &HotkeyMapHudState,
    rect: Rect,
    colors: &HotkeyMapHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HotkeyMapHudColors::draw2d(colors.panel_bg),
        stroke: HotkeyMapHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 6.0, 140.0, 14.0),
        COPY_SECTION_CONTEXTS,
        9.5,
        HotkeyMapHudColors::draw2d(colors.text_secondary),
    ));
    if state.show_conflicts_only {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + rect.size.x - 160.0,
                rect.origin.y + 6.0,
                148.0,
                14.0,
            ),
            format!("{COPY_STATUS_ACTIVE_FILTER}：{COPY_STATUS_CONFLICT_ONLY}"),
            9.5,
            HotkeyMapHudColors::draw2d(colors.status_warning),
        ));
    }

    let summaries = context_summaries(&state.bindings);
    let badge_gap = 8.0_f32;
    let total_badges = MAX_CONTEXT_BADGES;
    let avail_w = (rect.size.x - 24.0 - badge_gap * (total_badges as f32 - 1.0)).max(240.0);
    let badge_w = avail_w / total_badges as f32;
    let badge_y = rect.origin.y + 24.0;
    let badge_h = 26.0_f32;

    let all_selected = state.active_context.is_none();
    let all_rect = Rect::new(rect.origin.x + 12.0, badge_y, badge_w, badge_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: all_rect,
        radii: [5.0; 4],
        fill: HotkeyMapHudColors::draw2d(if all_selected {
            colors.selection_fill
        } else {
            colors.card_bg
        }),
        stroke: HotkeyMapHudColors::draw2d(if all_selected {
            colors.selection_border
        } else {
            colors.border_subtle
        }),
        stroke_width: if all_selected { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(all_rect.origin.x + 8.0, all_rect.origin.y + 6.0, badge_w - 14.0, 14.0),
        format_badge_with_count(COPY_CONTEXT_ALL, state.bindings.len()),
        9.5,
        HotkeyMapHudColors::draw2d(if all_selected {
            colors.text_primary
        } else {
            colors.text_secondary
        }),
    ));

    for (idx, summary) in summaries.iter().enumerate() {
        let bx = rect.origin.x + 12.0 + (idx + 1) as f32 * (badge_w + badge_gap);
        let b_rect = Rect::new(bx, badge_y, badge_w, badge_h);
        let is_active = state.active_context == Some(summary.context);
        let accent = colors.context_accent(summary.context);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: b_rect,
            radii: [5.0; 4],
            fill: HotkeyMapHudColors::draw2d(if is_active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: HotkeyMapHudColors::draw2d(if is_active {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if is_active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(b_rect.origin.x + 10.0, b_rect.origin.y + badge_h * 0.5),
            radius: 3.5,
            fill: HotkeyMapHudColors::draw2d(if summary.conflict_count > 0 {
                colors.status_error
            } else {
                accent
            }),
            stroke: HotkeyMapHudColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(b_rect.origin.x + 18.0, b_rect.origin.y + 6.0, badge_w - 24.0, 14.0),
            format_badge_with_count(hotkey_context_label(summary.context), summary.binding_count),
            9.5,
            HotkeyMapHudColors::draw2d(if is_active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    cmds.len().saturating_sub(start_len)
}

fn push_binding_rows(
    state: &HotkeyMapHudState,
    rect: Rect,
    colors: &HotkeyMapHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> (usize, usize) {
    let start_len = cmds.len();
    let mut keycap_primitives = 0usize;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HotkeyMapHudColors::draw2d(colors.panel_bg),
        stroke: HotkeyMapHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 7.0, 180.0, 14.0),
        COPY_SECTION_BINDINGS,
        9.5,
        HotkeyMapHudColors::draw2d(colors.text_secondary),
    ));

    let items = visible_bindings(state);
    if items.is_empty() {
        let empty_rect = Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 28.0,
            (rect.size.x - 24.0).max(160.0),
            44.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_rect,
            radii: [6.0; 4],
            fill: HotkeyMapHudColors::draw2d(colors.card_bg),
            stroke: HotkeyMapHudColors::draw2d(colors.divider),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 14.0,
                empty_rect.origin.y + 14.0,
                (empty_rect.size.x - 28.0).max(120.0),
                16.0,
            ),
            COPY_EMPTY_BINDINGS,
            10.5,
            HotkeyMapHudColors::draw2d(colors.text_disabled),
        ));
        return (cmds.len().saturating_sub(start_len), 0);
    }

    let list_top = rect.origin.y + 26.0;
    let list_h = (rect.size.y - 34.0).max(60.0);
    let visible_count = items.len().min(MAX_VISIBLE_BINDINGS);
    let row_gap = 5.0_f32;
    let raw_row_h = (list_h - row_gap * (visible_count.saturating_sub(1) as f32)) / visible_count as f32;
    let row_h = raw_row_h.clamp(22.0, 34.0);

    for (idx, binding) in items.iter().take(MAX_VISIBLE_BINDINGS).enumerate() {
        let row_y = list_top + idx as f32 * (row_h + row_gap);
        if row_y + row_h > rect.origin.y + rect.size.y - 4.0 {
            break;
        }
        let row_rect = Rect::new(rect.origin.x + 12.0, row_y, (rect.size.x - 24.0).max(200.0), row_h);
        let is_selected = idx == state.selected_index;
        let is_hovered = state.hovered_index == Some(idx);
        let ctx_accent = colors.context_accent(binding.context);
        let conflict_accent = colors.conflict_accent(binding.conflict);

        let fill = if is_selected {
            colors.selection_fill
        } else if is_hovered {
            colors.card_overlay
        } else {
            colors.card_bg
        };
        let stroke = if binding.conflict == ConflictSeverity::Critical {
            colors.status_error
        } else if is_selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [5.0; 4],
            fill: HotkeyMapHudColors::draw2d(fill),
            stroke: HotkeyMapHudColors::draw2d(stroke),
            stroke_width: if is_selected || binding.conflict == ConflictSeverity::Critical {
                1.3
            } else {
                0.8
            },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                row_rect.origin.x + 4.0,
                row_rect.origin.y + 4.0,
                3.0,
                (row_rect.size.y - 8.0).max(10.0),
            ),
            fill: HotkeyMapHudColors::draw2d(ctx_accent),
            stroke: HotkeyMapHudColors::draw2d(ctx_accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let title_y = row_rect.origin.y + (row_h - 14.0).max(0.0) * 0.5;
        cmds.push(Draw2dCommand::text(
            Rect::new(row_rect.origin.x + 14.0, title_y, (row_rect.size.x * 0.34).max(110.0), 14.0),
            binding.action_label.clone(),
            10.0,
            HotkeyMapHudColors::draw2d(colors.text_primary),
        ));

        let ctx_x = row_rect.origin.x + row_rect.size.x * 0.36;
        let ctx_text = if is_selected {
            format!("{} · {COPY_STATUS_SELECTED}", hotkey_context_label(binding.context))
        } else {
            String::from(hotkey_context_label(binding.context))
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(ctx_x, title_y, (row_rect.size.x * 0.16).max(64.0), 14.0),
            ctx_text,
            9.0,
            HotkeyMapHudColors::draw2d(ctx_accent),
        ));

        let keycap_start = cmds.len();
        let mut kx = row_rect.origin.x + row_rect.size.x * 0.53;
        let keycap_h = (row_h - 8.0).clamp(15.0, 20.0);
        let keycap_y = row_rect.origin.y + (row_h - keycap_h) * 0.5;
        for cap in binding.keycaps.iter().take(MAX_KEYCAPS_PER_BINDING) {
            let cap_w = (cap.len() as f32 * 7.5 + 14.0).clamp(26.0, 62.0);
            let cap_rect = Rect::new(kx, keycap_y, cap_w, keycap_h);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: cap_rect,
                radii: [4.0; 4],
                fill: HotkeyMapHudColors::draw2d(colors.lcd_bg),
                stroke: HotkeyMapHudColors::draw2d(colors.lcd_border),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(cap_rect.origin.x + 5.0, cap_rect.origin.y + 2.5, cap_w - 8.0, keycap_h - 4.0),
                cap.clone(),
                9.0,
                HotkeyMapHudColors::draw2d(colors.lcd_digits),
            ));
            kx += cap_w + 5.0;
        }
        keycap_primitives += cmds.len().saturating_sub(keycap_start);

        let lamp_x = row_rect.origin.x + row_rect.size.x - 86.0;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lamp_x, row_rect.origin.y + row_h * 0.5),
            radius: 4.0,
            fill: HotkeyMapHudColors::draw2d(conflict_accent),
            stroke: HotkeyMapHudColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lamp_x + 9.0, title_y, 72.0, 14.0),
            conflict_severity_label(binding.conflict),
            9.0,
            HotkeyMapHudColors::draw2d(conflict_accent),
        ));
    }

    (cmds.len().saturating_sub(start_len), keycap_primitives)
}

fn push_footer_commands(
    state: &HotkeyMapHudState,
    rect: Rect,
    colors: &HotkeyMapHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: HotkeyMapHudColors::draw2d(colors.panel_bg),
        stroke: HotkeyMapHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let vis_count = visible_bindings(state).len();
    let total_count = state.bindings.len();
    let conflict_count = count_conflicts(&state.bindings);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 10.0,
            (rect.size.x * 0.44).max(120.0),
            15.0,
        ),
        format_footer_summary(vis_count, total_count, conflict_count),
        9.5,
        HotkeyMapHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x * 0.46,
            rect.origin.y + 10.0,
            (rect.size.x * 0.54 - 12.0).max(120.0),
            15.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        HotkeyMapHudColors::draw2d(colors.text_secondary),
    ));
    cmds.len().saturating_sub(start_len)
}

#[must_use]
pub fn build_hotkey_map_hud_commands(
    state: &HotkeyMapHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(140);
    let _stats = HotkeyMapHudView::render_with_stats(
        &mut cmds,
        Rect::new(0.0, 0.0, viewport_size.x.max(360.0), viewport_size.y.max(280.0)),
        StudioThemeTokens::for_theme(theme_id),
        state,
    );
    cmds
}
