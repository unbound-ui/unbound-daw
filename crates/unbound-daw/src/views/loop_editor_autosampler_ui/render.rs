use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::loop_editor_autosampler_ui::autosampler_wizard::append_autosampler_wizard_commands;
use crate::views::loop_editor_autosampler_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_FOOTER, COPY_ACC_HEADER, COPY_ACC_ROOT, COPY_BTN_AUTO_BEST_LOOP,
    COPY_BTN_CANCEL_CAPTURE, COPY_BTN_EXPORT_SFZ, COPY_BTN_LEGATO_GLIDE, COPY_BTN_START_CAPTURE,
    COPY_BTN_YIN_AUTO_TUNE, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, format_progress_summary,
    format_seam_correlation,
};
use crate::views::loop_editor_autosampler_ui::loop_seam_view::append_loop_seam_view_commands;
use crate::views::loop_editor_autosampler_ui::macro_panel::append_macro_panel_commands;
use crate::views::loop_editor_autosampler_ui::state::{
    AutoSamplerWizardPhase, FILTER_MODE_COUNT, KEY_AUTOSAMP_BEST_LOOP_BTN, KEY_AUTOSAMP_CANCEL_BTN,
    KEY_AUTOSAMP_CANVAS, KEY_AUTOSAMP_EXPORT_BTN, KEY_AUTOSAMP_FOOTER, KEY_AUTOSAMP_HEADER,
    KEY_AUTOSAMP_LEGATO_BTN, KEY_AUTOSAMP_ROOT, KEY_AUTOSAMP_START_BTN, KEY_AUTOSAMP_YIN_TUNE_BTN,
    LoopAutoSamplerRenderStats, LoopEditorAutoSamplerAction, LoopEditorAutoSamplerUiState,
    LoopEditorCanvasLayout, MACRO_PARAM_COUNT, autosamp_ui_key,
};
use crate::views::loop_editor_autosampler_ui::theme_bridge::LoopEditorThemeBridge;

#[must_use]
pub fn compute_canvas_layout(width_px: f32, height_px: f32) -> LoopEditorCanvasLayout {
    let w = if width_px.is_finite() {
        width_px.max(640.0)
    } else {
        1024.0
    };
    let h = if height_px.is_finite() {
        height_px.max(420.0)
    } else {
        620.0
    };
    let outer = Rect::new(0.0, 0.0, w, h);
    let pad = 12.0_f32;
    let gap = 10.0_f32;

    let content_w = (w - pad * 2.0).max(200.0);
    let content_h = (h - pad * 2.0).max(200.0);
    let top_h = (content_h * 0.45).max(168.0);
    let bot_h = (content_h - top_h - gap).max(210.0);

    let seam_section = Rect::new(pad, pad, content_w, top_h);
    let seam_inner_x = seam_section.origin.x + 12.0;
    let seam_inner_y = seam_section.origin.y + 10.0;
    let seam_inner_w = (seam_section.size.x - 24.0).max(160.0);
    let seam_inner_h = (seam_section.size.y - 20.0).max(120.0);
    let overview_w = (seam_inner_w - 14.0) * 0.44;
    let zoom_w = (seam_inner_w - 14.0) - overview_w;

    let overview_rect = Rect::new(seam_inner_x, seam_inner_y, overview_w, seam_inner_h);
    let zoom_rect = Rect::new(
        seam_inner_x + overview_w + 14.0,
        seam_inner_y,
        zoom_w,
        seam_inner_h,
    );

    let bot_y = seam_section.origin.y + seam_section.size.y + gap;
    let wizard_w = (content_w - gap) * 0.47;
    let macro_w = (content_w - gap) - wizard_w;

    let wizard_section = Rect::new(pad, bot_y, wizard_w, bot_h);
    let macro_section = Rect::new(pad + wizard_w + gap, bot_y, macro_w, bot_h);

    let wiz_btn_y = (wizard_section.origin.y + wizard_section.size.y - 38.0)
        .max(wizard_section.origin.y + 160.0);
    let wiz_inner_w = (wizard_section.size.x - 24.0).max(120.0);
    let wiz_btn_gap = 8.0_f32;
    let wiz_btn_w = (wiz_inner_w - wiz_btn_gap * 2.0) / 3.0;
    let wiz_btn_h = 26.0_f32;
    let wiz_x0 = wizard_section.origin.x + 12.0;
    let wizard_start_btn = Rect::new(wiz_x0, wiz_btn_y, wiz_btn_w, wiz_btn_h);
    let wizard_cancel_btn = Rect::new(
        wiz_x0 + wiz_btn_w + wiz_btn_gap,
        wiz_btn_y,
        wiz_btn_w,
        wiz_btn_h,
    );
    let wizard_export_btn = Rect::new(
        wiz_x0 + (wiz_btn_w + wiz_btn_gap) * 2.0,
        wiz_btn_y,
        wiz_btn_w,
        wiz_btn_h,
    );

    let legato_w = 108.0_f32;
    let legato_toggle_btn = Rect::new(
        macro_section.origin.x + macro_section.size.x - 12.0 - legato_w,
        macro_section.origin.y + 8.0,
        legato_w,
        20.0,
    );

    let filter_row_y = macro_section.origin.y + 34.0 + 74.0 + 8.0;
    let filter_x0 = macro_section.origin.x + 12.0 + 78.0;
    let filter_avail_w = (macro_section.size.x - 24.0 - 78.0).max(150.0);
    let filter_gap = 6.0_f32;
    let filter_w = (filter_avail_w - filter_gap * (f32::from(FILTER_MODE_COUNT) - 1.0))
        / f32::from(FILTER_MODE_COUNT);
    let mut filter_mode_rects = [Rect::ZERO; FILTER_MODE_COUNT as usize];
    for (idx, slot) in filter_mode_rects.iter_mut().enumerate() {
        *slot = Rect::new(
            filter_x0 + idx as f32 * (filter_w + filter_gap),
            filter_row_y,
            filter_w,
            21.0,
        );
    }

    let sliders_top = filter_row_y + 28.0;
    let sliders_x0 = macro_section.origin.x + 12.0;
    let sliders_w = (macro_section.size.x - 24.0).max(160.0);
    let col_gap = 14.0_f32;
    let col_w = (sliders_w - col_gap) * 0.5;
    let row_h = 28.0_f32;
    let mut macro_slider_rects = [Rect::ZERO; MACRO_PARAM_COUNT as usize];
    for (idx, slot) in macro_slider_rects.iter_mut().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        *slot = Rect::new(
            sliders_x0 + col as f32 * (col_w + col_gap),
            sliders_top + row as f32 * row_h,
            col_w,
            24.0,
        );
    }

    LoopEditorCanvasLayout {
        outer,
        seam_section,
        overview_rect,
        zoom_rect,
        wizard_section,
        macro_section,
        filter_mode_rects,
        macro_slider_rects,
        wizard_start_btn,
        wizard_cancel_btn,
        wizard_export_btn,
        legato_toggle_btn,
    }
}

#[must_use]
pub fn build_loop_editor_autosampler_draw_commands(
    state: &LoopEditorAutoSamplerUiState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, LoopAutoSamplerRenderStats) {
    let bridge = LoopEditorThemeBridge::from_theme_id(state.theme_id);
    let layout = compute_canvas_layout(width_px, height_px);
    let mut cmds = Vec::with_capacity(640);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.outer,
        radii: [8.0; 4],
        fill: LoopEditorThemeBridge::draw(bridge.panel_bg),
        stroke: LoopEditorThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let seam_editor_primitives = append_loop_seam_view_commands(
        &state.loop_editor,
        layout.seam_section,
        layout.overview_rect,
        layout.zoom_rect,
        &bridge,
        &mut cmds,
    );
    let wizard_primitives =
        append_autosampler_wizard_commands(&state.wizard, &layout, &bridge, &mut cmds);
    let macro_panel_primitives =
        append_macro_panel_commands(&state.synth_macro, &layout, &bridge, &mut cmds);

    let stats = LoopAutoSamplerRenderStats {
        total_primitives: cmds.len(),
        seam_editor_primitives,
        wizard_primitives,
        macro_panel_primitives,
    };
    (cmds, stats)
}

pub fn build_loop_editor_autosampler_view(
    state: &LoopEditorAutoSamplerUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> LoopAutoSamplerRenderStats {
    let safe_w = if width_px.is_finite() {
        width_px.max(640.0)
    } else {
        1024.0
    };
    let safe_h = if height_px.is_finite() {
        height_px.max(480.0)
    } else {
        720.0
    };
    let canvas_h = (safe_h - 92.0).max(380.0);
    let canvas_w = (safe_w - 24.0).max(616.0);
    let (cmds, stats) = build_loop_editor_autosampler_draw_commands(state, canvas_w, canvas_h);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::all(12.0))
        .gap(8.0);

    view.container(KEY_AUTOSAMP_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(10.0);

        root.container(KEY_AUTOSAMP_HEADER, header_desc, |header| {
            header.text(
                autosamp_ui_key("daw_loop_autosamp_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.0),
            );
            header.text(
                autosamp_ui_key("daw_loop_autosamp_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(11.0),
            );
            header.badge(
                autosamp_ui_key("daw_loop_autosamp_zone_badge"),
                BadgeDesc::label(state.loop_editor.zone_label_zh.as_str()),
            );
            header.badge(
                autosamp_ui_key("daw_loop_autosamp_corr_badge"),
                BadgeDesc::label(format_seam_correlation(state.loop_editor.seam_correlation)),
            );

            let best_loop_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_AUTO_BEST_LOOP)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_AUTO_BEST_LOOP);
            header.button_action(
                KEY_AUTOSAMP_BEST_LOOP_BTN,
                best_loop_btn,
                LoopEditorAutoSamplerAction::TriggerAutoBestLoop,
            );

            let yin_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_YIN_AUTO_TUNE)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_BTN_YIN_AUTO_TUNE);
            header.button_action(
                KEY_AUTOSAMP_YIN_TUNE_BTN,
                yin_btn,
                LoopEditorAutoSamplerAction::TriggerYinAutoTune,
            );
        });
        root.declare_semantic(KEY_AUTOSAMP_HEADER, Role::Group, COPY_ACC_HEADER);

        root.canvas_draw_list(
            KEY_AUTOSAMP_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        root.declare_semantic(KEY_AUTOSAMP_CANVAS, Role::Group, COPY_ACC_CANVAS);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(10.0);

        root.container(KEY_AUTOSAMP_FOOTER, footer_desc, |footer| {
            footer.badge(
                autosamp_ui_key("daw_loop_autosamp_phase_badge"),
                BadgeDesc::label(state.wizard.phase.label_zh()),
            );
            footer.badge(
                autosamp_ui_key("daw_loop_autosamp_progress_badge"),
                BadgeDesc::label(format_progress_summary(
                    state.wizard.completed_jobs,
                    state.wizard.total_jobs,
                )),
            );

            let is_running = matches!(
                state.wizard.phase,
                AutoSamplerWizardPhase::Capturing | AutoSamplerWizardPhase::TrimmingAndTuning
            );
            let start_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_START_CAPTURE)
                .with_variant(if is_running {
                    ButtonVariant::Subtle
                } else {
                    ButtonVariant::Primary
                })
                .compact()
                .with_accessible_name(COPY_BTN_START_CAPTURE);
            footer.button_action(
                KEY_AUTOSAMP_START_BTN,
                start_btn,
                LoopEditorAutoSamplerAction::StartAutoSamplerCapture,
            );

            let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CANCEL_CAPTURE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_CANCEL_CAPTURE);
            footer.button_action(
                KEY_AUTOSAMP_CANCEL_BTN,
                cancel_btn,
                LoopEditorAutoSamplerAction::CancelAutoSamplerCapture,
            );

            let export_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_EXPORT_SFZ)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_EXPORT_SFZ);
            footer.button_action(
                KEY_AUTOSAMP_EXPORT_BTN,
                export_btn,
                LoopEditorAutoSamplerAction::TriggerExportSfz2,
            );

            let legato_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_LEGATO_GLIDE)
                .with_variant(if state.synth_macro.legato_enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_LEGATO_GLIDE);
            footer.button_action(
                KEY_AUTOSAMP_LEGATO_BTN,
                legato_btn,
                LoopEditorAutoSamplerAction::ToggleLegatoGlide,
            );
        });
        root.declare_semantic(KEY_AUTOSAMP_FOOTER, Role::Group, COPY_ACC_FOOTER);
        root.declare_semantic(KEY_AUTOSAMP_ROOT, Role::Group, COPY_ACC_ROOT);
    });

    stats
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_loop_editor_autosampler(
    state: &LoopEditorAutoSamplerUiState,
    width_px: f32,
    height_px: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<LoopEditorAutoSamplerAction> {
    if !pointer_x.is_finite() || !pointer_y.is_finite() {
        return None;
    }
    let layout = compute_canvas_layout(width_px, height_px);

    if rect_contains(layout.wizard_start_btn, pointer_x, pointer_y) {
        return Some(LoopEditorAutoSamplerAction::StartAutoSamplerCapture);
    }
    if rect_contains(layout.wizard_cancel_btn, pointer_x, pointer_y) {
        return Some(LoopEditorAutoSamplerAction::CancelAutoSamplerCapture);
    }
    if rect_contains(layout.wizard_export_btn, pointer_x, pointer_y) {
        return Some(LoopEditorAutoSamplerAction::TriggerExportSfz2);
    }
    if rect_contains(layout.legato_toggle_btn, pointer_x, pointer_y) {
        return Some(LoopEditorAutoSamplerAction::ToggleLegatoGlide);
    }

    for (idx, mode_rect) in layout.filter_mode_rects.iter().enumerate() {
        if rect_contains(*mode_rect, pointer_x, pointer_y) {
            return Some(LoopEditorAutoSamplerAction::SelectFilterMode(idx as u8));
        }
    }

    for (idx, slider_rect) in layout.macro_slider_rects.iter().enumerate() {
        if rect_contains(*slider_rect, pointer_x, pointer_y) {
            let norm =
                ((pointer_x - slider_rect.origin.x) / slider_rect.size.x.max(1.0)).clamp(0.0, 1.0);
            return Some(LoopEditorAutoSamplerAction::SetMacroParam {
                param_index: idx as u8,
                value_norm: norm,
            });
        }
    }

    if rect_contains(layout.overview_rect, pointer_x, pointer_y) {
        let norm = ((pointer_x - layout.overview_rect.origin.x)
            / layout.overview_rect.size.x.max(1.0))
        .clamp(0.0, 1.0);
        let (s, e) = state.loop_editor.sanitized_loop_bounds();
        let mid = (s + e) * 0.5;
        if norm <= mid {
            return Some(LoopEditorAutoSamplerAction::SetLoopBoundsNorm {
                start_norm: norm,
                end_norm: e,
            });
        }
        return Some(LoopEditorAutoSamplerAction::SetLoopBoundsNorm {
            start_norm: s,
            end_norm: norm,
        });
    }

    None
}
