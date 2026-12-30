use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::console_strip_ui::copy::{
    COPY_LABEL_PEAK_GR, COPY_VIEWPORT_EQ_TITLE, COPY_VIEWPORT_GR_TITLE,
    COPY_VIEWPORT_TRANSFER_TITLE,
};
use crate::views::console_strip_ui::state::{
    ConsoleCompMode, ConsoleEqTopology, ConsoleStripSnapshot, ConsoleStripViewState, DynamicsState,
    EqBandIndex, EqBandShape, EqBandState, FetRatioStep, GR_HISTORY_LEN,
};
use crate::views::console_strip_ui::theme_bridge::ConsoleStripPalette;

pub const EQ_CURVE_SAMPLE_POINTS: usize = 64;
pub const EQ_MIN_FREQ_HZ: f32 = 20.0;
pub const EQ_MAX_FREQ_HZ: f32 = 20_000.0;
pub const EQ_GAIN_RANGE_DB: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqGrViewportRegions {
    pub eq_card: Rect,
    pub eq_plot: Rect,
    pub gr_card: Rect,
    pub gr_trace_plot: Rect,
    pub gr_meter_bar: Rect,
    pub transfer_plot: Rect,
}

#[must_use]
pub fn compute_eq_gr_regions(canvas_size: Vec2) -> EqGrViewportRegions {
    let w = canvas_size.x.max(640.0);
    let h = canvas_size.y.max(175.0);
    let pad = 8.0;
    let gap = 8.0;
    let eq_w = ((w - pad * 2.0 - gap) * 0.72).max(420.0);
    let gr_w = (w - pad * 2.0 - gap - eq_w).max(170.0);
    let card_h = (h - pad * 2.0).max(155.0);

    let eq_card = Rect::new(pad, pad, eq_w, card_h);
    let eq_plot = Rect::new(
        eq_card.origin.x + 36.0,
        eq_card.origin.y + 24.0,
        (eq_card.size.x - 48.0).max(200.0),
        (eq_card.size.y - 44.0).max(90.0),
    );

    let gr_card = Rect::new(eq_card.origin.x + eq_card.size.x + gap, pad, gr_w, card_h);
    let gr_inner_x = gr_card.origin.x + 8.0;
    let gr_inner_w = (gr_card.size.x - 16.0).max(120.0);
    let trace_h = ((gr_card.size.y - 34.0) * 0.56).max(56.0);
    let meter_w = 22.0;
    let gr_trace_plot = Rect::new(
        gr_inner_x,
        gr_card.origin.y + 22.0,
        (gr_inner_w - meter_w - 8.0).max(70.0),
        trace_h,
    );
    let gr_meter_bar = Rect::new(
        gr_trace_plot.origin.x + gr_trace_plot.size.x + 8.0,
        gr_trace_plot.origin.y,
        meter_w,
        trace_h,
    );
    let transfer_y = gr_trace_plot.origin.y + gr_trace_plot.size.y + 18.0;
    let transfer_h = (gr_card.origin.y + gr_card.size.y - transfer_y - 8.0).max(40.0);
    let transfer_plot = Rect::new(gr_inner_x, transfer_y, gr_inner_w, transfer_h);

    EqGrViewportRegions {
        eq_card,
        eq_plot,
        gr_card,
        gr_trace_plot,
        gr_meter_bar,
        transfer_plot,
    }
}

#[must_use]
pub fn freq_to_x(plot: Rect, freq_hz: f32) -> f32 {
    let f = freq_hz.clamp(EQ_MIN_FREQ_HZ, EQ_MAX_FREQ_HZ);
    let t = (f / EQ_MIN_FREQ_HZ).ln() / (EQ_MAX_FREQ_HZ / EQ_MIN_FREQ_HZ).ln();
    plot.origin.x + t.clamp(0.0, 1.0) * plot.size.x
}

#[must_use]
pub fn x_to_freq(plot: Rect, x: f32) -> f32 {
    if plot.size.x <= 0.0 {
        return EQ_MIN_FREQ_HZ;
    }
    let t = ((x - plot.origin.x) / plot.size.x).clamp(0.0, 1.0);
    EQ_MIN_FREQ_HZ * (EQ_MAX_FREQ_HZ / EQ_MIN_FREQ_HZ).powf(t)
}

#[must_use]
pub fn gain_to_y(plot: Rect, gain_db: f32) -> f32 {
    let g = gain_db.clamp(-EQ_GAIN_RANGE_DB, EQ_GAIN_RANGE_DB);
    let norm = (EQ_GAIN_RANGE_DB - g) / (2.0 * EQ_GAIN_RANGE_DB);
    plot.origin.y + norm.clamp(0.0, 1.0) * plot.size.y
}

#[must_use]
pub fn y_to_gain(plot: Rect, y: f32) -> f32 {
    if plot.size.y <= 0.0 {
        return 0.0;
    }
    let norm = ((y - plot.origin.y) / plot.size.y).clamp(0.0, 1.0);
    (EQ_GAIN_RANGE_DB - norm * 2.0 * EQ_GAIN_RANGE_DB).clamp(-EQ_GAIN_RANGE_DB, EQ_GAIN_RANGE_DB)
}

#[must_use]
pub fn effective_band_q(q: f32, gain_db: f32, topology: ConsoleEqTopology) -> f64 {
    let base_q = f64::from(q.clamp(0.35, 8.0));
    match topology {
        ConsoleEqTopology::BritishBlack => base_q,
        ConsoleEqTopology::Inductor1073 => (base_q * 0.78).clamp(0.35, 6.0),
        ConsoleEqTopology::ProportionalQ => {
            let boost = f64::from(gain_db.abs()) / 12.0;
            (base_q * (1.0 + 1.2 * boost)).clamp(0.35, 12.0)
        }
    }
}

#[must_use]
pub fn evaluate_hpf_magnitude_db(freq_hz: f32, cutoff_hz: f32, enabled: bool) -> f32 {
    if !enabled {
        return 0.0;
    }
    let r = (f64::from(freq_hz.max(1.0)) / f64::from(cutoff_hz.clamp(16.0, 350.0))).max(1e-6);
    let r6 = r.powi(6);
    let mag_sq = r6 / (1.0 + r6);
    (10.0 * mag_sq.max(1e-12).log10()) as f32
}

#[must_use]
pub fn evaluate_lpf_magnitude_db(freq_hz: f32, cutoff_hz: f32, enabled: bool) -> f32 {
    if !enabled {
        return 0.0;
    }
    let r = (f64::from(freq_hz.max(1.0)) / f64::from(cutoff_hz.clamp(3_000.0, 22_000.0))).max(1e-6);
    let r4 = r.powi(4);
    let mag_sq = 1.0 / (1.0 + r4);
    (10.0 * mag_sq.max(1e-12).log10()) as f32
}

#[must_use]
pub fn evaluate_band_magnitude_db(
    band: &EqBandState,
    freq_hz: f32,
    topology: ConsoleEqTopology,
) -> f32 {
    if !band.enabled || band.gain_db.abs() < 1e-4 {
        return 0.0;
    }
    let f = f64::from(freq_hz.max(1.0));
    let f0 = f64::from(band.freq_hz.clamp(20.0, 20_000.0));
    let a = 10.0_f64.powf(f64::from(band.gain_db) / 40.0);
    let q_eff = effective_band_q(band.q, band.gain_db, topology);
    let r = f / f0;

    let mag_sq = match band.shape {
        EqBandShape::Bell => {
            let w = r - 1.0 / r;
            let num = w * w + (a / q_eff).powi(2);
            let den = w * w + (1.0 / (a * q_eff)).powi(2);
            num / den.max(1e-12)
        }
        EqBandShape::Shelf => {
            let r_eff = match band.band {
                EqBandIndex::Low | EqBandIndex::LowMid => r,
                EqBandIndex::HighMid | EqBandIndex::High => 1.0 / r.max(1e-6),
            };
            let r2 = r_eff * r_eff;
            let shelf_q = if topology == ConsoleEqTopology::Inductor1073 {
                (q_eff * 0.85).clamp(0.4, 2.0)
            } else {
                q_eff.clamp(0.5, 2.5)
            };
            let imag_sq = (a / (shelf_q * shelf_q)) * r2;
            let num = (a - r2).powi(2) + imag_sq;
            let den = (1.0 - a * r2).powi(2) + imag_sq;
            a * a * num / den.max(1e-12)
        }
    };

    (10.0 * mag_sq.max(1e-12).log10()) as f32
}

#[must_use]
pub fn evaluate_composite_eq_db(snap: &ConsoleStripSnapshot, freq_hz: f32) -> f32 {
    let mut total = 0.0_f32;
    if !snap.preamp.filters_bypassed {
        total +=
            evaluate_hpf_magnitude_db(freq_hz, snap.preamp.hpf_freq_hz, snap.preamp.hpf_enabled);
        total +=
            evaluate_lpf_magnitude_db(freq_hz, snap.preamp.lpf_freq_hz, snap.preamp.lpf_enabled);
    }
    for band in &snap.eq_bands {
        total += evaluate_band_magnitude_db(band, freq_hz, snap.eq_topology);
    }
    total
}

#[must_use]
pub fn sample_composite_curve_db(snap: &ConsoleStripSnapshot, frequencies_hz: &[f32]) -> Vec<f32> {
    frequencies_hz
        .iter()
        .copied()
        .map(|f| evaluate_composite_eq_db(snap, f))
        .collect()
}

#[must_use]
pub fn hit_test_eq_handle(
    snap: &ConsoleStripSnapshot,
    canvas_size: Vec2,
    point: Vec2,
) -> Option<EqBandIndex> {
    let regions = compute_eq_gr_regions(canvas_size);
    let mut best: Option<(EqBandIndex, f32)> = None;
    for band in &snap.eq_bands {
        let cx = freq_to_x(regions.eq_plot, band.freq_hz);
        let cy = gain_to_y(regions.eq_plot, band.gain_db);
        let dist = ((point.x - cx).powi(2) + (point.y - cy).powi(2)).sqrt();
        if dist <= 14.0 && best.is_none_or(|(_, d)| dist < d) {
            best = Some((band.band, dist));
        }
    }
    best.map(|(b, _)| b)
}

#[must_use]
pub fn evaluate_comp_transfer_db(dyn_state: &DynamicsState, input_db: f32) -> f32 {
    if !dyn_state.enabled {
        return input_db;
    }
    let thresh = dyn_state.threshold_db;
    let ratio = if dyn_state.mode == ConsoleCompMode::Fet {
        dyn_state.fet_ratio_step.ratio_value()
    } else {
        dyn_state.ratio.max(1.0)
    };
    let knee = match dyn_state.mode {
        ConsoleCompMode::Optical => 10.0,
        ConsoleCompMode::Vca if dyn_state.soft_knee => 6.0,
        ConsoleCompMode::Fet if dyn_state.fet_ratio_step == FetRatioStep::AllButtons => 4.0,
        _ => 1.5,
    };
    let over = input_db - thresh;
    let out = if over <= -knee * 0.5 {
        input_db
    } else if over >= knee * 0.5 {
        thresh + over / ratio
    } else {
        let x = over + knee * 0.5;
        input_db + (1.0 / ratio - 1.0) * (x * x) / (2.0 * knee)
    };
    let wet = (dyn_state.mix_pct / 100.0).clamp(0.0, 1.0);
    input_db * (1.0 - wet) + out * wet
}

pub fn build_eq_gr_viewport_commands(
    state: &ConsoleStripViewState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let palette = ConsoleStripPalette::from_theme(state.theme_id);
    let regions = compute_eq_gr_regions(canvas_size);
    let snap = state.active();
    let mut cmds = Vec::with_capacity(110);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.eq_card,
        radii: [8.0; 4],
        fill: palette.chassis_bg.to_draw2d(),
        stroke: palette.chassis_border.to_draw2d(),
        stroke_width: 1.3,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            regions.eq_card.origin.x + 12.0,
            regions.eq_card.origin.y + 5.0,
            regions.eq_card.size.x * 0.55,
            15.0,
        ),
        COPY_VIEWPORT_EQ_TITLE,
        if compact { 10.5 } else { 11.5 },
        palette.text_primary.to_draw2d(),
    ));
    let topo_badge = format!("{} · {}", snap.topology.label(), snap.signal_order.label());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            regions.eq_card.origin.x + regions.eq_card.size.x - 175.0,
            regions.eq_card.origin.y + 5.0,
            165.0,
            15.0,
        ),
        topo_badge,
        10.0,
        palette.topology_accent(snap.topology).to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.eq_plot,
        radii: [4.0; 4],
        fill: palette.plot_bg.to_draw2d(),
        stroke: palette.section_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let freq_ticks: [(f32, &str); 9] = [
        (30.0, "30 Hz"),
        (60.0, "60"),
        (120.0, "120"),
        (250.0, "250"),
        (500.0, "500"),
        (1_000.0, "1 kHz"),
        (2_500.0, "2.5k"),
        (6_000.0, "6k"),
        (16_000.0, "16k"),
    ];
    for (freq, lbl) in freq_ticks {
        let x = freq_to_x(regions.eq_plot, freq);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, regions.eq_plot.origin.y),
            end: Vec2::new(x, regions.eq_plot.origin.y + regions.eq_plot.size.y),
            color: palette.grid_minor.to_draw2d(),
            width: 0.8,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                x - 16.0,
                regions.eq_plot.origin.y + regions.eq_plot.size.y + 3.0,
                36.0,
                12.0,
            ),
            lbl,
            8.4,
            palette.text_secondary.to_draw2d(),
        ));
    }

    let gain_ticks: [(f32, &str); 5] = [
        (12.0, "+12"),
        (6.0, "+6"),
        (0.0, "0 dB"),
        (-6.0, "-6"),
        (-12.0, "-12"),
    ];
    for (db, lbl) in gain_ticks {
        let y = gain_to_y(regions.eq_plot, db);
        let is_zero = db.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(regions.eq_plot.origin.x, y),
            end: Vec2::new(regions.eq_plot.origin.x + regions.eq_plot.size.x, y),
            color: if is_zero {
                palette.zero_line.to_draw2d()
            } else {
                palette.grid_major.to_draw2d()
            },
            width: if is_zero { 1.2 } else { 0.8 },
            opacity: if is_zero { 0.85 } else { 0.45 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(regions.eq_card.origin.x + 4.0, y - 6.0, 30.0, 12.0),
            lbl,
            8.4,
            palette.text_secondary.to_draw2d(),
        ));
    }

    let mut sample_freqs = [0.0_f32; EQ_CURVE_SAMPLE_POINTS];
    for (idx, slot) in sample_freqs.iter_mut().enumerate() {
        let t = idx as f32 / (EQ_CURVE_SAMPLE_POINTS - 1) as f32;
        *slot = EQ_MIN_FREQ_HZ * (EQ_MAX_FREQ_HZ / EQ_MIN_FREQ_HZ).powf(t);
    }

    for (band_idx, band) in snap.eq_bands.iter().enumerate() {
        if !band.enabled || band.gain_db.abs() < 0.05 {
            continue;
        }
        let mut pts = Vec::with_capacity(EQ_CURVE_SAMPLE_POINTS);
        for &f in &sample_freqs {
            let db = evaluate_band_magnitude_db(band, f, snap.eq_topology);
            pts.push(Vec2::new(
                freq_to_x(regions.eq_plot, f),
                gain_to_y(regions.eq_plot, db),
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: palette.eq_band_colors[band_idx].to_draw2d(),
            width: 1.4,
            closed: false,
            opacity: if state.equal_loudness_bypass {
                0.35
            } else {
                0.72
            },
        });
    }

    if !snap.preamp.filters_bypassed && (snap.preamp.hpf_enabled || snap.preamp.lpf_enabled) {
        let mut filter_pts = Vec::with_capacity(EQ_CURVE_SAMPLE_POINTS);
        for &f in &sample_freqs {
            let db = evaluate_hpf_magnitude_db(f, snap.preamp.hpf_freq_hz, snap.preamp.hpf_enabled)
                + evaluate_lpf_magnitude_db(f, snap.preamp.lpf_freq_hz, snap.preamp.lpf_enabled);
            filter_pts.push(Vec2::new(
                freq_to_x(regions.eq_plot, f),
                gain_to_y(regions.eq_plot, db),
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: filter_pts,
            color: palette.eq_curve_filter.to_draw2d(),
            width: 1.3,
            closed: false,
            opacity: 0.65,
        });
    }

    let mut composite_pts = Vec::with_capacity(EQ_CURVE_SAMPLE_POINTS);
    for &f in &sample_freqs {
        let db = evaluate_composite_eq_db(snap, f);
        composite_pts.push(Vec2::new(
            freq_to_x(regions.eq_plot, f),
            gain_to_y(regions.eq_plot, db),
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: composite_pts,
        color: if state.equal_loudness_bypass {
            palette.bypass_muted.to_draw2d()
        } else {
            palette.eq_curve_total.to_draw2d()
        },
        width: 2.5,
        closed: false,
        opacity: 1.0,
    });

    for (idx, band) in snap.eq_bands.iter().enumerate() {
        let center = Vec2::new(
            freq_to_x(regions.eq_plot, band.freq_hz),
            gain_to_y(regions.eq_plot, band.gain_db),
        );
        let selected = state.selected_eq_band == band.band;
        let band_color = palette.eq_band_colors[idx];
        if selected {
            cmds.push(Draw2dCommand::Circle {
                center,
                radius: 10.5,
                fill: band_color.with_alpha(64).to_draw2d(),
                stroke: palette.focus_ring.to_draw2d(),
                stroke_width: 1.2,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: 5.8,
            fill: palette.chassis_bg.to_draw2d(),
            stroke: band_color.to_draw2d(),
            stroke_width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(center.x + 7.0, center.y - 7.0, 44.0, 12.0),
            band.band.label(),
            8.5,
            palette.text_primary.to_draw2d(),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.gr_card,
        radii: [8.0; 4],
        fill: palette.chassis_bg.to_draw2d(),
        stroke: palette.chassis_border.to_draw2d(),
        stroke_width: 1.3,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            regions.gr_card.origin.x + 10.0,
            regions.gr_card.origin.y + 5.0,
            regions.gr_card.size.x - 20.0,
            15.0,
        ),
        format!(
            "{} · {:.1} dB",
            COPY_VIEWPORT_GR_TITLE, state.telemetry.gain_reduction_db
        ),
        if compact { 10.0 } else { 10.8 },
        palette.text_primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.gr_trace_plot,
        radii: [4.0; 4],
        fill: palette.plot_bg.to_draw2d(),
        stroke: palette.section_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in [6.0_f32, 12.0, 18.0] {
        let y = regions.gr_trace_plot.origin.y + (step / 24.0) * regions.gr_trace_plot.size.y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(regions.gr_trace_plot.origin.x, y),
            end: Vec2::new(
                regions.gr_trace_plot.origin.x + regions.gr_trace_plot.size.x,
                y,
            ),
            color: palette.grid_minor.to_draw2d(),
            width: 0.7,
            opacity: 0.45,
        });
    }

    let mut gr_pts = Vec::with_capacity(GR_HISTORY_LEN);
    for (idx, gr_db) in state.telemetry.gr_history_db.iter().copied().enumerate() {
        let x = regions.gr_trace_plot.origin.x
            + (idx as f32 / (GR_HISTORY_LEN - 1) as f32) * regions.gr_trace_plot.size.x;
        let norm = (-gr_db.clamp(-24.0, 0.0) / 24.0).clamp(0.0, 1.0);
        let y = regions.gr_trace_plot.origin.y + norm * regions.gr_trace_plot.size.y;
        gr_pts.push(Vec2::new(x, y));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: gr_pts,
        color: palette.gr_trace.to_draw2d(),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.gr_meter_bar,
        radii: [3.0; 4],
        fill: palette.gr_meter_bg.to_draw2d(),
        stroke: palette.section_border.to_draw2d(),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    let gr_norm = (-state.telemetry.gain_reduction_db.clamp(-24.0, 0.0) / 24.0).clamp(0.0, 1.0);
    let gr_h = gr_norm * regions.gr_meter_bar.size.y;
    if gr_h > 1.0 {
        let bar_color = if state.telemetry.gain_reduction_db <= -10.0 {
            palette.gr_meter_red
        } else if state.telemetry.gain_reduction_db <= -5.0 {
            palette.gr_meter_yellow
        } else {
            palette.gr_meter_green
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                regions.gr_meter_bar.origin.x + 2.0,
                regions.gr_meter_bar.origin.y + 1.0,
                (regions.gr_meter_bar.size.x - 4.0).max(2.0),
                (gr_h - 2.0).max(1.0),
            ),
            fill: bar_color.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    let peak_y = regions.gr_meter_bar.origin.y
        + (-state.telemetry.peak_gr_db.clamp(-24.0, 0.0) / 24.0) * regions.gr_meter_bar.size.y;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(regions.gr_meter_bar.origin.x + 1.0, peak_y),
        end: Vec2::new(
            regions.gr_meter_bar.origin.x + regions.gr_meter_bar.size.x - 1.0,
            peak_y,
        ),
        color: palette.gr_peak.to_draw2d(),
        width: 1.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            regions.transfer_plot.origin.x,
            regions.transfer_plot.origin.y - 14.0,
            regions.transfer_plot.size.x,
            12.0,
        ),
        format!(
            "{} · {} {:.1} dB",
            COPY_VIEWPORT_TRANSFER_TITLE, COPY_LABEL_PEAK_GR, state.telemetry.peak_gr_db
        ),
        8.6,
        palette.text_secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.transfer_plot,
        radii: [4.0; 4],
        fill: palette.plot_bg.to_draw2d(),
        stroke: palette.section_border.to_draw2d(),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(
            regions.transfer_plot.origin.x + 3.0,
            regions.transfer_plot.origin.y + regions.transfer_plot.size.y - 3.0,
        ),
        end: Vec2::new(
            regions.transfer_plot.origin.x + regions.transfer_plot.size.x - 3.0,
            regions.transfer_plot.origin.y + 3.0,
        ),
        color: palette.grid_major.to_draw2d(),
        width: 0.9,
        opacity: 0.55,
    });

    let transfer_steps = 20usize;
    let mut transfer_pts = Vec::with_capacity(transfer_steps + 1);
    for idx in 0..=transfer_steps {
        let t = idx as f32 / transfer_steps as f32;
        let in_db = -48.0 + t * 48.0;
        let out_db = evaluate_comp_transfer_db(&snap.dynamics, in_db).clamp(-48.0, 0.0);
        let x = regions.transfer_plot.origin.x + 3.0 + t * (regions.transfer_plot.size.x - 6.0);
        let y_norm = (out_db + 48.0) / 48.0;
        let y = regions.transfer_plot.origin.y + regions.transfer_plot.size.y
            - 3.0
            - y_norm * (regions.transfer_plot.size.y - 6.0);
        transfer_pts.push(Vec2::new(x, y));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: transfer_pts,
        color: palette.topology_accent(snap.topology).to_draw2d(),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    cmds
}
