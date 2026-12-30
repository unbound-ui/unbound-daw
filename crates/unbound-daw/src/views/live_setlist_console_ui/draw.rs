use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::live_setlist_console_ui::copy::{
    COPY_BADGE_ARMED, COPY_BADGE_PLAYING, COPY_CONTROL_ARM_NEXT, COPY_CONTROL_MODE_PREFIX,
    COPY_CONTROL_SWITCH_NOW, COPY_CUE_CURRENT_LABEL, COPY_CUE_NEXT_LABEL, COPY_CUE_NONE,
    COPY_HEADER_TITLE, COPY_HINT_DEGRADED_WARN, COPY_HINT_LOADING_WAIT, COPY_HINT_READY_SWITCH,
    COPY_QUEUE_EMPTY, COPY_QUEUE_TITLE, COPY_ROOT_ACCESSIBILITY, COPY_SHOW_LOCK_ACTION_LOCK,
    COPY_SHOW_LOCK_ACTION_UNLOCK, COPY_SHOW_LOCK_ACTIVE, COPY_SHOW_LOCK_UNLOCKED,
    COPY_STATUS_LOCK_GUARD, COPY_STATUS_NO_ARMED, format_armed_song, format_bpm,
    format_countdown_bars, format_crossfade_ms, format_key, format_latency_ms, format_meter,
    format_window_summary,
};
use crate::views::live_setlist_console_ui::layout::{LiveSetlistConsoleLayout, compute_layout};
use crate::views::live_setlist_console_ui::state::{LiveSetlistConsoleState, PreloadSlotState};
use crate::views::live_setlist_console_ui::theme::LiveSetlistConsolePalette;
use crate::views::studio_theme::ssot::DawThemeId;

pub const PRIMITIVE_BUDGET_CAP: usize = 1150;

const fn console_key(name: &str) -> u64 {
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

pub const KEY_LIVE_SETLIST_ROOT: u64 = console_key("daw_live_setlist_console_root");
pub const KEY_LIVE_SETLIST_CANVAS: u64 = console_key("daw_live_setlist_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveSetlistConsoleMetrics {
    pub total_primitives: usize,
    pub status_bar_primitives: usize,
    pub queue_primitives: usize,
    pub teleprompter_primitives: usize,
    pub control_strip_primitives: usize,
    pub rendered_song_rows: usize,
    pub rendered_cue_chips: usize,
    pub within_budget: bool,
}

#[must_use]
pub fn render_live_setlist_console(
    state: &LiveSetlistConsoleState,
    bounds: Rect,
    theme_id: DawThemeId,
) -> (
    Vec<Draw2dCommand>,
    LiveSetlistConsoleMetrics,
    LiveSetlistConsoleLayout,
) {
    let palette = LiveSetlistConsolePalette::for_theme(theme_id);
    let layout = compute_layout(state, bounds);
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::Rect {
        rect: bounds,
        fill: palette.canvas_bg,
        stroke: palette.border_subtle,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let before_status = cmds.len();
    draw_status_bar(&mut cmds, state, &layout, &palette);
    let status_bar_primitives = cmds.len() - before_status;

    let before_queue = cmds.len();
    draw_song_queue(&mut cmds, state, &layout, &palette);
    let queue_primitives = cmds.len() - before_queue;

    let before_tele = cmds.len();
    draw_teleprompter(&mut cmds, state, &layout, &palette);
    let teleprompter_primitives = cmds.len() - before_tele;

    let before_strip = cmds.len();
    draw_control_strip(&mut cmds, state, &layout, &palette);
    let control_strip_primitives = cmds.len() - before_strip;

    cmds.truncate(PRIMITIVE_BUDGET_CAP);
    let total_primitives = cmds.len();
    let metrics = LiveSetlistConsoleMetrics {
        total_primitives,
        status_bar_primitives,
        queue_primitives,
        teleprompter_primitives,
        control_strip_primitives,
        rendered_song_rows: layout.song_rows.len(),
        rendered_cue_chips: layout.cue_chips.len(),
        within_budget: total_primitives <= PRIMITIVE_BUDGET_CAP,
    };
    (cmds, metrics, layout)
}

pub fn build_live_setlist_console_view(
    state: &LiveSetlistConsoleState,
    bounds: Rect,
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) -> LiveSetlistConsoleMetrics {
    let (cmds, metrics, _layout) = render_live_setlist_console(state, bounds, theme_id);
    let vp_size = Vec2::new(bounds.width, bounds.height);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(vp_size.x))
        .height(Dim::px(vp_size.y))
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_LIVE_SETLIST_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_LIVE_SETLIST_CANVAS, Some(vp_size), cmds);
        root.declare_semantic(
            KEY_LIVE_SETLIST_CANVAS,
            Role::Region,
            COPY_ROOT_ACCESSIBILITY,
        );
    });
    view.declare_semantic(KEY_LIVE_SETLIST_ROOT, Role::Region, COPY_ROOT_ACCESSIBILITY);
    metrics
}

fn draw_status_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LiveSetlistConsoleState,
    layout: &LiveSetlistConsoleLayout,
    palette: &LiveSetlistConsolePalette,
) {
    let bar = layout.status_bar;
    cmds.push(Draw2dCommand::Rect {
        rect: bar,
        fill: palette.panel_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_text = state
        .active_song()
        .map_or_else(|| COPY_HEADER_TITLE.to_string(), |s| s.title.clone());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bar.x + 16.0,
            bar.y + 8.0,
            bar.width * 0.28,
            bar.height - 16.0,
        ),
        title_text,
        18.0,
        palette.text_primary,
    ));

    let meta_text = state.active_song().map_or_else(
        || format_latency_ms(state.total_latency_ms),
        |s| {
            format!(
                "{}  {}  {}",
                format_bpm(s.bpm),
                format_meter(s.meter_numerator, s.meter_denominator),
                format_key(&s.key_name)
            )
        },
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bar.x + bar.width * 0.30,
            bar.y + 10.0,
            bar.width * 0.34,
            bar.height - 20.0,
        ),
        meta_text,
        14.0,
        palette.lcd_digits,
    ));

    let latency_rect = Rect::new(
        bar.x + bar.width * 0.65,
        bar.y + 10.0,
        bar.width * 0.18,
        bar.height - 20.0,
    );
    let latency_color = if state.total_latency_ms > 10.0 {
        palette.status_warning
    } else {
        palette.status_success
    };
    cmds.push(Draw2dCommand::text(
        latency_rect,
        format_latency_ms(state.total_latency_ms),
        13.0,
        latency_color,
    ));

    let lock_fill = if state.show_locked {
        palette.status_warning_soft
    } else {
        palette.card_bg
    };
    let lock_stroke = if state.show_locked {
        palette.status_warning
    } else {
        palette.border_control
    };
    let lock_label = if state.show_locked {
        COPY_SHOW_LOCK_ACTIVE
    } else {
        COPY_SHOW_LOCK_UNLOCKED
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.lock_badge_button,
        radii: [6.0; 4],
        fill: lock_fill,
        stroke: lock_stroke,
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.lock_badge_button.x + 10.0,
            layout.lock_badge_button.y + 6.0,
            (layout.lock_badge_button.width - 20.0).max(20.0),
            (layout.lock_badge_button.height - 12.0).max(12.0),
        ),
        lock_label.to_string(),
        13.0,
        lock_stroke,
    ));
}

fn draw_song_queue(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LiveSetlistConsoleState,
    layout: &LiveSetlistConsoleLayout,
    palette: &LiveSetlistConsolePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.queue_panel,
        radii: [8.0; 4],
        fill: palette.panel_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.queue_header.x,
            layout.queue_header.y,
            layout.queue_header.width * 0.52,
            layout.queue_header.height,
        ),
        COPY_QUEUE_TITLE.to_string(),
        15.0,
        palette.text_primary,
    ));

    let window_text = if layout.filtered_total == 0 {
        COPY_QUEUE_EMPTY.to_string()
    } else {
        format_window_summary(
            layout.window_start + 1,
            layout.window_end,
            layout.filtered_total,
        )
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.queue_header.x + layout.queue_header.width * 0.52,
            layout.queue_header.y + 2.0,
            layout.queue_header.width * 0.48,
            layout.queue_header.height - 4.0,
        ),
        window_text,
        12.0,
        palette.text_secondary,
    ));

    for tab in &layout.filter_tabs {
        let selected = tab.filter == state.filter;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab.rect,
            radii: [5.0; 4],
            fill: if selected {
                palette.selection_fill
            } else {
                palette.card_bg
            },
            stroke: if selected {
                palette.selection_border
            } else {
                palette.border_control
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab.rect.x + 8.0,
                tab.rect.y + 4.0,
                (tab.rect.width - 16.0).max(16.0),
                (tab.rect.height - 8.0).max(10.0),
            ),
            tab.filter.label().to_string(),
            12.0,
            if selected {
                palette.text_primary
            } else {
                palette.text_secondary
            },
        ));
    }

    if layout.song_rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.queue_header.x + 8.0,
                layout.queue_header.y + 84.0,
                layout.queue_header.width - 16.0,
                28.0,
            ),
            COPY_QUEUE_EMPTY.to_string(),
            13.0,
            palette.text_secondary,
        ));
        return;
    }

    for row in &layout.song_rows {
        let Some(song) = state.songs.get(row.song_index) else {
            continue;
        };
        let is_active = row.song_index == state.active_song_index;
        let is_armed = state.armed_song_index == Some(row.song_index);
        let fill = if is_active {
            palette.selection_fill
        } else if is_armed {
            palette.accent_soft
        } else {
            palette.card_bg
        };
        let stroke = if is_active {
            palette.selection_border
        } else if is_armed {
            palette.accent_primary
        } else {
            palette.border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row.rect,
            radii: [5.0; 4],
            fill,
            stroke,
            stroke_width: if is_active || is_armed { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        let badge = if is_active {
            COPY_BADGE_PLAYING
        } else if is_armed {
            COPY_BADGE_ARMED
        } else {
            song.preload_state.label()
        };
        let row_label = format!("{:02}  {}", song.order_number, song.title);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.rect.x + 8.0,
                row.rect.y + 3.0,
                (row.rect.width * 0.68 - 8.0).max(40.0),
                (row.rect.height - 10.0).max(12.0),
            ),
            row_label,
            12.5,
            palette.text_primary,
        ));

        let badge_color = preload_color(song.preload_state, is_active, is_armed, palette);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.rect.x + row.rect.width * 0.68,
                row.rect.y + 3.0,
                (row.rect.width * 0.30).max(32.0),
                (row.rect.height - 10.0).max(12.0),
            ),
            badge.to_string(),
            11.5,
            badge_color,
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row.progress_track,
            radii: [2.0; 4],
            fill: palette.meter_track,
            stroke: palette.border_subtle,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = row.progress_track.width * song.clamped_progress();
        if fill_w > 1.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    row.progress_track.x,
                    row.progress_track.y,
                    fill_w,
                    row.progress_track.height,
                ),
                radii: [2.0; 4],
                fill: badge_color,
                stroke: badge_color,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}

fn draw_teleprompter(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LiveSetlistConsoleState,
    layout: &LiveSetlistConsoleLayout,
    palette: &LiveSetlistConsolePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.teleprompter_panel,
        radii: [8.0; 4],
        fill: palette.panel_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.cue_current_card,
        radii: [10.0; 4],
        fill: palette.lcd_bg,
        stroke: palette.lcd_border,
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let current_title = state
        .active_cue()
        .map_or_else(|| COPY_CUE_NONE.to_string(), |c| c.label.clone());
    let current_line = state
        .active_cue()
        .map_or_else(|| COPY_CUE_NONE.to_string(), |c| c.summary_line.clone());

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.cue_current_card.x + 18.0,
            layout.cue_current_card.y + 12.0,
            layout.cue_current_card.width * 0.5,
            22.0,
        ),
        COPY_CUE_CURRENT_LABEL.to_string(),
        13.0,
        palette.lcd_label,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.cue_current_card.x + layout.cue_current_card.width * 0.55,
            layout.cue_current_card.y + 12.0,
            layout.cue_current_card.width * 0.42 - 18.0,
            22.0,
        ),
        format_countdown_bars(state.cue_countdown_bars),
        14.0,
        palette.status_warning,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.cue_current_card.x + 18.0,
            layout.cue_current_card.y + 40.0,
            layout.cue_current_card.width - 36.0,
            46.0,
        ),
        current_title,
        32.0,
        palette.lcd_digits,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.cue_current_card.x + 18.0,
            layout.cue_current_card.y + 92.0,
            layout.cue_current_card.width - 36.0,
            (layout.cue_current_card.height - 104.0).max(20.0),
        ),
        current_line,
        18.0,
        palette.text_primary,
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.cue_progress_track,
        radii: [5.0; 4],
        fill: palette.meter_track,
        stroke: palette.border_subtle,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let prog_w = layout.cue_progress_track.width * state.clamped_cue_progress();
    if prog_w > 1.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                layout.cue_progress_track.x,
                layout.cue_progress_track.y,
                prog_w,
                layout.cue_progress_track.height,
            ),
            radii: [5.0; 4],
            fill: palette.accent_primary,
            stroke: palette.accent_primary,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.cue_next_card,
        radii: [8.0; 4],
        fill: palette.card_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let next_title = state
        .next_cue()
        .map_or_else(|| COPY_CUE_NONE.to_string(), |c| c.label.clone());
    let next_line = state.next_cue().map_or_else(
        || COPY_HINT_READY_SWITCH.to_string(),
        |c| c.summary_line.clone(),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.cue_next_card.x + 16.0,
            layout.cue_next_card.y + 8.0,
            layout.cue_next_card.width - 32.0,
            20.0,
        ),
        format!("{COPY_CUE_NEXT_LABEL}: {next_title}"),
        14.0,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.cue_next_card.x + 16.0,
            layout.cue_next_card.y + 30.0,
            layout.cue_next_card.width - 32.0,
            (layout.cue_next_card.height - 38.0).max(16.0),
        ),
        next_line,
        15.0,
        palette.text_primary,
    ));

    for chip in &layout.cue_chips {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: chip.rect,
            radii: [6.0; 4],
            fill: if chip.is_active {
                palette.selection_fill
            } else {
                palette.card_bg
            },
            stroke: if chip.is_active {
                palette.selection_border
            } else {
                palette.border_control
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                chip.rect.x + 8.0,
                chip.rect.y + 7.0,
                (chip.rect.width - 16.0).max(16.0),
                (chip.rect.height - 14.0).max(12.0),
            ),
            chip.label.clone(),
            12.5,
            if chip.is_active {
                palette.text_primary
            } else {
                palette.text_secondary
            },
        ));
    }
}

fn draw_control_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LiveSetlistConsoleState,
    layout: &LiveSetlistConsoleLayout,
    palette: &LiveSetlistConsolePalette,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.control_strip,
        fill: palette.panel_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let arm_stroke = if state.show_locked {
        palette.border_subtle
    } else {
        palette.accent_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.arm_next_button,
        radii: [6.0; 4],
        fill: palette.card_bg,
        stroke: arm_stroke,
        stroke_width: 1.5,
        opacity: if state.show_locked { 0.55 } else { 1.0 },
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.arm_next_button.x + 12.0,
            layout.arm_next_button.y + 8.0,
            (layout.arm_next_button.width - 24.0).max(20.0),
            (layout.arm_next_button.height - 16.0).max(12.0),
        ),
        COPY_CONTROL_ARM_NEXT.to_string(),
        14.0,
        if state.show_locked {
            palette.text_disabled
        } else {
            palette.text_primary
        },
    ));

    let can_switch = !state.show_locked && state.armed_song().is_some();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.switch_now_button,
        radii: [6.0; 4],
        fill: if can_switch {
            palette.accent_primary
        } else {
            palette.card_bg
        },
        stroke: if can_switch {
            palette.accent_hover
        } else {
            palette.border_subtle
        },
        stroke_width: 1.5,
        opacity: if can_switch { 1.0 } else { 0.55 },
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.switch_now_button.x + 12.0,
            layout.switch_now_button.y + 8.0,
            (layout.switch_now_button.width - 24.0).max(20.0),
            (layout.switch_now_button.height - 16.0).max(12.0),
        ),
        COPY_CONTROL_SWITCH_NOW.to_string(),
        14.0,
        if can_switch {
            palette.text_on_accent
        } else {
            palette.text_disabled
        },
    ));

    let hint = if state.show_locked {
        COPY_STATUS_LOCK_GUARD
    } else if let Some(armed) = state.armed_song() {
        match armed.preload_state {
            PreloadSlotState::Ready => COPY_HINT_READY_SWITCH,
            PreloadSlotState::Loading | PreloadSlotState::Idle => COPY_HINT_LOADING_WAIT,
            PreloadSlotState::Degraded => COPY_HINT_DEGRADED_WARN,
        }
    } else {
        COPY_SHOW_LOCK_ACTION_UNLOCK
    };

    let armed_text = state.armed_song().map_or_else(
        || COPY_STATUS_NO_ARMED.to_string(),
        |s| format_armed_song(&s.title),
    );
    let summary = format!(
        "{}  |  {COPY_CONTROL_MODE_PREFIX}: {}  |  {}  |  {hint}",
        armed_text,
        state.transition_mode.label(),
        format_crossfade_ms(state.crossfade_ms)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.crossfade_readout_rect.x,
            layout.crossfade_readout_rect.y + 8.0,
            layout.crossfade_readout_rect.width,
            (layout.crossfade_readout_rect.height - 16.0).max(14.0),
        ),
        summary,
        12.5,
        palette.text_secondary,
    ));

    let _ = COPY_SHOW_LOCK_ACTION_LOCK;
}

fn preload_color(
    preload_state: PreloadSlotState,
    is_active: bool,
    is_armed: bool,
    palette: &LiveSetlistConsolePalette,
) -> Draw2dColor {
    if is_active {
        return palette.status_success;
    }
    if is_armed {
        return palette.accent_primary;
    }
    match preload_state {
        PreloadSlotState::Ready => palette.meter_green,
        PreloadSlotState::Loading => palette.meter_yellow,
        PreloadSlotState::Idle => palette.text_secondary,
        PreloadSlotState::Degraded => palette.meter_red,
    }
}
