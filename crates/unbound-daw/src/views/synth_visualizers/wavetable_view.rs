use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_dsp::nodes::wavetable::{
    WAVETABLE_FRAME_LEN, WAVETABLE_FRAMES_PER_BANK, WarpMode, WavetableBank, WavetableBankKind,
    WavetableLibrary, apply_post_warp_shaping, warp_phase_and_freq_scale,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::synth_visualizers::copy::{
    COPY_WT_ACC_CANVAS, COPY_WT_DRAG_HINT, COPY_WT_LABEL_BANK, COPY_WT_LABEL_MOD_OFFSET,
    COPY_WT_LABEL_MORPH, COPY_WT_LABEL_WARP, COPY_WT_MODE_2D, COPY_WT_MODE_3D, COPY_WT_RESET,
    COPY_WT_SECTION_TITLE, warp_mode_label, wavetable_bank_label,
};

pub const WAVETABLE_PREVIEW_POINTS: usize = 128;
pub const WAVETABLE_3D_MAX_PRIMITIVES: usize = 40;
pub const WAVETABLE_2D_MAX_PRIMITIVES: usize = 32;

const ALL_WARP_MODES: [WarpMode; 6] = [
    WarpMode::None,
    WarpMode::BendPlus,
    WarpMode::BendMinus,
    WarpMode::Asym,
    WarpMode::Fold,
    WarpMode::HardSync,
];

const fn wt_key(name: &str) -> u64 {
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

pub const KEY_WAVETABLE_PANEL: u64 = wt_key("daw_synth_viz_wt_panel");
pub const KEY_WAVETABLE_CANVAS: u64 = wt_key("daw_synth_viz_wt_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WavetableRenderMode {
    Contour2D,
    #[default]
    Isometric3D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WavetableCacheKey {
    pub bank_kind: WavetableBankKind,
    pub warp_mode: WarpMode,
    pub warp_amount_q: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WavetableDragAnchor {
    pub start_pointer: Vec2,
    pub start_morph: f64,
    pub start_warp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WavetableVisualizerAction {
    SetBank(WavetableBankKind),
    CycleBank,
    SetRenderMode(WavetableRenderMode),
    ToggleRenderMode,
    SetMorph(f64),
    SetModulatedMorph(Option<f64>),
    SetWarpMode(WarpMode),
    CycleWarpMode,
    SetWarpAmount(f64),
    BeginCanvasDrag {
        pointer: Vec2,
        canvas_rect: Rect,
    },
    UpdateCanvasDrag {
        pointer: Vec2,
        canvas_rect: Rect,
        fine_tune: bool,
    },
    EndCanvasDrag,
    ResetDefaults,
}

#[derive(Debug, Clone)]
pub struct WavetableVisualizerState {
    pub bank_kind: WavetableBankKind,
    pub render_mode: WavetableRenderMode,
    pub morph: f64,
    pub modulated_morph: Option<f64>,
    pub warp_mode: WarpMode,
    pub warp_amount: f64,
    pub drag_anchor: Option<WavetableDragAnchor>,
    cache_key: Option<WavetableCacheKey>,
    cached_frames: [[f32; WAVETABLE_PREVIEW_POINTS]; WAVETABLE_FRAMES_PER_BANK],
    cache_rebuilds: u64,
}

impl Default for WavetableVisualizerState {
    fn default() -> Self {
        let mut state = Self {
            bank_kind: WavetableBankKind::BasicAnalog,
            render_mode: WavetableRenderMode::Isometric3D,
            morph: 0.35,
            modulated_morph: None,
            warp_mode: WarpMode::None,
            warp_amount: 0.0,
            drag_anchor: None,
            cache_key: None,
            cached_frames: [[0.0; WAVETABLE_PREVIEW_POINTS]; WAVETABLE_FRAMES_PER_BANK],
            cache_rebuilds: 0,
        };
        state.refresh_cache();
        state
    }
}

impl WavetableVisualizerState {
    pub fn current_cache_key(&self) -> WavetableCacheKey {
        WavetableCacheKey {
            bank_kind: self.bank_kind,
            warp_mode: self.warp_mode,
            warp_amount_q: quantize_warp_amount(self.warp_amount),
        }
    }

    pub const fn cache_rebuilds(&self) -> u64 {
        self.cache_rebuilds
    }

    pub fn effective_morph(&self) -> f64 {
        self.modulated_morph.unwrap_or(self.morph).clamp(0.0, 1.0)
    }

    pub fn refresh_cache(&mut self) {
        let desired = self.current_cache_key();
        if self.cache_key == Some(desired) {
            return;
        }
        let library = WavetableLibrary::shared();
        let bank = library.bank(self.bank_kind);
        self.rebuild_frames_from_bank(bank, desired);
    }

    pub fn rebuild_frames_from_bank(&mut self, bank: &WavetableBank, key: WavetableCacheKey) {
        let warp_amt = f64::from(key.warp_amount_q) / 100.0;
        let frame_count = bank.frame_count().min(WAVETABLE_FRAMES_PER_BANK);
        for (frame_idx, slot) in self.cached_frames.iter_mut().enumerate().take(frame_count) {
            if let Some(base_table) = bank.frame_base_table(frame_idx) {
                downsample_warped_frame(base_table, key.warp_mode, warp_amt, slot);
            }
        }
        self.cache_key = Some(key);
        self.cache_rebuilds = self.cache_rebuilds.saturating_add(1);
    }

    pub fn cached_frames(&self) -> &[[f32; WAVETABLE_PREVIEW_POINTS]; WAVETABLE_FRAMES_PER_BANK] {
        &self.cached_frames
    }

    pub fn interpolate_slice(&self, morph: f64, out: &mut [f32; WAVETABLE_PREVIEW_POINTS]) {
        let max_idx = WAVETABLE_FRAMES_PER_BANK - 1;
        let scaled = morph.clamp(0.0, 1.0) * (max_idx as f64);
        let idx_a = (scaled.floor() as usize).min(max_idx);
        let idx_b = (idx_a + 1).min(max_idx);
        let frac = (scaled - (idx_a as f64)).clamp(0.0, 1.0) as f32;
        let frame_a = &self.cached_frames[idx_a];
        let frame_b = &self.cached_frames[idx_b];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = frame_a[i] + (frame_b[i] - frame_a[i]) * frac;
        }
    }

    pub fn apply_action(&mut self, action: WavetableVisualizerAction) -> bool {
        match action {
            WavetableVisualizerAction::SetBank(kind) => {
                if self.bank_kind == kind {
                    return false;
                }
                self.bank_kind = kind;
                self.refresh_cache();
                true
            }
            WavetableVisualizerAction::CycleBank => {
                let next_idx = (self.bank_kind.index() + 1) % WavetableBankKind::ALL.len();
                self.bank_kind = WavetableBankKind::from_index(next_idx);
                self.refresh_cache();
                true
            }
            WavetableVisualizerAction::SetRenderMode(mode) => {
                if self.render_mode == mode {
                    return false;
                }
                self.render_mode = mode;
                true
            }
            WavetableVisualizerAction::ToggleRenderMode => {
                self.render_mode = match self.render_mode {
                    WavetableRenderMode::Contour2D => WavetableRenderMode::Isometric3D,
                    WavetableRenderMode::Isometric3D => WavetableRenderMode::Contour2D,
                };
                true
            }
            WavetableVisualizerAction::SetMorph(value) => {
                let next = clamp_unit(value, self.morph);
                if (next - self.morph).abs() < 1e-6 {
                    return false;
                }
                self.morph = next;
                true
            }
            WavetableVisualizerAction::SetModulatedMorph(opt) => {
                let sanitized = opt.map(|v| clamp_unit(v, self.morph));
                if self.modulated_morph == sanitized {
                    return false;
                }
                self.modulated_morph = sanitized;
                true
            }
            WavetableVisualizerAction::SetWarpMode(mode) => {
                if self.warp_mode == mode {
                    return false;
                }
                self.warp_mode = mode;
                self.refresh_cache();
                true
            }
            WavetableVisualizerAction::CycleWarpMode => {
                let pos = ALL_WARP_MODES
                    .iter()
                    .position(|&m| m == self.warp_mode)
                    .unwrap_or(0);
                self.warp_mode = ALL_WARP_MODES[(pos + 1) % ALL_WARP_MODES.len()];
                self.refresh_cache();
                true
            }
            WavetableVisualizerAction::SetWarpAmount(value) => {
                let next = clamp_unit(value, self.warp_amount);
                if (next - self.warp_amount).abs() < 1e-6 {
                    return false;
                }
                self.warp_amount = next;
                self.refresh_cache();
                true
            }
            WavetableVisualizerAction::BeginCanvasDrag {
                pointer,
                canvas_rect,
            } => {
                if canvas_rect.size.x <= 1.0 || canvas_rect.size.y <= 1.0 {
                    return false;
                }
                self.drag_anchor = Some(WavetableDragAnchor {
                    start_pointer: pointer,
                    start_morph: self.morph,
                    start_warp: self.warp_amount,
                });
                true
            }
            WavetableVisualizerAction::UpdateCanvasDrag {
                pointer,
                canvas_rect,
                fine_tune,
            } => {
                let Some(anchor) = self.drag_anchor else {
                    return false;
                };
                if canvas_rect.size.x <= 1.0 || canvas_rect.size.y <= 1.0 {
                    return false;
                }
                let scale = if fine_tune { 0.2 } else { 1.0 };
                let dx = f64::from(pointer.x - anchor.start_pointer.x)
                    / f64::from(canvas_rect.size.x.max(1.0));
                let dy = f64::from(anchor.start_pointer.y - pointer.y)
                    / f64::from(canvas_rect.size.y.max(1.0));
                let next_morph = (anchor.start_morph + dy * scale).clamp(0.0, 1.0);
                let next_warp = (anchor.start_warp + dx * scale).clamp(0.0, 1.0);
                let changed = (next_morph - self.morph).abs() > 1e-6
                    || (next_warp - self.warp_amount).abs() > 1e-6;
                self.morph = next_morph;
                self.warp_amount = next_warp;
                if changed {
                    self.refresh_cache();
                }
                changed
            }
            WavetableVisualizerAction::EndCanvasDrag => {
                if self.drag_anchor.is_none() {
                    return false;
                }
                self.drag_anchor = None;
                true
            }
            WavetableVisualizerAction::ResetDefaults => {
                self.bank_kind = WavetableBankKind::BasicAnalog;
                self.render_mode = WavetableRenderMode::Isometric3D;
                self.morph = 0.35;
                self.modulated_morph = None;
                self.warp_mode = WarpMode::None;
                self.warp_amount = 0.0;
                self.drag_anchor = None;
                self.refresh_cache();
                true
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WavetableViewProps {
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

fn quantize_warp_amount(amount: f64) -> u16 {
    let clamped = if amount.is_finite() {
        amount.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (clamped * 100.0).round() as u16
}

fn downsample_warped_frame(
    base_table: &[f64],
    warp_mode: WarpMode,
    warp_amount: f64,
    out: &mut [f32; WAVETABLE_PREVIEW_POINTS],
) {
    let table_len = base_table.len().min(WAVETABLE_FRAME_LEN);
    if table_len == 0 {
        out.fill(0.0);
        return;
    }
    let denom = (WAVETABLE_PREVIEW_POINTS.saturating_sub(1)).max(1) as f64;
    for (i, slot) in out.iter_mut().enumerate() {
        let phase = (i as f64) / denom;
        let (warped_phase, _freq_scale, window) =
            warp_phase_and_freq_scale(phase, warp_mode, warp_amount);
        let pos = warped_phase.rem_euclid(1.0) * (table_len as f64);
        let idx0 = (pos.floor() as usize) % table_len;
        let idx1 = (idx0 + 1) % table_len;
        let frac = (pos - pos.floor()).clamp(0.0, 1.0);
        let raw = base_table[idx0] + (base_table[idx1] - base_table[idx0]) * frac;
        let shaped = apply_post_warp_shaping(raw * window, warp_mode, warp_amount);
        *slot = if shaped.is_finite() {
            shaped.clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
    }
}

pub fn build_wavetable_draw_commands(
    state: &WavetableVisualizerState,
    canvas_size: Vec2,
    theme: ThemeKind,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(220.0);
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
    let grid = if dark {
        Draw2dColor::Rgba([46, 58, 78, 160])
    } else {
        Draw2dColor::Rgba([188, 198, 214, 165])
    };
    let accent_core = if dark {
        Draw2dColor::Rgba([56, 189, 248, 255])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 255])
    };
    let accent_glow = if dark {
        Draw2dColor::Rgba([125, 211, 252, 110])
    } else {
        Draw2dColor::Rgba([14, 165, 233, 95])
    };
    let ghost_color = if dark {
        Draw2dColor::Rgba([245, 158, 11, 165])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 165])
    };
    let label_color = if dark {
        Draw2dColor::Rgba([180, 194, 216, 255])
    } else {
        Draw2dColor::Rgba([60, 74, 96, 255])
    };

    let mut cmds = Vec::with_capacity(24);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let live_morph = state.effective_morph();
    let mut live_slice = [0.0_f32; WAVETABLE_PREVIEW_POINTS];
    state.interpolate_slice(live_morph, &mut live_slice);

    let has_mod_ghost = state
        .modulated_morph
        .is_some_and(|m| (m - state.morph).abs() > 0.005);

    match state.render_mode {
        WavetableRenderMode::Contour2D => {
            let pad_x = 16.0;
            let pad_top = 24.0;
            let pad_bottom = 18.0;
            let plot_w = (w - pad_x * 2.0).max(64.0);
            let plot_h = (h - pad_top - pad_bottom).max(48.0);
            let mid_y = pad_top + plot_h * 0.5;
            let amp_h = plot_h * 0.44;

            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(pad_x, mid_y),
                end: Vec2::new(pad_x + plot_w, mid_y),
                color: grid,
                width: 1.0,
                opacity: 0.75,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(pad_x, mid_y - amp_h),
                end: Vec2::new(pad_x + plot_w, mid_y - amp_h),
                color: grid,
                width: 0.8,
                opacity: 0.45,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(pad_x, mid_y + amp_h),
                end: Vec2::new(pad_x + plot_w, mid_y + amp_h),
                color: grid,
                width: 0.8,
                opacity: 0.45,
            });

            if has_mod_ghost {
                let mut base_slice = [0.0_f32; WAVETABLE_PREVIEW_POINTS];
                state.interpolate_slice(state.morph, &mut base_slice);
                cmds.push(Draw2dCommand::Polyline {
                    points: map_2d_points(&base_slice, pad_x, plot_w, mid_y, amp_h),
                    color: ghost_color,
                    width: 1.4,
                    closed: false,
                    opacity: 0.75,
                });
            }

            let live_points = map_2d_points(&live_slice, pad_x, plot_w, mid_y, amp_h);
            cmds.push(Draw2dCommand::Polyline {
                points: live_points.clone(),
                color: accent_glow,
                width: 4.5,
                closed: false,
                opacity: 0.6,
            });
            cmds.push(Draw2dCommand::Polyline {
                points: live_points,
                color: accent_core,
                width: 2.0,
                closed: false,
                opacity: 1.0,
            });
        }
        WavetableRenderMode::Isometric3D => {
            let pad_left = 18.0;
            let pad_right = 22.0;
            let pad_top = 26.0;
            let pad_bottom = 18.0;
            let avail_w = (w - pad_left - pad_right).max(80.0);
            let avail_h = (h - pad_top - pad_bottom).max(60.0);

            let depth_dx = (avail_w * 0.20).min(72.0);
            let depth_dy = (avail_h * 0.46).min(96.0);
            let slice_w = (avail_w - depth_dx).max(60.0);
            let amp_h = (avail_h - depth_dy) * 0.42;
            let front_base_x = pad_left;
            let front_base_y = h - pad_bottom - amp_h;

            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(front_base_x, front_base_y),
                end: Vec2::new(front_base_x + depth_dx, front_base_y - depth_dy),
                color: grid,
                width: 1.1,
                opacity: 0.75,
            });

            let frames = state.cached_frames();
            let max_idx = (WAVETABLE_FRAMES_PER_BANK - 1) as f32;
            for frame_idx in (0..WAVETABLE_FRAMES_PER_BANK).rev() {
                let z = (frame_idx as f32) / max_idx;
                let base_x = front_base_x + z * depth_dx;
                let base_y = front_base_y - z * depth_dy;
                let depth_alpha = 0.28 + (1.0 - z) * 0.44;
                let slice_color = if dark {
                    let c = (110.0 + (1.0 - z) * 70.0) as u8;
                    Draw2dColor::Rgba([c.saturating_sub(24), c, 215, 220])
                } else {
                    let c = (130.0 - (1.0 - z) * 55.0) as u8;
                    Draw2dColor::Rgba([c, c.saturating_add(16), 175, 215])
                };
                cmds.push(Draw2dCommand::Polyline {
                    points: map_2d_points(&frames[frame_idx], base_x, slice_w, base_y, amp_h),
                    color: slice_color,
                    width: 1.2,
                    closed: false,
                    opacity: depth_alpha,
                });
            }

            if has_mod_ghost {
                let mut base_slice = [0.0_f32; WAVETABLE_PREVIEW_POINTS];
                state.interpolate_slice(state.morph, &mut base_slice);
                let z_base = state.morph as f32;
                let bx = front_base_x + z_base * depth_dx;
                let by = front_base_y - z_base * depth_dy;
                cmds.push(Draw2dCommand::Polyline {
                    points: map_2d_points(&base_slice, bx, slice_w, by, amp_h),
                    color: ghost_color,
                    width: 1.5,
                    closed: false,
                    opacity: 0.8,
                });
            }

            let z_live = live_morph as f32;
            let live_x = front_base_x + z_live * depth_dx;
            let live_y = front_base_y - z_live * depth_dy;
            let live_points = map_2d_points(&live_slice, live_x, slice_w, live_y, amp_h);
            cmds.push(Draw2dCommand::Polyline {
                points: live_points.clone(),
                color: accent_glow,
                width: 4.2,
                closed: false,
                opacity: 0.65,
            });
            cmds.push(Draw2dCommand::Polyline {
                points: live_points,
                color: accent_core,
                width: 2.1,
                closed: false,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(live_x, live_y),
                radius: 4.0,
                fill: accent_core,
                stroke: bg,
                stroke_width: 1.2,
                opacity: 1.0,
            });
        }
    }

    let caption = format!(
        "{} · {} {:.0}% · {} {:.0}%",
        wavetable_bank_label(state.bank_kind),
        COPY_WT_LABEL_MORPH,
        live_morph * 100.0,
        warp_mode_label(state.warp_mode),
        state.warp_amount * 100.0,
    );
    cmds.push(
        Draw2dCommand::text(
            Rect::new(12.0, 6.0, (w - 24.0).max(120.0), 14.0),
            caption,
            10.5,
            label_color,
        )
        .with_opacity(0.92),
    );

    cmds
}

fn map_2d_points(
    samples: &[f32; WAVETABLE_PREVIEW_POINTS],
    origin_x: f32,
    width: f32,
    mid_y: f32,
    amp_h: f32,
) -> Vec<Vec2> {
    let denom = (WAVETABLE_PREVIEW_POINTS.saturating_sub(1)).max(1) as f32;
    let mut points = Vec::with_capacity(WAVETABLE_PREVIEW_POINTS);
    for (idx, &sample) in samples.iter().enumerate() {
        let t = (idx as f32) / denom;
        let x = origin_x + t * width;
        let y = mid_y - sample.clamp(-1.0, 1.0) * amp_h;
        points.push(Vec2::new(x, y));
    }
    points
}

pub fn build_wavetable_visualizer_panel(
    state: &WavetableVisualizerState,
    props: WavetableViewProps,
    view: &mut ViewBuilder<'_>,
) {
    let canvas_w = props.canvas_size.x.max(220.0);
    let canvas_h = props.canvas_size.y.max(120.0);
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(canvas_w + 16.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_WAVETABLE_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ui_key!("daw_synth_viz_wt_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_synth_viz_wt_title"),
                COPY_WT_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            let mode_label = match state.render_mode {
                WavetableRenderMode::Contour2D => COPY_WT_MODE_2D,
                WavetableRenderMode::Isometric3D => COPY_WT_MODE_3D,
            };
            let mode_btn = ButtonDesc::new(Rect::ZERO, mode_label)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(format!("切换波表显示模式，当前为{mode_label}"));
            row.button_action(
                ui_key!("daw_synth_viz_wt_mode_btn"),
                mode_btn,
                WavetableVisualizerAction::ToggleRenderMode,
            );
            let bank_btn = ButtonDesc::new(
                Rect::ZERO,
                format!(
                    "{COPY_WT_LABEL_BANK}：{}",
                    wavetable_bank_label(state.bank_kind)
                ),
            )
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("切换波表音色库");
            row.button_action(
                ui_key!("daw_synth_viz_wt_bank_btn"),
                bank_btn,
                WavetableVisualizerAction::CycleBank,
            );
            let warp_btn = ButtonDesc::new(
                Rect::ZERO,
                format!("{COPY_WT_LABEL_WARP}：{}", warp_mode_label(state.warp_mode)),
            )
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("切换波形畸变模式");
            row.button_action(
                ui_key!("daw_synth_viz_wt_warp_btn"),
                warp_btn,
                WavetableVisualizerAction::CycleWarpMode,
            );
            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_WT_RESET)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("恢复波表默认视图参数");
            row.button_action(
                ui_key!("daw_synth_viz_wt_reset_btn"),
                reset_btn,
                WavetableVisualizerAction::ResetDefaults,
            );
        });

        let cmds = build_wavetable_draw_commands(state, Vec2::new(canvas_w, canvas_h), props.theme);
        panel.canvas_draw_list(
            KEY_WAVETABLE_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_WAVETABLE_CANVAS, Role::Canvas, COPY_WT_ACC_CANVAS);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ui_key!("daw_synth_viz_wt_footer"), footer_desc, |row| {
            row.badge(
                ui_key!("daw_synth_viz_wt_morph_badge"),
                BadgeDesc::label(format!("{COPY_WT_LABEL_MORPH} {:.0}%", state.morph * 100.0)),
            );
            row.badge(
                ui_key!("daw_synth_viz_wt_warp_badge"),
                BadgeDesc::label(format!(
                    "{COPY_WT_LABEL_WARP} {:.0}%",
                    state.warp_amount * 100.0
                )),
            );
            if let Some(mod_morph) = state.modulated_morph {
                row.badge(
                    ui_key!("daw_synth_viz_wt_mod_badge"),
                    BadgeDesc::label(format!(
                        "{COPY_WT_LABEL_MOD_OFFSET} {:.0}%",
                        mod_morph * 100.0
                    )),
                );
            }
        });

        panel.text(
            ui_key!("daw_synth_viz_wt_hint"),
            COPY_WT_DRAG_HINT,
            TextStyle::sized(10.5),
        );
        panel.declare_semantic(KEY_WAVETABLE_PANEL, Role::Group, COPY_WT_SECTION_TITLE);
    });
}
