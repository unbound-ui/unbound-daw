use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, TextInputDesc,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::text_input::ValidationState;

use crate::views::design_system::{
    ElevationCard, RadiusScale, SpacingScale, TypographyRole, text_style, truncate_with_ellipsis,
};

use crate::views::macro_mod_ui::copy::{
    COPY_ACC_MACRO_STRIP, COPY_BADGE_INVERTED_RANGE, COPY_BADGE_NO_BINDINGS,
    COPY_BTN_BINDING_BYPASSED, COPY_BTN_BINDING_ENABLED, COPY_BTN_EXIT_MAP_MODE,
    COPY_BTN_INVERT_RANGE, COPY_BTN_MAP_MODE, COPY_BTN_MAP_MODE_ACTIVE, COPY_BTN_RANGE_END_MINUS,
    COPY_BTN_RANGE_END_PLUS, COPY_BTN_RANGE_START_MINUS, COPY_BTN_RANGE_START_PLUS,
    COPY_BTN_REMOVE_BINDING, COPY_BTN_RENAME, COPY_BTN_RENAME_CANCEL, COPY_BTN_RENAME_COMMIT,
    COPY_BTN_RESET_ALL_MACROS, COPY_BTN_RESET_MACRO, COPY_BTN_TOGGLE_DRAWER_CLOSED,
    COPY_BTN_TOGGLE_DRAWER_OPEN, COPY_LABEL_CURVE, COPY_PLACEHOLDER_MACRO_NAME,
    COPY_SECTION_BINDING_CLAMP, COPY_SECTION_MACRO_STRIP, COPY_SECTION_TARGET_KNOBS,
    format_binding_count, format_macro_mapping_status, format_range_summary,
};
use crate::views::macro_mod_ui::mod_knob::build_modulated_knob_widget;
use crate::views::macro_mod_ui::state::MacroModWorkspaceState;
use crate::views::macro_mod_ui::types::{
    KnobModulationOverlay, MacroModAction, MacroModViewportMetrics, MacroSlotState, macro_mod_key,
};
use crate::views::studio_theme::preset::StudioThemeId;

pub const KEY_MACRO_STRIP_ROOT: u64 = macro_mod_key("daw_macro_mod_strip_root");
pub const KEY_MACRO_BINDING_PANEL: u64 = macro_mod_key("daw_macro_mod_binding_panel");
pub const KEY_TARGET_KNOBS_PANEL: u64 = macro_mod_key("daw_macro_mod_targets_panel");

pub fn build_track_macro_strip(
    state: &MacroModWorkspaceState,
    metrics: MacroModViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let strip_spacing = if metrics.compact {
        SpacingScale::Standard
    } else {
        SpacingScale::Card
    };
    let strip_card = ElevationCard::raised()
        .with_width(Dim::percent(100.0))
        .with_spacing(strip_spacing)
        .with_radius(RadiusScale::Card);

    strip_card.build(KEY_MACRO_STRIP_ROOT, view, |strip| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        strip.container(
            macro_mod_key("daw_macro_strip_header"),
            header_desc,
            |hdr| {
                hdr.text(
                    macro_mod_key("daw_macro_strip_title"),
                    COPY_SECTION_MACRO_STRIP,
                    text_style(TypographyRole::SectionTitle),
                );
                hdr.badge(
                    macro_mod_key("daw_macro_strip_theme_badge"),
                    BadgeDesc::label(state.theme_id.short_name()),
                );

                if let Some(active_idx) = state.active_mapping_macro {
                    let name = state
                        .macros
                        .get(active_idx)
                        .map(|m| m.label.as_str())
                        .unwrap_or("");
                    hdr.badge(
                        macro_mod_key("daw_macro_mapping_status"),
                        BadgeDesc::label(format_macro_mapping_status(name)),
                    );
                    let exit_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_EXIT_MAP_MODE)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(COPY_BTN_EXIT_MAP_MODE);
                    hdr.button_action(
                        macro_mod_key("daw_macro_exit_map_btn"),
                        exit_btn,
                        MacroModAction::ExitMappingMode,
                    );
                }

                let reset_all_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_ALL_MACROS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_RESET_ALL_MACROS);
                hdr.button_action(
                    macro_mod_key("daw_macro_reset_all_btn"),
                    reset_all_btn,
                    MacroModAction::ResetAllMacros,
                );

                let drawer_label = if state.drawer_open {
                    COPY_BTN_TOGGLE_DRAWER_OPEN
                } else {
                    COPY_BTN_TOGGLE_DRAWER_CLOSED
                };
                let drawer_btn = ButtonDesc::new(Rect::ZERO, drawer_label)
                    .with_variant(if state.drawer_open {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(drawer_label);
                hdr.button_action(
                    macro_mod_key("daw_macro_toggle_drawer_btn"),
                    drawer_btn,
                    MacroModAction::ToggleModDrawer,
                );
            },
        );

        let cols = metrics.macro_columns.max(1);
        let row_count = state.macros.len().div_ceil(cols);
        let card_width = ((metrics.width_logical - 48.0) / cols as f32).clamp(112.0, 152.0);
        for row_idx in 0..row_count {
            let start = row_idx * cols;
            let end = (start + cols).min(state.macros.len());
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(if metrics.compact { 6.0 } else { 8.0 });
            strip.container(
                macro_mod_key("daw_macro_row") ^ (row_idx as u64 + 1),
                row_desc,
                |row| {
                    for slot in &state.macros[start..end] {
                        let is_selected = state.selected_macro_index == slot.slot_index;
                        let is_mapping = state.active_mapping_macro == Some(slot.slot_index);
                        build_macro_slot_card(
                            slot,
                            state.theme_id,
                            state.pulse_phase,
                            is_selected,
                            is_mapping,
                            card_width,
                            row,
                        );
                    }
                },
            );
        }

        strip.divider(macro_mod_key("daw_macro_strip_div"), DividerDesc::rule());

        build_selected_macro_binding_panel(state, metrics, strip);

        strip.divider(macro_mod_key("daw_macro_targets_div"), DividerDesc::rule());

        build_target_knobs_strip(state, metrics, strip);

        strip.declare_semantic(KEY_MACRO_STRIP_ROOT, Role::Group, COPY_ACC_MACRO_STRIP);
    });
}

fn build_macro_slot_card(
    slot: &MacroSlotState,
    theme_id: StudioThemeId,
    pulse_phase: f32,
    is_selected: bool,
    is_mapping: bool,
    card_width: f32,
    view: &mut ViewBuilder<'_>,
) {
    let base_key = macro_mod_key("daw_macro_slot_card") ^ (slot.slot_index as u64 + 1);
    let mut card_desc = if is_selected {
        ElevationCard::base()
    } else {
        ElevationCard::sunken()
    }
    .with_width(Dim::px(card_width))
    .with_spacing(SpacingScale::Compact)
    .with_radius(RadiusScale::Control)
    .to_raw_node_desc();
    if is_mapping {
        card_desc = card_desc.fill(Token::ACCENT_SOFT.raw());
    }

    view.container(base_key, card_desc, |card| {
        let overlay = KnobModulationOverlay {
            active: !slot.bindings.is_empty(),
            live_norm: slot.norm(),
            range_min_norm: 0.0,
            range_max_norm: slot.norm(),
            macro_bound: !slot.bindings.is_empty(),
            mapping_target_highlight: is_mapping,
            inverted_range: false,
            pulse_phase,
        };
        build_modulated_knob_widget(
            &slot.knob,
            &overlay,
            theme_id,
            card_width - 12.0,
            Some(MacroModAction::SelectMacroSlot(slot.slot_index)),
            card,
        );

        if slot.rename_active {
            let validation = if slot.rename_error.is_some() {
                ValidationState::Error
            } else {
                ValidationState::None
            };
            let input_desc = TextInputDesc::new(Rect::ZERO)
                .with_value(slot.rename_draft.clone())
                .with_placeholder(COPY_PLACEHOLDER_MACRO_NAME)
                .with_accessible_name(COPY_PLACEHOLDER_MACRO_NAME)
                .with_validation(validation);
            let input_key = base_key ^ 0x1101;
            card.text_input_sized(input_key, input_desc, (card_width - 16.0).max(88.0));
            card.declare_semantic(input_key, Role::TextInput, COPY_PLACEHOLDER_MACRO_NAME);

            let edit_row = RawNodeDesc::container().row().gap(4.0);
            card.container(base_key ^ 0x1102, edit_row, |er| {
                let ok_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RENAME_COMMIT)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_BTN_RENAME_COMMIT);
                er.button_action(
                    base_key ^ 0x1103,
                    ok_btn,
                    MacroModAction::CommitMacroRename {
                        slot_index: slot.slot_index,
                        name: slot.rename_draft.clone(),
                    },
                );
                let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RENAME_CANCEL)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_RENAME_CANCEL);
                er.button_action(
                    base_key ^ 0x1104,
                    cancel_btn,
                    MacroModAction::CancelMacroRename(slot.slot_index),
                );
            });
            if let Some(err) = &slot.rename_error {
                card.text(
                    base_key ^ 0x1105,
                    err.clone(),
                    text_style(TypographyRole::CaptionLabel),
                );
            }
        } else {
            card.badge(
                base_key ^ 0x1106,
                BadgeDesc::label(format_binding_count(slot.binding_count())),
            );
            let action_row = RawNodeDesc::container().row().gap(4.0);
            card.container(base_key ^ 0x1107, action_row, |ar| {
                let map_label = if is_mapping {
                    COPY_BTN_MAP_MODE_ACTIVE
                } else {
                    COPY_BTN_MAP_MODE
                };
                let map_btn = ButtonDesc::new(Rect::ZERO, map_label)
                    .with_variant(if is_mapping {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("{} {}", slot.label, map_label));
                ar.button_action(
                    base_key ^ 0x1108,
                    map_btn,
                    MacroModAction::ToggleMappingMode(slot.slot_index),
                );

                let rename_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RENAME)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format!("重命名 {}", slot.label));
                ar.button_action(
                    base_key ^ 0x1109,
                    rename_btn,
                    MacroModAction::OpenMacroRename(slot.slot_index),
                );

                let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_MACRO)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format!("归零 {}", slot.label));
                ar.button_action(
                    base_key ^ 0x110A,
                    reset_btn,
                    MacroModAction::ResetMacroSlot(slot.slot_index),
                );
            });
        }
    });
}

fn build_selected_macro_binding_panel(
    state: &MacroModWorkspaceState,
    metrics: MacroModViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_card = ElevationCard::sunken()
        .with_width(Dim::percent(100.0))
        .with_spacing(SpacingScale::Standard)
        .with_radius(RadiusScale::Control);

    panel_card.build(KEY_MACRO_BINDING_PANEL, view, |panel| {
        let Some(slot) = state.macros.get(state.selected_macro_index) else {
            return;
        };
        let hdr_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        panel.container(macro_mod_key("daw_macro_binding_hdr"), hdr_desc, |hdr| {
            hdr.text(
                macro_mod_key("daw_macro_binding_title"),
                format!("{} · {}", COPY_SECTION_BINDING_CLAMP, slot.label),
                text_style(TypographyRole::SectionTitle),
            );
            hdr.badge(
                macro_mod_key("daw_macro_binding_count"),
                BadgeDesc::label(format_binding_count(slot.bindings.len())),
            );
        });

        if slot.bindings.is_empty() {
            panel.text(
                macro_mod_key("daw_macro_binding_empty"),
                COPY_BADGE_NO_BINDINGS,
                text_style(TypographyRole::CaptionLabel),
            );
            return;
        }

        for binding in &slot.bindings {
            let row_key = macro_mod_key("daw_macro_binding_row") ^ binding.binding_id;
            let row_card = ElevationCard::raised()
                .row()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Compact)
                .with_radius(RadiusScale::Control);
            row_card.build(row_key, panel, |row| {
                let target_label = binding.full_target_label();
                row.text(
                    row_key ^ 0x2001,
                    if metrics.compact {
                        truncate_with_ellipsis(&target_label, 16)
                    } else {
                        target_label
                    },
                    text_style(TypographyRole::Body),
                );
                row.badge(
                    row_key ^ 0x2002,
                    BadgeDesc::label(format_range_summary(
                        binding.range_start_norm,
                        binding.range_end_norm,
                    )),
                );
                if binding.is_inverted() {
                    row.badge(
                        row_key ^ 0x2003,
                        BadgeDesc::label(COPY_BADGE_INVERTED_RANGE),
                    );
                }

                let start_minus = ButtonDesc::new(Rect::ZERO, COPY_BTN_RANGE_START_MINUS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x2004,
                    start_minus,
                    MacroModAction::NudgeBindingRangeStart {
                        slot_index: slot.slot_index,
                        binding_id: binding.binding_id,
                        delta: -0.05,
                    },
                );
                let start_plus = ButtonDesc::new(Rect::ZERO, COPY_BTN_RANGE_START_PLUS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x2005,
                    start_plus,
                    MacroModAction::NudgeBindingRangeStart {
                        slot_index: slot.slot_index,
                        binding_id: binding.binding_id,
                        delta: 0.05,
                    },
                );

                let end_minus = ButtonDesc::new(Rect::ZERO, COPY_BTN_RANGE_END_MINUS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x2006,
                    end_minus,
                    MacroModAction::NudgeBindingRangeEnd {
                        slot_index: slot.slot_index,
                        binding_id: binding.binding_id,
                        delta: -0.05,
                    },
                );
                let end_plus = ButtonDesc::new(Rect::ZERO, COPY_BTN_RANGE_END_PLUS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x2007,
                    end_plus,
                    MacroModAction::NudgeBindingRangeEnd {
                        slot_index: slot.slot_index,
                        binding_id: binding.binding_id,
                        delta: 0.05,
                    },
                );

                let invert_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_INVERT_RANGE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x2008,
                    invert_btn,
                    MacroModAction::InvertBindingRange {
                        slot_index: slot.slot_index,
                        binding_id: binding.binding_id,
                    },
                );

                let curve_btn = ButtonDesc::new(
                    Rect::ZERO,
                    format!("{}: {}", COPY_LABEL_CURVE, binding.curve.label()),
                )
                .with_variant(ButtonVariant::Subtle)
                .compact();
                row.button_action(
                    row_key ^ 0x2009,
                    curve_btn,
                    MacroModAction::CycleBindingCurve {
                        slot_index: slot.slot_index,
                        binding_id: binding.binding_id,
                    },
                );

                let toggle_label = if binding.enabled {
                    COPY_BTN_BINDING_ENABLED
                } else {
                    COPY_BTN_BINDING_BYPASSED
                };
                let toggle_btn = ButtonDesc::new(Rect::ZERO, toggle_label)
                    .with_variant(if binding.enabled {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact();
                row.button_action(
                    row_key ^ 0x200A,
                    toggle_btn,
                    MacroModAction::ToggleBindingEnabled {
                        slot_index: slot.slot_index,
                        binding_id: binding.binding_id,
                    },
                );

                let remove_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REMOVE_BINDING)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x200B,
                    remove_btn,
                    MacroModAction::RemoveBinding {
                        slot_index: slot.slot_index,
                        binding_id: binding.binding_id,
                    },
                );
            });
        }
    });
}

fn build_target_knobs_strip(
    state: &MacroModWorkspaceState,
    metrics: MacroModViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let section_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(SpacingScale::Standard.gap_px());
    view.container(KEY_TARGET_KNOBS_PANEL, section_desc, |sec| {
        sec.text(
            macro_mod_key("daw_macro_targets_title"),
            COPY_SECTION_TARGET_KNOBS,
            text_style(TypographyRole::SectionTitle),
        );
        let row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.compact { 8.0 } else { 12.0 });
        sec.container(macro_mod_key("daw_macro_targets_row"), row_desc, |row| {
            let item_w = if metrics.compact { 124.0 } else { 142.0 };
            for target in &state.targets {
                build_modulated_knob_widget(
                    &target.knob,
                    &target.overlay,
                    state.theme_id,
                    item_w,
                    Some(MacroModAction::ClickTargetKnob(target.widget_id)),
                    row,
                );
            }
        });
    });
}
