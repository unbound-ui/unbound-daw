use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::surround_matrix_ui::copy::{
    COPY_LFE_BYPASS_OFF, COPY_LFE_BYPASS_ON, COPY_LFE_CROSSOVER_LABEL, COPY_LFE_DOWNMIX_EXC,
    COPY_LFE_DOWNMIX_INC, COPY_LFE_FLATNESS_LABEL, COPY_LFE_SECTION_TITLE,
    COPY_LFE_SEND_GAIN_LABEL, COPY_LFE_STATUS_ACTIVE, COPY_LFE_STATUS_BYPASSED,
    COPY_LFE_STATUS_STEREO, format_crossover_hz, format_db_readout, format_flatness_db,
};
use crate::views::surround_matrix_ui::state::{
    BedLayoutMode, LFE_MAX_SEND_GAIN_DB, LFE_MIN_SEND_GAIN_DB, LfeCrossoverHz,
    SurroundMatrixAction, SurroundMatrixState,
};
use crate::views::surround_matrix_ui::theme_bridge::SurroundMatrixColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfePanelLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub freq_pills: [Rect; 4],
    pub gain_bar_rect: Rect,
    pub bypass_pill_rect: Rect,
    pub downmix_pill_rect: Rect,
}

impl LfePanelLayoutMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(82.0);
        let pill_y = 42.0;
        let pill_h = 26.0;
        let pill_w = ((w * 0.068).clamp(58.0, 74.0)).floor();
        let pill_gap = 6.0;
        let start_x = 14.0;
        let freq_pills = [
            Rect::new(start_x, pill_y, pill_w, pill_h),
            Rect::new(start_x + (pill_w + pill_gap), pill_y, pill_w, pill_h),
            Rect::new(start_x + 2.0 * (pill_w + pill_gap), pill_y, pill_w, pill_h),
            Rect::new(start_x + 3.0 * (pill_w + pill_gap), pill_y, pill_w, pill_h),
        ];

        let left_end = start_x + 4.0 * pill_w + 3.0 * pill_gap + 18.0;
        let right_block_w = (w * 0.34).clamp(270.0, 380.0);
        let gain_w = (w - left_end - right_block_w - 28.0).clamp(160.0, 320.0);
        let gain_bar_rect = Rect::new(left_end, 46.0, gain_w, 16.0);

        let right_x = left_end + gain_w + 22.0;
        let toggle_w = ((w - right_x - 22.0) * 0.48).clamp(98.0, 146.0);
        let bypass_pill_rect = Rect::new(right_x, pill_y, toggle_w, pill_h);
        let downmix_pill_rect = Rect::new(right_x + toggle_w + 8.0, pill_y, toggle_w, pill_h);

        Self {
            width: w,
            height: h,
            freq_pills,
            gain_bar_rect,
            bypass_pill_rect,
            downmix_pill_rect,
        }
    }
}

fn contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn build_lfe_panel_draw_commands(
    state: &SurroundMatrixState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = LfePanelLayoutMetrics::new(width, height);
    let colors = SurroundMatrixColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(64);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [8.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.card_bg),
        stroke: SurroundMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 10.0, 220.0, 18.0),
        COPY_LFE_SECTION_TITLE,
        12.5,
        SurroundMatrixColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 26.0, 190.0, 14.0),
        COPY_LFE_CROSSOVER_LABEL,
        10.0,
        SurroundMatrixColors::draw2d(colors.text_secondary),
    ));

    let flatness_text = format!(
        "{} {}",
        COPY_LFE_FLATNESS_LABEL,
        format_flatness_db(state.lfe.lr4_flatness_db)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(178.0, 11.0, 160.0, 16.0),
        flatness_text,
        10.0,
        SurroundMatrixColors::draw2d(colors.lcd_digits),
    ));

    for (idx, crossover) in LfeCrossoverHz::ALL.iter().enumerate() {
        let rect = metrics.freq_pills[idx];
        let active = state.lfe.crossover == *crossover && !state.lfe.bypassed;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.overlay_bg
        };
        let stroke = if active {
            colors.accent_selection_border
        } else {
            colors.control_border
        };
        let fg = if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SurroundMatrixColors::draw2d(fill),
            stroke: SurroundMatrixColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 6.0,
                rect.size.x - 16.0,
                14.0,
            ),
            format_crossover_hz(crossover.hz()),
            10.5,
            SurroundMatrixColors::draw2d(fg),
        ));
    }

    let gain_x = metrics.gain_bar_rect.origin.x;
    let gain_w = metrics.gain_bar_rect.size.x;
    cmds.push(Draw2dCommand::text(
        Rect::new(gain_x, 12.0, 130.0, 16.0),
        COPY_LFE_SEND_GAIN_LABEL,
        10.5,
        SurroundMatrixColors::draw2d(colors.text_secondary),
    ));
    let gain_readout_rect = Rect::new(gain_x + gain_w - 78.0, 10.0, 78.0, 22.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: gain_readout_rect,
        radii: [4.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.lcd_bg),
        stroke: SurroundMatrixColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            gain_readout_rect.origin.x + 8.0,
            gain_readout_rect.origin.y + 4.0,
            gain_readout_rect.size.x - 12.0,
            14.0,
        ),
        format_db_readout(state.lfe.send_gain_db),
        10.5,
        SurroundMatrixColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.gain_bar_rect,
        radii: [5.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.meter_track),
        stroke: SurroundMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let norm = state.lfe.send_gain_norm();
    let fill_w = (gain_w - 4.0) * norm;
    if fill_w > 1.0 {
        let bar_color = if state.lfe.bypassed {
            colors.text_disabled
        } else {
            colors.speaker_lfe
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                gain_x + 2.0,
                metrics.gain_bar_rect.origin.y + 2.0,
                fill_w,
                metrics.gain_bar_rect.size.y - 4.0,
            ),
            radii: [4.0; 4],
            fill: SurroundMatrixColors::draw2d(bar_color),
            stroke: colors.transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let zero_norm = (0.0 - LFE_MIN_SEND_GAIN_DB) / (LFE_MAX_SEND_GAIN_DB - LFE_MIN_SEND_GAIN_DB);
    let zero_x = gain_x + 2.0 + (gain_w - 4.0) * zero_norm;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, metrics.gain_bar_rect.origin.y - 3.0),
        end: Vec2::new(
            zero_x,
            metrics.gain_bar_rect.origin.y + metrics.gain_bar_rect.size.y + 3.0,
        ),
        color: SurroundMatrixColors::draw2d(colors.border_strong),
        width: 1.5,
        opacity: 1.0,
    });

    let thumb_x = (gain_x + 2.0 + fill_w - 3.0).clamp(gain_x + 2.0, gain_x + gain_w - 8.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            thumb_x,
            metrics.gain_bar_rect.origin.y - 2.0,
            6.0,
            metrics.gain_bar_rect.size.y + 4.0,
        ),
        radii: [3.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.meter_peak_hold),
        stroke: SurroundMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(gain_x, 65.0, 46.0, 12.0),
        "-12 dB",
        9.0,
        SurroundMatrixColors::draw2d(colors.meter_scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(zero_x - 14.0, 65.0, 34.0, 12.0),
        "0 dB",
        9.0,
        SurroundMatrixColors::draw2d(colors.meter_scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(gain_x + gain_w - 42.0, 65.0, 44.0, 12.0),
        "+10 dB",
        9.0,
        SurroundMatrixColors::draw2d(colors.meter_scale_text),
    ));

    let (status_label, status_bg, status_fg) = if state.bed_layout == BedLayoutMode::Stereo20 {
        (
            COPY_LFE_STATUS_STEREO,
            colors.accent_soft,
            colors.text_primary,
        )
    } else if state.lfe.bypassed {
        (
            COPY_LFE_STATUS_BYPASSED,
            colors.status_warning_soft,
            colors.text_primary,
        )
    } else {
        (
            COPY_LFE_STATUS_ACTIVE,
            colors.status_success_soft,
            colors.text_primary,
        )
    };
    let status_rect = Rect::new(
        metrics.bypass_pill_rect.origin.x,
        10.0,
        metrics.bypass_pill_rect.size.x + metrics.downmix_pill_rect.size.x + 8.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: status_rect,
        radii: [5.0; 4],
        fill: SurroundMatrixColors::draw2d(status_bg),
        stroke: SurroundMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let status_line = format!(
        "{status_label} · 峰值 {}",
        format_db_readout(state.lfe.lfe_peak_db)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status_rect.origin.x + 8.0,
            status_rect.origin.y + 4.0,
            status_rect.size.x - 16.0,
            14.0,
        ),
        status_line,
        10.0,
        SurroundMatrixColors::draw2d(status_fg),
    ));

    let (bypass_bg, bypass_fg, bypass_text) = if state.lfe.bypassed {
        (
            colors.status_warning,
            colors.text_on_accent,
            COPY_LFE_BYPASS_ON,
        )
    } else {
        (colors.overlay_bg, colors.text_primary, COPY_LFE_BYPASS_OFF)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.bypass_pill_rect,
        radii: [6.0; 4],
        fill: SurroundMatrixColors::draw2d(bypass_bg),
        stroke: SurroundMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.bypass_pill_rect.origin.x + 10.0,
            metrics.bypass_pill_rect.origin.y + 6.0,
            metrics.bypass_pill_rect.size.x - 20.0,
            14.0,
        ),
        bypass_text,
        10.5,
        SurroundMatrixColors::draw2d(bypass_fg),
    ));

    let (dm_bg, dm_fg, dm_text) = if state.lfe.include_in_downmix {
        (
            colors.accent_primary,
            colors.text_on_accent,
            COPY_LFE_DOWNMIX_INC,
        )
    } else {
        (colors.overlay_bg, colors.text_primary, COPY_LFE_DOWNMIX_EXC)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.downmix_pill_rect,
        radii: [6.0; 4],
        fill: SurroundMatrixColors::draw2d(dm_bg),
        stroke: SurroundMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.downmix_pill_rect.origin.x + 10.0,
            metrics.downmix_pill_rect.origin.y + 6.0,
            metrics.downmix_pill_rect.size.x - 20.0,
            14.0,
        ),
        dm_text,
        10.5,
        SurroundMatrixColors::draw2d(dm_fg),
    ));

    cmds
}

#[must_use]
pub fn hit_test_lfe_panel(
    width: f32,
    height: f32,
    local_x: f32,
    local_y: f32,
) -> Option<SurroundMatrixAction> {
    let metrics = LfePanelLayoutMetrics::new(width, height);
    for (idx, crossover) in LfeCrossoverHz::ALL.iter().enumerate() {
        if contains(metrics.freq_pills[idx], local_x, local_y) {
            return Some(SurroundMatrixAction::SetLfeCrossover(*crossover));
        }
    }
    if contains(metrics.gain_bar_rect, local_x, local_y) {
        let ratio = ((local_x - metrics.gain_bar_rect.origin.x)
            / metrics.gain_bar_rect.size.x.max(1.0))
        .clamp(0.0, 1.0);
        let gain = LFE_MIN_SEND_GAIN_DB + ratio * (LFE_MAX_SEND_GAIN_DB - LFE_MIN_SEND_GAIN_DB);
        return Some(SurroundMatrixAction::SetLfeSendGainDb(
            (gain * 2.0).round() * 0.5,
        ));
    }
    if contains(metrics.bypass_pill_rect, local_x, local_y) {
        return Some(SurroundMatrixAction::ToggleLfeBypass);
    }
    if contains(metrics.downmix_pill_rect, local_x, local_y) {
        return Some(SurroundMatrixAction::ToggleLfeDownmixInclude);
    }
    None
}
