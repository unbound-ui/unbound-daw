use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ScrollViewConfig, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::template_studio::{
    CommercialTemplateId, TemplateCategory, TemplateMetadata, WizardPreviewSummary,
    commercial_template_catalog,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::template_studio::copy::{
    COPY_ACC_ROOT_PANEL, COPY_ACC_TOPOLOGY_CANVAS, COPY_BADGE_BUILTIN, COPY_BADGE_DEFAULT_STARTUP,
    COPY_BADGE_FAVORITE, COPY_BADGE_MASTER_CHAIN, COPY_BADGE_PINNED, COPY_BADGE_USER,
    COPY_BTN_CLEAR_DEFAULT, COPY_BTN_CREATE_FROM_TEMPLATE, COPY_BTN_EXPORT_TEMPLATE,
    COPY_BTN_FAVORITE_ADD, COPY_BTN_FAVORITE_REMOVE, COPY_BTN_IMPORT_TEMPLATE, COPY_BTN_PIN_ADD,
    COPY_BTN_PIN_REMOVE, COPY_BTN_SET_DEFAULT, COPY_EMPTY_LIBRARY, COPY_FILTER_ALL,
    COPY_FILTER_FAVORITES_OFF, COPY_FILTER_FAVORITES_ON, COPY_SAVE_BTN_SUBMIT, COPY_SAVE_DESC,
    COPY_SAVE_OPT_CLEAR_AUDIO_OFF, COPY_SAVE_OPT_CLEAR_AUDIO_ON, COPY_SAVE_OPT_CLEAR_MIDI_OFF,
    COPY_SAVE_OPT_CLEAR_MIDI_ON, COPY_SAVE_OPT_PRESERVE_BUS_OFF, COPY_SAVE_OPT_PRESERVE_BUS_ON,
    COPY_SAVE_OPT_PRESERVE_COLOR_OFF, COPY_SAVE_OPT_PRESERVE_COLOR_ON,
    COPY_SAVE_OPT_PRESERVE_FX_OFF, COPY_SAVE_OPT_PRESERVE_FX_ON, COPY_SAVE_OPT_PRESERVE_SEND_OFF,
    COPY_SAVE_OPT_PRESERVE_SEND_ON, COPY_SAVE_OPT_RESET_LOOP_OFF, COPY_SAVE_OPT_RESET_LOOP_ON,
    COPY_SAVE_TITLE, COPY_STUDIO_SUBTITLE, COPY_STUDIO_TITLE, COPY_TAB_COMMERCIAL,
    COPY_TAB_LIBRARY, COPY_TAB_SAVE_AS, COPY_TAB_WIZARD, COPY_THEME_DARK, COPY_THEME_LIGHT,
    COPY_WIZARD_BTN_BPM_DOWN, COPY_WIZARD_BTN_BPM_UP, COPY_WIZARD_BTN_GENERATE,
    COPY_WIZARD_BTN_KEY, COPY_WIZARD_BTN_LOUDNESS, COPY_WIZARD_BTN_SCALE, COPY_WIZARD_BTN_TIME_SIG,
    COPY_WIZARD_BUS_SECTION, COPY_WIZARD_DESC, COPY_WIZARD_GENRE_SECTION,
    COPY_WIZARD_PARAMS_SECTION, COPY_WIZARD_PREVIEW_TITLE, COPY_WIZARD_TITLE,
    COPY_WIZARD_TOGGLE_DELAY_OFF, COPY_WIZARD_TOGGLE_DELAY_ON, COPY_WIZARD_TOGGLE_GROUP_OFF,
    COPY_WIZARD_TOGGLE_GROUP_ON, COPY_WIZARD_TOGGLE_MASTER_OFF, COPY_WIZARD_TOGGLE_MASTER_ON,
    COPY_WIZARD_TOGGLE_REVERB_OFF, COPY_WIZARD_TOGGLE_REVERB_ON, COPY_WIZARD_TOPOLOGY_LABEL,
    format_bpm, format_template_metrics,
};
use crate::views::template_studio::state::TemplateStudioViewState;
use crate::views::template_studio::types::{
    KEY_CARD_BASE, KEY_CARD_CREATE_BASE, KEY_CARD_DEFAULT_BASE, KEY_CARD_FAV_BASE,
    KEY_CARD_PIN_BASE, KEY_CARD_SELECT_BASE, KEY_EXPORT_BTN, KEY_FILTER_ALL_BTN,
    KEY_FILTER_CAT_BASE, KEY_FILTER_FAV_BTN, KEY_IMPORT_BTN, KEY_SAVE_CLEAR_AUDIO_BTN,
    KEY_SAVE_CLEAR_MIDI_BTN, KEY_SAVE_PANEL, KEY_SAVE_PRESERVE_BUS_BTN,
    KEY_SAVE_PRESERVE_COLOR_BTN, KEY_SAVE_PRESERVE_FX_BTN, KEY_SAVE_PRESERVE_SEND_BTN,
    KEY_SAVE_RESET_LOOP_BTN, KEY_SAVE_SUBMIT_BTN, KEY_STUDIO_HEADER, KEY_STUDIO_ROOT,
    KEY_STUDIO_SCROLL, KEY_STUDIO_STATUS_TEXT, KEY_STUDIO_TAB_ROW, KEY_STUDIO_WARNING_BANNER,
    KEY_TAB_COMMERCIAL_BTN, KEY_TAB_LIBRARY_BTN, KEY_TAB_SAVE_AS_BTN, KEY_TAB_WIZARD_BTN,
    KEY_WIZARD_BPM_DOWN_BTN, KEY_WIZARD_BPM_UP_BTN, KEY_WIZARD_DELAY_TOGGLE,
    KEY_WIZARD_GENERATE_BTN, KEY_WIZARD_GENRE_BASE, KEY_WIZARD_GROUP_TOGGLE, KEY_WIZARD_KEY_BTN,
    KEY_WIZARD_LOUDNESS_BTN, KEY_WIZARD_MASTER_TOGGLE, KEY_WIZARD_PANEL, KEY_WIZARD_REVERB_TOGGLE,
    KEY_WIZARD_SCALE_BTN, KEY_WIZARD_TIME_SIG_BTN, KEY_WIZARD_TOPOLOGY_CANVAS,
    TemplateStudioAction, TemplateStudioTab, TemplateStudioViewportMetrics, indexed_template_key,
    template_studio_key,
};
use crate::views::tracks::is_dark_theme;

pub fn build_topology_preview_commands(
    preview: &WizardPreviewSummary,
    theme: ThemeKind,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([240, 244, 250, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([62, 70, 88, 255])
    } else {
        Draw2dColor::Rgba([192, 200, 214, 255])
    };
    let track_fill = if dark {
        Draw2dColor::Rgba([56, 132, 224, 255])
    } else {
        Draw2dColor::Rgba([38, 108, 198, 255])
    };
    let group_fill = if dark {
        Draw2dColor::Rgba([68, 186, 138, 255])
    } else {
        Draw2dColor::Rgba([32, 148, 102, 255])
    };
    let return_fill = if dark {
        Draw2dColor::Rgba([176, 118, 238, 255])
    } else {
        Draw2dColor::Rgba([130, 74, 196, 255])
    };
    let master_fill = if dark {
        Draw2dColor::Rgba([234, 152, 62, 255])
    } else {
        Draw2dColor::Rgba([196, 116, 28, 255])
    };
    let wire_color = if dark {
        Draw2dColor::Rgba([128, 142, 170, 220])
    } else {
        Draw2dColor::Rgba([112, 126, 152, 220])
    };

    let mut cmds = Vec::new();
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let col_w = ((canvas_w - 48.0) / 4.0).max(48.0);
    let track_x = 12.0;
    let group_x = track_x + col_w + 8.0;
    let return_x = group_x + col_w + 8.0;
    let master_x = return_x + col_w + 8.0;

    let track_count = preview.tracks.len().clamp(1, 6);
    let track_h = ((canvas_h - 16.0) / track_count as f32 - 3.0).clamp(6.0, 18.0);
    for idx in 0..track_count {
        let y = 8.0 + idx as f32 * (track_h + 3.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(track_x, y, col_w * 0.78, track_h),
            fill: track_fill,
            stroke: border,
            stroke_width: 0.5,
            opacity: 0.92,
        });
        let target_x = if preview.group_buses.is_empty() {
            master_x
        } else {
            group_x
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(track_x + col_w * 0.78, y + track_h * 0.5),
            end: Vec2::new(target_x, canvas_h * 0.5),
            color: wire_color,
            width: 1.0,
            opacity: 0.75,
        });
    }

    let group_count = preview.group_buses.len().min(4);
    if group_count > 0 {
        let bus_h = ((canvas_h - 20.0) / group_count as f32 - 4.0).clamp(10.0, 24.0);
        for idx in 0..group_count {
            let y = 10.0 + idx as f32 * (bus_h + 4.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(group_x, y, col_w * 0.78, bus_h),
                fill: group_fill,
                stroke: border,
                stroke_width: 0.5,
                opacity: 0.92,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(group_x + col_w * 0.78, y + bus_h * 0.5),
                end: Vec2::new(master_x, canvas_h * 0.5),
                color: wire_color,
                width: 1.0,
                opacity: 0.8,
            });
        }
    }

    let return_count = preview.return_buses.len().min(3);
    if return_count > 0 {
        let ret_h = ((canvas_h - 24.0) / return_count as f32 - 4.0).clamp(10.0, 26.0);
        for idx in 0..return_count {
            let y = 12.0 + idx as f32 * (ret_h + 4.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(return_x, y, col_w * 0.78, ret_h),
                fill: return_fill,
                stroke: border,
                stroke_width: 0.5,
                opacity: 0.92,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(return_x + col_w * 0.78, y + ret_h * 0.5),
                end: Vec2::new(master_x, canvas_h * 0.5),
                color: wire_color,
                width: 1.0,
                opacity: 0.8,
            });
        }
    }

    let master_h = (canvas_h - 28.0).max(24.0);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(master_x, 14.0, col_w * 0.82, master_h),
        fill: if preview.has_master_protection_chain {
            master_fill
        } else {
            border
        },
        stroke: border,
        stroke_width: 1.0,
        opacity: 0.95,
    });

    cmds
}

pub fn build_template_studio_panel(
    state: &TemplateStudioViewState,
    metrics: TemplateStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_STUDIO_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(KEY_STUDIO_HEADER, header_desc, |header| {
            header.text(
                template_studio_key("daw_m9_tpl_title"),
                COPY_STUDIO_TITLE,
                TextStyle::sized(if metrics.narrow { 14.0 } else { 16.0 }),
            );
            header.badge(
                template_studio_key("daw_m9_tpl_theme_badge"),
                BadgeDesc::label(if is_dark_theme(state.theme) {
                    COPY_THEME_DARK
                } else {
                    COPY_THEME_LIGHT
                }),
            );
        });

        root.text(
            template_studio_key("daw_m9_tpl_subtitle"),
            COPY_STUDIO_SUBTITLE,
            TextStyle::sized(11.0),
        );

        if !state.load_warnings.is_empty() {
            let warn_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
                .gap(2.0);
            root.container(KEY_STUDIO_WARNING_BANNER, warn_desc, |banner| {
                for (idx, warn) in state.load_warnings.iter().take(3).enumerate() {
                    banner.text(
                        indexed_template_key(template_studio_key("daw_m9_tpl_warn_item"), idx),
                        warn.message_zh.clone(),
                        TextStyle::sized(10.0),
                    );
                }
            });
        }

        let tab_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(KEY_STUDIO_TAB_ROW, tab_row_desc, |tabs| {
            let specs = [
                (
                    KEY_TAB_LIBRARY_BTN,
                    COPY_TAB_LIBRARY,
                    TemplateStudioTab::Library,
                ),
                (
                    KEY_TAB_COMMERCIAL_BTN,
                    COPY_TAB_COMMERCIAL,
                    TemplateStudioTab::CommercialPacks,
                ),
                (
                    KEY_TAB_WIZARD_BTN,
                    COPY_TAB_WIZARD,
                    TemplateStudioTab::QuickStartWizard,
                ),
                (
                    KEY_TAB_SAVE_AS_BTN,
                    COPY_TAB_SAVE_AS,
                    TemplateStudioTab::SaveAsTemplate,
                ),
            ];
            for (key, label, tab) in specs {
                let variant = if state.active_tab == tab {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                };
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(variant)
                    .compact()
                    .with_accessible_name(label);
                tabs.button_action(key, btn, TemplateStudioAction::SelectTab(tab));
                tabs.declare_semantic(key, Role::Button, label);
            }
        });

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(if metrics.narrow { 6.0 } else { 8.0 }),
            ),
            ..ScrollViewConfig::vertical()
        };
        root.scroll_view(KEY_STUDIO_SCROLL, scroll_cfg, |sv| match state.active_tab {
            TemplateStudioTab::Library => build_library_section(state, metrics, false, sv),
            TemplateStudioTab::CommercialPacks => build_library_section(state, metrics, true, sv),
            TemplateStudioTab::QuickStartWizard => build_wizard_section(state, metrics, sv),
            TemplateStudioTab::SaveAsTemplate => build_save_as_section(state, metrics, sv),
        });

        root.text(
            KEY_STUDIO_STATUS_TEXT,
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });

    view.declare_semantic(KEY_STUDIO_ROOT, Role::Group, COPY_ACC_ROOT_PANEL);
}

fn build_library_section(
    state: &TemplateStudioViewState,
    metrics: TemplateStudioViewportMetrics,
    commercial_only: bool,
    view: &mut ViewBuilder<'_>,
) {
    let toolbar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    view.container(
        template_studio_key("daw_m9_tpl_lib_toolbar"),
        toolbar_desc,
        |bar| {
            let all_btn = ButtonDesc::new(Rect::ZERO, COPY_FILTER_ALL)
                .with_variant(if state.filter.category.is_none() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_FILTER_ALL);
            bar.button_action(
                KEY_FILTER_ALL_BTN,
                all_btn,
                TemplateStudioAction::SetCategoryFilter(None),
            );
            bar.declare_semantic(KEY_FILTER_ALL_BTN, Role::Button, COPY_FILTER_ALL);

            for (idx, cat) in TemplateCategory::ALL.iter().enumerate() {
                if commercial_only && *cat == TemplateCategory::Custom {
                    continue;
                }
                let key = indexed_template_key(KEY_FILTER_CAT_BASE, idx);
                let label = cat.label_zh();
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if state.filter.category == Some(*cat) {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                bar.button_action(
                    key,
                    btn,
                    TemplateStudioAction::SetCategoryFilter(Some(*cat)),
                );
                bar.declare_semantic(key, Role::Button, label);
            }

            let fav_label = if state.filter.favorites_only {
                COPY_FILTER_FAVORITES_ON
            } else {
                COPY_FILTER_FAVORITES_OFF
            };
            let fav_btn = ButtonDesc::new(Rect::ZERO, fav_label)
                .with_variant(if state.filter.favorites_only {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(fav_label);
            bar.button_action(
                KEY_FILTER_FAV_BTN,
                fav_btn,
                TemplateStudioAction::ToggleFavoritesOnly,
            );
            bar.declare_semantic(KEY_FILTER_FAV_BTN, Role::Button, fav_label);
        },
    );

    if !commercial_only {
        let io_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        view.container(
            template_studio_key("daw_m9_tpl_lib_io_row"),
            io_row_desc,
            |row| {
                let import_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_IMPORT_TEMPLATE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_IMPORT_TEMPLATE);
                row.button_action(
                    KEY_IMPORT_BTN,
                    import_btn,
                    TemplateStudioAction::RequestImportTemplate,
                );
                row.declare_semantic(KEY_IMPORT_BTN, Role::Button, COPY_BTN_IMPORT_TEMPLATE);

                let export_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_EXPORT_TEMPLATE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_EXPORT_TEMPLATE);
                row.button_action(
                    KEY_EXPORT_BTN,
                    export_btn,
                    TemplateStudioAction::RequestExportSelectedTemplate,
                );
                row.declare_semantic(KEY_EXPORT_BTN, Role::Button, COPY_BTN_EXPORT_TEMPLATE);
            },
        );
    }

    let items: Vec<&TemplateMetadata> = state
        .visible_templates()
        .into_iter()
        .filter(|item| !commercial_only || item.is_builtin)
        .collect();

    if items.is_empty() {
        view.text(
            template_studio_key("daw_m9_tpl_empty_text"),
            COPY_EMPTY_LIBRARY,
            TextStyle::sized(12.0),
        );
        return;
    }

    for (idx, meta) in items.iter().enumerate() {
        build_template_card(state, meta, idx, metrics, view);
    }
}

fn build_template_card(
    state: &TemplateStudioViewState,
    meta: &TemplateMetadata,
    idx: usize,
    metrics: TemplateStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let is_selected = state.selected_template_id.as_deref() == Some(meta.id.as_str());
    let is_default = state.default_startup_template_id.as_deref() == Some(meta.id.as_str());
    let pad = if metrics.narrow { 7.0 } else { 10.0 };
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(if is_selected {
            Token::ACCENT_SOFT.raw()
        } else {
            Token::SURFACE_RAISED.raw()
        })
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(4.0);

    view.container(
        indexed_template_key(KEY_CARD_BASE, idx),
        card_desc,
        |card| {
            let top_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_template_key(template_studio_key("daw_m9_tpl_card_top"), idx),
                top_row,
                |row| {
                    row.text(
                        indexed_template_key(template_studio_key("daw_m9_tpl_card_name"), idx),
                        meta.name.clone(),
                        TextStyle::sized(if metrics.narrow { 12.0 } else { 13.0 }),
                    );
                    row.badge(
                        indexed_template_key(template_studio_key("daw_m9_tpl_card_kind"), idx),
                        BadgeDesc::label(if meta.is_builtin {
                            COPY_BADGE_BUILTIN
                        } else {
                            COPY_BADGE_USER
                        }),
                    );
                    row.badge(
                        indexed_template_key(template_studio_key("daw_m9_tpl_card_cat"), idx),
                        BadgeDesc::label(meta.category.label_zh()),
                    );
                    if meta.pinned {
                        row.badge(
                            indexed_template_key(template_studio_key("daw_m9_tpl_card_pin"), idx),
                            BadgeDesc::label(COPY_BADGE_PINNED),
                        );
                    }
                    if meta.favorite {
                        row.badge(
                            indexed_template_key(template_studio_key("daw_m9_tpl_card_fav"), idx),
                            BadgeDesc::label(COPY_BADGE_FAVORITE),
                        );
                    }
                    if is_default {
                        row.badge(
                            indexed_template_key(template_studio_key("daw_m9_tpl_card_def"), idx),
                            BadgeDesc::label(COPY_BADGE_DEFAULT_STARTUP),
                        );
                    }
                    if meta.has_master_fx {
                        row.badge(
                            indexed_template_key(template_studio_key("daw_m9_tpl_card_mfx"), idx),
                            BadgeDesc::label(COPY_BADGE_MASTER_CHAIN),
                        );
                    }
                },
            );

            card.text(
                indexed_template_key(template_studio_key("daw_m9_tpl_card_metrics"), idx),
                format_template_metrics(
                    meta.bpm_milli,
                    meta.time_sig_numerator,
                    meta.time_sig_denominator,
                    meta.track_count,
                    meta.group_bus_count,
                    meta.return_bus_count,
                ),
                TextStyle::sized(10.0),
            );

            card.text(
                indexed_template_key(template_studio_key("daw_m9_tpl_card_desc"), idx),
                meta.description.clone(),
                TextStyle::sized(11.0),
            );

            let action_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_template_key(template_studio_key("daw_m9_tpl_card_actions"), idx),
                action_row,
                |row| {
                    let select_key = indexed_template_key(KEY_CARD_SELECT_BASE, idx);
                    let select_label = if is_selected { "已选中" } else { "选择" };
                    let select_btn = ButtonDesc::new(Rect::ZERO, select_label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("选择模板 {}", meta.name));
                    row.button_action(
                        select_key,
                        select_btn,
                        TemplateStudioAction::SelectTemplate(meta.id.clone()),
                    );
                    row.declare_semantic(select_key, Role::Button, select_label);

                    let create_key = indexed_template_key(KEY_CARD_CREATE_BASE, idx);
                    let create_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CREATE_FROM_TEMPLATE)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(format!("使用 {} 新建工程", meta.name));
                    row.button_action(
                        create_key,
                        create_btn,
                        TemplateStudioAction::RequestCreateFromTemplate(meta.id.clone()),
                    );
                    row.declare_semantic(create_key, Role::Button, COPY_BTN_CREATE_FROM_TEMPLATE);

                    let fav_key = indexed_template_key(KEY_CARD_FAV_BASE, idx);
                    let fav_label = if meta.favorite {
                        COPY_BTN_FAVORITE_REMOVE
                    } else {
                        COPY_BTN_FAVORITE_ADD
                    };
                    let fav_btn = ButtonDesc::new(Rect::ZERO, fav_label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(fav_label);
                    row.button_action(
                        fav_key,
                        fav_btn,
                        TemplateStudioAction::ToggleFavorite(meta.id.clone()),
                    );
                    row.declare_semantic(fav_key, Role::Button, fav_label);

                    let pin_key = indexed_template_key(KEY_CARD_PIN_BASE, idx);
                    let pin_label = if meta.pinned {
                        COPY_BTN_PIN_REMOVE
                    } else {
                        COPY_BTN_PIN_ADD
                    };
                    let pin_btn = ButtonDesc::new(Rect::ZERO, pin_label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(pin_label);
                    row.button_action(
                        pin_key,
                        pin_btn,
                        TemplateStudioAction::TogglePinned(meta.id.clone()),
                    );
                    row.declare_semantic(pin_key, Role::Button, pin_label);

                    let def_key = indexed_template_key(KEY_CARD_DEFAULT_BASE, idx);
                    let def_label = if is_default {
                        COPY_BTN_CLEAR_DEFAULT
                    } else {
                        COPY_BTN_SET_DEFAULT
                    };
                    let def_btn = ButtonDesc::new(Rect::ZERO, def_label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(def_label);
                    let next_default = if is_default {
                        None
                    } else {
                        Some(meta.id.clone())
                    };
                    row.button_action(
                        def_key,
                        def_btn,
                        TemplateStudioAction::SetDefaultStartup(next_default),
                    );
                    row.declare_semantic(def_key, Role::Button, def_label);
                },
            );
        },
    );
}

fn build_wizard_section(
    state: &TemplateStudioViewState,
    metrics: TemplateStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_WIZARD_PANEL, panel_desc, |panel| {
        panel.text(
            template_studio_key("daw_m9_tpl_wiz_title"),
            COPY_WIZARD_TITLE,
            TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
        );
        panel.text(
            template_studio_key("daw_m9_tpl_wiz_desc"),
            COPY_WIZARD_DESC,
            TextStyle::sized(11.0),
        );

        panel.text(
            template_studio_key("daw_m9_tpl_wiz_genre_lbl"),
            COPY_WIZARD_GENRE_SECTION,
            TextStyle::sized(11.0),
        );
        let genre_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            template_studio_key("daw_m9_tpl_wiz_genre_row"),
            genre_row,
            |row| {
                for (idx, desc) in commercial_template_catalog().iter().enumerate() {
                    let key = indexed_template_key(KEY_WIZARD_GENRE_BASE, idx);
                    let active = state.wizard_config.genre == desc.id;
                    let btn = ButtonDesc::new(Rect::ZERO, desc.name)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(desc.name);
                    row.button_action(key, btn, TemplateStudioAction::WizardSelectGenre(desc.id));
                    row.declare_semantic(key, Role::Button, desc.name);
                }
            },
        );

        panel.text(
            template_studio_key("daw_m9_tpl_wiz_params_lbl"),
            COPY_WIZARD_PARAMS_SECTION,
            TextStyle::sized(11.0),
        );
        let params_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            template_studio_key("daw_m9_tpl_wiz_params_row"),
            params_row,
            |row| {
                let down_btn = ButtonDesc::new(Rect::ZERO, COPY_WIZARD_BTN_BPM_DOWN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_WIZARD_BTN_BPM_DOWN);
                row.button_action(
                    KEY_WIZARD_BPM_DOWN_BTN,
                    down_btn,
                    TemplateStudioAction::WizardAdjustBpmMilli(-2_000),
                );
                row.declare_semantic(
                    KEY_WIZARD_BPM_DOWN_BTN,
                    Role::Button,
                    COPY_WIZARD_BTN_BPM_DOWN,
                );

                row.badge(
                    template_studio_key("daw_m9_tpl_wiz_bpm_badge"),
                    BadgeDesc::label(format_bpm(state.wizard_config.bpm_milli)),
                );

                let up_btn = ButtonDesc::new(Rect::ZERO, COPY_WIZARD_BTN_BPM_UP)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_WIZARD_BTN_BPM_UP);
                row.button_action(
                    KEY_WIZARD_BPM_UP_BTN,
                    up_btn,
                    TemplateStudioAction::WizardAdjustBpmMilli(2_000),
                );
                row.declare_semantic(KEY_WIZARD_BPM_UP_BTN, Role::Button, COPY_WIZARD_BTN_BPM_UP);

                let sig_text = format!(
                    "{}（{}/{}）",
                    COPY_WIZARD_BTN_TIME_SIG,
                    state.wizard_config.time_sig_numerator,
                    state.wizard_config.time_sig_denominator
                );
                let sig_btn = ButtonDesc::new(Rect::ZERO, sig_text.clone())
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(sig_text);
                row.button_action(
                    KEY_WIZARD_TIME_SIG_BTN,
                    sig_btn,
                    TemplateStudioAction::WizardCycleTimeSignature,
                );
                row.declare_semantic(
                    KEY_WIZARD_TIME_SIG_BTN,
                    Role::Button,
                    COPY_WIZARD_BTN_TIME_SIG,
                );

                let key_text = format!(
                    "{}（{}）",
                    COPY_WIZARD_BTN_KEY,
                    state.wizard_config.musical_key.label()
                );
                let key_btn = ButtonDesc::new(Rect::ZERO, key_text.clone())
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(key_text);
                row.button_action(
                    KEY_WIZARD_KEY_BTN,
                    key_btn,
                    TemplateStudioAction::WizardCycleMusicalKey,
                );
                row.declare_semantic(KEY_WIZARD_KEY_BTN, Role::Button, COPY_WIZARD_BTN_KEY);

                let scale_text = format!(
                    "{}（{}）",
                    COPY_WIZARD_BTN_SCALE,
                    state.wizard_config.musical_scale.label_zh()
                );
                let scale_btn = ButtonDesc::new(Rect::ZERO, scale_text.clone())
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(scale_text);
                row.button_action(
                    KEY_WIZARD_SCALE_BTN,
                    scale_btn,
                    TemplateStudioAction::WizardCycleMusicalScale,
                );
                row.declare_semantic(KEY_WIZARD_SCALE_BTN, Role::Button, COPY_WIZARD_BTN_SCALE);

                let loud_text = format!(
                    "{}（{}）",
                    COPY_WIZARD_BTN_LOUDNESS,
                    state.wizard_config.loudness_scenario.label_zh()
                );
                let loud_btn = ButtonDesc::new(Rect::ZERO, loud_text.clone())
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(loud_text);
                row.button_action(
                    KEY_WIZARD_LOUDNESS_BTN,
                    loud_btn,
                    TemplateStudioAction::WizardCycleLoudnessScenario,
                );
                row.declare_semantic(
                    KEY_WIZARD_LOUDNESS_BTN,
                    Role::Button,
                    COPY_WIZARD_BTN_LOUDNESS,
                );
            },
        );

        panel.text(
            template_studio_key("daw_m9_tpl_wiz_bus_lbl"),
            COPY_WIZARD_BUS_SECTION,
            TextStyle::sized(11.0),
        );
        let bus_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            template_studio_key("daw_m9_tpl_wiz_bus_row"),
            bus_row,
            |row| {
                let toggle_specs = [
                    (
                        KEY_WIZARD_GROUP_TOGGLE,
                        state.wizard_config.enable_group_buses,
                        COPY_WIZARD_TOGGLE_GROUP_ON,
                        COPY_WIZARD_TOGGLE_GROUP_OFF,
                        TemplateStudioAction::WizardToggleGroupBuses,
                    ),
                    (
                        KEY_WIZARD_REVERB_TOGGLE,
                        state.wizard_config.enable_reverb_send,
                        COPY_WIZARD_TOGGLE_REVERB_ON,
                        COPY_WIZARD_TOGGLE_REVERB_OFF,
                        TemplateStudioAction::WizardToggleReverbSend,
                    ),
                    (
                        KEY_WIZARD_DELAY_TOGGLE,
                        state.wizard_config.enable_delay_send,
                        COPY_WIZARD_TOGGLE_DELAY_ON,
                        COPY_WIZARD_TOGGLE_DELAY_OFF,
                        TemplateStudioAction::WizardToggleDelaySend,
                    ),
                    (
                        KEY_WIZARD_MASTER_TOGGLE,
                        state.wizard_config.enable_master_protection_chain,
                        COPY_WIZARD_TOGGLE_MASTER_ON,
                        COPY_WIZARD_TOGGLE_MASTER_OFF,
                        TemplateStudioAction::WizardToggleMasterChain,
                    ),
                ];
                for (key, enabled, on_lbl, off_lbl, action) in toggle_specs {
                    let lbl = if enabled { on_lbl } else { off_lbl };
                    let btn = ButtonDesc::new(Rect::ZERO, lbl)
                        .with_variant(if enabled {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(lbl);
                    row.button_action(key, btn, action);
                    row.declare_semantic(key, Role::Button, lbl);
                }
            },
        );

        panel.text(
            template_studio_key("daw_m9_tpl_wiz_preview_title"),
            format!(
                "{}：{} 轨 · {} 编组总线 · {} 发送总线",
                COPY_WIZARD_PREVIEW_TITLE,
                state.wizard_preview.tracks.len(),
                state.wizard_preview.group_buses.len(),
                state.wizard_preview.return_buses.len()
            ),
            TextStyle::sized(12.0),
        );

        panel.text(
            template_studio_key("daw_m9_tpl_wiz_topo_lbl"),
            COPY_WIZARD_TOPOLOGY_LABEL,
            TextStyle::sized(10.0),
        );
        let cmds = build_topology_preview_commands(
            &state.wizard_preview,
            state.theme,
            metrics.topology_canvas_size.x,
            metrics.topology_canvas_size.y,
        );
        panel.canvas_draw_list(
            KEY_WIZARD_TOPOLOGY_CANVAS,
            Some(metrics.topology_canvas_size),
            cmds,
        );
        panel.declare_semantic(
            KEY_WIZARD_TOPOLOGY_CANVAS,
            Role::Canvas,
            COPY_ACC_TOPOLOGY_CANVAS,
        );

        for (idx, trk) in state.wizard_preview.tracks.iter().enumerate() {
            panel.text(
                indexed_template_key(template_studio_key("daw_m9_tpl_wiz_trk_row"), idx),
                format!(
                    "{}. {} → {}（发送 {} 路）",
                    idx + 1,
                    trk.name,
                    trk.target_bus_name,
                    trk.send_count
                ),
                TextStyle::sized(10.0),
            );
        }

        let gen_btn = ButtonDesc::new(Rect::ZERO, COPY_WIZARD_BTN_GENERATE)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_WIZARD_BTN_GENERATE);
        panel.button_action(
            KEY_WIZARD_GENERATE_BTN,
            gen_btn,
            TemplateStudioAction::WizardGenerateProject,
        );
        panel.declare_semantic(
            KEY_WIZARD_GENERATE_BTN,
            Role::Button,
            COPY_WIZARD_BTN_GENERATE,
        );
    });

    view.declare_semantic(KEY_WIZARD_PANEL, Role::Group, COPY_WIZARD_TITLE);
}

fn build_save_as_section(
    state: &TemplateStudioViewState,
    metrics: TemplateStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_SAVE_PANEL, panel_desc, |panel| {
        panel.text(
            template_studio_key("daw_m9_tpl_save_title"),
            COPY_SAVE_TITLE,
            TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
        );
        panel.text(
            template_studio_key("daw_m9_tpl_save_desc"),
            COPY_SAVE_DESC,
            TextStyle::sized(11.0),
        );
        panel.text(
            template_studio_key("daw_m9_tpl_save_name"),
            format!(
                "模板名称：{} · 分类：{}",
                state.save_draft.template_name,
                state.save_draft.category.label_zh()
            ),
            TextStyle::sized(11.0),
        );

        let opts = &state.save_draft.options;
        let toggle_rows = [
            (
                KEY_SAVE_CLEAR_MIDI_BTN,
                opts.clear_midi_clips,
                COPY_SAVE_OPT_CLEAR_MIDI_ON,
                COPY_SAVE_OPT_CLEAR_MIDI_OFF,
                TemplateStudioAction::SaveToggleClearMidiClips,
            ),
            (
                KEY_SAVE_CLEAR_AUDIO_BTN,
                opts.clear_audio_clips,
                COPY_SAVE_OPT_CLEAR_AUDIO_ON,
                COPY_SAVE_OPT_CLEAR_AUDIO_OFF,
                TemplateStudioAction::SaveToggleClearAudioClips,
            ),
            (
                KEY_SAVE_RESET_LOOP_BTN,
                opts.reset_playhead_and_loop,
                COPY_SAVE_OPT_RESET_LOOP_ON,
                COPY_SAVE_OPT_RESET_LOOP_OFF,
                TemplateStudioAction::SaveToggleResetPlayheadAndLoop,
            ),
            (
                KEY_SAVE_PRESERVE_BUS_BTN,
                opts.preserve_group_buses,
                COPY_SAVE_OPT_PRESERVE_BUS_ON,
                COPY_SAVE_OPT_PRESERVE_BUS_OFF,
                TemplateStudioAction::SaveTogglePreserveGroupBuses,
            ),
            (
                KEY_SAVE_PRESERVE_SEND_BTN,
                opts.preserve_sends,
                COPY_SAVE_OPT_PRESERVE_SEND_ON,
                COPY_SAVE_OPT_PRESERVE_SEND_OFF,
                TemplateStudioAction::SaveTogglePreserveSends,
            ),
            (
                KEY_SAVE_PRESERVE_FX_BTN,
                opts.preserve_fx_chains,
                COPY_SAVE_OPT_PRESERVE_FX_ON,
                COPY_SAVE_OPT_PRESERVE_FX_OFF,
                TemplateStudioAction::SaveTogglePreserveFxChains,
            ),
            (
                KEY_SAVE_PRESERVE_COLOR_BTN,
                opts.preserve_colors_and_metadata,
                COPY_SAVE_OPT_PRESERVE_COLOR_ON,
                COPY_SAVE_OPT_PRESERVE_COLOR_OFF,
                TemplateStudioAction::SaveTogglePreserveColorsAndMetadata,
            ),
        ];

        for (key, enabled, on_lbl, off_lbl, action) in toggle_rows {
            let lbl = if enabled { on_lbl } else { off_lbl };
            let btn = ButtonDesc::new(Rect::ZERO, lbl)
                .with_variant(if enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(lbl);
            panel.button_action(key, btn, action);
            panel.declare_semantic(key, Role::Button, lbl);
        }

        let submit_btn = ButtonDesc::new(Rect::ZERO, COPY_SAVE_BTN_SUBMIT)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_SAVE_BTN_SUBMIT);
        panel.button_action(
            KEY_SAVE_SUBMIT_BTN,
            submit_btn,
            TemplateStudioAction::RequestSaveCurrentAsTemplate,
        );
        panel.declare_semantic(KEY_SAVE_SUBMIT_BTN, Role::Button, COPY_SAVE_BTN_SUBMIT);
    });

    view.declare_semantic(KEY_SAVE_PANEL, Role::Group, COPY_SAVE_TITLE);
}

pub fn commercial_genre_key(genre: CommercialTemplateId) -> u64 {
    let idx = CommercialTemplateId::ALL
        .iter()
        .position(|item| *item == genre)
        .unwrap_or(0);
    indexed_template_key(KEY_WIZARD_GENRE_BASE, idx)
}
