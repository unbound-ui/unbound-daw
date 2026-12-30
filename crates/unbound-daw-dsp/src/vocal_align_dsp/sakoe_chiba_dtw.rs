use crate::vocal_align_dsp::mel_envelope::MelEnvelopeFeatures;

const DIR_DIAG: u8 = 0;
const DIR_UP: u8 = 1;
const DIR_LEFT: u8 = 2;

#[derive(Debug, Clone)]
pub struct SakoeChibaDtwSolver {
    prev_row: Vec<f64>,
    curr_row: Vec<f64>,
    row_starts: Vec<usize>,
    row_lens: Vec<usize>,
    backptr: Vec<u8>,
    path_scratch: Vec<(usize, usize)>,
}

impl Default for SakoeChibaDtwSolver {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DtwSolveParams {
    pub radius_hops: usize,
    pub slope_penalty: f32,
    pub time_tightness: f32,
    pub dub_total_samples: usize,
    pub hop_frames: usize,
}

impl SakoeChibaDtwSolver {
    pub fn new() -> Self {
        Self {
            prev_row: Vec::new(),
            curr_row: Vec::new(),
            row_starts: Vec::new(),
            row_lens: Vec::new(),
            backptr: Vec::new(),
            path_scratch: Vec::new(),
        }
    }

    pub fn solve_mapping(
        &mut self,
        guide: &MelEnvelopeFeatures,
        dub: &MelEnvelopeFeatures,
        params: DtwSolveParams,
    ) -> Vec<f64> {
        let radius_hops = params.radius_hops;
        let slope_penalty = params.slope_penalty;
        let time_tightness = params.time_tightness;
        let dub_total_samples = params.dub_total_samples;
        let hop_frames = params.hop_frames;
        let ng = guide.num_hops;
        let nd = dub.num_hops;
        if ng == 0 {
            return Vec::new();
        }
        let max_dub_frame = dub_total_samples.saturating_sub(1) as f64;
        if nd <= 1 || ng == 1 {
            return (0..ng)
                .map(|i| ((i * hop_frames) as f64).min(max_dub_frame))
                .collect();
        }

        let len_diff = ng.abs_diff(nd);
        let eff_radius = radius_hops.max(len_diff + 2).min(nd.max(ng));
        let band_stride = (eff_radius * 2 + 1).min(nd);
        let penalty = (slope_penalty as f64).clamp(0.05, 0.25);

        self.row_starts.clear();
        self.row_lens.clear();
        self.row_starts.reserve(ng);
        self.row_lens.reserve(ng);

        for i in 0..ng {
            let center = ((i as f64) * ((nd - 1) as f64) / ((ng - 1) as f64)).round() as isize;
            let start = (center - eff_radius as isize).max(0) as usize;
            let end = (center + eff_radius as isize).min((nd - 1) as isize) as usize;
            let len = end.saturating_sub(start) + 1;
            self.row_starts.push(start);
            self.row_lens.push(len);
        }

        let total_cells = ng * band_stride;
        if self.backptr.len() < total_cells {
            self.backptr.resize(total_cells, DIR_DIAG);
        }
        if self.prev_row.len() < band_stride {
            self.prev_row.resize(band_stride, f64::INFINITY);
        }
        if self.curr_row.len() < band_stride {
            self.curr_row.resize(band_stride, f64::INFINITY);
        }

        for i in 0..ng {
            let j_start = self.row_starts[i];
            let j_len = self.row_lens[i];
            for v in &mut self.curr_row[..band_stride] {
                *v = f64::INFINITY;
            }
            let prev_start = if i > 0 { self.row_starts[i - 1] } else { 0 };
            let prev_len = if i > 0 { self.row_lens[i - 1] } else { 0 };
            let g_active = guide.active_flags[i];
            let g_vec = guide.frame_slice(i);

            for offset in 0..j_len {
                let j = j_start + offset;
                let d_active = dub.active_flags[j];
                let d_vec = dub.frame_slice(j);
                let local_cost = cosine_distance(g_vec, g_active, d_vec, d_active);
                let step_pen = if !g_active && !d_active {
                    penalty * 0.25
                } else {
                    penalty
                };

                if i == 0 && j == 0 {
                    self.curr_row[offset] = local_cost;
                    self.backptr[offset] = DIR_DIAG;
                    continue;
                }

                let mut best_cost = f64::INFINITY;
                let mut best_dir = DIR_DIAG;

                if i > 0 && j > 0 {
                    let prev_j = j - 1;
                    if prev_j >= prev_start && prev_j < prev_start + prev_len {
                        let c = self.prev_row[prev_j - prev_start];
                        if c < best_cost {
                            best_cost = c;
                            best_dir = DIR_DIAG;
                        }
                    }
                }
                if i > 0 && j >= prev_start && j < prev_start + prev_len {
                    let c = self.prev_row[j - prev_start] + step_pen;
                    if c < best_cost {
                        best_cost = c;
                        best_dir = DIR_UP;
                    }
                }
                if offset > 0 {
                    let c = self.curr_row[offset - 1] + step_pen;
                    if c < best_cost {
                        best_cost = c;
                        best_dir = DIR_LEFT;
                    }
                }

                self.curr_row[offset] = best_cost + local_cost;
                self.backptr[i * band_stride + offset] = best_dir;
            }

            std::mem::swap(&mut self.prev_row, &mut self.curr_row);
        }

        self.path_scratch.clear();
        let mut ci = ng - 1;
        let mut cj = nd - 1;
        loop {
            self.path_scratch.push((ci, cj));
            if ci == 0 && cj == 0 {
                break;
            }
            let j_start = self.row_starts[ci];
            let offset = cj.saturating_sub(j_start);
            let dir = if offset < band_stride {
                self.backptr[ci * band_stride + offset]
            } else {
                DIR_DIAG
            };
            match dir {
                DIR_DIAG => {
                    if ci > 0 && cj > 0 {
                        ci -= 1;
                        cj -= 1;
                    } else if ci > 0 {
                        ci -= 1;
                    } else {
                        cj = cj.saturating_sub(1);
                    }
                }
                DIR_UP => {
                    if ci > 0 {
                        ci -= 1;
                    } else {
                        cj = cj.saturating_sub(1);
                    }
                }
                _ => {
                    if cj > 0 {
                        cj -= 1;
                    } else {
                        ci = ci.saturating_sub(1);
                    }
                }
            }
        }
        self.path_scratch.reverse();

        let mut sum_j = vec![0.0_f64; ng];
        let mut cnt_j = vec![0_u32; ng];
        for &(pi, pj) in &self.path_scratch {
            sum_j[pi] += pj as f64;
            cnt_j[pi] += 1;
        }
        let mut raw_hops = vec![0.0_f64; ng];
        let mut last_val = 0.0_f64;
        for i in 0..ng {
            if cnt_j[i] > 0 {
                last_val = sum_j[i] / cnt_j[i] as f64;
            }
            raw_hops[i] = last_val;
        }

        let median_hops = median_filter_5(&raw_hops);
        let mut monotone_hops = enforce_monotone(&median_hops, 0.0, (nd - 1) as f64);
        let smooth_hops = fritsch_carlson_smooth(&monotone_hops, 3);
        monotone_hops = enforce_monotone(&smooth_hops, 0.0, (nd - 1) as f64);

        let alpha = (time_tightness as f64).clamp(0.0, 1.0);
        let mut guide_to_dub_frames = Vec::with_capacity(ng);
        let mut prev_frame = 0.0_f64;
        for (i, &dub_hop) in monotone_hops.iter().enumerate() {
            let guide_frame = (i * hop_frames) as f64;
            let warped_frame = (dub_hop * hop_frames as f64).clamp(0.0, max_dub_frame);
            let blended = ((1.0 - alpha) * guide_frame + alpha * warped_frame)
                .clamp(prev_frame, max_dub_frame);
            guide_to_dub_frames.push(blended);
            prev_frame = blended;
        }

        guide_to_dub_frames
    }
}

#[inline]
fn cosine_distance(g: &[f32], g_active: bool, d: &[f32], d_active: bool) -> f64 {
    if !g_active && !d_active {
        return 0.0;
    }
    if !g_active || !d_active {
        return 1.0;
    }
    let len = g.len().min(d.len());
    let mut dot = 0.0_f64;
    for k in 0..len {
        dot += (g[k] as f64) * (d[k] as f64);
    }
    (1.0 - dot).clamp(0.0, 2.0)
}

fn median_filter_5(input: &[f64]) -> Vec<f64> {
    let n = input.len();
    if n <= 2 {
        return input.to_vec();
    }
    let mut out = Vec::with_capacity(n);
    let mut win = [0.0_f64; 5];
    for i in 0..n {
        for (k, slot) in win.iter_mut().enumerate() {
            let idx = (i as isize + k as isize - 2).clamp(0, (n - 1) as isize) as usize;
            *slot = input[idx];
        }
        win.sort_by(|a, b| a.total_cmp(b));
        out.push(win[2]);
    }
    out
}

fn enforce_monotone(input: &[f64], min_val: f64, max_val: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(input.len());
    let mut prev = min_val;
    for &v in input {
        let clamped = v.clamp(prev, max_val);
        out.push(clamped);
        prev = clamped;
    }
    out
}

fn fritsch_carlson_smooth(values: &[f64], stride: usize) -> Vec<f64> {
    let n = values.len();
    if n <= 3 || stride <= 1 {
        return values.to_vec();
    }
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let mut idx = 0;
    while idx < n - 1 {
        xs.push(idx as f64);
        ys.push(values[idx]);
        idx += stride;
    }
    xs.push((n - 1) as f64);
    ys.push(values[n - 1]);

    let m = xs.len();
    if m < 2 {
        return values.to_vec();
    }

    let mut deltas = vec![0.0_f64; m - 1];
    let mut hs = vec![1.0_f64; m - 1];
    for k in 0..(m - 1) {
        let h = (xs[k + 1] - xs[k]).max(1e-9);
        hs[k] = h;
        deltas[k] = ((ys[k + 1] - ys[k]) / h).max(0.0);
    }

    let mut tangents = vec![0.0_f64; m];
    tangents[0] = deltas[0];
    tangents[m - 1] = deltas[m - 2];
    for k in 1..(m - 1) {
        if deltas[k - 1] <= 0.0 || deltas[k] <= 0.0 {
            tangents[k] = 0.0;
        } else {
            let w1 = 2.0 * hs[k] + hs[k - 1];
            let w2 = hs[k] + 2.0 * hs[k - 1];
            tangents[k] = (w1 + w2) / (w1 / deltas[k - 1] + w2 / deltas[k]);
        }
    }

    for k in 0..(m - 1) {
        let d = deltas[k];
        if d <= 1e-12 {
            tangents[k] = 0.0;
            tangents[k + 1] = 0.0;
        } else {
            let alpha = tangents[k] / d;
            let beta = tangents[k + 1] / d;
            let sq = alpha * alpha + beta * beta;
            if sq > 9.0 {
                let tau = 3.0 / sq.sqrt();
                tangents[k] = tau * alpha * d;
                tangents[k + 1] = tau * beta * d;
            }
        }
    }

    let mut out = vec![0.0_f64; n];
    let mut seg = 0;
    for (i, slot) in out.iter_mut().enumerate() {
        let x = i as f64;
        while seg + 1 < m - 1 && x > xs[seg + 1] {
            seg += 1;
        }
        let h = hs[seg];
        let t = ((x - xs[seg]) / h).clamp(0.0, 1.0);
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        *slot = h00 * ys[seg]
            + h10 * h * tangents[seg]
            + h01 * ys[seg + 1]
            + h11 * h * tangents[seg + 1];
    }
    out
}
