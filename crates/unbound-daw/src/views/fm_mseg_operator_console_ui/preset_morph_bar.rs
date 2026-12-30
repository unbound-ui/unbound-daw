use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_mseg_operator_console_ui::copy::{
    COPY_BTN_NEXT_PRESET, COPY_BTN_PREV_PRESET, COPY_LABEL_MORPH, COPY_LABEL_OVERSAMPLE,
    COPY_SECTION_PRESET, format_percent_zh, format_preset_readout_zh, oversample_zh,
    preset_category_zh,
};
use crate::views::fm_mseg_operator_console_ui::state::{
    ConsoleOversample, FM_CONSOLE_PRESET_CATEGORIES, FmConsoleIntent, FmConsoleLayout,
    FmMsegOperatorConsoleState,
};
use crate::views::fm_mseg_operator_console_ui::theme_binding::FmConsoleThemeColors;

pub fn push_preset_morph_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &FmMsegOperatorConsoleState,
    layout: &FmConsoleLayout,
    colors: &FmConsoleThemeColors,
) {
    let bar = layout.preset_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [8.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 12.0, bar.origin.y + 8.0, 180.0, 18.0),
        COPY_SECTION_PRESET,
        12.5,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let os_label_x = layout.oversample_pills[0].origin.x;
    cmds.push(Draw2dCommand::text(
        Rect::new(os_label_x, bar.origin.y + 8.0, 120.0, 18.0),
        COPY_LABEL_OVERSAMPLE,
        11.0,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let active_cat = (state.preset_category_index as usize) % FM_CONSOLE_PRESET_CATEGORIES;
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        let selected = idx == active_cat;
        let fill = if selected {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let fg = if selected {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *pill,
            radii: [5.0; 4],
            fill: FmConsoleThemeColors::draw2d(fill),
            stroke: FmConsoleThemeColors::draw2d(if selected {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: if selected { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 6.0,
                pill.origin.y + 5.0,
                (pill.size.x - 12.0).max(20.0),
                16.0,
            ),
            preset_category_zh(idx as u8),
            10.5,
            FmConsoleThemeColors::draw2d(fg),
        ));
    }

    for (idx, factor) in ConsoleOversample::ALL.iter().enumerate() {
        let pill = layout.oversample_pills[idx];
        let selected = state.oversample == *factor;
        let fill = if selected {
            colors.status_success
        } else {
            colors.card_bg
        };
        let fg = if selected {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [5.0; 4],
            fill: FmConsoleThemeColors::draw2d(fill),
            stroke: FmConsoleThemeColors::draw2d(if selected {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 12.0,
                pill.origin.y + 5.0,
                (pill.size.x - 24.0).max(16.0),
                16.0,
            ),
            oversample_zh(*factor),
            10.5,
            FmConsoleThemeColors::draw2d(fg),
        ));
    }

    push_step_btn(cmds, layout.preset_prev_btn, COPY_BTN_PREV_PRESET, colors);
    push_step_btn(cmds, layout.preset_next_btn, COPY_BTN_NEXT_PRESET, colors);

    let readout = layout.preset_readout_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: readout,
        radii: [6.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.lcd_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            readout.origin.x + 10.0,
            readout.origin.y + 6.0,
            (readout.size.x - 20.0).max(60.0),
            16.0,
        ),
        format_preset_readout_zh(state.preset_category_index, state.preset_index),
        11.0,
        FmConsoleThemeColors::draw2d(colors.lcd_digits),
    ));

    let morph_track = layout.morph_track_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            morph_track.origin.x - 74.0,
            morph_track.origin.y - 3.0,
            70.0,
            16.0,
        ),
        COPY_LABEL_MORPH,
        11.0,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: morph_track,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.meter_track_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let clamped = state.morph_position.clamp(0.0, 1.0);
    let fill_w = (morph_track.size.x * clamped).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            morph_track.origin.x,
            morph_track.origin.y,
            fill_w,
            morph_track.size.y,
        ),
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.accent_primary),
        stroke: FmConsoleThemeColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let thumb_x = (morph_track.origin.x + fill_w).clamp(
        morph_track.origin.x + 5.0,
        morph_track.origin.x + morph_track.size.x - 5.0,
    );
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(thumb_x, morph_track.origin.y + morph_track.size.y * 0.5),
        radius: 6.0,
        fill: FmConsoleThemeColors::draw2d(colors.text_primary),
        stroke: FmConsoleThemeColors::draw2d(colors.focus_ring),
        stroke_width: 1.3,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            morph_track.origin.x + morph_track.size.x + 10.0,
            morph_track.origin.y - 3.0,
            44.0,
            16.0,
        ),
        format_percent_zh(clamped),
        11.0,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));
}

#[must_use]
pub fn hit_test_preset_morph_bar(layout: &FmConsoleLayout, pos: Vec2) -> Option<FmConsoleIntent> {
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        if FmConsoleLayout::rect_contains(*pill, pos) {
            return Some(FmConsoleIntent::SelectPresetCategory(idx as u8));
        }
    }
    for (idx, pill) in layout.oversample_pills.iter().enumerate() {
        if FmConsoleLayout::rect_contains(*pill, pos) {
            return Some(FmConsoleIntent::SetOversample(ConsoleOversample::ALL[idx]));
        }
    }
    if FmConsoleLayout::rect_contains(layout.preset_prev_btn, pos) {
        return Some(FmConsoleIntent::StepPreset(-1));
    }
    if FmConsoleLayout::rect_contains(layout.preset_next_btn, pos) {
        return Some(FmConsoleIntent::StepPreset(1));
    }
    if FmConsoleLayout::rect_contains(
        FmConsoleLayout::expand_rect(layout.morph_track_rect, 4.0, 9.0),
        pos,
    ) {
        let norm = FmConsoleLayout::norm_x(layout.morph_track_rect, pos.x);
        return Some(FmConsoleIntent::SetMorphPosition(norm));
    }
    None
}

fn push_step_btn(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    colors: &FmConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.card_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 6.0,
            (rect.size.x - 24.0).max(20.0),
            16.0,
        ),
        label,
        10.5,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));
}
