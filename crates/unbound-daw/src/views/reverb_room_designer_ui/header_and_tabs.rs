use unbound_daw_core::convolution_reverb_studio::{
    ConvolutionReverbProjectState, IrChannelTopology,
};
use unbound_daw_dsp::partitioned_ir_reverb_dsp::ReverbTelemetrySnapshot;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_room_designer_ui::copy::{
    COPY_BTN_PREVIEW_IMPULSE, COPY_TAB_GEOMETRY, COPY_TAB_MATERIALS, COPY_TAB_MOD_DUCKING,
    COPY_TAB_PRESETS, COPY_TAB_SWEEP, COPY_VIEW_TITLE, format_telemetry_badge, topology_pill_label,
};
use crate::views::reverb_room_designer_ui::state::{
    MAX_HEADER_AND_TABS_PRIMITIVES, ReverbRoomDesignerUiState, RoomDesignerLayoutMetrics,
    RoomDesignerTab,
};
use crate::views::reverb_room_designer_ui::theme_bridge::RoomDesignerColors;

pub fn push_header_and_tabs_commands(
    project_state: &ConvolutionReverbProjectState,
    telemetry: &ReverbTelemetrySnapshot,
    ui_state: &ReverbRoomDesignerUiState,
    metrics: &RoomDesignerLayoutMetrics,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.root_rect,
        radii: [10.0; 4],
        fill: RoomDesignerColors::draw2d(colors.canvas_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.header_rect,
        radii: [8.0; 4],
        fill: RoomDesignerColors::draw2d(colors.header_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w =
        (metrics.topology_btn_rects[0].origin.x - metrics.header_rect.origin.x - 18.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 12.0,
            metrics.header_rect.origin.y + 13.0,
            title_w,
            20.0,
        ),
        COPY_VIEW_TITLE,
        13.0,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let topologies = [
        IrChannelTopology::Mono,
        IrChannelTopology::Stereo,
        IrChannelTopology::TrueStereo4Ch,
    ];
    for (idx, topology) in topologies.iter().copied().enumerate() {
        let active = project_state.topology == topology;
        push_pill_button(
            metrics.topology_btn_rects[idx],
            topology_pill_label(topology),
            active,
            colors,
            cmds,
        );
    }

    push_pill_button(
        metrics.preview_btn_rect,
        COPY_BTN_PREVIEW_IMPULSE,
        false,
        colors,
        cmds,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.telemetry_badge_rect,
        radii: [6.0; 4],
        fill: RoomDesignerColors::draw2d(colors.lcd_bg),
        stroke: RoomDesignerColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let telemetry_text = format_telemetry_badge(
        telemetry.cpu_load_pct,
        telemetry.wet_peak_l_db,
        telemetry.wet_peak_r_db,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.telemetry_badge_rect.origin.x + 8.0,
            metrics.telemetry_badge_rect.origin.y + 6.0,
            (metrics.telemetry_badge_rect.size.x - 16.0).max(40.0),
            16.0,
        ),
        telemetry_text,
        10.0,
        RoomDesignerColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.tab_bar_rect,
        radii: [8.0; 4],
        fill: RoomDesignerColors::draw2d(colors.panel_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tab_labels = [
        (RoomDesignerTab::PresetBrowser, COPY_TAB_PRESETS),
        (RoomDesignerTab::RoomGeometry, COPY_TAB_GEOMETRY),
        (RoomDesignerTab::WallMaterials, COPY_TAB_MATERIALS),
        (RoomDesignerTab::ModAndDucking, COPY_TAB_MOD_DUCKING),
        (RoomDesignerTab::SweepCapture, COPY_TAB_SWEEP),
    ];
    for (idx, (tab, label)) in tab_labels.iter().copied().enumerate() {
        let active = ui_state.active_tab == tab;
        push_pill_button(metrics.tab_rects[idx], label, active, colors, cmds);
    }

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > MAX_HEADER_AND_TABS_PRIMITIVES {
        cmds.truncate(start_len + MAX_HEADER_AND_TABS_PRIMITIVES);
        MAX_HEADER_AND_TABS_PRIMITIVES
    } else {
        drawn
    }
}

pub fn push_pill_button(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.selection_border
    } else {
        colors.border_subtle
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_primary
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: RoomDesignerColors::draw2d(fill),
        stroke: RoomDesignerColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - 14.0).max(2.0) * 0.5,
            (rect.size.x - 16.0).max(20.0),
            15.0,
        ),
        label,
        10.5,
        RoomDesignerColors::draw2d(text_color),
    ));
}
