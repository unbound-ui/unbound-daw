use super::{
    AIR_ABSORPTION_NP_PER_M, AcousticPlacementSpec, EarlyReflectionSpec, MIN_DISTANCE_M,
    ReflectionRay, RoomGeometrySpec, SPEED_OF_SOUND_M_S, SpatialIrSynthError, validate_inputs,
};

#[derive(Debug, Clone)]
pub(crate) struct ImageSourcePath {
    pub order: u8,
    pub distance_center_m: f64,
    pub distance_left_m: f64,
    pub distance_right_m: f64,
    pub delay_center_ms: f64,
    pub band_gains_center: [f64; 4],
    pub band_gains_left: [f64; 4],
    pub band_gains_right: [f64; 4],
    pub azimuth_deg: f64,
    pub wall_mask: u8,
    pub avg_scattering: f64,
    pub bounce_points_m: Vec<[f64; 2]>,
}

pub(crate) fn ear_positions_m(placement: &AcousticPlacementSpec) -> ([f64; 3], [f64; 3]) {
    let yaw = placement.listener_yaw_deg.to_radians();
    let right_x = -yaw.sin();
    let right_y = yaw.cos();
    let half_ear = 0.5 * placement.ear_spacing_m;
    let r = placement.listener_pos_m;
    let left = [r[0] - half_ear * right_x, r[1] - half_ear * right_y, r[2]];
    let right = [r[0] + half_ear * right_x, r[1] + half_ear * right_y, r[2]];
    (left, right)
}

pub(crate) fn compute_azimuth_deg(
    listener_pos: [f64; 3],
    listener_yaw_deg: f64,
    target_pos: [f64; 3],
) -> f64 {
    let yaw = listener_yaw_deg.to_radians();
    let fwd_x = yaw.cos();
    let fwd_y = yaw.sin();
    let right_x = -yaw.sin();
    let right_y = yaw.cos();
    let dx = target_pos[0] - listener_pos[0];
    let dy = target_pos[1] - listener_pos[1];
    let fwd_proj = dx * fwd_x + dy * fwd_y;
    let right_proj = dx * right_x + dy * right_y;
    right_proj.atan2(fwd_proj).to_degrees()
}

fn image_coord_1d(n: i32, dim: f64, src: f64) -> f64 {
    let half = 0.5 * dim;
    let centered_src = src - half;
    let sign = if n.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
    half + (n as f64) * dim + sign * centered_src
}

fn axis_wall_counts(n: i32) -> (u32, u32) {
    if n == 0 {
        (0, 0)
    } else if n > 0 {
        let m = n as u32;
        (m.div_ceil(2), m / 2)
    } else {
        let m = (-n) as u32;
        (m / 2, m.div_ceil(2))
    }
}

fn distance_3d(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn fold_coord(u: f64, dim: f64) -> f64 {
    if dim <= 0.0 || !u.is_finite() {
        return 0.0;
    }
    let cell = (u / dim).floor() as i64;
    let rem = u - (cell as f64) * dim;
    let folded = if cell.rem_euclid(2) == 0 {
        rem
    } else {
        dim - rem
    };
    folded.clamp(0.0, dim)
}

fn collect_plane_crossings(start: f64, end: f64, dim: f64, out: &mut Vec<f64>) {
    let delta = end - start;
    if delta.abs() <= 1e-12 || dim <= 0.0 {
        return;
    }
    let c0 = (start / dim).floor() as i32;
    let c1 = (end / dim).floor() as i32;
    if c1 > c0 {
        for k in (c0 + 1)..=c1 {
            let plane = (k as f64) * dim;
            let t = (plane - start) / delta;
            if t > 1e-9 && t < 1.0 - 1e-9 {
                out.push(t);
            }
        }
    } else if c1 < c0 {
        for k in (c1 + 1)..=c0 {
            let plane = (k as f64) * dim;
            let t = (plane - start) / delta;
            if t > 1e-9 && t < 1.0 - 1e-9 {
                out.push(t);
            }
        }
    }
}

fn compute_bounce_points_2d(
    room: &RoomGeometrySpec,
    listener: [f64; 3],
    image_pos: [f64; 3],
    order: u8,
) -> Vec<[f64; 2]> {
    if order == 0 {
        return Vec::new();
    }
    let mut ts = Vec::new();
    collect_plane_crossings(listener[0], image_pos[0], room.length_m, &mut ts);
    collect_plane_crossings(listener[1], image_pos[1], room.width_m, &mut ts);
    collect_plane_crossings(listener[2], image_pos[2], room.height_m, &mut ts);
    ts.sort_by(|a, b| b.total_cmp(a));
    let mut points = Vec::with_capacity(ts.len());
    for t in ts {
        let qx = listener[0] + t * (image_pos[0] - listener[0]);
        let qy = listener[1] + t * (image_pos[1] - listener[1]);
        let fx = fold_coord(qx, room.length_m);
        let fy = fold_coord(qy, room.width_m);
        points.push([fx, fy]);
    }
    points
}

fn compute_band_gains(
    distance_m: f64,
    wall_counts: [u32; 6],
    room: &RoomGeometrySpec,
    air_absorption_scale: f64,
) -> [f64; 4] {
    let g_dist = 1.0 / distance_m.max(MIN_DISTANCE_M);
    let mut gains = [0.0_f64; 4];
    for (b, slot) in gains.iter_mut().enumerate() {
        let air_atten = (-AIR_ABSORPTION_NP_PER_M[b] * air_absorption_scale * distance_m).exp();
        let mut wall_factor = 1.0_f64;
        for (w, &count) in wall_counts.iter().enumerate() {
            if count > 0 {
                let refl = (1.0 - room.wall_materials[w].absorption_bands[b]).sqrt();
                wall_factor *= refl.powi(count as i32);
            }
        }
        *slot = g_dist * air_atten * wall_factor;
    }
    gains
}

pub(crate) fn enumerate_image_source_paths(
    room: &RoomGeometrySpec,
    placement: &AcousticPlacementSpec,
    early: &EarlyReflectionSpec,
) -> Result<Vec<ImageSourcePath>, SpatialIrSynthError> {
    validate_inputs(room, placement, early)?;
    let max_n = i32::from(early.max_order);
    let (ear_l, ear_r) = ear_positions_m(placement);
    let splay_tan = room.wall_splay_deg.to_radians().tan();
    let mut paths = Vec::new();

    for nx in -max_n..=max_n {
        let rem_x = max_n - nx.abs();
        for ny in -rem_x..=rem_x {
            let rem_xy = rem_x - ny.abs();
            for nz in -rem_xy..=rem_xy {
                let order = (nx.abs() + ny.abs() + nz.abs()) as u8;
                let mut px = image_coord_1d(nx, room.length_m, placement.source_pos_m[0]);
                let mut py = image_coord_1d(ny, room.width_m, placement.source_pos_m[1]);
                let mut pz = image_coord_1d(nz, room.height_m, placement.source_pos_m[2]);

                if order > 0 && splay_tan.abs() > 1e-12 {
                    let splay_scale = 0.08 * splay_tan * f64::from(order);
                    px += splay_scale * (ny as f64) * 0.25 * room.width_m;
                    py += splay_scale * (nx as f64) * 0.25 * room.length_m;
                    pz += splay_scale * ((nx - ny) as f64) * 0.15 * room.height_m;
                }

                let image_pos = [px, py, pz];
                let d_center = distance_3d(image_pos, placement.listener_pos_m);
                let d_left = distance_3d(image_pos, ear_l);
                let d_right = distance_3d(image_pos, ear_r);

                let base_delay_ms = (d_center / SPEED_OF_SOUND_M_S) * 1000.0;
                let delay_center_ms = if order == 0 {
                    base_delay_ms
                } else {
                    base_delay_ms + early.pre_delay_ms
                };

                let (k_front, k_back) = axis_wall_counts(nx);
                let (k_right, k_left) = axis_wall_counts(ny);
                let (k_ceiling, k_floor) = axis_wall_counts(nz);
                let wall_counts = [k_front, k_back, k_left, k_right, k_ceiling, k_floor];

                let mut wall_mask = 0u8;
                let mut scatter_sum = 0.0_f64;
                let mut scatter_count = 0u32;
                for (w, &count) in wall_counts.iter().enumerate() {
                    if count > 0 {
                        wall_mask |= 1u8 << w;
                        scatter_sum += room.wall_materials[w].scattering * f64::from(count);
                        scatter_count += count;
                    }
                }
                let avg_scattering = if scatter_count > 0 {
                    scatter_sum / f64::from(scatter_count)
                } else {
                    0.0
                };

                let band_gains_center =
                    compute_band_gains(d_center, wall_counts, room, early.air_absorption_scale);
                let band_gains_left =
                    compute_band_gains(d_left, wall_counts, room, early.air_absorption_scale);
                let band_gains_right =
                    compute_band_gains(d_right, wall_counts, room, early.air_absorption_scale);

                let azimuth_deg = compute_azimuth_deg(
                    placement.listener_pos_m,
                    placement.listener_yaw_deg,
                    image_pos,
                );
                let bounce_points_m =
                    compute_bounce_points_2d(room, placement.listener_pos_m, image_pos, order);

                paths.push(ImageSourcePath {
                    order,
                    distance_center_m: d_center,
                    distance_left_m: d_left,
                    distance_right_m: d_right,
                    delay_center_ms,
                    band_gains_center,
                    band_gains_left,
                    band_gains_right,
                    azimuth_deg,
                    wall_mask,
                    avg_scattering,
                    bounce_points_m,
                });
            }
        }
    }

    paths.sort_by(|a, b| {
        a.delay_center_ms
            .total_cmp(&b.delay_center_ms)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.wall_mask.cmp(&b.wall_mask))
            .then_with(|| a.azimuth_deg.total_cmp(&b.azimuth_deg))
    });

    Ok(paths)
}

pub fn trace_image_source_rays(
    room: &RoomGeometrySpec,
    placement: &AcousticPlacementSpec,
    early: &EarlyReflectionSpec,
) -> Result<Vec<ReflectionRay>, SpatialIrSynthError> {
    let paths = enumerate_image_source_paths(room, placement, early)?;
    let early_scale = 10.0_f64.powf(early.early_level_db / 20.0);
    let mut rays = Vec::with_capacity(paths.len());
    for path in paths {
        let mean_gain = 0.25
            * (path.band_gains_center[0]
                + path.band_gains_center[1]
                + path.band_gains_center[2]
                + path.band_gains_center[3]);
        let scaled_gain = if path.order == 0 {
            mean_gain
        } else {
            mean_gain * early_scale
        };
        rays.push(ReflectionRay {
            order: path.order,
            bounce_points_m: path.bounce_points_m,
            delay_ms: path.delay_center_ms,
            gain_linear: scaled_gain as f32,
            azimuth_deg: path.azimuth_deg as f32,
            wall_mask: path.wall_mask,
        });
    }
    Ok(rays)
}
