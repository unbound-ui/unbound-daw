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
pub fn read_ring_lagrange4(ring: &[f32], read_pos: usize, frac: f64) -> f32 {
    let cap = ring.len();
    if cap < 4 {
        return 0.0;
    }
    let idx_m1 = if read_pos == 0 { cap - 1 } else { read_pos - 1 };
    let idx_0 = read_pos;
    let idx_1 = (read_pos + 1) % cap;
    let idx_2 = (read_pos + 2) % cap;
    lagrange4_interpolate(ring[idx_m1], ring[idx_0], ring[idx_1], ring[idx_2], frac)
}
