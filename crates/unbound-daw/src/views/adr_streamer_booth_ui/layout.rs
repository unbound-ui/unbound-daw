use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::adr_streamer_booth_ui::copy::{
    COPY_BTN_ARM_OFF, COPY_BTN_ARM_ON, COPY_BTN_CIRCLE_OFF, COPY_BTN_CIRCLE_ON, COPY_BTN_NEXT_CUE,
    COPY_BTN_PREV_CUE, COPY_BTN_TEST_BEEP, COPY_EMPTY_DIALOGUE, COPY_FOOTER_HINT,
    COPY_LABEL_CHARACTER, COPY_LABEL_CUE_CODE, COPY_LABEL_LIP_SYNC, COPY_LABEL_PROGRESS,
    COPY_LABEL_RATING, COPY_LABEL_TAKE_NUM, COPY_LABEL_TIMECODE, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_SECTION_BEEPS, COPY_SECTION_STREAMER, COPY_SECTION_TAKE_RATING,
    COPY_SECTION_TELEPROMPTER, COPY_STATUS_ARMED, COPY_STATUS_CIRCLE_OFF, COPY_STATUS_CIRCLE_ON,
    COPY_STATUS_DISARMED, beep_lamp_label_zh, beep_status_label_zh, format_lip_sync_offset_zh,
    format_progress_percent_zh, format_rating_label_zh, format_take_label_zh,
    lip_sync_status_label_zh,
};
use crate::views::adr_streamer_booth_ui::state::{
    ADR_STREAMER_PRIMITIVE_BUDGET, AdrBoothAction, AdrBoothState, AdrBoothTheme,
    AdrBoothThemeColors, AdrDrawPrimitiveBudgetReport, AdrStreamerSnapshot, MAX_BEEP_INDEX,
    MAX_TAKE_RATING, STREAMER_TICK_COUNT, clamped_beep_index, clamped_progress,
    clamped_rating_from_snapshot, truncated_dialogue_line,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdrBoothLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub pad: f32,
    pub header_rect: Rect,
    pub streamer_card: Rect,
    pub streamer_track: Rect,
    pub beep_card: Rect,
    pub teleprompter_card: Rect,
    pub take_card: Rect,
    pub action_bar: Rect,
    pub footer_y: f32,
    pub btn_arm: Rect,
    pub btn_circle: Rect,
    pub btn_prev: Rect,
    pub btn_next: Rect,
    pub btn_beep: Rect,
}

impl AdrBoothLayoutMetrics {
    #[must_use]
    pub fn from_viewport(viewport_w: u32, viewport_h: u32) -> Self {
        let w = (viewport_w.max(640)) as f32;
        let h = (viewport_h.max(480)) as f32;
        let pad = (w * 0.016).clamp(12.0, 28.0);
        let gap = (h * 0.016).clamp(10.0, 18.0);
        let inner_w = (w - pad * 2.0).max(600.0);

        let header_h = (h * 0.10).clamp(52.0, 82.0);
        let header_rect = Rect::new(pad, pad, inner_w, header_h);

        let streamer_y = header_rect.origin.y + header_rect.size.y + gap;
        let streamer_h = (h * 0.16).clamp(76.0, 140.0);
        let streamer_card = Rect::new(pad, streamer_y, inner_w, streamer_h);
        let streamer_track = Rect::new(
            streamer_card.origin.x + 18.0,
            streamer_card.origin.y + streamer_h * 0.48,
            (streamer_card.size.x - 36.0).max(200.0),
            (streamer_h * 0.28).clamp(18.0, 38.0),
        );

        let mid_y = streamer_card.origin.y + streamer_card.size.y + gap;
        let footer_h = 26.0;
        let action_h = (h * 0.09).clamp(44.0, 62.0);
        let take_h = (h * 0.16).clamp(84.0, 132.0);
        let mid_h = (h - mid_y - gap * 3.0 - take_h - action_h - footer_h - pad).max(120.0);

        let beep_w = (inner_w * 0.30).clamp(200.0, 420.0);
        let beep_card = Rect::new(pad, mid_y, beep_w, mid_h);
        let tele_x = beep_card.origin.x + beep_card.size.x + gap;
        let tele_w = (inner_w - beep_card.size.x - gap).max(320.0);
        let teleprompter_card = Rect::new(tele_x, mid_y, tele_w, mid_h);

        let take_y = mid_y + mid_h + gap;
        let take_card = Rect::new(pad, take_y, inner_w, take_h);

        let action_y = take_y + take_h + gap;
        let action_bar = Rect::new(pad, action_y, inner_w, action_h);

        let btn_gap = 10.0;
        let btn_w = ((inner_w - btn_gap * 4.0) / 5.0).max(96.0);
        let btn_h = (action_h - 12.0).max(30.0);
        let btn_y = action_y + 6.0;

        let btn_prev = Rect::new(pad, btn_y, btn_w, btn_h);
        let btn_next = Rect::new(btn_prev.origin.x + btn_w + btn_gap, btn_y, btn_w, btn_h);
        let btn_beep = Rect::new(btn_next.origin.x + btn_w + btn_gap, btn_y, btn_w, btn_h);
        let btn_circle = Rect::new(btn_beep.origin.x + btn_w + btn_gap, btn_y, btn_w, btn_h);
        let btn_arm = Rect::new(btn_circle.origin.x + btn_w + btn_gap, btn_y, btn_w, btn_h);

        let footer_y = action_y + action_h + 6.0;

        Self {
            width: w,
            height: h,
            pad,
            header_rect,
            streamer_card,
            streamer_track,
            beep_card,
            teleprompter_card,
            take_card,
            action_bar,
            footer_y,
            btn_arm,
            btn_circle,
            btn_prev,
            btn_next,
            btn_beep,
        }
    }

    #[must_use]
    pub fn beep_lamp_center(&self, index_1_based: u8) -> (Vec2, f32) {
        let idx = index_1_based.clamp(1, MAX_BEEP_INDEX) as usize;
        let content_top = self.beep_card.origin.y + 42.0;
        let content_h = (self.beep_card.size.y - 76.0).max(60.0);
        let slot_w = self.beep_card.size.x / 3.0;
        let cx = self.beep_card.origin.x + slot_w * ((idx as f32) - 0.5);
        let cy = content_top + content_h * 0.45;
        let radius = (slot_w.min(content_h) * 0.30).clamp(14.0, 42.0);
        (Vec2::new(cx, cy), radius)
    }

    #[must_use]
    pub fn rating_star_rect(&self, star_index_0_based: usize) -> Rect {
        let clamped = star_index_0_based.min((MAX_TAKE_RATING as usize).saturating_sub(1));
        let star_size = 24.0_f32;
        let gap = 8.0_f32;
        let start_x = self.take_card.origin.x + 18.0;
        let y = self.take_card.origin.y + self.take_card.size.y * 0.52;
        Rect::new(start_x + (clamped as f32) * (star_size + gap), y, star_size, star_size)
    }
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_booth_action(
    metrics: &AdrBoothLayoutMetrics,
    x: f32,
    y: f32,
) -> Option<AdrBoothAction> {
    if rect_contains(metrics.btn_prev, x, y) {
        Some(AdrBoothAction::PrevCue)
    } else if rect_contains(metrics.btn_next, x, y) {
        Some(AdrBoothAction::NextCue)
    } else if rect_contains(metrics.btn_beep, x, y) {
        Some(AdrBoothAction::TriggerTestBeep)
    } else if rect_contains(metrics.btn_circle, x, y) {
        Some(AdrBoothAction::ToggleCircleTake)
    } else if rect_contains(metrics.btn_arm, x, y) {
        Some(AdrBoothAction::ArmRecordToggle)
    } else {
        None
    }
}

fn push_action_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_fill: unbound_ui::widgets::Draw2dColor,
    active_border: unbound_ui::widgets::Draw2dColor,
    colors: &AdrBoothThemeColors,
) {
    let fill = if active {
        active_fill
    } else {
        AdrBoothThemeColors::draw2d(colors.overlay_bg)
    };
    let stroke = if active {
        active_border
    } else {
        AdrBoothThemeColors::draw2d(colors.control_border)
    };
    let text_color = if active {
        AdrBoothThemeColors::draw2d(colors.text_on_accent)
    } else {
        AdrBoothThemeColors::draw2d(colors.text_primary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill,
        stroke,
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - 16.0) * 0.5,
            (rect.size.x - 16.0).max(20.0),
            16.0,
        ),
        label.to_string(),
        12.5,
        text_color,
    ));
}

#[must_use]
pub fn build_streamer_draw_commands(
    snapshot: &AdrStreamerSnapshot,
    theme: AdrBoothTheme,
    take_rating: u8,
    viewport_w: u32,
    viewport_h: u32,
) -> Vec<Draw2dCommand> {
    let metrics = AdrBoothLayoutMetrics::from_viewport(viewport_w, viewport_h);
    let colors = AdrBoothThemeColors::for_booth_theme(theme);
    let transparent = AdrBoothThemeColors::transparent();
    let progress = clamped_progress(snapshot.progress_0_to_1);
    let beep_index = clamped_beep_index(snapshot.active_beep_index);
    let rating = take_rating.min(MAX_TAKE_RATING);
    let mut cmds = Vec::with_capacity(96);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [0.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.canvas_bg),
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.header_rect,
        radii: [8.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.panel_bg),
        stroke: AdrBoothThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 16.0,
            metrics.header_rect.origin.y + 10.0,
            metrics.header_rect.size.x * 0.55,
            22.0,
        ),
        COPY_PANEL_TITLE.to_string(),
        16.0,
        AdrBoothThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 16.0,
            metrics.header_rect.origin.y + 34.0,
            metrics.header_rect.size.x * 0.60,
            16.0,
        ),
        COPY_PANEL_SUBTITLE.to_string(),
        11.5,
        AdrBoothThemeColors::draw2d(colors.text_secondary),
    ));

    let tc_w = 210.0_f32.min(metrics.header_rect.size.x * 0.30);
    let tc_rect = Rect::new(
        metrics.header_rect.origin.x + metrics.header_rect.size.x - tc_w - 14.0,
        metrics.header_rect.origin.y + 10.0,
        tc_w,
        (metrics.header_rect.size.y - 20.0).max(28.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tc_rect,
        radii: [6.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.lcd_bg),
        stroke: AdrBoothThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(tc_rect.origin.x + 10.0, tc_rect.origin.y + 4.0, tc_rect.size.x - 20.0, 12.0),
        COPY_LABEL_TIMECODE.to_string(),
        9.5,
        AdrBoothThemeColors::draw2d(colors.lcd_label),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tc_rect.origin.x + 10.0,
            tc_rect.origin.y + 18.0,
            tc_rect.size.x - 20.0,
            18.0,
        ),
        snapshot.timecode_display.clone(),
        14.0,
        AdrBoothThemeColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.streamer_card,
        radii: [8.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.card_bg),
        stroke: AdrBoothThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.streamer_card.origin.x + 18.0,
            metrics.streamer_card.origin.y + 12.0,
            240.0,
            18.0,
        ),
        format!(
            "{COPY_SECTION_STREAMER} · {COPY_LABEL_PROGRESS} {}",
            format_progress_percent_zh(progress)
        ),
        12.5,
        AdrBoothThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.streamer_track,
        radii: [8.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.meter_track),
        stroke: AdrBoothThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_w = (metrics.streamer_track.size.x * progress).max(0.0);
    if fill_w > 1.0 {
        let sweep_color = if progress >= 0.90 {
            colors.status_error
        } else if progress >= 0.66 {
            colors.status_warning
        } else {
            colors.accent_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                metrics.streamer_track.origin.x,
                metrics.streamer_track.origin.y,
                fill_w,
                metrics.streamer_track.size.y,
            ),
            radii: [8.0; 4],
            fill: AdrBoothThemeColors::draw2d(sweep_color),
            stroke: transparent,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    for tick in 1..STREAMER_TICK_COUNT {
        let frac = (tick as f32) / (STREAMER_TICK_COUNT as f32);
        let tx = metrics.streamer_track.origin.x + metrics.streamer_track.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tx, metrics.streamer_track.origin.y + 3.0),
            end: Vec2::new(
                tx,
                metrics.streamer_track.origin.y + metrics.streamer_track.size.y - 3.0,
            ),
            color: AdrBoothThemeColors::draw2d(colors.border_subtle),
            width: if tick % 4 == 0 { 1.8 } else { 1.0 },
            opacity: 0.70,
        });
    }
    let wipe_x = metrics.streamer_track.origin.x + metrics.streamer_track.size.x * progress;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(wipe_x, metrics.streamer_track.origin.y - 6.0),
        end: Vec2::new(
            wipe_x,
            metrics.streamer_track.origin.y + metrics.streamer_track.size.y + 6.0,
        ),
        color: AdrBoothThemeColors::draw2d(colors.lcd_glow),
        width: 3.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.beep_card,
        radii: [8.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.card_bg),
        stroke: AdrBoothThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.beep_card.origin.x + 14.0,
            metrics.beep_card.origin.y + 12.0,
            metrics.beep_card.size.x - 28.0,
            18.0,
        ),
        format!("{COPY_SECTION_BEEPS} · {}", beep_status_label_zh(beep_index)),
        12.5,
        AdrBoothThemeColors::draw2d(colors.text_primary),
    ));
    for idx in 1..=MAX_BEEP_INDEX {
        let (center, radius) = metrics.beep_lamp_center(idx);
        let is_lit = beep_index >= idx;
        let lamp_fill = if is_lit {
            if idx == MAX_BEEP_INDEX {
                colors.status_error
            } else {
                colors.status_warning
            }
        } else {
            colors.meter_track
        };
        let lamp_stroke = if is_lit {
            colors.focus_ring
        } else {
            colors.border_strong
        };
        cmds.push(Draw2dCommand::Circle {
            center,
            radius,
            fill: AdrBoothThemeColors::draw2d(lamp_fill),
            stroke: AdrBoothThemeColors::draw2d(lamp_stroke),
            stroke_width: if is_lit { 2.4 } else { 1.2 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(center.x - 28.0, center.y + radius + 8.0, 56.0, 14.0),
            beep_lamp_label_zh(idx).to_string(),
            10.5,
            AdrBoothThemeColors::draw2d(if is_lit {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.teleprompter_card,
        radii: [8.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.card_bg),
        stroke: AdrBoothThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.teleprompter_card.origin.x + 18.0,
            metrics.teleprompter_card.origin.y + 12.0,
            metrics.teleprompter_card.size.x - 36.0,
            18.0,
        ),
        format!(
            "{COPY_SECTION_TELEPROMPTER} · {COPY_LABEL_CUE_CODE} {}",
            snapshot.cue_code
        ),
        12.5,
        AdrBoothThemeColors::draw2d(colors.text_secondary),
    ));

    let char_badge = Rect::new(
        metrics.teleprompter_card.origin.x + 18.0,
        metrics.teleprompter_card.origin.y + 38.0,
        (metrics.teleprompter_card.size.x * 0.42).clamp(120.0, 280.0),
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: char_badge,
        radii: [5.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.accent_soft),
        stroke: AdrBoothThemeColors::draw2d(colors.accent_selection_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            char_badge.origin.x + 10.0,
            char_badge.origin.y + 5.0,
            char_badge.size.x - 20.0,
            16.0,
        ),
        format!("{COPY_LABEL_CHARACTER}：{}", snapshot.character_name),
        12.0,
        AdrBoothThemeColors::draw2d(colors.text_primary),
    ));

    let dialogue_display = truncated_dialogue_line(&snapshot.dialogue_line);
    let line_text = if dialogue_display.is_empty() {
        COPY_EMPTY_DIALOGUE.to_string()
    } else {
        dialogue_display
    };
    let line_rect = Rect::new(
        metrics.teleprompter_card.origin.x + 18.0,
        metrics.teleprompter_card.origin.y + 78.0,
        (metrics.teleprompter_card.size.x - 36.0).max(200.0),
        (metrics.teleprompter_card.size.y - 96.0).max(40.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: line_rect,
        radii: [6.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.overlay_bg),
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            line_rect.origin.x + 14.0,
            line_rect.origin.y + 14.0,
            (line_rect.size.x - 28.0).max(160.0),
            (line_rect.size.y - 28.0).max(24.0),
        ),
        line_text,
        20.0,
        AdrBoothThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.take_card,
        radii: [8.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.card_bg),
        stroke: AdrBoothThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.take_card.origin.x + 18.0,
            metrics.take_card.origin.y + 12.0,
            300.0,
            18.0,
        ),
        format!(
            "{COPY_SECTION_TAKE_RATING} · {COPY_LABEL_TAKE_NUM}：{}",
            format_take_label_zh(snapshot.take_number)
        ),
        12.5,
        AdrBoothThemeColors::draw2d(colors.text_primary),
    ));
    for star_idx in 0..(MAX_TAKE_RATING as usize) {
        let srect = metrics.rating_star_rect(star_idx);
        let filled = (star_idx as u8) < rating;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: srect,
            radii: [4.0; 4],
            fill: AdrBoothThemeColors::draw2d(if filled {
                colors.status_warning
            } else {
                colors.meter_track
            }),
            stroke: AdrBoothThemeColors::draw2d(if filled {
                colors.border_strong
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.take_card.origin.x + 188.0,
            metrics.take_card.origin.y + metrics.take_card.size.y * 0.56,
            180.0,
            16.0,
        ),
        format!("{COPY_LABEL_RATING}：{}", format_rating_label_zh(rating)),
        12.0,
        AdrBoothThemeColors::draw2d(colors.text_secondary),
    ));

    let sync_w = 240.0_f32.min(metrics.take_card.size.x * 0.34);
    let sync_rect = Rect::new(
        metrics.take_card.origin.x + metrics.take_card.size.x - sync_w - 18.0,
        metrics.take_card.origin.y + 18.0,
        sync_w,
        (metrics.take_card.size.y - 36.0).max(40.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sync_rect,
        radii: [6.0; 4],
        fill: AdrBoothThemeColors::draw2d(colors.lip_sync_soft_color(snapshot.lip_sync_offset_ms)),
        stroke: AdrBoothThemeColors::draw2d(colors.lip_sync_color(snapshot.lip_sync_offset_ms)),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sync_rect.origin.x + 12.0,
            sync_rect.origin.y + 8.0,
            sync_rect.size.x - 24.0,
            14.0,
        ),
        format!(
            "{COPY_LABEL_LIP_SYNC} · {}",
            lip_sync_status_label_zh(snapshot.lip_sync_offset_ms)
        ),
        11.0,
        AdrBoothThemeColors::draw2d(colors.lip_sync_color(snapshot.lip_sync_offset_ms)),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sync_rect.origin.x + 12.0,
            sync_rect.origin.y + 26.0,
            sync_rect.size.x - 24.0,
            16.0,
        ),
        format!(
            "{} · {}",
            format_lip_sync_offset_zh(snapshot.lip_sync_offset_ms),
            if snapshot.circle_take {
                COPY_STATUS_CIRCLE_ON
            } else {
                COPY_STATUS_CIRCLE_OFF
            }
        ),
        12.0,
        AdrBoothThemeColors::draw2d(colors.text_primary),
    ));

    push_action_button(
        &mut cmds,
        metrics.btn_prev,
        COPY_BTN_PREV_CUE,
        false,
        AdrBoothThemeColors::draw2d(colors.accent_primary),
        AdrBoothThemeColors::draw2d(colors.accent_selection_border),
        &colors,
    );
    push_action_button(
        &mut cmds,
        metrics.btn_next,
        COPY_BTN_NEXT_CUE,
        false,
        AdrBoothThemeColors::draw2d(colors.accent_primary),
        AdrBoothThemeColors::draw2d(colors.accent_selection_border),
        &colors,
    );
    push_action_button(
        &mut cmds,
        metrics.btn_beep,
        COPY_BTN_TEST_BEEP,
        beep_index > 0,
        AdrBoothThemeColors::draw2d(colors.status_warning),
        AdrBoothThemeColors::draw2d(colors.focus_ring),
        &colors,
    );
    push_action_button(
        &mut cmds,
        metrics.btn_circle,
        if snapshot.circle_take {
            COPY_BTN_CIRCLE_ON
        } else {
            COPY_BTN_CIRCLE_OFF
        },
        snapshot.circle_take,
        AdrBoothThemeColors::draw2d(colors.status_success),
        AdrBoothThemeColors::draw2d(colors.focus_ring),
        &colors,
    );
    push_action_button(
        &mut cmds,
        metrics.btn_arm,
        if snapshot.record_armed {
            COPY_BTN_ARM_ON
        } else {
            COPY_BTN_ARM_OFF
        },
        snapshot.record_armed,
        AdrBoothThemeColors::draw2d(colors.status_error),
        AdrBoothThemeColors::draw2d(colors.focus_ring),
        &colors,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(metrics.pad, metrics.footer_y, metrics.width - metrics.pad * 2.0, 18.0),
        format!(
            "{COPY_FOOTER_HINT} · {}",
            if snapshot.record_armed {
                COPY_STATUS_ARMED
            } else {
                COPY_STATUS_DISARMED
            }
        ),
        11.0,
        AdrBoothThemeColors::draw2d(colors.text_secondary),
    ));

    cmds
}

#[must_use]
pub fn build_streamer_draw_commands_for_state(
    state: &AdrBoothState,
    viewport_w: u32,
    viewport_h: u32,
) -> Vec<Draw2dCommand> {
    build_streamer_draw_commands(
        &state.snapshot,
        state.theme,
        state.take_rating,
        viewport_w,
        viewport_h,
    )
}

#[must_use]
pub fn build_streamer_layout_budget(
    snapshot: &AdrStreamerSnapshot,
    viewport_w: u32,
    viewport_h: u32,
) -> AdrDrawPrimitiveBudgetReport {
    let rating = clamped_rating_from_snapshot(snapshot);
    let total_primitives = build_streamer_draw_commands(
        snapshot,
        AdrBoothTheme::Obsidian,
        rating,
        viewport_w,
        viewport_h,
    )
    .len();
    AdrDrawPrimitiveBudgetReport {
        total_primitives,
        budget_limit: ADR_STREAMER_PRIMITIVE_BUDGET,
        within_budget: total_primitives <= ADR_STREAMER_PRIMITIVE_BUDGET,
    }
}
