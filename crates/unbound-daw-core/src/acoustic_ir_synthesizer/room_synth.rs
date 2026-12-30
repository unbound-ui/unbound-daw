use std::f64::consts::PI;

use super::rng::DeterministicRng;
use super::sculpt::apply_ir_sculpting;
use super::types::{
    AcousticRoomSpec, AcousticSynthError, BAND_CENTERS_HZ, IrSculptParams, MAX_IR_DURATION_S,
    MAX_SAMPLE_RATE, MIN_SAMPLE_RATE, TrueStereoIrBuffer,
};

const SPEED_OF_SOUND_M_S: f64 = 343.0;
const MAX_IMAGE_ORDER: i32 = 4;
const LN_1000: f64 = 6.907_755_278_982_137;
const AIR_ATTEN_NEPER_PER_M: [f64; 6] = [0.0001, 0.0003, 0.0007, 0.0014, 0.0030, 0.0080];

pub fn compute_sabine_eyring_rt60(room: &AcousticRoomSpec) -> [f64; 6] {
    let l = room.length_m.max(0.5);
    let w = room.width_m.max(0.5);
    let h = room.height_m.max(0.5);
    let volume = l * w * h;
    let areas = [w * h, w * h, l * h, l * h, l * w, l * w];
    let total_area: f64 = areas.iter().sum();
    let air_scale = if room.air_absorption_scale.is_finite() {
        room.air_absorption_scale.clamp(0.0, 10.0)
    } else {
        1.0
    };

    let mut rt60 = [0.0_f64; 6];
    for (band, rt60_slot) in rt60.iter_mut().enumerate() {
        let mut weighted_alpha = 0.0_f64;
        for (wall_idx, &area) in areas.iter().enumerate() {
            let alpha = room.walls[wall_idx].alpha[band];
            let safe_alpha = if alpha.is_finite() {
                alpha.clamp(0.001, 0.999)
            } else {
                0.2
            };
            weighted_alpha += area * safe_alpha;
        }
        let mean_alpha = (weighted_alpha / total_area).clamp(0.001, 0.999);
        let eyring_absorption = -total_area * (1.0 - mean_alpha).ln();
        let air_term = 4.0 * AIR_ATTEN_NEPER_PER_M[band] * volume * air_scale;
        let denom = (eyring_absorption + air_term).max(1e-6);
        *rt60_slot = (0.161 * volume / denom).clamp(0.05, MAX_IR_DURATION_S);
    }
    rt60
}

pub fn synthesize_room_ir(
    room: &AcousticRoomSpec,
    sculpt: &IrSculptParams,
    sample_rate: u32,
    max_duration_s: f64,
) -> Result<TrueStereoIrBuffer, AcousticSynthError> {
    validate_room_spec(room)?;
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(AcousticSynthError::InvalidSampleRate(sample_rate));
    }
    if !max_duration_s.is_finite() || max_duration_s <= 0.0 || max_duration_s > MAX_IR_DURATION_S {
        return Err(AcousticSynthError::InvalidDuration(max_duration_s));
    }

    let sr = sample_rate as f64;
    let frame_count = ((max_duration_s * sr).round() as usize).max(1);
    let band_rt60 = compute_sabine_eyring_rt60(room);

    let ear_half = (room.listener_ear_spacing_m * 0.5).clamp(0.01, room.width_m * 0.25);
    let src_half = (ear_half * 2.0).clamp(0.05, room.width_m * 0.25);

    let src_l = [
        room.source_pos_m[0],
        (room.source_pos_m[1] - src_half).clamp(0.05, room.width_m - 0.05),
        room.source_pos_m[2],
    ];
    let src_r = [
        room.source_pos_m[0],
        (room.source_pos_m[1] + src_half).clamp(0.05, room.width_m - 0.05),
        room.source_pos_m[2],
    ];
    let ear_l = [
        room.listener_pos_m[0],
        (room.listener_pos_m[1] - ear_half).clamp(0.05, room.width_m - 0.05),
        room.listener_pos_m[2],
    ];
    let ear_r = [
        room.listener_pos_m[0],
        (room.listener_pos_m[1] + ear_half).clamp(0.05, room.width_m - 0.05),
        room.listener_pos_m[2],
    ];

    let master_rng = DeterministicRng::from_seed(room.seed);
    let mut ll = synthesize_channel(
        room,
        src_l,
        ear_l,
        sr,
        frame_count,
        &band_rt60,
        master_rng.derive_stream(1),
    );
    let mut lr = synthesize_channel(
        room,
        src_l,
        ear_r,
        sr,
        frame_count,
        &band_rt60,
        master_rng.derive_stream(2),
    );
    let mut rl = synthesize_channel(
        room,
        src_r,
        ear_l,
        sr,
        frame_count,
        &band_rt60,
        master_rng.derive_stream(3),
    );
    let mut rr = synthesize_channel(
        room,
        src_r,
        ear_r,
        sr,
        frame_count,
        &band_rt60,
        master_rng.derive_stream(4),
    );

    let peak = max_abs(&ll)
        .max(max_abs(&lr))
        .max(max_abs(&rl))
        .max(max_abs(&rr));
    if peak > 1e-9 {
        let scale = 0.9 / peak;
        for v in ll.iter_mut() {
            *v *= scale;
        }
        for v in lr.iter_mut() {
            *v *= scale;
        }
        for v in rl.iter_mut() {
            *v *= scale;
        }
        for v in rr.iter_mut() {
            *v *= scale;
        }
    }

    let raw = TrueStereoIrBuffer {
        sample_rate,
        frame_count,
        ll: ll.into_iter().map(|v| v as f32).collect(),
        lr: lr.into_iter().map(|v| v as f32).collect(),
        rl: rl.into_iter().map(|v| v as f32).collect(),
        rr: rr.into_iter().map(|v| v as f32).collect(),
    };
    apply_ir_sculpting(&raw, sculpt)
}

fn validate_room_spec(room: &AcousticRoomSpec) -> Result<(), AcousticSynthError> {
    if !room.length_m.is_finite() || room.length_m <= 0.5 || room.length_m > 300.0 {
        return Err(AcousticSynthError::InvalidRoomDimension("length_m"));
    }
    if !room.width_m.is_finite() || room.width_m <= 0.5 || room.width_m > 300.0 {
        return Err(AcousticSynthError::InvalidRoomDimension("width_m"));
    }
    if !room.height_m.is_finite() || room.height_m <= 0.5 || room.height_m > 150.0 {
        return Err(AcousticSynthError::InvalidRoomDimension("height_m"));
    }
    let dims = [room.length_m, room.width_m, room.height_m];
    for (axis, &limit) in dims.iter().enumerate() {
        let s = room.source_pos_m[axis];
        let l = room.listener_pos_m[axis];
        if !s.is_finite() || s <= 0.0 || s >= limit {
            return Err(AcousticSynthError::InvalidRoomDimension("source_pos_m"));
        }
        if !l.is_finite() || l <= 0.0 || l >= limit {
            return Err(AcousticSynthError::InvalidRoomDimension("listener_pos_m"));
        }
    }
    if !room.listener_ear_spacing_m.is_finite()
        || room.listener_ear_spacing_m <= 0.0
        || room.listener_ear_spacing_m > 2.0
    {
        return Err(AcousticSynthError::InvalidRoomDimension(
            "listener_ear_spacing_m",
        ));
    }
    if !room.air_absorption_scale.is_finite() || room.air_absorption_scale < 0.0 {
        return Err(AcousticSynthError::InvalidRoomDimension(
            "air_absorption_scale",
        ));
    }
    if !room.diffusion_pct.is_finite() || room.diffusion_pct < 0.0 || room.diffusion_pct > 100.0 {
        return Err(AcousticSynthError::InvalidRoomDimension("diffusion_pct"));
    }
    for (wall_idx, wall) in room.walls.iter().enumerate() {
        for (band_idx, &alpha) in wall.alpha.iter().enumerate() {
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return Err(AcousticSynthError::InvalidAbsorption {
                    wall: wall_idx,
                    band: band_idx,
                    value: alpha,
                });
            }
        }
    }
    Ok(())
}

fn synthesize_channel(
    room: &AcousticRoomSpec,
    source: [f64; 3],
    listener: [f64; 3],
    sr: f64,
    frame_count: usize,
    band_rt60: &[f64; 6],
    mut rng: DeterministicRng,
) -> Vec<f64> {
    let mut out = vec![0.0_f64; frame_count];
    let direct_dist = dist3(source, listener).max(0.25);
    let direct_time_s = direct_dist / SPEED_OF_SOUND_M_S;

    render_image_sources(room, source, listener, sr, &mut out);

    let late = render_velvet_late_tail(
        room,
        direct_time_s,
        direct_dist,
        sr,
        frame_count,
        band_rt60,
        &mut rng,
    );
    for (dst, src) in out.iter_mut().zip(late.iter()) {
        *dst += *src;
    }
    out
}

fn render_image_sources(
    room: &AcousticRoomSpec,
    source: [f64; 3],
    listener: [f64; 3],
    sr: f64,
    out: &mut [f64],
) {
    let frame_count = out.len();
    let dims = [room.length_m, room.width_m, room.height_m];

    let mut refl_mean = [0.0_f64; 6];
    for (w, slot) in refl_mean.iter_mut().enumerate() {
        let mut sum = 0.0_f64;
        for &alpha in &room.walls[w].alpha {
            sum += (1.0 - alpha.clamp(0.0, 0.999)).sqrt();
        }
        *slot = sum / 6.0;
    }

    for nx in -MAX_IMAGE_ORDER..=MAX_IMAGE_ORDER {
        for ny in -MAX_IMAGE_ORDER..=MAX_IMAGE_ORDER {
            for nz in -MAX_IMAGE_ORDER..=MAX_IMAGE_ORDER {
                let order = nx.abs() + ny.abs() + nz.abs();
                if order > MAX_IMAGE_ORDER {
                    continue;
                }
                let img = [
                    image_coord(nx, source[0], dims[0]),
                    image_coord(ny, source[1], dims[1]),
                    image_coord(nz, source[2], dims[2]),
                ];
                let d = dist3(img, listener).max(0.25);
                let sample_pos = (d / SPEED_OF_SOUND_M_S) * sr;
                let base_idx = sample_pos.floor() as usize;
                if base_idx >= frame_count {
                    continue;
                }
                let frac = sample_pos - (base_idx as f64);

                let (x_neg, x_pos) = wall_hit_counts(nx);
                let (y_neg, y_pos) = wall_hit_counts(ny);
                let (z_neg, z_pos) = wall_hit_counts(nz);

                let gain = refl_mean[0].powi(x_neg)
                    * refl_mean[1].powi(x_pos)
                    * refl_mean[2].powi(y_neg)
                    * refl_mean[3].powi(y_pos)
                    * refl_mean[4].powi(z_pos)
                    * refl_mean[5].powi(z_neg)
                    / d;

                let air_atten = (-0.0012 * room.air_absorption_scale * d).exp();
                let amp = gain * air_atten;

                out[base_idx] += amp * (1.0 - frac);
                if base_idx + 1 < frame_count {
                    out[base_idx + 1] += amp * frac;
                }
            }
        }
    }
}

fn image_coord(n: i32, coord: f64, dim: f64) -> f64 {
    if n.rem_euclid(2) == 0 {
        (n as f64) * dim + coord
    } else {
        ((n + 1) as f64) * dim - coord
    }
}

fn wall_hit_counts(n: i32) -> (i32, i32) {
    if n > 0 {
        (n / 2, (n + 1) / 2)
    } else if n < 0 {
        let m = -n;
        ((m + 1) / 2, m / 2)
    } else {
        (0, 0)
    }
}

fn render_velvet_late_tail(
    room: &AcousticRoomSpec,
    direct_time_s: f64,
    direct_dist: f64,
    sr: f64,
    frame_count: usize,
    band_rt60: &[f64; 6],
    rng: &mut DeterministicRng,
) -> Vec<f64> {
    let mut late = vec![0.0_f64; frame_count];
    let density = 1200.0 + 1800.0 * (room.diffusion_pct / 100.0).clamp(0.0, 1.0);
    let grid = ((sr / density).round() as usize).max(4);
    let start_sample = ((direct_time_s * sr).round() as usize).min(frame_count);
    let fade_in_s = 0.025_f64;
    let base_level = (0.32 / direct_dist.sqrt()).clamp(0.05, 0.5);

    let mut raw_velvet = vec![0.0_f64; frame_count];
    let mut pos = start_sample;
    while pos < frame_count {
        let offset = ((rng.next_f64_unit() * (grid as f64)).floor() as usize).min(grid - 1);
        let idx = pos + offset;
        if idx < frame_count {
            let t_rel = ((idx - start_sample) as f64) / sr;
            let fade = if t_rel < fade_in_s {
                0.5 - 0.5 * (PI * t_rel / fade_in_s).cos()
            } else {
                1.0
            };
            raw_velvet[idx] = rng.next_sign() * fade;
        }
        pos = pos.saturating_add(grid);
    }

    let band_scale = base_level / 6.0_f64.sqrt();
    for (band_idx, &fc) in BAND_CENTERS_HZ.iter().enumerate() {
        let rt60 = band_rt60[band_idx].max(0.05);
        let decay_rate = LN_1000 / rt60;
        let filtered = biquad_bandpass(&raw_velvet, sr, fc, std::f64::consts::SQRT_2);
        for i in start_sample..frame_count {
            let t_rel = ((i - start_sample) as f64) / sr;
            let env = (-decay_rate * t_rel).exp();
            late[i] += filtered[i] * env * band_scale;
        }
    }
    late
}

pub(crate) fn biquad_bandpass(input: &[f64], sr: f64, center_hz: f64, q: f64) -> Vec<f64> {
    let fc = center_hz.clamp(20.0, sr * 0.45);
    let w0 = 2.0 * PI * fc / sr;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * q.max(0.1));
    let a0 = 1.0 + alpha;
    let b0 = alpha / a0;
    let b2 = -alpha / a0;
    let a1 = (-2.0 * cos_w0) / a0;
    let a2 = (1.0 - alpha) / a0;

    let mut out = Vec::with_capacity(input.len());
    let mut x1 = 0.0_f64;
    let mut x2 = 0.0_f64;
    let mut y1 = 0.0_f64;
    let mut y2 = 0.0_f64;
    for &x0 in input {
        let y0 = b0 * x0 + b2 * x2 - a1 * y1 - a2 * y2;
        out.push(y0);
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
    }
    out
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn max_abs(buf: &[f64]) -> f64 {
    buf.iter().fold(0.0_f64, |acc, &v| acc.max(v.abs()))
}
