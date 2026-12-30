use serde::{Deserialize, Serialize};

use super::harmonics::{HOA3_CHANNEL_COUNT, HoaOrder, sanitize_f32, sanitize_f64};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HoaRotationAngles {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl Default for HoaRotationAngles {
    fn default() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }
}

impl HoaRotationAngles {
    pub const fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Self {
        Self {
            yaw_deg,
            pitch_deg,
            roll_deg,
        }
    }

    pub fn sanitized(self) -> Self {
        Self {
            yaw_deg: if self.yaw_deg.is_finite() {
                self.yaw_deg
            } else {
                0.0
            },
            pitch_deg: if self.pitch_deg.is_finite() {
                self.pitch_deg
            } else {
                0.0
            },
            roll_deg: if self.roll_deg.is_finite() {
                self.roll_deg
            } else {
                0.0
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoaRotationMatrix {
    pub order1: [[f64; 3]; 3],
    pub order2: [[f64; 5]; 5],
    pub order3: [[f64; 7]; 7],
}

impl Default for HoaRotationMatrix {
    fn default() -> Self {
        Self::identity()
    }
}

impl HoaRotationMatrix {
    pub const fn identity() -> Self {
        Self {
            order1: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            order2: [
                [1.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 1.0],
            ],
            order3: [
                [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn from_zyx_euler(angles: HoaRotationAngles) -> Self {
        let s = angles.sanitized();
        let yaw = s.yaw_deg.to_radians();
        let pitch = s.pitch_deg.to_radians();
        let roll = s.roll_deg.to_radians();

        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();

        let m = [
            [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
            [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
            [-sp, cp * sr, cp * cr],
        ];
        Self::from_cartesian_rotation(m)
    }

    pub fn from_cartesian_rotation(m: [[f64; 3]; 3]) -> Self {
        let order1 = [
            [m[1][1], m[1][2], m[1][0]],
            [m[2][1], m[2][2], m[2][0]],
            [m[0][1], m[0][2], m[0][0]],
        ];

        let mut order2 = [[0.0_f64; 5]; 5];
        for (mi, row) in order2.iter_mut().enumerate() {
            let m_val = (mi as isize) - 2;
            for (ni, cell) in row.iter_mut().enumerate() {
                let n_val = (ni as isize) - 2;
                *cell = sanitize_f64(ivanic_ruedenberg_entry(2, m_val, n_val, &order1, |a, b| {
                    order1[(a + 1) as usize][(b + 1) as usize]
                }));
            }
        }

        let mut order3 = [[0.0_f64; 7]; 7];
        for (mi, row) in order3.iter_mut().enumerate() {
            let m_val = (mi as isize) - 3;
            for (ni, cell) in row.iter_mut().enumerate() {
                let n_val = (ni as isize) - 3;
                *cell = sanitize_f64(ivanic_ruedenberg_entry(3, m_val, n_val, &order1, |a, b| {
                    order2[(a + 2) as usize][(b + 2) as usize]
                }));
            }
        }

        Self {
            order1,
            order2,
            order3,
        }
    }

    pub fn to_full_matrix(&self) -> [[f64; HOA3_CHANNEL_COUNT]; HOA3_CHANNEL_COUNT] {
        let mut full = [[0.0_f64; HOA3_CHANNEL_COUNT]; HOA3_CHANNEL_COUNT];
        full[0][0] = 1.0;
        for r in 0..3 {
            for c in 0..3 {
                full[1 + r][1 + c] = self.order1[r][c];
            }
        }
        for r in 0..5 {
            for c in 0..5 {
                full[4 + r][4 + c] = self.order2[r][c];
            }
        }
        for r in 0..7 {
            for c in 0..7 {
                full[9 + r][9 + c] = self.order3[r][c];
            }
        }
        full
    }

    pub fn orthogonality_error(&self) -> f64 {
        let full = self.to_full_matrix();
        let mut max_err = 0.0_f64;
        for i in 0..HOA3_CHANNEL_COUNT {
            for j in 0..HOA3_CHANNEL_COUNT {
                let mut dot = 0.0_f64;
                for row in &full {
                    dot += row[i] * row[j];
                }
                let target = if i == j { 1.0 } else { 0.0 };
                let err = (dot - target).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        max_err
    }

    pub fn rotate_frame_f64(
        &self,
        order: HoaOrder,
        input: &[f64; HOA3_CHANNEL_COUNT],
    ) -> [f64; HOA3_CHANNEL_COUNT] {
        let mut out = [0.0_f64; HOA3_CHANNEL_COUNT];
        out[0] = sanitize_f64(input[0]);

        for r in 0..3 {
            let mut sum = 0.0_f64;
            for c in 0..3 {
                sum += self.order1[r][c] * sanitize_f64(input[1 + c]);
            }
            out[1 + r] = sanitize_f64(sum);
        }

        if matches!(order, HoaOrder::Third) {
            for r in 0..5 {
                let mut sum = 0.0_f64;
                for c in 0..5 {
                    sum += self.order2[r][c] * sanitize_f64(input[4 + c]);
                }
                out[4 + r] = sanitize_f64(sum);
            }
            for r in 0..7 {
                let mut sum = 0.0_f64;
                for c in 0..7 {
                    sum += self.order3[r][c] * sanitize_f64(input[9 + c]);
                }
                out[9 + r] = sanitize_f64(sum);
            }
        }
        out
    }

    pub fn rotate_frame_f32(
        &self,
        order: HoaOrder,
        input: &[f32; HOA3_CHANNEL_COUNT],
    ) -> [f32; HOA3_CHANNEL_COUNT] {
        let mut out = [0.0_f32; HOA3_CHANNEL_COUNT];
        out[0] = sanitize_f32(input[0]);

        for r in 0..3 {
            let mut sum = 0.0_f64;
            for c in 0..3 {
                sum += self.order1[r][c] * f64::from(sanitize_f32(input[1 + c]));
            }
            out[1 + r] = sanitize_f32(sum as f32);
        }

        if matches!(order, HoaOrder::Third) {
            for r in 0..5 {
                let mut sum = 0.0_f64;
                for c in 0..5 {
                    sum += self.order2[r][c] * f64::from(sanitize_f32(input[4 + c]));
                }
                out[4 + r] = sanitize_f32(sum as f32);
            }
            for r in 0..7 {
                let mut sum = 0.0_f64;
                for c in 0..7 {
                    sum += self.order3[r][c] * f64::from(sanitize_f32(input[9 + c]));
                }
                out[9 + r] = sanitize_f32(sum as f32);
            }
        }
        out
    }
}

pub fn apply_hoa_rotation_block(
    rotation: &HoaRotationMatrix,
    order: HoaOrder,
    input: &[[f32; HOA3_CHANNEL_COUNT]],
    output: &mut [[f32; HOA3_CHANNEL_COUNT]],
) {
    let frames = input.len().min(output.len());
    for i in 0..frames {
        output[i] = rotation.rotate_frame_f32(order, &input[i]);
    }
}

fn p_term<F>(l: isize, i: isize, a: isize, b: isize, r1: &[[f64; 3]; 3], r_prev: &F) -> f64
where
    F: Fn(isize, isize) -> f64,
{
    let r1_idx = (i + 1) as usize;
    if b == l {
        r1[r1_idx][2] * r_prev(a, l - 1) - r1[r1_idx][0] * r_prev(a, -(l - 1))
    } else if b == -l {
        r1[r1_idx][2] * r_prev(a, -(l - 1)) + r1[r1_idx][0] * r_prev(a, l - 1)
    } else {
        r1[r1_idx][1] * r_prev(a, b)
    }
}

fn ivanic_ruedenberg_entry<F>(l: isize, m: isize, n: isize, r1: &[[f64; 3]; 3], r_prev: F) -> f64
where
    F: Fn(isize, isize) -> f64,
{
    let d = if n.abs() == l {
        (2 * l * (2 * l - 1)) as f64
    } else {
        ((l + n) * (l - n)) as f64
    };
    let delta_m0 = if m == 0 { 1.0 } else { 0.0 };
    let abs_m = m.abs();

    let u_num = ((l + m) * (l - m)) as f64;
    let u = if u_num > 0.0 { (u_num / d).sqrt() } else { 0.0 };

    let v_num = (1.0 + delta_m0) * ((l + abs_m - 1) * (l + abs_m)) as f64;
    let v = if v_num > 0.0 {
        0.5 * (v_num / d).sqrt() * (1.0 - 2.0 * delta_m0)
    } else {
        0.0
    };

    let w_num = ((l - abs_m - 1) * (l - abs_m)) as f64;
    let w = if w_num > 0.0 && m != 0 {
        -0.5 * (w_num / d).sqrt()
    } else {
        0.0
    };

    let u_term = if u != 0.0 {
        p_term(l, 0, m, n, r1, &r_prev)
    } else {
        0.0
    };

    let v_term = if v != 0.0 {
        if m == 0 {
            p_term(l, 1, 1, n, r1, &r_prev) + p_term(l, -1, -1, n, r1, &r_prev)
        } else if m > 0 {
            let d1: f64 = if m == 1 { 1.0 } else { 0.0 };
            p_term(l, 1, m - 1, n, r1, &r_prev) * (1.0_f64 + d1).sqrt()
                - p_term(l, -1, -(m - 1), n, r1, &r_prev) * (1.0_f64 - d1)
        } else {
            let dm1: f64 = if m == -1 { 1.0 } else { 0.0 };
            p_term(l, 1, m + 1, n, r1, &r_prev) * (1.0_f64 - dm1)
                + p_term(l, -1, -(m + 1), n, r1, &r_prev) * (1.0_f64 + dm1).sqrt()
        }
    } else {
        0.0
    };

    let w_term = if w != 0.0 {
        if m > 0 {
            p_term(l, 1, m + 1, n, r1, &r_prev) + p_term(l, -1, -(m + 1), n, r1, &r_prev)
        } else {
            p_term(l, 1, m - 1, n, r1, &r_prev) - p_term(l, -1, -(m - 1), n, r1, &r_prev)
        }
    } else {
        0.0
    };

    u * u_term + v * v_term + w * w_term
}
