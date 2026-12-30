use unbound_ui::math::{Rect, Vec2};

use crate::views::spatial_dome_ui::state::TrajectoryInterpMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DomeViewMode {
    TopDown,
    Side,
    #[default]
    Isometric,
}

impl DomeViewMode {
    pub const ALL: [Self; 3] = [Self::TopDown, Self::Side, Self::Isometric];
}

#[must_use]
pub fn wrap_azimuth_deg(deg: f64) -> f64 {
    if !deg.is_finite() {
        return 0.0;
    }
    let mut wrapped = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    wrapped
}

#[must_use]
pub fn shortest_arc_delta_deg(from_deg: f64, to_deg: f64) -> f64 {
    let a = wrap_azimuth_deg(from_deg);
    let b = wrap_azimuth_deg(to_deg);
    let mut delta = (b - a + 180.0).rem_euclid(360.0) - 180.0;
    if delta <= -180.0 {
        delta += 360.0;
    }
    delta
}

#[must_use]
pub fn spherical_to_cartesian(azimuth_deg: f64, elevation_deg: f64, radius: f64) -> [f64; 3] {
    let az = if azimuth_deg.is_finite() {
        azimuth_deg.to_radians()
    } else {
        0.0
    };
    let el = if elevation_deg.is_finite() {
        elevation_deg.clamp(-90.0, 90.0).to_radians()
    } else {
        0.0
    };
    let r = if radius.is_finite() {
        radius.max(0.0)
    } else {
        0.0
    };
    let cos_el = el.cos();
    let x = -r * cos_el * az.sin();
    let y = r * cos_el * az.cos();
    let z = r * el.sin();
    [x, y, z]
}

#[must_use]
pub fn cartesian_to_spherical(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let sx = if x.is_finite() { x } else { 0.0 };
    let sy = if y.is_finite() { y } else { 0.0 };
    let sz = if z.is_finite() { z } else { 0.0 };
    let r = (sx * sx + sy * sy + sz * sz).sqrt();
    if r <= 1e-12 {
        return (0.0, 0.0, 0.0);
    }
    let az = (-sx).atan2(sy).to_degrees();
    let el = (sz / r).clamp(-1.0, 1.0).asin().to_degrees();
    (wrap_azimuth_deg(az), el.clamp(-90.0, 90.0), r)
}

#[must_use]
pub fn dome_origin_and_radius(plot_rect: Rect, mode: DomeViewMode) -> (Vec2, f32) {
    let radius = (plot_rect.size.x.min(plot_rect.size.y) * 0.39).max(40.0);
    let center_x = plot_rect.origin.x + plot_rect.size.x * 0.5;
    let center_y = match mode {
        DomeViewMode::TopDown => plot_rect.origin.y + plot_rect.size.y * 0.52,
        DomeViewMode::Side => plot_rect.origin.y + plot_rect.size.y * 0.68,
        DomeViewMode::Isometric => plot_rect.origin.y + plot_rect.size.y * 0.64,
    };
    (Vec2::new(center_x, center_y), radius)
}

#[must_use]
pub fn project_dome_point(
    plot_rect: Rect,
    mode: DomeViewMode,
    azimuth_deg: f64,
    elevation_deg: f64,
    norm_radius: f64,
) -> Vec2 {
    let (origin, r_px) = dome_origin_and_radius(plot_rect, mode);
    let nr = if norm_radius.is_finite() {
        norm_radius.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let [x, y, z] = spherical_to_cartesian(azimuth_deg, elevation_deg, nr);
    match mode {
        DomeViewMode::TopDown => {
            Vec2::new(origin.x + (x as f32) * r_px, origin.y - (y as f32) * r_px)
        }
        DomeViewMode::Side => Vec2::new(origin.x + (x as f32) * r_px, origin.y - (z as f32) * r_px),
        DomeViewMode::Isometric => {
            let yaw = 0.42_f64;
            let cos_y = yaw.cos();
            let sin_y = yaw.sin();
            let rx = x * cos_y - y * sin_y;
            let ry = x * sin_y + y * cos_y;
            let sx = rx as f32 * r_px;
            let sy = (-(z * 0.92 + ry * 0.36)) as f32 * r_px;
            Vec2::new(origin.x + sx, origin.y + sy)
        }
    }
}

#[must_use]
pub fn project_ground_shadow(
    plot_rect: Rect,
    mode: DomeViewMode,
    azimuth_deg: f64,
    elevation_deg: f64,
    norm_radius: f64,
) -> Vec2 {
    let clamped_el = elevation_deg.clamp(-90.0, 90.0);
    let ground_scale = norm_radius * clamped_el.to_radians().cos();
    project_dome_point(plot_rect, mode, azimuth_deg, 0.0, ground_scale)
}

#[must_use]
pub fn unproject_dome_point(
    plot_rect: Rect,
    mode: DomeViewMode,
    px: f32,
    py: f32,
    current_azimuth_deg: f64,
    current_elevation_deg: f64,
) -> (f64, f64) {
    if !px.is_finite() || !py.is_finite() {
        return (
            wrap_azimuth_deg(current_azimuth_deg),
            current_elevation_deg.clamp(-90.0, 90.0),
        );
    }
    let (origin, r_px) = dome_origin_and_radius(plot_rect, mode);
    let dx = f64::from((px - origin.x) / r_px.max(1.0));
    let dy = f64::from((py - origin.y) / r_px.max(1.0));

    match mode {
        DomeViewMode::TopDown => {
            let x = dx;
            let y = -dy;
            let horiz = (x * x + y * y).sqrt();
            if horiz <= 1e-6 {
                return (
                    wrap_azimuth_deg(current_azimuth_deg),
                    current_elevation_deg.clamp(-90.0, 90.0),
                );
            }
            let az = (-x).atan2(y).to_degrees();
            let el = (1.0 - horiz.clamp(0.0, 1.0)).clamp(0.0, 1.0) * 90.0;
            (wrap_azimuth_deg(az), el)
        }
        DomeViewMode::Side => {
            let x = dx.clamp(-1.0, 1.0);
            let z = (-dy).clamp(-1.0, 1.0);
            let y_sign = if current_azimuth_deg.abs() > 90.0 {
                -1.0
            } else {
                1.0
            };
            let y_sq = (1.0 - x * x - z * z).max(0.0);
            let y = y_sign * y_sq.sqrt();
            let (az, el, _) = cartesian_to_spherical(x, y, z);
            (az, el)
        }
        DomeViewMode::Isometric => {
            let horiz_el = current_elevation_deg.clamp(-90.0, 90.0);
            let z_approx = horiz_el.to_radians().sin() * 0.92;
            let rx = dx;
            let ry = ((-dy) - z_approx) / 0.36;
            let yaw = 0.42_f64;
            let cos_y = yaw.cos();
            let sin_y = yaw.sin();
            let x = rx * cos_y + ry * sin_y;
            let y = -rx * sin_y + ry * cos_y;
            let horiz = (x * x + y * y).sqrt();
            if horiz <= 1e-6 {
                return (wrap_azimuth_deg(current_azimuth_deg), horiz_el);
            }
            let az = (-x).atan2(y).to_degrees();
            let el = (1.0 - horiz.clamp(0.0, 1.0)).clamp(0.0, 1.0) * 90.0;
            (wrap_azimuth_deg(az), el)
        }
    }
}

#[must_use]
pub fn interpolate_scalar(
    p0: f64,
    p1: f64,
    p2: f64,
    p3: f64,
    t: f64,
    mode: TrajectoryInterpMode,
) -> f64 {
    let k = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match mode {
        TrajectoryInterpMode::Step => {
            if k >= 1.0 {
                p2
            } else {
                p1
            }
        }
        TrajectoryInterpMode::Linear => p1 + (p2 - p1) * k,
        TrajectoryInterpMode::CatmullRom => {
            let t2 = k * k;
            let t3 = t2 * k;
            0.5 * ((2.0 * p1)
                + (-p0 + p2) * k
                + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
        }
    }
}

#[must_use]
pub fn interpolate_azimuth_deg(
    a0: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    t: f64,
    mode: TrajectoryInterpMode,
) -> f64 {
    let base = wrap_azimuth_deg(a1);
    let u0 = base + shortest_arc_delta_deg(base, a0);
    let u1 = base;
    let u2 = base + shortest_arc_delta_deg(base, a2);
    let u3 = u2 + shortest_arc_delta_deg(u2, a3);
    wrap_azimuth_deg(interpolate_scalar(u0, u1, u2, u3, t, mode))
}
