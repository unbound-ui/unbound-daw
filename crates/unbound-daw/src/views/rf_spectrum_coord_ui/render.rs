use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::rf_spectrum_coord_ui::copy::{
    COPY_BACKUP_BADGE, COPY_CONFLICT_BADGE, COPY_EMPTY_TRACE_HINT, COPY_IMD_SUMMARY_PREFIX,
    COPY_SELECTED_BADGE, COPY_THRESHOLD_LINE_LABEL, format_carrier_summary_zh, format_dbm_zh,
    format_freq_mhz_zh, format_tv_channel_zh, lookup_copy,
};
use crate::views::rf_spectrum_coord_ui::state::{
    RfSpectrumViewModel, SpectrumLayout, dbm_to_y, freq_to_x, sanitize_dbm,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const RF_SPECTRUM_UI_MAX_PRIMITIVES: usize = 1150;
pub type Draw2dScene = Vec<Draw2dCommand>;

const MAX_RENDERED_SCAN_POINTS: usize = 256;
const MAX_RENDERED_EXCLUSIONS: usize = 32;
const MAX_RENDERED_IMD_MARKERS: usize = 128;
const MAX_RENDERED_CARRIERS: usize = 96;
const DBM_GRID_STEPS: [f32; 6] = [-120.0, -100.0, -80.0, -60.0, -40.0, -20.0];
const FREQ_GRID_DIVISIONS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RfSpectrumRenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
    pub rendered_carriers: usize,
    pub rendered_exclusions: usize,
}

#[derive(Debug, Clone, Copy)]
struct SpectrumThemeColors {
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    plot_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    grid_line: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    scan_trace: Draw2dColor,
    threshold_line: Draw2dColor,
    tv_exclusion_fill: Draw2dColor,
    tv_exclusion_stroke: Draw2dColor,
    imd_danger: Draw2dColor,
    carrier_primary: Draw2dColor,
    carrier_backup: Draw2dColor,
    carrier_conflict: Draw2dColor,
    selected_ring: Draw2dColor,
    status_clean: Draw2dColor,
    status_clean_soft: Draw2dColor,
    status_conflict: Draw2dColor,
    status_conflict_soft: Draw2dColor,
    transparent: Draw2dColor,
}

impl SpectrumThemeColors {
    fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            canvas_bg: tokens.surface.canvas.to_draw2d(),
            panel_bg: tokens.surface.panel.to_draw2d(),
            card_bg: tokens.surface.card.to_draw2d(),
            plot_bg: tokens.lcd.background.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            grid_line: tokens.timeline.grid_beat.to_draw2d(),
            divider: tokens.border.divider.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            scan_trace: tokens.waveform.envelope_line.to_draw2d(),
            threshold_line: tokens.status.warning.to_draw2d(),
            tv_exclusion_fill: tokens.status.warning_soft.to_draw2d(),
            tv_exclusion_stroke: tokens.status.warning.to_draw2d(),
            imd_danger: tokens.status.error.to_draw2d(),
            carrier_primary: tokens.accent.primary.to_draw2d(),
            carrier_backup: tokens.status.success.to_draw2d(),
            carrier_conflict: tokens.status.error.to_draw2d(),
            selected_ring: tokens.border.focus_ring.to_draw2d(),
            status_clean: tokens.status.success.to_draw2d(),
            status_clean_soft: tokens.status.success_soft.to_draw2d(),
            status_conflict: tokens.status.error.to_draw2d(),
            status_conflict_soft: tokens.status.error_soft.to_draw2d(),
            transparent: Draw2dColor::Token(Token::NONE),
        }
    }
}

fn push_bounded(scene: &mut Draw2dScene, cmd: Draw2dCommand) -> bool {
    if scene.len() >= RF_SPECTRUM_UI_MAX_PRIMITIVES {
        return false;
    }
    scene.push(cmd);
    true
}

fn downsample_scan_trace(points: &[(u32, f32)], start_khz: u32, end_khz: u32) -> Vec<(u32, f32)> {
    let mut filtered: Vec<(u32, f32)> = points
        .iter()
        .copied()
        .filter(|(freq, dbm)| *freq >= start_khz && *freq <= end_khz && dbm.is_finite())
        .collect();
    if filtered.len() <= 1 {
        return filtered;
    }
    filtered.sort_by_key(|(freq, _)| *freq);
    if filtered.len() <= MAX_RENDERED_SCAN_POINTS {
        return filtered;
    }
    let last_idx = filtered.len() - 1;
    let out_len = MAX_RENDERED_SCAN_POINTS;
    let mut sampled = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_idx = (i * last_idx) / (out_len - 1);
        sampled.push(filtered[src_idx]);
    }
    sampled
}

fn push_backdrop_and_header(
    scene: &mut Draw2dScene,
    layout: &SpectrumLayout,
    colors: &SpectrumThemeColors,
    theme_id: DawThemeId,
    vm: &RfSpectrumViewModel,
) {
    let _ = push_bounded(
        scene,
        Draw2dCommand::Rect {
            rect: layout.root_rect,
            fill: colors.canvas_bg,
            stroke: colors.transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
    let _ = push_bounded(
        scene,
        Draw2dCommand::RoundedRect {
            rect: layout.header_rect,
            radii: [8.0; 4],
            fill: colors.panel_bg,
            stroke: colors.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let _ = push_bounded(
        scene,
        Draw2dCommand::text(
            Rect::new(
                layout.header_rect.origin.x + 14.0,
                layout.header_rect.origin.y + 8.0,
                220.0,
                18.0,
            ),
            lookup_copy("panel_title"),
            13.5,
            colors.text_primary,
        ),
    );
    let theme_caption = format!(
        "{} · {}",
        lookup_copy("region_label"),
        theme_id.short_name()
    );
    let _ = push_bounded(
        scene,
        Draw2dCommand::text(
            Rect::new(
                layout.header_rect.origin.x + 14.0,
                layout.header_rect.origin.y + 26.0,
                260.0,
                14.0,
            ),
            theme_caption,
            9.5,
            colors.text_secondary,
        ),
    );

    let conflict_count = vm.conflict_count();
    let status_key = if conflict_count == 0 {
        "status_clean"
    } else {
        "status_conflict"
    };
    let badge_w = 240.0_f32.min((layout.header_rect.size.x * 0.44).max(120.0));
    let badge_rect = Rect::new(
        layout.header_rect.origin.x + layout.header_rect.size.x - badge_w - 12.0,
        layout.header_rect.origin.y + 10.0,
        badge_w,
        24.0,
    );
    let (badge_fill, badge_stroke, badge_text) = if conflict_count == 0 {
        (
            colors.status_clean_soft,
            colors.status_clean,
            colors.status_clean,
        )
    } else {
        (
            colors.status_conflict_soft,
            colors.status_conflict,
            colors.status_conflict,
        )
    };
    let _ = push_bounded(
        scene,
        Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [5.0; 4],
            fill: badge_fill,
            stroke: badge_stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let _ = push_bounded(
        scene,
        Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 8.0,
                badge_rect.origin.y + 5.0,
                (badge_rect.size.x - 16.0).max(40.0),
                14.0,
            ),
            lookup_copy(status_key),
            9.5,
            badge_text,
        ),
    );
}

fn push_plot_grid_and_axes(
    scene: &mut Draw2dScene,
    layout: &SpectrumLayout,
    colors: &SpectrumThemeColors,
    start_khz: u32,
    end_khz: u32,
) {
    let _ = push_bounded(
        scene,
        Draw2dCommand::RoundedRect {
            rect: layout.plot_card_rect,
            radii: [8.0; 4],
            fill: colors.card_bg,
            stroke: colors.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let _ = push_bounded(
        scene,
        Draw2dCommand::Rect {
            rect: layout.plot_rect,
            fill: colors.plot_bg,
            stroke: colors.border_strong,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let plot = layout.plot_rect;
    for &dbm in &DBM_GRID_STEPS {
        let y = dbm_to_y(dbm, plot);
        let _ = push_bounded(
            scene,
            Draw2dCommand::Line {
                start: Vec2::new(plot.origin.x, y),
                end: Vec2::new(plot.origin.x + plot.size.x, y),
                color: colors.grid_line,
                width: 0.75,
                opacity: 0.45,
            },
        );
        let _ = push_bounded(
            scene,
            Draw2dCommand::text(
                Rect::new(layout.plot_card_rect.origin.x + 6.0, y - 6.0, 56.0, 12.0),
                format_dbm_zh(dbm),
                8.5,
                colors.text_secondary,
            ),
        );
    }

    let span = end_khz.saturating_sub(start_khz);
    for idx in 0..=FREQ_GRID_DIVISIONS {
        let freq = start_khz
            .saturating_add((span.saturating_mul(idx as u32)) / FREQ_GRID_DIVISIONS as u32);
        let x = freq_to_x(freq, start_khz, end_khz, plot);
        let _ = push_bounded(
            scene,
            Draw2dCommand::Line {
                start: Vec2::new(x, plot.origin.y),
                end: Vec2::new(x, plot.origin.y + plot.size.y),
                color: colors.divider,
                width: 0.75,
                opacity: 0.45,
            },
        );
        let label_x = (x - 24.0).clamp(
            plot.origin.x,
            (plot.origin.x + plot.size.x - 56.0).max(plot.origin.x),
        );
        let _ = push_bounded(
            scene,
            Draw2dCommand::text(
                Rect::new(label_x, plot.origin.y + plot.size.y + 6.0, 58.0, 14.0),
                format_freq_mhz_zh(freq),
                8.5,
                colors.text_secondary,
            ),
        );
    }
}

fn push_tv_exclusions(
    scene: &mut Draw2dScene,
    plot: Rect,
    colors: &SpectrumThemeColors,
    vm: &RfSpectrumViewModel,
    start_khz: u32,
    end_khz: u32,
) -> usize {
    let mut rendered = 0usize;
    for excl in vm.exclusions.iter().take(MAX_RENDERED_EXCLUSIONS) {
        if excl.end_khz <= start_khz || excl.start_khz >= end_khz || excl.end_khz <= excl.start_khz
        {
            continue;
        }
        let x0 = freq_to_x(excl.start_khz, start_khz, end_khz, plot);
        let x1 = freq_to_x(excl.end_khz, start_khz, end_khz, plot);
        let w = (x1 - x0).max(2.0);
        let rect = Rect::new(x0, plot.origin.y + 1.0, w, (plot.size.y - 2.0).max(2.0));
        if !push_bounded(
            scene,
            Draw2dCommand::Rect {
                rect,
                fill: colors.tv_exclusion_fill,
                stroke: colors.tv_exclusion_stroke,
                stroke_width: 0.8,
                opacity: 0.55,
            },
        ) {
            break;
        }
        if w >= 28.0 {
            let _ = push_bounded(
                scene,
                Draw2dCommand::text(
                    Rect::new(x0 + 3.0, plot.origin.y + 4.0, (w - 6.0).max(16.0), 12.0),
                    format_tv_channel_zh(excl.channel_number),
                    8.0,
                    colors.text_primary,
                ),
            );
        }
        rendered += 1;
    }
    rendered
}

fn push_imd_danger_zones(
    scene: &mut Draw2dScene,
    plot: Rect,
    colors: &SpectrumThemeColors,
    vm: &RfSpectrumViewModel,
    start_khz: u32,
    end_khz: u32,
) {
    let mut in_range: Vec<u32> = vm
        .imd_danger_khz
        .iter()
        .copied()
        .filter(|&f| f >= start_khz && f <= end_khz)
        .collect();
    if in_range.is_empty() {
        return;
    }
    in_range.sort_unstable();
    let total = in_range.len();
    let step = if total > MAX_RENDERED_IMD_MARKERS {
        total.div_ceil(MAX_RENDERED_IMD_MARKERS)
    } else {
        1
    };
    let top_y = plot.origin.y + 2.0;
    let bot_y = plot.origin.y + plot.size.y - 2.0;
    for &freq in in_range.iter().step_by(step).take(MAX_RENDERED_IMD_MARKERS) {
        let x = freq_to_x(freq, start_khz, end_khz, plot);
        if !push_bounded(
            scene,
            Draw2dCommand::Line {
                start: Vec2::new(x, top_y),
                end: Vec2::new(x, bot_y),
                color: colors.imd_danger,
                width: 1.0,
                opacity: 0.42,
            },
        ) {
            break;
        }
    }
}

fn push_noise_floor_and_threshold(
    scene: &mut Draw2dScene,
    plot: Rect,
    colors: &SpectrumThemeColors,
    vm: &RfSpectrumViewModel,
    start_khz: u32,
    end_khz: u32,
) {
    let threshold_dbm = vm.sanitized_threshold_dbm();
    let threshold_y = dbm_to_y(threshold_dbm, plot);
    let _ = push_bounded(
        scene,
        Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, threshold_y),
            end: Vec2::new(plot.origin.x + plot.size.x, threshold_y),
            color: colors.threshold_line,
            width: 1.4,
            opacity: 0.9,
        },
    );
    let _ = push_bounded(
        scene,
        Draw2dCommand::text(
            Rect::new(
                plot.origin.x + plot.size.x - 110.0,
                (threshold_y - 14.0).max(plot.origin.y + 2.0),
                106.0,
                12.0,
            ),
            COPY_THRESHOLD_LINE_LABEL,
            8.5,
            colors.threshold_line,
        ),
    );

    let trace = downsample_scan_trace(&vm.scan_trace_khz_dbm, start_khz, end_khz);
    if trace.len() < 2 {
        let _ = push_bounded(
            scene,
            Draw2dCommand::text(
                Rect::new(
                    plot.origin.x + 12.0,
                    plot.origin.y + plot.size.y * 0.5 - 8.0,
                    180.0,
                    16.0,
                ),
                COPY_EMPTY_TRACE_HINT,
                10.0,
                colors.text_secondary,
            ),
        );
        return;
    }

    for pair in trace.windows(2) {
        let (f0, d0) = pair[0];
        let (f1, d1) = pair[1];
        let x0 = freq_to_x(f0, start_khz, end_khz, plot);
        let y0 = dbm_to_y(sanitize_dbm(d0, -120.0), plot);
        let x1 = freq_to_x(f1, start_khz, end_khz, plot);
        let y1 = dbm_to_y(sanitize_dbm(d1, -120.0), plot);
        if !push_bounded(
            scene,
            Draw2dCommand::Line {
                start: Vec2::new(x0, y0),
                end: Vec2::new(x1, y1),
                color: colors.scan_trace,
                width: 1.5,
                opacity: 0.95,
            },
        ) {
            break;
        }
    }
}

fn push_carriers(
    scene: &mut Draw2dScene,
    plot: Rect,
    colors: &SpectrumThemeColors,
    vm: &RfSpectrumViewModel,
    start_khz: u32,
    end_khz: u32,
) -> usize {
    let mut rendered = 0usize;
    let selected_id = vm.selected_channel_id.as_deref();
    let bot_y = plot.origin.y + plot.size.y;
    let top_y = plot.origin.y + 18.0;

    for carrier in vm.carriers.iter().take(MAX_RENDERED_CARRIERS) {
        if carrier.freq_khz < start_khz || carrier.freq_khz > end_khz {
            continue;
        }
        let x = freq_to_x(carrier.freq_khz, start_khz, end_khz, plot);
        let is_selected = selected_id == Some(carrier.channel_id.as_str());
        let color = if carrier.has_conflict {
            colors.carrier_conflict
        } else if carrier.is_backup {
            colors.carrier_backup
        } else {
            colors.carrier_primary
        };
        if !push_bounded(
            scene,
            Draw2dCommand::Line {
                start: Vec2::new(x, top_y),
                end: Vec2::new(x, bot_y),
                color,
                width: if is_selected { 2.4 } else { 1.4 },
                opacity: if carrier.is_backup { 0.85 } else { 1.0 },
            },
        ) {
            break;
        }
        if !push_bounded(
            scene,
            Draw2dCommand::Circle {
                center: Vec2::new(x, top_y),
                radius: if is_selected { 5.2 } else { 3.6 },
                fill: color,
                stroke: if is_selected {
                    colors.selected_ring
                } else {
                    colors.transparent
                },
                stroke_width: if is_selected { 1.6 } else { 0.0 },
                opacity: 1.0,
            },
        ) {
            break;
        }
        if is_selected {
            let tag = if carrier.has_conflict {
                COPY_CONFLICT_BADGE
            } else if carrier.is_backup {
                COPY_BACKUP_BADGE
            } else {
                COPY_SELECTED_BADGE
            };
            let _ = push_bounded(
                scene,
                Draw2dCommand::text(
                    Rect::new(
                        (x - 24.0).clamp(
                            plot.origin.x,
                            (plot.origin.x + plot.size.x - 52.0).max(plot.origin.x),
                        ),
                        plot.origin.y + 2.0,
                        52.0,
                        12.0,
                    ),
                    tag,
                    8.0,
                    colors.text_primary,
                ),
            );
        }
        rendered += 1;
    }
    rendered
}

fn push_legend_and_footer(
    scene: &mut Draw2dScene,
    layout: &SpectrumLayout,
    colors: &SpectrumThemeColors,
    vm: &RfSpectrumViewModel,
) {
    let _ = push_bounded(
        scene,
        Draw2dCommand::RoundedRect {
            rect: layout.legend_rect,
            radii: [6.0; 4],
            fill: colors.panel_bg,
            stroke: colors.border_subtle,
            stroke_width: 0.8,
            opacity: 1.0,
        },
    );
    let legend_items = [
        (colors.scan_trace, lookup_copy("scan_floor_label")),
        (
            colors.tv_exclusion_stroke,
            lookup_copy("tv_exclusion_label"),
        ),
        (colors.imd_danger, lookup_copy("imd_zone_label")),
        (colors.carrier_primary, lookup_copy("carrier_marker_label")),
        (colors.carrier_backup, lookup_copy("backup_marker_label")),
    ];
    let slot_w = (layout.legend_rect.size.x - 20.0).max(150.0) / legend_items.len() as f32;
    for (idx, (color, label)) in legend_items.iter().enumerate() {
        let base_x = layout.legend_rect.origin.x + 10.0 + slot_w * idx as f32;
        let mid_y = layout.legend_rect.origin.y + layout.legend_rect.size.y * 0.5;
        let _ = push_bounded(
            scene,
            Draw2dCommand::Circle {
                center: Vec2::new(base_x + 4.0, mid_y),
                radius: 3.5,
                fill: *color,
                stroke: colors.transparent,
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
        let _ = push_bounded(
            scene,
            Draw2dCommand::text(
                Rect::new(base_x + 12.0, mid_y - 6.0, (slot_w - 16.0).max(40.0), 12.0),
                *label,
                8.5,
                colors.text_secondary,
            ),
        );
    }

    let _ = push_bounded(
        scene,
        Draw2dCommand::RoundedRect {
            rect: layout.footer_rect,
            radii: [6.0; 4],
            fill: colors.card_bg,
            stroke: colors.border_subtle,
            stroke_width: 0.8,
            opacity: 1.0,
        },
    );
    let summary =
        format_carrier_summary_zh(vm.carriers.len(), vm.backup_count(), vm.conflict_count());
    let _ = push_bounded(
        scene,
        Draw2dCommand::text(
            Rect::new(
                layout.footer_rect.origin.x + 12.0,
                layout.footer_rect.origin.y + 8.0,
                320.0,
                14.0,
            ),
            summary,
            9.5,
            colors.text_primary,
        ),
    );
    let imd_note = format!("{} {} 处", COPY_IMD_SUMMARY_PREFIX, vm.imd_danger_khz.len());
    let _ = push_bounded(
        scene,
        Draw2dCommand::text(
            Rect::new(
                layout.footer_rect.origin.x + layout.footer_rect.size.x - 160.0,
                layout.footer_rect.origin.y + 8.0,
                148.0,
                14.0,
            ),
            imd_note,
            9.5,
            colors.text_secondary,
        ),
    );
}

pub fn render_rf_spectrum_coord_scene(
    scene: &mut Draw2dScene,
    width: f32,
    height: f32,
    theme_id: DawThemeId,
    tokens: &StudioThemeTokens,
    vm: &RfSpectrumViewModel,
) -> RfSpectrumRenderStats {
    let start_len = scene.len();
    let layout = SpectrumLayout::compute(width, height);
    let colors = SpectrumThemeColors::from_tokens(tokens);
    let (start_khz, end_khz) = vm.normalized_viewport();

    push_backdrop_and_header(scene, &layout, &colors, theme_id, vm);
    push_plot_grid_and_axes(scene, &layout, &colors, start_khz, end_khz);
    let rendered_exclusions =
        push_tv_exclusions(scene, layout.plot_rect, &colors, vm, start_khz, end_khz);
    push_imd_danger_zones(scene, layout.plot_rect, &colors, vm, start_khz, end_khz);
    push_noise_floor_and_threshold(scene, layout.plot_rect, &colors, vm, start_khz, end_khz);
    let rendered_carriers = push_carriers(scene, layout.plot_rect, &colors, vm, start_khz, end_khz);
    push_legend_and_footer(scene, &layout, &colors, vm);

    let primitive_count = scene.len().saturating_sub(start_len);
    RfSpectrumRenderStats {
        primitive_count,
        within_budget: primitive_count <= RF_SPECTRUM_UI_MAX_PRIMITIVES,
        rendered_carriers,
        rendered_exclusions,
    }
}
