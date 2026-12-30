use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_dsp::nodes::granular::{
    GranularBuiltinSource, GranularCloudSnapshot, GranularParams, GranularSourceBuffer,
    GranularWindowKind, MAX_GRAINS, evaluate_window,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::synth_visualizers::copy::{
    COPY_GR_ACC_CANVAS, COPY_GR_DRAG_HINT, COPY_GR_FREEZE_OFF, COPY_GR_FREEZE_ON,
    COPY_GR_LABEL_ACTIVE_GRAINS, COPY_GR_LABEL_POSITION, COPY_GR_LABEL_SOURCE, COPY_GR_LABEL_SPRAY,
    COPY_GR_LABEL_WINDOW, COPY_GR_RESET, COPY_GR_SECTION_TITLE, COPY_GR_WINDOW_PREVIEW,
    granular_source_label, granular_window_label,
};

pub const GRANULAR_WAVEFORM_POINTS: usize = 128;
pub const GRANULAR_WINDOW_PREVIEW_POINTS: usize = 48;
pub const GRANULAR_CLOUD_MAX_PRIMITIVES: usize = 96;

const ALL_BUILTIN_SOURCES: [GranularBuiltinSource; 4] = [
    GranularBuiltinSource::HarmonicPad,
    GranularBuiltinSource::BellChord,
    GranularBuiltinSource::WarmSaw,
    GranularBuiltinSource::PureSine440,
];

const fn gr_key(name: &str) -> u64 {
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

pub const KEY_GRANULAR_PANEL: u64 = gr_key("daw_synth_viz_gr_panel");
pub const KEY_GRANULAR_CANVAS: u64 = gr_key("daw_synth_viz_gr_canvas");

#[derive(Debug, Clone, PartialEq)]
pub enum GranularCloudAction {
    SetSourceKind(GranularBuiltinSource),
    CycleSourceKind,
    SetWindowKind(GranularWindowKind),
    CycleWindowKind,
    SetPosition(f64),
    SetSprayPos(f64),
    ToggleFreeze,
    SetFreeze(bool),
    UpdateCloudSnapshot(Box<GranularCloudSnapshot>),
    BeginCanvasDrag { pointer: Vec2, canvas_rect: Rect },
    UpdateCanvasDrag { pointer: Vec2, canvas_rect: Rect },
    EndCanvasDrag,
    ResetDefaults,
}

#[derive(Debug, Clone)]
pub struct GranularCloudVisualizerState {
    pub source_kind: GranularBuiltinSource,
    pub params: GranularParams,
    pub cloud: GranularCloudSnapshot,
    pub drag_active: bool,
    waveform_peaks: [f32; GRANULAR_WAVEFORM_POINTS],
}

impl Default for GranularCloudVisualizerState {
    fn default() -> Self {
        let mut state = Self {
            source_kind: GranularBuiltinSource::HarmonicPad,
            params: GranularParams::default(),
            cloud: GranularCloudSnapshot::empty(),
            drag_active: false,
            waveform_peaks: [0.0; GRANULAR_WAVEFORM_POINTS],
        };
        let buffer = GranularSourceBuffer::from_builtin(state.source_kind, 48_000.0, 1.5);
        state.set_source_buffer(&buffer);
        state.cloud.playhead_position = state.params.position as f32;
        state
    }
}

impl GranularCloudVisualizerState {
    pub fn set_source_buffer(&mut self, buffer: &GranularSourceBuffer) {
        extract_waveform_peaks(buffer, &mut self.waveform_peaks);
    }

    pub fn waveform_peaks(&self) -> &[f32; GRANULAR_WAVEFORM_POINTS] {
        &self.waveform_peaks
    }

    pub fn apply_action(&mut self, action: GranularCloudAction) -> bool {
        match action {
            GranularCloudAction::SetSourceKind(kind) => {
                if self.source_kind == kind {
                    return false;
                }
                self.source_kind = kind;
                let buffer = GranularSourceBuffer::from_builtin(kind, 48_000.0, 1.5);
                self.set_source_buffer(&buffer);
                true
            }
            GranularCloudAction::CycleSourceKind => {
                let pos = ALL_BUILTIN_SOURCES
                    .iter()
                    .position(|&s| s == self.source_kind)
                    .unwrap_or(0);
                let next = ALL_BUILTIN_SOURCES[(pos + 1) % ALL_BUILTIN_SOURCES.len()];
                self.source_kind = next;
                let buffer = GranularSourceBuffer::from_builtin(next, 48_000.0, 1.5);
                self.set_source_buffer(&buffer);
                true
            }
            GranularCloudAction::SetWindowKind(kind) => {
                if self.params.window_kind == kind {
                    return false;
                }
                self.params.window_kind = kind;
                true
            }
            GranularCloudAction::CycleWindowKind => {
                let pos = GranularWindowKind::ALL
                    .iter()
                    .position(|&w| w == self.params.window_kind)
                    .unwrap_or(0);
                self.params.window_kind =
                    GranularWindowKind::ALL[(pos + 1) % GranularWindowKind::ALL.len()];
                true
            }
            GranularCloudAction::SetPosition(value) => {
                let next = clamp_unit(value, self.params.position);
                if (next - self.params.position).abs() < 1e-6 {
                    return false;
                }
                self.params.position = next;
                self.cloud.playhead_position = next as f32;
                true
            }
            GranularCloudAction::SetSprayPos(value) => {
                let next = clamp_unit(value, self.params.spray_pos).min(0.5);
                if (next - self.params.spray_pos).abs() < 1e-6 {
                    return false;
                }
                self.params.spray_pos = next;
                true
            }
            GranularCloudAction::ToggleFreeze => {
                self.params.freeze = !self.params.freeze;
                self.cloud.frozen = self.params.freeze;
                true
            }
            GranularCloudAction::SetFreeze(frozen) => {
                if self.params.freeze == frozen && self.cloud.frozen == frozen {
                    return false;
                }
                self.params.freeze = frozen;
                self.cloud.frozen = frozen;
                true
            }
            GranularCloudAction::UpdateCloudSnapshot(snapshot) => {
                self.cloud = *snapshot;
                self.params.freeze = self.cloud.frozen;
                true
            }
            GranularCloudAction::BeginCanvasDrag {
                pointer,
                canvas_rect,
            } => {
                if canvas_rect.size.x <= 1.0 {
                    return false;
                }
                self.drag_active = true;
                let norm_x = f64::from((pointer.x - canvas_rect.origin.x) / canvas_rect.size.x)
                    .clamp(0.0, 1.0);
                self.params.position = norm_x;
                self.cloud.playhead_position = norm_x as f32;
                true
            }
            GranularCloudAction::UpdateCanvasDrag {
                pointer,
                canvas_rect,
            } => {
                if !self.drag_active || canvas_rect.size.x <= 1.0 {
                    return false;
                }
                let norm_x = f64::from((pointer.x - canvas_rect.origin.x) / canvas_rect.size.x)
                    .clamp(0.0, 1.0);
                if (norm_x - self.params.position).abs() < 1e-6 {
                    return false;
                }
                self.params.position = norm_x;
                self.cloud.playhead_position = norm_x as f32;
                true
            }
            GranularCloudAction::EndCanvasDrag => {
                if !self.drag_active {
                    return false;
                }
                self.drag_active = false;
                true
            }
            GranularCloudAction::ResetDefaults => {
                *self = Self::default();
                true
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularCloudViewProps {
    pub theme: ThemeKind,
    pub canvas_size: Vec2,
    pub scale_factor: f32,
}

fn clamp_unit(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback.clamp(0.0, 1.0)
    }
}

fn extract_waveform_peaks(
    buffer: &GranularSourceBuffer,
    out: &mut [f32; GRANULAR_WAVEFORM_POINTS],
) {
    let frames = buffer.frame_count();
    if frames == 0 {
        out.fill(0.0);
        return;
    }
    let samples_per_bin = 8_usize;
    let bin_span = (frames as f64) / (GRANULAR_WAVEFORM_POINTS as f64);
    for (bin_idx, slot) in out.iter_mut().enumerate() {
        let start = (bin_idx as f64) * bin_span;
        let mut peak = 0.0_f64;
        for step in 0..samples_per_bin {
            let pos = start + bin_span * ((step as f64) / (samples_per_bin as f64));
            let (l, r) = buffer.sample_hermite_stereo(pos);
            let mag = 0.5 * (l.abs() + r.abs());
            if mag.is_finite() {
                peak = peak.max(mag);
            }
        }
        *slot = peak.clamp(0.0, 1.0) as f32;
    }
}

pub fn build_granular_draw_commands(
    state: &GranularCloudVisualizerState,
    canvas_size: Vec2,
    theme: ThemeKind,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(240.0);
    let h = canvas_size.y.max(120.0);
    let dark = matches!(theme, ThemeKind::Dark);

    let bg = if dark {
        Draw2dColor::Rgba([17, 21, 29, 255])
    } else {
        Draw2dColor::Rgba([244, 247, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([44, 54, 72, 255])
    } else {
        Draw2dColor::Rgba([198, 208, 224, 255])
    };
    let wave_color = if dark {
        Draw2dColor::Rgba([94, 128, 168, 210])
    } else {
        Draw2dColor::Rgba([100, 124, 158, 200])
    };
    let spray_fill = if dark {
        Draw2dColor::Rgba([56, 189, 248, 34])
    } else {
        Draw2dColor::Rgba([14, 165, 233, 28])
    };
    let playhead_color = if state.params.freeze || state.cloud.frozen {
        if dark {
            Draw2dColor::Rgba([96, 165, 250, 255])
        } else {
            Draw2dColor::Rgba([37, 99, 235, 255])
        }
    } else if dark {
        Draw2dColor::Rgba([52, 211, 153, 255])
    } else {
        Draw2dColor::Rgba([5, 150, 105, 255])
    };
    let grain_fwd = if dark {
        Draw2dColor::Rgba([56, 189, 248, 240])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 240])
    };
    let grain_rev = if dark {
        Draw2dColor::Rgba([251, 146, 60, 240])
    } else {
        Draw2dColor::Rgba([234, 88, 12, 240])
    };
    let inset_bg = if dark {
        Draw2dColor::Rgba([24, 30, 42, 235])
    } else {
        Draw2dColor::Rgba([232, 238, 248, 235])
    };
    let window_stroke = if dark {
        Draw2dColor::Rgba([167, 139, 250, 255])
    } else {
        Draw2dColor::Rgba([124, 58, 237, 255])
    };
    let label_color = if dark {
        Draw2dColor::Rgba([176, 190, 212, 255])
    } else {
        Draw2dColor::Rgba([62, 76, 98, 255])
    };

    let mut cmds = Vec::with_capacity(80);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = 14.0;
    let pad_top = 22.0;
    let pad_bottom = 14.0;
    let plot_w = (w - pad_x * 2.0).max(80.0);
    let plot_h = (h - pad_top - pad_bottom).max(56.0);
    let mid_y = pad_top + plot_h * 0.5;
    let amp_h = plot_h * 0.44;

    let playhead_norm = state.cloud.playhead_position.clamp(0.0, 1.0);
    let spray_half = (state.params.spray_pos as f32).clamp(0.0, 0.5);
    let spray_start_x = pad_x + (playhead_norm - spray_half).clamp(0.0, 1.0) * plot_w;
    let spray_end_x = pad_x + (playhead_norm + spray_half).clamp(0.0, 1.0) * plot_w;
    if spray_end_x - spray_start_x > 1.0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(spray_start_x, pad_top, spray_end_x - spray_start_x, plot_h),
            fill: spray_fill,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.85,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad_x, mid_y),
        end: Vec2::new(pad_x + plot_w, mid_y),
        color: border,
        width: 1.0,
        opacity: 0.65,
    });

    let mut upper_pts = Vec::with_capacity(GRANULAR_WAVEFORM_POINTS);
    let mut lower_pts = Vec::with_capacity(GRANULAR_WAVEFORM_POINTS);
    let denom = (GRANULAR_WAVEFORM_POINTS - 1) as f32;
    for (idx, &peak) in state.waveform_peaks.iter().enumerate() {
        let x = pad_x + ((idx as f32) / denom) * plot_w;
        let offset = peak.clamp(0.0, 1.0) * amp_h;
        upper_pts.push(Vec2::new(x, mid_y - offset));
        lower_pts.push(Vec2::new(x, mid_y + offset));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: upper_pts,
        color: wave_color,
        width: 1.3,
        closed: false,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Polyline {
        points: lower_pts,
        color: wave_color,
        width: 1.3,
        closed: false,
        opacity: 0.85,
    });

    let playhead_x = pad_x + playhead_norm * plot_w;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, pad_top),
        end: Vec2::new(playhead_x, pad_top + plot_h),
        color: playhead_color,
        width: 1.8,
        opacity: 0.95,
    });

    for cursor in state.cloud.active_cursors().iter().take(MAX_GRAINS) {
        let gx = pad_x + cursor.normalized_position.clamp(0.0, 1.0) * plot_w;
        let gy = mid_y + cursor.pan.clamp(-1.0, 1.0) * (amp_h * 0.85);
        let env = evaluate_window(
            state.params.window_kind,
            f64::from(cursor.life_progress.clamp(0.0, 1.0)),
        ) as f32;
        let radius = 2.0 + env * 3.8;
        let opacity = (0.28 + env * 0.72).clamp(0.2, 1.0);
        let color = if cursor.reversed {
            grain_rev
        } else {
            grain_fwd
        };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(gx, gy),
            radius,
            fill: color,
            stroke: bg,
            stroke_width: 0.8,
            opacity,
        });
    }

    let inset_w = 104.0_f32.min(plot_w * 0.34);
    let inset_h = 44.0_f32.min(plot_h * 0.48);
    let inset_rect = Rect::new(w - pad_x - inset_w, pad_top + 2.0, inset_w, inset_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: inset_rect,
        radii: [4.0; 4],
        fill: inset_bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 0.94,
    });

    let mut win_pts = Vec::with_capacity(GRANULAR_WINDOW_PREVIEW_POINTS);
    let win_pad_x = 6.0;
    let win_pad_top = 14.0;
    let win_pad_bottom = 5.0;
    let win_w = (inset_rect.size.x - win_pad_x * 2.0).max(20.0);
    let win_h = (inset_rect.size.y - win_pad_top - win_pad_bottom).max(12.0);
    let win_denom = (GRANULAR_WINDOW_PREVIEW_POINTS - 1) as f64;
    for i in 0..GRANULAR_WINDOW_PREVIEW_POINTS {
        let phase = (i as f64) / win_denom;
        let amp = evaluate_window(state.params.window_kind, phase) as f32;
        let x = inset_rect.origin.x + win_pad_x + (phase as f32) * win_w;
        let y = inset_rect.origin.y + win_pad_top + (1.0 - amp) * win_h;
        win_pts.push(Vec2::new(x, y));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: win_pts,
        color: window_stroke,
        width: 1.7,
        closed: false,
        opacity: 0.95,
    });
    cmds.push(
        Draw2dCommand::text(
            Rect::new(
                inset_rect.origin.x + 5.0,
                inset_rect.origin.y + 2.0,
                (inset_rect.size.x - 10.0).max(24.0),
                11.0,
            ),
            format!(
                "{COPY_GR_WINDOW_PREVIEW}·{}",
                granular_window_label(state.params.window_kind)
            ),
            8.5,
            label_color,
        )
        .with_opacity(0.9),
    );

    let header_caption = format!(
        "{} · {} {:.0}% · {} {}",
        granular_source_label(state.source_kind),
        COPY_GR_LABEL_POSITION,
        f64::from(playhead_norm) * 100.0,
        COPY_GR_LABEL_ACTIVE_GRAINS,
        state.cloud.active_count.min(MAX_GRAINS),
    );
    cmds.push(
        Draw2dCommand::text(
            Rect::new(12.0, 5.0, (w - 24.0).max(120.0), 13.0),
            header_caption,
            10.0,
            label_color,
        )
        .with_opacity(0.92),
    );

    cmds
}

pub fn build_granular_cloud_panel(
    state: &GranularCloudVisualizerState,
    props: GranularCloudViewProps,
    view: &mut ViewBuilder<'_>,
) {
    let canvas_w = props.canvas_size.x.max(240.0);
    let canvas_h = props.canvas_size.y.max(120.0);
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(canvas_w + 16.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_GRANULAR_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ui_key!("daw_synth_viz_gr_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_synth_viz_gr_title"),
                COPY_GR_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            let src_btn = ButtonDesc::new(
                Rect::ZERO,
                format!(
                    "{COPY_GR_LABEL_SOURCE}：{}",
                    granular_source_label(state.source_kind)
                ),
            )
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("切换颗粒源波形素材");
            row.button_action(
                ui_key!("daw_synth_viz_gr_source_btn"),
                src_btn,
                GranularCloudAction::CycleSourceKind,
            );
            let win_btn = ButtonDesc::new(
                Rect::ZERO,
                format!(
                    "{COPY_GR_LABEL_WINDOW}：{}",
                    granular_window_label(state.params.window_kind)
                ),
            )
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("切换颗粒包络窗函数");
            row.button_action(
                ui_key!("daw_synth_viz_gr_window_btn"),
                win_btn,
                GranularCloudAction::CycleWindowKind,
            );
            let freeze_label = if state.params.freeze || state.cloud.frozen {
                COPY_GR_FREEZE_ON
            } else {
                COPY_GR_FREEZE_OFF
            };
            let freeze_btn = ButtonDesc::new(Rect::ZERO, freeze_label)
                .with_variant(if state.params.freeze || state.cloud.frozen {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(format!("切换颗粒冻结状态，当前{freeze_label}"));
            row.button_action(
                ui_key!("daw_synth_viz_gr_freeze_btn"),
                freeze_btn,
                GranularCloudAction::ToggleFreeze,
            );
            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_GR_RESET)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("恢复颗粒云默认视图");
            row.button_action(
                ui_key!("daw_synth_viz_gr_reset_btn"),
                reset_btn,
                GranularCloudAction::ResetDefaults,
            );
        });

        let cmds = build_granular_draw_commands(state, Vec2::new(canvas_w, canvas_h), props.theme);
        panel.canvas_draw_list(
            KEY_GRANULAR_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_GRANULAR_CANVAS, Role::Canvas, COPY_GR_ACC_CANVAS);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ui_key!("daw_synth_viz_gr_footer"), footer_desc, |row| {
            row.badge(
                ui_key!("daw_synth_viz_gr_pos_badge"),
                BadgeDesc::label(format!(
                    "{COPY_GR_LABEL_POSITION} {:.0}%",
                    state.params.position * 100.0
                )),
            );
            row.badge(
                ui_key!("daw_synth_viz_gr_spray_badge"),
                BadgeDesc::label(format!(
                    "{COPY_GR_LABEL_SPRAY} ±{:.0}%",
                    state.params.spray_pos * 100.0
                )),
            );
            row.badge(
                ui_key!("daw_synth_viz_gr_count_badge"),
                BadgeDesc::label(format!(
                    "{COPY_GR_LABEL_ACTIVE_GRAINS} {}",
                    state.cloud.active_count.min(MAX_GRAINS)
                )),
            );
        });

        panel.text(
            ui_key!("daw_synth_viz_gr_hint"),
            COPY_GR_DRAG_HINT,
            TextStyle::sized(10.5),
        );
        panel.declare_semantic(KEY_GRANULAR_PANEL, Role::Group, COPY_GR_SECTION_TITLE);
    });
}
