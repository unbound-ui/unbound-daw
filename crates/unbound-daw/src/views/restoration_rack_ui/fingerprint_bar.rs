use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::restoration_rack_ui::copy;
use crate::views::restoration_rack_ui::state::{
    FingerprintCapturePhase, NOISE_PROFILE_BARS, RestorationRackLayout, RestorationRackUiState,
    clamp_rect, clamp_unit,
};
use crate::views::restoration_rack_ui::theme_bridge::RestorationRackTheme;

pub fn push_fingerprint_bar_commands(
    state: &RestorationRackUiState,
    theme: &RestorationRackTheme,
    layout: &RestorationRackLayout,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let bar = clamp_rect(layout.fingerprint_bar, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [8.0; 4],
        fill: theme.panel_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(bar.origin.x + 12.0, bar.origin.y + 10.0, 108.0, 18.0),
            canvas_w,
            canvas_h,
        ),
        copy::SECTION_FINGERPRINT,
        12.5,
        theme.text_primary.to_draw2d(),
    ));

    let phase_color = match state.fingerprint_phase {
        FingerprintCapturePhase::Idle => theme.status_bypassed,
        FingerprintCapturePhase::SelectingNoiseRegion => theme.status_warning,
        FingerprintCapturePhase::Learning => theme.accent_primary,
        FingerprintCapturePhase::Ready => theme.status_enabled,
    };
    let phase_badge = clamp_rect(
        Rect::new(bar.origin.x + 124.0, bar.origin.y + 8.0, 80.0, 20.0),
        canvas_w,
        canvas_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: phase_badge,
        radii: [5.0; 4],
        fill: theme.card_bg.to_draw2d(),
        stroke: phase_color.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                phase_badge.origin.x + 8.0,
                phase_badge.origin.y + 3.0,
                (phase_badge.size.x - 12.0).max(16.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        state.fingerprint_phase.label_zh(),
        10.5,
        theme.text_primary.to_draw2d(),
    ));

    let hint_w = (layout.fingerprint_learn_btn.origin.x - bar.origin.x - 18.0).max(80.0);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(bar.origin.x + 12.0, bar.origin.y + 31.0, hint_w, 15.0),
            canvas_w,
            canvas_h,
        ),
        state.fingerprint_phase.hint_zh(),
        10.5,
        theme.text_secondary.to_draw2d(),
    ));

    let learn_btn = clamp_rect(layout.fingerprint_learn_btn, canvas_w, canvas_h);
    let is_learning = state.fingerprint_phase == FingerprintCapturePhase::Learning;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: learn_btn,
        radii: [6.0; 4],
        fill: if is_learning {
            theme.card_active_bg.to_draw2d()
        } else {
            theme.card_bg.to_draw2d()
        },
        stroke: if is_learning {
            theme.status_warning.to_draw2d()
        } else {
            theme.accent_primary.to_draw2d()
        },
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                learn_btn.origin.x + 8.0,
                learn_btn.origin.y + 6.0,
                (learn_btn.size.x - 14.0).max(16.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        if is_learning {
            copy::ACTION_STOP_LEARN
        } else {
            copy::ACTION_START_LEARN
        },
        11.0,
        theme.text_primary.to_draw2d(),
    ));

    let clear_btn = clamp_rect(layout.fingerprint_clear_btn, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clear_btn,
        radii: [6.0; 4],
        fill: theme.card_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                clear_btn.origin.x + 8.0,
                clear_btn.origin.y + 6.0,
                (clear_btn.size.x - 12.0).max(16.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::ACTION_CLEAR_FINGERPRINT,
        11.0,
        theme.text_secondary.to_draw2d(),
    ));

    let prog_track = clamp_rect(layout.fingerprint_progress_bar, canvas_w, canvas_h);
    let progress = clamp_unit(state.fingerprint_progress);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: prog_track,
        radii: [3.0; 4],
        fill: theme.track_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    if progress > 0.01 {
        let fill_w = (prog_track.size.x * progress)
            .max(2.0)
            .min(prog_track.size.x);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamp_rect(
                Rect::new(
                    prog_track.origin.x,
                    prog_track.origin.y,
                    fill_w,
                    prog_track.size.y,
                ),
                canvas_w,
                canvas_h,
            ),
            radii: [3.0; 4],
            fill: phase_color.to_draw2d(),
            stroke: theme.border_subtle.with_alpha(0).to_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let profile_box = clamp_rect(layout.fingerprint_profile_area, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: profile_box,
        radii: [5.0; 4],
        fill: theme.lcd_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let inner_x = profile_box.origin.x + 6.0;
    let inner_w = (profile_box.size.x - 12.0).max(32.0);
    let inner_h = (profile_box.size.y - 8.0).max(8.0);
    let base_y = profile_box.origin.y + profile_box.size.y - 4.0;
    let step_w = inner_w / NOISE_PROFILE_BARS as f32;
    let bar_w = (step_w - 2.0).max(1.5);

    for (idx, level) in state.noise_profile_preview.iter().enumerate() {
        let norm = clamp_unit(*level);
        if norm <= 0.01 {
            continue;
        }
        let bh = (inner_h * norm).max(2.0).min(inner_h);
        let bx = inner_x + idx as f32 * step_w;
        let by = (base_y - bh).max(profile_box.origin.y + 4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamp_rect(Rect::new(bx, by, bar_w, bh), canvas_w, canvas_h),
            radii: [1.5; 4],
            fill: theme.noise_profile_color(norm).to_draw2d(),
            stroke: theme.border_subtle.with_alpha(0).to_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.len().saturating_sub(start_len)
}
