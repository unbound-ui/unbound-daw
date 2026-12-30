use unbound_daw_core::convolution_reverb_studio::{
    ConvolutionReverbProjectState, IrChannelTopology, MAX_DRY_WET_PCT, MAX_DUCKING_DEPTH_DB,
    MAX_DUCKING_RELEASE_MS, MAX_DUCKING_THRESHOLD_DB, MAX_MOD_DEPTH_CENTS, MAX_MOD_RATE_HZ,
    MAX_SHIMMER_MIX_PCT, MAX_SHIMMER_SEMITONES, MIN_DRY_WET_PCT, MIN_DUCKING_DEPTH_DB,
    MIN_DUCKING_RELEASE_MS, MIN_DUCKING_THRESHOLD_DB, MIN_MOD_DEPTH_CENTS, MIN_MOD_RATE_HZ,
    MIN_SHIMMER_MIX_PCT, MIN_SHIMMER_SEMITONES,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_room_designer_ui::copy::{
    COPY_BAND_LABELS, COPY_BTN_DECONVOLVE, COPY_BTN_GENERATE_SWEEP, COPY_DRY_WET, COPY_DUCK_DEPTH,
    COPY_DUCK_RELEASE, COPY_DUCK_THRESHOLD, COPY_MATERIAL_PRESETS_LABEL, COPY_MATERIALS_HEADING,
    COPY_MATRIX_LL, COPY_MATRIX_LR, COPY_MATRIX_RL, COPY_MATRIX_RR, COPY_MATRIX_TITLE,
    COPY_MOD_DEPTH, COPY_MOD_HEADING, COPY_MOD_RATE, COPY_PRESETS_EMPTY_HINT,
    COPY_PRESETS_FILTER_ALL, COPY_PRESETS_HEADING, COPY_SHIMMER_MIX, COPY_SHIMMER_PITCH,
    COPY_SWEEP_HEADING, COPY_SWEEP_STEP1_DESC, COPY_SWEEP_STEP1_TITLE, COPY_SWEEP_STEP2_DESC,
    COPY_SWEEP_STEP2_TITLE, COPY_SWEEP_STEP3_DESC, COPY_SWEEP_STEP3_TITLE, COPY_WALL_NAMES,
    format_alpha,
};
use crate::views::reverb_room_designer_ui::header_and_tabs::push_pill_button;
use crate::views::reverb_room_designer_ui::room_geometry_renderer::{
    push_horizontal_slider_card, push_room_geometry_tab_commands,
};
use crate::views::reverb_room_designer_ui::state::{
    MAX_ACTIVE_TAB_PRIMITIVES, ReverbRoomDesignerUiState, RoomDesignerLayoutMetrics,
    RoomDesignerTab, filtered_builtin_presets, wall_material_presets,
};
use crate::views::reverb_room_designer_ui::theme_bridge::RoomDesignerColors;

pub fn push_active_tab_commands(
    project_state: &ConvolutionReverbProjectState,
    ui_state: &ReverbRoomDesignerUiState,
    metrics: &RoomDesignerLayoutMetrics,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let ws = metrics.main_workspace_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: ws,
        radii: [8.0; 4],
        fill: RoomDesignerColors::draw2d(colors.panel_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    match ui_state.active_tab {
        RoomDesignerTab::PresetBrowser => {
            push_preset_browser_tab(project_state, ui_state, metrics, colors, cmds);
        }
        RoomDesignerTab::RoomGeometry => {
            push_room_geometry_tab_commands(
                &project_state.room,
                ui_state.selected_wall_index,
                metrics,
                colors,
                cmds,
            );
        }
        RoomDesignerTab::WallMaterials => {
            push_wall_materials_tab(project_state, ui_state, metrics, colors, cmds);
        }
        RoomDesignerTab::ModAndDucking => {
            push_mod_and_ducking_tab(project_state, metrics, colors, cmds);
        }
        RoomDesignerTab::SweepCapture => {
            push_sweep_capture_tab(ui_state, metrics, colors, cmds);
        }
    }

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > MAX_ACTIVE_TAB_PRIMITIVES {
        cmds.truncate(start_len + MAX_ACTIVE_TAB_PRIMITIVES);
        MAX_ACTIVE_TAB_PRIMITIVES
    } else {
        drawn
    }
}

fn push_preset_browser_tab(
    project_state: &ConvolutionReverbProjectState,
    ui_state: &ReverbRoomDesignerUiState,
    metrics: &RoomDesignerLayoutMetrics,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let ws = metrics.main_workspace_rect;
    let presets = filtered_builtin_presets(&ui_state.search_filter);

    cmds.push(Draw2dCommand::text(
        Rect::new(ws.origin.x + 12.0, ws.origin.y + 10.0, 260.0, 18.0),
        format!("{}（{} 套）", COPY_PRESETS_HEADING, presets.len()),
        12.0,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let filter_label = if ui_state.search_filter.trim().is_empty() {
        COPY_PRESETS_FILTER_ALL.to_string()
    } else {
        format!("筛选：{}", ui_state.search_filter.trim())
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            ws.origin.x + 12.0,
            ws.origin.y + 38.0,
            ws.size.x - 24.0,
            22.0,
        ),
        radii: [5.0; 4],
        fill: RoomDesignerColors::draw2d(colors.plot_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ws.origin.x + 20.0,
            ws.origin.y + 42.0,
            ws.size.x - 40.0,
            15.0,
        ),
        filter_label,
        10.0,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));

    if presets.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                ws.origin.x + 24.0,
                ws.origin.y + 92.0,
                ws.size.x - 48.0,
                18.0,
            ),
            COPY_PRESETS_EMPTY_HINT,
            11.0,
            RoomDesignerColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    for (idx, preset) in presets
        .iter()
        .take(metrics.preset_card_rects.len())
        .enumerate()
    {
        let card = metrics.preset_card_rects[idx];
        let active = project_state.active_preset_id == preset.id;
        let fill = if active {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.selection_border
        } else {
            colors.border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: RoomDesignerColors::draw2d(fill),
            stroke: RoomDesignerColors::draw2d(stroke),
            stroke_width: if active { 1.6 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 6.0,
                (card.size.x - 16.0).max(40.0),
                15.0,
            ),
            preset.name_zh.clone(),
            10.5,
            RoomDesignerColors::draw2d(colors.text_primary),
        ));
        let subtitle = format!(
            "{} · {:.0}×{:.0} m",
            preset.category_zh, preset.room.length_m, preset.room.width_m
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 22.0,
                (card.size.x - 16.0).max(40.0),
                13.0,
            ),
            subtitle,
            9.0,
            RoomDesignerColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_wall_materials_tab(
    project_state: &ConvolutionReverbProjectState,
    ui_state: &ReverbRoomDesignerUiState,
    metrics: &RoomDesignerLayoutMetrics,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let ws = metrics.main_workspace_rect;
    let wall_idx = ui_state.selected_wall_index.min(5);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            ws.origin.x + 12.0,
            ws.origin.y + 10.0,
            ws.size.x - 24.0,
            18.0,
        ),
        COPY_MATERIALS_HEADING,
        12.0,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    for (idx, name) in COPY_WALL_NAMES.iter().copied().enumerate() {
        push_pill_button(
            metrics.wall_selector_rects[idx],
            name,
            idx == wall_idx,
            colors,
            cmds,
        );
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            ws.origin.x + 12.0,
            metrics.wall_selector_rects[0].origin.y + 30.0,
            180.0,
            14.0,
        ),
        COPY_MATERIAL_PRESETS_LABEL,
        9.5,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));

    let presets = wall_material_presets();
    for (idx, preset) in presets.iter().enumerate() {
        push_pill_button(
            metrics.material_preset_rects[idx],
            preset.name_zh,
            false,
            colors,
            cmds,
        );
    }

    let plot_y = metrics.absorption_bar_rects[0].origin.y;
    let plot_h = metrics.absorption_bar_rects[0].size.y;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            ws.origin.x + 12.0,
            plot_y - 6.0,
            ws.size.x - 24.0,
            plot_h + 26.0,
        ),
        radii: [8.0; 4],
        fill: RoomDesignerColors::draw2d(colors.plot_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4 {
        let gy = plot_y + plot_h * ((step as f32) / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(ws.origin.x + 18.0, gy),
            end: Vec2::new(ws.origin.x + ws.size.x - 18.0, gy),
            color: RoomDesignerColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.7,
        });
    }

    let wall_alpha = project_state.room.walls[wall_idx].alpha;
    for (band_idx, alpha) in wall_alpha.iter().copied().enumerate() {
        let bar_rect = metrics.absorption_bar_rects[band_idx];
        let clamped = alpha.clamp(0.01, 0.99);
        let fill_h = ((bar_rect.size.y - 20.0) * (clamped as f32)).max(6.0);
        let fill_y = bar_rect.origin.y + bar_rect.size.y - fill_h;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_rect.origin.x,
                bar_rect.origin.y + 16.0,
                bar_rect.size.x,
                (bar_rect.size.y - 16.0).max(16.0),
            ),
            radii: [5.0; 4],
            fill: RoomDesignerColors::draw2d(colors.slider_track),
            stroke: RoomDesignerColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_rect.origin.x + 2.0,
                fill_y,
                (bar_rect.size.x - 4.0).max(8.0),
                fill_h,
            ),
            radii: [4.0, 4.0, 2.0, 2.0],
            fill: RoomDesignerColors::draw2d(colors.absorption_bar_color(clamped)),
            stroke: RoomDesignerColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bar_rect.origin.x, bar_rect.origin.y, bar_rect.size.x, 14.0),
            format_alpha(clamped),
            10.0,
            RoomDesignerColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                bar_rect.origin.x,
                bar_rect.origin.y + bar_rect.size.y + 3.0,
                bar_rect.size.x,
                14.0,
            ),
            COPY_BAND_LABELS[band_idx],
            9.5,
            RoomDesignerColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_mod_and_ducking_tab(
    project_state: &ConvolutionReverbProjectState,
    metrics: &RoomDesignerLayoutMetrics,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let ws = metrics.main_workspace_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ws.origin.x + 12.0,
            ws.origin.y + 10.0,
            ws.size.x - 24.0,
            18.0,
        ),
        COPY_MOD_HEADING,
        12.0,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let matrix_box = Rect::new(
        ws.origin.x + 12.0,
        ws.origin.y + 40.0,
        ws.size.x - 24.0,
        96.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: matrix_box,
        radii: [8.0; 4],
        fill: RoomDesignerColors::draw2d(colors.plot_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            matrix_box.origin.x + 10.0,
            matrix_box.origin.y + 8.0,
            220.0,
            15.0,
        ),
        COPY_MATRIX_TITLE,
        10.5,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let active_paths = match project_state.topology {
        IrChannelTopology::Mono => [true, false, false, false],
        IrChannelTopology::Stereo => [true, false, false, true],
        IrChannelTopology::TrueStereo4Ch => [true, true, true, true],
    };
    let path_labels = [
        COPY_MATRIX_LL,
        COPY_MATRIX_LR,
        COPY_MATRIX_RL,
        COPY_MATRIX_RR,
    ];
    let cell_gap = 8.0_f32;
    let cell_w = ((matrix_box.size.x - 20.0 - cell_gap * 3.0) / 4.0).max(52.0);
    for (idx, (label, is_active)) in path_labels
        .iter()
        .copied()
        .zip(active_paths.iter().copied())
        .enumerate()
    {
        let cell = Rect::new(
            matrix_box.origin.x + 10.0 + (idx as f32) * (cell_w + cell_gap),
            matrix_box.origin.y + 32.0,
            cell_w,
            52.0,
        );
        let fill = if is_active {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if is_active {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell,
            radii: [6.0; 4],
            fill: RoomDesignerColors::draw2d(fill),
            stroke: RoomDesignerColors::draw2d(stroke),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 8.0,
                cell.origin.y + 10.0,
                cell.size.x - 16.0,
                14.0,
            ),
            label,
            10.0,
            RoomDesignerColors::draw2d(colors.text_primary),
        ));
        let status = if is_active { "激活" } else { "直通关闭" };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 8.0,
                cell.origin.y + 30.0,
                cell.size.x - 16.0,
                14.0,
            ),
            status,
            9.5,
            RoomDesignerColors::draw2d(if is_active {
                colors.status_success
            } else {
                colors.text_secondary
            }),
        ));
    }

    let m = &project_state.modulation;
    let sliders = [
        (
            COPY_MOD_RATE,
            format!("{:.2} Hz", m.mod_rate_hz),
            ((m.mod_rate_hz - MIN_MOD_RATE_HZ) / (MAX_MOD_RATE_HZ - MIN_MOD_RATE_HZ)) as f32,
        ),
        (
            COPY_MOD_DEPTH,
            format!("{:.1} 音分", m.mod_depth_cents),
            ((m.mod_depth_cents - MIN_MOD_DEPTH_CENTS)
                / (MAX_MOD_DEPTH_CENTS - MIN_MOD_DEPTH_CENTS)) as f32,
        ),
        (
            COPY_SHIMMER_MIX,
            format!("{:.0}%", m.shimmer_mix_pct),
            ((m.shimmer_mix_pct - MIN_SHIMMER_MIX_PCT)
                / (MAX_SHIMMER_MIX_PCT - MIN_SHIMMER_MIX_PCT)) as f32,
        ),
        (
            COPY_SHIMMER_PITCH,
            format!("{:+} 半音", m.shimmer_semitones),
            ((f64::from(m.shimmer_semitones) - f64::from(MIN_SHIMMER_SEMITONES))
                / (f64::from(MAX_SHIMMER_SEMITONES) - f64::from(MIN_SHIMMER_SEMITONES)))
                as f32,
        ),
        (
            COPY_DUCK_THRESHOLD,
            format!("{:.1} dB", m.ducking_threshold_db),
            ((m.ducking_threshold_db - MIN_DUCKING_THRESHOLD_DB)
                / (MAX_DUCKING_THRESHOLD_DB - MIN_DUCKING_THRESHOLD_DB)) as f32,
        ),
        (
            COPY_DUCK_DEPTH,
            format!("{:.1} dB", m.ducking_depth_db),
            ((m.ducking_depth_db - MIN_DUCKING_DEPTH_DB)
                / (MAX_DUCKING_DEPTH_DB - MIN_DUCKING_DEPTH_DB)) as f32,
        ),
        (
            COPY_DUCK_RELEASE,
            format!("{:.0} ms", m.ducking_release_ms),
            ((m.ducking_release_ms - MIN_DUCKING_RELEASE_MS)
                / (MAX_DUCKING_RELEASE_MS - MIN_DUCKING_RELEASE_MS)) as f32,
        ),
        (
            COPY_DRY_WET,
            format!("{:.0}%", m.dry_wet_pct),
            ((m.dry_wet_pct - MIN_DRY_WET_PCT) / (MAX_DRY_WET_PCT - MIN_DRY_WET_PCT)) as f32,
        ),
    ];

    for (idx, (label, val_text, norm)) in sliders.iter().enumerate() {
        push_horizontal_slider_card(
            metrics.mod_slider_rects[idx],
            label,
            val_text,
            *norm,
            colors,
            cmds,
        );
    }
}

fn push_sweep_capture_tab(
    ui_state: &ReverbRoomDesignerUiState,
    metrics: &RoomDesignerLayoutMetrics,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let ws = metrics.main_workspace_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ws.origin.x + 12.0,
            ws.origin.y + 10.0,
            ws.size.x - 24.0,
            18.0,
        ),
        COPY_SWEEP_HEADING,
        12.0,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let steps = [
        (COPY_SWEEP_STEP1_TITLE, COPY_SWEEP_STEP1_DESC),
        (COPY_SWEEP_STEP2_TITLE, COPY_SWEEP_STEP2_DESC),
        (COPY_SWEEP_STEP3_TITLE, COPY_SWEEP_STEP3_DESC),
    ];
    let step_h = 64.0_f32;
    for (idx, (title, desc)) in steps.iter().copied().enumerate() {
        let card = Rect::new(
            ws.origin.x + 12.0,
            ws.origin.y + 42.0 + (idx as f32) * (step_h + 10.0),
            ws.size.x - 24.0,
            step_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [7.0; 4],
            fill: RoomDesignerColors::draw2d(colors.card_bg),
            stroke: RoomDesignerColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 12.0,
                card.origin.y + 10.0,
                card.size.x - 24.0,
                16.0,
            ),
            title,
            11.0,
            RoomDesignerColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 12.0,
                card.origin.y + 32.0,
                card.size.x - 24.0,
                22.0,
            ),
            desc,
            9.5,
            RoomDesignerColors::draw2d(colors.text_secondary),
        ));
    }

    push_pill_button(
        metrics.sweep_generate_btn_rect,
        COPY_BTN_GENERATE_SWEEP,
        true,
        colors,
        cmds,
    );
    push_pill_button(
        metrics.sweep_deconvolve_btn_rect,
        COPY_BTN_DECONVOLVE,
        false,
        colors,
        cmds,
    );

    let status_y = metrics.sweep_generate_btn_rect.origin.y + 44.0;
    let status_rect = Rect::new(ws.origin.x + 12.0, status_y, ws.size.x - 24.0, 36.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: status_rect,
        radii: [6.0; 4],
        fill: RoomDesignerColors::draw2d(colors.lcd_bg),
        stroke: RoomDesignerColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status_rect.origin.x + 10.0,
            status_rect.origin.y + 10.0,
            status_rect.size.x - 20.0,
            16.0,
        ),
        ui_state.sweep_status_text.clone(),
        10.0,
        RoomDesignerColors::draw2d(colors.lcd_digits),
    ));
}
