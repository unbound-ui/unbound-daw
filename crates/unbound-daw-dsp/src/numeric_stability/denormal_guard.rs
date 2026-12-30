use std::time::Instant;

pub const DENORMAL_MIN_EXP_F64: u64 = 963;
pub const DENORMAL_MAX_EXP_F64: u64 = 0x7FF;
pub const DENORMAL_FLUSH_THRESHOLD_F64: f64 = f64::from_bits(DENORMAL_MIN_EXP_F64 << 52);

pub const DENORMAL_MIN_EXP_F32: u32 = 67;
pub const DENORMAL_MAX_EXP_F32: u32 = 0xFF;
pub const DENORMAL_FLUSH_THRESHOLD_F32: f32 = f32::from_bits(DENORMAL_MIN_EXP_F32 << 23);

const COMB_DELAY_LENGTHS: [usize; 4] = [1116, 1188, 1277, 1356];
const ALLPASS_DELAY_LENGTHS: [usize; 2] = [225, 556];
const FEEDBACK_DELAY_LEN: usize = 2400;

#[inline(always)]
pub fn sanitize_and_flush_f64(value: f64) -> f64 {
    let bits = value.to_bits();
    let exp = (bits >> 52) & DENORMAL_MAX_EXP_F64;
    let keep = u64::from((DENORMAL_MIN_EXP_F64..DENORMAL_MAX_EXP_F64).contains(&exp));
    let mask = 0_u64.wrapping_sub(keep);
    f64::from_bits(bits & mask)
}

#[inline(always)]
pub fn sanitize_and_flush_f32(value: f32) -> f32 {
    let bits = value.to_bits();
    let exp = (bits >> 23) & DENORMAL_MAX_EXP_F32;
    let keep = u32::from((DENORMAL_MIN_EXP_F32..DENORMAL_MAX_EXP_F32).contains(&exp));
    let mask = 0_u32.wrapping_sub(keep);
    f32::from_bits(bits & mask)
}

#[inline(always)]
pub fn sanitize_and_clamp_f64(value: f64, ceiling: f64) -> f64 {
    let safe_ceiling = if ceiling.is_finite() && ceiling > 0.0 {
        ceiling
    } else {
        1.0
    };
    sanitize_and_flush_f64(value).clamp(-safe_ceiling, safe_ceiling)
}

#[inline(always)]
pub fn sanitize_and_clamp_f32(value: f32, ceiling: f32) -> f32 {
    let safe_ceiling = if ceiling.is_finite() && ceiling > 0.0 {
        ceiling
    } else {
        1.0
    };
    sanitize_and_flush_f32(value).clamp(-safe_ceiling, safe_ceiling)
}

#[inline(always)]
pub fn is_subnormal_f64(value: f64) -> bool {
    value.is_subnormal()
}

#[inline(always)]
pub fn is_subnormal_f32(value: f32) -> bool {
    value.is_subnormal()
}

pub fn count_subnormals_f64(samples: &[f64]) -> usize {
    let mut count = 0_usize;
    for &sample in samples {
        if sample.is_subnormal() {
            count += 1;
        }
    }
    count
}

pub fn count_subnormals_f32(samples: &[f32]) -> usize {
    let mut count = 0_usize;
    for &sample in samples {
        if sample.is_subnormal() {
            count += 1;
        }
    }
    count
}

pub fn count_non_finite_f64(samples: &[f64]) -> usize {
    let mut count = 0_usize;
    for &sample in samples {
        if !sample.is_finite() {
            count += 1;
        }
    }
    count
}

#[inline]
pub fn sanitize_slice_f64_fast(samples: &mut [f64]) {
    let (chunks, remainder) = samples.as_chunks_mut::<8>();
    for chunk in chunks {
        chunk[0] = sanitize_and_flush_f64(chunk[0]);
        chunk[1] = sanitize_and_flush_f64(chunk[1]);
        chunk[2] = sanitize_and_flush_f64(chunk[2]);
        chunk[3] = sanitize_and_flush_f64(chunk[3]);
        chunk[4] = sanitize_and_flush_f64(chunk[4]);
        chunk[5] = sanitize_and_flush_f64(chunk[5]);
        chunk[6] = sanitize_and_flush_f64(chunk[6]);
        chunk[7] = sanitize_and_flush_f64(chunk[7]);
    }
    for sample in remainder {
        *sample = sanitize_and_flush_f64(*sample);
    }
}

#[inline]
pub fn sanitize_slice_f32_fast(samples: &mut [f32]) {
    let (chunks, remainder) = samples.as_chunks_mut::<8>();
    for chunk in chunks {
        chunk[0] = sanitize_and_flush_f32(chunk[0]);
        chunk[1] = sanitize_and_flush_f32(chunk[1]);
        chunk[2] = sanitize_and_flush_f32(chunk[2]);
        chunk[3] = sanitize_and_flush_f32(chunk[3]);
        chunk[4] = sanitize_and_flush_f32(chunk[4]);
        chunk[5] = sanitize_and_flush_f32(chunk[5]);
        chunk[6] = sanitize_and_flush_f32(chunk[6]);
        chunk[7] = sanitize_and_flush_f32(chunk[7]);
    }
    for sample in remainder {
        *sample = sanitize_and_flush_f32(*sample);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SanitizerStats {
    pub processed_blocks: u64,
    pub processed_samples: u64,
    pub flushed_tiny_or_subnormal: u64,
    pub sanitized_non_finite: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BlockSanitizer {
    stats: SanitizerStats,
}

impl BlockSanitizer {
    pub const fn new() -> Self {
        Self {
            stats: SanitizerStats {
                processed_blocks: 0,
                processed_samples: 0,
                flushed_tiny_or_subnormal: 0,
                sanitized_non_finite: 0,
            },
        }
    }

    pub const fn stats(&self) -> SanitizerStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = SanitizerStats::default();
    }

    pub fn sanitize_block_f64(&mut self, samples: &mut [f64]) -> usize {
        let mut modified = 0_usize;
        for sample in samples.iter_mut() {
            let raw = *sample;
            let cleaned = sanitize_and_flush_f64(raw);
            if !raw.is_finite() {
                self.stats.sanitized_non_finite += 1;
                modified += 1;
            } else if raw != 0.0 && cleaned == 0.0 {
                self.stats.flushed_tiny_or_subnormal += 1;
                modified += 1;
            }
            *sample = cleaned;
        }
        self.stats.processed_blocks += 1;
        self.stats.processed_samples += samples.len() as u64;
        modified
    }

    pub fn sanitize_stereo_f64(&mut self, left: &mut [f64], right: &mut [f64]) -> usize {
        let len = left.len().min(right.len());
        let mut modified = 0_usize;
        for i in 0..len {
            let raw_l = left[i];
            let clean_l = sanitize_and_flush_f64(raw_l);
            if !raw_l.is_finite() {
                self.stats.sanitized_non_finite += 1;
                modified += 1;
            } else if raw_l != 0.0 && clean_l == 0.0 {
                self.stats.flushed_tiny_or_subnormal += 1;
                modified += 1;
            }
            left[i] = clean_l;

            let raw_r = right[i];
            let clean_r = sanitize_and_flush_f64(raw_r);
            if !raw_r.is_finite() {
                self.stats.sanitized_non_finite += 1;
                modified += 1;
            } else if raw_r != 0.0 && clean_r == 0.0 {
                self.stats.flushed_tiny_or_subnormal += 1;
                modified += 1;
            }
            right[i] = clean_r;
        }
        self.stats.processed_blocks += 1;
        self.stats.processed_samples += (len as u64) * 2;
        modified
    }

    pub fn sanitize_block_f32(&mut self, samples: &mut [f32]) -> usize {
        let mut modified = 0_usize;
        for sample in samples.iter_mut() {
            let raw = *sample;
            let cleaned = sanitize_and_flush_f32(raw);
            if !raw.is_finite() {
                self.stats.sanitized_non_finite += 1;
                modified += 1;
            } else if raw != 0.0 && cleaned == 0.0 {
                self.stats.flushed_tiny_or_subnormal += 1;
                modified += 1;
            }
            *sample = cleaned;
        }
        self.stats.processed_blocks += 1;
        self.stats.processed_samples += samples.len() as u64;
        modified
    }

    pub fn sanitize_stereo_f32(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        let len = left.len().min(right.len());
        let mut modified = 0_usize;
        for i in 0..len {
            let raw_l = left[i];
            let clean_l = sanitize_and_flush_f32(raw_l);
            if !raw_l.is_finite() {
                self.stats.sanitized_non_finite += 1;
                modified += 1;
            } else if raw_l != 0.0 && clean_l == 0.0 {
                self.stats.flushed_tiny_or_subnormal += 1;
                modified += 1;
            }
            left[i] = clean_l;

            let raw_r = right[i];
            let clean_r = sanitize_and_flush_f32(raw_r);
            if !raw_r.is_finite() {
                self.stats.sanitized_non_finite += 1;
                modified += 1;
            } else if raw_r != 0.0 && clean_r == 0.0 {
                self.stats.flushed_tiny_or_subnormal += 1;
                modified += 1;
            }
            right[i] = clean_r;
        }
        self.stats.processed_blocks += 1;
        self.stats.processed_samples += (len as u64) * 2;
        modified
    }
}

#[derive(Debug, Clone)]
pub struct GuardedDcBlocker {
    coef: f64,
    prev_in_l: f64,
    prev_out_l: f64,
    prev_in_r: f64,
    prev_out_r: f64,
}

impl GuardedDcBlocker {
    pub fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let sr = sample_rate_hz.max(1.0);
        let fc = cutoff_hz.clamp(1.0, sr * 0.25);
        let coef = (-2.0 * std::f64::consts::PI * fc / sr)
            .exp()
            .clamp(0.0, 0.9999);
        Self {
            coef,
            prev_in_l: 0.0,
            prev_out_l: 0.0,
            prev_in_r: 0.0,
            prev_out_r: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.prev_in_l = 0.0;
        self.prev_out_l = 0.0;
        self.prev_in_r = 0.0;
        self.prev_out_r = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let x_l = sanitize_and_flush_f64(in_l);
        let y_l = sanitize_and_flush_f64(x_l - self.prev_in_l + self.coef * self.prev_out_l);
        self.prev_in_l = x_l;
        self.prev_out_l = y_l;

        let x_r = sanitize_and_flush_f64(in_r);
        let y_r = sanitize_and_flush_f64(x_r - self.prev_in_r + self.coef * self.prev_out_r);
        self.prev_in_r = x_r;
        self.prev_out_r = y_r;

        (y_l, y_r)
    }

    pub fn subnormal_state_count(&self) -> usize {
        usize::from(self.prev_in_l.is_subnormal())
            + usize::from(self.prev_out_l.is_subnormal())
            + usize::from(self.prev_in_r.is_subnormal())
            + usize::from(self.prev_out_r.is_subnormal())
    }
}

#[derive(Debug, Clone)]
pub struct GuardedBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl GuardedBiquad {
    pub fn lowpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let sr = sample_rate_hz.max(1.0);
        let fc = cutoff_hz.clamp(20.0, sr * 0.45);
        let safe_q = q.clamp(0.1, 20.0);
        let omega = 2.0 * std::f64::consts::PI * fc / sr;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: ((1.0 - cos_w) * 0.5) * inv_a0,
            b1: (1.0 - cos_w) * inv_a0,
            b2: ((1.0 - cos_w) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let xl = sanitize_and_flush_f64(in_l);
        let yl = sanitize_and_flush_f64(self.b0 * xl + self.z1_l);
        self.z1_l = sanitize_and_flush_f64(self.b1 * xl - self.a1 * yl + self.z2_l);
        self.z2_l = sanitize_and_flush_f64(self.b2 * xl - self.a2 * yl);

        let xr = sanitize_and_flush_f64(in_r);
        let yr = sanitize_and_flush_f64(self.b0 * xr + self.z1_r);
        self.z1_r = sanitize_and_flush_f64(self.b1 * xr - self.a1 * yr + self.z2_r);
        self.z2_r = sanitize_and_flush_f64(self.b2 * xr - self.a2 * yr);

        (yl, yr)
    }

    pub fn subnormal_state_count(&self) -> usize {
        usize::from(self.z1_l.is_subnormal())
            + usize::from(self.z2_l.is_subnormal())
            + usize::from(self.z1_r.is_subnormal())
            + usize::from(self.z2_r.is_subnormal())
    }
}

#[derive(Debug, Clone)]
pub struct GuardedEnvelopeFollower {
    attack_coef: f64,
    release_coef: f64,
    env_l: f64,
    env_r: f64,
}

impl GuardedEnvelopeFollower {
    pub fn new(sample_rate_hz: f64, attack_ms: f64, release_ms: f64) -> Self {
        let sr = sample_rate_hz.max(1.0);
        let attack_coef = (-1.0 / (attack_ms.max(0.1) * 0.001 * sr)).exp();
        let release_coef = (-1.0 / (release_ms.max(0.1) * 0.001 * sr)).exp();
        Self {
            attack_coef,
            release_coef,
            env_l: 0.0,
            env_r: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.env_l = 0.0;
        self.env_r = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let abs_l = sanitize_and_flush_f64(in_l).abs();
        let coef_l = if abs_l > self.env_l {
            self.attack_coef
        } else {
            self.release_coef
        };
        self.env_l = sanitize_and_flush_f64(abs_l + coef_l * (self.env_l - abs_l));

        let abs_r = sanitize_and_flush_f64(in_r).abs();
        let coef_r = if abs_r > self.env_r {
            self.attack_coef
        } else {
            self.release_coef
        };
        self.env_r = sanitize_and_flush_f64(abs_r + coef_r * (self.env_r - abs_r));

        (self.env_l, self.env_r)
    }

    pub fn subnormal_state_count(&self) -> usize {
        usize::from(self.env_l.is_subnormal()) + usize::from(self.env_r.is_subnormal())
    }
}

#[derive(Debug, Clone)]
struct GuardedComb {
    buf: Vec<f64>,
    pos: usize,
    filter_store: f64,
    feedback: f64,
    damp1: f64,
    damp2: f64,
}

impl GuardedComb {
    fn new(len: usize, feedback: f64, damp: f64) -> Self {
        let safe_damp = damp.clamp(0.0, 0.99);
        Self {
            buf: vec![0.0; len.max(1)],
            pos: 0,
            filter_store: 0.0,
            feedback: feedback.clamp(0.0, 0.98),
            damp1: safe_damp,
            damp2: 1.0 - safe_damp,
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let output = self.buf[self.pos];
        self.filter_store =
            sanitize_and_flush_f64(output * self.damp2 + self.filter_store * self.damp1);
        self.buf[self.pos] = sanitize_and_flush_f64(input + self.filter_store * self.feedback);
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        output
    }

    fn subnormal_state_count(&self) -> usize {
        usize::from(self.filter_store.is_subnormal()) + count_subnormals_f64(&self.buf)
    }
}

#[derive(Debug, Clone)]
struct GuardedAllpass {
    buf: Vec<f64>,
    pos: usize,
    feedback: f64,
}

impl GuardedAllpass {
    fn new(len: usize, feedback: f64) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            pos: 0,
            feedback: feedback.clamp(0.0, 0.95),
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let buf_out = self.buf[self.pos];
        let output = sanitize_and_flush_f64(-input + buf_out);
        self.buf[self.pos] = sanitize_and_flush_f64(input + buf_out * self.feedback);
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        output
    }

    fn subnormal_state_count(&self) -> usize {
        count_subnormals_f64(&self.buf)
    }
}

#[derive(Debug, Clone)]
pub struct GuardedDenormalStressChain {
    dc_blocker: GuardedDcBlocker,
    biquad: GuardedBiquad,
    envelope: GuardedEnvelopeFollower,
    combs: [GuardedComb; 4],
    allpasses: [GuardedAllpass; 2],
    delay_l: Vec<f64>,
    delay_r: Vec<f64>,
    delay_pos: usize,
    delay_feedback: f64,
}

impl GuardedDenormalStressChain {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            dc_blocker: GuardedDcBlocker::new(sample_rate_hz, 20.0),
            biquad: GuardedBiquad::lowpass(sample_rate_hz, 4200.0, 0.85),
            envelope: GuardedEnvelopeFollower::new(sample_rate_hz, 2.0, 45.0),
            combs: [
                GuardedComb::new(COMB_DELAY_LENGTHS[0], 0.82, 0.3),
                GuardedComb::new(COMB_DELAY_LENGTHS[1], 0.80, 0.32),
                GuardedComb::new(COMB_DELAY_LENGTHS[2], 0.78, 0.28),
                GuardedComb::new(COMB_DELAY_LENGTHS[3], 0.76, 0.35),
            ],
            allpasses: [
                GuardedAllpass::new(ALLPASS_DELAY_LENGTHS[0], 0.5),
                GuardedAllpass::new(ALLPASS_DELAY_LENGTHS[1], 0.5),
            ],
            delay_l: vec![0.0; FEEDBACK_DELAY_LEN],
            delay_r: vec![0.0; FEEDBACK_DELAY_LEN],
            delay_pos: 0,
            delay_feedback: 0.65,
        }
    }

    pub fn process_block_in_place(&mut self, left: &mut [f64], right: &mut [f64]) {
        let len = left.len().min(right.len());
        let delay_len = self.delay_l.len();
        for i in 0..len {
            let (dc_l, dc_r) = self.dc_blocker.process_sample(left[i], right[i]);
            let (flt_l, flt_r) = self.biquad.process_sample(dc_l, dc_r);
            let (env_l, env_r) = self.envelope.process_sample(flt_l, flt_r);

            let mono = sanitize_and_flush_f64((flt_l + flt_r) * 0.5);
            let mut rev = 0.0_f64;
            for comb in &mut self.combs {
                rev += comb.process(mono);
            }
            rev = sanitize_and_flush_f64(rev * 0.25);
            for allpass in &mut self.allpasses {
                rev = allpass.process(rev);
            }

            let d_l = self.delay_l[self.delay_pos];
            let d_r = self.delay_r[self.delay_pos];
            self.delay_l[self.delay_pos] =
                sanitize_and_flush_f64(flt_l + d_l * self.delay_feedback);
            self.delay_r[self.delay_pos] =
                sanitize_and_flush_f64(flt_r + d_r * self.delay_feedback);
            self.delay_pos += 1;
            if self.delay_pos >= delay_len {
                self.delay_pos = 0;
            }

            let gain_l = 1.0 / (1.0 + env_l * 0.25);
            let gain_r = 1.0 / (1.0 + env_r * 0.25);
            left[i] = sanitize_and_flush_f64((flt_l + rev * 0.35 + d_l * 0.3) * gain_l);
            right[i] = sanitize_and_flush_f64((flt_r + rev * 0.35 + d_r * 0.3) * gain_r);
        }
    }

    pub fn total_subnormal_state_count(&self) -> usize {
        let mut total = self.dc_blocker.subnormal_state_count()
            + self.biquad.subnormal_state_count()
            + self.envelope.subnormal_state_count()
            + count_subnormals_f64(&self.delay_l)
            + count_subnormals_f64(&self.delay_r);
        for comb in &self.combs {
            total += comb.subnormal_state_count();
        }
        for allpass in &self.allpasses {
            total += allpass.subnormal_state_count();
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DenormalStressReport {
    pub sample_rate_hz: f64,
    pub silence_frames: usize,
    pub active_median_block_ns: u64,
    pub silence_median_block_ns: u64,
    pub cpu_overhead_ratio: f64,
    pub max_subnormal_state_count: usize,
    pub final_subnormal_state_count: usize,
    pub output_non_finite_count: usize,
    pub output_subnormal_count: usize,
}

fn median_u64(values: &mut [u64]) -> u64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    values[values.len() / 2]
}

pub fn run_denormal_tail_stress_test(
    sample_rate_hz: f64,
    silence_seconds: f64,
    block_frames: usize,
) -> DenormalStressReport {
    let sr = sample_rate_hz.max(8_000.0);
    let block = block_frames.max(16);
    let active_blocks = ((sr * 0.5) as usize / block).max(16);
    let silence_frames = (sr * silence_seconds.max(1.0)).round() as usize;
    let silence_blocks = silence_frames.div_ceil(block);

    let mut active_chain = GuardedDenormalStressChain::new(sr);
    let mut tail_chain = GuardedDenormalStressChain::new(sr);
    let mut left = vec![0.0_f64; block];
    let mut right = vec![0.0_f64; block];
    let mut active_times_ns = Vec::with_capacity(active_blocks);
    let mut silence_times_ns = Vec::with_capacity(silence_blocks);

    for blk in 0..active_blocks {
        for i in 0..block {
            let t = ((blk * block + i) as f64) / sr;
            let phase = 2.0 * std::f64::consts::PI * 220.0 * t;
            left[i] = 0.75 * phase.sin();
            right[i] = 0.75 * (phase * 1.5).cos();
        }
        let start = Instant::now();
        active_chain.process_block_in_place(&mut left, &mut right);
        let elapsed_ns = start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
        active_times_ns.push(elapsed_ns);
    }

    left.fill(0.0);
    right.fill(0.0);
    left[0] = 1.0;
    right[0] = -1.0;
    tail_chain.process_block_in_place(&mut left, &mut right);

    let mut max_subnormal_state_count = tail_chain.total_subnormal_state_count();
    let mut output_non_finite_count = count_non_finite_f64(&left) + count_non_finite_f64(&right);
    let mut output_subnormal_count = count_subnormals_f64(&left) + count_subnormals_f64(&right);

    for blk in 0..silence_blocks {
        left.fill(0.0);
        right.fill(0.0);
        let start = Instant::now();
        tail_chain.process_block_in_place(&mut left, &mut right);
        let elapsed_ns = start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
        silence_times_ns.push(elapsed_ns);

        if blk % 32 == 0 || blk + 1 == silence_blocks {
            let state_sub = tail_chain.total_subnormal_state_count();
            if state_sub > max_subnormal_state_count {
                max_subnormal_state_count = state_sub;
            }
        }
        output_non_finite_count += count_non_finite_f64(&left) + count_non_finite_f64(&right);
        output_subnormal_count += count_subnormals_f64(&left) + count_subnormals_f64(&right);
    }

    let final_subnormal_state_count = tail_chain.total_subnormal_state_count();
    if final_subnormal_state_count > max_subnormal_state_count {
        max_subnormal_state_count = final_subnormal_state_count;
    }

    let active_median_block_ns = median_u64(&mut active_times_ns);
    let silence_median_block_ns = median_u64(&mut silence_times_ns);
    let cpu_overhead_ratio = if active_median_block_ns > 0 {
        (silence_median_block_ns as f64) / (active_median_block_ns as f64) - 1.0
    } else {
        0.0
    };

    DenormalStressReport {
        sample_rate_hz: sr,
        silence_frames: silence_blocks * block,
        active_median_block_ns,
        silence_median_block_ns,
        cpu_overhead_ratio,
        max_subnormal_state_count,
        final_subnormal_state_count,
        output_non_finite_count,
        output_subnormal_count,
    }
}
