use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim,
    DirtyFlags, DividerDesc, EventOutcome, RawNodeDesc, Role, SliderDesc, TextStyle, ViewBuilder,
    ui_key,
};
use unbound_daw_core::sidechain_routing::{
    MAX_SIDECHAIN_FILTER_HZ, MAX_SIDECHAIN_SOURCE_GAIN_DB, MIN_SIDECHAIN_FILTER_HZ,
    MIN_SIDECHAIN_SOURCE_GAIN_DB, ParallelBusPresetKind, SidechainFilterMode, SidechainNodeId,
    SidechainTapPoint,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use super::canvas::{build_ducking_scope_commands, build_sidechain_filter_curve_commands};
use super::copy::{
    COPY_ACC_DUCKING_CANVAS, COPY_ACC_FILTER_CANVAS, COPY_ACC_MATRIX_REGION,
    COPY_ACC_WIZARD_REGION, COPY_ACC_WORKBENCH_ROOT, COPY_BTN_ADD_ROUTE, COPY_BTN_KEY_LISTEN_OFF,
    COPY_BTN_KEY_LISTEN_ON, COPY_BTN_REMOVE_ROUTE, COPY_BTN_RESET_PEAK, COPY_BTN_ROUTE_BYPASSED,
    COPY_BTN_ROUTE_ENABLED, COPY_DUCKING_SCOPE_TITLE, COPY_FILTER_CURVE_TITLE, COPY_LABEL_AUDIBLE,
    COPY_LABEL_DRY_WET, COPY_LABEL_FILTER_CUTOFF, COPY_LABEL_FILTER_MODE, COPY_LABEL_INSTANT_GR,
    COPY_LABEL_PEAK_GR, COPY_LABEL_PHASE_CHECK, COPY_LABEL_PHASE_INVERT_OFF,
    COPY_LABEL_PHASE_INVERT_ON, COPY_LABEL_SILENT, COPY_LABEL_SOLO_SAFE_OFF,
    COPY_LABEL_SOLO_SAFE_ON, COPY_LABEL_SOURCE_GAIN, COPY_LABEL_SOURCE_NODE, COPY_LABEL_TAP_POINT,
    COPY_LABEL_TARGET_NODE, COPY_MATRIX_CELL_ACTIVE, COPY_MATRIX_CELL_INACTIVE,
    COPY_MATRIX_CELL_SELF, COPY_MATRIX_SECTION_TITLE, COPY_SCOPE_SECTION_TITLE,
    COPY_SELECTOR_SECTION_TITLE, COPY_WIZARD_SECTION_TITLE, COPY_WIZARD_SUBTITLE,
    COPY_WORKBENCH_SUBTITLE, COPY_WORKBENCH_TITLE,
};
use super::state::{SidechainRoutingAction, SidechainRoutingViewState};

const fn sc_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_SIDECHAIN_WORKBENCH_ROOT: u64 = sc_key("daw_sidechain_workbench_root");
pub const KEY_SIDECHAIN_SELECTOR_CARD: u64 = sc_key("daw_sidechain_selector_card");
pub const KEY_FILTER_CURVE_CANVAS: u64 = sc_key("daw_sidechain_filter_curve_canvas");
pub const KEY_DUCKING_SCOPE_CANVAS: u64 = sc_key("daw_sidechain_ducking_scope_canvas");
pub const KEY_PARALLEL_WIZARD_CARD: u64 = sc_key("daw_sidechain_parallel_wizard_card");
pub const KEY_ROUTING_MATRIX_CARD: u64 = sc_key("daw_sidechain_routing_matrix_card");

pub fn build_sidechain_routing_workbench(
    state: &SidechainRoutingViewState,
    viewport: Vec2,
    view: &mut ViewBuilder<'_>,
) {
    let width_px = viewport.x.max(760.0);
    let height_px = viewport.y.max(540.0);
    let scope_w = ((width_px * 0.34).clamp(240.0, 460.0)).round();
    let filter_h = ((height_px * 0.16).clamp(96.0, 140.0)).round();
    let scope_h = ((height_px * 0.22).clamp(112.0, 180.0)).round();

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px))
        .height(Dim::px(height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(8.0);

    view.container(KEY_SIDECHAIN_WORKBENCH_ROOT, root_desc, |root| {
        build_header(state, root);
        root.divider(ui_key!("daw_sc_top_div"), DividerDesc::rule());

        let upper_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.2)
            .gap(10.0);
        root.container(ui_key!("daw_sc_upper_row"), upper_desc, |upper| {
            build_selector_column(state, upper);
            build_scope_column(state, scope_w, filter_h, scope_h, upper);
            build_parallel_wizard_column(state, upper);
        });

        build_routing_matrix_section(state, root);

        root.declare_semantic(
            KEY_SIDECHAIN_WORKBENCH_ROOT,
            Role::Group,
            COPY_ACC_WORKBENCH_ROOT,
        );
    });
}

fn build_header(state: &SidechainRoutingViewState, root: &mut ViewBuilder<'_>) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(10.0);
    root.container(ui_key!("daw_sc_header"), bar_desc, |bar| {
        bar.text(
            ui_key!("daw_sc_title"),
            COPY_WORKBENCH_TITLE,
            TextStyle::sized(15.0),
        );
        bar.text(
            ui_key!("daw_sc_subtitle"),
            COPY_WORKBENCH_SUBTITLE,
            TextStyle::sized(11.5),
        );
        bar.badge(
            ui_key!("daw_sc_route_count"),
            BadgeDesc::label(format!("{} 条侧链路由", state.graph.routes().len())),
        );
        bar.badge(
            ui_key!("daw_sc_bus_count"),
            BadgeDesc::label(format!("{} 条并行总线", state.graph.parallel_buses().len())),
        );
        bar.badge(
            ui_key!("daw_sc_status"),
            BadgeDesc::label(state.status_message.clone()),
        );
    });

    if let Some(err) = &state.error_message {
        let err_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
            .gap(6.0);
        root.container(ui_key!("daw_sc_error_banner"), err_desc, |banner| {
            banner.badge(ui_key!("daw_sc_error_tag"), BadgeDesc::label("路由告警"));
            banner.text(
                ui_key!("daw_sc_error_text"),
                err.clone(),
                TextStyle::sized(12.0),
            );
        });
    }
}

fn build_selector_column(state: &SidechainRoutingViewState, upper: &mut ViewBuilder<'_>) {
    let col_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .gap(6.0);

    upper.container(ui_key!("daw_sc_selector_col"), col_desc, |col| {
        col.card(KEY_SIDECHAIN_SELECTOR_CARD, CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_sc_selector_heading"),
                COPY_SELECTOR_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            card.divider(ui_key!("daw_sc_sel_div1"), DividerDesc::rule());

            card.text(
                ui_key!("daw_sc_src_lbl"),
                COPY_LABEL_SOURCE_NODE,
                TextStyle::sized(11.5),
            );
            card.row(ui_key!("daw_sc_src_row"), |row| {
                for track in state.tracks.iter().take(4) {
                    let node = SidechainNodeId::Track(track.id);
                    let selected = state.selected_source == node;
                    let btn = ButtonDesc::list_item(track.name.clone(), selected)
                        .compact()
                        .with_accessible_name(format!("选择侧链键控源 {}", track.name));
                    row.button_action(
                        ui_key!("daw_sc_src_btn") ^ track.id.get(),
                        btn,
                        SidechainRoutingAction::SelectSource(node),
                    );
                }
            });

            card.text(
                ui_key!("daw_sc_dst_lbl"),
                COPY_LABEL_TARGET_NODE,
                TextStyle::sized(11.5),
            );
            card.row(ui_key!("daw_sc_dst_row"), |row| {
                for track in state.tracks.iter().skip(1).take(4) {
                    let node = SidechainNodeId::Track(track.id);
                    let selected = state.selected_target == node;
                    let btn = ButtonDesc::list_item(track.name.clone(), selected)
                        .compact()
                        .with_accessible_name(format!("选择受控目标轨 {}", track.name));
                    row.button_action(
                        ui_key!("daw_sc_dst_btn") ^ track.id.get(),
                        btn,
                        SidechainRoutingAction::SelectTarget(node),
                    );
                }
            });

            card.text(
                ui_key!("daw_sc_tap_lbl"),
                COPY_LABEL_TAP_POINT,
                TextStyle::sized(11.5),
            );
            card.row(ui_key!("daw_sc_tap_row"), |row| {
                for (idx, &tap) in SidechainTapPoint::ALL.iter().enumerate() {
                    let btn =
                        ButtonDesc::toggle_button(tap.label_zh(), state.draft_tap_point == tap)
                            .compact()
                            .with_accessible_name(format!("设置拾取点为{}", tap.label_zh()));
                    row.button_action(
                        ui_key!("daw_sc_tap_btn") ^ (idx as u64 + 1),
                        btn,
                        SidechainRoutingAction::SelectTapPoint(tap),
                    );
                }
            });

            card.row(ui_key!("daw_sc_gain_row"), |row| {
                let slider = SliderDesc::new(
                    Rect::ZERO,
                    COPY_LABEL_SOURCE_GAIN,
                    state.draft_source_gain_db as f32,
                    MIN_SIDECHAIN_SOURCE_GAIN_DB as f32,
                    MAX_SIDECHAIN_SOURCE_GAIN_DB as f32,
                );
                row.slider_action_sized(ui_key!("daw_sc_gain_slider"), slider, 150.0, |val| {
                    SidechainRoutingAction::SetSourceGainDb(f64::from(val))
                });
                row.badge(
                    ui_key!("daw_sc_gain_val"),
                    BadgeDesc::label(format!("{:+.1} dB", state.draft_source_gain_db)),
                );
            });

            card.text(
                ui_key!("daw_sc_flt_lbl"),
                COPY_LABEL_FILTER_MODE,
                TextStyle::sized(11.5),
            );
            card.row(ui_key!("daw_sc_flt_mode_row"), |row| {
                for (idx, &mode) in SidechainFilterMode::ALL.iter().enumerate() {
                    let btn =
                        ButtonDesc::toggle_button(mode.label_zh(), state.draft_filter.mode == mode)
                            .compact()
                            .with_accessible_name(format!("切换侧链滤波为{}", mode.label_zh()));
                    row.button_action(
                        ui_key!("daw_sc_flt_mode_btn") ^ (idx as u64 + 1),
                        btn,
                        SidechainRoutingAction::SelectFilterMode(mode),
                    );
                }
            });

            card.row(ui_key!("daw_sc_flt_hz_row"), |row| {
                let slider = SliderDesc::new(
                    Rect::ZERO,
                    COPY_LABEL_FILTER_CUTOFF,
                    state.draft_filter.cutoff_hz as f32,
                    MIN_SIDECHAIN_FILTER_HZ as f32,
                    MAX_SIDECHAIN_FILTER_HZ as f32,
                );
                row.slider_action_sized(ui_key!("daw_sc_flt_hz_slider"), slider, 150.0, |val| {
                    SidechainRoutingAction::SetFilterCutoffHz(f64::from(val))
                });
                row.badge(
                    ui_key!("daw_sc_flt_hz_val"),
                    BadgeDesc::label(format!("{:.0} Hz", state.draft_filter.cutoff_hz)),
                );
            });

            let add_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ADD_ROUTE)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_ADD_ROUTE);
            card.button_action(
                ui_key!("daw_sc_add_route_btn"),
                add_btn,
                SidechainRoutingAction::AddCurrentRoute,
            );

            card.divider(ui_key!("daw_sc_routes_div"), DividerDesc::rule());

            for route in state.graph.routes().values().take(3) {
                let src_name = state.node_display_name(route.source);
                let dst_name = state.node_display_name(route.target);
                let rid = route.id;
                card.row(ui_key!("daw_sc_active_route") ^ rid, |r| {
                    r.text(
                        ui_key!("daw_sc_route_txt") ^ rid,
                        format!("{src_name} → {dst_name}"),
                        TextStyle::sized(11.5),
                    );
                    let en_btn = ButtonDesc::toggle_button(
                        if route.enabled {
                            COPY_BTN_ROUTE_ENABLED
                        } else {
                            COPY_BTN_ROUTE_BYPASSED
                        },
                        route.enabled,
                    )
                    .compact()
                    .with_accessible_name(format!("切换路由 {src_name} 到 {dst_name} 开关"));
                    r.button_action(
                        ui_key!("daw_sc_route_en") ^ rid,
                        en_btn,
                        SidechainRoutingAction::ToggleRouteEnabled(rid),
                    );
                    let listen_btn = ButtonDesc::toggle_button(
                        if route.key_listen {
                            COPY_BTN_KEY_LISTEN_ON
                        } else {
                            COPY_BTN_KEY_LISTEN_OFF
                        },
                        route.key_listen,
                    )
                    .compact()
                    .with_accessible_name(format!("监听侧链源 {src_name}"));
                    r.button_action(
                        ui_key!("daw_sc_route_listen") ^ rid,
                        listen_btn,
                        SidechainRoutingAction::ToggleKeyListen(rid),
                    );
                    let del_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REMOVE_ROUTE)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("移除路由 {src_name} 到 {dst_name}"));
                    r.button_action(
                        ui_key!("daw_sc_route_del") ^ rid,
                        del_btn,
                        SidechainRoutingAction::RemoveRoute(rid),
                    );
                });
            }
        });
    });
}

fn build_scope_column(
    state: &SidechainRoutingViewState,
    canvas_w: f32,
    filter_h: f32,
    scope_h: f32,
    upper: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.2)
        .height(Dim::percent(100.0))
        .gap(6.0);

    upper.container(ui_key!("daw_sc_scope_col"), col_desc, |col| {
        col.card(ui_key!("daw_sc_scope_card"), CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_sc_scope_heading"),
                COPY_SCOPE_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            card.divider(ui_key!("daw_sc_scope_div"), DividerDesc::rule());

            card.row(ui_key!("daw_sc_filter_hdr"), |row| {
                row.text(
                    ui_key!("daw_sc_filter_title"),
                    COPY_FILTER_CURVE_TITLE,
                    TextStyle::sized(11.5),
                );
                row.badge(
                    ui_key!("daw_sc_filter_summary"),
                    BadgeDesc::label(format!(
                        "{} · {:.0} Hz",
                        state.draft_filter.mode.label_zh(),
                        state.draft_filter.cutoff_hz
                    )),
                );
            });

            let filter_cmds = build_sidechain_filter_curve_commands(
                state.draft_filter,
                state.sample_rate_hz,
                state.theme,
                Vec2::new(canvas_w, filter_h),
            );
            card.canvas_draw_list(
                KEY_FILTER_CURVE_CANVAS,
                Some(Vec2::new(canvas_w, filter_h)),
                filter_cmds,
            );
            card.declare_semantic(
                KEY_FILTER_CURVE_CANVAS,
                Role::Canvas,
                COPY_ACC_FILTER_CANVAS,
            );

            card.row(ui_key!("daw_sc_duck_hdr"), |row| {
                row.text(
                    ui_key!("daw_sc_duck_title"),
                    COPY_DUCKING_SCOPE_TITLE,
                    TextStyle::sized(11.5),
                );
                row.badge(
                    ui_key!("daw_sc_instant_gr"),
                    BadgeDesc::label(format!(
                        "{} -{:.1} dB",
                        COPY_LABEL_INSTANT_GR,
                        state.telemetry.last_gain_reduction_db()
                    )),
                );
                row.badge(
                    ui_key!("daw_sc_peak_gr"),
                    BadgeDesc::label(format!(
                        "{} -{:.1} dB",
                        COPY_LABEL_PEAK_GR,
                        state.telemetry.peak_gain_reduction_db()
                    )),
                );
                let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_PEAK)
                    .with_variant(ButtonVariant::Secondary)
                    .compact()
                    .with_accessible_name(COPY_BTN_RESET_PEAK);
                row.button_action(
                    ui_key!("daw_sc_reset_peak_btn"),
                    reset_btn,
                    SidechainRoutingAction::ResetDuckingPeak,
                );
            });

            let duck_cmds = build_ducking_scope_commands(
                &state.telemetry,
                state.theme,
                Vec2::new(canvas_w, scope_h),
            );
            card.canvas_draw_list(
                KEY_DUCKING_SCOPE_CANVAS,
                Some(Vec2::new(canvas_w, scope_h)),
                duck_cmds,
            );
            card.declare_semantic(
                KEY_DUCKING_SCOPE_CANVAS,
                Role::Canvas,
                COPY_ACC_DUCKING_CANVAS,
            );

            card.row(ui_key!("daw_sc_phase_row"), |row| {
                row.text(
                    ui_key!("daw_sc_phase_lbl"),
                    COPY_LABEL_PHASE_CHECK,
                    TextStyle::sized(11.5),
                );
                row.badge(
                    ui_key!("daw_sc_phase_status"),
                    BadgeDesc::label(state.phase_report.status.label_zh()),
                );
                row.badge(
                    ui_key!("daw_sc_phase_corr"),
                    BadgeDesc::label(format!("相关度 {:+.2}", state.phase_report.correlation)),
                );
            });
        });
    });
}

fn build_parallel_wizard_column(state: &SidechainRoutingViewState, upper: &mut ViewBuilder<'_>) {
    let audibility = state.parallel_audibility();
    let col_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .gap(6.0);

    upper.container(ui_key!("daw_sc_wizard_col"), col_desc, |col| {
        col.card(KEY_PARALLEL_WIZARD_CARD, CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_sc_wizard_heading"),
                COPY_WIZARD_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            card.text(
                ui_key!("daw_sc_wizard_sub"),
                COPY_WIZARD_SUBTITLE,
                TextStyle::sized(11.0),
            );
            card.divider(ui_key!("daw_sc_wiz_div1"), DividerDesc::rule());

            for (idx, &preset) in ParallelBusPresetKind::ALL.iter().enumerate() {
                let default_tracks = match preset {
                    ParallelBusPresetKind::DrumParallelCompression => {
                        state.tracks.iter().take(2).map(|t| t.id).collect()
                    }
                    ParallelBusPresetKind::VocalParallelExcitement => state
                        .tracks
                        .get(3)
                        .or_else(|| state.tracks.first())
                        .map(|t| vec![t.id])
                        .unwrap_or_default(),
                    ParallelBusPresetKind::BassHighFreqDrive => state
                        .tracks
                        .get(2)
                        .or_else(|| state.tracks.first())
                        .map(|t| vec![t.id])
                        .unwrap_or_default(),
                };
                let btn = ButtonDesc::new(Rect::ZERO, preset.label_zh())
                    .with_variant(ButtonVariant::Secondary)
                    .compact()
                    .with_accessible_name(format!("一键创建{}", preset.label_zh()));
                card.button_action(
                    ui_key!("daw_sc_preset_btn") ^ (idx as u64 + 1),
                    btn,
                    SidechainRoutingAction::ApplyParallelPreset {
                        preset,
                        source_tracks: default_tracks,
                    },
                );
            }

            card.divider(ui_key!("daw_sc_wiz_div2"), DividerDesc::rule());

            for bus in state.graph.parallel_buses().values().take(3) {
                let bid = bus.bus_id;
                let audible = audibility.bus_audible.get(&bid).copied().unwrap_or(true);
                let item_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
                    .gap(4.0);
                card.container(
                    ui_key!("daw_sc_pbus_item") ^ bid.get(),
                    item_desc,
                    |box_v| {
                        box_v.row(ui_key!("daw_sc_pbus_hdr") ^ bid.get(), |hdr| {
                            hdr.text(
                                ui_key!("daw_sc_pbus_name") ^ bid.get(),
                                bus.name.clone(),
                                TextStyle::sized(12.0),
                            );
                            hdr.badge(
                                ui_key!("daw_sc_pbus_aud") ^ bid.get(),
                                BadgeDesc::label(if audible {
                                    COPY_LABEL_AUDIBLE
                                } else {
                                    COPY_LABEL_SILENT
                                }),
                            );
                        });

                        box_v.row(ui_key!("daw_sc_pbus_ctrl") ^ bid.get(), |ctrl| {
                            let slider = SliderDesc::new(
                                Rect::ZERO,
                                COPY_LABEL_DRY_WET,
                                (bus.dry_wet_mix * 100.0) as f32,
                                0.0,
                                100.0,
                            );
                            ctrl.slider_action_sized(
                                ui_key!("daw_sc_pbus_mix") ^ bid.get(),
                                slider,
                                120.0,
                                move |pct| SidechainRoutingAction::SetParallelDryWet {
                                    bus_id: bid,
                                    dry_wet: f64::from(pct) / 100.0,
                                },
                            );
                            let ss_btn = ButtonDesc::toggle_button(
                                if bus.solo_safe {
                                    COPY_LABEL_SOLO_SAFE_ON
                                } else {
                                    COPY_LABEL_SOLO_SAFE_OFF
                                },
                                bus.solo_safe,
                            )
                            .compact()
                            .with_accessible_name(format!("切换 {} 独奏保护", bus.name));
                            ctrl.button_action(
                                ui_key!("daw_sc_pbus_ss") ^ bid.get(),
                                ss_btn,
                                SidechainRoutingAction::ToggleParallelSoloSafe(bid),
                            );
                            let inv_btn = ButtonDesc::toggle_button(
                                if bus.phase_invert {
                                    COPY_LABEL_PHASE_INVERT_ON
                                } else {
                                    COPY_LABEL_PHASE_INVERT_OFF
                                },
                                bus.phase_invert,
                            )
                            .compact()
                            .with_accessible_name(format!("切换 {} 反相校正", bus.name));
                            ctrl.button_action(
                                ui_key!("daw_sc_pbus_inv") ^ bid.get(),
                                inv_btn,
                                SidechainRoutingAction::ToggleParallelPhaseInvert(bid),
                            );
                        });
                    },
                );
            }

            card.declare_semantic(
                KEY_PARALLEL_WIZARD_CARD,
                Role::Group,
                COPY_ACC_WIZARD_REGION,
            );
        });
    });
}

fn build_routing_matrix_section(state: &SidechainRoutingViewState, root: &mut ViewBuilder<'_>) {
    root.card(KEY_ROUTING_MATRIX_CARD, CardDesc::default(), |card| {
        card.text(
            ui_key!("daw_sc_matrix_heading"),
            COPY_MATRIX_SECTION_TITLE,
            TextStyle::sized(13.0),
        );
        card.divider(ui_key!("daw_sc_matrix_div"), DividerDesc::rule());

        let targets: Vec<(SidechainNodeId, String)> = state
            .tracks
            .iter()
            .take(4)
            .map(|t| (SidechainNodeId::Track(t.id), t.name.clone()))
            .chain(
                state
                    .buses
                    .iter()
                    .take(2)
                    .map(|b| (SidechainNodeId::Bus(b.id), b.name.clone())),
            )
            .collect();

        card.row(ui_key!("daw_sc_matrix_col_hdr"), |hdr| {
            hdr.text(
                ui_key!("daw_sc_matrix_corner"),
                "源轨 \\ 目标",
                TextStyle::sized(11.0),
            );
            for (col_idx, (_, label)) in targets.iter().enumerate() {
                hdr.badge(
                    ui_key!("daw_sc_matrix_th") ^ (col_idx as u64 + 1),
                    BadgeDesc::label(label.clone()),
                );
            }
        });

        for (row_idx, track) in state.tracks.iter().take(4).enumerate() {
            let source = SidechainNodeId::Track(track.id);
            card.row(ui_key!("daw_sc_matrix_row") ^ (row_idx as u64 + 1), |row| {
                let solo_active = state.soloed_tracks.contains(&track.id);
                let solo_btn =
                    ButtonDesc::toggle_button(format!("{} 独奏", track.name), solo_active)
                        .compact()
                        .with_accessible_name(format!("切换 {} 独奏状态", track.name));
                row.button_action(
                    ui_key!("daw_sc_matrix_solo") ^ track.id.get(),
                    solo_btn,
                    SidechainRoutingAction::ToggleTrackSolo(track.id),
                );

                for (col_idx, (target, target_label)) in targets.iter().enumerate() {
                    let cell_seed = ((row_idx as u64 + 1) << 8) ^ (col_idx as u64 + 1);
                    let is_self = source == *target;
                    let is_connected = state
                        .graph
                        .routes()
                        .values()
                        .any(|r| r.source == source && r.target == *target)
                        || match *target {
                            SidechainNodeId::Bus(bid) => state
                                .graph
                                .parallel_bus(bid)
                                .is_some_and(|b| b.source_tracks.contains(&track.id)),
                            SidechainNodeId::Track(_) => false,
                        };
                    let label = if is_self {
                        COPY_MATRIX_CELL_SELF
                    } else if is_connected {
                        COPY_MATRIX_CELL_ACTIVE
                    } else {
                        COPY_MATRIX_CELL_INACTIVE
                    };
                    let btn = ButtonDesc::toggle_button(label, is_connected)
                        .compact()
                        .with_accessible_name(format!(
                            "切换 {} 到 {} 的侧链路由",
                            track.name, target_label
                        ));
                    row.button_action(
                        ui_key!("daw_sc_matrix_cell") ^ cell_seed,
                        btn,
                        SidechainRoutingAction::ToggleMatrixCell {
                            source,
                            target: *target,
                        },
                    );
                }
            });
        }

        card.declare_semantic(KEY_ROUTING_MATRIX_CARD, Role::Group, COPY_ACC_MATRIX_REGION);
    });
}

pub struct SidechainRoutingHarnessApp {
    pub state: SidechainRoutingViewState,
    pub viewport: Vec2,
}

impl SidechainRoutingHarnessApp {
    pub fn populated(theme: unbound_ui::theme::ThemeKind, width: f32, height: f32) -> Self {
        Self {
            state: SidechainRoutingViewState::demo_populated(theme),
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for SidechainRoutingHarnessApp {
    type State = SidechainRoutingViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<SidechainRoutingAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_sidechain_routing_workbench(state, self.viewport, builder);
    }
}
