pub mod copy;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::macro_builder_ui::copy::{
    COPY_BADGE_CONTINUE_ON_ERROR, COPY_BADGE_DISABLED, COPY_BADGE_ENABLED, COPY_BADGE_STEP_ERROR,
    COPY_BADGE_STOP_ON_ERROR, COPY_BTN_ADD_MACRO, COPY_BTN_ADD_STEP, COPY_BTN_DELETE_MACRO,
    COPY_BTN_DELETE_STEP, COPY_BTN_DRY_RUN, COPY_BTN_MOVE_DOWN, COPY_BTN_MOVE_UP,
    COPY_BTN_VALIDATE, COPY_DIGEST_MISSING, COPY_EMPTY_GUARDS, COPY_EMPTY_ISSUES,
    COPY_EMPTY_LIBRARY_HINT, COPY_EMPTY_LIBRARY_TITLE, COPY_EMPTY_SELECTION_HINT,
    COPY_EMPTY_SELECTION_TITLE, COPY_EMPTY_STEPS_HINT, COPY_EMPTY_STEPS_TITLE,
    COPY_GUARD_REQUIRES_SELECTION, COPY_GUARD_REQUIRES_STOPPED, COPY_NO_PARAMS,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SCOPE_ARRANGE, COPY_SCOPE_GLOBAL, COPY_SCOPE_MIXER,
    COPY_SCOPE_PIANO_ROLL, COPY_SCOPE_STUDIO, COPY_SCOPE_TRANSPORT, COPY_SECTION_DIGEST,
    COPY_SECTION_GUARDS, COPY_SECTION_INSPECTOR, COPY_SECTION_ISSUES, COPY_SECTION_MACRO_LIST,
    COPY_SECTION_STEPS, COPY_SEVERITY_ERROR, COPY_SEVERITY_OK, COPY_SEVERITY_WARNING,
    COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM,
    format_accessible_macro_row, format_accessible_step_action, format_footer_stats,
    format_guard_scope, format_guard_track_count, format_issue_count, format_issue_location,
    format_macro_count, format_param_entry, format_step_badge, format_step_count,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MACRO_BUILDER_MAX_PRIMITIVES: usize = 1150;
pub const MAX_VISIBLE_MACROS: usize = 8;
pub const MAX_VISIBLE_STEPS: usize = 8;
pub const MAX_VISIBLE_GUARDS: usize = 4;
pub const MAX_VISIBLE_ISSUES: usize = 4;
pub const MAX_VISIBLE_PARAMS_PER_STEP: usize = 3;
pub const DEFAULT_VIEWPORT_WIDTH: f32 = 1200.0;
pub const DEFAULT_VIEWPORT_HEIGHT: f32 = 760.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MacroBuilderScope {
    #[default]
    Global,
    Arrange,
    Mixer,
    PianoRoll,
    Transport,
    Studio,
}

impl MacroBuilderScope {
    #[must_use]
    pub const fn label(self) -> &'static str {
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
    pub fn display_label(self) -> String {
        match self {
            Self::RequiresSelection => COPY_GUARD_REQUIRES_SELECTION.to_string(),
            Self::RequiresStoppedTransport => COPY_GUARD_REQUIRES_STOPPED.to_string(),
            Self::RequiresTrackCountAtLeast(count) => format_guard_track_count(count),
            Self::RequiresScope(scope) => format_guard_scope(scope.label()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MacroValidationSeverity {
    #[default]
    Ok,
    Warning,
    Error,
}

impl MacroValidationSeverity {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ok => COPY_SEVERITY_OK,
            Self::Warning => COPY_SEVERITY_WARNING,
            Self::Error => COPY_SEVERITY_ERROR,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroValidationIssue {
    pub severity: MacroValidationSeverity,
    pub step_index: Option<usize>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroStepSnapshot {
    pub step_id: String,
    pub command_id: String,
    pub label: String,
    pub params: BTreeMap<String, String>,
    pub continue_on_error: bool,
    pub has_error: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroItemSnapshot {
    pub id: String,
    pub name: String,
    pub description: String,
    pub scope: MacroBuilderScope,
    pub enabled: bool,
    pub digest_hex: String,
    pub guards: Vec<MacroGuardBadge>,
    pub steps: Vec<MacroStepSnapshot>,
    pub issues: Vec<MacroValidationIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroBuilderViewSnapshot {
    pub macros: Vec<MacroItemSnapshot>,
    pub selected_macro_id: Option<String>,
    pub selected_step_index: Option<usize>,
    pub active_theme: DawThemeId,
    pub total_issue_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroBuilderAction {
    SelectMacro(String),
    SelectStep(usize),
    AddMacro,
    DeleteMacro(String),
    AddStep,
    MoveStepUp(usize),
    MoveStepDown(usize),
    DeleteStep(usize),
    ToggleMacroEnabled(String),
    ValidateLibrary,
    DryRunSelected,
    SwitchTheme(DawThemeId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBuilderHitRegion {
    pub rect: Rect,
    pub action: MacroBuilderAction,
    pub accessible_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroBuilderColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub track_accents: [Rgba8; 6],
}

impl MacroBuilderColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            track_accents: [
                tokens.tracks[0].accent_bar,
                tokens.tracks[1].accent_bar,
                tokens.tracks[2].accent_bar,
                tokens.tracks[3].accent_bar,
                tokens.tracks[4].accent_bar,
                tokens.tracks[5].accent_bar,
            ],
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
    pub const fn scope_accent(&self, scope: MacroBuilderScope) -> Rgba8 {
        match scope {
            MacroBuilderScope::Global => self.track_accents[0],
            MacroBuilderScope::Arrange => self.track_accents[1],
            MacroBuilderScope::Mixer => self.track_accents[2],
            MacroBuilderScope::PianoRoll => self.track_accents[3],
            MacroBuilderScope::Transport => self.track_accents[4],
            MacroBuilderScope::Studio => self.track_accents[5],
        }
    }

    #[must_use]
    pub const fn severity_color(&self, severity: MacroValidationSeverity) -> Rgba8 {
        match severity {
            MacroValidationSeverity::Ok => self.status_success,
            MacroValidationSeverity::Warning => self.status_warning,
            MacroValidationSeverity::Error => self.status_error,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MacroBuilderRenderOutput {
    pub commands: Vec<Draw2dCommand>,
    pub hit_regions: Vec<MacroBuilderHitRegion>,
    pub primitive_count: usize,
    pub macro_rows_drawn: usize,
    pub step_cards_drawn: usize,
    pub issue_badges_drawn: usize,
    pub truncated_by_budget: bool,
    pub theme_id: DawThemeId,
}

struct DrawEmitter {
    commands: Vec<Draw2dCommand>,
    hit_regions: Vec<MacroBuilderHitRegion>,
    truncated_by_budget: bool,
}

#[derive(Clone, Copy)]
struct ButtonStyle {
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
}

impl DrawEmitter {
    fn new() -> Self {
        Self {
            commands: Vec::with_capacity(256),
            hit_regions: Vec::with_capacity(64),
            truncated_by_budget: false,
        }
    }

    fn push(&mut self, cmd: Draw2dCommand) -> bool {
        if self.commands.len() < MACRO_BUILDER_MAX_PRIMITIVES {
            self.commands.push(cmd);
            true
        } else {
            self.truncated_by_budget = true;
            false
        }
    }

    fn push_rect(&mut self, rect: Rect, radius: f32, fill: Rgba8, stroke: Rgba8, width: f32) {
        self.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [radius; 4],
            fill: MacroBuilderColors::draw2d(fill),
            stroke: MacroBuilderColors::draw2d(stroke),
            stroke_width: width,
            opacity: 1.0,
        });
    }

    fn push_text(&mut self, rect: Rect, text: &str, font_size: f32, color: Rgba8) {
        self.push(Draw2dCommand::text(
            rect,
            text,
            font_size,
            MacroBuilderColors::draw2d(color),
        ));
    }

    fn push_pill(
        &mut self,
        rect: Rect,
        label: &str,
        fill: Rgba8,
        stroke: Rgba8,
        text_color: Rgba8,
        font_size: f32,
    ) {
        self.push_rect(rect, 5.0, fill, stroke, 1.0);
        let text_y = rect.origin.y + ((rect.size.y - font_size) * 0.42).max(2.0);
        let text_w = (rect.size.x - 10.0).max(12.0);
        self.push_text(
            Rect::new(rect.origin.x + 6.0, text_y, text_w, font_size + 5.0),
            label,
            font_size,
            text_color,
        );
    }

    fn push_button(
        &mut self,
        rect: Rect,
        label: &str,
        style: ButtonStyle,
        action: MacroBuilderAction,
        accessible_label: String,
    ) {
        self.push_pill(
            rect,
            label,
            style.fill,
            style.stroke,
            style.text_color,
            style.font_size,
        );
        self.hit_regions.push(MacroBuilderHitRegion {
            rect,
            action,
            accessible_label,
        });
    }
}

fn sanitize_viewport(viewport: Rect) -> Rect {
    let x = if viewport.origin.x.is_finite() {
        viewport.origin.x
    } else {
        0.0
    };
    let y = if viewport.origin.y.is_finite() {
        viewport.origin.y
    } else {
        0.0
    };
    let w = if viewport.size.x.is_finite() && viewport.size.x > 0.0 {
        viewport.size.x
    } else {
        DEFAULT_VIEWPORT_WIDTH
    };
    let h = if viewport.size.y.is_finite() && viewport.size.y > 0.0 {
        viewport.size.y
    } else {
        DEFAULT_VIEWPORT_HEIGHT
    };
    Rect::new(x, y, w.max(640.0), h.max(420.0))
}

fn theme_short_label(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

fn select_active_macro(snapshot: &MacroBuilderViewSnapshot) -> Option<&MacroItemSnapshot> {
    if let Some(selected_id) = snapshot.selected_macro_id.as_deref()
        && let Some(found) = snapshot.macros.iter().find(|item| item.id == selected_id)
    {
        return Some(found);
    }
    snapshot.macros.first()
}

fn summarize_params(params: &BTreeMap<String, String>) -> String {
    if params.is_empty() {
        return COPY_NO_PARAMS.to_string();
    }
    let mut parts = Vec::new();
    for (idx, (key, value)) in params.iter().enumerate() {
        if idx >= MAX_VISIBLE_PARAMS_PER_STEP {
            let remaining = params.len().saturating_sub(MAX_VISIBLE_PARAMS_PER_STEP);
            parts.push(format!("+{remaining}"));
            break;
        }
        parts.push(format_param_entry(key, value));
    }
    parts.join(" · ")
}

fn draw_header(
    emitter: &mut DrawEmitter,
    snapshot: &MacroBuilderViewSnapshot,
    colors: &MacroBuilderColors,
    rect: Rect,
) {
    emitter.push_rect(rect, 8.0, colors.panel_bg, colors.border_subtle, 1.0);
    emitter.push_text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 10.0, 260.0, 24.0),
        COPY_PANEL_TITLE,
        16.0,
        colors.text_primary,
    );
    emitter.push_text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 34.0, 340.0, 18.0),
        COPY_PANEL_SUBTITLE,
        11.0,
        colors.text_secondary,
    );

    let issue_color = if snapshot.total_issue_count > 0 {
        colors.status_warning
    } else {
        colors.status_success
    };
    let issue_rect = Rect::new(rect.origin.x + 370.0, rect.origin.y + 16.0, 96.0, 26.0);
    emitter.push_pill(
        issue_rect,
        &format_issue_count(snapshot.total_issue_count),
        colors.card_bg,
        issue_color,
        issue_color,
        11.0,
    );

    let mut cursor_x = rect.origin.x + rect.size.x - 16.0;
    let btn_y = rect.origin.y + 16.0;
    let dry_run_w = 104.0;
    cursor_x -= dry_run_w;
    emitter.push_button(
        Rect::new(cursor_x, btn_y, dry_run_w, 26.0),
        COPY_BTN_DRY_RUN,
        ButtonStyle {
            fill: colors.accent_primary,
            stroke: colors.accent_primary,
            text_color: colors.text_on_accent,
            font_size: 11.0,
        },
        MacroBuilderAction::DryRunSelected,
        COPY_BTN_DRY_RUN.to_string(),
    );

    let validate_w = 78.0;
    cursor_x -= validate_w + 8.0;
    emitter.push_button(
        Rect::new(cursor_x, btn_y, validate_w, 26.0),
        COPY_BTN_VALIDATE,
        ButtonStyle {
            fill: colors.card_bg,
            stroke: colors.control_border,
            text_color: colors.text_primary,
            font_size: 11.0,
        },
        MacroBuilderAction::ValidateLibrary,
        COPY_BTN_VALIDATE.to_string(),
    );

    cursor_x -= 14.0;
    for theme_id in DawThemeId::ALL.into_iter().rev() {
        let chip_w = 54.0;
        cursor_x -= chip_w + 4.0;
        if cursor_x < issue_rect.origin.x + issue_rect.size.x + 8.0 {
            break;
        }
        let active = theme_id == colors.theme_id;
        let fill = if active {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.selection_border
        } else {
            colors.border_subtle
        };
        let text_color = if active {
            colors.text_primary
        } else {
            colors.text_secondary
        };
        let label = theme_short_label(theme_id);
        emitter.push_button(
            Rect::new(cursor_x, btn_y, chip_w, 26.0),
            label,
            ButtonStyle {
                fill,
                stroke,
                text_color,
                font_size: 10.5,
            },
            MacroBuilderAction::SwitchTheme(theme_id),
            format!("切换主题：{label}"),
        );
    }
}

fn draw_macro_list_panel(
    emitter: &mut DrawEmitter,
    snapshot: &MacroBuilderViewSnapshot,
    selected_macro_id: Option<&str>,
    colors: &MacroBuilderColors,
    rect: Rect,
) -> usize {
    emitter.push_rect(rect, 8.0, colors.panel_bg, colors.border_subtle, 1.0);
    emitter.push_text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 12.0, 120.0, 20.0),
        COPY_SECTION_MACRO_LIST,
        13.0,
        colors.text_primary,
    );
    emitter.push_text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 32.0, 120.0, 16.0),
        &format_macro_count(snapshot.macros.len()),
        10.5,
        colors.text_secondary,
    );
    emitter.push_button(
        Rect::new(
            rect.origin.x + rect.size.x - 82.0,
            rect.origin.y + 12.0,
            70.0,
            24.0,
        ),
        COPY_BTN_ADD_MACRO,
        ButtonStyle {
            fill: colors.accent_soft,
            stroke: colors.accent_primary,
            text_color: colors.text_primary,
            font_size: 11.0,
        },
        MacroBuilderAction::AddMacro,
        COPY_BTN_ADD_MACRO.to_string(),
    );

    let list_top = rect.origin.y + 56.0;
    if snapshot.macros.is_empty() {
        let empty_rect = Rect::new(
            rect.origin.x + 12.0,
            list_top,
            (rect.size.x - 24.0).max(120.0),
            84.0,
        );
        emitter.push_rect(empty_rect, 6.0, colors.card_bg, colors.border_subtle, 1.0);
        emitter.push_text(
            Rect::new(
                empty_rect.origin.x + 12.0,
                empty_rect.origin.y + 18.0,
                empty_rect.size.x - 24.0,
                20.0,
            ),
            COPY_EMPTY_LIBRARY_TITLE,
            12.0,
            colors.text_primary,
        );
        emitter.push_text(
            Rect::new(
                empty_rect.origin.x + 12.0,
                empty_rect.origin.y + 44.0,
                empty_rect.size.x - 24.0,
                28.0,
            ),
            COPY_EMPTY_LIBRARY_HINT,
            10.5,
            colors.text_secondary,
        );
        return 0;
    }

    let mut drawn = 0usize;
    let row_h = 62.0;
    let gap = 8.0;
    for (idx, item) in snapshot.macros.iter().take(MAX_VISIBLE_MACROS).enumerate() {
        let row_y = list_top + idx as f32 * (row_h + gap);
        if row_y + row_h > rect.origin.y + rect.size.y - 10.0 {
            break;
        }
        let row_rect = Rect::new(
            rect.origin.x + 10.0,
            row_y,
            (rect.size.x - 20.0).max(120.0),
            row_h,
        );
        let is_selected = selected_macro_id == Some(item.id.as_str());
        let fill = if is_selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if !item.issues.is_empty() {
            colors.status_warning
        } else if is_selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };
        emitter.push_rect(row_rect, 6.0, fill, stroke, 1.0);
        emitter.hit_regions.push(MacroBuilderHitRegion {
            rect: row_rect,
            action: MacroBuilderAction::SelectMacro(item.id.clone()),
            accessible_label: format_accessible_macro_row(
                &item.name,
                item.steps.len(),
                item.enabled,
            ),
        });

        let scope_color = colors.scope_accent(item.scope);
        emitter.push_rect(
            Rect::new(
                row_rect.origin.x,
                row_rect.origin.y + 8.0,
                4.0,
                row_h - 16.0,
            ),
            2.0,
            scope_color,
            scope_color,
            0.0,
        );

        emitter.push_text(
            Rect::new(
                row_rect.origin.x + 12.0,
                row_rect.origin.y + 8.0,
                row_rect.size.x - 84.0,
                18.0,
            ),
            &item.name,
            12.0,
            colors.text_primary,
        );
        let state_label = if item.enabled {
            COPY_BADGE_ENABLED
        } else {
            COPY_BADGE_DISABLED
        };
        let state_color = if item.enabled {
            colors.status_success
        } else {
            colors.text_disabled
        };
        emitter.push_pill(
            Rect::new(
                row_rect.origin.x + row_rect.size.x - 62.0,
                row_rect.origin.y + 8.0,
                52.0,
                20.0,
            ),
            state_label,
            colors.panel_bg,
            state_color,
            state_color,
            9.5,
        );
        emitter.push_text(
            Rect::new(
                row_rect.origin.x + 12.0,
                row_rect.origin.y + 34.0,
                row_rect.size.x - 24.0,
                16.0,
            ),
            &format!(
                "{} · {}",
                item.scope.label(),
                format_step_count(item.steps.len())
            ),
            10.0,
            colors.text_secondary,
        );
        drawn += 1;
    }
    drawn
}

fn draw_steps_panel(
    emitter: &mut DrawEmitter,
    active_macro: Option<&MacroItemSnapshot>,
    selected_step_index: Option<usize>,
    colors: &MacroBuilderColors,
    rect: Rect,
) -> usize {
    emitter.push_rect(rect, 8.0, colors.panel_bg, colors.border_subtle, 1.0);
    emitter.push_text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 12.0, 220.0, 20.0),
        COPY_SECTION_STEPS,
        13.0,
        colors.text_primary,
    );

    let Some(item) = active_macro else {
        let empty_rect = Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 54.0,
            (rect.size.x - 28.0).max(160.0),
            92.0,
        );
        emitter.push_rect(empty_rect, 6.0, colors.card_bg, colors.border_subtle, 1.0);
        emitter.push_text(
            Rect::new(
                empty_rect.origin.x + 14.0,
                empty_rect.origin.y + 20.0,
                empty_rect.size.x - 28.0,
                20.0,
            ),
            COPY_EMPTY_SELECTION_TITLE,
            12.5,
            colors.text_primary,
        );
        emitter.push_text(
            Rect::new(
                empty_rect.origin.x + 14.0,
                empty_rect.origin.y + 46.0,
                empty_rect.size.x - 28.0,
                24.0,
            ),
            COPY_EMPTY_SELECTION_HINT,
            11.0,
            colors.text_secondary,
        );
        return 0;
    };

    emitter.push_text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 32.0,
            rect.size.x - 220.0,
            16.0,
        ),
        &format!("{} · {}", item.name, format_step_count(item.steps.len())),
        10.5,
        colors.text_secondary,
    );

    let add_w = 78.0;
    let del_w = 68.0;
    emitter.push_button(
        Rect::new(
            rect.origin.x + rect.size.x - 14.0 - add_w,
            rect.origin.y + 12.0,
            add_w,
            24.0,
        ),
        COPY_BTN_ADD_STEP,
        ButtonStyle {
            fill: colors.accent_soft,
            stroke: colors.accent_primary,
            text_color: colors.text_primary,
            font_size: 11.0,
        },
        MacroBuilderAction::AddStep,
        COPY_BTN_ADD_STEP.to_string(),
    );
    emitter.push_button(
        Rect::new(
            rect.origin.x + rect.size.x - 22.0 - add_w - del_w,
            rect.origin.y + 12.0,
            del_w,
            24.0,
        ),
        COPY_BTN_DELETE_MACRO,
        ButtonStyle {
            fill: colors.card_bg,
            stroke: colors.status_error,
            text_color: colors.status_error,
            font_size: 11.0,
        },
        MacroBuilderAction::DeleteMacro(item.id.clone()),
        COPY_BTN_DELETE_MACRO.to_string(),
    );

    let steps_top = rect.origin.y + 56.0;
    if item.steps.is_empty() {
        let empty_rect = Rect::new(
            rect.origin.x + 14.0,
            steps_top,
            (rect.size.x - 28.0).max(160.0),
            88.0,
        );
        emitter.push_rect(empty_rect, 6.0, colors.card_bg, colors.border_subtle, 1.0);
        emitter.push_text(
            Rect::new(
                empty_rect.origin.x + 14.0,
                empty_rect.origin.y + 20.0,
                empty_rect.size.x - 28.0,
                20.0,
            ),
            COPY_EMPTY_STEPS_TITLE,
            12.0,
            colors.text_primary,
        );
        emitter.push_text(
            Rect::new(
                empty_rect.origin.x + 14.0,
                empty_rect.origin.y + 46.0,
                empty_rect.size.x - 28.0,
                24.0,
            ),
            COPY_EMPTY_STEPS_HINT,
            11.0,
            colors.text_secondary,
        );
        return 0;
    }

    let mut drawn = 0usize;
    let card_h = 66.0;
    let gap = 8.0;
    for (idx, step) in item.steps.iter().take(MAX_VISIBLE_STEPS).enumerate() {
        let card_y = steps_top + idx as f32 * (card_h + gap);
        if card_y + card_h > rect.origin.y + rect.size.y - 10.0 {
            break;
        }
        let card_rect = Rect::new(
            rect.origin.x + 12.0,
            card_y,
            (rect.size.x - 24.0).max(200.0),
            card_h,
        );
        let is_selected = selected_step_index == Some(idx);
        let fill = if is_selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if step.has_error {
            colors.status_error
        } else if is_selected {
            colors.focus_ring
        } else {
            colors.border_subtle
        };
        emitter.push_rect(card_rect, 6.0, fill, stroke, 1.0);
        emitter.hit_regions.push(MacroBuilderHitRegion {
            rect: Rect::new(
                card_rect.origin.x,
                card_rect.origin.y,
                (card_rect.size.x - 166.0).max(80.0),
                card_rect.size.y,
            ),
            action: MacroBuilderAction::SelectStep(idx),
            accessible_label: format_accessible_step_action("选择", idx),
        });

        emitter.push_pill(
            Rect::new(
                card_rect.origin.x + 10.0,
                card_rect.origin.y + 10.0,
                42.0,
                22.0,
            ),
            &format_step_badge(idx),
            colors.lcd_bg,
            colors.lcd_border,
            colors.lcd_digits,
            10.5,
        );
        emitter.push_text(
            Rect::new(
                card_rect.origin.x + 60.0,
                card_rect.origin.y + 10.0,
                (card_rect.size.x - 240.0).max(80.0),
                18.0,
            ),
            &step.label,
            12.0,
            colors.text_primary,
        );
        emitter.push_text(
            Rect::new(
                card_rect.origin.x + 60.0,
                card_rect.origin.y + 34.0,
                (card_rect.size.x - 240.0).max(80.0),
                18.0,
            ),
            &format!("{} · {}", step.command_id, summarize_params(&step.params)),
            10.0,
            colors.text_secondary,
        );

        let err_mode_label = if step.has_error {
            COPY_BADGE_STEP_ERROR
        } else if step.continue_on_error {
            COPY_BADGE_CONTINUE_ON_ERROR
        } else {
            COPY_BADGE_STOP_ON_ERROR
        };
        let err_mode_color = if step.has_error {
            colors.status_error
        } else if step.continue_on_error {
            colors.status_warning
        } else {
            colors.text_secondary
        };
        emitter.push_pill(
            Rect::new(
                card_rect.origin.x + card_rect.size.x - 160.0,
                card_rect.origin.y + 36.0,
                72.0,
                20.0,
            ),
            err_mode_label,
            colors.panel_bg,
            err_mode_color,
            err_mode_color,
            9.5,
        );

        let btn_y = card_rect.origin.y + 8.0;
        let btn_w = 46.0;
        let up_x = card_rect.origin.x + card_rect.size.x - 156.0;
        emitter.push_button(
            Rect::new(up_x, btn_y, btn_w, 22.0),
            COPY_BTN_MOVE_UP,
            ButtonStyle {
                fill: colors.panel_bg,
                stroke: colors.control_border,
                text_color: colors.text_primary,
                font_size: 10.0,
            },
            MacroBuilderAction::MoveStepUp(idx),
            format_accessible_step_action(COPY_BTN_MOVE_UP, idx),
        );
        let down_x = up_x + btn_w + 4.0;
        emitter.push_button(
            Rect::new(down_x, btn_y, btn_w, 22.0),
            COPY_BTN_MOVE_DOWN,
            ButtonStyle {
                fill: colors.panel_bg,
                stroke: colors.control_border,
                text_color: colors.text_primary,
                font_size: 10.0,
            },
            MacroBuilderAction::MoveStepDown(idx),
            format_accessible_step_action(COPY_BTN_MOVE_DOWN, idx),
        );
        let del_x = down_x + btn_w + 4.0;
        emitter.push_button(
            Rect::new(del_x, btn_y, btn_w, 22.0),
            COPY_BTN_DELETE_STEP,
            ButtonStyle {
                fill: colors.panel_bg,
                stroke: colors.status_error,
                text_color: colors.status_error,
                font_size: 10.0,
            },
            MacroBuilderAction::DeleteStep(idx),
            format_accessible_step_action(COPY_BTN_DELETE_STEP, idx),
        );
        drawn += 1;
    }
    drawn
}

fn draw_inspector_panel(
    emitter: &mut DrawEmitter,
    active_macro: Option<&MacroItemSnapshot>,
    colors: &MacroBuilderColors,
    rect: Rect,
) -> usize {
    emitter.push_rect(rect, 8.0, colors.panel_bg, colors.border_subtle, 1.0);
    emitter.push_text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 12.0,
            rect.size.x - 24.0,
            20.0,
        ),
        COPY_SECTION_INSPECTOR,
        13.0,
        colors.text_primary,
    );

    let Some(item) = active_macro else {
        emitter.push_text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 44.0,
                rect.size.x - 24.0,
                20.0,
            ),
            COPY_EMPTY_SELECTION_TITLE,
            11.0,
            colors.text_secondary,
        );
        return 0;
    };

    let mut y = rect.origin.y + 42.0;
    emitter.push_text(
        Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 18.0),
        COPY_SECTION_GUARDS,
        11.5,
        colors.text_primary,
    );
    y += 22.0;
    if item.guards.is_empty() {
        emitter.push_pill(
            Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 24.0),
            COPY_EMPTY_GUARDS,
            colors.card_bg,
            colors.border_subtle,
            colors.text_secondary,
            10.0,
        );
        y += 34.0;
    } else {
        for guard in item.guards.iter().take(MAX_VISIBLE_GUARDS) {
            emitter.push_pill(
                Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 24.0),
                &guard.display_label(),
                colors.card_bg,
                colors.accent_primary,
                colors.text_primary,
                10.0,
            );
            y += 28.0;
        }
        y += 8.0;
    }

    emitter.push_text(
        Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 18.0),
        COPY_SECTION_DIGEST,
        11.5,
        colors.text_primary,
    );
    y += 22.0;
    let digest_text = if item.digest_hex.is_empty() {
        COPY_DIGEST_MISSING
    } else {
        item.digest_hex.as_str()
    };
    emitter.push_pill(
        Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 26.0),
        digest_text,
        colors.lcd_bg,
        colors.lcd_border,
        colors.lcd_digits,
        10.0,
    );
    y += 38.0;

    emitter.push_button(
        Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 26.0),
        if item.enabled {
            COPY_BADGE_ENABLED
        } else {
            COPY_BADGE_DISABLED
        },
        ButtonStyle {
            fill: if item.enabled {
                colors.accent_soft
            } else {
                colors.card_bg
            },
            stroke: if item.enabled {
                colors.status_success
            } else {
                colors.border_strong
            },
            text_color: colors.text_primary,
            font_size: 11.0,
        },
        MacroBuilderAction::ToggleMacroEnabled(item.id.clone()),
        format!("切换宏启用状态：{}", item.name),
    );
    y += 40.0;

    emitter.push_text(
        Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 18.0),
        COPY_SECTION_ISSUES,
        11.5,
        colors.text_primary,
    );
    y += 22.0;

    if item.issues.is_empty() {
        emitter.push_pill(
            Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 24.0),
            COPY_EMPTY_ISSUES,
            colors.card_bg,
            colors.status_success,
            colors.status_success,
            10.0,
        );
        return 0;
    }

    let mut issues_drawn = 0usize;
    for issue in item.issues.iter().take(MAX_VISIBLE_ISSUES) {
        let color = colors.severity_color(issue.severity);
        let box_rect = Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, 44.0);
        if box_rect.origin.y + box_rect.size.y > rect.origin.y + rect.size.y - 10.0 {
            break;
        }
        emitter.push_rect(box_rect, 6.0, colors.card_bg, color, 1.0);
        emitter.push_text(
            Rect::new(
                box_rect.origin.x + 8.0,
                box_rect.origin.y + 6.0,
                box_rect.size.x - 16.0,
                14.0,
            ),
            issue.severity.label(),
            10.0,
            color,
        );
        emitter.push_text(
            Rect::new(
                box_rect.origin.x + 8.0,
                box_rect.origin.y + 22.0,
                box_rect.size.x - 16.0,
                16.0,
            ),
            &format_issue_location(issue.step_index, &issue.message),
            9.5,
            colors.text_secondary,
        );
        y += 50.0;
        issues_drawn += 1;
    }
    issues_drawn
}

#[must_use]
pub fn render_macro_builder(
    snapshot: &MacroBuilderViewSnapshot,
    tokens: &StudioThemeTokens,
    viewport: Rect,
) -> MacroBuilderRenderOutput {
    let vp = sanitize_viewport(viewport);
    let colors = MacroBuilderColors::from_tokens(tokens);
    let mut emitter = DrawEmitter::new();

    emitter.push_rect(vp, 0.0, colors.canvas_bg, colors.canvas_bg, 0.0);

    let pad = 12.0;
    let header_h = 58.0;
    let footer_h = 28.0;
    let header_rect = Rect::new(
        vp.origin.x + pad,
        vp.origin.y + pad,
        vp.size.x - pad * 2.0,
        header_h,
    );
    draw_header(&mut emitter, snapshot, &colors, header_rect);

    let body_y = header_rect.origin.y + header_h + pad;
    let body_h = (vp.size.y - pad * 4.0 - header_h - footer_h).max(180.0);
    let inner_w = (vp.size.x - pad * 4.0).max(580.0);
    let left_w = (inner_w * 0.24).clamp(210.0, 290.0);
    let right_w = (inner_w * 0.25).clamp(210.0, 300.0);
    let center_w = (inner_w - left_w - right_w).max(260.0);

    let active_macro = select_active_macro(snapshot);
    let selected_id = active_macro.map(|item| item.id.as_str());

    let left_rect = Rect::new(vp.origin.x + pad, body_y, left_w, body_h);
    let center_rect = Rect::new(left_rect.origin.x + left_w + pad, body_y, center_w, body_h);
    let right_rect = Rect::new(
        center_rect.origin.x + center_w + pad,
        body_y,
        right_w,
        body_h,
    );

    let macro_rows_drawn =
        draw_macro_list_panel(&mut emitter, snapshot, selected_id, &colors, left_rect);
    let step_cards_drawn = draw_steps_panel(
        &mut emitter,
        active_macro,
        snapshot.selected_step_index,
        &colors,
        center_rect,
    );
    let issue_badges_drawn = draw_inspector_panel(&mut emitter, active_macro, &colors, right_rect);

    let footer_rect = Rect::new(
        vp.origin.x + pad,
        body_y + body_h + pad,
        vp.size.x - pad * 2.0,
        footer_h,
    );
    emitter.push_rect(footer_rect, 6.0, colors.overlay_bg, colors.divider, 1.0);
    let primitive_count = emitter.commands.len();
    emitter.push_text(
        Rect::new(
            footer_rect.origin.x + 12.0,
            footer_rect.origin.y + 6.0,
            footer_rect.size.x - 24.0,
            16.0,
        ),
        &format_footer_stats(
            primitive_count,
            MACRO_BUILDER_MAX_PRIMITIVES,
            macro_rows_drawn,
            step_cards_drawn,
            emitter.truncated_by_budget,
        ),
        10.0,
        colors.text_secondary,
    );

    let final_count = emitter.commands.len();
    MacroBuilderRenderOutput {
        commands: emitter.commands,
        hit_regions: emitter.hit_regions,
        primitive_count: final_count,
        macro_rows_drawn,
        step_cards_drawn,
        issue_badges_drawn,
        truncated_by_budget: emitter.truncated_by_budget,
        theme_id: tokens.id,
    }
}

#[must_use]
pub fn render_macro_builder_for_theme(
    snapshot: &MacroBuilderViewSnapshot,
    theme_id: DawThemeId,
    viewport: Rect,
) -> MacroBuilderRenderOutput {
    render_macro_builder(snapshot, StudioThemeTokens::for_theme(theme_id), viewport)
}

#[must_use]
pub fn hit_test_macro_builder(
    regions: &[MacroBuilderHitRegion],
    point: Vec2,
) -> Option<&MacroBuilderHitRegion> {
    regions
        .iter()
        .rev()
        .find(|region| rect_contains(region.rect, point))
}
