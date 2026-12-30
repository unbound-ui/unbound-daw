use unbound_daw_core::acoustic_ir_synthesizer::{
    AcousticRoomSpec as SynthRoomSpec, EnvelopeNode as SynthEnvelopeNode,
    IrSculptParams as SynthSculptParams, SurfaceAbsorption6Band as SynthSurfaceAbsorption6Band,
    TrueStereoIrBuffer, WaterfallSlice, extract_waterfall_slices, synthesize_room_ir,
};
use unbound_daw_core::convolution_reverb_studio::{
    ConvolutionReverbProjectState, EnvelopeNode, MAX_EARLY_LATE_SPLIT_MS, MAX_PRE_DELAY_MS,
    MIN_EARLY_LATE_SPLIT_MS, MIN_PRE_DELAY_MS,
};
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

pub type Draw2dRect = Rect;
pub type Draw2dContext = Vec<Draw2dCommand>;

pub const IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES: usize = 1300;
pub const MAX_HEADER_AND_METERS_PRIMITIVES: usize = 240;
pub const MAX_WATERFALL_PRIMITIVES: usize = 460;
pub const MAX_WAVEFORM_ENVELOPE_PRIMITIVES: usize = 560;
pub const MAX_ENVELOPE_NODES: usize = 16;
pub const DEFAULT_IR_TIMELINE_MS: f64 = 2500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum IrCanvasViewMode {
    Waterfall3d,
    WaveformEnvelope,
    #[default]
    DualSplit,
}

impl IrCanvasViewMode {
    pub const ALL: [Self; 3] = [Self::Waterfall3d, Self::WaveformEnvelope, Self::DualSplit];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IrCanvasEvent {
    SelectViewMode(IrCanvasViewMode),
    DragAmpNode {
        index: usize,
        time_norm: f64,
        value_norm: f64,
    },
    DragFilterNode {
        index: usize,
        time_norm: f64,
        value_norm: f64,
    },
    AddEnvelopeNode {
        is_filter: bool,
        time_norm: f64,
        value_norm: f64,
    },
    RemoveEnvelopeNode {
        is_filter: bool,
        index: usize,
    },
    MoveEarlyLateSplitMs(f64),
    AdjustPreDelayMs(f64),
    ToggleReverse(bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbTelemetrySnapshot {
    pub wet_peak_l_db: f32,
    pub wet_peak_r_db: f32,
    pub ducking_gain_reduction_db: f32,
    pub active_crossfade_norm: f32,
    pub active_ir_frames: usize,
    pub cpu_load_pct: f32,
}

impl Default for ReverbTelemetrySnapshot {
    fn default() -> Self {
        Self {
            wet_peak_l_db: -12.4,
            wet_peak_r_db: -13.1,
            ducking_gain_reduction_db: 3.6,
            active_crossfade_norm: 1.0,
            active_ir_frames: 96_000,
            cpu_load_pct: 4.2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IrEnvelopeWaterfallViewState {
    pub mode: IrCanvasViewMode,
    pub hovered_node: Option<(bool, usize)>,
    pub dragging_node: Option<(bool, usize)>,
    pub show_early_late_divider: bool,
    pub zoom_time_norm: f32,
}

impl Default for IrEnvelopeWaterfallViewState {
    fn default() -> Self {
        Self {
            mode: IrCanvasViewMode::DualSplit,
            hovered_node: None,
            dragging_node: None,
            show_early_late_divider: true,
            zoom_time_norm: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IrCanvasRenderStats {
    pub total_primitives: usize,
    pub header_and_meters_primitives: usize,
    pub waterfall_primitives: usize,
    pub waveform_envelope_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IrCanvasLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub mode_tab_rects: [Rect; 3],
    pub reverse_btn_rect: Rect,
    pub divider_toggle_rect: Rect,
    pub preset_badge_rect: Rect,
    pub meter_rail_rect: Rect,
    pub workspace_rect: Rect,
    pub waterfall_rect: Option<Rect>,
    pub waveform_rect: Option<Rect>,
    pub waveform_toolbar_rect: Option<Rect>,
    pub pre_delay_slider_rect: Option<Rect>,
    pub remove_node_btn_rect: Option<Rect>,
    pub waveform_plot_rect: Option<Rect>,
}

impl IrCanvasLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect, mode: IrCanvasViewMode) -> Self {
        let x0 = if rect.origin.x.is_finite() {
            rect.origin.x
        } else {
            0.0
        };
        let y0 = if rect.origin.y.is_finite() {
            rect.origin.y
        } else {
            0.0
        };
        let w = if rect.size.x.is_finite() {
            rect.size.x.max(480.0)
        } else {
            1024.0
        };
        let h = if rect.size.y.is_finite() {
            rect.size.y.max(360.0)
        } else {
            720.0
        };
        let root_rect = Rect::new(x0, y0, w, h);

        let pad = 12.0;
        let header_h = 46.0;
        let header_rect = Rect::new(x0 + pad, y0 + pad, w - pad * 2.0, header_h);

        let btn_h = 26.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let tab_w = 78.0;
        let tab_gap = 6.0;
        let tabs_start_x = header_rect.origin.x + (header_rect.size.x * 0.30).clamp(220.0, 320.0);
        let mode_tab_rects = [
            Rect::new(tabs_start_x, btn_y, tab_w, btn_h),
            Rect::new(tabs_start_x + (tab_w + tab_gap), btn_y, tab_w, btn_h),
            Rect::new(tabs_start_x + (tab_w + tab_gap) * 2.0, btn_y, tab_w, btn_h),
        ];

        let reverse_x = mode_tab_rects[2].origin.x + tab_w + 14.0;
        let reverse_w = 78.0;
        let reverse_btn_rect = Rect::new(reverse_x, btn_y, reverse_w, btn_h);
        let divider_toggle_rect = Rect::new(reverse_x + reverse_w + 8.0, btn_y, 78.0, btn_h);

        let badge_x = divider_toggle_rect.origin.x + divider_toggle_rect.size.x + 10.0;
        let badge_w = (header_rect.origin.x + header_rect.size.x - 10.0 - badge_x).max(96.0);
        let preset_badge_rect = Rect::new(badge_x, btn_y, badge_w, btn_h);

        let body_y = header_rect.origin.y + header_h + 10.0;
        let body_h = (y0 + h - pad - body_y).max(240.0);
        let meter_w = (w * 0.13).clamp(124.0, 156.0);
        let body_gap = 10.0;
        let workspace_w = (w - pad * 2.0 - meter_w - body_gap).max(300.0);

        let workspace_rect = Rect::new(x0 + pad, body_y, workspace_w, body_h);
        let meter_rail_rect = Rect::new(
            workspace_rect.origin.x + workspace_w + body_gap,
            body_y,
            meter_w,
            body_h,
        );

        let (waterfall_rect, waveform_rect) = match mode {
            IrCanvasViewMode::Waterfall3d => (Some(workspace_rect), None),
            IrCanvasViewMode::WaveformEnvelope => (None, Some(workspace_rect)),
            IrCanvasViewMode::DualSplit => {
                let split_gap = 10.0;
                let wf_h = ((body_h - split_gap) * 0.52).max(120.0);
                let env_h = (body_h - split_gap - wf_h).max(120.0);
                (
                    Some(Rect::new(
                        workspace_rect.origin.x,
                        workspace_rect.origin.y,
                        workspace_w,
                        wf_h,
                    )),
                    Some(Rect::new(
                        workspace_rect.origin.x,
                        workspace_rect.origin.y + wf_h + split_gap,
                        workspace_w,
                        env_h,
                    )),
                )
            }
        };

        let (
            waveform_toolbar_rect,
            pre_delay_slider_rect,
            remove_node_btn_rect,
            waveform_plot_rect,
        ) = if let Some(wf) = waveform_rect {
            let tb_h = 30.0;
            let tb = Rect::new(
                wf.origin.x + 10.0,
                wf.origin.y + 8.0,
                wf.size.x - 20.0,
                tb_h,
            );
            let remove_w = 76.0;
            let remove_btn = Rect::new(
                tb.origin.x + tb.size.x - remove_w,
                tb.origin.y + 3.0,
                remove_w,
                24.0,
            );
            let slider_w = (tb.size.x * 0.28).clamp(130.0, 220.0);
            let slider_x = (remove_btn.origin.x - slider_w - 12.0).max(tb.origin.x + 220.0);
            let slider = Rect::new(slider_x, tb.origin.y + 4.0, slider_w, 22.0);
            let plot_y = tb.origin.y + tb_h + 6.0;
            let plot_h = (wf.origin.y + wf.size.y - 12.0 - plot_y).max(64.0);
            let plot = Rect::new(wf.origin.x + 12.0, plot_y, wf.size.x - 24.0, plot_h);
            (Some(tb), Some(slider), Some(remove_btn), Some(plot))
        } else {
            (None, None, None, None)
        };

        Self {
            root_rect,
            header_rect,
            mode_tab_rects,
            reverse_btn_rect,
            divider_toggle_rect,
            preset_badge_rect,
            meter_rail_rect,
            workspace_rect,
            waterfall_rect,
            waveform_rect,
            waveform_toolbar_rect,
            pre_delay_slider_rect,
            remove_node_btn_rect,
            waveform_plot_rect,
        }
    }

    #[must_use]
    pub fn total_visible_ms(zoom_time_norm: f32) -> f64 {
        let zoom = if zoom_time_norm.is_finite() {
            f64::from(zoom_time_norm.clamp(0.2, 1.0))
        } else {
            1.0
        };
        DEFAULT_IR_TIMELINE_MS * zoom
    }

    #[must_use]
    pub fn early_late_divider_x(plot: Rect, split_ms: f64, zoom_time_norm: f32) -> f32 {
        let total_ms = Self::total_visible_ms(zoom_time_norm).max(250.0);
        let safe_ms = if split_ms.is_finite() {
            split_ms.clamp(MIN_EARLY_LATE_SPLIT_MS, MAX_EARLY_LATE_SPLIT_MS)
        } else {
            80.0
        };
        let norm = (safe_ms / total_ms).clamp(0.02, 0.92) as f32;
        plot.origin.x + plot.size.x * norm
    }

    #[must_use]
    pub fn x_to_early_late_ms(plot: Rect, x: f32, zoom_time_norm: f32) -> f64 {
        let total_ms = Self::total_visible_ms(zoom_time_norm).max(250.0);
        let norm = if plot.size.x > 1.0 {
            f64::from(((x - plot.origin.x) / plot.size.x).clamp(0.0, 1.0))
        } else {
            0.0
        };
        (norm * total_ms).clamp(MIN_EARLY_LATE_SPLIT_MS, MAX_EARLY_LATE_SPLIT_MS)
    }

    #[must_use]
    pub fn pre_delay_handle_x(slider: Rect, pre_delay_ms: f64) -> f32 {
        let safe = if pre_delay_ms.is_finite() {
            pre_delay_ms.clamp(MIN_PRE_DELAY_MS, MAX_PRE_DELAY_MS)
        } else {
            0.0
        };
        let norm = ((safe - MIN_PRE_DELAY_MS) / (MAX_PRE_DELAY_MS - MIN_PRE_DELAY_MS))
            .clamp(0.0, 1.0) as f32;
        slider.origin.x + 8.0 + (slider.size.x - 16.0).max(1.0) * norm
    }

    #[must_use]
    pub fn x_to_pre_delay_ms(slider: Rect, x: f32) -> f64 {
        let track_w = (slider.size.x - 16.0).max(1.0);
        let norm = f64::from(((x - (slider.origin.x + 8.0)) / track_w).clamp(0.0, 1.0));
        (MIN_PRE_DELAY_MS + norm * (MAX_PRE_DELAY_MS - MIN_PRE_DELAY_MS))
            .clamp(MIN_PRE_DELAY_MS, MAX_PRE_DELAY_MS)
    }

    #[must_use]
    pub fn envelope_node_pos(plot: Rect, node: EnvelopeNode) -> [f32; 2] {
        let t = if node.time_norm.is_finite() {
            node.time_norm.clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let v = if node.value_norm.is_finite() {
            node.value_norm.clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let pad_y = 14.0;
        let usable_h = (plot.size.y - pad_y * 2.0).max(16.0);
        let x = plot.origin.x + plot.size.x * t;
        let y = plot.origin.y + pad_y + usable_h * (1.0 - v);
        [x, y]
    }

    #[must_use]
    pub fn pos_to_envelope_coords(plot: Rect, x: f32, y: f32) -> (f64, f64) {
        let pad_y = 14.0;
        let usable_h = (plot.size.y - pad_y * 2.0).max(16.0);
        let t = if plot.size.x > 1.0 {
            f64::from(((x - plot.origin.x) / plot.size.x).clamp(0.0, 1.0))
        } else {
            0.0
        };
        let v = f64::from((1.0 - (y - (plot.origin.y + pad_y)) / usable_h).clamp(0.0, 1.0));
        (t, v)
    }
}

pub fn apply_canvas_event(
    project_state: &mut ConvolutionReverbProjectState,
    ui_state: &mut IrEnvelopeWaterfallViewState,
    event: &IrCanvasEvent,
) {
    match *event {
        IrCanvasEvent::SelectViewMode(mode) => {
            ui_state.mode = mode;
        }
        IrCanvasEvent::DragAmpNode {
            index,
            time_norm,
            value_norm,
        } => {
            update_envelope_node(
                &mut project_state.sculpt.amp_envelope,
                index,
                time_norm,
                value_norm,
            );
        }
        IrCanvasEvent::DragFilterNode {
            index,
            time_norm,
            value_norm,
        } => {
            update_envelope_node(
                &mut project_state.sculpt.filter_envelope,
                index,
                time_norm,
                value_norm,
            );
        }
        IrCanvasEvent::AddEnvelopeNode {
            is_filter,
            time_norm,
            value_norm,
        } => {
            let list = if is_filter {
                &mut project_state.sculpt.filter_envelope
            } else {
                &mut project_state.sculpt.amp_envelope
            };
            if list.len() < MAX_ENVELOPE_NODES {
                list.push(EnvelopeNode::new(
                    time_norm.clamp(0.0, 1.0),
                    value_norm.clamp(0.0, 1.0),
                    0.0,
                ));
                list.sort_by(|a, b| a.time_norm.total_cmp(&b.time_norm));
            }
        }
        IrCanvasEvent::RemoveEnvelopeNode { is_filter, index } => {
            let list = if is_filter {
                &mut project_state.sculpt.filter_envelope
            } else {
                &mut project_state.sculpt.amp_envelope
            };
            if list.len() > 2 && index > 0 && index + 1 < list.len() {
                list.remove(index);
                ui_state.hovered_node = None;
                ui_state.dragging_node = None;
            }
        }
        IrCanvasEvent::MoveEarlyLateSplitMs(ms) => {
            if ms.is_finite() {
                project_state.sculpt.early_late_split_ms =
                    ms.clamp(MIN_EARLY_LATE_SPLIT_MS, MAX_EARLY_LATE_SPLIT_MS);
            }
        }
        IrCanvasEvent::AdjustPreDelayMs(ms) => {
            if ms.is_finite() {
                project_state.sculpt.pre_delay_ms = ms.clamp(MIN_PRE_DELAY_MS, MAX_PRE_DELAY_MS);
            }
        }
        IrCanvasEvent::ToggleReverse(reversed) => {
            project_state.sculpt.reverse = reversed;
        }
    }
}

fn update_envelope_node(nodes: &mut [EnvelopeNode], index: usize, time_norm: f64, value_norm: f64) {
    if index >= nodes.len() {
        return;
    }
    let last_idx = nodes.len().saturating_sub(1);
    let min_t = if index == 0 {
        0.0
    } else {
        (nodes[index - 1].time_norm + 0.01).min(1.0)
    };
    let max_t = if index == last_idx {
        1.0
    } else {
        (nodes[index + 1].time_norm - 0.01).max(0.0)
    };
    let clamped_t = if index == 0 {
        0.0
    } else if index == last_idx {
        1.0
    } else if time_norm.is_finite() {
        time_norm.clamp(min_t, max_t.max(min_t))
    } else {
        nodes[index].time_norm
    };
    let clamped_v = if value_norm.is_finite() {
        value_norm.clamp(0.0, 1.0)
    } else {
        nodes[index].value_norm
    };
    nodes[index].time_norm = clamped_t;
    nodes[index].value_norm = clamped_v;
}

#[must_use]
pub fn extract_ir_preview_peaks(ir: &TrueStereoIrBuffer, bin_count: usize) -> Vec<(f32, f32)> {
    if bin_count == 0 || ir.frame_count == 0 {
        return Vec::new();
    }
    let mut peaks = Vec::with_capacity(bin_count);
    let mut max_abs = 1e-6_f32;
    for b in 0..bin_count {
        let start = (b * ir.frame_count) / bin_count;
        let end = (((b + 1) * ir.frame_count) / bin_count)
            .max(start + 1)
            .min(ir.frame_count);
        let mut pk_l = 0.0_f32;
        let mut pk_r = 0.0_f32;
        for i in start..end {
            let l = ir
                .ll
                .get(i)
                .copied()
                .unwrap_or(0.0)
                .abs()
                .max(ir.rl.get(i).copied().unwrap_or(0.0).abs());
            let r = ir
                .rr
                .get(i)
                .copied()
                .unwrap_or(0.0)
                .abs()
                .max(ir.lr.get(i).copied().unwrap_or(0.0).abs());
            if l > pk_l {
                pk_l = l;
            }
            if r > pk_r {
                pk_r = r;
            }
        }
        if pk_l > max_abs {
            max_abs = pk_l;
        }
        if pk_r > max_abs {
            max_abs = pk_r;
        }
        peaks.push((pk_l, pk_r));
    }
    let inv = 1.0 / max_abs;
    for pair in &mut peaks {
        pair.0 = (pair.0 * inv).clamp(0.0, 1.0);
        pair.1 = (pair.1 * inv).clamp(0.0, 1.0);
    }
    peaks
}

#[derive(Debug, Clone)]
pub struct IrCanvasDemoBundle {
    pub project_state: ConvolutionReverbProjectState,
    pub slices: Vec<WaterfallSlice>,
    pub ir_preview_peaks: Vec<(f32, f32)>,
    pub telemetry: ReverbTelemetrySnapshot,
    pub ui_state: IrEnvelopeWaterfallViewState,
}

impl IrCanvasDemoBundle {
    #[must_use]
    pub fn concert_hall_demo(mode: IrCanvasViewMode) -> Self {
        let mut project_state = ConvolutionReverbProjectState::default_concert_hall();
        project_state.sculpt.pre_delay_ms = 28.0;
        project_state.sculpt.early_late_split_ms = 85.0;
        project_state.sculpt.amp_envelope = vec![
            EnvelopeNode::new(0.0, 0.96, 0.0),
            EnvelopeNode::new(0.14, 0.88, -0.15),
            EnvelopeNode::new(0.42, 0.62, -0.20),
            EnvelopeNode::new(0.75, 0.30, -0.10),
            EnvelopeNode::new(1.0, 0.05, 0.0),
        ];
        project_state.sculpt.filter_envelope = vec![
            EnvelopeNode::new(0.0, 0.92, 0.0),
            EnvelopeNode::new(0.28, 0.76, -0.10),
            EnvelopeNode::new(0.65, 0.44, -0.15),
            EnvelopeNode::new(1.0, 0.22, 0.0),
        ];

        let synth_room = SynthRoomSpec {
            length_m: project_state.room.length_m,
            width_m: project_state.room.width_m,
            height_m: project_state.room.height_m,
            source_pos_m: project_state.room.source_pos_m,
            listener_pos_m: project_state.room.listener_pos_m,
            listener_ear_spacing_m: project_state.room.listener_ear_spacing_m,
            walls: project_state
                .room
                .walls
                .map(|w| SynthSurfaceAbsorption6Band::from_alpha(w.alpha)),
            air_absorption_scale: project_state.room.air_absorption_scale,
            diffusion_pct: project_state.room.diffusion_pct,
            seed: project_state.room.seed,
        };
        let synth_sculpt = SynthSculptParams {
            pre_delay_ms: project_state.sculpt.pre_delay_ms,
            time_stretch_ratio: project_state.sculpt.time_stretch_ratio,
            reverse: project_state.sculpt.reverse,
            early_late_split_ms: project_state.sculpt.early_late_split_ms,
            early_gain_db: project_state.sculpt.early_gain_db,
            late_gain_db: project_state.sculpt.late_gain_db,
            stereo_width_pct: project_state.sculpt.stereo_width_pct,
            high_cut_hz: project_state.sculpt.high_cut_hz,
            low_cut_hz: project_state.sculpt.low_cut_hz,
            amp_envelope: project_state
                .sculpt
                .amp_envelope
                .iter()
                .map(|n| SynthEnvelopeNode {
                    time_norm: n.time_norm,
                    value_norm: n.value_norm,
                    curve: n.curve,
                })
                .collect(),
            filter_envelope: project_state
                .sculpt
                .filter_envelope
                .iter()
                .map(|n| SynthEnvelopeNode {
                    time_norm: n.time_norm,
                    value_norm: n.value_norm,
                    curve: n.curve,
                })
                .collect(),
        };

        let (slices, ir_preview_peaks, active_ir_frames) =
            match synthesize_room_ir(&synth_room, &synth_sculpt, 24_000, 2.2) {
                Ok(ir) => {
                    let s = extract_waterfall_slices(&ir, 20);
                    let p = extract_ir_preview_peaks(&ir, 96);
                    let frames = ir.frame_count;
                    (s, p, frames)
                }
                Err(_) => (Vec::new(), Vec::new(), 0),
            };

        let telemetry = ReverbTelemetrySnapshot {
            wet_peak_l_db: -9.8,
            wet_peak_r_db: -10.6,
            ducking_gain_reduction_db: 4.8,
            active_crossfade_norm: 0.85,
            active_ir_frames,
            cpu_load_pct: 5.4,
        };

        let ui_state = IrEnvelopeWaterfallViewState {
            mode,
            hovered_node: Some((false, 2)),
            dragging_node: None,
            show_early_late_divider: true,
            zoom_time_norm: 1.0,
        };

        Self {
            project_state,
            slices,
            ir_preview_peaks,
            telemetry,
            ui_state,
        }
    }
}
