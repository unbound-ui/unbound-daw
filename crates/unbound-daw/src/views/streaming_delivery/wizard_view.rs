use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::streaming_delivery::certificate_view::build_compliance_certificate_preview;
use crate::views::streaming_delivery::copy::{
    COPY_ACC_PROGRESS_CANVAS, COPY_ACC_WIZARD_PANEL, COPY_BTN_CANCEL_EXPORT, COPY_BTN_CEILING_DOWN,
    COPY_BTN_CEILING_UP, COPY_BTN_SELECT_ALL_STEMS, COPY_BTN_START_EXPORT, COPY_BTN_TARGET_DOWN,
    COPY_BTN_TARGET_UP, COPY_DITHER_OFF, COPY_DITHER_SHAPED, COPY_DITHER_TPDF, COPY_FMT_FLAC_16,
    COPY_FMT_FLAC_24, COPY_FMT_MP3, COPY_FMT_OGG_VORBIS, COPY_FMT_WAV_16, COPY_FMT_WAV_24,
    COPY_FMT_WAV_32F, COPY_LIMITER_OFF, COPY_LIMITER_ON, COPY_PRESET_CLUB_LOUD, COPY_PRESET_CUSTOM,
    COPY_PRESET_HIRES_STREAMING, COPY_PRESET_STREAMING_STD, COPY_SCOPE_ALL_STEMS_MASTER,
    COPY_SCOPE_MASTER_ONLY, COPY_SCOPE_SELECTED_STEMS, COPY_SECTION_FORMAT, COPY_SECTION_PRESET,
    COPY_SECTION_PROCESSING, COPY_SECTION_PROGRESS, COPY_SECTION_STEMS, COPY_STAGE_COMPLETED,
    COPY_STAGE_FAILED, COPY_STAGE_IDLE, COPY_STAGE_RUNNING, COPY_WIZARD_SUBTITLE,
    COPY_WIZARD_TITLE, format_progress_caption, format_stem_item_label, format_target_badge,
};
use crate::views::streaming_delivery::state::StreamingDeliveryWizardState;
use crate::views::streaming_delivery::types::{
    DeliveryProgressState, DitherModeOption, KEY_DELIVERY_CANCEL_BTN,
    KEY_DELIVERY_CEILING_DOWN_BTN, KEY_DELIVERY_CEILING_UP_BTN, KEY_DELIVERY_DITHER_BTN_BASE,
    KEY_DELIVERY_DITHER_ROW, KEY_DELIVERY_FORMAT_BTN_BASE, KEY_DELIVERY_FORMAT_ROW,
    KEY_DELIVERY_HEADER, KEY_DELIVERY_LIMITER_BTN, KEY_DELIVERY_PRESET_BTN_BASE,
    KEY_DELIVERY_PRESET_ROW, KEY_DELIVERY_PROGRESS_CANVAS, KEY_DELIVERY_ROOT,
    KEY_DELIVERY_SCOPE_BTN_BASE, KEY_DELIVERY_SCOPE_ROW, KEY_DELIVERY_SELECT_ALL_STEMS_BTN,
    KEY_DELIVERY_START_BTN, KEY_DELIVERY_STEM_BTN_BASE, KEY_DELIVERY_STEM_LIST_ROW,
    KEY_DELIVERY_TARGET_DOWN_BTN, KEY_DELIVERY_TARGET_UP_BTN, StemExportScopeOption,
    StreamingDeliveryAction, StreamingDeliveryViewportMetrics, StreamingFormatOption,
    StreamingPresetOption, delivery_key, indexed_delivery_key,
};
use crate::views::tracks::is_dark_theme;

pub fn preset_option_label(preset: StreamingPresetOption) -> &'static str {
    match preset {
        StreamingPresetOption::SpotifyStandard => COPY_PRESET_STREAMING_STD,
        StreamingPresetOption::AppleMusicStandard => COPY_PRESET_HIRES_STREAMING,
        StreamingPresetOption::ClubHighLoudness => COPY_PRESET_CLUB_LOUD,
        StreamingPresetOption::Custom => COPY_PRESET_CUSTOM,
    }
}

pub fn format_option_label(format: StreamingFormatOption) -> &'static str {
    match format {
        StreamingFormatOption::Wav16 => COPY_FMT_WAV_16,
        StreamingFormatOption::Wav24 => COPY_FMT_WAV_24,
        StreamingFormatOption::Wav32f => COPY_FMT_WAV_32F,
        StreamingFormatOption::Flac16 => COPY_FMT_FLAC_16,
        StreamingFormatOption::Flac24 => COPY_FMT_FLAC_24,
        StreamingFormatOption::OggVorbis => COPY_FMT_OGG_VORBIS,
        StreamingFormatOption::Mp3 => COPY_FMT_MP3,
    }
}

pub fn dither_option_label(mode: DitherModeOption) -> &'static str {
    match mode {
        DitherModeOption::Off => COPY_DITHER_OFF,
        DitherModeOption::Tpdf => COPY_DITHER_TPDF,
        DitherModeOption::TpdfNoiseShaped => COPY_DITHER_SHAPED,
    }
}

pub fn scope_option_label(scope: StemExportScopeOption) -> &'static str {
    match scope {
        StemExportScopeOption::MasterOnly => COPY_SCOPE_MASTER_ONLY,
        StemExportScopeOption::SelectedStems => COPY_SCOPE_SELECTED_STEMS,
        StemExportScopeOption::AllStemsAndMaster => COPY_SCOPE_ALL_STEMS_MASTER,
    }
}

pub fn build_delivery_progress_commands(
    state: &StreamingDeliveryWizardState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 66, 84, 255])
    } else {
        Draw2dColor::Rgba([196, 204, 218, 255])
    };
    let (ratio, fill_color) = match &state.progress {
        DeliveryProgressState::Idle => (
            0.0_f32,
            if dark {
                Draw2dColor::Rgba([76, 132, 224, 255])
            } else {
                Draw2dColor::Rgba([38, 98, 198, 255])
            },
        ),
        DeliveryProgressState::Running {
            progress_percent, ..
        } => (
            (progress_percent / 100.0).clamp(0.0, 1.0),
            if dark {
                Draw2dColor::Rgba([76, 152, 242, 255])
            } else {
                Draw2dColor::Rgba([34, 108, 212, 255])
            },
        ),
        DeliveryProgressState::Completed => (
            1.0_f32,
            if dark {
                Draw2dColor::Rgba([62, 198, 134, 255])
            } else {
                Draw2dColor::Rgba([28, 148, 92, 255])
            },
        ),
        DeliveryProgressState::Failed(_) => (
            1.0_f32,
            if dark {
                Draw2dColor::Rgba([236, 82, 82, 255])
            } else {
                Draw2dColor::Rgba([202, 42, 42, 255])
            },
        ),
    };

    let mut cmds = Vec::with_capacity(2);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_w = (canvas_w - 4.0).max(0.0) * ratio;
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, fill_w, (canvas_h - 4.0).max(0.0)),
            fill: fill_color,
            stroke: fill_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    cmds
}

pub fn build_streaming_delivery_wizard(
    state: &StreamingDeliveryWizardState,
    metrics: StreamingDeliveryViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 5.0 } else { 8.0 });

    view.container(KEY_DELIVERY_ROOT, root_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(KEY_DELIVERY_HEADER, header_desc, |header| {
            header.text(
                delivery_key("daw_delivery_title"),
                COPY_WIZARD_TITLE,
                TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
            );
            let stage = match &state.progress {
                DeliveryProgressState::Idle => COPY_STAGE_IDLE,
                DeliveryProgressState::Running { .. } => COPY_STAGE_RUNNING,
                DeliveryProgressState::Completed => COPY_STAGE_COMPLETED,
                DeliveryProgressState::Failed(_) => COPY_STAGE_FAILED,
            };
            header.badge(
                delivery_key("daw_delivery_stage_badge"),
                BadgeDesc::label(stage),
            );
        });

        if !metrics.narrow {
            panel.text(
                delivery_key("daw_delivery_subtitle"),
                COPY_WIZARD_SUBTITLE,
                TextStyle::sized(11.0),
            );
        }

        panel.text(
            delivery_key("daw_delivery_preset_title"),
            COPY_SECTION_PRESET,
            TextStyle::sized(12.0),
        );
        let preset_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_DELIVERY_PRESET_ROW, preset_row_desc, |row| {
            for (idx, preset) in StreamingPresetOption::ALL.iter().copied().enumerate() {
                let active = state.config.preset == preset;
                let label = preset_option_label(preset);
                let key = indexed_delivery_key(KEY_DELIVERY_PRESET_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, btn, StreamingDeliveryAction::SelectPreset(preset));
                row.declare_semantic(key, Role::Button, label);
            }
        });

        let target_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            delivery_key("daw_delivery_target_row"),
            target_row_desc,
            |row| {
                row.badge(
                    delivery_key("daw_delivery_target_badge"),
                    BadgeDesc::label(format_target_badge(
                        state.config.target_lufs,
                        state.config.true_peak_ceiling_dbtp,
                    )),
                );
                let td = ButtonDesc::new(Rect::ZERO, COPY_BTN_TARGET_DOWN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_TARGET_DOWN);
                row.button_action(
                    KEY_DELIVERY_TARGET_DOWN_BTN,
                    td,
                    StreamingDeliveryAction::StepTargetLufs(-1.0),
                );
                let tu = ButtonDesc::new(Rect::ZERO, COPY_BTN_TARGET_UP)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_TARGET_UP);
                row.button_action(
                    KEY_DELIVERY_TARGET_UP_BTN,
                    tu,
                    StreamingDeliveryAction::StepTargetLufs(1.0),
                );
                let cd = ButtonDesc::new(Rect::ZERO, COPY_BTN_CEILING_DOWN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_CEILING_DOWN);
                row.button_action(
                    KEY_DELIVERY_CEILING_DOWN_BTN,
                    cd,
                    StreamingDeliveryAction::StepTruePeakCeiling(-0.5),
                );
                let cu = ButtonDesc::new(Rect::ZERO, COPY_BTN_CEILING_UP)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_CEILING_UP);
                row.button_action(
                    KEY_DELIVERY_CEILING_UP_BTN,
                    cu,
                    StreamingDeliveryAction::StepTruePeakCeiling(0.5),
                );
            },
        );

        panel.text(
            delivery_key("daw_delivery_format_title"),
            COPY_SECTION_FORMAT,
            TextStyle::sized(12.0),
        );
        let format_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_DELIVERY_FORMAT_ROW, format_row_desc, |row| {
            for (idx, fmt) in StreamingFormatOption::ALL.iter().copied().enumerate() {
                let active = state.config.format == fmt;
                let label = format_option_label(fmt);
                let key = indexed_delivery_key(KEY_DELIVERY_FORMAT_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, btn, StreamingDeliveryAction::SelectFormat(fmt));
                row.declare_semantic(key, Role::Button, label);
            }
        });

        panel.text(
            delivery_key("daw_delivery_processing_title"),
            COPY_SECTION_PROCESSING,
            TextStyle::sized(12.0),
        );
        let dither_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_DELIVERY_DITHER_ROW, dither_row_desc, |row| {
            for (idx, mode) in DitherModeOption::ALL.iter().copied().enumerate() {
                let active = state.config.dither_mode == mode;
                let label = dither_option_label(mode);
                let key = indexed_delivery_key(KEY_DELIVERY_DITHER_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, btn, StreamingDeliveryAction::SelectDitherMode(mode));
                row.declare_semantic(key, Role::Button, label);
            }
            let lim_label = if state.config.enable_true_peak_limiter {
                COPY_LIMITER_ON
            } else {
                COPY_LIMITER_OFF
            };
            let lim_btn = ButtonDesc::new(Rect::ZERO, lim_label)
                .with_variant(if state.config.enable_true_peak_limiter {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(lim_label);
            row.button_action(
                KEY_DELIVERY_LIMITER_BTN,
                lim_btn,
                StreamingDeliveryAction::ToggleTruePeakLimiter,
            );
            row.declare_semantic(KEY_DELIVERY_LIMITER_BTN, Role::Button, lim_label);
        });

        panel.text(
            delivery_key("daw_delivery_stems_title"),
            COPY_SECTION_STEMS,
            TextStyle::sized(12.0),
        );
        let scope_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_DELIVERY_SCOPE_ROW, scope_row_desc, |row| {
            for (idx, scope) in StemExportScopeOption::ALL.iter().copied().enumerate() {
                let active = state.config.scope == scope;
                let label = scope_option_label(scope);
                let key = indexed_delivery_key(KEY_DELIVERY_SCOPE_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, btn, StreamingDeliveryAction::SelectScope(scope));
                row.declare_semantic(key, Role::Button, label);
            }
            let select_all_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_SELECT_ALL_STEMS)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_SELECT_ALL_STEMS);
            row.button_action(
                KEY_DELIVERY_SELECT_ALL_STEMS_BTN,
                select_all_btn,
                StreamingDeliveryAction::SelectAllStems,
            );
        });

        let stem_list_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_DELIVERY_STEM_LIST_ROW, stem_list_desc, |row| {
            for (idx, stem) in state.stems.iter().enumerate() {
                let label = format_stem_item_label(&stem.track_name, stem.selected);
                let key = indexed_delivery_key(KEY_DELIVERY_STEM_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label.clone())
                    .with_variant(if stem.selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(
                    key,
                    btn,
                    StreamingDeliveryAction::ToggleStemTrack(stem.track_id),
                );
            }
        });

        let action_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(
            delivery_key("daw_delivery_action_row"),
            action_row_desc,
            |row| {
                let start_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_START_EXPORT)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_BTN_START_EXPORT);
                row.button_action(
                    KEY_DELIVERY_START_BTN,
                    start_btn,
                    StreamingDeliveryAction::StartExport,
                );
                row.declare_semantic(KEY_DELIVERY_START_BTN, Role::Button, COPY_BTN_START_EXPORT);

                if matches!(state.progress, DeliveryProgressState::Running { .. }) {
                    let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CANCEL_EXPORT)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_CANCEL_EXPORT);
                    row.button_action(
                        KEY_DELIVERY_CANCEL_BTN,
                        cancel_btn,
                        StreamingDeliveryAction::CancelExport,
                    );
                    row.declare_semantic(
                        KEY_DELIVERY_CANCEL_BTN,
                        Role::Button,
                        COPY_BTN_CANCEL_EXPORT,
                    );
                }
            },
        );

        panel.text(
            delivery_key("daw_delivery_progress_title"),
            COPY_SECTION_PROGRESS,
            TextStyle::sized(12.0),
        );
        let cmds = build_delivery_progress_commands(
            state,
            metrics.progress_bar_size.x,
            metrics.progress_bar_size.y,
        );
        panel.canvas_draw_list(
            KEY_DELIVERY_PROGRESS_CANVAS,
            Some(metrics.progress_bar_size),
            cmds,
        );
        panel.declare_semantic(
            KEY_DELIVERY_PROGRESS_CANVAS,
            Role::Canvas,
            COPY_ACC_PROGRESS_CANVAS,
        );

        let caption = match &state.progress {
            DeliveryProgressState::Idle => state.status_message.clone(),
            DeliveryProgressState::Running {
                progress_percent,
                current_label,
            } => format_progress_caption(*progress_percent, current_label),
            DeliveryProgressState::Completed => COPY_STAGE_COMPLETED.to_string(),
            DeliveryProgressState::Failed(reason) => format!("{COPY_STAGE_FAILED}：{reason}"),
        };
        panel.text(
            delivery_key("daw_delivery_progress_caption"),
            caption,
            TextStyle::sized(11.0),
        );

        build_compliance_certificate_preview(state.certificate_preview.as_ref(), metrics, panel);
    });
    view.declare_semantic(KEY_DELIVERY_ROOT, Role::Group, COPY_ACC_WIZARD_PANEL);
}
