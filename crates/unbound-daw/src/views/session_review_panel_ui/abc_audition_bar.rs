use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::session_review_panel_ui::copy::{
    COPY_AUDITION_TITLE, COPY_BLIND_MASK_PREFIX, COPY_DELTA_AB, COPY_DELTA_AC, COPY_SLOT_A,
    COPY_SLOT_B, COPY_SLOT_C, COPY_TOGGLE_BLIND, COPY_TOGGLE_LOUDNESS, COPY_TOGGLE_PHASE,
    format_delta_corr, format_lufs_trim,
};
use crate::views::session_review_panel_ui::state::{AuditionSlotUi, SessionReviewPanelState};
use crate::views::session_review_panel_ui::theme_bridge::SessionReviewColors;

#[must_use]
pub fn build_abc_audition_bar_commands(
    state: &SessionReviewPanelState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(460.0);
    let h = height.max(112.0);
    let colors = SessionReviewColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(64);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: SessionReviewColors::draw2d(colors.card_bg),
        stroke: SessionReviewColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 8.0, 120.0, 18.0),
        COPY_AUDITION_TITLE,
        12.5,
        SessionReviewColors::draw2d(colors.text_primary),
    ));

    let toggles = [
        (COPY_TOGGLE_BLIND, state.audition.blind_mode_enabled),
        (COPY_TOGGLE_LOUDNESS, state.audition.loudness_match_enabled),
        (COPY_TOGGLE_PHASE, state.audition.phase_align_enabled),
    ];
    let mut tx = 140.0;
    for (label, enabled) in toggles {
        let tw = 86.0;
        let rect = Rect::new(tx, 6.0, tw, 22.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: SessionReviewColors::draw2d(if enabled {
                colors.accent_soft
            } else {
                colors.panel_bg
            }),
            stroke: SessionReviewColors::draw2d(if enabled {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(tx + 6.0, 10.0, tw - 12.0, 14.0),
            label,
            10.0,
            SessionReviewColors::draw2d(colors.text_primary),
        ));
        tx += tw + 6.0;
    }

    let slot_w = ((w - 36.0) / 5.0).max(78.0);
    let slots = [
        (AuditionSlotUi::SlotA, COPY_SLOT_A, Some(0usize)),
        (AuditionSlotUi::SlotB, COPY_SLOT_B, Some(1usize)),
        (AuditionSlotUi::SlotC, COPY_SLOT_C, Some(2usize)),
        (AuditionSlotUi::DeltaAB, COPY_DELTA_AB, None),
        (AuditionSlotUi::DeltaAC, COPY_DELTA_AC, None),
    ];
    let mut sx = 12.0;
    for (slot_ui, fallback_label, idx_opt) in slots {
        let active = state.audition.active_slot == slot_ui;
        let card = Rect::new(sx, 34.0, slot_w, 46.0);
        let fill = if active {
            colors.accent_primary
        } else {
            colors.panel_bg
        };
        let stroke = if active {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        let title_col = if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        let sub_col = if active {
            colors.text_on_accent
        } else {
            colors.text_secondary
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: SessionReviewColors::draw2d(fill),
            stroke: SessionReviewColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let title = if let Some(idx) = idx_opt {
            if state.audition.blind_mode_enabled {
                format!("{} {}", COPY_BLIND_MASK_PREFIX, idx + 1)
            } else {
                format!(
                    "{} · {}",
                    fallback_label, state.audition.slot_labels_zh[idx]
                )
            }
        } else {
            fallback_label.to_string()
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(sx + 6.0, 39.0, slot_w - 12.0, 16.0),
            title,
            10.5,
            SessionReviewColors::draw2d(title_col),
        ));

        let sub = if let Some(idx) = idx_opt {
            format_lufs_trim(
                state.audition.slot_lufs[idx],
                state.audition.slot_trim_db[idx],
            )
        } else {
            format!("{:.1} dBFS", state.audition.delta_rms_dbfs)
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(sx + 6.0, 58.0, slot_w - 12.0, 14.0),
            sub,
            9.5,
            SessionReviewColors::draw2d(sub_col),
        ));

        sx += slot_w + 3.0;
    }

    let lcd = Rect::new(12.0, 86.0, w - 24.0, 20.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd,
        radii: [4.0; 4],
        fill: SessionReviewColors::draw2d(colors.lcd_bg),
        stroke: SessionReviewColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd.origin.x + 8.0,
            lcd.origin.y + 3.0,
            lcd.size.x - 16.0,
            14.0,
        ),
        format_delta_corr(state.audition.delta_rms_dbfs, state.audition.ab_correlation),
        10.0,
        SessionReviewColors::draw2d(colors.lcd_digits),
    ));

    cmds
}
