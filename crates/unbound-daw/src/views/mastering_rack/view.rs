use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mastering_rack::copy::{
    COPY_ACC_EQ_CANVAS, COPY_ACC_PANEL_ROOT, COPY_ACC_RESET_ALL_MACROS, COPY_EQ_BAND_OFF,
    COPY_EQ_BAND_ON, COPY_EQ_DYN_THRESHOLD, COPY_EQ_FREQ, COPY_EQ_MAX_RANGE, COPY_EQ_PREVIEW_LABEL,
    COPY_EQ_Q, COPY_EQ_STATIC_GAIN, COPY_MACRO_NO_BINDINGS, COPY_MACRO_RESET_ALL,
    COPY_MACRO_RESET_ONE, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PRESET_ACTIVE,
    COPY_PRESET_APPLY, COPY_SC_ATTACK, COPY_SC_KNEE, COPY_SC_MIX, COPY_SC_RATIO, COPY_SC_RELEASE,
    COPY_SC_THRESHOLD, COPY_SECTION_DYNAMIC_EQ, COPY_SECTION_MACROS, COPY_SECTION_PRESETS,
    COPY_SECTION_SIDECHAIN, COPY_SIDECHAIN_CLEAR, COPY_SIDECHAIN_NONE,
    COPY_SIDECHAIN_SELF_DISABLED, COPY_SIDECHAIN_SELF_HINT, COPY_SIDECHAIN_SOURCE_LABEL,
    COPY_THEME_DARK, COPY_THEME_LIGHT, format_db, format_freq_hz, format_macro_slot_header,
    format_macro_value, format_ms, format_percent_norm, format_q, format_ratio,
    format_safety_limit, format_target_lufs, format_true_peak_ceiling,
};
use crate::views::mastering_rack::state::{MasteringRackViewState, preset_profile};
use crate::views::mastering_rack::types::{
    DynamicEqBandViewState, KEY_MASTERING_EQ_CANVAS, KEY_MASTERING_EQ_PANEL,
    KEY_MASTERING_EQ_TOGGLE_BTN, KEY_MASTERING_HEADER, KEY_MASTERING_MACRO_GRID,
    KEY_MASTERING_MACRO_RESET_ALL_BTN, KEY_MASTERING_MACRO_SECTION, KEY_MASTERING_MIDDLE_ROW,
    KEY_MASTERING_PRESET_ROW, KEY_MASTERING_ROOT, KEY_MASTERING_SC_CLEAR_BTN,
    KEY_MASTERING_SIDECHAIN_PANEL, KEY_MASTERING_STATUS, MacroSlotViewState, MasteringPresetKind,
    MasteringRackAction, evaluate_macro_curve, indexed_key, mastering_key,
};
use crate::views::tracks::is_dark_theme;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasteringRackViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub eq_canvas_size: Vec2,
    pub macro_cols: usize,
}

impl MasteringRackViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = width_logical.max(640.0);
        let h = height_logical.max(480.0);
        let compact = w < 1100.0 || h < 700.0;
        let eq_canvas_w = ((w - 48.0) * 0.48 - 24.0).clamp(260.0, 560.0);
        let eq_canvas_h = if compact { 82.0 } else { 104.0 };
        let macro_cols = if w < 960.0 { 2 } else { 4 };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            eq_canvas_size: Vec2::new(eq_canvas_w, eq_canvas_h),
            macro_cols,
        }
    }
}

pub fn build_dynamic_eq_canvas_commands(
    state: &MasteringRackViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let is_dark = is_dark_theme(state.theme);
    let bg = if is_dark {
        Draw2dColor::Rgba([20, 24, 34, 255])
    } else {
        Draw2dColor::Rgba([244, 246, 250, 255])
    };
    let grid = if is_dark {
        Draw2dColor::Rgba([46, 54, 72, 255])
    } else {
        Draw2dColor::Rgba([212, 218, 228, 255])
    };
    let axis = if is_dark {
        Draw2dColor::Rgba([88, 102, 128, 255])
    } else {
        Draw2dColor::Rgba([148, 160, 178, 255])
    };

    let mut cmds = Vec::with_capacity(48);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: grid,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = canvas_h * 0.5;
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = canvas_h * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(0.0, y),
            end: Vec2::new(canvas_w, y),
            color: if (frac - 0.5).abs() < 0.01 {
                axis
            } else {
                grid
            },
            width: 1.0,
            opacity: 0.75,
        });
    }

    for freq in [100.0_f64, 500.0, 1000.0, 5000.0, 10_000.0] {
        let x = freq_to_x(freq, canvas_w);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, 0.0),
            end: Vec2::new(x, canvas_h),
            color: grid,
            width: 1.0,
            opacity: 0.65,
        });
    }

    for band in &state.eq_bands {
        let x = freq_to_x(band.frequency_hz, canvas_w);
        let gain_offset = (band.static_gain_db / 18.0).clamp(-1.0, 1.0) as f32;
        let dyn_offset = (band.max_dynamic_range_db / 18.0).clamp(-1.0, 1.0) as f32;
        let center_y = (mid_y - gain_offset * (canvas_h * 0.36)).clamp(8.0, canvas_h - 8.0);
        let dyn_y = (center_y - dyn_offset * (canvas_h * 0.25)).clamp(8.0, canvas_h - 8.0);
        let is_selected = band.id == state.selected_eq_band_id;
        let node_color = if !band.enabled {
            Draw2dColor::Rgba([120, 128, 140, 200])
        } else if is_selected {
            Draw2dColor::Rgba([56, 189, 248, 255])
        } else {
            Draw2dColor::Rgba([99, 102, 241, 235])
        };

        let bar_top = center_y.min(dyn_y);
        let bar_h = (center_y - dyn_y).abs().max(2.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x - 3.0, bar_top, 6.0, bar_h),
            fill: node_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if band.enabled { 0.35 } else { 0.14 },
        });

        let dot_size = if is_selected { 10.0 } else { 7.0 };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                x - dot_size * 0.5,
                center_y - dot_size * 0.5,
                dot_size,
                dot_size,
            ),
            fill: node_color,
            stroke: if is_dark {
                Draw2dColor::Rgba([255, 255, 255, 220])
            } else {
                Draw2dColor::Rgba([15, 23, 42, 220])
            },
            stroke_width: if is_selected { 1.5 } else { 0.8 },
            opacity: 1.0,
        });
    }

    cmds
}

fn freq_to_x(freq_hz: f64, width: f32) -> f32 {
    let min_log = 20.0_f64.log10();
    let max_log = 20_000.0_f64.log10();
    let clamped = freq_hz.clamp(20.0, 20_000.0).log10();
    let norm = ((clamped - min_log) / (max_log - min_log)).clamp(0.0, 1.0) as f32;
    8.0 + norm * (width - 16.0).max(1.0)
}

pub fn build_mastering_rack_view(
    state: &MasteringRackViewState,
    metrics: MasteringRackViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .padding(Edges::all(if metrics.compact { 8.0 } else { 12.0 }))
        .gap(if metrics.compact { 8.0 } else { 10.0 })
        .fill(Token::SURFACE_SUNKEN.raw());

    root.container(KEY_MASTERING_ROOT, root_desc, |panel| {
        build_header(state, metrics, panel);
        build_preset_row(state, metrics, panel);
        build_middle_row(state, metrics, panel);
        build_macro_section(state, metrics, panel);
    });
    root.declare_semantic(KEY_MASTERING_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
}

fn build_header(
    state: &MasteringRackViewState,
    metrics: MasteringRackViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(10.0, 8.0))
        .gap(10.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_MASTERING_HEADER, header_desc, |header| {
        let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
        header.container(
            mastering_key("daw_mastering_header_titles"),
            title_col,
            |col| {
                col.text(
                    mastering_key("daw_mastering_title"),
                    COPY_PANEL_TITLE,
                    TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
                );
                col.text(
                    mastering_key("daw_mastering_subtitle"),
                    COPY_PANEL_SUBTITLE,
                    TextStyle::sized(11.0),
                );
            },
        );

        let pills_row = RawNodeDesc::container().row().gap(6.0);
        header.container(
            mastering_key("daw_mastering_header_pills"),
            pills_row,
            |pills| {
                pills.badge(
                    mastering_key("daw_mastering_lufs_badge"),
                    BadgeDesc::label(format_target_lufs(state.target_lufs)),
                );
                pills.badge(
                    mastering_key("daw_mastering_tp_badge"),
                    BadgeDesc::label(format_true_peak_ceiling(state.true_peak_ceiling_dbtp)),
                );
                pills.badge(
                    mastering_key("daw_mastering_safety_badge"),
                    BadgeDesc::label(format_safety_limit(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP)),
                );
                pills.badge(
                    mastering_key("daw_mastering_theme_badge"),
                    BadgeDesc::label(if is_dark_theme(state.theme) {
                        COPY_THEME_DARK
                    } else {
                        COPY_THEME_LIGHT
                    }),
                );
            },
        );
    });

    let status_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(8.0, 4.0))
        .fill(Token::SURFACE.raw());
    root.container(KEY_MASTERING_STATUS, status_desc, |bar| {
        bar.text(
            mastering_key("daw_mastering_status_text"),
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });
}

fn build_preset_row(
    state: &MasteringRackViewState,
    metrics: MasteringRackViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let section_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(6.0);

    root.container(KEY_MASTERING_PRESET_ROW, section_desc, |sec| {
        sec.text(
            mastering_key("daw_mastering_presets_title"),
            COPY_SECTION_PRESETS,
            TextStyle::sized(12.5),
        );

        let cards_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.compact { 6.0 } else { 8.0 });

        sec.container(
            mastering_key("daw_mastering_preset_cards"),
            cards_row,
            |row| {
                for kind in MasteringPresetKind::ALL {
                    let profile = preset_profile(kind);
                    let active = state.active_preset == kind;
                    let card_desc = RawNodeDesc::container()
                        .column()
                        .flex_grow(1.0)
                        .padding(Edges::all(8.0))
                        .gap(4.0)
                        .fill(Token::SURFACE.raw());
                    let card_key = indexed_key("daw_mastering_preset_card", kind.index());
                    row.container(card_key, card_desc, |card| {
                        let top = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        card.container(
                            indexed_key("daw_mastering_preset_top", kind.index()),
                            top,
                            |head| {
                                head.text(
                                    indexed_key("daw_mastering_preset_name", kind.index()),
                                    kind.title(),
                                    TextStyle::sized(12.5),
                                );
                                if active {
                                    head.badge(
                                        indexed_key(
                                            "daw_mastering_preset_active_badge",
                                            kind.index(),
                                        ),
                                        BadgeDesc::label(COPY_PRESET_ACTIVE),
                                    );
                                }
                            },
                        );
                        card.text(
                            indexed_key("daw_mastering_preset_desc", kind.index()),
                            kind.description(),
                            TextStyle::sized(10.5),
                        );
                        card.text(
                            indexed_key("daw_mastering_preset_metrics", kind.index()),
                            format!(
                                "{} · {}",
                                format_target_lufs(profile.target_lufs),
                                format_true_peak_ceiling(profile.true_peak_ceiling_dbtp)
                            ),
                            TextStyle::sized(10.5),
                        );
                        let btn_key = indexed_key("daw_mastering_preset_btn", kind.index());
                        card.button_action(
                            btn_key,
                            ButtonDesc::new(
                                Rect::ZERO,
                                if active {
                                    COPY_PRESET_ACTIVE
                                } else {
                                    COPY_PRESET_APPLY
                                },
                            )
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact(),
                            MasteringRackAction::SelectPreset(kind),
                        );
                    });
                }
            },
        );
    });
}

fn build_middle_row(
    state: &MasteringRackViewState,
    metrics: MasteringRackViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = if metrics.compact {
        RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(8.0)
    } else {
        RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(10.0)
    };

    root.container(KEY_MASTERING_MIDDLE_ROW, row_desc, |row| {
        build_sidechain_panel(state, row);
        build_dynamic_eq_panel(state, metrics, row);
    });
}

fn build_sidechain_panel(state: &MasteringRackViewState, root: &mut ViewBuilder<'_>) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .padding(Edges::all(8.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_MASTERING_SIDECHAIN_PANEL, panel_desc, |panel| {
        let head = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(mastering_key("daw_mastering_sc_head"), head, |h| {
            h.text(
                mastering_key("daw_mastering_sc_title"),
                COPY_SECTION_SIDECHAIN,
                TextStyle::sized(12.5),
            );
            h.button_action(
                KEY_MASTERING_SC_CLEAR_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_SIDECHAIN_CLEAR)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                MasteringRackAction::ClearSidechainSource,
            );
        });

        let active_label = state
            .selected_sidechain_source()
            .map_or(COPY_SIDECHAIN_NONE.to_string(), |s| {
                format!("{} · {}", s.kind.label(), s.label)
            });
        panel.text(
            mastering_key("daw_mastering_sc_current"),
            format!("{COPY_SIDECHAIN_SOURCE_LABEL}：{active_label}"),
            TextStyle::sized(11.0),
        );

        let src_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(mastering_key("daw_mastering_sc_sources"), src_row, |row| {
            for src in &state.sidechain_sources {
                let is_selected = state.sidechain.source_id == Some(src.id);
                let label = if src.is_self {
                    format!("{}（{COPY_SIDECHAIN_SELF_DISABLED}）", src.label)
                } else {
                    format!("{}·{}", src.kind.label(), src.label)
                };
                let btn_desc = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if is_selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact();
                row.button_action(
                    indexed_key("daw_mastering_sc_src_btn", src.id),
                    btn_desc,
                    MasteringRackAction::SelectSidechainSource(src.id),
                );
            }
        });

        panel.text(
            mastering_key("daw_mastering_sc_self_hint"),
            COPY_SIDECHAIN_SELF_HINT,
            TextStyle::sized(10.0),
        );

        build_step_control_row(
            panel,
            "sc_thresh",
            COPY_SC_THRESHOLD,
            format_db(state.sidechain.threshold_db),
            MasteringRackAction::SetSidechainThreshold(state.sidechain.threshold_db - 1.0),
            MasteringRackAction::SetSidechainThreshold(state.sidechain.threshold_db + 1.0),
        );
        build_step_control_row(
            panel,
            "sc_ratio",
            COPY_SC_RATIO,
            format_ratio(state.sidechain.ratio),
            MasteringRackAction::SetSidechainRatio(state.sidechain.ratio - 0.5),
            MasteringRackAction::SetSidechainRatio(state.sidechain.ratio + 0.5),
        );
        build_step_control_row(
            panel,
            "sc_attack",
            COPY_SC_ATTACK,
            format_ms(state.sidechain.attack_ms),
            MasteringRackAction::SetSidechainAttack(state.sidechain.attack_ms - 2.0),
            MasteringRackAction::SetSidechainAttack(state.sidechain.attack_ms + 2.0),
        );
        build_step_control_row(
            panel,
            "sc_release",
            COPY_SC_RELEASE,
            format_ms(state.sidechain.release_ms),
            MasteringRackAction::SetSidechainRelease(state.sidechain.release_ms - 10.0),
            MasteringRackAction::SetSidechainRelease(state.sidechain.release_ms + 10.0),
        );
        build_step_control_row(
            panel,
            "sc_knee",
            COPY_SC_KNEE,
            format_db(state.sidechain.knee_db),
            MasteringRackAction::SetSidechainKnee(state.sidechain.knee_db - 1.0),
            MasteringRackAction::SetSidechainKnee(state.sidechain.knee_db + 1.0),
        );
        build_step_control_row(
            panel,
            "sc_mix",
            COPY_SC_MIX,
            format_percent_norm(state.sidechain.mix),
            MasteringRackAction::SetSidechainMix(state.sidechain.mix - 0.05),
            MasteringRackAction::SetSidechainMix(state.sidechain.mix + 0.05),
        );
    });
}

fn build_dynamic_eq_panel(
    state: &MasteringRackViewState,
    metrics: MasteringRackViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .padding(Edges::all(8.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_MASTERING_EQ_PANEL, panel_desc, |panel| {
        panel.text(
            mastering_key("daw_mastering_eq_title"),
            COPY_SECTION_DYNAMIC_EQ,
            TextStyle::sized(12.5),
        );

        let tabs_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(mastering_key("daw_mastering_eq_tabs"), tabs_row, |tabs| {
            for band in &state.eq_bands {
                let is_selected = band.id == state.selected_eq_band_id;
                let status = if band.enabled { "" } else { "（旁通）" };
                tabs.button_action(
                    indexed_key("daw_mastering_eq_tab", u64::from(band.id)),
                    ButtonDesc::new(
                        Rect::ZERO,
                        format!("{}·{}{}", band.kind.label(), band.label, status),
                    )
                    .with_variant(if is_selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact(),
                    MasteringRackAction::SelectEqBand(band.id),
                );
            }
        });

        panel.text(
            mastering_key("daw_mastering_eq_preview_label"),
            COPY_EQ_PREVIEW_LABEL,
            TextStyle::sized(10.0),
        );
        let cmds = build_dynamic_eq_canvas_commands(
            state,
            metrics.eq_canvas_size.x,
            metrics.eq_canvas_size.y,
        );
        panel.canvas_draw_list(KEY_MASTERING_EQ_CANVAS, Some(metrics.eq_canvas_size), cmds);
        panel.declare_semantic(KEY_MASTERING_EQ_CANVAS, Role::Canvas, COPY_ACC_EQ_CANVAS);

        if let Some(band) = state.selected_eq_band() {
            build_eq_band_controls(band, panel);
        }
    });
}

fn build_eq_band_controls(band: &DynamicEqBandViewState, panel: &mut ViewBuilder<'_>) {
    let toggle_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    panel.container(
        mastering_key("daw_mastering_eq_toggle_row"),
        toggle_row,
        |row| {
            row.text(
                mastering_key("daw_mastering_eq_selected_name"),
                format!("{} · {}", band.kind.label(), band.label),
                TextStyle::sized(11.0),
            );
            row.button_action(
                KEY_MASTERING_EQ_TOGGLE_BTN,
                ButtonDesc::new(
                    Rect::ZERO,
                    if band.enabled {
                        COPY_EQ_BAND_ON
                    } else {
                        COPY_EQ_BAND_OFF
                    },
                )
                .with_variant(if band.enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
                MasteringRackAction::ToggleEqBand(band.id),
            );
        },
    );

    build_step_control_row(
        panel,
        "eq_freq",
        COPY_EQ_FREQ,
        format_freq_hz(band.frequency_hz),
        MasteringRackAction::SetEqBandFrequency {
            band_id: band.id,
            frequency_hz: (band.frequency_hz * 0.9).max(20.0),
        },
        MasteringRackAction::SetEqBandFrequency {
            band_id: band.id,
            frequency_hz: (band.frequency_hz * 1.1).min(20_000.0),
        },
    );
    build_step_control_row(
        panel,
        "eq_q",
        COPY_EQ_Q,
        format_q(band.q),
        MasteringRackAction::SetEqBandQ {
            band_id: band.id,
            q: band.q - 0.1,
        },
        MasteringRackAction::SetEqBandQ {
            band_id: band.id,
            q: band.q + 0.1,
        },
    );
    build_step_control_row(
        panel,
        "eq_gain",
        COPY_EQ_STATIC_GAIN,
        format_db(band.static_gain_db),
        MasteringRackAction::SetEqBandStaticGain {
            band_id: band.id,
            static_gain_db: band.static_gain_db - 0.5,
        },
        MasteringRackAction::SetEqBandStaticGain {
            band_id: band.id,
            static_gain_db: band.static_gain_db + 0.5,
        },
    );
    build_step_control_row(
        panel,
        "eq_dyn_thresh",
        COPY_EQ_DYN_THRESHOLD,
        format_db(band.dynamic_threshold_db),
        MasteringRackAction::SetEqBandDynamicThreshold {
            band_id: band.id,
            threshold_db: band.dynamic_threshold_db - 1.0,
        },
        MasteringRackAction::SetEqBandDynamicThreshold {
            band_id: band.id,
            threshold_db: band.dynamic_threshold_db + 1.0,
        },
    );
    build_step_control_row(
        panel,
        "eq_max_range",
        COPY_EQ_MAX_RANGE,
        format_db(band.max_dynamic_range_db),
        MasteringRackAction::SetEqBandMaxRange {
            band_id: band.id,
            max_range_db: band.max_dynamic_range_db - 0.5,
        },
        MasteringRackAction::SetEqBandMaxRange {
            band_id: band.id,
            max_range_db: band.max_dynamic_range_db + 0.5,
        },
    );
}

fn build_step_control_row(
    parent: &mut ViewBuilder<'_>,
    id: &str,
    label: &str,
    value_text: String,
    dec_action: MasteringRackAction,
    inc_action: MasteringRackAction,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    parent.container(mastering_key(id), row_desc, |row| {
        row.text(
            indexed_key(id, 1),
            format!("{label}：{value_text}"),
            TextStyle::sized(10.5),
        );
        row.button_action(
            indexed_key(id, 2),
            ButtonDesc::new(Rect::ZERO, "−")
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            dec_action,
        );
        row.button_action(
            indexed_key(id, 3),
            ButtonDesc::new(Rect::ZERO, "+")
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            inc_action,
        );
    });
}

fn build_macro_section(
    state: &MasteringRackViewState,
    metrics: MasteringRackViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let section_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(6.0);

    root.container(KEY_MASTERING_MACRO_SECTION, section_desc, |sec| {
        let head = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        sec.container(mastering_key("daw_mastering_macro_head"), head, |h| {
            h.text(
                mastering_key("daw_mastering_macro_title"),
                COPY_SECTION_MACROS,
                TextStyle::sized(12.5),
            );
            h.button_action(
                KEY_MASTERING_MACRO_RESET_ALL_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_MACRO_RESET_ALL)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                MasteringRackAction::ResetAllMacros,
            );
            h.declare_semantic(
                KEY_MASTERING_MACRO_RESET_ALL_BTN,
                Role::Button,
                COPY_ACC_RESET_ALL_MACROS,
            );
        });

        let grid_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(6.0);

        sec.container(KEY_MASTERING_MACRO_GRID, grid_desc, |grid| {
            let cols = metrics.macro_cols.max(1);
            for (row_idx, chunk) in state.macros.chunks(cols).enumerate() {
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(6.0);
                grid.container(
                    indexed_key("daw_mastering_macro_row", row_idx as u64),
                    row_desc,
                    |row| {
                        for slot in chunk {
                            build_macro_card(slot, row);
                        }
                    },
                );
            }
        });
    });
}

fn build_macro_card(slot: &MacroSlotViewState, row: &mut ViewBuilder<'_>) {
    let idx = u64::from(slot.index);
    let card_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .padding(Edges::all(8.0))
        .gap(4.0)
        .fill(Token::SURFACE.raw());

    row.container(
        indexed_key("daw_mastering_macro_card", idx),
        card_desc,
        |card| {
            let header_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(4.0);
            card.container(
                indexed_key("daw_mastering_macro_card_head", idx),
                header_row,
                |head| {
                    head.text(
                        indexed_key("daw_mastering_macro_name", idx),
                        format_macro_slot_header(slot.index, &slot.name),
                        TextStyle::sized(11.0),
                    );
                    head.badge(
                        indexed_key("daw_mastering_macro_val", idx),
                        BadgeDesc::label(format_percent_norm(slot.value)),
                    );
                },
            );

            let controls_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(4.0);
            card.container(
                indexed_key("daw_mastering_macro_controls", idx),
                controls_row,
                |ctrl| {
                    ctrl.button_action(
                        indexed_key("daw_mastering_macro_dec", idx),
                        ButtonDesc::new(Rect::ZERO, "−")
                            .with_variant(ButtonVariant::Subtle)
                            .compact(),
                        MasteringRackAction::SetMacroValue {
                            slot_index: slot.index,
                            value: (slot.value - 0.1).clamp(0.0, 1.0),
                        },
                    );
                    ctrl.button_action(
                        indexed_key("daw_mastering_macro_inc", idx),
                        ButtonDesc::new(Rect::ZERO, "+")
                            .with_variant(ButtonVariant::Subtle)
                            .compact(),
                        MasteringRackAction::SetMacroValue {
                            slot_index: slot.index,
                            value: (slot.value + 0.1).clamp(0.0, 1.0),
                        },
                    );
                    ctrl.button_action(
                        indexed_key("daw_mastering_macro_reset", idx),
                        ButtonDesc::new(Rect::ZERO, COPY_MACRO_RESET_ONE)
                            .with_variant(ButtonVariant::Subtle)
                            .compact(),
                        MasteringRackAction::ResetMacroSlot(slot.index),
                    );
                },
            );

            if slot.bindings.is_empty() {
                card.text(
                    indexed_key("daw_mastering_macro_empty", idx),
                    COPY_MACRO_NO_BINDINGS,
                    TextStyle::sized(10.0),
                );
            } else {
                for (b_idx, binding) in slot.bindings.iter().enumerate() {
                    let mapped =
                        evaluate_macro_curve(slot.value, binding).unwrap_or(binding.min_value);
                    card.text(
                        indexed_key("daw_mastering_macro_binding", idx * 16 + b_idx as u64),
                        format!(
                            "[{}] {}",
                            binding.curve.label(),
                            format_macro_value(&binding.target_label, mapped)
                        ),
                        TextStyle::sized(10.0),
                    );
                }
            }
        },
    );
}
