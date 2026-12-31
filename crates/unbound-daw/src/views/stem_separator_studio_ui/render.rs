use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::stem_separator_studio_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_DISABLED, COPY_BADGE_ENABLED, COPY_BADGE_MUTED,
    COPY_BADGE_SOLO, COPY_BAND_TABLE_SECTION, COPY_EMPTY_BANDS, COPY_METER_SECTION,
    COPY_PARAM_FFT_SIZE, COPY_PARAM_HARMONIC_WINDOW, COPY_PARAM_HOP_SIZE, COPY_PARAM_MASK_EXPONENT,
    COPY_PARAM_PERCUSSIVE_WINDOW, COPY_PARAM_RESIDUAL_FLOOR, COPY_PARAM_SECTION, COPY_SUBTITLE,
    COPY_TITLE,
};
use crate::views::stem_separator_studio_ui::state::{
    ConsoleLayout, ConsoleMaskCurve, ConsoleModeTab, ConsoleRenderStats, MAX_CONSOLE_PRIMITIVES,
    MAX_VISIBLE_BAND_ROWS, StemSepConsoleViewModel, clamp_unit_ratio, normalize_db_to_ratio,
};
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

pub const KEY_STEM_SEP_STUDIO_ROOT: u64 = canvas_key("daw_stem_separator_studio_root");
pub const KEY_STEM_SEP_STUDIO_CANVAS: u64 = canvas_key("daw_stem_separator_studio_canvas");

const PRIMITIVES_ROOT_BG: usize = 1;
const PRIMITIVES_HEADER_SECTION: usize = 9;
const PRIMITIVES_PARAM_SECTION: usize = 20;
const PRIMITIVES_MASK_BAR: usize = 6;
const PRIMITIVES_METER_SECTION: usize = 2 + 4 * 10;
const PRIMITIVES_BAND_HEADER: usize = 2;
const PRIMITIVES_PER_BAND_ROW: usize = 8;

#[must_use]
pub fn count_console_primitives(vm: &StemSepConsoleViewModel) -> usize {
    let visible_bands = vm.band_rows.len().min(MAX_VISIBLE_BAND_ROWS);
    let band_body = if visible_bands == 0 {
        1
    } else {
        visible_bands * PRIMITIVES_PER_BAND_ROW
    };
    let total = PRIMITIVES_ROOT_BG
        + PRIMITIVES_HEADER_SECTION
        + PRIMITIVES_PARAM_SECTION
        + PRIMITIVES_MASK_BAR
        + PRIMITIVES_METER_SECTION
        + PRIMITIVES_BAND_HEADER
        + band_body;
    total.min(MAX_CONSOLE_PRIMITIVES)
}

#[must_use]
pub fn build_stem_sep_console_commands(
    vm: &StemSepConsoleViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, ConsoleRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let layout = ConsoleLayout::compute(viewport_w, viewport_h);
    let visible_bands = vm.band_rows.len().min(MAX_VISIBLE_BAND_ROWS);
    let mut cmds = Vec::with_capacity(count_console_primitives(vm));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, vm, &layout, tokens);
    push_params(&mut cmds, vm, &layout, tokens);
    push_mask_selector(&mut cmds, vm, &layout, tokens);
    push_meters(&mut cmds, vm, &layout, tokens);
    push_band_table(&mut cmds, vm, visible_bands, &layout, tokens);

    cmds.truncate(MAX_CONSOLE_PRIMITIVES);

    let stats = ConsoleRenderStats {
        primitive_count: cmds.len(),
        meter_count: vm.meters.len(),
        rendered_band_rows: visible_bands,
        theme_id,
    };

    (cmds, stats)
}

#[must_use]
pub fn render_stem_sep_console(
    vm: &StemSepConsoleViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> ConsoleRenderStats {
    let (_cmds, stats) = build_stem_sep_console_commands(vm, theme_id, viewport_w, viewport_h);
    stats
}

pub fn build_stem_sep_studio_view(
    vm: &StemSepConsoleViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
    view: &mut ViewBuilder<'_>,
) -> ConsoleRenderStats {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let layout = ConsoleLayout::compute(viewport_w, viewport_h);
    let (cmds, stats) = build_stem_sep_console_commands(vm, theme_id, viewport_w, viewport_h);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    view.container(KEY_STEM_SEP_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_STEM_SEP_STUDIO_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_STEM_SEP_STUDIO_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_STEM_SEP_STUDIO_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &StemSepConsoleViewModel,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) {
    let r = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tab_w = 104.0;
    let tab_gap = 6.0;
    let tabs_total_w = tab_w * 3.0 + tab_gap * 2.0;
    let title_w = (r.size.x - tabs_total_w - 36.0).max(120.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 14.0, r.origin.y + 8.0, title_w, 22.0),
        COPY_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 14.0, r.origin.y + 32.0, title_w, 16.0),
        COPY_SUBTITLE,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let tabs_start_x = r.origin.x + r.size.x - tabs_total_w - 12.0;
    let tab_y = r.origin.y + 14.0;
    let tab_h = 28.0;

    for (idx, tab) in ConsoleModeTab::ALL.iter().enumerate() {
        let active = vm.active_mode == *tab;
        let x = tabs_start_x + idx as f32 * (tab_w + tab_gap);
        let fill = if active {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        };
        let stroke = if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.control_border.to_draw2d()
        };
        let text_color = if active {
            tokens.text.on_accent.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, tab_y, tab_w, tab_h),
            radii: [6.0; 4],
            fill,
            stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 6.0, tab_y + 6.0, tab_w - 12.0, 16.0),
            tab.label(),
            10.5,
            text_color,
        ));
    }
}

fn push_params(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &StemSepConsoleViewModel,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) {
    let r = layout.params_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 6.0, 180.0, 16.0),
        COPY_PARAM_SECTION,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let items: [(&str, String); 6] = [
        (COPY_PARAM_FFT_SIZE, vm.fft_size.to_string()),
        (COPY_PARAM_HOP_SIZE, vm.hop_size.to_string()),
        (
            COPY_PARAM_HARMONIC_WINDOW,
            vm.harmonic_median_frames.to_string(),
        ),
        (
            COPY_PARAM_PERCUSSIVE_WINDOW,
            vm.percussive_median_bins.to_string(),
        ),
        (COPY_PARAM_MASK_EXPONENT, format!("{:.2}", vm.mask_exponent)),
        (
            COPY_PARAM_RESIDUAL_FLOOR,
            format!("{:.1} dB", vm.residual_floor_db),
        ),
    ];

    let card_gap = 8.0;
    let pad_x = 12.0;
    let avail_w = (r.size.x - pad_x * 2.0 - card_gap * 5.0).max(120.0);
    let card_w = avail_w / 6.0;
    let card_y = r.origin.y + 26.0;
    let card_h = 40.0;

    for (idx, (label, value)) in items.iter().enumerate() {
        let x = r.origin.x + pad_x + idx as f32 * (card_w + card_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, card_y, card_w, card_h),
            radii: [6.0; 4],
            fill: tokens.lcd.background.to_draw2d(),
            stroke: tokens.lcd.border.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 8.0, card_y + 4.0, (card_w - 16.0).max(16.0), 14.0),
            *label,
            9.5,
            tokens.lcd.secondary_label.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 8.0, card_y + 20.0, (card_w - 16.0).max(16.0), 16.0),
            value.as_str(),
            12.0,
            tokens.lcd.primary_digits.to_draw2d(),
        ));
    }
}

fn push_mask_selector(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &StemSepConsoleViewModel,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) {
    let r = layout.mask_bar_rect;
    let pill_gap = 8.0;
    let pill_w = ((r.size.x - pill_gap * 2.0) / 3.0).max(60.0);

    for (idx, curve) in ConsoleMaskCurve::ALL.iter().enumerate() {
        let active = vm.active_mask == *curve;
        let x = r.origin.x + idx as f32 * (pill_w + pill_gap);
        let fill = if active {
            tokens.accent.selection_fill.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        };
        let stroke = if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.control_border.to_draw2d()
        };
        let text_color = if active {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, r.origin.y, pill_w, r.size.y),
            radii: [6.0; 4],
            fill,
            stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 10.0, r.origin.y + 9.0, (pill_w - 20.0).max(20.0), 16.0),
            curve.label(),
            10.5,
            text_color,
        ));
    }
}

fn push_meters(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &StemSepConsoleViewModel,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) {
    let r = layout.meters_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 6.0, 180.0, 16.0),
        COPY_METER_SECTION,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let row_h = 26.0;
    let row_gap = 4.0;
    let start_y = r.origin.y + 28.0;

    for (idx, meter) in vm.meters.iter().enumerate() {
        let y = start_y + idx as f32 * (row_h + row_gap);
        let row_rect = Rect::new(r.origin.x + 10.0, y, (r.size.x - 20.0).max(80.0), row_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [5.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(row_rect.origin.x + 8.0, y + 5.0, 96.0, 16.0),
            meter.label,
            10.5,
            tokens.text.primary.to_draw2d(),
        ));

        let badges_w = 112.0;
        let readout_w = 72.0;
        let track_x = row_rect.origin.x + 108.0;
        let track_w = (row_rect.size.x - 116.0 - badges_w - readout_w).max(40.0);
        let track_y = y + 7.0;
        let track_h = 12.0;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, track_w, track_h),
            radii: [3.0; 4],
            fill: tokens.acoustic_meter.track_bg.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let rms_ratio = normalize_db_to_ratio(meter.rms_db);
        let peak_ratio = normalize_db_to_ratio(meter.peak_db);
        let fill_color = if meter.muted {
            tokens.acoustic_meter.segment_off.to_draw2d()
        } else if meter.peak_db >= -0.1 {
            tokens.acoustic_meter.clip.to_draw2d()
        } else if meter.rms_db >= -6.0 {
            tokens.acoustic_meter.red.to_draw2d()
        } else if meter.rms_db >= -18.0 {
            tokens.acoustic_meter.yellow.to_draw2d()
        } else {
            tokens.acoustic_meter.green.to_draw2d()
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, track_w * rms_ratio, track_h),
            radii: [3.0; 4],
            fill: fill_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let peak_x = track_x + track_w * peak_ratio;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(peak_x, track_y),
            end: Vec2::new(peak_x, track_y + track_h),
            color: tokens.acoustic_meter.peak_hold.to_draw2d(),
            width: 2.0,
            opacity: 1.0,
        });

        let badge_y = y + 4.0;
        let badge_h = 18.0;
        let badge_w = 46.0;
        let mute_x = track_x + track_w + 10.0;
        let solo_x = mute_x + badge_w + 6.0;

        let mute_fill = if meter.muted {
            tokens.status.error_soft.to_draw2d()
        } else {
            tokens.surface.panel.to_draw2d()
        };
        let mute_text = if meter.muted {
            tokens.status.error.to_draw2d()
        } else {
            tokens.text.disabled.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(mute_x, badge_y, badge_w, badge_h),
            radii: [4.0; 4],
            fill: mute_fill,
            stroke: tokens.border.control_border.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(mute_x + 8.0, badge_y + 2.0, badge_w - 12.0, 14.0),
            COPY_BADGE_MUTED,
            9.5,
            mute_text,
        ));

        let solo_fill = if meter.solo {
            tokens.status.warning_soft.to_draw2d()
        } else {
            tokens.surface.panel.to_draw2d()
        };
        let solo_text = if meter.solo {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.text.disabled.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(solo_x, badge_y, badge_w, badge_h),
            radii: [4.0; 4],
            fill: solo_fill,
            stroke: tokens.border.control_border.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(solo_x + 8.0, badge_y + 2.0, badge_w - 12.0, 14.0),
            COPY_BADGE_SOLO,
            9.5,
            solo_text,
        ));

        let readout_x = solo_x + badge_w + 8.0;
        let readout = if meter.rms_db.is_finite() {
            format!("{:.1} dB", meter.rms_db)
        } else {
            "-- dB".to_string()
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(readout_x, y + 5.0, readout_w, 16.0),
            readout,
            10.0,
            tokens.acoustic_meter.scale_text.to_draw2d(),
        ));
    }
}

fn push_band_table(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &StemSepConsoleViewModel,
    visible_bands: usize,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) {
    let r = layout.bands_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 6.0, 220.0, 16.0),
        COPY_BAND_TABLE_SECTION,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    if visible_bands == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                r.origin.x + 12.0,
                r.origin.y + 34.0,
                (r.size.x - 24.0).max(80.0),
                18.0,
            ),
            COPY_EMPTY_BANDS,
            11.0,
            tokens.text.disabled.to_draw2d(),
        ));
        return;
    }

    let start_y = r.origin.y + 26.0;
    let avail_h = (r.size.y - 34.0).max(32.0);
    let row_gap = 2.0;
    let row_h = ((avail_h - row_gap * (visible_bands.saturating_sub(1) as f32))
        / visible_bands as f32)
        .clamp(12.0, 22.0);

    for (idx, row) in vm.band_rows.iter().take(visible_bands).enumerate() {
        let y = start_y + idx as f32 * (row_h + row_gap);
        let row_rect = Rect::new(r.origin.x + 10.0, y, (r.size.x - 20.0).max(80.0), row_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [3.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let freq_text = format!("{:.0} - {:.0} Hz", row.low_hz, row.high_hz);
        cmds.push(Draw2dCommand::text(
            Rect::new(row_rect.origin.x + 8.0, y + 2.0, 128.0, row_h - 2.0),
            freq_text,
            9.5,
            tokens.text.primary.to_draw2d(),
        ));

        let bar_area_x = row_rect.origin.x + 144.0;
        let badge_w = 48.0;
        let bar_area_w = (row_rect.size.x - 160.0 - badge_w).max(60.0);
        let single_bar_w = ((bar_area_w - 12.0) * 0.5).max(20.0);
        let bar_y = y + (row_h - 6.0) * 0.5;

        let bias_ratio = clamp_unit_ratio(row.harmonic_bias);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_area_x, bar_y, single_bar_w, 6.0),
            radii: [2.0; 4],
            fill: tokens.acoustic_meter.track_bg.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_area_x, bar_y, single_bar_w * bias_ratio, 6.0),
            radii: [2.0; 4],
            fill: tokens.accent.primary.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let ms_x = bar_area_x + single_bar_w + 12.0;
        let ms_ratio = clamp_unit_ratio(row.mid_side_balance);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(ms_x, bar_y, single_bar_w, 6.0),
            radii: [2.0; 4],
            fill: tokens.acoustic_meter.track_bg.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(ms_x, bar_y, single_bar_w * ms_ratio, 6.0),
            radii: [2.0; 4],
            fill: tokens.status.collab_diff.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let badge_x = row_rect.origin.x + row_rect.size.x - badge_w - 6.0;
        let badge_fill = if row.enabled {
            tokens.status.success_soft.to_draw2d()
        } else {
            tokens.surface.panel.to_draw2d()
        };
        let badge_text_color = if row.enabled {
            tokens.status.success.to_draw2d()
        } else {
            tokens.text.disabled.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(badge_x, y + 1.0, badge_w, (row_h - 2.0).max(10.0)),
            radii: [3.0; 4],
            fill: badge_fill,
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_x + 8.0, y + 2.0, badge_w - 12.0, row_h - 2.0),
            if row.enabled {
                COPY_BADGE_ENABLED
            } else {
                COPY_BADGE_DISABLED
            },
            9.0,
            badge_text_color,
        ));
    }
}
