use std::f64::consts::PI;

use unbound_ui::math::Rect;

use crate::views::acoustic_room_floorplan_ui::copy::{
    COPY_MATERIAL_ACOUSTIC_FOAM, COPY_MATERIAL_CARPET_FLOOR, COPY_MATERIAL_GLASS_WINDOW,
    COPY_MATERIAL_HEAVY_VELVET, COPY_MATERIAL_MARBLE_STONE, COPY_MATERIAL_PAINTED_CONCRETE,
    COPY_MATERIAL_PLASTER_WALL, COPY_MATERIAL_WOOD_PANELING, COPY_MODE_DUAL, COPY_MODE_FLOORPLAN,
    COPY_MODE_SPECTRUM, COPY_STATUS_HINT_IDLE, COPY_WALL_BACK, COPY_WALL_CEILING, COPY_WALL_FLOOR,
    COPY_WALL_FRONT, COPY_WALL_LEFT, COPY_WALL_RIGHT, format_wall_status,
};

pub const MAX_ACOUSTIC_FLOORPLAN_PRIMITIVES: usize = 1300;
pub const MAX_HEADER_FOOTER_PRIMITIVES: usize = 140;
pub const MAX_FLOORPLAN_PRIMITIVES: usize = 580;
pub const MAX_DECAY_SPECTRUM_PRIMITIVES: usize = 480;
pub const MAX_TELEMETRY_PRIMITIVES: usize = 60;

pub const MAX_EARLY_REFLECTION_RAYS: usize = 48;
pub const MAX_DECAY_SPECTRUM_SLICES: usize = 16;
pub const DECAY_SPECTRUM_BANDS: usize = 24;

pub const MIN_ROOM_LENGTH_M: f64 = 3.0;
pub const MAX_ROOM_LENGTH_M: f64 = 45.0;
pub const MIN_ROOM_WIDTH_M: f64 = 2.5;
pub const MAX_ROOM_WIDTH_M: f64 = 35.0;
pub const MIN_ROOM_HEIGHT_M: f64 = 2.2;
pub const MAX_ROOM_HEIGHT_M: f64 = 22.0;
pub const WALL_SAFETY_MARGIN_M: f64 = 0.45;
pub const SPEED_OF_SOUND_MPS: f64 = 343.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallFace {
    Front = 0,
    Back = 1,
    Left = 2,
    Right = 3,
    Ceiling = 4,
    Floor = 5,
}

impl WallFace {
    pub const ALL: [Self; 6] = [
        Self::Front,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Ceiling,
        Self::Floor,
    ];

    pub const PLANAR: [Self; 4] = [Self::Front, Self::Back, Self::Left, Self::Right];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Front => COPY_WALL_FRONT,
            Self::Back => COPY_WALL_BACK,
            Self::Left => COPY_WALL_LEFT,
            Self::Right => COPY_WALL_RIGHT,
            Self::Ceiling => COPY_WALL_CEILING,
            Self::Floor => COPY_WALL_FLOOR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallMaterialPreset {
    AcousticFoam,
    HeavyVelvet,
    WoodPaneling,
    PlasterWall,
    PaintedConcrete,
    GlassWindow,
    MarbleStone,
    CarpetFloor,
}

impl WallMaterialPreset {
    pub const ALL: [Self; 8] = [
        Self::AcousticFoam,
        Self::HeavyVelvet,
        Self::WoodPaneling,
        Self::PlasterWall,
        Self::PaintedConcrete,
        Self::GlassWindow,
        Self::MarbleStone,
        Self::CarpetFloor,
    ];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::AcousticFoam => Self::HeavyVelvet,
            Self::HeavyVelvet => Self::WoodPaneling,
            Self::WoodPaneling => Self::PlasterWall,
            Self::PlasterWall => Self::PaintedConcrete,
            Self::PaintedConcrete => Self::GlassWindow,
            Self::GlassWindow => Self::MarbleStone,
            Self::MarbleStone => Self::CarpetFloor,
            Self::CarpetFloor => Self::AcousticFoam,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AcousticFoam => COPY_MATERIAL_ACOUSTIC_FOAM,
            Self::HeavyVelvet => COPY_MATERIAL_HEAVY_VELVET,
            Self::WoodPaneling => COPY_MATERIAL_WOOD_PANELING,
            Self::PlasterWall => COPY_MATERIAL_PLASTER_WALL,
            Self::PaintedConcrete => COPY_MATERIAL_PAINTED_CONCRETE,
            Self::GlassWindow => COPY_MATERIAL_GLASS_WINDOW,
            Self::MarbleStone => COPY_MATERIAL_MARBLE_STONE,
            Self::CarpetFloor => COPY_MATERIAL_CARPET_FLOOR,
        }
    }

    #[must_use]
    pub const fn absorption_bands(self) -> [f64; 4] {
        match self {
            Self::AcousticFoam => [0.35, 0.72, 0.88, 0.92],
            Self::HeavyVelvet => [0.28, 0.56, 0.74, 0.80],
            Self::WoodPaneling => [0.18, 0.14, 0.11, 0.10],
            Self::PlasterWall => [0.06, 0.08, 0.10, 0.12],
            Self::PaintedConcrete => [0.03, 0.04, 0.06, 0.08],
            Self::GlassWindow => [0.16, 0.07, 0.04, 0.03],
            Self::MarbleStone => [0.02, 0.02, 0.03, 0.04],
            Self::CarpetFloor => [0.14, 0.34, 0.56, 0.68],
        }
    }

    #[must_use]
    pub fn avg_absorption(self) -> f64 {
        let bands = self.absorption_bands();
        (bands[0] + bands[1] + bands[2] + bands[3]) * 0.25
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FloorplanViewMode {
    FloorplanAndRays,
    DecaySpectrum3D,
    DualSplit,
}

impl FloorplanViewMode {
    pub const ALL: [Self; 3] = [
        Self::FloorplanAndRays,
        Self::DecaySpectrum3D,
        Self::DualSplit,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FloorplanAndRays => COPY_MODE_FLOORPLAN,
            Self::DecaySpectrum3D => COPY_MODE_SPECTRUM,
            Self::DualSplit => COPY_MODE_DUAL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloorplanDragTarget {
    None,
    Source,
    Listener,
    ListenerYaw,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomGeometryMirror {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub wall_materials: [WallMaterialPreset; 6],
}

impl RoomGeometryMirror {
    #[must_use]
    pub fn concert_hall_default() -> Self {
        Self {
            length_m: 14.0,
            width_m: 10.0,
            height_m: 5.2,
            wall_materials: [
                WallMaterialPreset::WoodPaneling,
                WallMaterialPreset::HeavyVelvet,
                WallMaterialPreset::WoodPaneling,
                WallMaterialPreset::PlasterWall,
                WallMaterialPreset::AcousticFoam,
                WallMaterialPreset::CarpetFloor,
            ],
        }
    }

    #[must_use]
    pub fn clamped_plan_point(&self, x_m: f64, y_m: f64) -> [f64; 2] {
        let margin_x = WALL_SAFETY_MARGIN_M.min(self.length_m * 0.25);
        let margin_y = WALL_SAFETY_MARGIN_M.min(self.width_m * 0.25);
        let safe_x = if x_m.is_finite() {
            x_m
        } else {
            self.length_m * 0.5
        };
        let safe_y = if y_m.is_finite() {
            y_m
        } else {
            self.width_m * 0.5
        };
        [
            safe_x.clamp(margin_x, (self.length_m - margin_x).max(margin_x)),
            safe_y.clamp(margin_y, (self.width_m - margin_y).max(margin_y)),
        ]
    }

    #[must_use]
    pub fn sabine_rt60_mid_s(&self) -> f32 {
        let l = self.length_m.clamp(MIN_ROOM_LENGTH_M, MAX_ROOM_LENGTH_M);
        let w = self.width_m.clamp(MIN_ROOM_WIDTH_M, MAX_ROOM_WIDTH_M);
        let h = self.height_m.clamp(MIN_ROOM_HEIGHT_M, MAX_ROOM_HEIGHT_M);
        let volume = l * w * h;
        let areas = [w * h, w * h, l * h, l * h, l * w, l * w];
        let mut total_abs = 0.0;
        for (idx, area) in areas.iter().enumerate() {
            let alpha = self.wall_materials[idx].avg_absorption().clamp(0.02, 0.98);
            total_abs += area * alpha;
        }
        let rt60 = 0.161 * volume / total_abs.max(0.5);
        rt60.clamp(0.18, 8.5) as f32
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcousticPlacementMirror {
    pub source_pos_m: [f64; 3],
    pub listener_pos_m: [f64; 3],
    pub listener_yaw_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionRayMirror {
    pub order: u8,
    pub bounce_points_m: Vec<[f64; 2]>,
    pub delay_ms: f64,
    pub gain_linear: f32,
    pub wall_mask: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecaySpectrumSliceMirror {
    pub time_ms: f32,
    pub band_db: [f32; DECAY_SPECTRUM_BANDS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyLateTelemetryMirror {
    pub early_rms_db: f32,
    pub late_rms_db: f32,
    pub early_peak_db: f32,
    pub late_peak_db: f32,
    pub effective_rt60_mid_s: f32,
    pub active_ray_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AcousticRoomFloorplanIntent {
    SetSourcePlanPos {
        x_m: f64,
        y_m: f64,
    },
    SetListenerPlanPos {
        x_m: f64,
        y_m: f64,
    },
    SetListenerYawDeg {
        yaw_deg: f64,
    },
    CycleWallMaterial {
        face: WallFace,
    },
    SetWallMaterial {
        face: WallFace,
        preset: WallMaterialPreset,
    },
    SetViewMode {
        mode: FloorplanViewMode,
    },
    SetRoomDimensions {
        length_m: f64,
        width_m: f64,
        height_m: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AcousticRoomFloorplanRenderStats {
    pub header_footer_primitives: usize,
    pub floorplan_primitives: usize,
    pub decay_spectrum_primitives: usize,
    pub telemetry_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcousticRoomFloorplanState {
    pub room: RoomGeometryMirror,
    pub placement: AcousticPlacementMirror,
    pub view_mode: FloorplanViewMode,
    pub selected_wall: Option<WallFace>,
    pub drag_target: FloorplanDragTarget,
    pub rays: Vec<ReflectionRayMirror>,
    pub decay_slices: Vec<DecaySpectrumSliceMirror>,
    pub telemetry: EarlyLateTelemetryMirror,
    pub status_message: String,
}

impl AcousticRoomFloorplanState {
    #[must_use]
    pub fn demo_full_load() -> Self {
        let room = RoomGeometryMirror::concert_hall_default();
        let placement = AcousticPlacementMirror {
            source_pos_m: [4.2, 3.6, 1.5],
            listener_pos_m: [10.4, 6.2, 1.2],
            listener_yaw_deg: 205.0,
        };
        let mut state = Self {
            room,
            placement,
            view_mode: FloorplanViewMode::DualSplit,
            selected_wall: None,
            drag_target: FloorplanDragTarget::None,
            rays: Vec::new(),
            decay_slices: Vec::new(),
            telemetry: EarlyLateTelemetryMirror {
                early_rms_db: -11.4,
                late_rms_db: -15.8,
                early_peak_db: -7.2,
                late_peak_db: -11.6,
                effective_rt60_mid_s: 1.65,
                active_ray_count: MAX_EARLY_REFLECTION_RAYS,
            },
            status_message: COPY_STATUS_HINT_IDLE.to_string(),
        };
        state.recompute_acoustics();
        state
    }

    pub fn apply_intent(&mut self, intent: &AcousticRoomFloorplanIntent) {
        match intent {
            AcousticRoomFloorplanIntent::SetSourcePlanPos { x_m, y_m } => {
                let clamped = self.room.clamped_plan_point(*x_m, *y_m);
                self.placement.source_pos_m[0] = clamped[0];
                self.placement.source_pos_m[1] = clamped[1];
                self.recompute_acoustics();
            }
            AcousticRoomFloorplanIntent::SetListenerPlanPos { x_m, y_m } => {
                let clamped = self.room.clamped_plan_point(*x_m, *y_m);
                self.placement.listener_pos_m[0] = clamped[0];
                self.placement.listener_pos_m[1] = clamped[1];
                self.recompute_acoustics();
            }
            AcousticRoomFloorplanIntent::SetListenerYawDeg { yaw_deg } => {
                if yaw_deg.is_finite() {
                    self.placement.listener_yaw_deg = ((*yaw_deg % 360.0) + 360.0) % 360.0;
                }
            }
            AcousticRoomFloorplanIntent::CycleWallMaterial { face } => {
                let next = self.room.wall_materials[face.index()].next();
                self.room.wall_materials[face.index()] = next;
                self.selected_wall = Some(*face);
                self.status_message =
                    format_wall_status(face.label(), next.label(), next.avg_absorption());
                self.recompute_acoustics();
            }
            AcousticRoomFloorplanIntent::SetWallMaterial { face, preset } => {
                self.room.wall_materials[face.index()] = *preset;
                self.selected_wall = Some(*face);
                self.status_message =
                    format_wall_status(face.label(), preset.label(), preset.avg_absorption());
                self.recompute_acoustics();
            }
            AcousticRoomFloorplanIntent::SetViewMode { mode } => {
                self.view_mode = *mode;
            }
            AcousticRoomFloorplanIntent::SetRoomDimensions {
                length_m,
                width_m,
                height_m,
            } => {
                if length_m.is_finite() {
                    self.room.length_m = length_m.clamp(MIN_ROOM_LENGTH_M, MAX_ROOM_LENGTH_M);
                }
                if width_m.is_finite() {
                    self.room.width_m = width_m.clamp(MIN_ROOM_WIDTH_M, MAX_ROOM_WIDTH_M);
                }
                if height_m.is_finite() {
                    self.room.height_m = height_m.clamp(MIN_ROOM_HEIGHT_M, MAX_ROOM_HEIGHT_M);
                }
                let src = self.room.clamped_plan_point(
                    self.placement.source_pos_m[0],
                    self.placement.source_pos_m[1],
                );
                let lst = self.room.clamped_plan_point(
                    self.placement.listener_pos_m[0],
                    self.placement.listener_pos_m[1],
                );
                self.placement.source_pos_m[0] = src[0];
                self.placement.source_pos_m[1] = src[1];
                self.placement.listener_pos_m[0] = lst[0];
                self.placement.listener_pos_m[1] = lst[1];
                self.recompute_acoustics();
            }
        }
    }

    pub fn recompute_acoustics(&mut self) {
        self.rays = compute_early_reflection_rays(&self.room, &self.placement);
        self.decay_slices = compute_decay_spectrum_slices(&self.room);
        let rt60 = self.room.sabine_rt60_mid_s();
        let mut early_energy = 0.0f64;
        for ray in &self.rays {
            let g = f64::from(ray.gain_linear);
            early_energy += g * g;
        }
        let early_rms = (10.0 * early_energy.max(1e-6).log10() - 10.0).clamp(-54.0, -3.0) as f32;
        let late_offset = ((f64::from(rt60) - 1.2) * 3.2).clamp(-8.0, 5.0) as f32;
        let late_rms = (early_rms - 4.2 + late_offset).clamp(-56.0, -4.0);
        self.telemetry = EarlyLateTelemetryMirror {
            early_rms_db: early_rms,
            late_rms_db: late_rms,
            early_peak_db: (early_rms + 3.8).min(-1.0),
            late_peak_db: (late_rms + 3.4).min(-1.5),
            effective_rt60_mid_s: rt60,
            active_ray_count: self.rays.len(),
        };
    }
}

#[must_use]
fn mirror_coord(coord: f64, span: f64, order_n: i32) -> f64 {
    let parity = if order_n.rem_euclid(2) == 0 {
        1.0
    } else {
        -1.0
    };
    f64::from(order_n) * span + parity * coord
}

#[must_use]
fn ray_wall_intersection_2d(
    src: [f64; 2],
    lst: [f64; 2],
    room_span: [f64; 2],
    order: [i32; 2],
) -> Vec<[f64; 2]> {
    let [sx, sy] = src;
    let [lx, ly] = lst;
    let [room_l, room_w] = room_span;
    let [nx, ny] = order;
    let ix = mirror_coord(sx, room_l, nx);
    let iy = mirror_coord(sy, room_w, ny);
    let dx = lx - ix;
    let dy = ly - iy;
    let mut ts = Vec::new();
    if nx != 0 && dx.abs() > 1e-6 {
        let wall_x = if nx > 0 { room_l } else { 0.0 };
        let t = (wall_x - ix) / dx;
        if t > 0.01 && t < 0.99 {
            ts.push(t);
        }
    }
    if ny != 0 && dy.abs() > 1e-6 {
        let wall_y = if ny > 0 { room_w } else { 0.0 };
        let t = (wall_y - iy) / dy;
        if t > 0.01 && t < 0.99 {
            ts.push(t);
        }
    }
    ts.sort_by(|a, b| a.total_cmp(b));
    let mut points = Vec::with_capacity(ts.len());
    for t in ts {
        let px = (ix + dx * t).clamp(0.0, room_l);
        let py = (iy + dy * t).clamp(0.0, room_w);
        points.push([px, py]);
    }
    if points.is_empty() && (nx != 0 || ny != 0) {
        let fallback_x = if nx > 0 {
            room_l
        } else if nx < 0 {
            0.0
        } else {
            ((sx + lx) * 0.5).clamp(0.0, room_l)
        };
        let fallback_y = if ny > 0 {
            room_w
        } else if ny < 0 {
            0.0
        } else {
            ((sy + ly) * 0.5).clamp(0.0, room_w)
        };
        points.push([fallback_x, fallback_y]);
    }
    points
}

#[must_use]
pub fn compute_early_reflection_rays(
    room: &RoomGeometryMirror,
    placement: &AcousticPlacementMirror,
) -> Vec<ReflectionRayMirror> {
    let sx = placement.source_pos_m[0];
    let sy = placement.source_pos_m[1];
    let lx = placement.listener_pos_m[0];
    let ly = placement.listener_pos_m[1];
    let mut rays = Vec::with_capacity(64);

    let alpha_front = room.wall_materials[WallFace::Front.index()].avg_absorption();
    let alpha_back = room.wall_materials[WallFace::Back.index()].avg_absorption();
    let alpha_left = room.wall_materials[WallFace::Left.index()].avg_absorption();
    let alpha_right = room.wall_materials[WallFace::Right.index()].avg_absorption();

    for nx in -4i32..=4i32 {
        for ny in -4i32..=4i32 {
            let order = (nx.unsigned_abs() + ny.unsigned_abs()) as u8;
            if order == 0 || order > 5 {
                continue;
            }
            let ix = mirror_coord(sx, room.length_m, nx);
            let iy = mirror_coord(sy, room.width_m, ny);
            let dist = ((ix - lx).powi(2) + (iy - ly).powi(2)).sqrt().max(0.25);
            let delay_ms = dist / SPEED_OF_SOUND_MPS * 1000.0;

            let left_hits = if nx < 0 { (-nx + 1) / 2 } else { nx / 2 };
            let right_hits = if nx > 0 { (nx + 1) / 2 } else { (-nx) / 2 };
            let front_hits = if ny < 0 { (-ny + 1) / 2 } else { ny / 2 };
            let back_hits = if ny > 0 { (ny + 1) / 2 } else { (-ny) / 2 };

            let refl = (1.0 - alpha_left).clamp(0.02, 0.98).sqrt().powi(left_hits)
                * (1.0 - alpha_right)
                    .clamp(0.02, 0.98)
                    .sqrt()
                    .powi(right_hits)
                * (1.0 - alpha_front)
                    .clamp(0.02, 0.98)
                    .sqrt()
                    .powi(front_hits)
                * (1.0 - alpha_back).clamp(0.02, 0.98).sqrt().powi(back_hits);
            let gain = (refl / dist * (-0.015 * dist).exp()).clamp(0.01, 1.0) as f32;

            let mut wall_mask = 0u8;
            if front_hits > 0 {
                wall_mask |= 1 << 0;
            }
            if back_hits > 0 {
                wall_mask |= 1 << 1;
            }
            if left_hits > 0 {
                wall_mask |= 1 << 2;
            }
            if right_hits > 0 {
                wall_mask |= 1 << 3;
            }

            let bounce_points_m = ray_wall_intersection_2d(
                [sx, sy],
                [lx, ly],
                [room.length_m, room.width_m],
                [nx, ny],
            );
            rays.push(ReflectionRayMirror {
                order,
                bounce_points_m,
                delay_ms,
                gain_linear: gain,
                wall_mask,
            });
        }
    }

    rays.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| a.delay_ms.total_cmp(&b.delay_ms))
    });
    rays.truncate(MAX_EARLY_REFLECTION_RAYS);
    rays
}

#[must_use]
pub fn compute_decay_spectrum_slices(room: &RoomGeometryMirror) -> Vec<DecaySpectrumSliceMirror> {
    let base_rt60 = f64::from(room.sabine_rt60_mid_s());
    let mut avg_bands = [0.0f64; 4];
    for wall in &room.wall_materials {
        let b = wall.absorption_bands();
        for i in 0..4 {
            avg_bands[i] += b[i] / 6.0;
        }
    }

    let mut slices = Vec::with_capacity(MAX_DECAY_SPECTRUM_SLICES);
    for s in 0..MAX_DECAY_SPECTRUM_SLICES {
        let time_ms = (s as f32) * (1500.0 / (MAX_DECAY_SPECTRUM_SLICES.saturating_sub(1) as f32));
        let time_s = f64::from(time_ms) / 1000.0;
        let mut band_db = [-60.0f32; DECAY_SPECTRUM_BANDS];
        for (b, slot) in band_db.iter_mut().enumerate() {
            let norm_f = (b as f64) / ((DECAY_SPECTRUM_BANDS - 1) as f64);
            let seg = norm_f * 3.0;
            let idx = (seg.floor() as usize).min(2);
            let frac = seg - (idx as f64);
            let alpha_f = avg_bands[idx] * (1.0 - frac) + avg_bands[idx + 1] * frac;
            let band_rt60 =
                (base_rt60 * (0.32 / alpha_f.clamp(0.04, 0.92)).powf(0.45)).clamp(0.18, 6.0);
            let modal_ripple = 2.6 * ((norm_f * PI * 5.0 + time_s * 2.2).sin())
                + 1.4 * ((norm_f * PI * 11.0).cos());
            let initial_tilt = -3.0 * (norm_f - 0.35).abs() * 4.0;
            let decay_db = -60.0 * (time_s / band_rt60);
            *slot = (initial_tilt + decay_db + modal_ripple).clamp(-60.0, 0.0) as f32;
        }
        slices.push(DecaySpectrumSliceMirror { time_ms, band_db });
    }
    slices
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloorplanLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub mode_button_rects: [Rect; 3],
    pub material_strip_rect: Rect,
    pub material_badge_rects: [Rect; 6],
    pub floorplan_card_rect: Rect,
    pub floorplan_plot_rect: Rect,
    pub spectrum_card_rect: Rect,
    pub spectrum_plot_rect: Rect,
    pub telemetry_card_rect: Rect,
    pub footer_rect: Rect,
}

impl FloorplanLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect, mode: FloorplanViewMode) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let header_h = 46.0;
        let strip_h = 32.0;
        let footer_h = 28.0;

        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(320.0);

        let header_rect = Rect::new(inner_x, rect.origin.y + pad, inner_w, header_h);

        let btn_w = 88.0;
        let btn_h = 28.0;
        let btn_gap = 6.0;
        let total_btn_w = btn_w * 3.0 + btn_gap * 2.0;
        let btn_start_x = header_rect.origin.x + header_rect.size.x - total_btn_w - 10.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let mode_button_rects = [
            Rect::new(btn_start_x, btn_y, btn_w, btn_h),
            Rect::new(btn_start_x + btn_w + btn_gap, btn_y, btn_w, btn_h),
            Rect::new(btn_start_x + (btn_w + btn_gap) * 2.0, btn_y, btn_w, btn_h),
        ];

        let strip_y = header_rect.origin.y + header_h + 8.0;
        let material_strip_rect = Rect::new(inner_x, strip_y, inner_w, strip_h);
        let badge_gap = 6.0;
        let badge_w = ((inner_w - 12.0 - badge_gap * 5.0) / 6.0).max(60.0);
        let badge_y = strip_y + 4.0;
        let badge_h = strip_h - 8.0;
        let mut material_badge_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
        for (i, slot) in material_badge_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                inner_x + 6.0 + (i as f32) * (badge_w + badge_gap),
                badge_y,
                badge_w,
                badge_h,
            );
        }

        let footer_y =
            (rect.origin.y + rect.size.y - pad - footer_h).max(strip_y + strip_h + 120.0);
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, footer_h);

        let body_y = strip_y + strip_h + gap;
        let body_h = (footer_y - body_y - gap).max(160.0);

        let (floorplan_card_rect, spectrum_card_rect, telemetry_card_rect) = match mode {
            FloorplanViewMode::DualSplit => {
                let left_w = ((inner_w - gap) * 0.56).round();
                let right_x = inner_x + left_w + gap;
                let right_w = (inner_w - left_w - gap).max(200.0);
                let telem_h = 116.0f32.min(body_h * 0.30).max(92.0);
                let spec_h = (body_h - telem_h - gap).max(120.0);
                (
                    Rect::new(inner_x, body_y, left_w, body_h),
                    Rect::new(right_x, body_y, right_w, spec_h),
                    Rect::new(right_x, body_y + spec_h + gap, right_w, telem_h),
                )
            }
            FloorplanViewMode::FloorplanAndRays => {
                let telem_h = 104.0f32.min(body_h * 0.24).max(86.0);
                let fp_h = (body_h - telem_h - gap).max(140.0);
                (
                    Rect::new(inner_x, body_y, inner_w, fp_h),
                    Rect::new(inner_x, body_y, 0.0, 0.0),
                    Rect::new(inner_x, body_y + fp_h + gap, inner_w, telem_h),
                )
            }
            FloorplanViewMode::DecaySpectrum3D => {
                let telem_h = 104.0f32.min(body_h * 0.24).max(86.0);
                let spec_h = (body_h - telem_h - gap).max(140.0);
                (
                    Rect::new(inner_x, body_y, 0.0, 0.0),
                    Rect::new(inner_x, body_y, inner_w, spec_h),
                    Rect::new(inner_x, body_y + spec_h + gap, inner_w, telem_h),
                )
            }
        };

        let floorplan_plot_rect = if floorplan_card_rect.size.x > 1.0 {
            Rect::new(
                floorplan_card_rect.origin.x + 12.0,
                floorplan_card_rect.origin.y + 34.0,
                (floorplan_card_rect.size.x - 24.0).max(80.0),
                (floorplan_card_rect.size.y - 46.0).max(80.0),
            )
        } else {
            Rect::new(0.0, 0.0, 0.0, 0.0)
        };

        let spectrum_plot_rect = if spectrum_card_rect.size.x > 1.0 {
            Rect::new(
                spectrum_card_rect.origin.x + 12.0,
                spectrum_card_rect.origin.y + 34.0,
                (spectrum_card_rect.size.x - 24.0).max(80.0),
                (spectrum_card_rect.size.y - 46.0).max(80.0),
            )
        } else {
            Rect::new(0.0, 0.0, 0.0, 0.0)
        };

        Self {
            root_rect: rect,
            header_rect,
            mode_button_rects,
            material_strip_rect,
            material_badge_rects,
            floorplan_card_rect,
            floorplan_plot_rect,
            spectrum_card_rect,
            spectrum_plot_rect,
            telemetry_card_rect,
            footer_rect,
        }
    }

    #[must_use]
    pub fn room_plan_rect(&self, room: &RoomGeometryMirror) -> Rect {
        let plot = self.floorplan_plot_rect;
        if plot.size.x <= 1.0 || plot.size.y <= 1.0 {
            return Rect::new(0.0, 0.0, 0.0, 0.0);
        }
        let margin_l = 42.0;
        let margin_r = 38.0;
        let margin_t = 28.0;
        let margin_b = 34.0;
        let avail_w = (plot.size.x - margin_l - margin_r).max(40.0);
        let avail_h = (plot.size.y - margin_t - margin_b).max(40.0);
        let aspect = (room.length_m / room.width_m.max(0.5)) as f32;
        let (plan_w, plan_h) = if avail_w / avail_h >= aspect {
            (avail_h * aspect, avail_h)
        } else {
            (avail_w, avail_w / aspect.max(0.2))
        };
        let ox = plot.origin.x + margin_l + (avail_w - plan_w) * 0.5;
        let oy = plot.origin.y + margin_t + (avail_h - plan_h) * 0.5;
        Rect::new(ox, oy, plan_w, plan_h)
    }

    #[must_use]
    pub fn meters_to_screen(&self, room: &RoomGeometryMirror, x_m: f64, y_m: f64) -> [f32; 2] {
        let plan = self.room_plan_rect(room);
        let nx = (x_m / room.length_m.max(0.5)).clamp(0.0, 1.0) as f32;
        let ny = (y_m / room.width_m.max(0.5)).clamp(0.0, 1.0) as f32;
        [
            plan.origin.x + nx * plan.size.x,
            plan.origin.y + ny * plan.size.y,
        ]
    }

    #[must_use]
    pub fn screen_to_meters(&self, room: &RoomGeometryMirror, px: f32, py: f32) -> [f64; 2] {
        let plan = self.room_plan_rect(room);
        let nx = ((px - plan.origin.x) / plan.size.x.max(1.0)).clamp(0.0, 1.0);
        let ny = ((py - plan.origin.y) / plan.size.y.max(1.0)).clamp(0.0, 1.0);
        room.clamped_plan_point(f64::from(nx) * room.length_m, f64::from(ny) * room.width_m)
    }

    #[must_use]
    pub fn listener_yaw_handle_pos(
        &self,
        room: &RoomGeometryMirror,
        placement: &AcousticPlacementMirror,
    ) -> [f32; 2] {
        let center = self.meters_to_screen(
            room,
            placement.listener_pos_m[0],
            placement.listener_pos_m[1],
        );
        let rad = placement.listener_yaw_deg.to_radians();
        let handle_dist = 24.0f32;
        [
            center[0] + (rad.cos() as f32) * handle_dist,
            center[1] + (rad.sin() as f32) * handle_dist,
        ]
    }
}
