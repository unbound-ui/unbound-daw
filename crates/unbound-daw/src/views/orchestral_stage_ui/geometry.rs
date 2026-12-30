use unbound_ui::math::{Rect, Vec2};

pub const STAGE_X_MIN_METERS: f32 = -10.0;
pub const STAGE_X_MAX_METERS: f32 = 10.0;
pub const STAGE_Y_MIN_METERS: f32 = 0.0;
pub const STAGE_Y_MAX_METERS: f32 = 14.0;
pub const STAGE_VIEW_Y_MIN_METERS: f32 = -8.0;
pub const STAGE_VIEW_Y_MAX_METERS: f32 = 14.5;
pub const HALL_WIDTH_METERS: f32 = 22.0;
pub const HALL_DEPTH_METERS: f32 = 36.0;
pub const HALL_HEIGHT_METERS: f32 = 14.0;
pub const SPEED_OF_SOUND_MPS: f32 = 343.0;
pub const STAGE_MAX_SECTIONS: usize = 32;
pub const STAGE_MAX_PRIMITIVES: usize = 1350;
pub const NODE_HIT_RADIUS_PX: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicNodeSpec {
    pub label_zh: &'static str,
    pub x_meters: f32,
    pub y_meters: f32,
    pub height_meters: f32,
    pub is_primary_tree: bool,
}

pub const MIC_ARRAY_SPECS: [MicNodeSpec; 7] = [
    MicNodeSpec {
        label_zh: "主左",
        x_meters: -1.0,
        y_meters: -0.5,
        height_meters: 3.2,
        is_primary_tree: true,
    },
    MicNodeSpec {
        label_zh: "主中",
        x_meters: 0.0,
        y_meters: -1.7,
        height_meters: 3.2,
        is_primary_tree: true,
    },
    MicNodeSpec {
        label_zh: "主右",
        x_meters: 1.0,
        y_meters: -0.5,
        height_meters: 3.2,
        is_primary_tree: true,
    },
    MicNodeSpec {
        label_zh: "翼左",
        x_meters: -4.5,
        y_meters: -0.3,
        height_meters: 3.2,
        is_primary_tree: false,
    },
    MicNodeSpec {
        label_zh: "翼右",
        x_meters: 4.5,
        y_meters: -0.3,
        height_meters: 3.2,
        is_primary_tree: false,
    },
    MicNodeSpec {
        label_zh: "环境左",
        x_meters: -3.0,
        y_meters: -7.5,
        height_meters: 4.5,
        is_primary_tree: false,
    },
    MicNodeSpec {
        label_zh: "环境右",
        x_meters: 3.0,
        y_meters: -7.5,
        height_meters: 4.5,
        is_primary_tree: false,
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageViewportGeometry {
    pub viewport_rect: Rect,
    pub header_rect: Rect,
    pub stage_rect: Rect,
    pub footer_rect: Rect,
    pub layout_btn_rect: Rect,
    pub mic_btn_rect: Rect,
    pub rays_btn_rect: Rect,
}

impl StageViewportGeometry {
    #[must_use]
    pub fn from_viewport(viewport_width: f32, viewport_height: f32) -> Self {
        let width = if viewport_width.is_finite() {
            viewport_width.max(360.0)
        } else {
            960.0
        };
        let height = if viewport_height.is_finite() {
            viewport_height.max(300.0)
        } else {
            640.0
        };
        let pad = 12.0;
        let header_h = 56.0;
        let footer_h = 58.0;
        let gap = 8.0;
        let inner_w = (width - pad * 2.0).max(240.0);
        let stage_y = pad + header_h + gap;
        let stage_h = (height - pad * 2.0 - header_h - footer_h - gap * 2.0).max(160.0);
        let footer_y = stage_y + stage_h + gap;

        let header_rect = Rect::new(pad, pad, inner_w, header_h);
        let stage_rect = Rect::new(pad, stage_y, inner_w, stage_h);
        let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);

        let btn_h = 26.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let rays_w = 122.0;
        let mic_w = 122.0;
        let layout_w = 88.0;
        let rays_x = (header_rect.origin.x + header_rect.size.x - pad - rays_w).max(pad);
        let mic_x = (rays_x - 8.0 - mic_w).max(pad);
        let layout_x = (mic_x - 8.0 - layout_w).max(pad);

        Self {
            viewport_rect: Rect::new(0.0, 0.0, width, height),
            header_rect,
            stage_rect,
            footer_rect,
            layout_btn_rect: Rect::new(layout_x, btn_y, layout_w, btn_h),
            mic_btn_rect: Rect::new(mic_x, btn_y, mic_w, btn_h),
            rays_btn_rect: Rect::new(rays_x, btn_y, rays_w, btn_h),
        }
    }

    #[must_use]
    pub fn stage_meters_to_canvas(&self, x_meters: f32, y_meters: f32) -> Vec2 {
        let inset_x = 24.0;
        let inset_y = 20.0;
        let usable_w = (self.stage_rect.size.x - inset_x * 2.0).max(40.0);
        let usable_h = (self.stage_rect.size.y - inset_y * 2.0).max(40.0);
        let norm_x = ((x_meters - STAGE_X_MIN_METERS) / (STAGE_X_MAX_METERS - STAGE_X_MIN_METERS))
            .clamp(0.0, 1.0);
        let norm_y = ((y_meters - STAGE_VIEW_Y_MIN_METERS)
            / (STAGE_VIEW_Y_MAX_METERS - STAGE_VIEW_Y_MIN_METERS))
            .clamp(0.0, 1.0);
        let px = self.stage_rect.origin.x + inset_x + norm_x * usable_w;
        let py = self.stage_rect.origin.y + inset_y + (1.0 - norm_y) * usable_h;
        Vec2::new(px, py)
    }

    #[must_use]
    pub fn canvas_to_stage_meters(&self, canvas_x: f32, canvas_y: f32) -> (f32, f32) {
        let inset_x = 24.0;
        let inset_y = 20.0;
        let usable_w = (self.stage_rect.size.x - inset_x * 2.0).max(40.0);
        let usable_h = (self.stage_rect.size.y - inset_y * 2.0).max(40.0);
        let norm_x = ((canvas_x - (self.stage_rect.origin.x + inset_x)) / usable_w).clamp(0.0, 1.0);
        let norm_y =
            (1.0 - (canvas_y - (self.stage_rect.origin.y + inset_y)) / usable_h).clamp(0.0, 1.0);
        let raw_x = STAGE_X_MIN_METERS + norm_x * (STAGE_X_MAX_METERS - STAGE_X_MIN_METERS);
        let raw_y =
            STAGE_VIEW_Y_MIN_METERS + norm_y * (STAGE_VIEW_Y_MAX_METERS - STAGE_VIEW_Y_MIN_METERS);
        (
            raw_x.clamp(STAGE_X_MIN_METERS, STAGE_X_MAX_METERS),
            raw_y.clamp(STAGE_Y_MIN_METERS, STAGE_Y_MAX_METERS),
        )
    }

    #[must_use]
    pub fn podium_canvas_pos(&self) -> Vec2 {
        self.stage_meters_to_canvas(0.0, 0.0)
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_early_reflection_ms(stage_x_meters: f32, stage_y_meters: f32) -> f32 {
    let x = if stage_x_meters.is_finite() {
        stage_x_meters.clamp(STAGE_X_MIN_METERS, STAGE_X_MAX_METERS)
    } else {
        0.0
    };
    let y = if stage_y_meters.is_finite() {
        stage_y_meters.clamp(STAGE_Y_MIN_METERS, STAGE_Y_MAX_METERS)
    } else {
        0.0
    };
    let mic_x = 0.0_f32;
    let mic_y = -1.7_f32;
    let mic_z = 3.2_f32;
    let src_z = 1.2_f32;
    let dz = mic_z - src_z;
    let direct_dist = ((x - mic_x).powi(2) + (y - mic_y).powi(2) + dz * dz).sqrt();

    let half_w = HALL_WIDTH_METERS * 0.5;
    let left_wall_img_x = -2.0 * half_w - x;
    let right_wall_img_x = 2.0 * half_w - x;
    let back_wall_img_y = 2.0 * (STAGE_Y_MAX_METERS + 1.0) - y;

    let d_left = ((left_wall_img_x - mic_x).powi(2) + (y - mic_y).powi(2) + dz * dz).sqrt();
    let d_right = ((right_wall_img_x - mic_x).powi(2) + (y - mic_y).powi(2) + dz * dz).sqrt();
    let d_back = ((x - mic_x).powi(2) + (back_wall_img_y - mic_y).powi(2) + dz * dz).sqrt();

    let earliest_wall_dist = d_left.min(d_right).min(d_back);
    let delta_m = (earliest_wall_dist - direct_dist).max(0.0);
    (delta_m / SPEED_OF_SOUND_MPS) * 1000.0
}
