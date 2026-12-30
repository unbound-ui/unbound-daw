use unbound_daw_core::acoustic_ir_synthesizer::{Iso3382Metrics, compute_sabine_eyring_rt60};
use unbound_daw_core::convolution_reverb_studio::{
    AcousticRoomSpec, ConvolutionReverbPreset, ConvolutionReverbProjectState, IrChannelTopology,
    MAX_ALPHA, MAX_DRY_WET_PCT, MAX_DUCKING_DEPTH_DB, MAX_DUCKING_RELEASE_MS,
    MAX_DUCKING_THRESHOLD_DB, MAX_MOD_DEPTH_CENTS, MAX_MOD_RATE_HZ, MAX_ROOM_HEIGHT_M,
    MAX_ROOM_LENGTH_M, MAX_ROOM_WIDTH_M, MAX_SHIMMER_MIX_PCT, MAX_SHIMMER_SEMITONES, MIN_ALPHA,
    MIN_DRY_WET_PCT, MIN_DUCKING_DEPTH_DB, MIN_DUCKING_RELEASE_MS, MIN_DUCKING_THRESHOLD_DB,
    MIN_MOD_DEPTH_CENTS, MIN_MOD_RATE_HZ, MIN_ROOM_HEIGHT_M, MIN_ROOM_LENGTH_M, MIN_ROOM_WIDTH_M,
    MIN_SHIMMER_MIX_PCT, MIN_SHIMMER_SEMITONES, ReverbSendModParams, SurfaceAbsorption6Band,
    WALL_CLEARANCE_M,
};
use unbound_daw_dsp::partitioned_ir_reverb_dsp::ReverbTelemetrySnapshot;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_room_designer_ui::copy::{
    COPY_MATERIAL_CONCRETE, COPY_MATERIAL_FOAM, COPY_MATERIAL_GLASS, COPY_MATERIAL_VELVET,
    COPY_MATERIAL_WOOD, COPY_SWEEP_STATUS_DECONVOLVED, COPY_SWEEP_STATUS_GENERATED,
    COPY_SWEEP_STATUS_IDLE,
};

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const REVERB_ROOM_DESIGNER_MAX_PRIMITIVES: usize = 1050;
pub const MAX_HEADER_AND_TABS_PRIMITIVES: usize = 140;
pub const MAX_ACTIVE_TAB_PRIMITIVES: usize = 600;
pub const MAX_ISO_SIDEBAR_PRIMITIVES: usize = 260;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoomDesignerTab {
    PresetBrowser,
    RoomGeometry,
    WallMaterials,
    ModAndDucking,
    SweepCapture,
}

impl RoomDesignerTab {
    pub const ALL: [Self; 5] = [
        Self::PresetBrowser,
        Self::RoomGeometry,
        Self::WallMaterials,
        Self::ModAndDucking,
        Self::SweepCapture,
    ];
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoomDesignerEvent {
    SelectPreset(String),
    SetTopology(IrChannelTopology),
    UpdateRoomDimensions {
        length_m: f64,
        width_m: f64,
        height_m: f64,
    },
    DragSourcePos {
        x_m: f64,
        y_m: f64,
    },
    DragListenerPos {
        x_m: f64,
        y_m: f64,
    },
    UpdateWallAbsorption {
        wall_index: usize,
        band_index: usize,
        alpha: f64,
    },
    UpdateModParams(ReverbSendModParams),
    TriggerGenerateSweep,
    TriggerDeconvolveCapture,
    TriggerPreviewImpulse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReverbRoomDesignerUiState {
    pub active_tab: RoomDesignerTab,
    pub selected_wall_index: usize,
    pub search_filter: String,
    pub sweep_status_text: String,
}

impl Default for ReverbRoomDesignerUiState {
    fn default() -> Self {
        Self {
            active_tab: RoomDesignerTab::RoomGeometry,
            selected_wall_index: 0,
            search_filter: String::new(),
            sweep_status_text: COPY_SWEEP_STATUS_IDLE.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoomDesignerRenderStats {
    pub total_primitives: usize,
    pub header_and_tabs_primitives: usize,
    pub active_tab_primitives: usize,
    pub iso_sidebar_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallMaterialPreset {
    pub name_zh: &'static str,
    pub surface: SurfaceAbsorption6Band,
}

#[must_use]
pub const fn wall_material_presets() -> [WallMaterialPreset; 5] {
    [
        WallMaterialPreset {
            name_zh: COPY_MATERIAL_WOOD,
            surface: SurfaceAbsorption6Band::wood_paneling(),
        },
        WallMaterialPreset {
            name_zh: COPY_MATERIAL_FOAM,
            surface: SurfaceAbsorption6Band::acoustic_foam(),
        },
        WallMaterialPreset {
            name_zh: COPY_MATERIAL_CONCRETE,
            surface: SurfaceAbsorption6Band::concrete(),
        },
        WallMaterialPreset {
            name_zh: COPY_MATERIAL_VELVET,
            surface: SurfaceAbsorption6Band::velvet_curtain(),
        },
        WallMaterialPreset {
            name_zh: COPY_MATERIAL_GLASS,
            surface: SurfaceAbsorption6Band::glass(),
        },
    ]
}

#[derive(Debug, Clone)]
pub struct RoomDesignerLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub topology_btn_rects: [Rect; 3],
    pub preview_btn_rect: Rect,
    pub telemetry_badge_rect: Rect,
    pub tab_bar_rect: Rect,
    pub tab_rects: [Rect; 5],
    pub main_workspace_rect: Rect,
    pub iso_sidebar_rect: Rect,
    pub room_canvas_rect: Rect,
    pub dim_slider_rects: [Rect; 3],
    pub wall_selector_rects: [Rect; 6],
    pub material_preset_rects: [Rect; 5],
    pub absorption_bar_rects: [Rect; 6],
    pub mod_slider_rects: [Rect; 8],
    pub sweep_generate_btn_rect: Rect,
    pub sweep_deconvolve_btn_rect: Rect,
    pub preset_card_rects: Vec<Rect>,
}

impl RoomDesignerLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let root_x = rect.origin.x;
        let root_y = rect.origin.y;
        let root_w = rect.size.x.max(480.0);
        let root_h = rect.size.y.max(360.0);

        let inner_x = root_x + pad;
        let inner_w = (root_w - pad * 2.0).max(400.0);

        let header_h = 46.0_f32;
        let header_rect = Rect::new(inner_x, root_y + pad, inner_w, header_h);

        let badge_w = if root_w >= 1150.0 { 196.0 } else { 164.0 };
        let preview_w = 82.0_f32;
        let topo_w = if root_w >= 1150.0 { 72.0 } else { 62.0 };
        let btn_h = 26.0_f32;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;

        let telemetry_badge_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - badge_w - 8.0,
            btn_y,
            badge_w,
            btn_h,
        );
        let preview_btn_rect = Rect::new(
            telemetry_badge_rect.origin.x - preview_w - 8.0,
            btn_y,
            preview_w,
            btn_h,
        );

        let topo_total = topo_w * 3.0 + 12.0;
        let topo_start_x = preview_btn_rect.origin.x - topo_total - 10.0;
        let topology_btn_rects = [
            Rect::new(topo_start_x, btn_y, topo_w, btn_h),
            Rect::new(topo_start_x + topo_w + 6.0, btn_y, topo_w, btn_h),
            Rect::new(topo_start_x + (topo_w + 6.0) * 2.0, btn_y, topo_w, btn_h),
        ];

        let tab_bar_y = header_rect.origin.y + header_rect.size.y + gap;
        let tab_bar_h = 36.0_f32;
        let tab_bar_rect = Rect::new(inner_x, tab_bar_y, inner_w, tab_bar_h);
        let tab_gap = 6.0_f32;
        let tab_w = ((inner_w - 16.0 - tab_gap * 4.0) / 5.0).max(72.0);
        let mut tab_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 5];
        for (idx, slot) in tab_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                tab_bar_rect.origin.x + 8.0 + (idx as f32) * (tab_w + tab_gap),
                tab_bar_rect.origin.y + 5.0,
                tab_w,
                tab_bar_h - 10.0,
            );
        }

        let body_y = tab_bar_rect.origin.y + tab_bar_rect.size.y + gap;
        let body_h = (root_y + root_h - pad - body_y).max(200.0);
        let sidebar_w = (inner_w * 0.39).clamp(320.0, 460.0);
        let main_w = (inner_w - sidebar_w - gap).max(280.0);

        let main_workspace_rect = Rect::new(inner_x, body_y, main_w, body_h);
        let iso_sidebar_rect = Rect::new(inner_x + main_w + gap, body_y, sidebar_w, body_h);

        let ws_pad = 12.0_f32;
        let ws_title_h = 28.0_f32;
        let ws_inner_x = main_workspace_rect.origin.x + ws_pad;
        let ws_inner_y = main_workspace_rect.origin.y + ws_pad + ws_title_h;
        let ws_inner_w = (main_workspace_rect.size.x - ws_pad * 2.0).max(220.0);
        let ws_inner_h = (main_workspace_rect.size.y - ws_pad * 2.0 - ws_title_h).max(150.0);

        let dim_area_h = 84.0_f32;
        let room_canvas_rect = Rect::new(
            ws_inner_x,
            ws_inner_y,
            ws_inner_w,
            (ws_inner_h - dim_area_h - 10.0).max(120.0),
        );
        let dim_y_base = room_canvas_rect.origin.y + room_canvas_rect.size.y + 10.0;
        let dim_col_w = ((ws_inner_w - 16.0) / 3.0).max(70.0);
        let mut dim_slider_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 3];
        for (idx, slot) in dim_slider_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                ws_inner_x + (idx as f32) * (dim_col_w + 8.0),
                dim_y_base + 24.0,
                dim_col_w,
                28.0,
            );
        }

        let wall_btn_gap = 6.0_f32;
        let wall_btn_w = ((ws_inner_w - wall_btn_gap * 5.0) / 6.0).max(40.0);
        let mut wall_selector_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
        for (idx, slot) in wall_selector_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                ws_inner_x + (idx as f32) * (wall_btn_w + wall_btn_gap),
                ws_inner_y + 4.0,
                wall_btn_w,
                26.0,
            );
        }

        let mat_btn_gap = 6.0_f32;
        let mat_btn_w = ((ws_inner_w - mat_btn_gap * 4.0) / 5.0).max(48.0);
        let mut material_preset_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 5];
        for (idx, slot) in material_preset_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                ws_inner_x + (idx as f32) * (mat_btn_w + mat_btn_gap),
                ws_inner_y + 52.0,
                mat_btn_w,
                26.0,
            );
        }

        let abs_plot_y = ws_inner_y + 92.0;
        let abs_plot_h = (ws_inner_h - 116.0).max(100.0);
        let abs_bar_gap = 12.0_f32;
        let abs_bar_w = ((ws_inner_w - 24.0 - abs_bar_gap * 5.0) / 6.0).max(28.0);
        let mut absorption_bar_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
        for (idx, slot) in absorption_bar_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                ws_inner_x + 12.0 + (idx as f32) * (abs_bar_w + abs_bar_gap),
                abs_plot_y,
                abs_bar_w,
                abs_plot_h,
            );
        }

        let matrix_h = 104.0_f32;
        let mod_start_y = ws_inner_y + matrix_h + 12.0;
        let mod_avail_h = (ws_inner_h - matrix_h - 16.0).max(160.0);
        let mod_row_h = (mod_avail_h / 4.0).clamp(36.0, 62.0);
        let mod_col_w = ((ws_inner_w - 14.0) * 0.5).max(100.0);
        let mut mod_slider_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 8];
        for (idx, slot) in mod_slider_rects.iter_mut().enumerate() {
            let col = idx % 2;
            let row = idx / 2;
            let x = ws_inner_x + (col as f32) * (mod_col_w + 14.0);
            let y = mod_start_y + (row as f32) * mod_row_h + 18.0;
            *slot = Rect::new(x, y, mod_col_w, 22.0);
        }

        let sweep_btn_w = ((ws_inner_w - 12.0) * 0.5).max(120.0);
        let sweep_btn_y = ws_inner_y + ws_inner_h - 92.0;
        let sweep_generate_btn_rect = Rect::new(ws_inner_x, sweep_btn_y, sweep_btn_w, 34.0);
        let sweep_deconvolve_btn_rect = Rect::new(
            ws_inner_x + sweep_btn_w + 12.0,
            sweep_btn_y,
            sweep_btn_w,
            34.0,
        );

        let cols = if ws_inner_w >= 540.0 { 3usize } else { 2usize };
        let rows = 18usize.div_ceil(cols);
        let card_gap_x = 8.0_f32;
        let card_gap_y = 6.0_f32;
        let grid_y = ws_inner_y + 28.0;
        let grid_h = (ws_inner_h - 32.0).max(140.0);
        let card_w = ((ws_inner_w - card_gap_x * ((cols - 1) as f32)) / (cols as f32)).max(90.0);
        let card_h = ((grid_h - card_gap_y * ((rows - 1) as f32)) / (rows as f32)).max(34.0);
        let mut preset_card_rects = Vec::with_capacity(18);
        for idx in 0..18 {
            let col = idx % cols;
            let row = idx / cols;
            preset_card_rects.push(Rect::new(
                ws_inner_x + (col as f32) * (card_w + card_gap_x),
                grid_y + (row as f32) * (card_h + card_gap_y),
                card_w,
                card_h,
            ));
        }

        Self {
            root_rect: Rect::new(root_x, root_y, root_w, root_h),
            header_rect,
            topology_btn_rects,
            preview_btn_rect,
            telemetry_badge_rect,
            tab_bar_rect,
            tab_rects,
            main_workspace_rect,
            iso_sidebar_rect,
            room_canvas_rect,
            dim_slider_rects,
            wall_selector_rects,
            material_preset_rects,
            absorption_bar_rects,
            mod_slider_rects,
            sweep_generate_btn_rect,
            sweep_deconvolve_btn_rect,
            preset_card_rects,
        }
    }

    #[must_use]
    pub fn room_plan_rect(&self, room: &AcousticRoomSpec) -> Rect {
        let inset_x = 34.0_f32;
        let inset_y = 26.0_f32;
        let avail_w = (self.room_canvas_rect.size.x - inset_x * 2.0).max(80.0);
        let avail_h = (self.room_canvas_rect.size.y - inset_y * 2.0 - 20.0).max(80.0);

        let room_l = room.length_m.clamp(MIN_ROOM_LENGTH_M, MAX_ROOM_LENGTH_M) as f32;
        let room_w = room.width_m.clamp(MIN_ROOM_WIDTH_M, MAX_ROOM_WIDTH_M) as f32;
        let scale = (avail_w / room_l).min(avail_h / room_w);
        let draw_w = (room_l * scale).max(60.0);
        let draw_h = (room_w * scale).max(48.0);
        let x = self.room_canvas_rect.origin.x + (self.room_canvas_rect.size.x - draw_w) * 0.5;
        let y = self.room_canvas_rect.origin.y + inset_y + (avail_h - draw_h).max(0.0) * 0.5;
        Rect::new(x, y, draw_w, draw_h)
    }

    #[must_use]
    pub fn room_meters_to_px(
        plan_rect: Rect,
        room: &AcousticRoomSpec,
        x_m: f64,
        y_m: f64,
    ) -> [f32; 2] {
        let l = room.length_m.clamp(MIN_ROOM_LENGTH_M, MAX_ROOM_LENGTH_M);
        let w = room.width_m.clamp(MIN_ROOM_WIDTH_M, MAX_ROOM_WIDTH_M);
        let nx = (x_m / l).clamp(0.0, 1.0) as f32;
        let ny = (y_m / w).clamp(0.0, 1.0) as f32;
        [
            plan_rect.origin.x + nx * plan_rect.size.x,
            plan_rect.origin.y + ny * plan_rect.size.y,
        ]
    }

    #[must_use]
    pub fn px_to_room_meters(
        plan_rect: Rect,
        room: &AcousticRoomSpec,
        px: f32,
        py: f32,
    ) -> (f64, f64) {
        let l = room.length_m.clamp(MIN_ROOM_LENGTH_M, MAX_ROOM_LENGTH_M);
        let w = room.width_m.clamp(MIN_ROOM_WIDTH_M, MAX_ROOM_WIDTH_M);
        let nx = ((px - plan_rect.origin.x) / plan_rect.size.x.max(1.0)).clamp(0.0, 1.0) as f64;
        let ny = ((py - plan_rect.origin.y) / plan_rect.size.y.max(1.0)).clamp(0.0, 1.0) as f64;
        let x_m = (nx * l).clamp(
            WALL_CLEARANCE_M,
            (l - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M),
        );
        let y_m = (ny * w).clamp(
            WALL_CLEARANCE_M,
            (w - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M),
        );
        (x_m, y_m)
    }
}

#[derive(Debug, Clone)]
pub struct RoomDesignerDemoBundle {
    pub project_state: ConvolutionReverbProjectState,
    pub metrics: Iso3382Metrics,
    pub telemetry: ReverbTelemetrySnapshot,
    pub ui_state: ReverbRoomDesignerUiState,
}

impl RoomDesignerDemoBundle {
    #[must_use]
    pub fn concert_hall_demo(tab: RoomDesignerTab) -> Self {
        let project_state = ConvolutionReverbProjectState::default_concert_hall();
        let metrics = estimate_iso3382_from_room(&project_state.room);
        let telemetry = ReverbTelemetrySnapshot {
            wet_peak_l_db: -11.8,
            wet_peak_r_db: -12.3,
            ducking_gain_reduction_db: 3.2,
            active_crossfade_norm: 1.0,
            active_ir_frames: 96_000,
            cpu_load_pct: 4.6,
        };
        let ui_state = ReverbRoomDesignerUiState {
            active_tab: tab,
            selected_wall_index: 0,
            search_filter: String::new(),
            sweep_status_text: COPY_SWEEP_STATUS_IDLE.to_string(),
        };
        Self {
            project_state,
            metrics,
            telemetry,
            ui_state,
        }
    }
}

#[must_use]
pub fn estimate_iso3382_from_room(room: &AcousticRoomSpec) -> Iso3382Metrics {
    let synth_room = unbound_daw_core::acoustic_ir_synthesizer::AcousticRoomSpec {
        length_m: room.length_m,
        width_m: room.width_m,
        height_m: room.height_m,
        source_pos_m: room.source_pos_m,
        listener_pos_m: room.listener_pos_m,
        listener_ear_spacing_m: room.listener_ear_spacing_m,
        walls: room.walls.map(|w| {
            unbound_daw_core::acoustic_ir_synthesizer::SurfaceAbsorption6Band::from_alpha(w.alpha)
        }),
        air_absorption_scale: room.air_absorption_scale,
        diffusion_pct: room.diffusion_pct,
        seed: room.seed,
    };
    let band_rt60_s = compute_sabine_eyring_rt60(&synth_room);
    let mid_rt60 = (band_rt60_s[2] + band_rt60_s[3]) * 0.5;
    let rt60_t30_s = mid_rt60.clamp(0.12, 12.0);
    let rt60_t20_s = (rt60_t30_s * 0.97).clamp(0.10, 12.0);
    let edt_s = (rt60_t30_s * 0.91).clamp(0.08, 11.0);
    let clarity_c80_db = (4.5 - 2.6 * rt60_t30_s).clamp(-12.0, 18.0);
    let definition_d50_pct = (88.0 / (1.0 + rt60_t30_s * 0.55)).clamp(12.0, 96.0);
    let center_time_ts_ms = (rt60_t30_s * 68.0).clamp(12.0, 800.0);
    Iso3382Metrics {
        rt60_t20_s,
        rt60_t30_s,
        edt_s,
        clarity_c80_db,
        definition_d50_pct,
        center_time_ts_ms,
        band_rt60_s,
    }
}

#[must_use]
pub fn filtered_builtin_presets(search_filter: &str) -> Vec<ConvolutionReverbPreset> {
    let query = search_filter.trim();
    let all = ConvolutionReverbProjectState::builtin_library();
    if query.is_empty() {
        return all;
    }
    let query_lower = query.to_lowercase();
    all.into_iter()
        .filter(|preset| {
            preset.name_zh.contains(query)
                || preset.category_zh.contains(query)
                || preset.description_zh.contains(query)
                || preset.id.to_lowercase().contains(&query_lower)
        })
        .collect()
}

pub fn apply_room_designer_event(
    project_state: &mut ConvolutionReverbProjectState,
    ui_state: &mut ReverbRoomDesignerUiState,
    event: &RoomDesignerEvent,
) {
    match event {
        RoomDesignerEvent::SelectPreset(preset_id) => {
            let _ = project_state.apply_preset_by_id(preset_id);
        }
        RoomDesignerEvent::SetTopology(topology) => {
            project_state.topology = *topology;
        }
        RoomDesignerEvent::UpdateRoomDimensions {
            length_m,
            width_m,
            height_m,
        } => {
            if length_m.is_finite() {
                project_state.room.length_m = length_m.clamp(MIN_ROOM_LENGTH_M, MAX_ROOM_LENGTH_M);
            }
            if width_m.is_finite() {
                project_state.room.width_m = width_m.clamp(MIN_ROOM_WIDTH_M, MAX_ROOM_WIDTH_M);
            }
            if height_m.is_finite() {
                project_state.room.height_m = height_m.clamp(MIN_ROOM_HEIGHT_M, MAX_ROOM_HEIGHT_M);
            }
            let max_x = (project_state.room.length_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
            let max_y = (project_state.room.width_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
            let max_z = (project_state.room.height_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
            project_state.room.source_pos_m[0] =
                project_state.room.source_pos_m[0].clamp(WALL_CLEARANCE_M, max_x);
            project_state.room.source_pos_m[1] =
                project_state.room.source_pos_m[1].clamp(WALL_CLEARANCE_M, max_y);
            project_state.room.source_pos_m[2] =
                project_state.room.source_pos_m[2].clamp(WALL_CLEARANCE_M, max_z);
            project_state.room.listener_pos_m[0] =
                project_state.room.listener_pos_m[0].clamp(WALL_CLEARANCE_M, max_x);
            project_state.room.listener_pos_m[1] =
                project_state.room.listener_pos_m[1].clamp(WALL_CLEARANCE_M, max_y);
            project_state.room.listener_pos_m[2] =
                project_state.room.listener_pos_m[2].clamp(WALL_CLEARANCE_M, max_z);
        }
        RoomDesignerEvent::DragSourcePos { x_m, y_m } => {
            if x_m.is_finite() && y_m.is_finite() {
                let max_x = (project_state.room.length_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
                let max_y = (project_state.room.width_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
                project_state.room.source_pos_m[0] = x_m.clamp(WALL_CLEARANCE_M, max_x);
                project_state.room.source_pos_m[1] = y_m.clamp(WALL_CLEARANCE_M, max_y);
            }
        }
        RoomDesignerEvent::DragListenerPos { x_m, y_m } => {
            if x_m.is_finite() && y_m.is_finite() {
                let max_x = (project_state.room.length_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
                let max_y = (project_state.room.width_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
                project_state.room.listener_pos_m[0] = x_m.clamp(WALL_CLEARANCE_M, max_x);
                project_state.room.listener_pos_m[1] = y_m.clamp(WALL_CLEARANCE_M, max_y);
            }
        }
        RoomDesignerEvent::UpdateWallAbsorption {
            wall_index,
            band_index,
            alpha,
        } => {
            if *wall_index < 6 && *band_index < 6 && alpha.is_finite() {
                project_state.room.walls[*wall_index].alpha[*band_index] =
                    alpha.clamp(MIN_ALPHA, MAX_ALPHA);
            }
        }
        RoomDesignerEvent::UpdateModParams(params) => {
            let mut next = params.clone();
            next.mod_rate_hz = next.mod_rate_hz.clamp(MIN_MOD_RATE_HZ, MAX_MOD_RATE_HZ);
            next.mod_depth_cents = next
                .mod_depth_cents
                .clamp(MIN_MOD_DEPTH_CENTS, MAX_MOD_DEPTH_CENTS);
            next.shimmer_mix_pct = next
                .shimmer_mix_pct
                .clamp(MIN_SHIMMER_MIX_PCT, MAX_SHIMMER_MIX_PCT);
            next.shimmer_semitones = next
                .shimmer_semitones
                .clamp(MIN_SHIMMER_SEMITONES, MAX_SHIMMER_SEMITONES);
            next.ducking_threshold_db = next
                .ducking_threshold_db
                .clamp(MIN_DUCKING_THRESHOLD_DB, MAX_DUCKING_THRESHOLD_DB);
            next.ducking_depth_db = next
                .ducking_depth_db
                .clamp(MIN_DUCKING_DEPTH_DB, MAX_DUCKING_DEPTH_DB);
            next.ducking_release_ms = next
                .ducking_release_ms
                .clamp(MIN_DUCKING_RELEASE_MS, MAX_DUCKING_RELEASE_MS);
            next.dry_wet_pct = next.dry_wet_pct.clamp(MIN_DRY_WET_PCT, MAX_DRY_WET_PCT);
            project_state.modulation = next;
        }
        RoomDesignerEvent::TriggerGenerateSweep => {
            ui_state.sweep_status_text = COPY_SWEEP_STATUS_GENERATED.to_string();
        }
        RoomDesignerEvent::TriggerDeconvolveCapture => {
            ui_state.sweep_status_text = COPY_SWEEP_STATUS_DECONVOLVED.to_string();
        }
        RoomDesignerEvent::TriggerPreviewImpulse => {}
    }
}
