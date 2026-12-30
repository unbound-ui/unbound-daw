use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::console_strip_ui::copy::{
    COPY_ACC_EQ_GR_CANVAS, COPY_ACC_KNOB_FILTER, COPY_ACC_KNOB_HF, COPY_ACC_KNOB_HMF,
    COPY_ACC_KNOB_LF, COPY_ACC_KNOB_LMF, COPY_ACC_KNOB_OUTPUT, COPY_ACC_KNOB_PREAMP,
    COPY_ACC_KNOB_RATIO, COPY_ACC_KNOB_SC_MIX, COPY_ACC_KNOB_THRESH, COPY_ACC_KNOB_TIME,
    COPY_ACC_ROOT, COPY_ACC_STRIP_CANVAS, COPY_BTN_BYPASS_OFF, COPY_BTN_BYPASS_ON,
    COPY_BTN_COPY_SLOT, COPY_BTN_DELTA_OFF, COPY_BTN_DELTA_ON, COPY_BTN_PHASE_INVERT,
    COPY_BTN_PHASE_NORMAL, COPY_BTN_SLOT_A, COPY_BTN_SLOT_B, COPY_BTN_SYMMETRY_OFF,
    COPY_BTN_SYMMETRY_ON, COPY_FLOW_DYN, COPY_FLOW_EQ, COPY_FLOW_FILTER, COPY_FLOW_OUTPUT,
    COPY_FLOW_PREAMP, COPY_KNOB_FILTER_TITLE, COPY_KNOB_OUT_TITLE, COPY_KNOB_PREAMP_TITLE,
    COPY_KNOB_RATIO_TITLE, COPY_KNOB_SC_MIX_TITLE, COPY_KNOB_THRESH_TITLE, COPY_KNOB_TIME_TITLE,
    COPY_LABEL_CALIBRATION, COPY_LABEL_IN_OUT, COPY_LABEL_SATURATION, COPY_SECTION_DYNAMICS,
    COPY_SECTION_EQ, COPY_SECTION_FILTER, COPY_SECTION_OUTPUT, COPY_SECTION_PREAMP,
    COPY_STUDIO_SUBTITLE, COPY_STUDIO_TITLE,
};
use crate::views::console_strip_ui::eq_gr_viewport::build_eq_gr_viewport_commands;
use crate::views::console_strip_ui::layered_knob::{
    KnobHitZone, LayeredKnobKind, LayeredKnobSpec, draw_layered_knob,
};
use crate::views::console_strip_ui::state::{
    CompareSlot, ConsoleCompMode, ConsoleKnobId, ConsoleSignalOrder, ConsoleStripAction,
    ConsoleStripViewState, ConsoleStripViewportMetrics, ConsoleTopologyKind, FetRatioStep,
    KEY_CONSOLE_BYPASS_BTN, KEY_CONSOLE_CALIB_BTN, KEY_CONSOLE_COMP_BTN_BASE,
    KEY_CONSOLE_COPY_SLOT_BTN, KEY_CONSOLE_DELTA_BTN, KEY_CONSOLE_EQ_GR_CANVAS,
    KEY_CONSOLE_ORDER_BTN, KEY_CONSOLE_PHASE_BTN, KEY_CONSOLE_ROOT, KEY_CONSOLE_SLOT_A_BTN,
    KEY_CONSOLE_SLOT_B_BTN, KEY_CONSOLE_STRIP_CANVAS, KEY_CONSOLE_SYMMETRY_BTN,
    KEY_CONSOLE_TOOLBAR_A, KEY_CONSOLE_TOOLBAR_B, KEY_CONSOLE_TOP_BAR, KEY_CONSOLE_TOPO_BTN_BASE,
    console_strip_key, indexed_console_key,
};
use crate::views::console_strip_ui::theme_bridge::ConsoleStripPalette;

const SATURATION_LED_SEGMENTS: usize = 8;

fn format_freq(freq_hz: f32) -> String {
    if freq_hz >= 1_000.0 {
        format!("{:.1} kHz", freq_hz / 1_000.0)
    } else {
        format!("{:.0} Hz", freq_hz)
    }
}

fn format_signed_db(db: f32) -> String {
    if db >= 0.0 {
        format!("+{:.1} dB", db)
    } else {
        format!("{:.1} dB", db)
    }
}

#[must_use]
pub fn build_strip_knob_specs(
    state: &ConsoleStripViewState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<LayeredKnobSpec> {
    let palette = ConsoleStripPalette::from_theme(state.theme_id);
    let snap = state.active();
    let w = canvas_size.x.max(700.0);
    let h = canvas_size.y.max(210.0);
    let pad = 8.0;
    let flow_h = 30.0;
    let body_y = pad + flow_h + 6.0;
    let body_h = (h - body_y - pad).max(160.0);
    let inner_w = w - pad * 2.0;
    let gap = 6.0;

    let weights = [0.14_f32, 0.12, 0.30, 0.30, 0.14];
    let mut xs = [0.0_f32; 5];
    let mut ws = [0.0_f32; 5];
    let usable_w = inner_w - gap * 4.0;
    let mut cursor = pad;
    for idx in 0..5 {
        xs[idx] = cursor;
        ws[idx] = usable_w * weights[idx];
        cursor += ws[idx] + gap;
    }

    let outer_r = if compact { 19.0 } else { 22.0 };
    let inner_r = if compact { 11.5 } else { 13.5 };
    let row_mid_y = body_y + body_h * 0.50;
    let row_top_y = body_y + body_h * 0.35;
    let row_bot_y = body_y + body_h * 0.74;
    let topo_accent = palette.topology_accent(snap.topology);

    let zone_for = |id: ConsoleKnobId, source: Option<(ConsoleKnobId, KnobHitZone)>| {
        source.and_then(|(kid, z)| if kid == id { Some(z) } else { None })
    };

    let mut specs = Vec::with_capacity(11);

    specs.push(LayeredKnobSpec {
        id: ConsoleKnobId::PreampDrive,
        title: COPY_KNOB_PREAMP_TITLE,
        center: Vec2::new(xs[0] + ws[0] * 0.5, row_top_y + 4.0),
        outer_radius: outer_r,
        inner_radius: inner_r,
        kind: LayeredKnobKind::Concentric {
            outer_norm: state.knob_norm(ConsoleKnobId::PreampDrive, KnobHitZone::OuterRing),
            inner_norm: state.knob_norm(ConsoleKnobId::PreampDrive, KnobHitZone::InnerCore),
            outer_readout: format!(
                "驱动 {}%",
                (snap.preamp.transformer_drive * 100.0).round() as i32
            ),
            inner_readout: format_signed_db(snap.preamp.input_gain_db),
        },
        accent: topo_accent,
        hovered_zone: zone_for(ConsoleKnobId::PreampDrive, state.hovered_knob),
        active_zone: zone_for(ConsoleKnobId::PreampDrive, state.active_knob),
        bypassed: state.equal_loudness_bypass,
        accessible_name: COPY_ACC_KNOB_PREAMP,
    });

    specs.push(LayeredKnobSpec {
        id: ConsoleKnobId::FiltersHpfLpf,
        title: COPY_KNOB_FILTER_TITLE,
        center: Vec2::new(xs[1] + ws[1] * 0.5, row_mid_y),
        outer_radius: outer_r,
        inner_radius: inner_r,
        kind: LayeredKnobKind::Concentric {
            outer_norm: state.knob_norm(ConsoleKnobId::FiltersHpfLpf, KnobHitZone::OuterRing),
            inner_norm: state.knob_norm(ConsoleKnobId::FiltersHpfLpf, KnobHitZone::InnerCore),
            outer_readout: format!("低通 {}", format_freq(snap.preamp.lpf_freq_hz)),
            inner_readout: format!("高通 {}", format_freq(snap.preamp.hpf_freq_hz)),
        },
        accent: palette.eq_curve_filter,
        hovered_zone: zone_for(ConsoleKnobId::FiltersHpfLpf, state.hovered_knob),
        active_zone: zone_for(ConsoleKnobId::FiltersHpfLpf, state.active_knob),
        bypassed: state.equal_loudness_bypass || snap.preamp.filters_bypassed,
        accessible_name: COPY_ACC_KNOB_FILTER,
    });

    let eq_ids = [
        (ConsoleKnobId::EqLow, COPY_ACC_KNOB_LF),
        (ConsoleKnobId::EqLowMid, COPY_ACC_KNOB_LMF),
        (ConsoleKnobId::EqHighMid, COPY_ACC_KNOB_HMF),
        (ConsoleKnobId::EqHigh, COPY_ACC_KNOB_HF),
    ];
    for (idx, (knob_id, acc_name)) in eq_ids.iter().copied().enumerate() {
        let band = &snap.eq_bands[idx];
        let col = idx % 2;
        let row = idx / 2;
        let cx = xs[2] + ws[2] * (if col == 0 { 0.27 } else { 0.73 });
        let cy = if row == 0 { row_top_y } else { row_bot_y };
        specs.push(LayeredKnobSpec {
            id: knob_id,
            title: band.band.label(),
            center: Vec2::new(cx, cy),
            outer_radius: outer_r - 2.0,
            inner_radius: inner_r - 1.0,
            kind: LayeredKnobKind::Concentric {
                outer_norm: state.knob_norm(knob_id, KnobHitZone::OuterRing),
                inner_norm: state.knob_norm(knob_id, KnobHitZone::InnerCore),
                outer_readout: format_freq(band.freq_hz),
                inner_readout: format_signed_db(band.gain_db),
            },
            accent: palette.eq_band_colors[idx],
            hovered_zone: zone_for(knob_id, state.hovered_knob),
            active_zone: zone_for(knob_id, state.active_knob),
            bypassed: state.equal_loudness_bypass || !band.enabled,
            accessible_name: acc_name,
        });
    }

    let dyn_cx0 = xs[3] + ws[3] * 0.27;
    let dyn_cx1 = xs[3] + ws[3] * 0.73;

    specs.push(LayeredKnobSpec {
        id: ConsoleKnobId::CompThresholdMakeup,
        title: COPY_KNOB_THRESH_TITLE,
        center: Vec2::new(dyn_cx0, row_top_y),
        outer_radius: outer_r - 2.0,
        inner_radius: inner_r - 1.0,
        kind: LayeredKnobKind::Concentric {
            outer_norm: state.knob_norm(ConsoleKnobId::CompThresholdMakeup, KnobHitZone::OuterRing),
            inner_norm: state.knob_norm(ConsoleKnobId::CompThresholdMakeup, KnobHitZone::InnerCore),
            outer_readout: format!("补偿 {}", format_signed_db(snap.dynamics.makeup_db)),
            inner_readout: format!("{:.1} dB", snap.dynamics.threshold_db),
        },
        accent: palette.gr_trace,
        hovered_zone: zone_for(ConsoleKnobId::CompThresholdMakeup, state.hovered_knob),
        active_zone: zone_for(ConsoleKnobId::CompThresholdMakeup, state.active_knob),
        bypassed: state.equal_loudness_bypass || !snap.dynamics.enabled,
        accessible_name: COPY_ACC_KNOB_THRESH,
    });

    let ratio_label = if snap.dynamics.mode == ConsoleCompMode::Fet {
        snap.dynamics.fet_ratio_step.label().to_string()
    } else {
        format!("{:.1}:1", snap.dynamics.ratio)
    };
    specs.push(LayeredKnobSpec {
        id: ConsoleKnobId::CompRatioStepped,
        title: COPY_KNOB_RATIO_TITLE,
        center: Vec2::new(dyn_cx1, row_top_y),
        outer_radius: outer_r - 2.0,
        inner_radius: inner_r - 1.0,
        kind: LayeredKnobKind::Stepped {
            step_index: snap.dynamics.fet_ratio_step.index(),
            step_count: FetRatioStep::ALL.len(),
            active_label: ratio_label,
        },
        accent: topo_accent,
        hovered_zone: zone_for(ConsoleKnobId::CompRatioStepped, state.hovered_knob),
        active_zone: zone_for(ConsoleKnobId::CompRatioStepped, state.active_knob),
        bypassed: state.equal_loudness_bypass || !snap.dynamics.enabled,
        accessible_name: COPY_ACC_KNOB_RATIO,
    });

    specs.push(LayeredKnobSpec {
        id: ConsoleKnobId::CompAttackRelease,
        title: COPY_KNOB_TIME_TITLE,
        center: Vec2::new(dyn_cx0, row_bot_y),
        outer_radius: outer_r - 2.0,
        inner_radius: inner_r - 1.0,
        kind: LayeredKnobKind::Concentric {
            outer_norm: state.knob_norm(ConsoleKnobId::CompAttackRelease, KnobHitZone::OuterRing),
            inner_norm: state.knob_norm(ConsoleKnobId::CompAttackRelease, KnobHitZone::InnerCore),
            outer_readout: format!("{:.0} ms", snap.dynamics.release_ms),
            inner_readout: format!("{:.1} ms", snap.dynamics.attack_ms),
        },
        accent: palette.gr_trace,
        hovered_zone: zone_for(ConsoleKnobId::CompAttackRelease, state.hovered_knob),
        active_zone: zone_for(ConsoleKnobId::CompAttackRelease, state.active_knob),
        bypassed: state.equal_loudness_bypass || !snap.dynamics.enabled,
        accessible_name: COPY_ACC_KNOB_TIME,
    });

    specs.push(LayeredKnobSpec {
        id: ConsoleKnobId::CompSidechainMix,
        title: COPY_KNOB_SC_MIX_TITLE,
        center: Vec2::new(dyn_cx1, row_bot_y),
        outer_radius: outer_r - 2.0,
        inner_radius: inner_r - 1.0,
        kind: LayeredKnobKind::Concentric {
            outer_norm: state.knob_norm(ConsoleKnobId::CompSidechainMix, KnobHitZone::OuterRing),
            inner_norm: state.knob_norm(ConsoleKnobId::CompSidechainMix, KnobHitZone::InnerCore),
            outer_readout: format!("侧链 {}", format_freq(snap.dynamics.sidechain_hpf_hz)),
            inner_readout: format!("{}%", snap.dynamics.mix_pct.round() as i32),
        },
        accent: palette.flow_active,
        hovered_zone: zone_for(ConsoleKnobId::CompSidechainMix, state.hovered_knob),
        active_zone: zone_for(ConsoleKnobId::CompSidechainMix, state.active_knob),
        bypassed: state.equal_loudness_bypass || !snap.dynamics.enabled,
        accessible_name: COPY_ACC_KNOB_SC_MIX,
    });

    specs.push(LayeredKnobSpec {
        id: ConsoleKnobId::OutputCrosstalk,
        title: COPY_KNOB_OUT_TITLE,
        center: Vec2::new(xs[4] + ws[4] * 0.5, row_top_y + 4.0),
        outer_radius: outer_r,
        inner_radius: inner_r,
        kind: LayeredKnobKind::Concentric {
            outer_norm: state.knob_norm(ConsoleKnobId::OutputCrosstalk, KnobHitZone::OuterRing),
            inner_norm: state.knob_norm(ConsoleKnobId::OutputCrosstalk, KnobHitZone::InnerCore),
            outer_readout: format!(
                "串扰 {}%",
                (snap.preamp.crosstalk_depth * 100.0).round() as i32
            ),
            inner_readout: format_signed_db(snap.output_trim_db),
        },
        accent: topo_accent,
        hovered_zone: zone_for(ConsoleKnobId::OutputCrosstalk, state.hovered_knob),
        active_zone: zone_for(ConsoleKnobId::OutputCrosstalk, state.active_knob),
        bypassed: state.equal_loudness_bypass,
        accessible_name: COPY_ACC_KNOB_OUTPUT,
    });

    specs
}

pub fn build_console_strip_canvas_commands(
    state: &ConsoleStripViewState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let palette = ConsoleStripPalette::from_theme(state.theme_id);
    let snap = state.active();
    let w = canvas_size.x.max(700.0);
    let h = canvas_size.y.max(210.0);
    let pad = 8.0;
    let flow_h = 30.0;
    let body_y = pad + flow_h + 6.0;
    let body_h = (h - body_y - pad).max(160.0);
    let inner_w = w - pad * 2.0;
    let gap = 6.0;

    let mut cmds = Vec::with_capacity(240);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: palette.chassis_bg.to_draw2d(),
        stroke: palette.chassis_border.to_draw2d(),
        stroke_width: 1.3,
        opacity: 1.0,
    });

    let flow_rect = Rect::new(pad, pad, inner_w, flow_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: flow_rect,
        radii: [5.0; 4],
        fill: palette.lcd_bg.to_draw2d(),
        stroke: palette.lcd_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let flow_nodes = match snap.signal_order {
        ConsoleSignalOrder::PreFilterEqDyn => [
            COPY_FLOW_PREAMP,
            COPY_FLOW_FILTER,
            COPY_FLOW_EQ,
            COPY_FLOW_DYN,
            COPY_FLOW_OUTPUT,
        ],
        ConsoleSignalOrder::PreFilterDynEq => [
            COPY_FLOW_PREAMP,
            COPY_FLOW_FILTER,
            COPY_FLOW_DYN,
            COPY_FLOW_EQ,
            COPY_FLOW_OUTPUT,
        ],
    };
    let node_w = 78.0;
    let arrow_w = 24.0;
    let total_flow_w = node_w * 5.0 + arrow_w * 4.0;
    let flow_start_x = flow_rect.origin.x + ((flow_rect.size.x - total_flow_w) * 0.5).max(8.0);
    let topo_accent = palette.topology_accent(snap.topology);

    for (idx, label) in flow_nodes.iter().copied().enumerate() {
        let nx = flow_start_x + idx as f32 * (node_w + arrow_w);
        let is_swapped_slot = idx == 2 || idx == 3;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(nx, flow_rect.origin.y + 5.0, node_w, flow_h - 10.0),
            radii: [4.0; 4],
            fill: if is_swapped_slot {
                topo_accent.with_alpha(52).to_draw2d()
            } else {
                palette.section_bg.to_draw2d()
            },
            stroke: if is_swapped_slot {
                topo_accent.to_draw2d()
            } else {
                palette.lcd_border.to_draw2d()
            },
            stroke_width: 1.1,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(nx + 6.0, flow_rect.origin.y + 8.0, node_w - 12.0, 14.0),
            label,
            10.0,
            palette.lcd_primary.to_draw2d(),
        ));
        if idx < 4 {
            let ax0 = nx + node_w + 4.0;
            let ax1 = nx + node_w + arrow_w - 4.0;
            let ay = flow_rect.origin.y + flow_h * 0.5;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(ax0, ay),
                end: Vec2::new(ax1, ay),
                color: palette.lcd_secondary.to_draw2d(),
                width: 1.5,
                opacity: 0.9,
            });
        }
    }

    let weights = [0.14_f32, 0.12, 0.30, 0.30, 0.14];
    let titles = [
        COPY_SECTION_PREAMP,
        COPY_SECTION_FILTER,
        COPY_SECTION_EQ,
        COPY_SECTION_DYNAMICS,
        COPY_SECTION_OUTPUT,
    ];
    let usable_w = inner_w - gap * 4.0;
    let mut cursor = pad;
    let mut section_rects = [Rect::ZERO; 5];
    for idx in 0..5 {
        let sw = usable_w * weights[idx];
        let rect = Rect::new(cursor, body_y, sw, body_h);
        section_rects[idx] = rect;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: palette.section_bg.to_draw2d(),
            stroke: palette.section_border.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 8.0, rect.origin.y + 6.0, sw - 16.0, 14.0),
            titles[idx],
            if compact { 9.8 } else { 10.6 },
            palette.text_primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(rect.origin.x + 6.0, rect.origin.y + 22.0),
            end: Vec2::new(rect.origin.x + sw - 6.0, rect.origin.y + 22.0),
            color: palette.grid_minor.to_draw2d(),
            width: 0.8,
            opacity: 0.6,
        });
        cursor += sw + gap;
    }

    let specs = build_strip_knob_specs(state, canvas_size, compact);
    for spec in &specs {
        draw_layered_knob(&mut cmds, spec, palette);
    }

    let pre_rect = section_rects[0];
    let sat_y = pre_rect.origin.y + pre_rect.size.y - 36.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pre_rect.origin.x + 8.0,
            sat_y - 13.0,
            pre_rect.size.x - 16.0,
            12.0,
        ),
        format!(
            "{} {}%",
            COPY_LABEL_SATURATION,
            (state.telemetry.transformer_saturation * 100.0).round() as i32
        ),
        8.6,
        palette.text_secondary.to_draw2d(),
    ));
    let seg_gap = 2.5;
    let seg_area_w = (pre_rect.size.x - 16.0).max(40.0);
    let seg_w = (seg_area_w - seg_gap * (SATURATION_LED_SEGMENTS - 1) as f32)
        / SATURATION_LED_SEGMENTS as f32;
    let lit_count = (state.telemetry.transformer_saturation.clamp(0.0, 1.0)
        * SATURATION_LED_SEGMENTS as f32)
        .round() as usize;
    for seg_idx in 0..SATURATION_LED_SEGMENTS {
        let sx = pre_rect.origin.x + 8.0 + seg_idx as f32 * (seg_w + seg_gap);
        let lit = !state.equal_loudness_bypass && seg_idx < lit_count;
        let color = if !lit {
            palette.knob_arc_bg
        } else if seg_idx >= 6 {
            palette.gr_meter_red
        } else if seg_idx >= 4 {
            palette.gr_meter_yellow
        } else {
            palette.gr_meter_green
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(sx, sat_y, seg_w.max(2.0), 10.0),
            fill: color.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let out_rect = section_rects[4];
    let meter_y = out_rect.origin.y + out_rect.size.y - 44.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            out_rect.origin.x + 8.0,
            meter_y - 13.0,
            out_rect.size.x - 16.0,
            12.0,
        ),
        format!(
            "{} {:.0}/{:.0}",
            COPY_LABEL_IN_OUT, state.telemetry.input_peak_db, state.telemetry.output_peak_db
        ),
        8.4,
        palette.text_secondary.to_draw2d(),
    ));
    let bar_w = (out_rect.size.x - 16.0).max(40.0);
    for (row_idx, level_db) in [
        state.telemetry.input_peak_db,
        state.telemetry.output_peak_db,
    ]
    .iter()
    .copied()
    .enumerate()
    {
        let by = meter_y + row_idx as f32 * 10.0;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(out_rect.origin.x + 8.0, by, bar_w, 6.0),
            fill: palette.gr_meter_bg.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let norm = ((level_db + 48.0) / 48.0).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(out_rect.origin.x + 8.0, by, (bar_w * norm).max(2.0), 6.0),
            fill: if row_idx == 0 {
                palette.gr_meter_green.to_draw2d()
            } else {
                palette.flow_active.to_draw2d()
            },
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    cmds.push(Draw2dCommand::text(
        Rect::new(
            out_rect.origin.x + 8.0,
            meter_y + 22.0,
            out_rect.size.x - 16.0,
            12.0,
        ),
        format!("{} {}", COPY_LABEL_CALIBRATION, snap.calibration.label()),
        8.3,
        palette.text_secondary.to_draw2d(),
    ));

    cmds
}

pub fn build_console_strip_panel(
    state: &ConsoleStripViewState,
    metrics: ConsoleStripViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let snap = state.active();
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
        .gap(6.0);

    view.container(KEY_CONSOLE_ROOT, root_desc, |root| {
        let top_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(8.0);
        root.container(KEY_CONSOLE_TOP_BAR, top_desc, |bar| {
            bar.text(
                console_strip_key("daw_console_title"),
                COPY_STUDIO_TITLE,
                TextStyle::sized(if metrics.compact { 13.5 } else { 15.0 }),
            );
            bar.badge(
                console_strip_key("daw_console_subtitle"),
                BadgeDesc::label(COPY_STUDIO_SUBTITLE),
            );
            bar.badge(
                console_strip_key("daw_console_topo_sub"),
                BadgeDesc::label(snap.topology.subtitle()),
            );
            bar.badge(
                console_strip_key("daw_console_status"),
                BadgeDesc::label(state.status_notice.clone()),
            );
        });

        let toolbar_a_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(KEY_CONSOLE_TOOLBAR_A, toolbar_a_desc, |row| {
            for (idx, topo) in ConsoleTopologyKind::ALL.iter().copied().enumerate() {
                let selected = snap.topology == topo;
                let btn = ButtonDesc::new(Rect::ZERO, topo.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("切换控台拓扑至{}", topo.label()));
                row.button_action(
                    indexed_console_key(KEY_CONSOLE_TOPO_BTN_BASE, idx),
                    btn,
                    ConsoleStripAction::SelectTopology(topo),
                );
            }

            let order_btn = ButtonDesc::new(Rect::ZERO, snap.signal_order.label())
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name("切换均衡与压限信号流顺序");
            row.button_action(
                KEY_CONSOLE_ORDER_BTN,
                order_btn,
                ConsoleStripAction::ToggleSignalOrder,
            );

            for (idx, mode) in ConsoleCompMode::ALL.iter().copied().enumerate() {
                let selected = snap.dynamics.mode == mode;
                let btn = ButtonDesc::new(Rect::ZERO, mode.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("切换压限模式为{}", mode.label()));
                row.button_action(
                    indexed_console_key(KEY_CONSOLE_COMP_BTN_BASE, idx),
                    btn,
                    ConsoleStripAction::SelectCompMode(mode),
                );
            }
        });

        let toolbar_b_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(KEY_CONSOLE_TOOLBAR_B, toolbar_b_desc, |row| {
            let slot_a_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_SLOT_A)
                .with_variant(if state.active_slot == CompareSlot::SlotA {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name("切换至对比槽 A");
            row.button_action(
                KEY_CONSOLE_SLOT_A_BTN,
                slot_a_btn,
                ConsoleStripAction::SelectCompareSlot(CompareSlot::SlotA),
            );

            let slot_b_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_SLOT_B)
                .with_variant(if state.active_slot == CompareSlot::SlotB {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name("切换至对比槽 B");
            row.button_action(
                KEY_CONSOLE_SLOT_B_BTN,
                slot_b_btn,
                ConsoleStripAction::SelectCompareSlot(CompareSlot::SlotB),
            );

            let copy_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_COPY_SLOT)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_COPY_SLOT);
            row.button_action(
                KEY_CONSOLE_COPY_SLOT_BTN,
                copy_btn,
                ConsoleStripAction::CopyActiveSlotToInactive,
            );

            let delta_label = if state.delta_monitor {
                COPY_BTN_DELTA_ON
            } else {
                COPY_BTN_DELTA_OFF
            };
            let delta_btn = ButtonDesc::new(Rect::ZERO, delta_label)
                .with_variant(if state.delta_monitor {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(delta_label);
            row.button_action(
                KEY_CONSOLE_DELTA_BTN,
                delta_btn,
                ConsoleStripAction::ToggleDeltaMonitor,
            );

            let bypass_label = if state.equal_loudness_bypass {
                COPY_BTN_BYPASS_ON
            } else {
                COPY_BTN_BYPASS_OFF
            };
            let bypass_btn = ButtonDesc::new(Rect::ZERO, bypass_label)
                .with_variant(if state.equal_loudness_bypass {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(bypass_label);
            row.button_action(
                KEY_CONSOLE_BYPASS_BTN,
                bypass_btn,
                ConsoleStripAction::ToggleEqualLoudnessBypass,
            );

            let calib_btn = ButtonDesc::new(
                Rect::ZERO,
                format!("{} {}", COPY_LABEL_CALIBRATION, snap.calibration.label()),
            )
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("切换模拟零分贝基准校准");
            row.button_action(
                KEY_CONSOLE_CALIB_BTN,
                calib_btn,
                ConsoleStripAction::CycleCalibration,
            );

            let sym_label = if snap.tolerance_drift_enabled {
                COPY_BTN_SYMMETRY_ON
            } else {
                COPY_BTN_SYMMETRY_OFF
            };
            let sym_btn = ButtonDesc::new(Rect::ZERO, sym_label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(sym_label);
            row.button_action(
                KEY_CONSOLE_SYMMETRY_BTN,
                sym_btn,
                ConsoleStripAction::ToggleToleranceDrift,
            );

            let phase_label = if snap.preamp.phase_invert {
                COPY_BTN_PHASE_INVERT
            } else {
                COPY_BTN_PHASE_NORMAL
            };
            let phase_btn = ButtonDesc::new(Rect::ZERO, phase_label)
                .with_variant(if snap.preamp.phase_invert {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name("切换输入极性");
            row.button_action(
                KEY_CONSOLE_PHASE_BTN,
                phase_btn,
                ConsoleStripAction::TogglePhaseInvert,
            );
        });

        let eq_gr_cmds =
            build_eq_gr_viewport_commands(state, metrics.eq_gr_canvas_size, metrics.compact);
        root.canvas_draw_list(
            KEY_CONSOLE_EQ_GR_CANVAS,
            Some(metrics.eq_gr_canvas_size),
            eq_gr_cmds,
        );
        root.declare_semantic(KEY_CONSOLE_EQ_GR_CANVAS, Role::Group, COPY_ACC_EQ_GR_CANVAS);

        let strip_cmds =
            build_console_strip_canvas_commands(state, metrics.strip_canvas_size, metrics.compact);
        root.canvas_draw_list(
            KEY_CONSOLE_STRIP_CANVAS,
            Some(metrics.strip_canvas_size),
            strip_cmds,
        );
        root.declare_semantic(KEY_CONSOLE_STRIP_CANVAS, Role::Group, COPY_ACC_STRIP_CANVAS);

        let knob_specs = build_strip_knob_specs(state, metrics.strip_canvas_size, metrics.compact);
        for (idx, spec) in knob_specs.iter().enumerate() {
            root.declare_semantic(
                indexed_console_key(console_strip_key("daw_console_knob_sem"), idx),
                Role::Slider,
                spec.accessible_name,
            );
        }

        root.declare_semantic(KEY_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}
