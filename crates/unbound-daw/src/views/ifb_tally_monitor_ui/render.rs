use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::ifb_tally_monitor_ui::copy::{
    COPY_EMPTY_CHANNELS, COPY_METRIC_ALERTS, COPY_METRIC_INTERRUPTS, COPY_METRIC_ON_AIR,
    COPY_NO_INTERRUPTER, COPY_SELECTED_TAG, lookup_copy,
};
use crate::views::ifb_tally_monitor_ui::state::{
    IfbMonitorCardVm, IfbTallyMonitorViewModel, IfbTallyRenderStats, TallyBadgeKind, clamp_unit,
    sanitize_extent,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const IFB_TALLY_UI_MAX_PRIMITIVES: usize = 950;
pub const INTERCOM_COMBINED_UI_MAX_PRIMITIVES: usize = 2400;

const MAX_RENDERED_CARDS: usize = 16;
const MIN_PANEL_WIDTH: f32 = 320.0;
const MIN_PANEL_HEIGHT: f32 = 240.0;
const DEFAULT_PANEL_WIDTH: f32 = 1280.0;
const DEFAULT_PANEL_HEIGHT: f32 = 760.0;
const OUTER_PAD: f32 = 12.0;
const HEADER_HEIGHT: f32 = 44.0;
const FOOTER_HEIGHT: f32 = 30.0;
const CARD_GAP: f32 = 8.0;
const CARD_RADIUS: f32 = 6.0;
const TRANSPARENT: Draw2dColor = Draw2dColor::Token(Token::NONE);

#[derive(Debug, Default, Clone)]
pub struct Draw2dScene {
    pub commands: Vec<Draw2dCommand>,
}

impl Draw2dScene {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    pub fn push(&mut self, command: Draw2dCommand) {
        self.commands.push(command);
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

#[derive(Clone, Copy)]
struct MonitorColorTokens {
    bg_surface: Draw2dColor,
    bg_header: Draw2dColor,
    bg_card: Draw2dColor,
    bg_meter_track: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_on_accent: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    border_focus: Draw2dColor,
    accent_primary: Draw2dColor,
    accent_soft: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_err: Draw2dColor,
    status_neutral_soft: Draw2dColor,
    border_width: f32,
    selected_border_width: f32,
}

impl MonitorColorTokens {
    fn from_theme(theme_id: DawThemeId, tokens: &StudioThemeTokens) -> Self {
        let resolved = StudioThemeTokens::for_theme(theme_id);
        let active_id = if tokens.id == resolved.id {
            tokens.id
        } else {
            resolved.id
        };
        let high_contrast = active_id.is_high_contrast();
        let border_width = if high_contrast { 1.8 } else { 1.0 };
        let selected_border_width = if high_contrast { 2.6 } else { 2.0 };
        Self {
            bg_surface: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            bg_header: Draw2dColor::Token(Token::HEADER_BG),
            bg_card: Draw2dColor::Token(Token::SURFACE_RAISED),
            bg_meter_track: Draw2dColor::Token(Token::SURFACE),
            text_primary: Draw2dColor::Token(Token::ON_SURFACE),
            text_secondary: Draw2dColor::Token(Token::SECONDARY),
            text_on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
            border_subtle: Draw2dColor::Token(Token::OUTLINE),
            border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
            border_focus: Draw2dColor::Token(Token::SELECTION),
            accent_primary: Draw2dColor::Token(Token::PRIMARY),
            accent_soft: Draw2dColor::Token(Token::PRIMARY_SOFT),
            status_ok: Draw2dColor::Token(Token::SUCCESS),
            status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
            status_warn: Draw2dColor::Token(Token::WARNING),
            status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
            status_err: Draw2dColor::Token(Token::ERROR),
            status_neutral_soft: Draw2dColor::Token(Token::SECONDARY_SOFT),
            border_width,
            selected_border_width,
        }
    }

    fn tally_colors(self, tally: TallyBadgeKind) -> (Draw2dColor, Draw2dColor, Draw2dColor) {
        match tally {
            TallyBadgeKind::OffAir => (
                self.status_neutral_soft,
                self.border_subtle,
                self.text_secondary,
            ),
            TallyBadgeKind::PreviewGreen => {
                (self.status_ok_soft, self.status_ok, self.text_primary)
            }
            TallyBadgeKind::OnAirRed => (self.status_err, self.status_err, self.text_on_accent),
            TallyBadgeKind::RehearsalAmber => {
                (self.status_warn_soft, self.status_warn, self.text_primary)
            }
        }
    }
}

fn push_rounded_rect(
    scene: &mut Draw2dScene,
    budget_left: &mut usize,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    if *budget_left == 0 {
        return;
    }
    scene.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
    *budget_left = budget_left.saturating_sub(1);
}

fn push_rect(
    scene: &mut Draw2dScene,
    budget_left: &mut usize,
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    if *budget_left == 0 {
        return;
    }
    scene.push(Draw2dCommand::Rect {
        rect,
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
    *budget_left = budget_left.saturating_sub(1);
}

fn push_text(
    scene: &mut Draw2dScene,
    budget_left: &mut usize,
    rect: Rect,
    content: impl Into<String>,
    font_size: f32,
    color: Draw2dColor,
) {
    if *budget_left == 0 {
        return;
    }
    scene.push(Draw2dCommand::text(rect, content, font_size, color));
    *budget_left = budget_left.saturating_sub(1);
}

fn render_header(
    scene: &mut Draw2dScene,
    budget_left: &mut usize,
    panel_w: f32,
    colors: MonitorColorTokens,
    vm: &IfbTallyMonitorViewModel,
) {
    let header_rect = Rect::new(
        OUTER_PAD,
        OUTER_PAD,
        panel_w - OUTER_PAD * 2.0,
        HEADER_HEIGHT,
    );
    push_rounded_rect(
        scene,
        budget_left,
        header_rect,
        CARD_RADIUS,
        colors.bg_header,
        colors.border_strong,
        colors.border_width,
    );

    let title_w = ((header_rect.w - 380.0).max(120.0)).min(header_rect.w * 0.45);
    push_text(
        scene,
        budget_left,
        Rect::new(header_rect.x + 12.0, header_rect.y + 6.0, title_w, 18.0),
        lookup_copy("panel_title"),
        13.0,
        colors.text_primary,
    );

    let show_label = if vm.show_name.is_empty() {
        lookup_copy("panel_title").to_string()
    } else {
        vm.show_name.clone()
    };
    push_text(
        scene,
        budget_left,
        Rect::new(header_rect.x + 12.0, header_rect.y + 24.0, title_w, 14.0),
        show_label,
        10.0,
        colors.text_secondary,
    );

    let chip_w = 104.0;
    let chip_h = 26.0;
    let chip_y = header_rect.y + (HEADER_HEIGHT - chip_h) * 0.5;
    let right_edge = header_rect.x + header_rect.w - 10.0;

    let metrics = [
        (
            COPY_METRIC_ALERTS,
            vm.alert_count,
            if vm.alert_count > 0 {
                colors.status_err
            } else {
                colors.status_ok_soft
            },
            if vm.alert_count > 0 {
                colors.text_on_accent
            } else {
                colors.text_primary
            },
        ),
        (
            COPY_METRIC_INTERRUPTS,
            vm.active_interrupt_count,
            colors.accent_soft,
            colors.text_primary,
        ),
        (
            COPY_METRIC_ON_AIR,
            vm.on_air_count,
            if vm.on_air_count > 0 {
                colors.status_warn_soft
            } else {
                colors.status_neutral_soft
            },
            colors.text_primary,
        ),
    ];

    for (idx, (label, count, fill, text_color)) in metrics.iter().enumerate() {
        let chip_x = right_edge - chip_w - (idx as f32) * (chip_w + 8.0);
        if chip_x < header_rect.x + title_w + 16.0 {
            continue;
        }
        push_rounded_rect(
            scene,
            budget_left,
            Rect::new(chip_x, chip_y, chip_w, chip_h),
            4.0,
            *fill,
            colors.border_subtle,
            colors.border_width,
        );
        push_text(
            scene,
            budget_left,
            Rect::new(chip_x + 6.0, chip_y + 5.0, chip_w - 12.0, 16.0),
            format!("{label}: {count}"),
            10.0,
            *text_color,
        );
    }
}

fn render_card(
    scene: &mut Draw2dScene,
    budget_left: &mut usize,
    rect: Rect,
    colors: MonitorColorTokens,
    card: &IfbMonitorCardVm,
    selected: bool,
) {
    let (tally_fill, tally_border, tally_text) = colors.tally_colors(card.tally);
    let card_border = if selected {
        colors.border_focus
    } else if card.tally == TallyBadgeKind::OnAirRed {
        colors.status_err
    } else {
        colors.border_subtle
    };
    let stroke_w = if selected {
        colors.selected_border_width
    } else {
        colors.border_width
    };

    push_rounded_rect(
        scene,
        budget_left,
        rect,
        CARD_RADIUS,
        colors.bg_card,
        card_border,
        stroke_w,
    );

    let bar_h = 3.0;
    push_rect(
        scene,
        budget_left,
        Rect::new(rect.x + 2.0, rect.y + 2.0, (rect.w - 4.0).max(4.0), bar_h),
        tally_border,
        TRANSPARENT,
        0.0,
    );

    let inner_x = rect.x + 8.0;
    let inner_w = (rect.w - 16.0).max(40.0);
    let badge_w = 88.0_f32.min(inner_w * 0.48);
    let name_w = (inner_w - badge_w - 6.0).max(32.0);

    let title_text = if selected {
        format!("{} · {}", card.talent_name, COPY_SELECTED_TAG)
    } else {
        card.talent_name.clone()
    };
    push_text(
        scene,
        budget_left,
        Rect::new(inner_x, rect.y + 9.0, name_w, 16.0),
        title_text,
        11.0,
        colors.text_primary,
    );

    push_rounded_rect(
        scene,
        budget_left,
        Rect::new(rect.x + rect.w - 8.0 - badge_w, rect.y + 8.0, badge_w, 18.0),
        4.0,
        tally_fill,
        tally_border,
        colors.border_width,
    );
    push_text(
        scene,
        budget_left,
        Rect::new(
            rect.x + rect.w - 4.0 - badge_w,
            rect.y + 10.0,
            (badge_w - 8.0).max(16.0),
            14.0,
        ),
        card.tally.label_zh(),
        9.0,
        tally_text,
    );

    push_text(
        scene,
        budget_left,
        Rect::new(inner_x, rect.y + 27.0, inner_w, 14.0),
        format!("{} · {}", card.studio_room, card.channel_id),
        9.5,
        colors.text_secondary,
    );

    let interrupter = card
        .active_interrupter_label
        .as_deref()
        .unwrap_or(COPY_NO_INTERRUPTER);
    push_text(
        scene,
        budget_left,
        Rect::new(inner_x, rect.y + 42.0, inner_w, 14.0),
        interrupter,
        9.5,
        if card.active_interrupter_label.is_some() {
            colors.accent_primary
        } else {
            colors.text_secondary
        },
    );

    let prog_level = clamp_unit(card.program_level_norm);
    let duck_level = clamp_unit(card.duck_reduction_norm);

    let meter_y = rect.y + 60.0;
    let meter_h = 8.0;
    push_text(
        scene,
        budget_left,
        Rect::new(inner_x, meter_y, inner_w, 12.0),
        lookup_copy("program_meter_label"),
        8.5,
        colors.text_secondary,
    );
    push_rounded_rect(
        scene,
        budget_left,
        Rect::new(inner_x, meter_y + 13.0, inner_w, meter_h),
        3.0,
        colors.bg_meter_track,
        colors.border_subtle,
        0.8,
    );
    if prog_level > 0.0 {
        let prog_fill = if prog_level > 0.85 {
            colors.status_err
        } else if prog_level > 0.65 {
            colors.status_warn
        } else {
            colors.status_ok
        };
        push_rect(
            scene,
            budget_left,
            Rect::new(
                inner_x + 1.0,
                meter_y + 14.0,
                ((inner_w - 2.0) * prog_level).max(2.0),
                meter_h - 2.0,
            ),
            prog_fill,
            TRANSPARENT,
            0.0,
        );
    }

    let duck_y = meter_y + 25.0;
    push_text(
        scene,
        budget_left,
        Rect::new(inner_x, duck_y, inner_w, 12.0),
        lookup_copy("duck_meter_label"),
        8.5,
        colors.text_secondary,
    );
    push_rounded_rect(
        scene,
        budget_left,
        Rect::new(inner_x, duck_y + 13.0, inner_w, meter_h),
        3.0,
        colors.bg_meter_track,
        colors.border_subtle,
        0.8,
    );
    if duck_level > 0.0 {
        push_rect(
            scene,
            budget_left,
            Rect::new(
                inner_x + 1.0,
                duck_y + 14.0,
                ((inner_w - 2.0) * duck_level).max(2.0),
                meter_h - 2.0,
            ),
            colors.status_warn,
            TRANSPARENT,
            0.0,
        );
    }

    let flag_y = (rect.y + rect.h - 24.0).max(duck_y + 24.0);
    let mut flag_x = inner_x;
    let flags = [
        (
            card.speaker_muted_by_tally,
            lookup_copy("badge_speaker_muted"),
            colors.status_warn_soft,
            colors.status_warn,
        ),
        (
            card.interlock_blocked,
            lookup_copy("badge_interlock_blocked"),
            colors.status_err,
            colors.status_err,
        ),
        (
            card.feedback_guard_active,
            lookup_copy("badge_feedback_guard"),
            colors.accent_soft,
            colors.accent_primary,
        ),
    ];

    for (active, label, fill, stroke) in flags {
        if !active {
            continue;
        }
        let pill_w = (inner_w * 0.31).clamp(48.0, 128.0);
        if flag_x + pill_w > inner_x + inner_w + 1.0 {
            break;
        }
        let text_color = if fill == colors.status_err {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        push_rounded_rect(
            scene,
            budget_left,
            Rect::new(flag_x, flag_y, pill_w, 16.0),
            3.0,
            fill,
            stroke,
            0.8,
        );
        push_text(
            scene,
            budget_left,
            Rect::new(flag_x + 4.0, flag_y + 2.0, (pill_w - 8.0).max(12.0), 12.0),
            label,
            8.0,
            text_color,
        );
        flag_x += pill_w + 4.0;
    }
}

fn render_footer(
    scene: &mut Draw2dScene,
    budget_left: &mut usize,
    panel_w: f32,
    panel_h: f32,
    colors: MonitorColorTokens,
    vm: &IfbTallyMonitorViewModel,
) {
    let footer_y = panel_h - OUTER_PAD - FOOTER_HEIGHT;
    let footer_rect = Rect::new(
        OUTER_PAD,
        footer_y,
        panel_w - OUTER_PAD * 2.0,
        FOOTER_HEIGHT,
    );
    let has_alert = vm.alert_count > 0
        || vm
            .cards
            .iter()
            .any(|card| card.interlock_blocked || card.feedback_guard_active);
    let status_fill = if has_alert {
        colors.status_warn_soft
    } else {
        colors.status_ok_soft
    };
    let status_border = if has_alert {
        colors.status_warn
    } else {
        colors.status_ok
    };
    let status_text = if has_alert {
        lookup_copy("status_alert")
    } else {
        lookup_copy("status_all_clear")
    };

    push_rounded_rect(
        scene,
        budget_left,
        footer_rect,
        CARD_RADIUS,
        status_fill,
        status_border,
        colors.border_width,
    );

    let btn_w = 112.0;
    let btn_h = 20.0;
    let btn_y = footer_rect.y + (FOOTER_HEIGHT - btn_h) * 0.5;
    let text_w = (footer_rect.w - btn_w * 2.0 - 36.0).max(80.0);

    push_text(
        scene,
        budget_left,
        Rect::new(footer_rect.x + 10.0, footer_rect.y + 7.0, text_w, 16.0),
        status_text,
        10.0,
        colors.text_primary,
    );

    let export_x = footer_rect.x + footer_rect.w - 8.0 - btn_w;
    let override_x = export_x - 8.0 - btn_w;
    if override_x > footer_rect.x + text_w + 12.0 {
        push_rounded_rect(
            scene,
            budget_left,
            Rect::new(override_x, btn_y, btn_w, btn_h),
            4.0,
            colors.status_err,
            colors.status_err,
            colors.border_width,
        );
        push_text(
            scene,
            budget_left,
            Rect::new(override_x + 6.0, btn_y + 3.0, btn_w - 12.0, 14.0),
            lookup_copy("action_emergency_override"),
            9.5,
            colors.text_on_accent,
        );

        push_rounded_rect(
            scene,
            budget_left,
            Rect::new(export_x, btn_y, btn_w, btn_h),
            4.0,
            colors.accent_soft,
            colors.accent_primary,
            colors.border_width,
        );
        push_text(
            scene,
            budget_left,
            Rect::new(export_x + 6.0, btn_y + 3.0, btn_w - 12.0, 14.0),
            lookup_copy("action_export_routing"),
            9.5,
            colors.text_primary,
        );
    }
}

pub fn render_ifb_tally_monitor_scene(
    scene: &mut Draw2dScene,
    width: f32,
    height: f32,
    theme_id: DawThemeId,
    tokens: &StudioThemeTokens,
    vm: &IfbTallyMonitorViewModel,
) -> IfbTallyRenderStats {
    let start_len = scene.len();
    let mut budget_left = IFB_TALLY_UI_MAX_PRIMITIVES;
    let panel_w = sanitize_extent(width, DEFAULT_PANEL_WIDTH).max(MIN_PANEL_WIDTH);
    let panel_h = sanitize_extent(height, DEFAULT_PANEL_HEIGHT).max(MIN_PANEL_HEIGHT);
    let colors = MonitorColorTokens::from_theme(theme_id, tokens);

    push_rounded_rect(
        scene,
        &mut budget_left,
        Rect::new(0.0, 0.0, panel_w, panel_h),
        CARD_RADIUS,
        colors.bg_surface,
        colors.border_subtle,
        colors.border_width,
    );

    render_header(scene, &mut budget_left, panel_w, colors, vm);

    let grid_x = OUTER_PAD;
    let grid_y = OUTER_PAD + HEADER_HEIGHT + CARD_GAP;
    let grid_w = (panel_w - OUTER_PAD * 2.0).max(MIN_PANEL_WIDTH - OUTER_PAD * 2.0);
    let grid_h = (panel_h - grid_y - FOOTER_HEIGHT - OUTER_PAD - CARD_GAP).max(120.0);

    let cards_to_render = vm.cards.len().min(MAX_RENDERED_CARDS);
    let mut rendered_cards = 0usize;

    if cards_to_render == 0 {
        push_rounded_rect(
            scene,
            &mut budget_left,
            Rect::new(grid_x, grid_y, grid_w, grid_h),
            CARD_RADIUS,
            colors.bg_card,
            colors.border_subtle,
            colors.border_width,
        );
        push_text(
            scene,
            &mut budget_left,
            Rect::new(
                grid_x + 16.0,
                grid_y + grid_h * 0.5 - 10.0,
                grid_w - 32.0,
                20.0,
            ),
            COPY_EMPTY_CHANNELS,
            12.0,
            colors.text_secondary,
        );
    } else {
        let cols = if grid_w >= 960.0 {
            4usize
        } else if grid_w >= 640.0 {
            2usize
        } else {
            1usize
        };
        let rows = cards_to_render.div_ceil(cols);
        let cell_w = (grid_w - CARD_GAP * (cols.saturating_sub(1) as f32)) / cols as f32;
        let cell_h = ((grid_h - CARD_GAP * (rows.saturating_sub(1) as f32)) / rows as f32)
            .clamp(128.0, 220.0);

        for (idx, card) in vm.cards.iter().take(cards_to_render).enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let cx = grid_x + (col as f32) * (cell_w + CARD_GAP);
            let cy = grid_y + (row as f32) * (cell_h + CARD_GAP);
            let selected = vm.selected_channel_id.as_deref() == Some(card.channel_id.as_str());
            render_card(
                scene,
                &mut budget_left,
                Rect::new(cx, cy, cell_w, cell_h),
                colors,
                card,
                selected,
            );
            rendered_cards = rendered_cards.saturating_add(1);
        }
    }

    render_footer(scene, &mut budget_left, panel_w, panel_h, colors, vm);

    let primitive_count = scene.len().saturating_sub(start_len);
    IfbTallyRenderStats {
        primitive_count,
        within_budget: primitive_count <= IFB_TALLY_UI_MAX_PRIMITIVES,
        rendered_cards,
    }
}
