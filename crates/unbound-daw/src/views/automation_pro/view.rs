use unbound_app::ViewBuilder;
use unbound_app::prelude::{BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role};
use unbound_daw_core::automation_pro::{
    BeatDivision, FollowClipMode, RangeTransformOp, RhythmModifier, StampWaveform,
    TimeStretchAnchor,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::button::ButtonTokens;

use crate::views::automation_pro::canvas::build_automation_pro_canvas_commands;
use crate::views::automation_pro::copy::{
    COPY_ACC_CANVAS, COPY_ACC_STAMP_BAR, COPY_ACC_SUBLANE_LIST, COPY_ACC_TOOLBAR,
    COPY_ACC_TRANSFORM_BAR, COPY_ACC_WORKBENCH_ROOT, COPY_BTN_CANCEL_PREVIEW,
    COPY_BTN_COMMIT_PREVIEW, COPY_BTN_DEPTH_DOWN, COPY_BTN_DEPTH_UP, COPY_BTN_FOLLOW_CLIP_OFF,
    COPY_BTN_FOLLOW_CLIP_ON, COPY_BTN_RESET_DEPTH, COPY_BTN_RESET_TOLERANCE,
    COPY_BTN_STACK_COLLAPSE, COPY_BTN_STACK_EXPAND, COPY_BTN_STAMP_APPLY, COPY_BTN_TOLERANCE_DOWN,
    COPY_BTN_TOLERANCE_UP, COPY_DIV_EIGHTH, COPY_DIV_HALF, COPY_DIV_QUARTER, COPY_DIV_SIXTEENTH,
    COPY_DIV_THIRTY_SECOND, COPY_DIV_WHOLE, COPY_RHYTHM_DOTTED, COPY_RHYTHM_STRAIGHT,
    COPY_RHYTHM_TRIPLET, COPY_SECTION_RANGE_TRANSFORM, COPY_SECTION_SUBLANES,
    COPY_SECTION_WAVE_STAMP, COPY_TOOL_BEZIER, COPY_TOOL_PENCIL, COPY_TOOL_RANGE_TRANSFORM,
    COPY_TOOL_S_CURVE, COPY_TOOL_SELECT, COPY_TOOL_WAVE_STAMP, COPY_TRANSFORM_COMPRESS,
    COPY_TRANSFORM_FLIP, COPY_TRANSFORM_PRUNE, COPY_TRANSFORM_SCALE_DOWN, COPY_TRANSFORM_SCALE_UP,
    COPY_TRANSFORM_STRETCH, COPY_TRANSFORM_TILT_DOWN, COPY_TRANSFORM_TILT_UP,
    COPY_TRANSFORM_TRIM_DOWN, COPY_TRANSFORM_TRIM_UP, COPY_WAVE_SAW_DOWN, COPY_WAVE_SAW_UP,
    COPY_WAVE_SIDECHAIN_PUMP, COPY_WAVE_SINE, COPY_WAVE_SQUARE, COPY_WAVE_TRIANGLE,
    COPY_WORKBENCH_SUBTITLE, COPY_WORKBENCH_TITLE, format_depth_badge, format_sublane_label,
    format_thinning_badge, format_tolerance_badge,
};
use crate::views::automation_pro::state::AutomationProWorkbenchState;
use crate::views::automation_pro::types::{
    AutomationDrawTool, AutomationProAction, AutomationProViewportMetrics,
    KEY_AUTO_PRO_CANCEL_PREVIEW_BTN, KEY_AUTO_PRO_CANVAS, KEY_AUTO_PRO_COMMIT_PREVIEW_BTN,
    KEY_AUTO_PRO_DEPTH_DOWN_BTN, KEY_AUTO_PRO_DEPTH_UP_BTN, KEY_AUTO_PRO_DIV_BTN_BASE,
    KEY_AUTO_PRO_FOLLOW_CLIP_BTN, KEY_AUTO_PRO_HEADER, KEY_AUTO_PRO_RESET_DEPTH_BTN,
    KEY_AUTO_PRO_RESET_TOL_BTN, KEY_AUTO_PRO_RHYTHM_BTN_BASE, KEY_AUTO_PRO_ROOT,
    KEY_AUTO_PRO_STACK_TOGGLE_BTN, KEY_AUTO_PRO_STAMP_APPLY_BTN, KEY_AUTO_PRO_STAMP_BAR,
    KEY_AUTO_PRO_SUBLANE_BTN_BASE, KEY_AUTO_PRO_SUBLANE_LIST, KEY_AUTO_PRO_TOL_DOWN_BTN,
    KEY_AUTO_PRO_TOL_UP_BTN, KEY_AUTO_PRO_TOOL_BTN_BASE, KEY_AUTO_PRO_TOOLBAR,
    KEY_AUTO_PRO_TOOLTIP_OVERLAY, KEY_AUTO_PRO_TRANSFORM_BAR, KEY_AUTO_PRO_TRANSFORM_BTN_BASE,
    KEY_AUTO_PRO_WAVE_BTN_BASE, auto_pro_key, indexed_auto_pro_key,
};
use crate::views::design_system::{
    CanvasSemanticPalette, ElevationCard, RadiusScale, SpacingScale, TypographyRole,
    build_tooltip_overlay, text_style, truncate_with_ellipsis,
};

fn disabled_button_tokens() -> ButtonTokens {
    ButtonTokens {
        fill: Token::CONTROL_DISABLED_BG,
        fill_hover: Token::CONTROL_DISABLED_BG,
        fill_pressed: Token::CONTROL_DISABLED_BG,
        fill_disabled: Token::CONTROL_DISABLED_BG,
        border: Token::CARD_BORDER,
        label: Token::ON_DISABLED,
        label_disabled: Token::ON_DISABLED,
        focus_ring: Token::NONE,
    }
}

pub fn tool_label(tool: AutomationDrawTool) -> &'static str {
    match tool {
        AutomationDrawTool::Select => COPY_TOOL_SELECT,
        AutomationDrawTool::Pencil => COPY_TOOL_PENCIL,
        AutomationDrawTool::Bezier => COPY_TOOL_BEZIER,
        AutomationDrawTool::SCurve => COPY_TOOL_S_CURVE,
        AutomationDrawTool::WaveStamp => COPY_TOOL_WAVE_STAMP,
        AutomationDrawTool::RangeTransform => COPY_TOOL_RANGE_TRANSFORM,
    }
}

pub fn waveform_label(waveform: StampWaveform) -> &'static str {
    match waveform {
        StampWaveform::Sine => COPY_WAVE_SINE,
        StampWaveform::Triangle => COPY_WAVE_TRIANGLE,
        StampWaveform::SawUp => COPY_WAVE_SAW_UP,
        StampWaveform::SawDown => COPY_WAVE_SAW_DOWN,
        StampWaveform::Square => COPY_WAVE_SQUARE,
        StampWaveform::SidechainPump => COPY_WAVE_SIDECHAIN_PUMP,
    }
}

pub fn division_label(division: BeatDivision) -> &'static str {
    match division {
        BeatDivision::Whole => COPY_DIV_WHOLE,
        BeatDivision::Half => COPY_DIV_HALF,
        BeatDivision::Quarter => COPY_DIV_QUARTER,
        BeatDivision::Eighth => COPY_DIV_EIGHTH,
        BeatDivision::Sixteenth => COPY_DIV_SIXTEENTH,
        BeatDivision::ThirtySecond => COPY_DIV_THIRTY_SECOND,
    }
}

pub fn rhythm_label(rhythm: RhythmModifier) -> &'static str {
    match rhythm {
        RhythmModifier::Straight => COPY_RHYTHM_STRAIGHT,
        RhythmModifier::Triplet => COPY_RHYTHM_TRIPLET,
        RhythmModifier::Dotted => COPY_RHYTHM_DOTTED,
    }
}

fn build_header_and_toolbar(state: &AutomationProWorkbenchState, panel: &mut ViewBuilder<'_>) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(SpacingScale::Card.gap_px());
    panel.container(KEY_AUTO_PRO_HEADER, header_desc, |row| {
        row.text(
            auto_pro_key("daw_auto_pro_title"),
            COPY_WORKBENCH_TITLE,
            text_style(TypographyRole::PanelTitle),
        );
        row.text(
            auto_pro_key("daw_auto_pro_subtitle"),
            COPY_WORKBENCH_SUBTITLE,
            text_style(TypographyRole::CaptionLabel),
        );
        row.badge(
            auto_pro_key("daw_auto_pro_status_badge"),
            BadgeDesc::label(state.status_message.clone()),
        );
    });

    let toolbar_card = ElevationCard::raised()
        .row()
        .with_width(Dim::percent(100.0))
        .with_spacing(SpacingScale::Compact)
        .with_radius(RadiusScale::Control);
    toolbar_card.build(KEY_AUTO_PRO_TOOLBAR, panel, |row| {
        for (idx, tool) in AutomationDrawTool::ALL.iter().copied().enumerate() {
            let label = tool_label(tool);
            let key = indexed_auto_pro_key(KEY_AUTO_PRO_TOOL_BTN_BASE, idx);
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if state.active_tool == tool {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            row.button_action(key, btn, AutomationProAction::SelectTool(tool));
            row.declare_semantic(key, Role::Button, label);
        }

        let follow_label = match state.follow_clip_mode {
            FollowClipMode::Enabled => COPY_BTN_FOLLOW_CLIP_ON,
            FollowClipMode::Disabled => COPY_BTN_FOLLOW_CLIP_OFF,
        };
        let follow_btn = ButtonDesc::new(Rect::ZERO, follow_label)
            .with_variant(if state.follow_clip_mode == FollowClipMode::Enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(follow_label);
        row.button_action(
            KEY_AUTO_PRO_FOLLOW_CLIP_BTN,
            follow_btn,
            AutomationProAction::ToggleFollowClip,
        );
        row.declare_semantic(KEY_AUTO_PRO_FOLLOW_CLIP_BTN, Role::Button, follow_label);

        let stack_label = if state.sublanes.expanded {
            COPY_BTN_STACK_COLLAPSE
        } else {
            COPY_BTN_STACK_EXPAND
        };
        let stack_btn = ButtonDesc::new(Rect::ZERO, stack_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(stack_label);
        row.button_action(
            KEY_AUTO_PRO_STACK_TOGGLE_BTN,
            stack_btn,
            AutomationProAction::ToggleSublaneStackExpanded,
        );
        row.declare_semantic(KEY_AUTO_PRO_STACK_TOGGLE_BTN, Role::Button, stack_label);
    });
    panel.declare_semantic(KEY_AUTO_PRO_TOOLBAR, Role::Group, COPY_ACC_TOOLBAR);
}

fn build_context_controls(state: &AutomationProWorkbenchState, panel: &mut ViewBuilder<'_>) {
    let stamp_card = ElevationCard::raised()
        .row()
        .with_width(Dim::percent(100.0))
        .with_spacing(SpacingScale::Compact)
        .with_radius(RadiusScale::Control);
    stamp_card.build(KEY_AUTO_PRO_STAMP_BAR, panel, |row| {
        row.text(
            auto_pro_key("daw_auto_pro_stamp_title"),
            COPY_SECTION_WAVE_STAMP,
            text_style(TypographyRole::Body),
        );
        for (idx, wf) in StampWaveform::ALL.iter().copied().enumerate() {
            let label = waveform_label(wf);
            let key = indexed_auto_pro_key(KEY_AUTO_PRO_WAVE_BTN_BASE, idx);
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if state.stamp_waveform == wf {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            row.button_action(key, btn, AutomationProAction::SelectWaveform(wf));
            row.declare_semantic(key, Role::Button, label);
        }
        for (idx, div) in BeatDivision::ALL.iter().copied().enumerate() {
            let label = division_label(div);
            let key = indexed_auto_pro_key(KEY_AUTO_PRO_DIV_BTN_BASE, idx);
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if state.stamp_division == div {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            row.button_action(key, btn, AutomationProAction::SelectDivision(div));
        }
        for (idx, rhythm) in RhythmModifier::ALL.iter().copied().enumerate() {
            let label = rhythm_label(rhythm);
            let key = indexed_auto_pro_key(KEY_AUTO_PRO_RHYTHM_BTN_BASE, idx);
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if state.stamp_rhythm == rhythm {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            row.button_action(key, btn, AutomationProAction::SelectRhythm(rhythm));
        }
        row.badge(
            auto_pro_key("daw_auto_pro_depth_badge"),
            BadgeDesc::label(format_depth_badge(state.stamp_depth * 100.0)),
        );
        let depth_down = ButtonDesc::new(Rect::ZERO, COPY_BTN_DEPTH_DOWN)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_DEPTH_DOWN);
        row.button_action(
            KEY_AUTO_PRO_DEPTH_DOWN_BTN,
            depth_down,
            AutomationProAction::AdjustStampDepth(-0.1),
        );
        let depth_up = ButtonDesc::new(Rect::ZERO, COPY_BTN_DEPTH_UP)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_DEPTH_UP);
        row.button_action(
            KEY_AUTO_PRO_DEPTH_UP_BTN,
            depth_up,
            AutomationProAction::AdjustStampDepth(0.1),
        );
        let reset_depth = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_DEPTH)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_RESET_DEPTH);
        row.button_action(
            KEY_AUTO_PRO_RESET_DEPTH_BTN,
            reset_depth,
            AutomationProAction::ResetStampDepth,
        );
        let apply_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_STAMP_APPLY)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_BTN_STAMP_APPLY);
        row.button_action(
            KEY_AUTO_PRO_STAMP_APPLY_BTN,
            apply_btn,
            AutomationProAction::ApplyWaveStamp,
        );
        row.declare_semantic(
            KEY_AUTO_PRO_STAMP_APPLY_BTN,
            Role::Button,
            COPY_BTN_STAMP_APPLY,
        );
    });
    panel.declare_semantic(KEY_AUTO_PRO_STAMP_BAR, Role::Group, COPY_ACC_STAMP_BAR);

    let transform_card = ElevationCard::raised()
        .row()
        .with_width(Dim::percent(100.0))
        .with_spacing(SpacingScale::Compact)
        .with_radius(RadiusScale::Control);
    transform_card.build(KEY_AUTO_PRO_TRANSFORM_BAR, panel, |row| {
        row.text(
            auto_pro_key("daw_auto_pro_transform_title"),
            COPY_SECTION_RANGE_TRANSFORM,
            text_style(TypographyRole::Body),
        );
        let preset_ops: [(&str, RangeTransformOp); 10] = [
            (
                COPY_TRANSFORM_TRIM_UP,
                RangeTransformOp::Trim { delta_value: 0.08 },
            ),
            (
                COPY_TRANSFORM_TRIM_DOWN,
                RangeTransformOp::Trim { delta_value: -0.08 },
            ),
            (
                COPY_TRANSFORM_SCALE_UP,
                RangeTransformOp::VerticalScale {
                    factor: 1.25,
                    pivot_value: 0.5,
                },
            ),
            (
                COPY_TRANSFORM_SCALE_DOWN,
                RangeTransformOp::VerticalScale {
                    factor: 0.75,
                    pivot_value: 0.5,
                },
            ),
            (
                COPY_TRANSFORM_TILT_UP,
                RangeTransformOp::Tilt {
                    start_delta: -0.05,
                    end_delta: 0.15,
                },
            ),
            (
                COPY_TRANSFORM_TILT_DOWN,
                RangeTransformOp::Tilt {
                    start_delta: 0.15,
                    end_delta: -0.05,
                },
            ),
            (
                COPY_TRANSFORM_STRETCH,
                RangeTransformOp::TimeStretch {
                    ratio: 1.25,
                    anchor: TimeStretchAnchor::Start,
                },
            ),
            (
                COPY_TRANSFORM_COMPRESS,
                RangeTransformOp::TimeStretch {
                    ratio: 0.75,
                    anchor: TimeStretchAnchor::Start,
                },
            ),
            (
                COPY_TRANSFORM_FLIP,
                RangeTransformOp::VerticalFlip { pivot_value: None },
            ),
            (
                COPY_TRANSFORM_PRUNE,
                RangeTransformOp::PruneRedundant {
                    tolerance: state.thinning_tolerance,
                },
            ),
        ];
        for (idx, (label, op)) in preset_ops.into_iter().enumerate() {
            let key = indexed_auto_pro_key(KEY_AUTO_PRO_TRANSFORM_BTN_BASE, idx);
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(label);
            row.button_action(key, btn, AutomationProAction::PreviewTransform(op));
        }

        row.badge(
            auto_pro_key("daw_auto_pro_tol_badge"),
            BadgeDesc::label(format_tolerance_badge(state.thinning_tolerance * 100.0)),
        );
        let tol_down = ButtonDesc::new(Rect::ZERO, COPY_BTN_TOLERANCE_DOWN)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_TOLERANCE_DOWN);
        row.button_action(
            KEY_AUTO_PRO_TOL_DOWN_BTN,
            tol_down,
            AutomationProAction::AdjustThinningTolerance(-0.005),
        );
        let tol_up = ButtonDesc::new(Rect::ZERO, COPY_BTN_TOLERANCE_UP)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_TOLERANCE_UP);
        row.button_action(
            KEY_AUTO_PRO_TOL_UP_BTN,
            tol_up,
            AutomationProAction::AdjustThinningTolerance(0.005),
        );
        let reset_tol = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_TOLERANCE)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_RESET_TOLERANCE);
        row.button_action(
            KEY_AUTO_PRO_RESET_TOL_BTN,
            reset_tol,
            AutomationProAction::ResetThinningTolerance,
        );

        if let Some(report) = &state.last_thinning_report {
            row.badge(
                auto_pro_key("daw_auto_pro_thin_badge"),
                BadgeDesc::label(format_thinning_badge(
                    report.original_count,
                    report.simplified_count,
                    report.compression_ratio * 100.0,
                )),
            );
        }

        if state.transform_preview.is_some() {
            let commit_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_COMMIT_PREVIEW)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_COMMIT_PREVIEW);
            row.button_action(
                KEY_AUTO_PRO_COMMIT_PREVIEW_BTN,
                commit_btn,
                AutomationProAction::CommitTransformPreview,
            );

            let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CANCEL_PREVIEW)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_CANCEL_PREVIEW);
            row.button_action(
                KEY_AUTO_PRO_CANCEL_PREVIEW_BTN,
                cancel_btn,
                AutomationProAction::CancelTransformPreview,
            );
        } else {
            let disabled_tokens = disabled_button_tokens();
            let commit_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_COMMIT_PREVIEW)
                .with_tokens(disabled_tokens)
                .compact()
                .with_accessible_name(COPY_BTN_COMMIT_PREVIEW);
            row.button(KEY_AUTO_PRO_COMMIT_PREVIEW_BTN, commit_btn);

            let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CANCEL_PREVIEW)
                .with_tokens(disabled_tokens)
                .compact()
                .with_accessible_name(COPY_BTN_CANCEL_PREVIEW);
            row.button(KEY_AUTO_PRO_CANCEL_PREVIEW_BTN, cancel_btn);
        }
        row.declare_semantic(
            KEY_AUTO_PRO_COMMIT_PREVIEW_BTN,
            Role::Button,
            COPY_BTN_COMMIT_PREVIEW,
        );
        row.declare_semantic(
            KEY_AUTO_PRO_CANCEL_PREVIEW_BTN,
            Role::Button,
            COPY_BTN_CANCEL_PREVIEW,
        );
    });
    panel.declare_semantic(
        KEY_AUTO_PRO_TRANSFORM_BAR,
        Role::Group,
        COPY_ACC_TRANSFORM_BAR,
    );
}

pub fn build_automation_pro_workbench(
    state: &AutomationProWorkbenchState,
    metrics: AutomationProViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_spacing = if metrics.compact {
        SpacingScale::Standard
    } else {
        SpacingScale::Card
    };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_px))
        .height(Dim::px(metrics.height_px))
        .fill(Token::SURFACE.raw())
        .padding(root_spacing.edges())
        .gap(SpacingScale::Standard.gap_px());

    view.container(KEY_AUTO_PRO_ROOT, root_desc, |panel| {
        build_header_and_toolbar(state, panel);
        build_context_controls(state, panel);

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(SpacingScale::Card.gap_px());
        panel.container(auto_pro_key("daw_auto_pro_body_row"), body_desc, |row| {
            let sidebar_card = ElevationCard::sunken()
                .with_width(Dim::px(metrics.sidebar_width_px))
                .with_spacing(SpacingScale::Standard)
                .with_radius(RadiusScale::Control);
            sidebar_card.build(KEY_AUTO_PRO_SUBLANE_LIST, row, |sidebar| {
                sidebar.text(
                    auto_pro_key("daw_auto_pro_sublanes_title"),
                    COPY_SECTION_SUBLANES,
                    text_style(TypographyRole::SectionTitle),
                );
                for (idx, lane) in state.sublanes.subtracks.iter().enumerate() {
                    let is_active = state.sublanes.active_lane_id == Some(lane.lane_id);
                    let raw_label =
                        format_sublane_label(&lane.display_name, lane.points.len(), lane.visible);
                    let label = if metrics.compact {
                        truncate_with_ellipsis(&raw_label, 14)
                    } else {
                        raw_label
                    };
                    let key = indexed_auto_pro_key(KEY_AUTO_PRO_SUBLANE_BTN_BASE, idx);
                    let btn = ButtonDesc::new(Rect::ZERO, label.clone())
                        .with_variant(if is_active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label.clone());
                    sidebar.button_action(
                        key,
                        btn,
                        AutomationProAction::SelectActiveSublane(lane.lane_id),
                    );
                    sidebar.declare_semantic(key, Role::Button, label);
                }
            });
            row.declare_semantic(
                KEY_AUTO_PRO_SUBLANE_LIST,
                Role::Group,
                COPY_ACC_SUBLANE_LIST,
            );

            let cmds = build_automation_pro_canvas_commands(
                state,
                metrics.canvas_size.x,
                metrics.canvas_size.y,
            );
            row.canvas_draw_list(KEY_AUTO_PRO_CANVAS, Some(metrics.canvas_size), cmds);
            row.declare_semantic(KEY_AUTO_PRO_CANVAS, Role::Canvas, COPY_ACC_CANVAS);
        });

        if let Some(desc) = state.tooltip.active_desc() {
            let theme_id = CanvasSemanticPalette::from_theme_kind(state.theme).theme_id;
            build_tooltip_overlay(KEY_AUTO_PRO_TOOLTIP_OVERLAY, desc, theme_id, panel);
        }
    });
    view.declare_semantic(KEY_AUTO_PRO_ROOT, Role::Group, COPY_ACC_WORKBENCH_ROOT);
}
