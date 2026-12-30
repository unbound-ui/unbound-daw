use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mod_fx_routing_console_ui::copy::{
    COPY_CURVE_TITLE, COPY_PARAM_DIFFUSION, COPY_PARAM_DRIVE, COPY_PARAM_DRY_WET,
    COPY_PARAM_FLUTTER, COPY_PARAM_STEREO_WIDTH, COPY_PARAM_TAPE_AGE, COPY_PARAM_WOW,
    COPY_SECTION_COLOR, color_mode_zh, format_bbd_stages_zh, format_db_zh, format_percent_zh,
};
use crate::views::mod_fx_routing_console_ui::state::{
    ConsoleColorMode, ModConsoleIntent, ModFxConsoleLayout, ModFxRoutingConsoleState,
    normalized_x_in_rect, rect_contains,
};
use crate::views::mod_fx_routing_console_ui::theme_bridge::ModFxThemeColors;

pub fn push_color_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModFxRoutingConsoleState,
    layout: &ModFxConsoleLayout,
    colors: &ModFxThemeColors,
) {
    let panel = layout.color_section_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: ModFxThemeColors::draw2d(colors.panel_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 220.0, 18.0),
        COPY_SECTION_COLOR,
        12.5,
        ModFxThemeColors::draw2d(colors.text_primary),
    ));

    for (idx, mode) in ConsoleColorMode::ALL.iter().enumerate() {
        let btn = layout.color_mode_btns[idx];
        let active = state.color_mode == *mode;
        let fill = if active {
            colors.color_mode_accents[idx]
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let txt_color = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [5.0; 4],
            fill: ModFxThemeColors::draw2d(fill),
            stroke: ModFxThemeColors::draw2d(stroke),
            stroke_width: if active { 1.4 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 6.0,
                btn.origin.y + 5.0,
                (btn.size.x - 12.0).max(20.0),
                16.0,
            ),
            color_mode_zh(*mode),
            10.5,
            ModFxThemeColors::draw2d(txt_color),
        ));
    }

    push_saturation_curve(cmds, state, layout, colors);

    let mode_accent = colors.color_mode_accents[state.color_mode.index()];
    let slider_specs = [
        (
            COPY_PARAM_DRIVE,
            (state.drive_db / 24.0).clamp(0.0, 1.0),
            format_db_zh(state.drive_db),
            mode_accent,
        ),
        (
            COPY_PARAM_WOW,
            state.tape_wow_depth.clamp(0.0, 1.0),
            format_percent_zh(state.tape_wow_depth),
            colors.accent_primary,
        ),
        (
            COPY_PARAM_FLUTTER,
            state.tape_flutter_depth.clamp(0.0, 1.0),
            format_percent_zh(state.tape_flutter_depth),
            colors.accent_primary,
        ),
        (
            COPY_PARAM_TAPE_AGE,
            state.tape_age_damping.clamp(0.0, 1.0),
            format_percent_zh(state.tape_age_damping),
            colors.status_warning,
        ),
        (
            COPY_PARAM_DIFFUSION,
            state.diffusion_amount.clamp(0.0, 1.0),
            format_percent_zh(state.diffusion_amount),
            colors.stage_accents[0],
        ),
        (
            COPY_PARAM_STEREO_WIDTH,
            (state.stereo_width / 2.0).clamp(0.0, 1.0),
            format_percent_zh(state.stereo_width),
            colors.stage_accents[1],
        ),
        (
            COPY_PARAM_DRY_WET,
            state.dry_wet_mix.clamp(0.0, 1.0),
            format_percent_zh(state.dry_wet_mix),
            if state.dry_wet_locked {
                colors.status_warning
            } else {
                colors.accent_primary
            },
        ),
    ];

    for (idx, (label, norm, value_text, accent)) in slider_specs.into_iter().enumerate() {
        push_param_bar(
            cmds,
            layout.color_sliders[idx],
            label,
            &value_text,
            norm,
            accent,
            colors,
        );
    }
}

fn push_saturation_curve(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModFxRoutingConsoleState,
    layout: &ModFxConsoleLayout,
    colors: &ModFxThemeColors,
) {
    let box_rect = layout.color_curve_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: box_rect,
        radii: [6.0; 4],
        fill: ModFxThemeColors::draw2d(colors.canvas_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = box_rect.origin.y + box_rect.size.y * 0.5;
    let mid_x = box_rect.origin.x + box_rect.size.x * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(box_rect.origin.x + 4.0, mid_y),
        end: Vec2::new(box_rect.origin.x + box_rect.size.x - 4.0, mid_y),
        color: ModFxThemeColors::draw2d(colors.grid_bar),
        width: 0.9,
        opacity: 0.75,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mid_x, box_rect.origin.y + 4.0),
        end: Vec2::new(mid_x, box_rect.origin.y + box_rect.size.y - 4.0),
        color: ModFxThemeColors::draw2d(colors.grid_beat),
        width: 0.9,
        opacity: 0.75,
    });

    let plot_x0 = box_rect.origin.x + 12.0;
    let plot_w = (box_rect.size.x - 24.0).max(20.0);
    let plot_y0 = box_rect.origin.y + 24.0;
    let plot_h = (box_rect.size.y - 32.0).max(16.0);
    let drive_gain = 1.0 + (state.drive_db / 24.0).clamp(0.0, 1.0) * 3.4;
    let age = state.tape_age_damping.clamp(0.0, 1.0);
    let mut points = Vec::with_capacity(25);
    for i in 0..=24_usize {
        let t = (i as f32) / 24.0;
        let x_in = t * 2.0 - 1.0;
        let shaped = match state.color_mode {
            ConsoleColorMode::CleanDigital => x_in,
            ConsoleColorMode::VintageBbd => {
                let soft = (x_in * (drive_gain * 0.85)).tanh();
                let clock_step = (soft * 14.0).round() / 14.0;
                soft * 0.82 + clock_step * 0.18
            }
            ConsoleColorMode::AnalogTape => {
                let asym = x_in + 0.12 * age * x_in * x_in;
                (asym * drive_gain).tanh() * (1.0 - 0.12 * age)
            }
            ConsoleColorMode::TubeDrive => {
                let biased = x_in * (drive_gain * 1.15) + 0.16;
                (biased.tanh() - 0.16_f32.tanh()).clamp(-1.0, 1.0)
            }
        };
        let px = plot_x0 + t * plot_w;
        let py = plot_y0 + (1.0 - (shaped * 0.5 + 0.5).clamp(0.0, 1.0)) * plot_h;
        points.push(Vec2::new(px, py));
    }

    cmds.push(Draw2dCommand::Polyline {
        points,
        color: ModFxThemeColors::draw2d(colors.color_mode_accents[state.color_mode.index()]),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            box_rect.origin.x + 10.0,
            box_rect.origin.y + 6.0,
            (box_rect.size.x - layout.bbd_stages_btn.size.x - 24.0).max(80.0),
            16.0,
        ),
        COPY_CURVE_TITLE,
        10.0,
        ModFxThemeColors::draw2d(colors.text_secondary),
    ));

    let bbd_btn = layout.bbd_stages_btn;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bbd_btn,
        radii: [4.0; 4],
        fill: ModFxThemeColors::draw2d(colors.lcd_bg),
        stroke: ModFxThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bbd_btn.origin.x + 8.0,
            bbd_btn.origin.y + 3.0,
            (bbd_btn.size.x - 16.0).max(20.0),
            16.0,
        ),
        format_bbd_stages_zh(state.bbd_stages),
        10.0,
        ModFxThemeColors::draw2d(colors.lcd_digits),
    ));
}

pub fn push_param_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: &str,
    norm: f32,
    accent: crate::views::studio_theme::palette::Rgba8,
    colors: &ModFxThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: ModFxThemeColors::draw2d(colors.card_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let clamped = norm.clamp(0.0, 1.0);
    let fill_w = ((rect.size.x - 2.0) * clamped).max(0.0);
    if fill_w > 1.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 1.0,
                rect.origin.y + 1.0,
                fill_w,
                (rect.size.y - 2.0).max(4.0),
            ),
            radii: [3.0; 4],
            fill: ModFxThemeColors::draw2d_alpha(accent, 90),
            stroke: ModFxThemeColors::draw2d(accent),
            stroke_width: 0.8,
            opacity: 1.0,
        });
    }

    let text_y = rect.origin.y + ((rect.size.y - 14.0) * 0.5).max(2.0);
    let val_w = 88.0_f32.min(rect.size.x * 0.45);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            text_y,
            (rect.size.x - val_w - 16.0).max(32.0),
            15.0,
        ),
        label,
        10.5,
        ModFxThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - val_w - 8.0,
            text_y,
            val_w,
            15.0,
        ),
        value_text,
        10.5,
        ModFxThemeColors::draw2d(colors.text_primary),
    ));
}

#[must_use]
pub fn hit_test_color_section(
    layout: &ModFxConsoleLayout,
    x: f32,
    y: f32,
) -> Option<ModConsoleIntent> {
    for (idx, mode) in ConsoleColorMode::ALL.iter().enumerate() {
        if rect_contains(layout.color_mode_btns[idx], x, y) {
            return Some(ModConsoleIntent::SetColorMode(*mode));
        }
    }
    if rect_contains(layout.bbd_stages_btn, x, y) {
        return Some(ModConsoleIntent::CycleBbdStages);
    }
    for (idx, slider) in layout.color_sliders.iter().enumerate() {
        if rect_contains(*slider, x, y) {
            let t = normalized_x_in_rect(*slider, x);
            let intent = match idx {
                0 => ModConsoleIntent::SetDriveDb(t * 24.0),
                1 => ModConsoleIntent::SetTapeWowDepth(t),
                2 => ModConsoleIntent::SetTapeFlutterDepth(t),
                3 => ModConsoleIntent::SetTapeAgeDamping(t),
                4 => ModConsoleIntent::SetDiffusionAmount(t),
                5 => ModConsoleIntent::SetStereoWidth(t * 2.0),
                _ => ModConsoleIntent::SetDryWetMix(t),
            };
            return Some(intent);
        }
    }
    None
}
