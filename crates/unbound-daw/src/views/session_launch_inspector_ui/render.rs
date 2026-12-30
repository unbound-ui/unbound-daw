use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::session_launch_inspector_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_ACTIVE_SONG, COPY_BADGE_ROLLBACK_NONE,
    COPY_BADGE_ROLLBACK_READY, COPY_BTN_BAKE, COPY_BTN_NEXT_SONG, COPY_BTN_PREV_SONG,
    COPY_BTN_REC_OFF, COPY_BTN_REC_ON, COPY_BTN_RECALL_SNAPSHOT, COPY_BTN_ROLLBACK,
    COPY_BTN_SAVE_SNAPSHOT, COPY_BTN_TAP_TEMPO, COPY_LABEL_BRANCH_A, COPY_LABEL_BRANCH_B,
    COPY_LABEL_FOLLOW_ACTIONS, COPY_LABEL_FOLLOW_OFF, COPY_LABEL_FOLLOW_ON,
    COPY_LABEL_FOLLOW_TIMING, COPY_LABEL_LAUNCH_MODE, COPY_LABEL_LEGATO, COPY_LABEL_LEGATO_OFF,
    COPY_LABEL_LEGATO_ON, COPY_LABEL_PROBABILITY_BAR, COPY_LABEL_QUANTIZE_OVERRIDE,
    COPY_PANEL_TITLE, COPY_SECTION_ARRANGEMENT, COPY_SECTION_GLOBAL_QUANTIZE,
    COPY_SECTION_INSPECTOR, COPY_SECTION_INSPECTOR_HINT, COPY_SECTION_SETLIST,
    COPY_SECTION_SETLIST_HINT, COPY_SECTION_SNAPSHOTS, format_bpm_readout, format_branch_target,
    format_captured_segments, format_chance_split, format_clip_coords, format_follow_timing,
    format_phase_error_badge, format_scene_range, format_snapshot_meta, format_tap_count_badge,
    format_time_signature, launch_mode_hint, launch_mode_label, phase_lock_label,
    playback_status_label, quantize_compact_label,
};
use crate::views::session_launch_inspector_ui::state::{
    ARRANGEMENT_BAR_MAX_PRIMITIVES, ClipLaunchModeOption, ClipPlaybackStatus, Draw2dContext,
    Draw2dRect, GLOBAL_BAR_MAX_PRIMITIVES, LAUNCH_INSPECTOR_MAX_PRIMITIVES, LaunchQuantizeOption,
    MAX_SETLIST_ENTRIES, MAX_SNAPSHOT_SLOTS, PhaseLockStatus,
    SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES, SETLIST_SNAPSHOT_MAX_PRIMITIVES,
    SessionLaunchInspectorLayoutMetrics, SessionLaunchInspectorRenderStats,
    SessionLaunchInspectorState,
};
use crate::views::session_launch_inspector_ui::theme_bridge::SessionLaunchInspectorColors;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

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

pub const KEY_SESSION_LAUNCH_INSPECTOR_ROOT: u64 = canvas_key("daw_session_launch_inspector_root");
pub const KEY_SESSION_LAUNCH_INSPECTOR_CANVAS: u64 =
    canvas_key("daw_session_launch_inspector_canvas");

fn push_pill(
    cmds: &mut Draw2dContext,
    rect: Rect,
    label: &str,
    active: bool,
    active_palette: (Rgba8, Rgba8),
    font_size: f32,
    colors: &SessionLaunchInspectorColors,
) {
    let (fill, stroke, text_color) = if active {
        (active_palette.0, active_palette.0, active_palette.1)
    } else {
        (colors.card_bg, colors.control_border, colors.text_primary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(fill),
        stroke: SessionLaunchInspectorColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - font_size) * 0.42).max(2.0),
            (rect.size.x - 12.0).max(16.0),
            font_size + 5.0,
        ),
        label,
        font_size,
        SessionLaunchInspectorColors::draw2d(text_color),
    ));
}

fn push_global_performance_bar(
    state: &SessionLaunchInspectorState,
    rect: Rect,
    colors: &SessionLaunchInspectorColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.panel_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = rect.origin.x + 12.0;
    let top_y = rect.origin.y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, top_y, 260.0, 20.0),
        COPY_PANEL_TITLE,
        13.5,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));

    let right_edge = rect.origin.x + rect.size.x - 12.0;
    let lcd_w = 196.0;
    let lcd_rect = Rect::new(right_edge - lcd_w, top_y, lcd_w, 34.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [6.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.lcd_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let bpm_text = format!(
        "{}  ·  {}",
        format_bpm_readout(state.global_bar.bpm),
        format_time_signature(state.global_bar.time_sig_num, state.global_bar.time_sig_den)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 10.0,
            lcd_rect.origin.y + 8.0,
            lcd_w - 20.0,
            18.0,
        ),
        &bpm_text,
        12.0,
        SessionLaunchInspectorColors::draw2d(colors.lcd_digits),
    ));

    let phase_w = 228.0;
    let phase_rect = Rect::new(lcd_rect.origin.x - 10.0 - phase_w, top_y, phase_w, 34.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: phase_rect,
        radii: [6.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.card_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let led_color = match state.global_bar.phase_lock {
        PhaseLockStatus::Locked => colors.status_success,
        PhaseLockStatus::Tracking => colors.status_warning,
        PhaseLockStatus::Unlocked => colors.meter_off,
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(phase_rect.origin.x + 14.0, phase_rect.origin.y + 17.0),
        radius: 5.5,
        fill: SessionLaunchInspectorColors::draw2d(led_color),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            phase_rect.origin.x + 26.0,
            phase_rect.origin.y + 3.0,
            phase_w - 34.0,
            14.0,
        ),
        phase_lock_label(state.global_bar.phase_lock),
        10.5,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));
    let phase_err_text = format_phase_error_badge(
        state.global_bar.phase_error_beats,
        state.global_bar.phase_confidence_pct,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            phase_rect.origin.x + 26.0,
            phase_rect.origin.y + 17.0,
            phase_w - 34.0,
            14.0,
        ),
        &phase_err_text,
        9.5,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));

    let tap_w = 148.0;
    let tap_rect = Rect::new(phase_rect.origin.x - 10.0 - tap_w, top_y, tap_w, 34.0);
    let tap_label = format!(
        "{} · {}",
        COPY_BTN_TAP_TEMPO,
        format_tap_count_badge(state.global_bar.tap_count)
    );
    push_pill(
        cmds,
        tap_rect,
        &tap_label,
        state.global_bar.beat_pulse_active,
        (colors.accent_primary, colors.text_on_accent),
        10.5,
        colors,
    );

    let row2_y = rect.origin.y + 48.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, row2_y + 5.0, 92.0, 16.0),
        COPY_SECTION_GLOBAL_QUANTIZE,
        10.5,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));

    let grid_x = pad_x + 96.0;
    let grid_gap = 5.0;
    let avail_w = (rect.size.x - 120.0).max(360.0);
    let choices = LaunchQuantizeOption::GLOBAL_CHOICES;
    let cell_w = ((avail_w - grid_gap * (choices.len() as f32 - 1.0)) / choices.len() as f32)
        .clamp(42.0, 78.0);
    for (idx, option) in choices.iter().enumerate() {
        let cell_rect = Rect::new(
            grid_x + idx as f32 * (cell_w + grid_gap),
            row2_y,
            cell_w,
            26.0,
        );
        push_pill(
            cmds,
            cell_rect,
            quantize_compact_label(*option),
            state.global_bar.global_quantize == *option,
            (colors.accent_primary, colors.text_on_accent),
            10.0,
            colors,
        );
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= GLOBAL_BAR_MAX_PRIMITIVES);
    count
}

fn push_clip_launch_inspector(
    state: &SessionLaunchInspectorState,
    rect: Rect,
    colors: &SessionLaunchInspectorColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.panel_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = rect.origin.x + 12.0;
    let inner_w = (rect.size.x - 24.0).max(260.0);
    let mut y = rect.origin.y + 10.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, y, 220.0, 18.0),
        COPY_SECTION_INSPECTOR,
        12.5,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, y + 18.0, inner_w, 15.0),
        COPY_SECTION_INSPECTOR_HINT,
        9.5,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));
    y += 38.0;

    let clip_card = Rect::new(pad_x, y, inner_w, 50.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clip_card,
        radii: [6.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.card_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.selection_border),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    let track_accent = colors.track_accent(usize::from(state.selected_clip.track_index));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            clip_card.origin.x + 6.0,
            clip_card.origin.y + 7.0,
            5.0,
            36.0,
        ),
        radii: [2.5; 4],
        fill: SessionLaunchInspectorColors::draw2d(track_accent),
        stroke: SessionLaunchInspectorColors::draw2d(track_accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let title_line = format!(
        "{} · {}",
        state.selected_clip.track_name, state.selected_clip.clip_name
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            clip_card.origin.x + 18.0,
            clip_card.origin.y + 7.0,
            inner_w - 110.0,
            18.0,
        ),
        &title_line,
        12.0,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));
    let coords_line = format_clip_coords(
        state.selected_clip.track_index,
        state.selected_clip.scene_index,
        state.selected_clip.loop_bars,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            clip_card.origin.x + 18.0,
            clip_card.origin.y + 27.0,
            inner_w - 110.0,
            15.0,
        ),
        &coords_line,
        10.0,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));
    let status_fill = match state.selected_clip.playback_status {
        ClipPlaybackStatus::Playing => colors.status_success,
        ClipPlaybackStatus::Queued => colors.status_warning,
        ClipPlaybackStatus::Stopped => colors.overlay_bg,
    };
    let status_text_color = match state.selected_clip.playback_status {
        ClipPlaybackStatus::Stopped => colors.text_secondary,
        ClipPlaybackStatus::Playing | ClipPlaybackStatus::Queued => colors.canvas_bg,
    };
    push_pill(
        cmds,
        Rect::new(
            clip_card.origin.x + inner_w - 82.0,
            clip_card.origin.y + 12.0,
            72.0,
            26.0,
        ),
        playback_status_label(state.selected_clip.playback_status),
        true,
        (status_fill, status_text_color),
        10.0,
        colors,
    );
    y += 60.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, y, 220.0, 16.0),
        COPY_LABEL_QUANTIZE_OVERRIDE,
        11.0,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));
    y += 20.0;

    let q_gap = 6.0;
    let q_cols = 5usize;
    let q_cell_w = (inner_w - q_gap * (q_cols as f32 - 1.0)) / q_cols as f32;
    for (idx, option) in LaunchQuantizeOption::ALL.iter().enumerate() {
        let row = idx / q_cols;
        let col = idx % q_cols;
        let cell_rect = Rect::new(
            pad_x + col as f32 * (q_cell_w + q_gap),
            y + row as f32 * 31.0,
            q_cell_w,
            25.0,
        );
        push_pill(
            cmds,
            cell_rect,
            quantize_compact_label(*option),
            state.selected_clip.quantize_override == *option,
            (colors.accent_primary, colors.text_on_accent),
            10.0,
            colors,
        );
    }
    y += 70.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, y, 160.0, 16.0),
        COPY_LABEL_LAUNCH_MODE,
        11.0,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x + 92.0, y + 1.0, inner_w - 92.0, 15.0),
        launch_mode_hint(state.selected_clip.launch_mode),
        9.5,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));
    y += 20.0;

    let m_gap = 6.0;
    let m_cell_w = (inner_w - m_gap * 3.0) / 4.0;
    for (idx, mode) in ClipLaunchModeOption::ALL.iter().enumerate() {
        let mode_rect = Rect::new(pad_x + idx as f32 * (m_cell_w + m_gap), y, m_cell_w, 26.0);
        push_pill(
            cmds,
            mode_rect,
            launch_mode_label(*mode),
            state.selected_clip.launch_mode == *mode,
            (colors.accent_primary, colors.text_on_accent),
            10.5,
            colors,
        );
    }
    y += 36.0;

    let legato_card = Rect::new(pad_x, y, inner_w, 34.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: legato_card,
        radii: [6.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.card_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    push_pill(
        cmds,
        Rect::new(
            legato_card.origin.x + 6.0,
            legato_card.origin.y + 4.0,
            108.0,
            26.0,
        ),
        COPY_LABEL_LEGATO,
        state.selected_clip.legato_enabled,
        (colors.status_success, colors.canvas_bg),
        10.0,
        colors,
    );
    let legato_desc = if state.selected_clip.legato_enabled {
        COPY_LABEL_LEGATO_ON
    } else {
        COPY_LABEL_LEGATO_OFF
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            legato_card.origin.x + 122.0,
            legato_card.origin.y + 9.0,
            inner_w - 130.0,
            16.0,
        ),
        legato_desc,
        10.0,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));
    y += 44.0;

    let follow_h = (rect.origin.y + rect.size.y - y - 10.0).max(146.0);
    let follow_card = Rect::new(pad_x, y, inner_w, follow_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: follow_card,
        radii: [6.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.card_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let fa = &state.selected_clip.follow_action;
    let fy = follow_card.origin.y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(follow_card.origin.x + 10.0, fy + 4.0, 140.0, 16.0),
        COPY_LABEL_FOLLOW_ACTIONS,
        11.0,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));
    push_pill(
        cmds,
        Rect::new(follow_card.origin.x + 150.0, fy, 88.0, 24.0),
        if fa.enabled {
            COPY_LABEL_FOLLOW_ON
        } else {
            COPY_LABEL_FOLLOW_OFF
        },
        fa.enabled,
        (colors.accent_primary, colors.text_on_accent),
        10.0,
        colors,
    );
    let timing_text = format!(
        "{}：{}",
        COPY_LABEL_FOLLOW_TIMING,
        format_follow_timing(fa.after_bars, fa.after_beats)
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(follow_card.origin.x + inner_w - 178.0, fy, 168.0, 24.0),
        radii: [5.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.lcd_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            follow_card.origin.x + inner_w - 170.0,
            fy + 4.0,
            152.0,
            16.0,
        ),
        &timing_text,
        10.0,
        SessionLaunchInspectorColors::draw2d(colors.lcd_digits),
    ));

    let branch_y = fy + 34.0;
    let branch_w = (inner_w - 28.0) * 0.5;
    let branch_a_rect = Rect::new(follow_card.origin.x + 10.0, branch_y, branch_w, 46.0);
    let branch_b_rect = Rect::new(
        branch_a_rect.origin.x + branch_w + 8.0,
        branch_y,
        branch_w,
        46.0,
    );

    for (brect, label, target_text, accent, pct) in [
        (
            branch_a_rect,
            COPY_LABEL_BRANCH_A,
            format_branch_target(fa.action_a, fa.target_scene_a),
            colors.branch_a_accent,
            fa.chance_a_pct,
        ),
        (
            branch_b_rect,
            COPY_LABEL_BRANCH_B,
            format_branch_target(fa.action_b, fa.target_scene_b),
            colors.branch_b_accent,
            fa.chance_b_pct,
        ),
    ] {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: brect,
            radii: [5.0; 4],
            fill: SessionLaunchInspectorColors::draw2d(colors.panel_bg),
            stroke: SessionLaunchInspectorColors::draw2d(accent),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        let header = format!("{label} · {pct}%");
        cmds.push(Draw2dCommand::text(
            Rect::new(
                brect.origin.x + 8.0,
                brect.origin.y + 5.0,
                branch_w - 16.0,
                15.0,
            ),
            &header,
            10.0,
            SessionLaunchInspectorColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                brect.origin.x + 8.0,
                brect.origin.y + 23.0,
                branch_w - 16.0,
                17.0,
            ),
            &target_text,
            11.0,
            SessionLaunchInspectorColors::draw2d(colors.text_primary),
        ));
    }

    let prob_y = branch_y + 56.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(follow_card.origin.x + 10.0, prob_y, 120.0, 15.0),
        COPY_LABEL_PROBABILITY_BAR,
        10.0,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));
    let split_text = format_chance_split(fa.chance_a_pct, fa.chance_b_pct);
    cmds.push(Draw2dCommand::text(
        Rect::new(follow_card.origin.x + inner_w - 140.0, prob_y, 130.0, 15.0),
        &split_text,
        10.0,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));

    let bar_x = follow_card.origin.x + 10.0;
    let bar_y = prob_y + 18.0;
    let bar_w = (inner_w - 20.0).max(120.0);
    let bar_h = 14.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
        radii: [4.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.meter_track),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let ratio_a = f32::from(fa.chance_a_pct.min(100)) / 100.0;
    let a_w = (bar_w * ratio_a).clamp(0.0, bar_w);
    let b_w = (bar_w - a_w).max(0.0);
    if a_w >= 2.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, a_w, bar_h),
            radii: [4.0, 0.0, 0.0, 4.0],
            fill: SessionLaunchInspectorColors::draw2d(colors.branch_a_accent),
            stroke: SessionLaunchInspectorColors::draw2d(colors.branch_a_accent),
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    if b_w >= 2.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x + a_w, bar_y, b_w, bar_h),
            radii: [0.0, 4.0, 4.0, 0.0],
            fill: SessionLaunchInspectorColors::draw2d(colors.branch_b_accent),
            stroke: SessionLaunchInspectorColors::draw2d(colors.branch_b_accent),
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= LAUNCH_INSPECTOR_MAX_PRIMITIVES);
    count
}

fn push_setlist_and_snapshots(
    state: &SessionLaunchInspectorState,
    rect: Rect,
    colors: &SessionLaunchInspectorColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.panel_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = rect.origin.x + 12.0;
    let inner_w = (rect.size.x - 24.0).max(240.0);
    let mut y = rect.origin.y + 10.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, y, 180.0, 18.0),
        COPY_SECTION_SETLIST,
        12.5,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));
    push_pill(
        cmds,
        Rect::new(pad_x + inner_w - 134.0, y - 2.0, 64.0, 24.0),
        COPY_BTN_PREV_SONG,
        false,
        (colors.accent_soft, colors.text_primary),
        10.0,
        colors,
    );
    push_pill(
        cmds,
        Rect::new(pad_x + inner_w - 64.0, y - 2.0, 64.0, 24.0),
        COPY_BTN_NEXT_SONG,
        false,
        (colors.accent_soft, colors.text_primary),
        10.0,
        colors,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, y + 18.0, inner_w - 140.0, 15.0),
        COPY_SECTION_SETLIST_HINT,
        9.5,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));
    y += 38.0;

    let snap_section_h = 136.0;
    let list_avail_h = (rect.origin.y + rect.size.y - y - snap_section_h - 14.0).max(160.0);
    let item_count = state.setlist.len().min(MAX_SETLIST_ENTRIES);
    let item_gap = 6.0;
    let row_h = if item_count > 0 {
        ((list_avail_h - item_gap * (item_count as f32 - 1.0)) / item_count as f32)
            .clamp(38.0, 56.0)
    } else {
        44.0
    };

    for (idx, entry) in state.setlist.iter().take(MAX_SETLIST_ENTRIES).enumerate() {
        let is_active = idx == state.active_setlist_index;
        let row_rect = Rect::new(pad_x, y + idx as f32 * (row_h + item_gap), inner_w, row_h);
        let (fill, stroke) = if is_active {
            (colors.selection_fill, colors.selection_border)
        } else {
            (colors.card_bg, colors.border_subtle)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [6.0; 4],
            fill: SessionLaunchInspectorColors::draw2d(fill),
            stroke: SessionLaunchInspectorColors::draw2d(stroke),
            stroke_width: if is_active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });

        let accent = colors.track_accent(idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                row_rect.origin.x + 5.0,
                row_rect.origin.y + 6.0,
                4.0,
                (row_h - 12.0).max(16.0),
            ),
            radii: [2.0; 4],
            fill: SessionLaunchInspectorColors::draw2d(accent),
            stroke: SessionLaunchInspectorColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let title_str = format!("{:02}  {}", idx + 1, entry.title);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 16.0,
                row_rect.origin.y + 5.0,
                inner_w - 170.0,
                16.0,
            ),
            &title_str,
            11.0,
            SessionLaunchInspectorColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 16.0,
                row_rect.origin.y + 22.0,
                inner_w - 150.0,
                14.0,
            ),
            &entry.cue_note,
            9.5,
            SessionLaunchInspectorColors::draw2d(colors.text_secondary),
        ));

        let meta_str = format!(
            "{} · {} · {}",
            format_scene_range(entry.scene_start, entry.scene_end),
            format_bpm_readout(entry.target_bpm),
            format_time_signature(entry.time_sig_num, entry.time_sig_den)
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + inner_w - 176.0,
                row_rect.origin.y + 6.0,
                168.0,
                14.0,
            ),
            &meta_str,
            9.0,
            SessionLaunchInspectorColors::draw2d(colors.text_secondary),
        ));

        if is_active {
            push_pill(
                cmds,
                Rect::new(
                    row_rect.origin.x + inner_w - 72.0,
                    row_rect.origin.y + (row_h - 22.0).max(16.0),
                    64.0,
                    18.0,
                ),
                COPY_BADGE_ACTIVE_SONG,
                true,
                (colors.accent_primary, colors.text_on_accent),
                9.0,
                colors,
            );
        }
    }

    let snap_y = rect.origin.y + rect.size.y - snap_section_h - 6.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad_x, snap_y - 4.0),
        end: Vec2::new(pad_x + inner_w, snap_y - 4.0),
        color: SessionLaunchInspectorColors::draw2d(colors.divider),
        width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, snap_y + 2.0, 140.0, 16.0),
        COPY_SECTION_SNAPSHOTS,
        11.0,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));
    push_pill(
        cmds,
        Rect::new(pad_x + inner_w - 154.0, snap_y, 74.0, 22.0),
        COPY_BTN_SAVE_SNAPSHOT,
        false,
        (colors.accent_soft, colors.text_primary),
        9.5,
        colors,
    );
    push_pill(
        cmds,
        Rect::new(pad_x + inner_w - 74.0, snap_y, 74.0, 22.0),
        COPY_BTN_RECALL_SNAPSHOT,
        true,
        (colors.accent_primary, colors.text_on_accent),
        9.5,
        colors,
    );

    let slot_y = snap_y + 28.0;
    let slot_gap = 6.0;
    let slot_w = (inner_w - slot_gap) * 0.5;
    let slot_h = 46.0;
    for (idx, slot) in state.snapshots.iter().take(MAX_SNAPSHOT_SLOTS).enumerate() {
        let row = idx / 2;
        let col = idx % 2;
        let srect = Rect::new(
            pad_x + col as f32 * (slot_w + slot_gap),
            slot_y + row as f32 * (slot_h + slot_gap),
            slot_w,
            slot_h,
        );
        let is_selected = idx == state.active_snapshot_slot;
        let (fill, stroke) = if is_selected {
            (colors.selection_fill, colors.selection_border)
        } else {
            (colors.card_bg, colors.border_subtle)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: srect,
            radii: [5.0; 4],
            fill: SessionLaunchInspectorColors::draw2d(fill),
            stroke: SessionLaunchInspectorColors::draw2d(stroke),
            stroke_width: if is_selected { 1.3 } else { 1.0 },
            opacity: 1.0,
        });
        let title = format!("槽位 {} · {}", idx + 1, slot.label);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                srect.origin.x + 8.0,
                srect.origin.y + 6.0,
                slot_w - 16.0,
                15.0,
            ),
            &title,
            10.5,
            SessionLaunchInspectorColors::draw2d(colors.text_primary),
        ));
        let meta = format_snapshot_meta(slot.occupied, slot.active_clips_count, slot.saved_bpm);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                srect.origin.x + 8.0,
                srect.origin.y + 24.0,
                slot_w - 16.0,
                14.0,
            ),
            &meta,
            9.5,
            SessionLaunchInspectorColors::draw2d(colors.text_secondary),
        ));
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= SETLIST_SNAPSHOT_MAX_PRIMITIVES);
    count
}

fn push_arrangement_recorder_bar(
    state: &SessionLaunchInspectorState,
    rect: Rect,
    colors: &SessionLaunchInspectorColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.panel_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = rect.origin.x + 12.0;
    let row1_y = rect.origin.y + 10.0;
    let row_h = 30.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, row1_y + 6.0, 156.0, 18.0),
        COPY_SECTION_ARRANGEMENT,
        11.5,
        SessionLaunchInspectorColors::draw2d(colors.text_primary),
    ));

    let rec_rect = Rect::new(pad_x + 162.0, row1_y, 134.0, row_h);
    push_pill(
        cmds,
        rec_rect,
        if state.recorder.recording_active {
            COPY_BTN_REC_ON
        } else {
            COPY_BTN_REC_OFF
        },
        state.recorder.recording_active,
        (colors.status_error, colors.canvas_bg),
        10.5,
        colors,
    );
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            rec_rect.origin.x + rec_rect.size.x - 14.0,
            rec_rect.origin.y + 15.0,
        ),
        radius: 4.5,
        fill: SessionLaunchInspectorColors::draw2d(if state.recorder.recording_active {
            colors.canvas_bg
        } else {
            colors.status_error
        }),
        stroke: SessionLaunchInspectorColors::draw2d(colors.border_strong),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let counter_rect = Rect::new(
        rec_rect.origin.x + rec_rect.size.x + 10.0,
        row1_y,
        244.0,
        row_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: counter_rect,
        radii: [5.0; 4],
        fill: SessionLaunchInspectorColors::draw2d(colors.lcd_bg),
        stroke: SessionLaunchInspectorColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let counter_text = format_captured_segments(
        state.recorder.captured_segments,
        state.recorder.captured_bars,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            counter_rect.origin.x + 10.0,
            counter_rect.origin.y + 7.0,
            counter_rect.size.x - 20.0,
            16.0,
        ),
        &counter_text,
        10.5,
        SessionLaunchInspectorColors::draw2d(colors.lcd_digits),
    ));

    let right_edge = rect.origin.x + rect.size.x - 12.0;
    let rollback_w = 126.0;
    let bake_w = 156.0;
    let rollback_rect = Rect::new(right_edge - rollback_w, row1_y, rollback_w, row_h);
    let bake_rect = Rect::new(rollback_rect.origin.x - 8.0 - bake_w, row1_y, bake_w, row_h);

    push_pill(
        cmds,
        bake_rect,
        COPY_BTN_BAKE,
        state.recorder.captured_segments > 0,
        (colors.accent_primary, colors.text_on_accent),
        10.5,
        colors,
    );
    push_pill(
        cmds,
        rollback_rect,
        COPY_BTN_ROLLBACK,
        state.recorder.can_rollback,
        (colors.status_warning, colors.canvas_bg),
        10.5,
        colors,
    );

    let row2_y = rect.origin.y + 47.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(pad_x, row2_y, (rect.size.x * 0.65).max(320.0), 15.0),
        &state.status_summary_zh,
        10.0,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));

    let rollback_meta = if state.recorder.can_rollback {
        format!(
            "{} · 已烘焙 {} 段",
            COPY_BADGE_ROLLBACK_READY, state.recorder.last_baked_segments
        )
    } else {
        COPY_BADGE_ROLLBACK_NONE.to_string()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(right_edge - 240.0, row2_y, 240.0, 15.0),
        &rollback_meta,
        10.0,
        SessionLaunchInspectorColors::draw2d(colors.text_secondary),
    ));

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= ARRANGEMENT_BAR_MAX_PRIMITIVES);
    count
}

pub struct SessionLaunchInspectorView;

impl SessionLaunchInspectorView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &SessionLaunchInspectorState,
    ) -> SessionLaunchInspectorRenderStats {
        let start_len = ctx.len();
        let layout = SessionLaunchInspectorLayoutMetrics::compute(rect);
        let colors = SessionLaunchInspectorColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: SessionLaunchInspectorColors::draw2d(colors.canvas_bg),
            stroke: SessionLaunchInspectorColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let global_bar_primitives =
            push_global_performance_bar(state, layout.global_bar_rect, &colors, ctx);
        let inspector_primitives =
            push_clip_launch_inspector(state, layout.inspector_rect, &colors, ctx);
        let setlist_primitives =
            push_setlist_and_snapshots(state, layout.setlist_rect, &colors, ctx);
        let arrangement_bar_primitives =
            push_arrangement_recorder_bar(state, layout.arrangement_bar_rect, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES);

        SessionLaunchInspectorRenderStats {
            global_bar_primitives,
            inspector_primitives,
            setlist_primitives,
            arrangement_bar_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_session_launch_inspector_commands(
    state: &SessionLaunchInspectorState,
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
    let _ = SessionLaunchInspectorView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_session_launch_inspector_view(
    state: &SessionLaunchInspectorState,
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
    let colors = SessionLaunchInspectorColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = SessionLaunchInspectorView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_SESSION_LAUNCH_INSPECTOR_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SESSION_LAUNCH_INSPECTOR_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(
            KEY_SESSION_LAUNCH_INSPECTOR_ROOT,
            Role::Group,
            COPY_ACC_ROOT,
        );
        root.declare_semantic(
            KEY_SESSION_LAUNCH_INSPECTOR_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}
