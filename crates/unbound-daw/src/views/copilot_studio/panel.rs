use std::collections::BTreeSet;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextInputDesc, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::text_input::ValidationState;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::copilot_studio::copy::{
    COPY_ACC_ACCOMP_SELECTOR, COPY_ACC_AUDITION_BAR, COPY_ACC_DELTA_BAR, COPY_ACC_DIFF_CARD,
    COPY_ACC_FOOTER, COPY_ACC_MIX_DOCTOR, COPY_ACC_PROMPT_BOX, COPY_ACC_RISK_METER, COPY_ACC_ROOT,
    COPY_ACC_TABS, COPY_ACCOMP_BASS_LABEL, COPY_ACCOMP_CHORD_LABEL, COPY_ACCOMP_CHORD_PLACEHOLDER,
    COPY_ACCOMP_KEY_LABEL, COPY_ACCOMP_METER_LABEL, COPY_ACCOMP_STYLE_LABEL, COPY_ACCOMP_SUBTITLE,
    COPY_ACCOMP_TEXTURE_LABEL, COPY_ACCOMP_TITLE, COPY_AUDITION_BAR_LABEL,
    COPY_BTN_ACK_WARNING_OFF, COPY_BTN_ACK_WARNING_ON, COPY_BTN_ARM_CONFIRM,
    COPY_BTN_CANCEL_CONFIRM, COPY_BTN_CLEAR_PROMPT, COPY_BTN_COMMIT_NOW, COPY_BTN_GENERATE_ACCOMP,
    COPY_BTN_ROLLBACK_DISCARD, COPY_BTN_ROLLBACK_REVERT, COPY_BTN_RUN_DRY_RUN, COPY_BTN_SELECT_ALL,
    COPY_BTN_SELECT_NONE, COPY_BTN_STAGE_MIX_DOCTOR, COPY_BTN_STEP_SEED, COPY_CHANGE_SELECTED_MARK,
    COPY_CHANGE_UNSELECTED_MARK, COPY_DEPENDENCY_TAG, COPY_DIFF_EMPTY_HINT, COPY_DIFF_EMPTY_TITLE,
    COPY_DIFF_SECTION_TITLE, COPY_GATE_CLEAR, COPY_GATE_HARD_PREFIX, COPY_GATE_SOFT_PREFIX,
    COPY_MIX_DOCTOR_EMPTY, COPY_MIX_DOCTOR_SUBTITLE, COPY_MIX_DOCTOR_TITLE, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_PROMPT_PLACEHOLDER, COPY_PROMPT_SECTION_TITLE, COPY_SLOT_EMPTY_TAG,
    COPY_THEME_DARK, COPY_THEME_LIGHT, COPY_TRACK_TOGGLE_BTN, accomp_style_label,
    audition_slot_label, bass_pocket_label, change_target_kind_label, chord_preset_label,
    confirmation_stage_label, format_acoustic_summary, format_bars_and_seed,
    format_selected_summary, harmony_texture_label, key_root_label, mix_doctor_category_label,
    prompt_preset_label, risk_level_label, scale_mode_label, tab_label, time_signature_label,
};
use crate::views::copilot_studio::state::CopilotStudioUiState;
use crate::views::copilot_studio::types::{
    AccompStyle, AcousticMetricsDelta, AffectedChangeItem, AuditionSlot, BassPocketMode,
    ChordProgressionPreset, ConfirmationStage, CopilotStudioAction, CopilotStudioTab,
    CopilotStudioViewportMetrics, DryRunProposal, HarmonyTexture, KEY_ACCOMP_GENERATE_BTN,
    KEY_ACCOMP_PANEL, KEY_AUDITION_BAR, KEY_AUDITION_SLOT_BTN_BASE, KEY_CONFIRM_ARM_BTN,
    KEY_CONFIRM_CANCEL_BTN, KEY_CONFIRM_COMMIT_BTN, KEY_COPILOT_ROOT, KEY_DIFF_ITEM_BTN_BASE,
    KEY_DIFF_PREVIEW_CARD, KEY_DIFF_SCROLL, KEY_FOOTER_BAR, KEY_MIX_DOCTOR_CATEGORY_BTN_BASE,
    KEY_MIX_DOCTOR_ITEM_BTN_BASE, KEY_MIX_DOCTOR_PANEL, KEY_MIX_DOCTOR_STAGE_BTN,
    KEY_PROMPT_CLEAR_BTN, KEY_PROMPT_INPUT, KEY_PROMPT_PRESET_BTN_BASE, KEY_PROMPT_SUBMIT_BTN,
    KEY_RISK_METER_CANVAS, KEY_ROLLBACK_BTN, KEY_SELECT_ALL_BTN, KEY_SELECT_NONE_BTN,
    KEY_SOFT_WARNING_ACK_BTN, KEY_STATUS_LINE, KEY_TAB_BTN_BASE, KEY_TRACK_TOGGLE_BTN_BASE,
    MixDoctorCategory, MusicalKeyRoot, MusicalScaleMode, PromptPreset, RiskLevel, SafetyGateStatus,
    TimeSignaturePreset, copilot_studio_key, indexed_copilot_key,
};
use crate::views::tracks::is_dark_theme;

fn risk_rgba(level: RiskLevel, dark: bool) -> Draw2dColor {
    match (level, dark) {
        (RiskLevel::Low, true) => Draw2dColor::Rgba([62, 198, 134, 255]),
        (RiskLevel::Low, false) => Draw2dColor::Rgba([28, 148, 92, 255]),
        (RiskLevel::Moderate, true) => Draw2dColor::Rgba([238, 180, 56, 255]),
        (RiskLevel::Moderate, false) => Draw2dColor::Rgba([196, 128, 18, 255]),
        (RiskLevel::High, true) => Draw2dColor::Rgba([242, 126, 62, 255]),
        (RiskLevel::High, false) => Draw2dColor::Rgba([206, 88, 24, 255]),
        (RiskLevel::Blocked, true) => Draw2dColor::Rgba([236, 76, 76, 255]),
        (RiskLevel::Blocked, false) => Draw2dColor::Rgba([196, 38, 38, 255]),
    }
}

pub fn build_risk_meter_commands(
    level: RiskLevel,
    theme: ThemeKind,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(theme);
    let bg = if dark {
        Draw2dColor::Rgba([24, 28, 38, 255])
    } else {
        Draw2dColor::Rgba([236, 240, 246, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 66, 84, 255])
    } else {
        Draw2dColor::Rgba([194, 202, 216, 255])
    };
    let w = size.x.max(48.0);
    let h = size.y.max(10.0);
    let mut cmds = Vec::with_capacity(6);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let active_segments = usize::from(level.severity_score());
    let seg_gap = 3.0;
    let inner_w = (w - 4.0 - seg_gap * 3.0).max(8.0);
    let seg_w = inner_w * 0.25;
    let seg_h = (h - 4.0).max(4.0);
    let active_color = risk_rgba(level, dark);
    let inactive_color = if dark {
        Draw2dColor::Rgba([44, 50, 64, 255])
    } else {
        Draw2dColor::Rgba([212, 218, 228, 255])
    };
    for idx in 0..4 {
        let x = 2.0 + (idx as f32) * (seg_w + seg_gap);
        let fill = if idx < active_segments {
            active_color
        } else {
            inactive_color
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, 2.0, seg_w, seg_h),
            fill,
            stroke: fill,
            stroke_width: 0.0,
            opacity: if idx < active_segments { 0.95 } else { 0.55 },
        });
    }
    cmds
}

pub fn build_acoustic_delta_bar_commands(
    delta: &AcousticMetricsDelta,
    theme: ThemeKind,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(theme);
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
    let before_color = if dark {
        Draw2dColor::Rgba([128, 138, 160, 220])
    } else {
        Draw2dColor::Rgba([134, 144, 166, 220])
    };
    let after_color = if dark {
        Draw2dColor::Rgba([74, 174, 248, 255])
    } else {
        Draw2dColor::Rgba([26, 118, 210, 255])
    };
    let w = size.x.max(48.0);
    let h = size.y.max(10.0);
    let inner_w = (w - 4.0).max(0.0);
    let bar_h = ((h - 6.0) * 0.5).max(3.0);
    let before_norm = delta.masking_score_before.clamp(0.0, 1.0);
    let after_norm = delta.masking_score_after.clamp(0.0, 1.0);
    let mut cmds = Vec::with_capacity(5);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let bw = inner_w * before_norm;
    if bw > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, bw, bar_h),
            fill: before_color,
            stroke: before_color,
            stroke_width: 0.0,
            opacity: 0.85,
        });
    }
    let aw = inner_w * after_norm;
    if aw > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 4.0 + bar_h, aw, bar_h),
            fill: after_color,
            stroke: after_color,
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(2.0 + bw, 1.0),
        end: Vec2::new(2.0 + bw, (h - 1.0).max(1.0)),
        color: before_color,
        width: 1.5,
        opacity: 0.9,
    });
    cmds
}

fn build_header_and_audition_bar(
    state: &CopilotStudioUiState,
    metrics: CopilotStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_AUDITION_BAR, header_desc, |bar| {
        let title_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        bar.container(
            copilot_studio_key("daw_copilot_header_title_row"),
            title_row,
            |row| {
                row.text(
                    copilot_studio_key("daw_copilot_title"),
                    COPY_PANEL_TITLE,
                    TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
                );
                row.badge(
                    copilot_studio_key("daw_copilot_stage_badge"),
                    BadgeDesc::label(confirmation_stage_label(state.confirmation_stage)),
                );
                row.badge(
                    copilot_studio_key("daw_copilot_theme_badge"),
                    BadgeDesc::label(if is_dark_theme(state.theme) {
                        COPY_THEME_DARK
                    } else {
                        COPY_THEME_LIGHT
                    }),
                );
            },
        );

        bar.text(
            copilot_studio_key("daw_copilot_subtitle"),
            COPY_PANEL_SUBTITLE,
            TextStyle::sized(11.0),
        );

        let tabs_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        let tabs_key = copilot_studio_key("daw_copilot_tabs_row");
        bar.container(tabs_key, tabs_row, |row| {
            for tab in CopilotStudioTab::ALL {
                let active = state.active_tab == tab;
                let label = tab_label(tab);
                let btn_key = indexed_copilot_key(KEY_TAB_BTN_BASE, tab.index());
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(btn_key, btn, CopilotStudioAction::SelectTab(tab));
                row.declare_semantic(btn_key, Role::Button, label);
            }
        });
        bar.declare_semantic(tabs_key, Role::Group, COPY_ACC_TABS);

        let slot_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
            .gap(6.0);
        bar.container(
            copilot_studio_key("daw_copilot_slot_row"),
            slot_row,
            |row| {
                row.text(
                    copilot_studio_key("daw_copilot_slot_label"),
                    COPY_AUDITION_BAR_LABEL,
                    TextStyle::sized(11.0),
                );
                for slot in AuditionSlot::ALL {
                    let active = state.active_slot == slot;
                    let available =
                        slot == AuditionSlot::Baseline || state.proposals.contains_key(&slot);
                    let label = if available {
                        format!("{} ({})", audition_slot_label(slot), slot.index() + 1)
                    } else {
                        format!("{} · {}", audition_slot_label(slot), COPY_SLOT_EMPTY_TAG)
                    };
                    let btn_key = indexed_copilot_key(KEY_AUDITION_SLOT_BTN_BASE, slot.index());
                    let btn = ButtonDesc::new(Rect::ZERO, label.clone())
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label.clone());
                    row.button_action(btn_key, btn, CopilotStudioAction::SwitchAuditionSlot(slot));
                    row.declare_semantic(btn_key, Role::Button, label);
                }
            },
        );
    });
    view.declare_semantic(KEY_AUDITION_BAR, Role::Group, COPY_ACC_AUDITION_BAR);
}

fn build_prompt_input_section(
    state: &CopilotStudioUiState,
    metrics: CopilotStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let section_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);
    let box_key = copilot_studio_key("daw_copilot_prompt_section");
    view.container(box_key, section_desc, |sec| {
        sec.text(
            copilot_studio_key("daw_copilot_prompt_title"),
            COPY_PROMPT_SECTION_TITLE,
            TextStyle::sized(12.0),
        );
        let input_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        sec.container(
            copilot_studio_key("daw_copilot_prompt_row"),
            input_row,
            |row| {
                let validation = if state.prompt_error.is_some() {
                    ValidationState::Error
                } else {
                    ValidationState::None
                };
                let input_desc = TextInputDesc::new(Rect::ZERO)
                    .with_value(state.prompt_draft.clone())
                    .with_placeholder(COPY_PROMPT_PLACEHOLDER)
                    .with_accessible_name(COPY_ACC_PROMPT_BOX)
                    .with_validation(validation);
                let input_w =
                    (metrics.width - if metrics.narrow { 200.0 } else { 260.0 }).max(140.0);
                row.text_input_sized(KEY_PROMPT_INPUT, input_desc, input_w);
                row.declare_semantic(KEY_PROMPT_INPUT, Role::TextInput, COPY_ACC_PROMPT_BOX);

                let submit_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RUN_DRY_RUN)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_BTN_RUN_DRY_RUN);
                row.button_action(
                    KEY_PROMPT_SUBMIT_BTN,
                    submit_btn,
                    CopilotStudioAction::SubmitPromptDryRun,
                );
                row.declare_semantic(KEY_PROMPT_SUBMIT_BTN, Role::Button, COPY_BTN_RUN_DRY_RUN);

                let clear_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CLEAR_PROMPT)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_CLEAR_PROMPT);
                row.button_action(
                    KEY_PROMPT_CLEAR_BTN,
                    clear_btn,
                    CopilotStudioAction::ClearPromptDraft,
                );
                row.declare_semantic(KEY_PROMPT_CLEAR_BTN, Role::Button, COPY_BTN_CLEAR_PROMPT);
            },
        );

        let preset_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        sec.container(
            copilot_studio_key("daw_copilot_prompt_presets_row"),
            preset_row,
            |row| {
                for preset in PromptPreset::ALL {
                    let label = prompt_preset_label(preset);
                    let btn_key = indexed_copilot_key(KEY_PROMPT_PRESET_BTN_BASE, preset.index());
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(btn_key, btn, CopilotStudioAction::ApplyPromptPreset(preset));
                    row.declare_semantic(btn_key, Role::Button, label);
                }
            },
        );

        if let Some(err_text) = &state.prompt_error {
            sec.text(
                copilot_studio_key("daw_copilot_prompt_err"),
                err_text.clone(),
                TextStyle::sized(11.0),
            );
        }
    });
    view.declare_semantic(box_key, Role::Group, COPY_ACC_PROMPT_BOX);
}

fn build_diff_item_row(
    item: &AffectedChangeItem,
    idx: usize,
    selected: bool,
    auto_linked: bool,
    view: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(if selected {
            Token::ACCENT_SOFT.raw()
        } else {
            Token::SURFACE_SUNKEN.raw()
        })
        .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
        .gap(3.0);
    view.container(
        indexed_copilot_key(copilot_studio_key("daw_copilot_diff_item_card"), idx),
        row_desc,
        |card| {
            let head = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_copilot_key(copilot_studio_key("daw_copilot_diff_item_head"), idx),
                head,
                |row| {
                    let mark = if selected {
                        COPY_CHANGE_SELECTED_MARK
                    } else {
                        COPY_CHANGE_UNSELECTED_MARK
                    };
                    let btn_label = format!("{mark} {} · {}", item.track_name, item.parameter_name);
                    let btn_key = indexed_copilot_key(KEY_DIFF_ITEM_BTN_BASE, idx);
                    let btn = ButtonDesc::new(Rect::ZERO, btn_label.clone())
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(btn_label.clone());
                    row.button_action(
                        btn_key,
                        btn,
                        CopilotStudioAction::ToggleChangeItem(item.item_id.clone()),
                    );
                    row.declare_semantic(btn_key, Role::Button, btn_label);

                    row.badge(
                        indexed_copilot_key(copilot_studio_key("daw_copilot_diff_kind"), idx),
                        BadgeDesc::label(change_target_kind_label(item.target_kind)),
                    );
                    row.badge(
                        indexed_copilot_key(copilot_studio_key("daw_copilot_diff_risk"), idx),
                        BadgeDesc::label(risk_level_label(item.risk_level)),
                    );
                    if auto_linked {
                        row.badge(
                            indexed_copilot_key(copilot_studio_key("daw_copilot_diff_dep"), idx),
                            BadgeDesc::label(COPY_DEPENDENCY_TAG),
                        );
                    }
                },
            );
            card.text(
                indexed_copilot_key(copilot_studio_key("daw_copilot_diff_vals"), idx),
                format!(
                    "{} → {} · {}",
                    item.before_value, item.after_value, item.summary
                ),
                TextStyle::sized(11.0),
            );
        },
    );
}

fn build_dry_run_diff_preview_card(
    state: &CopilotStudioUiState,
    metrics: CopilotStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .flex_grow(1.0)
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_DIFF_PREVIEW_CARD, card_desc, |card| {
        let Some(proposal) = state.active_proposal() else {
            card.text(
                copilot_studio_key("daw_copilot_empty_title"),
                COPY_DIFF_EMPTY_TITLE,
                TextStyle::sized(13.0),
            );
            card.text(
                copilot_studio_key("daw_copilot_empty_hint"),
                COPY_DIFF_EMPTY_HINT,
                TextStyle::sized(11.0),
            );
            return;
        };

        let selected = state.selected_ids_for_proposal(&proposal.proposal_id);
        let eff_risk = proposal.effective_risk_for_selection(&selected);

        let head = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(
            copilot_studio_key("daw_copilot_diff_card_head"),
            head,
            |row| {
                row.text(
                    copilot_studio_key("daw_copilot_diff_title"),
                    format!("{} · {}", COPY_DIFF_SECTION_TITLE, proposal.title),
                    TextStyle::sized(13.0),
                );
                row.badge(
                    copilot_studio_key("daw_copilot_risk_badge"),
                    BadgeDesc::label(risk_level_label(eff_risk)),
                );
                let risk_cmds =
                    build_risk_meter_commands(eff_risk, state.theme, metrics.risk_meter_size);
                row.canvas_draw_list(
                    KEY_RISK_METER_CANVAS,
                    Some(metrics.risk_meter_size),
                    risk_cmds,
                );
                row.declare_semantic(KEY_RISK_METER_CANVAS, Role::Canvas, COPY_ACC_RISK_METER);
            },
        );

        let acoustic_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(
            copilot_studio_key("daw_copilot_acoustic_row"),
            acoustic_row,
            |row| {
                row.text(
                    copilot_studio_key("daw_copilot_acoustic_text"),
                    format_acoustic_summary(
                        proposal.acoustic_delta.integrated_lufs_before,
                        proposal.acoustic_delta.integrated_lufs_after,
                        proposal.acoustic_delta.true_peak_dbtp_after,
                        proposal.acoustic_delta.masking_reduction_pct(),
                    ),
                    TextStyle::sized(11.0),
                );
                let delta_key = copilot_studio_key("daw_copilot_delta_canvas");
                let delta_cmds = build_acoustic_delta_bar_commands(
                    &proposal.acoustic_delta,
                    state.theme,
                    metrics.delta_bar_size,
                );
                row.canvas_draw_list(delta_key, Some(metrics.delta_bar_size), delta_cmds);
                row.declare_semantic(delta_key, Role::Canvas, COPY_ACC_DELTA_BAR);
            },
        );

        build_safety_gate_banner(proposal, card);

        let track_ids: BTreeSet<u32> = proposal.track_ids();
        let track_bar = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(
            copilot_studio_key("daw_copilot_track_toggle_bar"),
            track_bar,
            |row| {
                for (t_idx, tid) in track_ids.iter().enumerate() {
                    let t_name = proposal
                        .changes
                        .iter()
                        .find(|c| c.track_id == *tid)
                        .map(|c| c.track_name.as_str())
                        .unwrap_or("音轨");
                    let label = format!("{COPY_TRACK_TOGGLE_BTN}：{t_name}");
                    let btn_key = indexed_copilot_key(KEY_TRACK_TOGGLE_BTN_BASE, t_idx);
                    let btn = ButtonDesc::new(Rect::ZERO, label.clone())
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(label.clone());
                    row.button_action(btn_key, btn, CopilotStudioAction::ToggleTrackChanges(*tid));
                    row.declare_semantic(btn_key, Role::Button, label);
                }
            },
        );

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(5.0),
            ),
            ..ScrollViewConfig::vertical()
        };
        card.scroll_view(KEY_DIFF_SCROLL, scroll_cfg, |sv| {
            for (idx, item) in proposal.changes.iter().enumerate() {
                let is_sel = selected.contains(&item.item_id);
                let auto_linked = state.last_auto_linked_items.contains(&item.item_id);
                build_diff_item_row(item, idx, is_sel, auto_linked, sv);
            }
        });
    });
    view.declare_semantic(KEY_DIFF_PREVIEW_CARD, Role::Group, COPY_ACC_DIFF_CARD);
}

fn build_safety_gate_banner(proposal: &DryRunProposal, view: &mut ViewBuilder<'_>) {
    match &proposal.safety_gate {
        SafetyGateStatus::Clear => {
            view.badge(
                copilot_studio_key("daw_copilot_gate_clear"),
                BadgeDesc::label(COPY_GATE_CLEAR),
            );
        }
        SafetyGateStatus::SoftWarning {
            reason,
            acknowledged,
        } => {
            let banner = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_SUNKEN.raw())
                .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
                .gap(8.0);
            view.container(
                copilot_studio_key("daw_copilot_gate_soft_banner"),
                banner,
                |row| {
                    row.text(
                        copilot_studio_key("daw_copilot_gate_soft_text"),
                        format!("{COPY_GATE_SOFT_PREFIX}{reason}"),
                        TextStyle::sized(11.0),
                    );
                    let ack_label = if *acknowledged {
                        COPY_BTN_ACK_WARNING_ON
                    } else {
                        COPY_BTN_ACK_WARNING_OFF
                    };
                    let btn = ButtonDesc::new(Rect::ZERO, ack_label)
                        .with_variant(if *acknowledged {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(ack_label);
                    row.button_action(
                        KEY_SOFT_WARNING_ACK_BTN,
                        btn,
                        CopilotStudioAction::AcknowledgeSoftWarning(!*acknowledged),
                    );
                    row.declare_semantic(KEY_SOFT_WARNING_ACK_BTN, Role::Button, ack_label);
                },
            );
        }
        SafetyGateStatus::HardBlocked { reason } => {
            view.badge(
                copilot_studio_key("daw_copilot_gate_hard_badge"),
                BadgeDesc::label(format!("{COPY_GATE_HARD_PREFIX}{reason}")),
            );
        }
    }
}

fn build_mix_doctor_panel(state: &CopilotStudioUiState, view: &mut ViewBuilder<'_>) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_MIX_DOCTOR_PANEL, panel_desc, |panel| {
        panel.text(
            copilot_studio_key("daw_copilot_doctor_title"),
            COPY_MIX_DOCTOR_TITLE,
            TextStyle::sized(13.0),
        );
        panel.text(
            copilot_studio_key("daw_copilot_doctor_subtitle"),
            COPY_MIX_DOCTOR_SUBTITLE,
            TextStyle::sized(11.0),
        );

        let cat_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(5.0);
        panel.container(
            copilot_studio_key("daw_copilot_doctor_cats"),
            cat_row,
            |row| {
                for cat in MixDoctorCategory::ALL {
                    let active = state.mix_doctor_filter == cat;
                    let label = mix_doctor_category_label(cat);
                    let btn_key =
                        indexed_copilot_key(KEY_MIX_DOCTOR_CATEGORY_BTN_BASE, cat.index());
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(
                        btn_key,
                        btn,
                        CopilotStudioAction::FilterMixDoctorCategory(cat),
                    );
                    row.declare_semantic(btn_key, Role::Button, label);
                }
            },
        );

        let filtered = state.filtered_mix_doctor_suggestions();
        if filtered.is_empty() {
            panel.text(
                copilot_studio_key("daw_copilot_doctor_empty"),
                COPY_MIX_DOCTOR_EMPTY,
                TextStyle::sized(11.0),
            );
        } else {
            for (idx, item) in filtered.iter().enumerate() {
                let mark = if item.selected {
                    COPY_CHANGE_SELECTED_MARK
                } else {
                    COPY_CHANGE_UNSELECTED_MARK
                };
                let label = format!("{mark} {} · {}", item.title, item.expected_improvement);
                let btn_key = indexed_copilot_key(KEY_MIX_DOCTOR_ITEM_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label.clone())
                    .with_variant(if item.selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label.clone());
                panel.button_action(
                    btn_key,
                    btn,
                    CopilotStudioAction::ToggleMixDoctorSuggestion(item.prescription_id.clone()),
                );
                panel.declare_semantic(btn_key, Role::Button, label);
                panel.text(
                    indexed_copilot_key(copilot_studio_key("daw_copilot_doctor_desc"), idx),
                    format!(
                        "{} · 建议参数：{}",
                        item.explanation, item.parameter_preview
                    ),
                    TextStyle::sized(10.0),
                );
            }
        }

        let stage_btn = ButtonDesc::new(
            Rect::ZERO,
            format!(
                "{COPY_BTN_STAGE_MIX_DOCTOR}（已选 {} 条）",
                state.selected_mix_doctor_count()
            ),
        )
        .with_variant(ButtonVariant::Primary)
        .compact()
        .with_accessible_name(COPY_BTN_STAGE_MIX_DOCTOR);
        panel.button_action(
            KEY_MIX_DOCTOR_STAGE_BTN,
            stage_btn,
            CopilotStudioAction::StageSelectedMixDoctorPrescriptions,
        );
        panel.declare_semantic(
            KEY_MIX_DOCTOR_STAGE_BTN,
            Role::Button,
            COPY_BTN_STAGE_MIX_DOCTOR,
        );
    });
    view.declare_semantic(KEY_MIX_DOCTOR_PANEL, Role::Group, COPY_ACC_MIX_DOCTOR);
}

fn build_symbolic_accomp_panel(
    state: &CopilotStudioUiState,
    metrics: CopilotStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_ACCOMP_PANEL, panel_desc, |panel| {
        panel.text(
            copilot_studio_key("daw_copilot_accomp_title"),
            COPY_ACCOMP_TITLE,
            TextStyle::sized(13.0),
        );
        panel.text(
            copilot_studio_key("daw_copilot_accomp_subtitle"),
            COPY_ACCOMP_SUBTITLE,
            TextStyle::sized(11.0),
        );

        panel.text(
            copilot_studio_key("daw_copilot_accomp_style_lbl"),
            COPY_ACCOMP_STYLE_LABEL,
            TextStyle::sized(11.0),
        );
        let style_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            copilot_studio_key("daw_copilot_accomp_styles"),
            style_row,
            |row| {
                for style in AccompStyle::ALL {
                    let active = state.accomp_config.style == style;
                    let label = accomp_style_label(style);
                    let key = indexed_copilot_key(
                        copilot_studio_key("daw_copilot_style_btn"),
                        style.index(),
                    );
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(key, btn, CopilotStudioAction::SetAccompStyle(style));
                    row.declare_semantic(key, Role::Button, label);
                }
            },
        );

        panel.text(
            copilot_studio_key("daw_copilot_accomp_texture_lbl"),
            COPY_ACCOMP_TEXTURE_LABEL,
            TextStyle::sized(11.0),
        );
        let tex_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            copilot_studio_key("daw_copilot_accomp_textures"),
            tex_row,
            |row| {
                for tex in HarmonyTexture::ALL {
                    let active = state.accomp_config.texture == tex;
                    let label = harmony_texture_label(tex);
                    let key =
                        indexed_copilot_key(copilot_studio_key("daw_copilot_tex_btn"), tex.index());
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(key, btn, CopilotStudioAction::SetHarmonyTexture(tex));
                    row.declare_semantic(key, Role::Button, label);
                }
            },
        );

        panel.text(
            copilot_studio_key("daw_copilot_accomp_bass_lbl"),
            COPY_ACCOMP_BASS_LABEL,
            TextStyle::sized(11.0),
        );
        let bass_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            copilot_studio_key("daw_copilot_accomp_bass_modes"),
            bass_row,
            |row| {
                for mode in BassPocketMode::ALL {
                    let active = state.accomp_config.bass_mode == mode;
                    let label = bass_pocket_label(mode);
                    let key = indexed_copilot_key(
                        copilot_studio_key("daw_copilot_bass_btn"),
                        mode.index(),
                    );
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(key, btn, CopilotStudioAction::SetBassPocketMode(mode));
                    row.declare_semantic(key, Role::Button, label);
                }
            },
        );

        let key_meter_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            copilot_studio_key("daw_copilot_key_meter_row"),
            key_meter_row,
            |row| {
                row.text(
                    copilot_studio_key("daw_copilot_key_lbl"),
                    COPY_ACCOMP_KEY_LABEL,
                    TextStyle::sized(11.0),
                );
                for root in MusicalKeyRoot::ALL {
                    let active = state.accomp_config.key_root == root;
                    let label = key_root_label(root);
                    let key = indexed_copilot_key(
                        copilot_studio_key("daw_copilot_key_btn"),
                        root.index(),
                    );
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(key, btn, CopilotStudioAction::SetMusicalKeyRoot(root));
                    row.declare_semantic(key, Role::Button, label);
                }
                for mode in MusicalScaleMode::ALL {
                    let active = state.accomp_config.scale_mode == mode;
                    let label = scale_mode_label(mode);
                    let key = indexed_copilot_key(
                        copilot_studio_key("daw_copilot_scale_btn"),
                        mode.index(),
                    );
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(key, btn, CopilotStudioAction::SetMusicalScaleMode(mode));
                    row.declare_semantic(key, Role::Button, label);
                }
            },
        );

        let meter_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            copilot_studio_key("daw_copilot_meter_row"),
            meter_row,
            |row| {
                row.text(
                    copilot_studio_key("daw_copilot_meter_lbl"),
                    COPY_ACCOMP_METER_LABEL,
                    TextStyle::sized(11.0),
                );
                for meter in TimeSignaturePreset::ALL {
                    let active = state.accomp_config.time_signature == meter;
                    let label = time_signature_label(meter);
                    let key = indexed_copilot_key(
                        copilot_studio_key("daw_copilot_meter_btn"),
                        meter.index(),
                    );
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(key, btn, CopilotStudioAction::SetTimeSignature(meter));
                    row.declare_semantic(key, Role::Button, label);
                }
            },
        );

        panel.text(
            copilot_studio_key("daw_copilot_chord_lbl"),
            COPY_ACCOMP_CHORD_LABEL,
            TextStyle::sized(11.0),
        );
        let chord_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            copilot_studio_key("daw_copilot_chord_presets"),
            chord_row,
            |row| {
                for preset in ChordProgressionPreset::ALL {
                    let active = state.accomp_config.chord_preset == preset;
                    let label = chord_preset_label(preset);
                    let key = indexed_copilot_key(
                        copilot_studio_key("daw_copilot_chord_btn"),
                        preset.index(),
                    );
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label);
                    row.button_action(key, btn, CopilotStudioAction::SetChordPreset(preset));
                    row.declare_semantic(key, Role::Button, label);
                }
            },
        );

        let chord_input_key = copilot_studio_key("daw_copilot_chord_input");
        let chord_input = TextInputDesc::new(Rect::ZERO)
            .with_value(state.accomp_config.custom_progression.clone())
            .with_placeholder(COPY_ACCOMP_CHORD_PLACEHOLDER)
            .with_accessible_name(COPY_ACCOMP_CHORD_LABEL);
        panel.text_input_sized(
            chord_input_key,
            chord_input,
            if metrics.narrow { 220.0 } else { 320.0 },
        );
        panel.declare_semantic(chord_input_key, Role::TextInput, COPY_ACCOMP_CHORD_LABEL);

        let action_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(
            copilot_studio_key("daw_copilot_accomp_actions"),
            action_row,
            |row| {
                row.badge(
                    copilot_studio_key("daw_copilot_accomp_bars_badge"),
                    BadgeDesc::label(format_bars_and_seed(
                        state.accomp_config.bar_count,
                        state.accomp_config.seed,
                    )),
                );
                let seed_key = copilot_studio_key("daw_copilot_accomp_seed_btn");
                let seed_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_STEP_SEED)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_STEP_SEED);
                row.button_action(seed_key, seed_btn, CopilotStudioAction::StepAccompSeed);
                row.declare_semantic(seed_key, Role::Button, COPY_BTN_STEP_SEED);

                let gen_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_GENERATE_ACCOMP)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_BTN_GENERATE_ACCOMP);
                row.button_action(
                    KEY_ACCOMP_GENERATE_BTN,
                    gen_btn,
                    CopilotStudioAction::GenerateAccompProposals,
                );
                row.declare_semantic(
                    KEY_ACCOMP_GENERATE_BTN,
                    Role::Button,
                    COPY_BTN_GENERATE_ACCOMP,
                );
            },
        );
    });
    view.declare_semantic(KEY_ACCOMP_PANEL, Role::Group, COPY_ACC_ACCOMP_SELECTOR);
}

fn build_footer_action_bar(state: &CopilotStudioUiState, view: &mut ViewBuilder<'_>) {
    let footer_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(4.0);

    view.container(KEY_FOOTER_BAR, footer_desc, |footer| {
        let (sel_count, total_count, track_count) = state.active_selection_summary();
        let row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        footer.container(
            copilot_studio_key("daw_copilot_footer_btns"),
            row_desc,
            |row| {
                row.badge(
                    copilot_studio_key("daw_copilot_selection_badge"),
                    BadgeDesc::label(format_selected_summary(sel_count, total_count, track_count)),
                );

                let all_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_SELECT_ALL)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_SELECT_ALL);
                row.button_action(
                    KEY_SELECT_ALL_BTN,
                    all_btn,
                    CopilotStudioAction::SelectAllChanges,
                );
                row.declare_semantic(KEY_SELECT_ALL_BTN, Role::Button, COPY_BTN_SELECT_ALL);

                let none_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_SELECT_NONE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_SELECT_NONE);
                row.button_action(
                    KEY_SELECT_NONE_BTN,
                    none_btn,
                    CopilotStudioAction::ClearAllChanges,
                );
                row.declare_semantic(KEY_SELECT_NONE_BTN, Role::Button, COPY_BTN_SELECT_NONE);

                if state.confirmation_stage == ConfirmationStage::StepConfirmArmed {
                    let commit_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_COMMIT_NOW)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(COPY_BTN_COMMIT_NOW);
                    row.button_action(
                        KEY_CONFIRM_COMMIT_BTN,
                        commit_btn,
                        CopilotStudioAction::ConfirmCommitSelected,
                    );
                    row.declare_semantic(KEY_CONFIRM_COMMIT_BTN, Role::Button, COPY_BTN_COMMIT_NOW);

                    let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CANCEL_CONFIRM)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_CANCEL_CONFIRM);
                    row.button_action(
                        KEY_CONFIRM_CANCEL_BTN,
                        cancel_btn,
                        CopilotStudioAction::CancelStepConfirmation,
                    );
                    row.declare_semantic(
                        KEY_CONFIRM_CANCEL_BTN,
                        Role::Button,
                        COPY_BTN_CANCEL_CONFIRM,
                    );
                } else {
                    let arm_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ARM_CONFIRM)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(COPY_BTN_ARM_CONFIRM);
                    row.button_action(
                        KEY_CONFIRM_ARM_BTN,
                        arm_btn,
                        CopilotStudioAction::ArmStepConfirmation,
                    );
                    row.declare_semantic(KEY_CONFIRM_ARM_BTN, Role::Button, COPY_BTN_ARM_CONFIRM);
                }

                let rollback_label = if state.confirmation_stage == ConfirmationStage::Committed {
                    COPY_BTN_ROLLBACK_REVERT
                } else {
                    COPY_BTN_ROLLBACK_DISCARD
                };
                let rollback_btn = ButtonDesc::new(Rect::ZERO, rollback_label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(rollback_label);
                row.button_action(
                    KEY_ROLLBACK_BTN,
                    rollback_btn,
                    CopilotStudioAction::TriggerOneClickRollback,
                );
                row.declare_semantic(KEY_ROLLBACK_BTN, Role::Button, rollback_label);
            },
        );

        footer.text(
            KEY_STATUS_LINE,
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });
    view.declare_semantic(KEY_FOOTER_BAR, Role::Group, COPY_ACC_FOOTER);
}

pub fn build_copilot_studio_panel(
    state: &CopilotStudioUiState,
    metrics: CopilotStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 8.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 8.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_COPILOT_ROOT, root_desc, |root| {
        build_header_and_audition_bar(state, metrics, root);
        build_prompt_input_section(state, metrics, root);
        root.divider(
            copilot_studio_key("daw_copilot_top_divider"),
            DividerDesc::rule(),
        );

        match state.active_tab {
            CopilotStudioTab::Workspace => {
                let body_desc = if metrics.two_column_body {
                    RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .flex_grow(1.0)
                        .gap(8.0)
                } else {
                    RawNodeDesc::container()
                        .column()
                        .width(Dim::percent(100.0))
                        .flex_grow(1.0)
                        .gap(8.0)
                };
                root.container(
                    copilot_studio_key("daw_copilot_workspace_body"),
                    body_desc,
                    |body| {
                        build_dry_run_diff_preview_card(state, metrics, body);
                        let side_desc = RawNodeDesc::container()
                            .column()
                            .width(Dim::percent(if metrics.two_column_body {
                                42.0
                            } else {
                                100.0
                            }))
                            .gap(8.0);
                        body.container(
                            copilot_studio_key("daw_copilot_side_stack"),
                            side_desc,
                            |side| {
                                build_mix_doctor_panel(state, side);
                                build_symbolic_accomp_panel(state, metrics, side);
                            },
                        );
                    },
                );
            }
            CopilotStudioTab::MixDoctor => {
                build_mix_doctor_panel(state, root);
            }
            CopilotStudioTab::SymbolicAccomp => {
                build_symbolic_accomp_panel(state, metrics, root);
            }
        }

        build_footer_action_bar(state, root);
    });
    view.declare_semantic(KEY_COPILOT_ROOT, Role::Group, COPY_ACC_ROOT);
}
