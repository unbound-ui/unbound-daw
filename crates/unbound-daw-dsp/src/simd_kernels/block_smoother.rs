use crate::BLOCK_FRAMES;
use crate::smoother::{ParamSmoother, flush_denormal};

pub const SIMD_LANE_WIDTH: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BlockGainRamp {
    Constant(f64),
    Linear {
        start: f64,
        step: f64,
    },
    Exponential {
        target: f64,
        initial_delta: f64,
        decay_powers: [f64; SIMD_LANE_WIDTH],
        decay_chunk: f64,
    },
}

impl BlockGainRamp {
    #[inline]
    pub const fn constant(value: f64) -> Self {
        Self::Constant(value)
    }

    #[inline]
    pub fn linear(start: f64, end: f64, frames: usize) -> Self {
        if frames == 0 || (end - start).abs() <= 1e-12 {
            Self::Constant(end)
        } else {
            Self::Linear {
                start,
                step: (end - start) / (frames as f64),
            }
        }
    }

    #[inline]
    pub fn sample_at(&self, index: usize) -> f64 {
        match *self {
            Self::Constant(v) => v,
            Self::Linear { start, step } => start + step * (index as f64),
            Self::Exponential {
                target,
                initial_delta,
                decay_powers,
                decay_chunk,
            } => {
                let chunks = index / SIMD_LANE_WIDTH;
                let lane = index % SIMD_LANE_WIDTH;
                let mut d = initial_delta;
                for _ in 0..chunks {
                    d *= decay_chunk;
                }
                flush_denormal(target + d * decay_powers[lane])
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BranchlessBlockSmoother {
    current: f64,
    target: f64,
    alpha: f64,
    decay_powers: [f64; SIMD_LANE_WIDTH],
    decay_chunk: f64,
}

impl BranchlessBlockSmoother {
    pub fn new(initial: f64, tau_ms: f64, sample_rate_hz: f64) -> Self {
        let safe_initial = if initial.is_finite() { initial } else { 0.0 };
        let samples = (tau_ms.max(0.1) * 0.001 * sample_rate_hz.max(1.0)).max(1.0);
        let alpha = (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0);
        let decay = 1.0 - alpha;
        let mut decay_powers = [0.0_f64; SIMD_LANE_WIDTH];
        let mut acc = decay;
        for slot in &mut decay_powers {
            *slot = acc;
            acc *= decay;
        }
        let decay_chunk = decay_powers[SIMD_LANE_WIDTH - 1];
        Self {
            current: safe_initial,
            target: safe_initial,
            alpha,
            decay_powers,
            decay_chunk,
        }
    }

    #[inline]
    pub fn reset(&mut self, value: f64) {
        let safe = if value.is_finite() { value } else { 0.0 };
        self.current = safe;
        self.target = safe;
    }

    #[inline]
    pub fn set_target(&mut self, target: f64) {
        if target.is_finite() {
            self.target = target;
        }
    }

    #[inline]
    pub const fn current(&self) -> f64 {
        self.current
    }

    #[inline]
    pub const fn target(&self) -> f64 {
        self.target
    }

    #[inline]
    pub fn is_settled(&self) -> bool {
        (self.target - self.current).abs() <= 1e-12
    }

    #[inline]
    pub fn advance_block(&mut self, frames: usize) -> BlockGainRamp {
        if frames == 0 || self.is_settled() {
            self.current = self.target;
            return BlockGainRamp::Constant(self.target);
        }
        let initial_delta = self.current - self.target;
        let chunks = frames / SIMD_LANE_WIDTH;
        let rem = frames % SIMD_LANE_WIDTH;
        let mut d = initial_delta;
        for _ in 0..chunks {
            d *= self.decay_chunk;
        }
        if rem > 0 {
            d *= self.decay_powers[rem - 1];
        }
        let next_val = flush_denormal(self.target + d);
        self.current = if (self.target - next_val).abs() <= 1e-12 {
            self.target
        } else {
            next_val
        };
        BlockGainRamp::Exponential {
            target: self.target,
            initial_delta,
            decay_powers: self.decay_powers,
            decay_chunk: self.decay_chunk,
        }
    }

    #[inline]
    pub fn fill_block(&mut self, out: &mut [f64]) {
        let ramp = self.advance_block(out.len());
        fill_ramp_buffer(out, ramp);
    }

    #[inline]
    pub fn from_param_smoother(smoother: &ParamSmoother, tau_ms: f64, sample_rate_hz: f64) -> Self {
        let mut instance = Self::new(smoother.current(), tau_ms, sample_rate_hz);
        instance.set_target(smoother.target());
        instance
    }
}

#[inline]
pub fn fill_ramp_buffer(out: &mut [f64], ramp: BlockGainRamp) {
    match ramp {
        BlockGainRamp::Constant(v) => {
            out.fill(v);
        }
        BlockGainRamp::Linear { start, step } => {
            let (chunks, rem) = out.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let mut base = start;
            let chunk_step = step * (SIMD_LANE_WIDTH as f64);
            let offsets = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
            for chunk in chunks {
                for lane in 0..SIMD_LANE_WIDTH {
                    chunk[lane] = base + step * offsets[lane];
                }
                base += chunk_step;
            }
            for (lane, slot) in rem.iter_mut().enumerate() {
                *slot = base + step * (lane as f64);
            }
        }
        BlockGainRamp::Exponential {
            target,
            initial_delta,
            decay_powers,
            decay_chunk,
        } => {
            let (chunks, rem) = out.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let mut d = initial_delta;
            for chunk in chunks {
                for lane in 0..SIMD_LANE_WIDTH {
                    chunk[lane] = target + d * decay_powers[lane];
                }
                d *= decay_chunk;
            }
            for (lane, slot) in rem.iter_mut().enumerate() {
                *slot = target + d * decay_powers[lane];
            }
        }
    }
}

#[inline]
pub fn mix_add_mono_ramp(dst: &mut [f64], src: &[f64], ramp: BlockGainRamp) {
    let len = dst.len().min(src.len());
    let dst = &mut dst[..len];
    let src = &src[..len];

    match ramp {
        BlockGainRamp::Constant(gain) => {
            if gain == 0.0 {
                return;
            }
            let (dst_chunks, dst_rem) = dst.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (src_chunks, src_rem) = src.as_chunks::<SIMD_LANE_WIDTH>();
            for (dc, sc) in dst_chunks.iter_mut().zip(src_chunks.iter()) {
                for lane in 0..SIMD_LANE_WIDTH {
                    dc[lane] += sc[lane] * gain;
                }
            }
            for (d, &s) in dst_rem.iter_mut().zip(src_rem.iter()) {
                *d += s * gain;
            }
        }
        BlockGainRamp::Linear { start, step } => {
            let (dst_chunks, dst_rem) = dst.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (src_chunks, src_rem) = src.as_chunks::<SIMD_LANE_WIDTH>();
            let mut base = start;
            let chunk_step = step * (SIMD_LANE_WIDTH as f64);
            let offsets = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
            for (dc, sc) in dst_chunks.iter_mut().zip(src_chunks.iter()) {
                for lane in 0..SIMD_LANE_WIDTH {
                    dc[lane] += sc[lane] * (base + step * offsets[lane]);
                }
                base += chunk_step;
            }
            for (lane, (d, &s)) in dst_rem.iter_mut().zip(src_rem.iter()).enumerate() {
                *d += s * (base + step * (lane as f64));
            }
        }
        BlockGainRamp::Exponential {
            target,
            initial_delta,
            decay_powers,
            decay_chunk,
        } => {
            let (dst_chunks, dst_rem) = dst.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (src_chunks, src_rem) = src.as_chunks::<SIMD_LANE_WIDTH>();
            let mut d = initial_delta;
            for (dc, sc) in dst_chunks.iter_mut().zip(src_chunks.iter()) {
                for lane in 0..SIMD_LANE_WIDTH {
                    dc[lane] += sc[lane] * (target + d * decay_powers[lane]);
                }
                d *= decay_chunk;
            }
            for (lane, (dst_sample, &src_sample)) in
                dst_rem.iter_mut().zip(src_rem.iter()).enumerate()
            {
                *dst_sample += src_sample * (target + d * decay_powers[lane]);
            }
        }
    }
}

#[inline]
pub fn mix_add_stereo_ramp(
    dst_l: &mut [f64],
    dst_r: &mut [f64],
    src_l: &[f64],
    src_r: &[f64],
    gain_l: BlockGainRamp,
    gain_r: BlockGainRamp,
) {
    mix_add_mono_ramp(dst_l, src_l, gain_l);
    mix_add_mono_ramp(dst_r, src_r, gain_r);
}

#[inline]
#[expect(clippy::too_many_arguments)]
pub fn mix_add_stereo_pan_send(
    bus_l: &mut [f64],
    bus_r: &mut [f64],
    send_l: &mut [f64],
    send_r: &mut [f64],
    src_l: &[f64],
    src_r: &[f64],
    gain_l: BlockGainRamp,
    gain_r: BlockGainRamp,
    send_gain: BlockGainRamp,
) {
    mix_add_mono_ramp(bus_l, src_l, gain_l);
    mix_add_mono_ramp(bus_r, src_r, gain_r);
    mix_add_mono_ramp(send_l, src_l, send_gain);
    mix_add_mono_ramp(send_r, src_r, send_gain);
}

#[derive(Debug, Clone)]
pub struct EngineScratchBuffers {
    pub track_l: [f64; BLOCK_FRAMES],
    pub track_r: [f64; BLOCK_FRAMES],
    pub aux_l: [f64; BLOCK_FRAMES],
    pub aux_r: [f64; BLOCK_FRAMES],
}

impl Default for EngineScratchBuffers {
    fn default() -> Self {
        Self::new()
    }
}

impl EngineScratchBuffers {
    pub const fn new() -> Self {
        Self {
            track_l: [0.0; BLOCK_FRAMES],
            track_r: [0.0; BLOCK_FRAMES],
            aux_l: [0.0; BLOCK_FRAMES],
            aux_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[inline]
    pub fn clear_track(&mut self, frames: usize) {
        let len = frames.min(BLOCK_FRAMES);
        self.track_l[..len].fill(0.0);
        self.track_r[..len].fill(0.0);
    }

    #[inline]
    pub fn clear_aux(&mut self, frames: usize) {
        let len = frames.min(BLOCK_FRAMES);
        self.aux_l[..len].fill(0.0);
        self.aux_r[..len].fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use super::*;

    #[test]
    fn exponential_ramp_matches_param_smoother_within_1e_6() {
        let sr = 48_000.0;
        let tau_ms = 8.0;
        let frames = 64;

        let mut scalar_sm_l = ParamSmoother::new(0.25, tau_ms, sr);
        let mut scalar_sm_r = ParamSmoother::new(0.75, tau_ms, sr);
        let mut scalar_sm_send = ParamSmoother::new(0.1, tau_ms, sr);
        scalar_sm_l.set_target(0.92);
        scalar_sm_r.set_target(0.38);
        scalar_sm_send.set_target(0.65);

        let mut block_sm_l = BranchlessBlockSmoother::new(0.25, tau_ms, sr);
        let mut block_sm_r = BranchlessBlockSmoother::new(0.75, tau_ms, sr);
        let mut block_sm_send = BranchlessBlockSmoother::new(0.1, tau_ms, sr);
        block_sm_l.set_target(0.92);
        block_sm_r.set_target(0.38);
        block_sm_send.set_target(0.65);

        let mut src_l = [0.0_f64; 64];
        let mut src_r = [0.0_f64; 64];
        for i in 0..frames {
            let t = i as f64 / sr;
            src_l[i] = (2.0 * std::f64::consts::PI * 440.0 * t).sin() * 0.8;
            src_r[i] = (2.0 * std::f64::consts::PI * 660.0 * t).cos() * 0.7;
        }

        let mut max_diff = 0.0_f64;
        for _ in 0..16 {
            let mut s_bus_l = [0.0_f64; 64];
            let mut s_bus_r = [0.0_f64; 64];
            let mut s_send_l = [0.0_f64; 64];
            let mut s_send_r = [0.0_f64; 64];
            for i in 0..frames {
                let gl = scalar_sm_l.next();
                let gr = scalar_sm_r.next();
                let gs = scalar_sm_send.next();
                s_bus_l[i] += src_l[i] * gl;
                s_bus_r[i] += src_r[i] * gr;
                s_send_l[i] += src_l[i] * gs;
                s_send_r[i] += src_r[i] * gs;
            }

            let mut v_bus_l = [0.0_f64; 64];
            let mut v_bus_r = [0.0_f64; 64];
            let mut v_send_l = [0.0_f64; 64];
            let mut v_send_r = [0.0_f64; 64];
            assert_no_alloc(|| {
                let gl = block_sm_l.advance_block(frames);
                let gr = block_sm_r.advance_block(frames);
                let gs = block_sm_send.advance_block(frames);
                mix_add_stereo_pan_send(
                    &mut v_bus_l,
                    &mut v_bus_r,
                    &mut v_send_l,
                    &mut v_send_r,
                    &src_l,
                    &src_r,
                    gl,
                    gr,
                    gs,
                );
            });

            for i in 0..frames {
                max_diff = max_diff
                    .max((s_bus_l[i] - v_bus_l[i]).abs())
                    .max((s_bus_r[i] - v_bus_r[i]).abs())
                    .max((s_send_l[i] - v_send_l[i]).abs())
                    .max((s_send_r[i] - v_send_r[i]).abs());
            }
        }
        assert!(max_diff <= 1e-6, "max_diff={max_diff}");
    }

    #[test]
    fn non_multiple_of_eight_tail_matches_scalar() {
        let mut sm_scalar = ParamSmoother::new(0.1, 5.0, 48_000.0);
        sm_scalar.set_target(0.9);
        let mut sm_vec = BranchlessBlockSmoother::new(0.1, 5.0, 48_000.0);
        sm_vec.set_target(0.9);

        let src = [0.5_f64; 37];
        let mut dst_scalar = [0.0_f64; 37];
        let mut dst_vec = [0.0_f64; 37];
        for i in 0..37 {
            dst_scalar[i] += src[i] * sm_scalar.next();
        }
        assert_no_alloc(|| {
            let ramp = sm_vec.advance_block(37);
            mix_add_mono_ramp(&mut dst_vec, &src, ramp);
        });
        let max_diff = dst_scalar
            .iter()
            .zip(dst_vec.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(max_diff <= 1e-6, "max_diff={max_diff}");
    }
}
