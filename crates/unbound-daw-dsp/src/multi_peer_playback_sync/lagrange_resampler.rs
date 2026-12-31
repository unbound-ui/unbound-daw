use super::types::flush_denormal;

#[inline]
pub fn lagrange4_interpolate(xm1: f32, x0: f32, x1: f32, x2: f32, frac: f64) -> f32 {
    let t = frac.clamp(0.0, 1.0);
    let tm1 = t - 1.0;
    let tm2 = t - 2.0;
    let tp1 = t + 1.0;

    let c_m1 = -(t * tm1 * tm2) * (1.0 / 6.0);
    let c_0 = (tp1 * tm1 * tm2) * 0.5;
    let c_1 = -(tp1 * t * tm2) * 0.5;
    let c_2 = (tp1 * t * tm1) * (1.0 / 6.0);

    let y = c_m1 * (flush_denormal(xm1) as f64)
        + c_0 * (flush_denormal(x0) as f64)
        + c_1 * (flush_denormal(x1) as f64)
        + c_2 * (flush_denormal(x2) as f64);

    flush_denormal(y as f32)
}

#[inline]
fn read_ring_lagrange4_general(ring: &[f32], read_pos: usize, frac: f64) -> f32 {
    let cap = ring.len();
    if cap < 4 {
        return 0.0;
    }
    let idx_0 = if read_pos < cap {
        read_pos
    } else {
        read_pos % cap
    };
    let idx_m1 = if idx_0 == 0 { cap - 1 } else { idx_0 - 1 };
    let idx_1 = if idx_0 + 1 < cap { idx_0 + 1 } else { 0 };
    let idx_2 = if idx_1 + 1 < cap { idx_1 + 1 } else { 0 };
    lagrange4_interpolate(ring[idx_m1], ring[idx_0], ring[idx_1], ring[idx_2], frac)
}

#[inline]
pub fn read_ring_lagrange4_pow2(ring: &[f32], read_pos: usize, frac: f64) -> f32 {
    let cap = ring.len();
    if cap < 4 {
        return 0.0;
    }
    if !cap.is_power_of_two() {
        return read_ring_lagrange4_general(ring, read_pos, frac);
    }
    let mask = cap - 1;
    let idx_0 = read_pos & mask;
    let idx_m1 = read_pos.wrapping_sub(1) & mask;
    let idx_1 = read_pos.wrapping_add(1) & mask;
    let idx_2 = read_pos.wrapping_add(2) & mask;
    lagrange4_interpolate(ring[idx_m1], ring[idx_0], ring[idx_1], ring[idx_2], frac)
}

#[inline]
pub fn read_ring_lagrange4(ring: &[f32], read_pos: usize, frac: f64) -> f32 {
    if ring.len().is_power_of_two() {
        read_ring_lagrange4_pow2(ring, read_pos, frac)
    } else {
        read_ring_lagrange4_general(ring, read_pos, frac)
    }
}

pub fn read_ring_lagrange4_block(
    ring: &[f32],
    mut read_pos: usize,
    mut frac: f64,
    step: f64,
    out: &mut [f32],
) -> (usize, f64) {
    let cap = ring.len();
    if cap < 4 || out.is_empty() {
        out.fill(0.0);
        return (read_pos, frac);
    }
    let safe_step = if step.is_finite() && step >= 0.0 {
        step
    } else {
        0.0
    };
    if cap.is_power_of_two() {
        let mask = cap - 1;
        read_pos &= mask;
        for sample in out.iter_mut() {
            let idx_m1 = read_pos.wrapping_sub(1) & mask;
            let idx_0 = read_pos;
            let idx_1 = read_pos.wrapping_add(1) & mask;
            let idx_2 = read_pos.wrapping_add(2) & mask;
            *sample =
                lagrange4_interpolate(ring[idx_m1], ring[idx_0], ring[idx_1], ring[idx_2], frac);
            let next = frac + safe_step;
            let advance = next.floor();
            frac = next - advance;
            read_pos = read_pos.wrapping_add(advance as usize) & mask;
        }
        return (read_pos, frac);
    }
    if read_pos >= cap {
        read_pos %= cap;
    }
    for sample in out.iter_mut() {
        let idx_m1 = if read_pos == 0 { cap - 1 } else { read_pos - 1 };
        let idx_0 = read_pos;
        let idx_1 = if read_pos + 1 < cap { read_pos + 1 } else { 0 };
        let idx_2 = if idx_1 + 1 < cap { idx_1 + 1 } else { 0 };
        *sample = lagrange4_interpolate(ring[idx_m1], ring[idx_0], ring[idx_1], ring[idx_2], frac);
        let next = frac + safe_step;
        let advance = next.floor();
        frac = next - advance;
        let adv_usize = advance as usize;
        if adv_usize == 1 {
            read_pos = idx_1;
        } else if adv_usize > 0 {
            let sum = read_pos + (adv_usize % cap);
            read_pos = if sum < cap { sum } else { sum - cap };
        }
    }
    (read_pos, frac)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_read_ring(ring: &[f32], read_pos: usize, frac: f64) -> f32 {
        let cap = ring.len();
        if cap < 4 {
            return 0.0;
        }
        let pos = read_pos % cap;
        let idx_m1 = if pos == 0 { cap - 1 } else { pos - 1 };
        let idx_1 = (pos + 1) % cap;
        let idx_2 = (pos + 2) % cap;
        lagrange4_interpolate(ring[idx_m1], ring[pos], ring[idx_1], ring[idx_2], frac)
    }

    #[test]
    fn pow2_and_general_match_reference() {
        let pow2_ring: [f32; 16] = core::array::from_fn(|i| ((i as f32) * 0.37).sin());
        for pos in 0..32 {
            for step in 0..5 {
                let frac = f64::from(step) * 0.25;
                let expected = reference_read_ring(&pow2_ring, pos, frac);
                assert!((read_ring_lagrange4_pow2(&pow2_ring, pos, frac) - expected).abs() < 1e-6);
                assert!((read_ring_lagrange4(&pow2_ring, pos, frac) - expected).abs() < 1e-6);
            }
        }

        let odd_ring: [f32; 13] = core::array::from_fn(|i| ((i as f32) * 0.51).cos());
        for pos in 0..26 {
            for step in 0..5 {
                let frac = f64::from(step) * 0.25;
                let expected = reference_read_ring(&odd_ring, pos, frac);
                assert!((read_ring_lagrange4(&odd_ring, pos, frac) - expected).abs() < 1e-6);
                assert!((read_ring_lagrange4_pow2(&odd_ring, pos, frac) - expected).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn block_matches_scalar_for_pow2_and_non_pow2() {
        let pow2_ring: [f32; 16] = core::array::from_fn(|i| ((i as f32) * 0.29).sin());
        let odd_ring: [f32; 11] = core::array::from_fn(|i| ((i as f32) * 0.43).sin());
        let step = 1.0002_f64;

        for ring in [&pow2_ring[..], &odd_ring[..]] {
            let mut block_out = [0.0_f32; 64];
            let (end_pos, end_frac) =
                read_ring_lagrange4_block(ring, 3, 0.15, step, &mut block_out);

            let mut ref_pos = 3usize;
            let mut ref_frac = 0.15_f64;
            for &sample in &block_out {
                let expected = reference_read_ring(ring, ref_pos, ref_frac);
                assert!((sample - expected).abs() < 1e-6);
                let next = ref_frac + step;
                let adv = next.floor();
                ref_frac = next - adv;
                ref_pos = (ref_pos + (adv as usize)) % ring.len();
            }
            assert_eq!(end_pos, ref_pos);
            assert!((end_frac - ref_frac).abs() < 1e-12);
        }
    }

    #[test]
    fn short_ring_returns_zero() {
        let short = [1.0_f32, 2.0, 3.0];
        assert_eq!(read_ring_lagrange4(&short, 0, 0.5), 0.0);
        assert_eq!(read_ring_lagrange4_pow2(&short, 0, 0.5), 0.0);
        let mut out = [1.0_f32; 4];
        let _ = read_ring_lagrange4_block(&short, 0, 0.5, 1.0, &mut out);
        assert_eq!(out, [0.0_f32; 4]);
    }
}
