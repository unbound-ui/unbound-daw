use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::scale_viewport_hud_ui::copy::{
    COPY_CARD_ACTIVE_TRACKS, COPY_CARD_BANDWIDTH, COPY_CARD_HIT_RATE, COPY_CARD_UNDERRUN,
    COPY_LOD_TIER_NAMES, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_LOD,
    COPY_SECTION_MATRIX, COPY_SECTION_WATERMARK, format_bandwidth_mb_s, format_memory_usage_mib,
    format_percent, watermark_level_label,
};
use crate::views::scale_viewport_hud_ui::state::{
    MAX_MONITORED_TRACKS, MemoryPressureLevel, ScaleHudState, TrackStreamStatus,
};
use crate::views::scale_viewport_hud_ui::theme_bridge::ScaleHudColors;
use crate::views::studio_theme::palette::Rgba8;

fn pressure_color(level: MemoryPressureLevel, colors: &ScaleHudColors) -> Rgba8 {
    match level {
        MemoryPressureLevel::Normal => colors.status_success,
        MemoryPressureLevel::SoftExceeded => colors.status_warning,
        MemoryPressureLevel::HardLimitReached => colors.status_error,
    }
}

fn track_tile_color(status: TrackStreamStatus, colors: &ScaleHudColors) -> Rgba8 {
    match status {
        TrackStreamStatus::Ready => colors.meter_green,
        TrackStreamStatus::Prefetching => colors.meter_yellow,
        TrackStreamStatus::Underrun => colors.meter_red,
        TrackStreamStatus::Idle => colors.meter_off,
    }
}

pub fn push_header_commands(
    state: &ScaleHudState,
    rect: Rect,
    colors: &ScaleHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let pressure = state.memory_pressure();
    let badge_color = pressure_color(pressure, colors);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ScaleHudColors::draw2d(colors.panel_bg),
        stroke: ScaleHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 280.0, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        ScaleHudColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x - 190.0).max(200.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        ScaleHudColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 152.0;
    let badge_h = 26.0;
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - badge_w - 12.0,
        rect.origin.y + (rect.size.y - badge_h) * 0.5,
        badge_w,
        badge_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: ScaleHudColors::draw2d(colors.card_bg),
        stroke: ScaleHudColors::draw2d(badge_color),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 5.0,
            badge_rect.size.x - 16.0,
            16.0,
        ),
        watermark_level_label(pressure),
        11.0,
        ScaleHudColors::draw2d(badge_color),
    ));

    cmds.len().saturating_sub(start_len)
}

pub fn push_kpi_cards_commands(
    state: &ScaleHudState,
    rect: Rect,
    colors: &ScaleHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let gap = 8.0;
    let card_w = ((rect.size.x - gap * 3.0) / 4.0).max(80.0);

    let items = [
        (
            COPY_CARD_HIT_RATE,
            format_percent(state.cache_hit_rate),
            if state.cache_hit_rate >= 0.95 {
                colors.status_success
            } else {
                colors.status_warning
            },
        ),
        (
            COPY_CARD_BANDWIDTH,
            format_bandwidth_mb_s(state.stream_bandwidth_mb_s),
            colors.accent_primary,
        ),
        (
            COPY_CARD_ACTIVE_TRACKS,
            format!("{} / {} 轨", state.active_track_count, MAX_MONITORED_TRACKS),
            colors.text_primary,
        ),
        (
            COPY_CARD_UNDERRUN,
            format!("{} 次", state.total_underruns),
            if state.total_underruns == 0 {
                colors.status_success
            } else {
                colors.status_error
            },
        ),
    ];

    for (idx, (title, value, value_color)) in items.into_iter().enumerate() {
        let card_rect = Rect::new(
            rect.origin.x + (card_w + gap) * idx as f32,
            rect.origin.y,
            card_w,
            rect.size.y,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: ScaleHudColors::draw2d(colors.card_bg),
            stroke: ScaleHudColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 10.0,
                card_rect.origin.y + 8.0,
                card_w - 20.0,
                16.0,
            ),
            title,
            10.5,
            ScaleHudColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 10.0,
                card_rect.origin.y + 30.0,
                card_w - 20.0,
                24.0,
            ),
            value,
            15.0,
            ScaleHudColors::draw2d(value_color),
        ));
    }

    cmds.len().saturating_sub(start_len)
}

pub fn push_watermark_bar_commands(
    state: &ScaleHudState,
    rect: Rect,
    colors: &ScaleHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let pressure = state.memory_pressure();
    let fill_color = pressure_color(pressure, colors);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ScaleHudColors::draw2d(colors.panel_bg),
        stroke: ScaleHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        COPY_SECTION_WATERMARK,
        11.5,
        ScaleHudColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 180.0,
            rect.origin.y + 8.0,
            168.0,
            16.0,
        ),
        format_memory_usage_mib(state.resident_memory_mib, state.hard_watermark_mib),
        11.0,
        ScaleHudColors::draw2d(colors.text_secondary),
    ));

    let bar_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 34.0,
        (rect.size.x - 24.0).max(80.0),
        16.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [4.0; 4],
        fill: ScaleHudColors::draw2d(colors.meter_track),
        stroke: ScaleHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let fill_w = (bar_rect.size.x * state.memory_fill_ratio()).clamp(0.0, bar_rect.size.x);
    if fill_w > 1.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_rect.origin.x,
                bar_rect.origin.y,
                fill_w,
                bar_rect.size.y,
            ),
            radii: [4.0; 4],
            fill: ScaleHudColors::draw2d(fill_color),
            stroke: ScaleHudColors::draw2d(fill_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let soft_x = bar_rect.origin.x + bar_rect.size.x * state.soft_marker_ratio();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(soft_x, bar_rect.origin.y - 2.0, 2.0, bar_rect.size.y + 4.0),
        radii: [1.0; 4],
        fill: ScaleHudColors::draw2d(colors.status_warning),
        stroke: ScaleHudColors::draw2d(colors.status_warning),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.len().saturating_sub(start_len)
}

pub fn push_lod_panel_commands(
    state: &ScaleHudState,
    rect: Rect,
    colors: &ScaleHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ScaleHudColors::draw2d(colors.panel_bg),
        stroke: ScaleHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 240.0, 16.0),
        COPY_SECTION_LOD,
        11.5,
        ScaleHudColors::draw2d(colors.text_primary),
    ));

    let gap = 6.0;
    let tier_count = state.lod_tiers.len().max(1);
    let inner_w = (rect.size.x - 24.0 - gap * (tier_count.saturating_sub(1) as f32)).max(60.0);
    let item_w = inner_w / tier_count as f32;
    let item_y = rect.origin.y + 30.0;
    let item_h = (rect.size.y - 40.0).max(40.0);

    for (idx, tier) in state.lod_tiers.iter().enumerate() {
        let item_rect = Rect::new(
            rect.origin.x + 12.0 + (item_w + gap) * idx as f32,
            item_y,
            item_w,
            item_h,
        );
        let stroke = if tier.active_in_viewport {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        let fill = if tier.active_in_viewport {
            colors.accent_soft
        } else {
            colors.card_bg
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: item_rect,
            radii: [5.0; 4],
            fill: ScaleHudColors::draw2d(fill),
            stroke: ScaleHudColors::draw2d(stroke),
            stroke_width: if tier.active_in_viewport { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        let label = COPY_LOD_TIER_NAMES
            .get(idx)
            .copied()
            .unwrap_or(COPY_LOD_TIER_NAMES[0]);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                item_rect.origin.x + 6.0,
                item_rect.origin.y + 6.0,
                (item_w - 12.0).max(24.0),
                16.0,
            ),
            label,
            10.0,
            ScaleHudColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                item_rect.origin.x + 6.0,
                item_rect.origin.y + 24.0,
                (item_w - 12.0).max(24.0),
                14.0,
            ),
            format_percent(tier.ready_ratio),
            10.0,
            ScaleHudColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.len().saturating_sub(start_len)
}

pub fn push_track_matrix_commands(
    state: &ScaleHudState,
    rect: Rect,
    colors: &ScaleHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ScaleHudColors::draw2d(colors.panel_bg),
        stroke: ScaleHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 240.0, 16.0),
        COPY_SECTION_MATRIX,
        11.5,
        ScaleHudColors::draw2d(colors.text_primary),
    ));

    let cols = 16usize;
    let rows = 8usize;
    let gap = 3.0;
    let grid_x = rect.origin.x + 12.0;
    let grid_y = rect.origin.y + 30.0;
    let grid_w = (rect.size.x - 24.0).max(64.0);
    let grid_h = (rect.size.y - 40.0).max(32.0);
    let cell_w = ((grid_w - gap * (cols as f32 - 1.0)) / cols as f32).max(4.0);
    let cell_h = ((grid_h - gap * (rows as f32 - 1.0)) / rows as f32).max(4.0);

    for (idx, tile) in state
        .track_tiles
        .iter()
        .take(MAX_MONITORED_TRACKS)
        .enumerate()
    {
        let col = idx % cols;
        let row = idx / cols;
        let tile_rect = Rect::new(
            grid_x + (cell_w + gap) * col as f32,
            grid_y + (cell_h + gap) * row as f32,
            cell_w,
            cell_h,
        );
        let fill = track_tile_color(tile.status, colors);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tile_rect,
            radii: [2.0; 4],
            fill: ScaleHudColors::draw2d(fill),
            stroke: ScaleHudColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
    }

    cmds.len().saturating_sub(start_len)
}
