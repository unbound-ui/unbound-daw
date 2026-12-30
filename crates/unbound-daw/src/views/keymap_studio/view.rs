use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
};
use unbound_daw_core::keymap::{
    BindingTarget, ConflictResolution, EntityKind, KeyScope, KeymapPresetId,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::button::ButtonTokens;

use crate::views::design_system::{
    CanvasSemanticPalette, ElevationCard, RadiusScale, SpacingScale, TypographyRole,
    build_tooltip_overlay, text_style, truncate_with_ellipsis,
};
use crate::views::keymap_studio::copy::{
    COPY_ACC_CAPTURE_BANNER, COPY_ACC_PRESET_BAR, COPY_ACC_STUDIO_ROOT, COPY_BTN_BIND_MACRO,
    COPY_BTN_CANCEL_CAPTURE, COPY_BTN_CONFLICT_COEXIST, COPY_BTN_CONFLICT_REPLACE,
    COPY_BTN_CONFLICT_SWAP, COPY_BTN_LOCATE_ENTITY, COPY_BTN_RECORD_KEY, COPY_BTN_RESET_DEFAULT,
    COPY_BTN_RUN_MACRO, COPY_CAPTURE_HINT, COPY_EMPTY_ENTITIES, COPY_ENTITY_ALL, COPY_SCOPE_ALL,
    COPY_SECTION_BINDINGS, COPY_SECTION_ENTITY_INDEX, COPY_SECTION_MACROS, COPY_SECTION_PRESETS,
    COPY_SECTION_SCOPES, COPY_STUDIO_SUBTITLE, COPY_STUDIO_TITLE, COPY_TAB_BINDINGS,
    COPY_TAB_ENTITY_SEARCH, COPY_TAB_MACROS, COPY_UNBOUND_LABEL, format_conflict_summary,
    format_entity_count_badge,
};
use crate::views::keymap_studio::state::KeymapStudioState;
use crate::views::keymap_studio::types::{
    KEY_KEYMAP_BINDING_LIST, KEY_KEYMAP_CAPTURE_BANNER, KEY_KEYMAP_CAPTURE_CANCEL_BTN,
    KEY_KEYMAP_CONFLICT_COEXIST_BTN, KEY_KEYMAP_CONFLICT_REPLACE_BTN, KEY_KEYMAP_CONFLICT_SWAP_BTN,
    KEY_KEYMAP_ENTITY_FILTER_BTN_BASE, KEY_KEYMAP_ENTITY_LIST, KEY_KEYMAP_ENTITY_LOCATE_BTN_BASE,
    KEY_KEYMAP_HEADER, KEY_KEYMAP_MACRO_BIND_BTN_BASE, KEY_KEYMAP_MACRO_LIST,
    KEY_KEYMAP_MACRO_RUN_BTN_BASE, KEY_KEYMAP_PRESET_BTN_BASE, KEY_KEYMAP_PRESET_ROW,
    KEY_KEYMAP_RECORD_BTN_BASE, KEY_KEYMAP_RESET_BTN_BASE, KEY_KEYMAP_SCOPE_BTN_BASE,
    KEY_KEYMAP_SCOPE_ROW, KEY_KEYMAP_STUDIO_ROOT, KEY_KEYMAP_TAB_BTN_BASE, KEY_KEYMAP_TABS_ROW,
    KEY_KEYMAP_TOOLTIP_OVERLAY, KeyCaptureState, KeymapStudioAction, KeymapStudioTab,
    KeymapStudioViewportMetrics, indexed_keymap_key, keymap_studio_key,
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

fn tab_label(tab: KeymapStudioTab) -> &'static str {
    match tab {
        KeymapStudioTab::Bindings => COPY_TAB_BINDINGS,
        KeymapStudioTab::Macros => COPY_TAB_MACROS,
        KeymapStudioTab::EntitySearch => COPY_TAB_ENTITY_SEARCH,
    }
}

pub fn build_keymap_studio_view(
    state: &KeymapStudioState,
    metrics: KeymapStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let narrow = metrics.is_narrow();
    let stacked = metrics.is_stacked();
    let root_spacing = if stacked {
        SpacingScale::Standard
    } else if narrow {
        SpacingScale::Card
    } else {
        SpacingScale::Modal
    };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_px.max(320.0)))
        .height(Dim::px(metrics.height_px.max(240.0)))
        .fill(Token::SURFACE.raw())
        .padding(root_spacing.edges())
        .gap(root_spacing.gap_px());

    view.container(KEY_KEYMAP_STUDIO_ROOT, root_desc, |root| {
        build_header(state, narrow, stacked, root);
        root.divider(keymap_studio_key("daw_keymap_div_1"), DividerDesc::rule());
        build_preset_bar(state, narrow, stacked, root);
        build_capture_banner(state, stacked, root);

        match state.active_tab {
            KeymapStudioTab::Bindings => build_bindings_section(state, narrow, stacked, root),
            KeymapStudioTab::Macros => build_macros_section(state, stacked, root),
            KeymapStudioTab::EntitySearch => build_entity_search_section(state, stacked, root),
        }

        if let Some(desc) = state.tooltip.active_desc() {
            let theme_id = CanvasSemanticPalette::from_theme_kind(state.theme).theme_id;
            build_tooltip_overlay(KEY_KEYMAP_TOOLTIP_OVERLAY, desc, theme_id, root);
        }

        root.declare_semantic(KEY_KEYMAP_STUDIO_ROOT, Role::Group, COPY_ACC_STUDIO_ROOT);
    });
}

fn build_header(
    state: &KeymapStudioState,
    narrow: bool,
    stacked: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(SpacingScale::Standard.gap_px());
    parent.container(KEY_KEYMAP_HEADER, header_desc, |header| {
        let title_row = if stacked {
            RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .gap(SpacingScale::Compact.gap_px())
        } else {
            RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(SpacingScale::Card.gap_px())
        };
        header.container(
            keymap_studio_key("daw_keymap_title_row"),
            title_row,
            |row| {
                row.text(
                    keymap_studio_key("daw_keymap_title"),
                    COPY_STUDIO_TITLE,
                    text_style(if narrow {
                        TypographyRole::PanelTitle
                    } else {
                        TypographyRole::DisplayStage
                    }),
                );
                let badge_row = RawNodeDesc::container()
                    .row()
                    .gap(SpacingScale::Standard.gap_px());
                row.container(
                    keymap_studio_key("daw_keymap_header_badges"),
                    badge_row,
                    |badges| {
                        badges.badge(
                            keymap_studio_key("daw_keymap_active_preset_badge"),
                            BadgeDesc::label(state.profile.active_preset.label_zh()),
                        );
                        let notice = if stacked {
                            truncate_with_ellipsis(&state.status_notice, 18)
                        } else {
                            state.status_notice.clone()
                        };
                        badges.badge(
                            keymap_studio_key("daw_keymap_status_badge"),
                            BadgeDesc::label(notice),
                        );
                    },
                );
            },
        );

        if !narrow {
            header.text(
                keymap_studio_key("daw_keymap_subtitle"),
                COPY_STUDIO_SUBTITLE,
                text_style(TypographyRole::CaptionLabel),
            );
        }

        let tabs_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Standard.gap_px());
        header.container(KEY_KEYMAP_TABS_ROW, tabs_desc, |tabs| {
            for (idx, tab) in KeymapStudioTab::ALL.iter().copied().enumerate() {
                let active = state.active_tab == tab;
                let btn = ButtonDesc::new(Rect::ZERO, tab_label(tab))
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(tab_label(tab));
                tabs.button_action(
                    indexed_keymap_key(KEY_KEYMAP_TAB_BTN_BASE, idx),
                    btn,
                    KeymapStudioAction::SwitchTab(tab),
                );
            }
        });
    });
}

fn build_preset_bar(
    state: &KeymapStudioState,
    narrow: bool,
    stacked: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let preset_card = ElevationCard::raised()
        .with_width(Dim::percent(100.0))
        .with_spacing(if stacked {
            SpacingScale::Standard
        } else {
            SpacingScale::Card
        })
        .with_radius(RadiusScale::Card);
    preset_card.build(KEY_KEYMAP_PRESET_ROW, parent, |card| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        card.container(
            keymap_studio_key("daw_keymap_preset_head"),
            top_row,
            |row| {
                row.text(
                    keymap_studio_key("daw_keymap_preset_title"),
                    COPY_SECTION_PRESETS,
                    text_style(TypographyRole::SectionTitle),
                );
                if !narrow {
                    row.text(
                        keymap_studio_key("daw_keymap_preset_desc"),
                        state.profile.active_preset.description_zh(),
                        text_style(TypographyRole::Body),
                    );
                }
            },
        );
        let presets = KeymapPresetId::ALL;
        let chunk_size = if stacked { 3 } else { presets.len() };
        for (chunk_idx, chunk) in presets.chunks(chunk_size).enumerate() {
            let btn_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(SpacingScale::Standard.gap_px());
            card.container(
                indexed_keymap_key(keymap_studio_key("daw_keymap_preset_btns"), chunk_idx),
                btn_row,
                |row| {
                    for (local_idx, preset) in chunk.iter().copied().enumerate() {
                        let idx = chunk_idx * chunk_size + local_idx;
                        let active = state.profile.active_preset == preset;
                        let label = if stacked {
                            truncate_with_ellipsis(preset.label_zh(), 8)
                        } else {
                            preset.label_zh().to_string()
                        };
                        let btn = ButtonDesc::new(Rect::ZERO, label)
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(format!("切换键位预设 {}", preset.label_zh()));
                        row.button_action(
                            indexed_keymap_key(KEY_KEYMAP_PRESET_BTN_BASE, idx),
                            btn,
                            KeymapStudioAction::SwitchPreset(preset),
                        );
                    }
                },
            );
        }
        card.declare_semantic(KEY_KEYMAP_PRESET_ROW, Role::Group, COPY_ACC_PRESET_BAR);
    });
}

fn build_capture_banner(state: &KeymapStudioState, stacked: bool, parent: &mut ViewBuilder<'_>) {
    match &state.capture {
        KeyCaptureState::Idle => {}
        KeyCaptureState::Listening { target, scope } => {
            let banner_desc = if stacked {
                ElevationCard::overlay()
                    .with_width(Dim::percent(100.0))
                    .with_spacing(SpacingScale::Standard)
                    .with_radius(RadiusScale::Control)
                    .to_raw_node_desc()
                    .fill(Token::ACCENT_SOFT.raw())
            } else {
                ElevationCard::overlay()
                    .row()
                    .with_width(Dim::percent(100.0))
                    .with_spacing(SpacingScale::Card)
                    .with_radius(RadiusScale::Control)
                    .to_raw_node_desc()
                    .fill(Token::ACCENT_SOFT.raw())
            };
            parent.container(KEY_KEYMAP_CAPTURE_BANNER, banner_desc, |row| {
                let target_title = target.display_title(&state.profile.macros);
                row.badge(
                    keymap_studio_key("daw_keymap_capture_target"),
                    BadgeDesc::label(format!("正在录键：{target_title}（{}）", scope.label_zh())),
                );
                row.text(
                    keymap_studio_key("daw_keymap_capture_hint"),
                    COPY_CAPTURE_HINT,
                    text_style(TypographyRole::Body),
                );
                let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CANCEL_CAPTURE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_CANCEL_CAPTURE);
                row.button_action(
                    KEY_KEYMAP_CAPTURE_CANCEL_BTN,
                    cancel_btn,
                    KeymapStudioAction::CancelKeyCapture,
                );
                row.declare_semantic(
                    KEY_KEYMAP_CAPTURE_BANNER,
                    Role::Group,
                    COPY_ACC_CAPTURE_BANNER,
                );
            });
        }
        KeyCaptureState::ConflictPrompt {
            chord, conflicts, ..
        } => {
            let banner_desc = ElevationCard::overlay()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Card)
                .with_radius(RadiusScale::Control)
                .to_raw_node_desc()
                .fill(Token::ACCENT_SOFT.raw());
            parent.container(KEY_KEYMAP_CAPTURE_BANNER, banner_desc, |box_col| {
                let summary = if let Some(first) = conflicts.first() {
                    format_conflict_summary(
                        &chord.display_text(),
                        &first.existing_target.display_title(&state.profile.macros),
                        first.existing_scope.label_zh(),
                    )
                } else {
                    format!("快捷键 {} 存在冲突，请选择处理方式", chord.display_text())
                };
                box_col.text(
                    keymap_studio_key("daw_keymap_conflict_summary"),
                    if stacked {
                        truncate_with_ellipsis(&summary, 36)
                    } else {
                        summary
                    },
                    text_style(TypographyRole::Body),
                );
                let actions_row = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(SpacingScale::Standard.gap_px());
                box_col.container(
                    keymap_studio_key("daw_keymap_conflict_actions"),
                    actions_row,
                    |row| {
                        let swap_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CONFLICT_SWAP)
                            .with_variant(ButtonVariant::Primary)
                            .compact()
                            .with_accessible_name(COPY_BTN_CONFLICT_SWAP);
                        row.button_action(
                            KEY_KEYMAP_CONFLICT_SWAP_BTN,
                            swap_btn,
                            KeymapStudioAction::ResolveConflict(ConflictResolution::SwapBindings),
                        );

                        let replace_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CONFLICT_REPLACE)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(COPY_BTN_CONFLICT_REPLACE);
                        row.button_action(
                            KEY_KEYMAP_CONFLICT_REPLACE_BTN,
                            replace_btn,
                            KeymapStudioAction::ResolveConflict(
                                ConflictResolution::ReplaceExisting,
                            ),
                        );

                        let allow_coexist = conflicts.iter().all(|c| !c.same_scope);
                        if allow_coexist {
                            let coexist_btn =
                                ButtonDesc::new(Rect::ZERO, COPY_BTN_CONFLICT_COEXIST)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(COPY_BTN_CONFLICT_COEXIST);
                            row.button_action(
                                KEY_KEYMAP_CONFLICT_COEXIST_BTN,
                                coexist_btn,
                                KeymapStudioAction::ResolveConflict(
                                    ConflictResolution::CoexistDifferentScope,
                                ),
                            );
                        } else {
                            let coexist_btn =
                                ButtonDesc::new(Rect::ZERO, COPY_BTN_CONFLICT_COEXIST)
                                    .with_tokens(disabled_button_tokens())
                                    .compact()
                                    .with_accessible_name(COPY_BTN_CONFLICT_COEXIST);
                            row.button(KEY_KEYMAP_CONFLICT_COEXIST_BTN, coexist_btn);
                        }

                        let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CANCEL_CAPTURE)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(COPY_BTN_CANCEL_CAPTURE);
                        row.button_action(
                            KEY_KEYMAP_CAPTURE_CANCEL_BTN,
                            cancel_btn,
                            KeymapStudioAction::CancelKeyCapture,
                        );
                    },
                );
                box_col.declare_semantic(
                    KEY_KEYMAP_CAPTURE_BANNER,
                    Role::Group,
                    COPY_ACC_CAPTURE_BANNER,
                );
            });
        }
    }
}

fn build_bindings_section(
    state: &KeymapStudioState,
    narrow: bool,
    stacked: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let scope_row_desc = if stacked {
        RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Compact.gap_px())
    } else {
        RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Standard.gap_px())
    };
    parent.container(KEY_KEYMAP_SCOPE_ROW, scope_row_desc, |scope_box| {
        scope_box.text(
            keymap_studio_key("daw_keymap_scope_label"),
            COPY_SECTION_SCOPES,
            text_style(TypographyRole::Body),
        );
        let scope_btns_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Compact.gap_px());
        scope_box.container(
            keymap_studio_key("daw_keymap_scope_btns"),
            scope_btns_row,
            |row| {
                let all_btn = ButtonDesc::new(Rect::ZERO, COPY_SCOPE_ALL)
                    .with_variant(if state.scope_filter.is_none() {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(COPY_SCOPE_ALL);
                row.button_action(
                    indexed_keymap_key(KEY_KEYMAP_SCOPE_BTN_BASE, 0),
                    all_btn,
                    KeymapStudioAction::SetScopeFilter(None),
                );
                for (idx, scope) in KeyScope::ALL.iter().copied().enumerate() {
                    let active = state.scope_filter == Some(scope);
                    let btn_text = if stacked {
                        truncate_with_ellipsis(scope.label_zh(), 4)
                    } else {
                        scope.label_zh().to_string()
                    };
                    let btn = ButtonDesc::new(Rect::ZERO, btn_text)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("筛选作用域 {}", scope.label_zh()));
                    row.button_action(
                        indexed_keymap_key(KEY_KEYMAP_SCOPE_BTN_BASE, idx + 1),
                        btn,
                        KeymapStudioAction::SetScopeFilter(Some(scope)),
                    );
                }
            },
        );
    });

    let bindings = state.visible_bindings();
    let list_card = ElevationCard::sunken()
        .with_width(Dim::percent(100.0))
        .with_flex_grow(1.0)
        .with_spacing(if stacked {
            SpacingScale::Standard
        } else {
            SpacingScale::Card
        })
        .with_radius(RadiusScale::Card);
    list_card.build(KEY_KEYMAP_BINDING_LIST, parent, |panel| {
        let head = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        panel.container(keymap_studio_key("daw_keymap_list_head"), head, |row| {
            row.text(
                keymap_studio_key("daw_keymap_list_title"),
                COPY_SECTION_BINDINGS,
                text_style(TypographyRole::SectionTitle),
            );
            row.badge(
                keymap_studio_key("daw_keymap_list_count"),
                BadgeDesc::label(format!("共 {} 条命令", bindings.len())),
            );
        });

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(SpacingScale::Compact.gap_px()),
            ),
            ..ScrollViewConfig::vertical()
        };
        let max_rows = if narrow { 12 } else { 18 };
        panel.scroll_view(
            keymap_studio_key("daw_keymap_bindings_scroll"),
            scroll_cfg,
            |sv| {
                for (idx, entry) in bindings.iter().take(max_rows).enumerate() {
                    let row_card = ElevationCard::raised()
                        .row()
                        .with_width(Dim::percent(100.0))
                        .with_spacing(SpacingScale::Compact)
                        .with_radius(RadiusScale::Control);
                    row_card.build(
                        indexed_keymap_key(keymap_studio_key("daw_keymap_row"), idx),
                        sv,
                        |row| {
                            row.badge(
                                indexed_keymap_key(keymap_studio_key("daw_keymap_row_scope"), idx),
                                BadgeDesc::label(entry.scope.label_zh()),
                            );
                            let raw_title = entry.target.display_title(&state.profile.macros);
                            let title = if stacked {
                                truncate_with_ellipsis(&raw_title, 10)
                            } else if narrow {
                                truncate_with_ellipsis(&raw_title, 16)
                            } else {
                                raw_title.clone()
                            };
                            row.text(
                                indexed_keymap_key(keymap_studio_key("daw_keymap_row_title"), idx),
                                title,
                                text_style(TypographyRole::Body),
                            );
                            let chord_text = entry
                                .chord
                                .map(|c| c.display_text())
                                .unwrap_or_else(|| COPY_UNBOUND_LABEL.to_string());
                            row.badge(
                                indexed_keymap_key(keymap_studio_key("daw_keymap_row_chord"), idx),
                                BadgeDesc::label(chord_text),
                            );
                            let rec_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RECORD_KEY)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format!("录制 {raw_title} 快捷键"));
                            row.button_action(
                                indexed_keymap_key(KEY_KEYMAP_RECORD_BTN_BASE, idx),
                                rec_btn,
                                KeymapStudioAction::BeginKeyCapture {
                                    target: entry.target.clone(),
                                    scope: entry.scope,
                                },
                            );
                            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_DEFAULT)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format!("恢复 {raw_title} 默认快捷键"));
                            row.button_action(
                                indexed_keymap_key(KEY_KEYMAP_RESET_BTN_BASE, idx),
                                reset_btn,
                                KeymapStudioAction::ResetSingleBinding(entry.target.clone()),
                            );
                        },
                    );
                }
            },
        );
    });
}

fn build_macros_section(state: &KeymapStudioState, stacked: bool, parent: &mut ViewBuilder<'_>) {
    let card = ElevationCard::sunken()
        .with_width(Dim::percent(100.0))
        .with_flex_grow(1.0)
        .with_spacing(SpacingScale::Card)
        .with_radius(RadiusScale::Card);
    card.build(KEY_KEYMAP_MACRO_LIST, parent, |panel| {
        panel.text(
            keymap_studio_key("daw_keymap_macros_title"),
            COPY_SECTION_MACROS,
            text_style(TypographyRole::SectionTitle),
        );
        for (idx, macro_def) in state.profile.macros.iter().enumerate() {
            let row_card = ElevationCard::raised()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Standard)
                .with_radius(RadiusScale::Control);
            row_card.build(
                indexed_keymap_key(keymap_studio_key("daw_keymap_macro_card"), idx),
                panel,
                |card| {
                    let top = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(SpacingScale::Card.gap_px());
                    card.container(
                        indexed_keymap_key(keymap_studio_key("daw_keymap_macro_head"), idx),
                        top,
                        |row| {
                            row.text(
                                indexed_keymap_key(keymap_studio_key("daw_keymap_macro_name"), idx),
                                if stacked {
                                    truncate_with_ellipsis(&macro_def.name, 12)
                                } else {
                                    macro_def.name.clone()
                                },
                                text_style(TypographyRole::SectionTitle),
                            );
                            let bound_text = state
                                .profile
                                .binding_for(&BindingTarget::Macro(macro_def.id.clone()))
                                .and_then(|b| b.chord)
                                .map(|c| c.display_text())
                                .unwrap_or_else(|| COPY_UNBOUND_LABEL.to_string());
                            row.badge(
                                indexed_keymap_key(
                                    keymap_studio_key("daw_keymap_macro_chord"),
                                    idx,
                                ),
                                BadgeDesc::label(bound_text),
                            );
                            let run_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RUN_MACRO)
                                .with_variant(ButtonVariant::Primary)
                                .compact()
                                .with_accessible_name(format!("试运行宏 {}", macro_def.name));
                            row.button_action(
                                indexed_keymap_key(KEY_KEYMAP_MACRO_RUN_BTN_BASE, idx),
                                run_btn,
                                KeymapStudioAction::RunMacroPreview(macro_def.id.clone()),
                            );
                            let bind_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_BIND_MACRO)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format!("绑定宏 {} 快捷键", macro_def.name));
                            row.button_action(
                                indexed_keymap_key(KEY_KEYMAP_MACRO_BIND_BTN_BASE, idx),
                                bind_btn,
                                KeymapStudioAction::BeginKeyCapture {
                                    target: BindingTarget::Macro(macro_def.id.clone()),
                                    scope: KeyScope::Global,
                                },
                            );
                        },
                    );
                    let steps_text: Vec<String> = macro_def
                        .steps
                        .iter()
                        .enumerate()
                        .map(|(s_idx, step)| {
                            format!(
                                "{}. {}",
                                s_idx + 1,
                                step.display_label(&state.profile.macros)
                            )
                        })
                        .collect();
                    let joined = steps_text.join(" → ");
                    card.text(
                        indexed_keymap_key(keymap_studio_key("daw_keymap_macro_steps"), idx),
                        if stacked {
                            truncate_with_ellipsis(&joined, 38)
                        } else {
                            joined
                        },
                        text_style(TypographyRole::Body),
                    );
                },
            );
        }
    });
}

fn build_entity_search_section(
    state: &KeymapStudioState,
    stacked: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let card = ElevationCard::sunken()
        .with_width(Dim::percent(100.0))
        .with_flex_grow(1.0)
        .with_spacing(SpacingScale::Card)
        .with_radius(RadiusScale::Card);
    card.build(KEY_KEYMAP_ENTITY_LIST, parent, |panel| {
        let head = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        panel.container(keymap_studio_key("daw_keymap_entity_head"), head, |row| {
            row.text(
                keymap_studio_key("daw_keymap_entity_title"),
                COPY_SECTION_ENTITY_INDEX,
                text_style(TypographyRole::SectionTitle),
            );
            row.badge(
                keymap_studio_key("daw_keymap_entity_count"),
                BadgeDesc::label(format_entity_count_badge(
                    state.entity_results.len(),
                    state.entity_index.len(),
                )),
            );
        });

        let filter_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Standard.gap_px());
        panel.container(
            keymap_studio_key("daw_keymap_entity_filters"),
            filter_row,
            |row| {
                let all_btn = ButtonDesc::new(Rect::ZERO, COPY_ENTITY_ALL)
                    .with_variant(if state.entity_kind_filter.is_none() {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(COPY_ENTITY_ALL);
                row.button_action(
                    indexed_keymap_key(KEY_KEYMAP_ENTITY_FILTER_BTN_BASE, 0),
                    all_btn,
                    KeymapStudioAction::SetEntityKindFilter(None),
                );
                for (idx, kind) in EntityKind::ALL.iter().copied().enumerate() {
                    let active = state.entity_kind_filter == Some(kind);
                    let label = if stacked {
                        truncate_with_ellipsis(kind.label_zh(), 4)
                    } else {
                        kind.label_zh().to_string()
                    };
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("筛选实体类型 {}", kind.label_zh()));
                    row.button_action(
                        indexed_keymap_key(KEY_KEYMAP_ENTITY_FILTER_BTN_BASE, idx + 1),
                        btn,
                        KeymapStudioAction::SetEntityKindFilter(Some(kind)),
                    );
                }
            },
        );

        if state.entity_results.is_empty() {
            panel.text(
                keymap_studio_key("daw_keymap_entity_empty"),
                COPY_EMPTY_ENTITIES,
                text_style(TypographyRole::Body),
            );
        } else {
            let scroll_cfg = ScrollViewConfig {
                desc: Some(
                    RawNodeDesc::container()
                        .width(Dim::percent(100.0))
                        .flex_grow(1.0)
                        .gap(SpacingScale::Compact.gap_px()),
                ),
                ..ScrollViewConfig::vertical()
            };
            panel.scroll_view(
                keymap_studio_key("daw_keymap_entity_scroll"),
                scroll_cfg,
                |sv| {
                    for (idx, hit) in state.entity_results.iter().take(18).enumerate() {
                        let selected =
                            state.selected_entity_id.as_deref() == Some(hit.entity.id.as_str());
                        let mut row_desc = ElevationCard::raised()
                            .row()
                            .with_width(Dim::percent(100.0))
                            .with_spacing(SpacingScale::Compact)
                            .with_radius(RadiusScale::Control)
                            .to_raw_node_desc();
                        if selected {
                            row_desc = row_desc.fill(Token::ACCENT_SOFT.raw());
                        }
                        sv.container(
                            indexed_keymap_key(keymap_studio_key("daw_keymap_entity_row"), idx),
                            row_desc,
                            |row| {
                                row.badge(
                                    indexed_keymap_key(
                                        keymap_studio_key("daw_keymap_entity_kind"),
                                        idx,
                                    ),
                                    BadgeDesc::label(hit.entity.kind.label_zh()),
                                );
                                row.text(
                                    indexed_keymap_key(
                                        keymap_studio_key("daw_keymap_entity_name"),
                                        idx,
                                    ),
                                    if stacked {
                                        truncate_with_ellipsis(&hit.entity.title, 12)
                                    } else {
                                        hit.entity.title.clone()
                                    },
                                    text_style(TypographyRole::Body),
                                );
                                if !stacked {
                                    row.text(
                                        indexed_keymap_key(
                                            keymap_studio_key("daw_keymap_entity_sub"),
                                            idx,
                                        ),
                                        hit.entity.subtitle.clone(),
                                        text_style(TypographyRole::CaptionLabel),
                                    );
                                }
                                let locate_btn =
                                    ButtonDesc::new(Rect::ZERO, COPY_BTN_LOCATE_ENTITY)
                                        .with_variant(ButtonVariant::Subtle)
                                        .compact()
                                        .with_accessible_name(format!("定位 {}", hit.entity.title));
                                row.button_action(
                                    indexed_keymap_key(KEY_KEYMAP_ENTITY_LOCATE_BTN_BASE, idx),
                                    locate_btn,
                                    KeymapStudioAction::SelectEntity(hit.entity.id.clone()),
                                );
                            },
                        );
                    }
                },
            );
        }
    });
}
