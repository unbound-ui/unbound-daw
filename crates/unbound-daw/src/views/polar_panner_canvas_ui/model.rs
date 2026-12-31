use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const MAX_POLAR_PANNER_CANVAS_PRIMITIVES: usize = 1150;
pub const MAX_VISIBLE_POLAR_OBJECTS: usize = 24;
pub const MAX_TRAIL_POINTS: usize = 64;

pub const MIN_VIEWPORT_W: f32 = 320.0;
pub const MIN_VIEWPORT_H: f32 = 240.0;

pub const MIN_AZIMUTH_DEG: f32 = -180.0;
pub const MAX_AZIMUTH_DEG: f32 = 180.0;
pub const MIN_ELEVATION_DEG: f32 = -90.0;
pub const MAX_ELEVATION_DEG: f32 = 90.0;

#[derive(Debug, Clone, PartialEq)]
pub struct PolarObjectMarkerView {
    pub object_id: String,
    pub display_name: String,
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub distance_norm: f32,
    pub spread: f32,
    pub selected: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolarPannerCanvasViewModel {
    pub theme_id: DawThemeId,
    pub layout_label: String,
    pub binaural_enabled: bool,
    pub head_yaw_deg: f32,
    pub objects: Vec<PolarObjectMarkerView>,
    pub trail_points: Vec<(f32, f32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolarPannerRenderStats {
    pub primitive_count: usize,
    pub rendered_object_count: usize,
    pub theme_id: DawThemeId,
}

#[must_use]
pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[must_use]
pub fn sanitize_viewport_dim(value: f32, minimum: f32) -> f32 {
    let safe = sanitize_finite(value, minimum);
    if safe < minimum { minimum } else { safe }
}

#[must_use]
pub fn wrap_azimuth_deg(azimuth_deg: f32) -> f32 {
    let safe = sanitize_finite(azimuth_deg, 0.0);
    let mut wrapped = (safe + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped = 180.0;
    }
    wrapped
}

#[must_use]
pub fn clamp_elevation_deg(elevation_deg: f32) -> f32 {
    sanitize_finite(elevation_deg, 0.0).clamp(MIN_ELEVATION_DEG, MAX_ELEVATION_DEG)
}

#[must_use]
pub fn clamp_unit(value: f32) -> f32 {
    sanitize_finite(value, 0.0).clamp(0.0, 1.0)
}

#[must_use]
pub fn polar_to_disc_point(
    center: Vec2,
    radius: f32,
    azimuth_deg: f32,
    distance_norm: f32,
) -> Vec2 {
    let rad = wrap_azimuth_deg(azimuth_deg).to_radians();
    let dist = clamp_unit(distance_norm);
    let scaled = radius.max(0.0) * dist;
    Vec2::new(center.x + scaled * rad.sin(), center.y - scaled * rad.cos())
}

#[must_use]
pub fn elevation_to_arc_point(
    origin: Vec2,
    radius: f32,
    elevation_deg: f32,
    distance_norm: f32,
) -> Vec2 {
    let rad = clamp_elevation_deg(elevation_deg).to_radians();
    let dist = clamp_unit(distance_norm).max(0.18);
    let scaled = radius.max(0.0) * dist;
    Vec2::new(origin.x + scaled * rad.cos(), origin.y - scaled * rad.sin())
}

#[must_use]
pub fn trail_coord_to_disc_point(center: Vec2, radius: f32, point: (f32, f32)) -> Vec2 {
    let x = sanitize_finite(point.0, 0.0).clamp(-1.0, 1.0);
    let y = sanitize_finite(point.1, 0.0).clamp(-1.0, 1.0);
    let len_sq = x * x + y * y;
    let (nx, ny) = if len_sq > 1.0 {
        let inv = 1.0 / len_sq.sqrt();
        (x * inv, y * inv)
    } else {
        (x, y)
    };
    let r = radius.max(0.0);
    Vec2::new(center.x + nx * r, center.y - ny * r)
}
