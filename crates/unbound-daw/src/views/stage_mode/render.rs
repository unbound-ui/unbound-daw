use std::f32::consts::PI;

use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, DirtyFlags,
    EventOutcome, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::stage_mode::copy::{
    COPY_ACC_HUD_CANVAS, COPY_ACC_MACRO_DECK, COPY_ACC_MASTER_METER, COPY_ACC_SAFETY_BAR,
    COPY_ACC_SETLIST_PANEL, COPY_ACC_STAGE_ROOT, COPY_BADGE_CLIP_ALERT, COPY_BADGE_LOCKED,
    COPY_BADGE_SAFE_HEADROOM, COPY_BADGE_UNLOCKED, COPY_BTN_CLEAR_CLIP, COPY_BTN_LIMITER_OFF,
    COPY_BTN_LIMITER_ON, COPY_BTN_LOCK_ENGAGE, COPY_BTN_LOCK_HOLD_UNLOCK, COPY_BTN_MACRO_MINUS,
    COPY_BTN_MACRO_PLUS, COPY_BTN_MASTER_MUTE, COPY_BTN_MASTER_UNMUTE, COPY_BTN_NEXT_SONG,
    COPY_BTN_PANIC_ALL_NOTES_OFF, COPY_BTN_PAUSE, COPY_BTN_PLAY, COPY_BTN_PREV_SONG, COPY_BTN_STOP,
    COPY_HUD_BAR_LABEL, COPY_HUD_CUE_PREFIX, COPY_HUD_NEXT_COUNTDOWN, COPY_HUD_NEXT_SONG_PREFIX,
    COPY_SECTION_MACROS, COPY_SECTION_MASTER_METER, COPY_SECTION_SCENES, COPY_SECTION_SETLIST,
    COPY_SONG_SKIPPED, COPY_STAGE_TITLE, format_bar_beat_readout, format_countdown_beats,
    format_cpu_badge, format_macro_percent, format_master_db_readout, format_setlist_position,
    format_tempo_and_meter, format_timecode_mmss, format_unlock_progress,
};
use crate::views::stage_mode::state::StageModeState;
use crate::views::stage_mode::types::{
    KEY_STAGE_BODY_ROW, KEY_STAGE_CENTER_COLUMN, KEY_STAGE_CLEAR_CLIP_BTN, KEY_STAGE_HUD_CANVAS,
    KEY_STAGE_LIMITER_BTN, KEY_STAGE_LOCK_BTN, KEY_STAGE_MACRO_CANVAS_BASE,
    KEY_STAGE_MACRO_CARD_BASE, KEY_STAGE_MACRO_DECK, KEY_STAGE_MACRO_MINUS_BASE,
    KEY_STAGE_MACRO_PLUS_BASE, KEY_STAGE_MASTER_MUTE_BTN, KEY_STAGE_METER_CANVAS,
    KEY_STAGE_METER_PANEL, KEY_STAGE_NEXT_SONG_BTN, KEY_STAGE_PANIC_BTN, KEY_STAGE_PLAY_BTN,
    KEY_STAGE_PREV_SONG_BTN, KEY_STAGE_ROOT, KEY_STAGE_SAFETY_BAR, KEY_STAGE_SCENE_BTN_BASE,
    KEY_STAGE_SCENES_ROW, KEY_STAGE_SETLIST_PANEL, KEY_STAGE_SONG_ROW_BASE, KEY_STAGE_STOP_BTN,
    KEY_STAGE_THEME_CYCLE_BTN, StageMacroSlot, StageModeAction, StagePalette, StageViewportMetrics,
    indexed_stage_key, stage_key,
};

const MACRO_ARC_SEGMENTS: usize = 12;
const METER_SCALE_TICKS_DB: [f32; 6] = [0.0, -6.0, -12.0, -24.0, -36.0, -60.0];

fn db_to_meter_norm(db: f32) -> f32 {
    ((db.clamp(-60.0, 0.0) + 60.0) / 60.0).clamp(0.0, 1.0)
}

pub fn build_hud_canvas_commands(
    state: &StageModeState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let palette = StagePalette::for_theme(state.visual_theme);
    let w = canvas_size.x.max(360.0);
    let h = canvas_size.y.max(140.0);
    let mut cmds = Vec::with_capacity(28);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: StagePalette::to_draw2d(palette.canvas_bg),
        stroke: StagePalette::to_draw2d(palette.border),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let song_title = state
        .setlist
        .current_song()
        .map_or("未加载曲目", |s| s.title.as_str());
    let key_sig = state
        .setlist
        .current_song()
        .map_or("", |s| s.key_signature.as_str());
    let active_scene_name = state
        .setlist
        .active_scene()
        .map_or("主段落", |s| s.name.as_str());

    let title_size = if compact { 18.0 } else { 22.0 };
    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 10.0, w * 0.62, title_size + 8.0),
        format!("{song_title} · {active_scene_name}"),
        title_size,
        StagePalette::to_draw2d(palette.text_primary),
    ));

    let tempo_text = format_tempo_and_meter(
        state.transport.bpm_milli,
        state.transport.time_sig_num,
        state.transport.time_sig_den,
    );
    let tempo_line = if key_sig.is_empty() {
        tempo_text
    } else {
        format!("{tempo_text} · {key_sig}")
    };
    let tempo_size = if compact { 15.0 } else { 18.0 };
    cmds.push(Draw2dCommand::text(
        Rect::new(w * 0.62, 12.0, w * 0.36, tempo_size + 6.0),
        tempo_line,
        tempo_size,
        StagePalette::to_draw2d(palette.hud_accent),
    ));

    let divider_y = if compact { 40.0 } else { 46.0 };
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(14.0, divider_y),
        end: Vec2::new(w - 14.0, divider_y),
        color: StagePalette::to_draw2d(palette.border),
        width: 1.0,
        opacity: 0.7,
    });

    let readout_y = divider_y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, readout_y, 120.0, 16.0),
        COPY_HUD_BAR_LABEL,
        11.0,
        StagePalette::to_draw2d(palette.text_secondary),
    ));

    let big_font = if compact { 34.0 } else { 44.0 };
    let bar_text = format_bar_beat_readout(
        state.transport.bar,
        state.transport.beat,
        state.transport.sixteenth,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, readout_y + 16.0, w * 0.52, big_font + 8.0),
        bar_text,
        big_font,
        StagePalette::to_draw2d(palette.hud_accent),
    ));

    let timecode_font = if compact { 20.0 } else { 26.0 };
    cmds.push(Draw2dCommand::text(
        Rect::new(w * 0.56, readout_y + 18.0, w * 0.40, timecode_font + 6.0),
        format_timecode_mmss(state.transport.elapsed_secs),
        timecode_font,
        StagePalette::to_draw2d(palette.text_primary),
    ));

    let beat_count = usize::from(state.transport.time_sig_num.clamp(2, 8));
    let beat_block_y = readout_y + if compact { 58.0 } else { 70.0 };
    let beat_block_h = if compact { 12.0 } else { 15.0 };
    let beat_area_w = (w - 28.0).max(160.0);
    let beat_gap = 6.0;
    let beat_w = ((beat_area_w - beat_gap * (beat_count.saturating_sub(1) as f32))
        / beat_count as f32)
        .max(16.0);
    let active_beat_idx = usize::from(state.transport.beat.saturating_sub(1)) % beat_count;
    for idx in 0..beat_count {
        let bx = 14.0 + idx as f32 * (beat_w + beat_gap);
        let fill = if idx == active_beat_idx {
            palette.beat_active
        } else {
            palette.beat_idle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, beat_block_y, beat_w, beat_block_h),
            radii: [3.0; 4],
            fill: StagePalette::to_draw2d(fill),
            stroke: StagePalette::to_draw2d(palette.border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
    }

    let countdown_y = beat_block_y + beat_block_h + 8.0;
    let total_beats = state.transport.total_transition_beats.max(1) as f32;
    let elapsed_ratio =
        1.0 - (state.transport.next_transition_beats as f32 / total_beats).clamp(0.0, 1.0);
    let progress_bar_w = (w - 28.0).max(160.0);
    let progress_h = if compact { 8.0 } else { 10.0 };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(14.0, countdown_y, progress_bar_w, progress_h),
        radii: [4.0; 4],
        fill: StagePalette::to_draw2d(palette.beat_idle),
        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            14.0,
            countdown_y,
            (progress_bar_w * elapsed_ratio).max(6.0),
            progress_h,
        ),
        radii: [4.0; 4],
        fill: StagePalette::to_draw2d(palette.hud_accent),
        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let footer_y = countdown_y + progress_h + 6.0;
    let next_song_label = state
        .setlist
        .next_song()
        .map(|s| format!("{COPY_HUD_NEXT_SONG_PREFIX}：{}", s.title))
        .unwrap_or_else(|| format!("{COPY_HUD_NEXT_COUNTDOWN}：压轴曲目"));
    let countdown_text = format_countdown_beats(state.transport.next_transition_beats);
    let cue_note = state
        .setlist
        .current_song()
        .map_or("", |s| s.cue_note.as_str());

    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, footer_y, w * 0.54, 18.0),
        format!("{COPY_HUD_CUE_PREFIX}：{cue_note}"),
        if compact { 11.5 } else { 13.0 },
        StagePalette::to_draw2d(palette.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(w * 0.56, footer_y, w * 0.42, 18.0),
        format!("{next_song_label} · {countdown_text}"),
        if compact { 11.0 } else { 12.0 },
        StagePalette::to_draw2d(palette.text_secondary),
    ));

    cmds
}

pub fn build_master_meter_canvas_commands(
    state: &StageModeState,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let palette = StagePalette::for_theme(state.visual_theme);
    let w = canvas_size.x.max(108.0);
    let h = canvas_size.y.max(200.0);
    let mut cmds = Vec::with_capacity(42);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: StagePalette::to_draw2d(palette.canvas_bg),
        stroke: StagePalette::to_draw2d(palette.border),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let clip_h = 10.0;
    let top_pad = 10.0;
    let bottom_pad = 22.0;
    let bar_y = top_pad + clip_h + 6.0;
    let bar_h = (h - bar_y - bottom_pad).max(80.0);
    let scale_col_w = 34.0;
    let bar_w = ((w - scale_col_w - 30.0) * 0.5).clamp(20.0, 44.0);
    let left_x = 10.0;
    let right_x = left_x + bar_w + 8.0;
    let scale_x = right_x + bar_w + 6.0;

    for tick_db in METER_SCALE_TICKS_DB {
        let norm = db_to_meter_norm(tick_db);
        let y = bar_y + bar_h * (1.0 - norm);
        let tick_color = if tick_db >= -3.0 {
            palette.meter_clip
        } else if tick_db >= -12.0 {
            palette.meter_warn
        } else {
            palette.text_secondary
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(scale_x, y),
            end: Vec2::new((scale_x + 6.0).min(w - 22.0), y),
            color: StagePalette::to_draw2d(tick_color),
            width: 1.2,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(scale_x + 8.0, (y - 6.0).max(2.0), 28.0, 12.0),
            format!("{tick_db:.0}"),
            9.5,
            StagePalette::to_draw2d(palette.text_secondary),
        ));
    }

    let channels = [
        (
            left_x,
            "L",
            if state.master_muted {
                -60.0
            } else {
                state.meter.left_peak_db
            },
            if state.master_muted {
                -60.0
            } else {
                state.meter.left_hold_db
            },
            state.meter.left_clipped,
        ),
        (
            right_x,
            "R",
            if state.master_muted {
                -60.0
            } else {
                state.meter.right_peak_db
            },
            if state.master_muted {
                -60.0
            } else {
                state.meter.right_hold_db
            },
            state.meter.right_clipped,
        ),
    ];

    let warn_norm = db_to_meter_norm(-12.0);
    let clip_norm = db_to_meter_norm(-3.0);

    for (x, ch_label, peak_db, hold_db, clipped) in channels {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, top_pad, bar_w, clip_h),
            radii: [3.0; 4],
            fill: StagePalette::to_draw2d(if clipped {
                palette.meter_clip
            } else {
                palette.beat_idle
            }),
            stroke: StagePalette::to_draw2d(palette.border),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, bar_y, bar_w, bar_h),
            radii: [3.0; 4],
            fill: StagePalette::to_draw2d(palette.panel_bg),
            stroke: StagePalette::to_draw2d(palette.border),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let peak_norm = db_to_meter_norm(peak_db);
        let safe_end = peak_norm.min(warn_norm);
        if safe_end > 0.001 {
            let seg_h = bar_h * safe_end;
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x + 2.0, bar_y + bar_h - seg_h, bar_w - 4.0, seg_h),
                fill: StagePalette::to_draw2d(palette.meter_safe),
                stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                stroke_width: 0.0,
                opacity: 0.95,
            });
        }

        if peak_norm > warn_norm {
            let warn_end = peak_norm.min(clip_norm);
            let seg_h = bar_h * (warn_end - warn_norm);
            let seg_y = bar_y + bar_h * (1.0 - warn_end);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x + 2.0, seg_y, bar_w - 4.0, seg_h.max(1.0)),
                fill: StagePalette::to_draw2d(palette.meter_warn),
                stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                stroke_width: 0.0,
                opacity: 0.98,
            });
        }

        if peak_norm > clip_norm {
            let seg_h = bar_h * (peak_norm - clip_norm);
            let seg_y = bar_y + bar_h * (1.0 - peak_norm);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x + 2.0, seg_y, bar_w - 4.0, seg_h.max(1.0)),
                fill: StagePalette::to_draw2d(palette.meter_clip),
                stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        let hold_norm = db_to_meter_norm(hold_db);
        let hold_y = bar_y + bar_h * (1.0 - hold_norm);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x + 1.0, hold_y),
            end: Vec2::new(x + bar_w - 1.0, hold_y),
            color: StagePalette::to_draw2d(palette.text_primary),
            width: 2.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(x, bar_y + bar_h + 4.0, bar_w, 16.0),
            ch_label,
            11.0,
            StagePalette::to_draw2d(palette.text_primary),
        ));
    }

    cmds
}

pub fn build_macro_card_canvas_commands(
    slot: &StageMacroSlot,
    palette: StagePalette,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(60.0);
    let h = canvas_size.y.max(48.0);
    let mut cmds = Vec::with_capacity(6);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: StagePalette::to_draw2d(palette.canvas_bg),
        stroke: StagePalette::to_draw2d(palette.border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let radius = (w.min(h) * 0.40).clamp(14.0, 26.0);
    let center = Vec2::new(w * 0.5, h * 0.56);
    let start_angle = 0.75 * PI;
    let sweep = 1.5 * PI;

    let mut track_pts = Vec::with_capacity(MACRO_ARC_SEGMENTS + 1);
    for step in 0..=MACRO_ARC_SEGMENTS {
        let t = step as f32 / MACRO_ARC_SEGMENTS as f32;
        let angle = start_angle + sweep * t;
        track_pts.push(Vec2::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: track_pts,
        color: StagePalette::to_draw2d(palette.macro_arc_track),
        width: 4.0,
        closed: false,
        opacity: 1.0,
    });

    let active_steps = ((slot.value_norm.clamp(0.0, 1.0) * MACRO_ARC_SEGMENTS as f32).ceil()
        as usize)
        .clamp(1, MACRO_ARC_SEGMENTS);
    let mut fill_pts = Vec::with_capacity(active_steps + 1);
    for step in 0..=active_steps {
        let t = (slot.value_norm.clamp(0.0, 1.0)) * (step as f32 / active_steps as f32);
        let angle = start_angle + sweep * t;
        fill_pts.push(Vec2::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: fill_pts,
        color: StagePalette::to_draw2d(palette.macro_arc_fill),
        width: 4.2,
        closed: false,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(4.0, (center.y - 8.0).max(2.0), w - 8.0, 16.0),
        format_macro_percent(slot.value_norm),
        12.0,
        StagePalette::to_draw2d(palette.text_primary),
    ));

    cmds
}

pub fn build_stage_mode_view(
    state: &StageModeState,
    metrics: StageViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let palette = StagePalette::for_theme(state.visual_theme);
    let outer_pad = if metrics.compact { 8.0 } else { 12.0 };
    let gap = if metrics.compact { 8.0 } else { 12.0 };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width_px))
        .height(Dim::px(metrics.viewport_height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(outer_pad, outer_pad, outer_pad, outer_pad))
        .gap(gap);

    view.container(KEY_STAGE_ROOT, root_desc, |root| {
        build_safety_bar(state, metrics, root);

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(metrics.body_height_px))
            .gap(gap);
        root.container(KEY_STAGE_BODY_ROW, body_desc, |body| {
            build_setlist_column(state, metrics, body);
            build_center_console(state, metrics, palette, body);
            build_master_meter_column(state, metrics, body);
        });

        root.declare_semantic(KEY_STAGE_ROOT, Role::Group, COPY_ACC_STAGE_ROOT);
    });
}

fn build_safety_bar(
    state: &StageModeState,
    metrics: StageViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(metrics.safety_bar_height_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(if metrics.compact { 6.0 } else { 10.0 });

    view.container(KEY_STAGE_SAFETY_BAR, bar_desc, |bar| {
        bar.text(
            stage_key("daw_stage_title_text"),
            COPY_STAGE_TITLE,
            TextStyle::sized(if metrics.compact { 15.0 } else { 18.0 }),
        );

        let play_label = if state.transport.playing {
            COPY_BTN_PAUSE
        } else {
            COPY_BTN_PLAY
        };
        let play_btn = ButtonDesc::new(Rect::ZERO, play_label)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(play_label);
        bar.button_action(KEY_STAGE_PLAY_BTN, play_btn, StageModeAction::TogglePlay);

        let stop_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_STOP)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_STOP);
        bar.button_action(KEY_STAGE_STOP_BTN, stop_btn, StageModeAction::Stop);

        let (lock_btn_label, lock_action) = if state.lock_guard.locked {
            let label = if state.lock_guard.holding_unlock {
                format_unlock_progress(state.lock_guard.hold_progress())
            } else {
                COPY_BTN_LOCK_HOLD_UNLOCK.to_string()
            };
            (label, StageModeAction::BeginUnlockHold)
        } else {
            (
                COPY_BTN_LOCK_ENGAGE.to_string(),
                StageModeAction::EngageStageLock,
            )
        };
        let lock_btn = ButtonDesc::new(Rect::ZERO, lock_btn_label.clone())
            .with_variant(if state.lock_guard.locked {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(lock_btn_label);
        bar.button_action(KEY_STAGE_LOCK_BTN, lock_btn, lock_action);

        bar.badge(
            stage_key("daw_stage_lock_badge"),
            BadgeDesc::label(if state.lock_guard.locked {
                COPY_BADGE_LOCKED
            } else {
                COPY_BADGE_UNLOCKED
            }),
        );

        let panic_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_PANIC_ALL_NOTES_OFF)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_BTN_PANIC_ALL_NOTES_OFF);
        bar.button_action(
            KEY_STAGE_PANIC_BTN,
            panic_btn,
            StageModeAction::TriggerAllNotesOff,
        );

        let cpu_level = state.cpu_alert_level();
        bar.badge(
            stage_key("daw_stage_cpu_badge"),
            BadgeDesc::label(format_cpu_badge(
                state.meter.cpu_load_percent,
                cpu_level.label(),
            )),
        );

        let theme_btn = ButtonDesc::new(Rect::ZERO, state.visual_theme.label())
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(state.visual_theme.label());
        bar.button_action(
            KEY_STAGE_THEME_CYCLE_BTN,
            theme_btn,
            StageModeAction::CycleVisualTheme,
        );

        bar.declare_semantic(KEY_STAGE_SAFETY_BAR, Role::Group, COPY_ACC_SAFETY_BAR);
    });
}

fn build_setlist_column(
    state: &StageModeState,
    metrics: StageViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.setlist_width_px))
        .height(Dim::px(metrics.body_height_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 8.0, 8.0, 8.0))
        .gap(if metrics.compact { 6.0 } else { 8.0 });

    view.container(KEY_STAGE_SETLIST_PANEL, col_desc, |col| {
        let hdr_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        col.container(stage_key("daw_stage_setlist_header"), hdr_desc, |hdr| {
            hdr.text(
                stage_key("daw_stage_setlist_title"),
                COPY_SECTION_SETLIST,
                TextStyle::sized(if metrics.compact { 13.5 } else { 15.0 }),
            );
            hdr.badge(
                stage_key("daw_stage_setlist_pos"),
                BadgeDesc::label(format_setlist_position(
                    state.setlist.current_index + 1,
                    state.setlist.len().max(1),
                )),
            );
        });

        let nav_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        col.container(stage_key("daw_stage_setlist_nav"), nav_desc, |nav| {
            let prev_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_PREV_SONG)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_PREV_SONG);
            nav.button_action(KEY_STAGE_PREV_SONG_BTN, prev_btn, StageModeAction::PrevSong);

            let next_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_NEXT_SONG)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_NEXT_SONG);
            nav.button_action(KEY_STAGE_NEXT_SONG_BTN, next_btn, StageModeAction::NextSong);
        });

        col.badge(
            stage_key("daw_stage_seamless_badge"),
            BadgeDesc::label(state.setlist.seamless_transition_hint()),
        );

        let (start_idx, end_idx) = state.setlist.visible_window(metrics.visible_setlist_rows);
        let list_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(4.0);
        col.container(stage_key("daw_stage_song_list"), list_desc, |list| {
            for idx in start_idx..end_idx {
                let song = &state.setlist.songs[idx];
                let is_current = idx == state.setlist.current_index;
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .fill(if is_current {
                        Token::ACCENT_SOFT.raw()
                    } else {
                        Token::SURFACE_SUNKEN.raw()
                    })
                    .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
                    .gap(6.0);
                list.container(
                    indexed_stage_key(KEY_STAGE_SONG_ROW_BASE, idx),
                    row_desc,
                    |row| {
                        let select_btn =
                            ButtonDesc::new(Rect::ZERO, format!("{:02}. {}", idx + 1, song.title))
                                .with_variant(if is_current {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Subtle
                                })
                                .compact()
                                .with_accessible_name(format!("切换至曲目 {}", song.title));
                        row.button_action(
                            indexed_stage_key(stage_key("daw_stage_song_btn"), idx),
                            select_btn,
                            StageModeAction::SelectSong(idx),
                        );
                        let status_text = if song.skipped {
                            COPY_SONG_SKIPPED
                        } else {
                            song.preload_state.label()
                        };
                        row.badge(
                            indexed_stage_key(stage_key("daw_stage_song_badge"), idx),
                            BadgeDesc::label(status_text),
                        );
                    },
                );
            }
        });

        col.text(
            stage_key("daw_stage_scenes_title"),
            COPY_SECTION_SCENES,
            TextStyle::sized(if metrics.compact { 12.5 } else { 14.0 }),
        );

        let scenes_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        col.container(KEY_STAGE_SCENES_ROW, scenes_desc, |scenes_row| {
            if let Some(song) = state.setlist.current_song() {
                let max_scenes = if metrics.compact { 3 } else { 4 };
                for (scene_idx, scene) in song.scenes.iter().take(max_scenes).enumerate() {
                    let is_active = scene_idx == state.setlist.active_scene_index;
                    let slot_desc = RawNodeDesc::container()
                        .column()
                        .width(Dim::px(metrics.scene_button_width_px))
                        .height(Dim::px(metrics.scene_button_height_px))
                        .fill(if is_active {
                            Token::ACCENT_SOFT.raw()
                        } else {
                            Token::SURFACE_SUNKEN.raw()
                        })
                        .padding(Edges::ltrb(4.0, 4.0, 4.0, 4.0));
                    scenes_row.container(
                        indexed_stage_key(KEY_STAGE_SCENE_BTN_BASE, scene_idx),
                        slot_desc,
                        |slot| {
                            let btn = ButtonDesc::new(Rect::ZERO, scene.name.clone())
                                .with_variant(if is_active {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Subtle
                                })
                                .with_accessible_name(format!("触发场景 {}", scene.name));
                            slot.button_action(
                                indexed_stage_key(stage_key("daw_stage_scene_action"), scene_idx),
                                btn,
                                StageModeAction::TriggerScene(scene_idx),
                            );
                        },
                    );
                }
            }
        });

        col.declare_semantic(KEY_STAGE_SETLIST_PANEL, Role::Group, COPY_ACC_SETLIST_PANEL);
    });
}

fn build_center_console(
    state: &StageModeState,
    metrics: StageViewportMetrics,
    palette: StagePalette,
    view: &mut ViewBuilder<'_>,
) {
    let center_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.center_width_px))
        .height(Dim::px(metrics.body_height_px))
        .gap(if metrics.compact { 6.0 } else { 10.0 });

    view.container(KEY_STAGE_CENTER_COLUMN, center_desc, |center| {
        let hud_cmds = build_hud_canvas_commands(state, metrics.hud_canvas_size, metrics.compact);
        center.canvas_draw_list(
            KEY_STAGE_HUD_CANVAS,
            Some(metrics.hud_canvas_size),
            hud_cmds,
        );
        center.declare_semantic(KEY_STAGE_HUD_CANVAS, Role::Group, COPY_ACC_HUD_CANVAS);

        let macro_deck_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
            .gap(if metrics.compact { 6.0 } else { 8.0 });

        center.container(KEY_STAGE_MACRO_DECK, macro_deck_desc, |deck| {
            let hdr_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0);
            deck.container(stage_key("daw_stage_macro_hdr"), hdr_desc, |hdr| {
                hdr.text(
                    stage_key("daw_stage_macro_title"),
                    COPY_SECTION_MACROS,
                    TextStyle::sized(if metrics.compact { 13.0 } else { 15.0 }),
                );
                hdr.badge(
                    stage_key("daw_stage_notice_badge"),
                    BadgeDesc::label(state.status_notice.clone()),
                );
            });

            for row_idx in 0..2 {
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(if metrics.compact { 6.0 } else { 8.0 });
                deck.container(
                    indexed_stage_key(stage_key("daw_stage_macro_row"), row_idx),
                    row_desc,
                    |row| {
                        for col_idx in 0..4 {
                            let slot_idx = row_idx * 4 + col_idx;
                            let slot = &state.macros[slot_idx];
                            build_macro_quick_card(slot, metrics, palette, row);
                        }
                    },
                );
            }

            deck.declare_semantic(KEY_STAGE_MACRO_DECK, Role::Group, COPY_ACC_MACRO_DECK);
        });
    });
}

fn build_macro_quick_card(
    slot: &StageMacroSlot,
    metrics: StageViewportMetrics,
    palette: StagePalette,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.macro_card_width_px))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(6.0, 5.0, 6.0, 5.0))
        .gap(4.0);

    view.container(
        indexed_stage_key(KEY_STAGE_MACRO_CARD_BASE, slot.index),
        card_desc,
        |card| {
            card.text(
                indexed_stage_key(stage_key("daw_stage_macro_name"), slot.index),
                slot.name.clone(),
                TextStyle::sized(if metrics.compact { 11.5 } else { 12.5 }),
            );

            let cmds = build_macro_card_canvas_commands(slot, palette, metrics.macro_canvas_size);
            let canvas_key = indexed_stage_key(KEY_STAGE_MACRO_CANVAS_BASE, slot.index);
            card.canvas_draw_list(canvas_key, Some(metrics.macro_canvas_size), cmds);
            card.declare_semantic(
                canvas_key,
                Role::Slider,
                format!("{} {}", slot.name, format_macro_percent(slot.value_norm)),
            );

            let btn_row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(4.0);
            card.container(
                indexed_stage_key(stage_key("daw_stage_macro_btns"), slot.index),
                btn_row_desc,
                |btns| {
                    let minus_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_MACRO_MINUS)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("降低 {}", slot.name));
                    btns.button_action(
                        indexed_stage_key(KEY_STAGE_MACRO_MINUS_BASE, slot.index),
                        minus_btn,
                        StageModeAction::NudgeMacro {
                            slot: slot.index,
                            delta: -0.05,
                        },
                    );
                    let plus_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_MACRO_PLUS)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("提高 {}", slot.name));
                    btns.button_action(
                        indexed_stage_key(KEY_STAGE_MACRO_PLUS_BASE, slot.index),
                        plus_btn,
                        StageModeAction::NudgeMacro {
                            slot: slot.index,
                            delta: 0.05,
                        },
                    );
                },
            );
        },
    );
}

fn build_master_meter_column(
    state: &StageModeState,
    metrics: StageViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.meter_panel_width_px))
        .height(Dim::px(metrics.body_height_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 8.0, 8.0, 8.0))
        .gap(6.0);

    view.container(KEY_STAGE_METER_PANEL, col_desc, |col| {
        col.text(
            stage_key("daw_stage_meter_title"),
            COPY_SECTION_MASTER_METER,
            TextStyle::sized(if metrics.compact { 13.0 } else { 15.0 }),
        );

        let meter_cmds = build_master_meter_canvas_commands(state, metrics.meter_canvas_size);
        col.canvas_draw_list(
            KEY_STAGE_METER_CANVAS,
            Some(metrics.meter_canvas_size),
            meter_cmds,
        );
        col.declare_semantic(KEY_STAGE_METER_CANVAS, Role::Group, COPY_ACC_MASTER_METER);

        col.text(
            stage_key("daw_stage_meter_db"),
            format_master_db_readout(state.meter.left_peak_db, state.meter.right_peak_db),
            TextStyle::sized(11.0),
        );

        let clipped = state.meter.left_clipped || state.meter.right_clipped;
        col.badge(
            stage_key("daw_stage_clip_badge"),
            BadgeDesc::label(if clipped {
                COPY_BADGE_CLIP_ALERT
            } else {
                COPY_BADGE_SAFE_HEADROOM
            }),
        );

        let mute_label = if state.master_muted {
            COPY_BTN_MASTER_UNMUTE
        } else {
            COPY_BTN_MASTER_MUTE
        };
        let mute_btn = ButtonDesc::new(Rect::ZERO, mute_label)
            .with_variant(if state.master_muted {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(mute_label);
        col.button_action(
            KEY_STAGE_MASTER_MUTE_BTN,
            mute_btn,
            StageModeAction::ToggleMasterMute,
        );

        let limiter_label = if state.master_limiter_enabled {
            COPY_BTN_LIMITER_ON
        } else {
            COPY_BTN_LIMITER_OFF
        };
        let limiter_btn = ButtonDesc::new(Rect::ZERO, limiter_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(limiter_label);
        col.button_action(
            KEY_STAGE_LIMITER_BTN,
            limiter_btn,
            StageModeAction::ToggleMasterLimiter,
        );

        if clipped {
            let clear_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CLEAR_CLIP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_CLEAR_CLIP);
            col.button_action(
                KEY_STAGE_CLEAR_CLIP_BTN,
                clear_btn,
                StageModeAction::ClearMeterClips,
            );
        }
    });
}

pub struct StageModeHarnessApp {
    pub initial_state: StageModeState,
    pub metrics: StageViewportMetrics,
}

impl StageModeHarnessApp {
    pub fn new(state: StageModeState, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            initial_state: state,
            metrics: StageViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for StageModeHarnessApp {
    type State = StageModeState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<StageModeAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_stage_mode_view(state, self.metrics, builder);
    }
}
