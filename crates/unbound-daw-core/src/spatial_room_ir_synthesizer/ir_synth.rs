use super::image_source::enumerate_image_source_paths;
use super::{
    AcousticPlacementSpec, EarlyReflectionSpec, ReflectionRay, RoomGeometrySpec,
    SPEED_OF_SOUND_M_S, SpatialIrSynthError, SynthesizedIrBuffer,
};

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_bipolar(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        let unit = (bits as f64) * (1.0 / ((1u64 << 53) as f64));
        unit * 2.0 - 1.0
    }
}

fn apply_binaural_ild(band_gains: [f64; 4], azimuth_deg: f64, ear_sign: f64) -> [f64; 4] {
    let sigma = ear_sign * azimuth_deg.to_radians().sin();
    let weights = [0.08, 0.22, 0.42, 0.58];
    let mut out = [0.0_f64; 4];
    for i in 0..4 {
        let factor = (1.0 + weights[i] * sigma).clamp(0.20, 1.80);
        out[i] = band_gains[i] * factor;
    }
    out
}

fn four_band_kernel(g: [f64; 4]) -> [f64; 5] {
    let gm = 0.5 * (g[1] + g[2]);
    let t2 = 0.0625 * (g[0] - 2.0 * gm + g[3]);
    let t1 = 0.25 * (g[0] - g[3]);
    let t0 = 0.375 * g[0] + 0.25 * gm + 0.375 * g[3];
    [t2, t1, t0, t1, t2]
}

fn add_fractional_kernel(buf: &mut [f32], center_sample: f64, kernel: [f64; 5]) {
    if !center_sample.is_finite() || center_sample < 0.0 {
        return;
    }
    let base_idx = center_sample.floor() as isize;
    let frac = center_sample - (base_idx as f64);
    let w0 = 1.0 - frac;
    let w1 = frac;
    let len = buf.len() as isize;
    for (k, &tap) in kernel.iter().enumerate() {
        let offset = (k as isize) - 2;
        let idx0 = base_idx + offset;
        let idx1 = idx0 + 1;
        if idx0 >= 0 && idx0 < len {
            buf[idx0 as usize] += (tap * w0) as f32;
        }
        if idx1 >= 0 && idx1 < len {
            buf[idx1 as usize] += (tap * w1) as f32;
        }
    }
}

pub fn synthesize_spatial_ir(
    room: &RoomGeometrySpec,
    placement: &AcousticPlacementSpec,
    early: &EarlyReflectionSpec,
    sample_rate: u32,
    seed: u64,
) -> Result<SynthesizedIrBuffer, SpatialIrSynthError> {
    if !(8_000..=384_000).contains(&sample_rate) {
        return Err(SpatialIrSynthError::InvalidSampleRate(sample_rate));
    }

    let paths = enumerate_image_source_paths(room, placement, early)?;
    let fs = f64::from(sample_rate);

    let dx = placement.source_pos_m[0] - placement.listener_pos_m[0];
    let dy = placement.source_pos_m[1] - placement.listener_pos_m[1];
    let dz = placement.source_pos_m[2] - placement.listener_pos_m[2];
    let direct_dist_m = (dx * dx + dy * dy + dz * dz).sqrt();
    let direct_delay_frames = ((direct_dist_m / SPEED_OF_SOUND_M_S) * fs).round() as usize;

    let window_ms =
        early.early_window_ms + early.pre_delay_ms + (direct_dist_m / SPEED_OF_SOUND_M_S) * 1000.0;
    let max_path_ms = paths
        .iter()
        .map(|p| p.delay_center_ms)
        .fold(0.0_f64, f64::max);
    let effective_ms =
        window_ms.max(max_path_ms.min(early.early_window_ms + early.pre_delay_ms + 40.0));
    let frame_count = (((effective_ms / 1000.0) * fs).ceil() as usize + 32).max(256);

    let mut left = vec![0.0_f32; frame_count];
    let mut right = vec![0.0_f32; frame_count];
    let mut rays = Vec::with_capacity(paths.len());

    let early_scale = 10.0_f64.powf(early.early_level_db / 20.0);
    let pre_delay_samples = (early.pre_delay_ms / 1000.0) * fs;
    let mut rng = SplitMix64::new(seed ^ 0x517C_C1B7_2722_0A95);

    for path in &paths {
        let is_direct = path.order == 0;
        let path_scale = if is_direct { 1.0 } else { early_scale };

        let jitter_samples = if is_direct {
            0.0
        } else {
            rng.next_bipolar() * (0.15 + 0.35 * path.avg_scattering)
        };
        let polarity = if is_direct || (rng.next_u64() & 1) == 0 {
            1.0
        } else {
            -1.0
        };

        let (delay_l_samples, delay_r_samples, gains_l, gains_r) = if placement.binaural_mode {
            let extra = if is_direct { 0.0 } else { pre_delay_samples };
            let dl = (path.distance_left_m / SPEED_OF_SOUND_M_S) * fs + extra + jitter_samples;
            let dr = (path.distance_right_m / SPEED_OF_SOUND_M_S) * fs + extra + jitter_samples;
            let gl = apply_binaural_ild(path.band_gains_left, path.azimuth_deg, -1.0);
            let gr = apply_binaural_ild(path.band_gains_right, path.azimuth_deg, 1.0);
            (dl, dr, gl, gr)
        } else {
            let extra = if is_direct { 0.0 } else { pre_delay_samples };
            let dc = (path.distance_center_m / SPEED_OF_SOUND_M_S) * fs + extra + jitter_samples;
            let pan = (0.5 * (1.0 + path.azimuth_deg.to_radians().sin())).clamp(0.0, 1.0);
            let pl = (1.0 - pan).sqrt();
            let pr = pan.sqrt();
            let mut gl = [0.0_f64; 4];
            let mut gr = [0.0_f64; 4];
            for b in 0..4 {
                gl[b] = path.band_gains_center[b] * pl;
                gr[b] = path.band_gains_center[b] * pr;
            }
            (dc, dc, gl, gr)
        };

        let mut scaled_l = [0.0_f64; 4];
        let mut scaled_r = [0.0_f64; 4];
        for b in 0..4 {
            scaled_l[b] = gains_l[b] * path_scale * polarity;
            scaled_r[b] = gains_r[b] * path_scale * polarity;
        }

        let kernel_l = four_band_kernel(scaled_l);
        let kernel_r = four_band_kernel(scaled_r);
        add_fractional_kernel(&mut left, delay_l_samples, kernel_l);
        add_fractional_kernel(&mut right, delay_r_samples, kernel_r);

        let mean_gain = 0.25
            * (path.band_gains_center[0]
                + path.band_gains_center[1]
                + path.band_gains_center[2]
                + path.band_gains_center[3])
            * path_scale;
        rays.push(ReflectionRay {
            order: path.order,
            bounce_points_m: path.bounce_points_m.clone(),
            delay_ms: path.delay_center_ms,
            gain_linear: mean_gain as f32,
            azimuth_deg: path.azimuth_deg as f32,
            wall_mask: path.wall_mask,
        });
    }

    Ok(SynthesizedIrBuffer {
        sample_rate,
        frame_count,
        left,
        right,
        direct_delay_frames,
        rays,
    })
}
