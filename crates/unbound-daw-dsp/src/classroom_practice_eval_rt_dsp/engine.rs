pub const MAX_EVAL_BLOCK_FRAMES: usize = 4096;
pub const DEFAULT_AUDITION_XFADE_MS: f32 = 25.0;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MAX_TOLERANCE_CENTS: f32 = 1200.0;
const MAX_TOLERANCE_MS: f32 = 1000.0;
const MAX_TOLERANCE_DB: f32 = 48.0;
const MAX_XFADE_MS: f32 = 500.0;
const SILENCE_LINEAR_FLOOR: f32 = 1.0e-6;
const SILENCE_DB_FLOOR: f32 = -120.0;
const ACTIVE_RMS_THRESHOLD: f32 = 1.0e-4;
const SUBNORMAL_FLUSH_THRESHOLD: f32 = 1.0e-25;
const MAX_LOUDNESS_MATCH_DB: f32 = 24.0;
const ANALYSIS_RING_FRAMES: usize = 1024;
const MIN_PITCH_HZ: f32 = 60.0;
const MAX_PITCH_HZ: f32 = 2000.0;
const MAX_XCORR_LAG: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditionSource {
    StudentTake,
    InstructorReference,
    SplitLeftRefRightStudent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PracticeEvalConfig {
    pub sample_rate_hz: f32,
    pub onset_sensitivity: f32,
    pub pitch_tolerance_cents: f32,
    pub timing_tolerance_ms: f32,
    pub dynamics_tolerance_db: f32,
    pub xfade_ms: f32,
    pub loudness_match_enabled: bool,
    pub audition_source: AuditionSource,
}

impl Default for PracticeEvalConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            onset_sensitivity: 0.5,
            pitch_tolerance_cents: 15.0,
            timing_tolerance_ms: 20.0,
            dynamics_tolerance_db: 3.0,
            xfade_ms: DEFAULT_AUDITION_XFADE_MS,
            loudness_match_enabled: true,
            audition_source: AuditionSource::StudentTake,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PracticeEvalTelemetry {
    pub timing_offset_ms: f32,
    pub pitch_deviation_cents: f32,
    pub dynamics_delta_db: f32,
    pub ref_rms_db: f32,
    pub student_rms_db: f32,
    pub loudness_match_gain_db: f32,
    pub timing_in_tolerance: bool,
    pub pitch_in_tolerance: bool,
    pub dynamics_in_tolerance: bool,
    pub composite_score_0_100: f32,
    pub non_finite_input_sanitized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PracticeEvalDspError {
    InvalidSampleRate,
    InvalidConfigParameter,
    BlockSizeMismatch,
    BlockTooLarge,
}

pub struct ClassroomPracticeEvalDsp {
    config: PracticeEvalConfig,
    ref_ring: [f32; ANALYSIS_RING_FRAMES],
    stu_ring: [f32; ANALYSIS_RING_FRAMES],
    ring_write_pos: usize,
    ring_filled: usize,
    frame_counter: u64,
    ref_env: f32,
    stu_env: f32,
    ref_prev_env: f32,
    stu_prev_env: f32,
    last_ref_onset_frame: Option<u64>,
    last_stu_onset_frame: Option<u64>,
    ref_onset_armed: bool,
    stu_onset_armed: bool,
    smooth_ref_rms: f32,
    smooth_stu_rms: f32,
    smooth_match_gain_db: f32,
    xfade_step: f32,
    w_student: f32,
    w_ref: f32,
    w_split: f32,
    last_timing_offset_ms: f32,
    last_pitch_deviation_cents: f32,
}

impl ClassroomPracticeEvalDsp {
    pub fn new(config: PracticeEvalConfig) -> Result<Self, PracticeEvalDspError> {
        validate_config(&config)?;
        let (w_student, w_ref, w_split) = source_weights(config.audition_source);
        let xfade_step = compute_xfade_step(config.sample_rate_hz, config.xfade_ms);
        Ok(Self {
            config,
            ref_ring: [0.0; ANALYSIS_RING_FRAMES],
            stu_ring: [0.0; ANALYSIS_RING_FRAMES],
            ring_write_pos: 0,
            ring_filled: 0,
            frame_counter: 0,
            ref_env: 0.0,
            stu_env: 0.0,
            ref_prev_env: 0.0,
            stu_prev_env: 0.0,
            last_ref_onset_frame: None,
            last_stu_onset_frame: None,
            ref_onset_armed: true,
            stu_onset_armed: true,
            smooth_ref_rms: 0.0,
            smooth_stu_rms: 0.0,
            smooth_match_gain_db: 0.0,
            xfade_step,
            w_student,
            w_ref,
            w_split,
            last_timing_offset_ms: 0.0,
            last_pitch_deviation_cents: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.ref_ring.fill(0.0);
        self.stu_ring.fill(0.0);
        self.ring_write_pos = 0;
        self.ring_filled = 0;
        self.frame_counter = 0;
        self.ref_env = 0.0;
        self.stu_env = 0.0;
        self.ref_prev_env = 0.0;
        self.stu_prev_env = 0.0;
        self.last_ref_onset_frame = None;
        self.last_stu_onset_frame = None;
        self.ref_onset_armed = true;
        self.stu_onset_armed = true;
        self.smooth_ref_rms = 0.0;
        self.smooth_stu_rms = 0.0;
        self.smooth_match_gain_db = 0.0;
        let (w_student, w_ref, w_split) = source_weights(self.config.audition_source);
        self.w_student = w_student;
        self.w_ref = w_ref;
        self.w_split = w_split;
        self.last_timing_offset_ms = 0.0;
        self.last_pitch_deviation_cents = 0.0;
    }

    pub fn set_config(&mut self, config: PracticeEvalConfig) -> Result<(), PracticeEvalDspError> {
        validate_config(&config)?;
        self.xfade_step = compute_xfade_step(config.sample_rate_hz, config.xfade_ms);
        self.config = config;
        Ok(())
    }

    pub fn set_audition_source(&mut self, source: AuditionSource) {
        self.config.audition_source = source;
    }

    pub fn process_stereo(
        &mut self,
        ref_l: &[f32],
        ref_r: &[f32],
        stu_l: &[f32],
        stu_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<PracticeEvalTelemetry, PracticeEvalDspError> {
        let frames = ref_l.len();
        if ref_r.len() != frames
            || stu_l.len() != frames
            || stu_r.len() != frames
            || out_l.len() != frames
            || out_r.len() != frames
        {
            return Err(PracticeEvalDspError::BlockSizeMismatch);
        }
        if frames > MAX_EVAL_BLOCK_FRAMES {
            return Err(PracticeEvalDspError::BlockTooLarge);
        }
        if frames == 0 {
            return Ok(PracticeEvalTelemetry::default());
        }

        let mut sanitized = false;
        let mut ref_sq_sum = 0.0_f32;
        let mut stu_sq_sum = 0.0_f32;
        let (t_student, t_ref, t_split) = source_weights(self.config.audition_source);
        let env_coeff = (-1.0_f32 / (0.005 * self.config.sample_rate_hz).max(1.0)).exp();
        let onset_thresh = (1.0 - self.config.onset_sensitivity).clamp(0.05, 0.95) * 0.05;
        let gain_alpha = 1.0 - (-1.0_f32 / (0.02 * self.config.sample_rate_hz).max(1.0)).exp();

        let mut block_ref_sq = 0.0_f32;
        let mut block_stu_sq = 0.0_f32;
        for i in 0..frames {
            let (rl, s0) = sanitize_sample(ref_l[i]);
            let (rr, s1) = sanitize_sample(ref_r[i]);
            let (sl, s2) = sanitize_sample(stu_l[i]);
            let (sr, s3) = sanitize_sample(stu_r[i]);
            sanitized |= s0 || s1 || s2 || s3;
            let rm = 0.5 * (rl + rr);
            let sm = 0.5 * (sl + sr);
            block_ref_sq += rm * rm;
            block_stu_sq += sm * sm;
        }
        let inv_n = 1.0 / (frames as f32);
        let block_ref_rms = (block_ref_sq * inv_n).sqrt();
        let block_stu_rms = (block_stu_sq * inv_n).sqrt();
        self.smooth_ref_rms = 0.6 * self.smooth_ref_rms + 0.4 * block_ref_rms;
        self.smooth_stu_rms = 0.6 * self.smooth_stu_rms + 0.4 * block_stu_rms;

        let target_gain_db = if self.config.loudness_match_enabled
            && block_ref_rms > ACTIVE_RMS_THRESHOLD
            && block_stu_rms > ACTIVE_RMS_THRESHOLD
        {
            (linear_to_db(block_ref_rms) - linear_to_db(block_stu_rms))
                .clamp(-MAX_LOUDNESS_MATCH_DB, MAX_LOUDNESS_MATCH_DB)
        } else {
            0.0
        };

        for i in 0..frames {
            let (rl, _) = sanitize_sample(ref_l[i]);
            let (rr, _) = sanitize_sample(ref_r[i]);
            let (sl, _) = sanitize_sample(stu_l[i]);
            let (sr, _) = sanitize_sample(stu_r[i]);

            let rm = 0.5 * (rl + rr);
            let sm = 0.5 * (sl + sr);
            ref_sq_sum += rm * rm;
            stu_sq_sum += sm * sm;

            self.ref_ring[self.ring_write_pos] = rm;
            self.stu_ring[self.ring_write_pos] = sm;
            self.ring_write_pos = (self.ring_write_pos + 1) % ANALYSIS_RING_FRAMES;
            if self.ring_filled < ANALYSIS_RING_FRAMES {
                self.ring_filled += 1;
            }

            let abs_r = rm.abs();
            let abs_s = sm.abs();
            self.ref_prev_env = self.ref_env;
            self.stu_prev_env = self.stu_env;
            self.ref_env = env_coeff * self.ref_env + (1.0 - env_coeff) * abs_r;
            self.stu_env = env_coeff * self.stu_env + (1.0 - env_coeff) * abs_s;

            if self.ref_onset_armed && (self.ref_env - self.ref_prev_env) > onset_thresh {
                self.last_ref_onset_frame = Some(self.frame_counter);
                self.ref_onset_armed = false;
            } else if self.ref_env < onset_thresh * 0.5 {
                self.ref_onset_armed = true;
            }

            if self.stu_onset_armed && (self.stu_env - self.stu_prev_env) > onset_thresh {
                self.last_stu_onset_frame = Some(self.frame_counter);
                self.stu_onset_armed = false;
            } else if self.stu_env < onset_thresh * 0.5 {
                self.stu_onset_armed = true;
            }

            self.smooth_match_gain_db += gain_alpha * (target_gain_db - self.smooth_match_gain_db);
            let match_gain_lin = db_to_linear(self.smooth_match_gain_db);

            self.w_student = approach(self.w_student, t_student, self.xfade_step);
            self.w_ref = approach(self.w_ref, t_ref, self.xfade_step);
            self.w_split = approach(self.w_split, t_split, self.xfade_step);

            let stu_m_l = sl * match_gain_lin;
            let stu_m_r = sr * match_gain_lin;
            let y_l = self.w_student * stu_m_l + self.w_ref * rl + self.w_split * rl;
            let y_r = self.w_student * stu_m_r + self.w_ref * rr + self.w_split * stu_m_r;
            out_l[i] = sanitize_output(y_l);
            out_r[i] = sanitize_output(y_r);
            self.frame_counter = self.frame_counter.wrapping_add(1);
        }

        let ref_rms = (ref_sq_sum * inv_n).sqrt();
        let stu_rms = (stu_sq_sum * inv_n).sqrt();
        let ref_rms_db = linear_to_db(ref_rms);
        let student_rms_db = linear_to_db(stu_rms);
        let both_active = ref_rms > ACTIVE_RMS_THRESHOLD && stu_rms > ACTIVE_RMS_THRESHOLD;

        let dynamics_delta_db = if both_active {
            (student_rms_db - ref_rms_db).clamp(-MAX_TOLERANCE_DB * 2.0, MAX_TOLERANCE_DB * 2.0)
        } else {
            0.0
        };

        let timing_offset_ms = if both_active {
            let est = self.estimate_timing_offset_ms();
            self.last_timing_offset_ms = est;
            est
        } else {
            self.last_timing_offset_ms
        };

        let pitch_deviation_cents = if both_active && self.ring_filled >= 256 {
            let est = self.estimate_pitch_deviation_cents();
            self.last_pitch_deviation_cents = est;
            est
        } else {
            self.last_pitch_deviation_cents
        };

        let timing_in_tolerance = timing_offset_ms.abs() <= self.config.timing_tolerance_ms;
        let pitch_in_tolerance = pitch_deviation_cents.abs() <= self.config.pitch_tolerance_cents;
        let dynamics_in_tolerance = dynamics_delta_db.abs() <= self.config.dynamics_tolerance_db;

        let composite_score_0_100 = if both_active {
            let t_score = axis_score(timing_offset_ms.abs(), self.config.timing_tolerance_ms);
            let p_score = axis_score(
                pitch_deviation_cents.abs(),
                self.config.pitch_tolerance_cents,
            );
            let d_score = axis_score(dynamics_delta_db.abs(), self.config.dynamics_tolerance_db);
            (0.4 * t_score + 0.4 * p_score + 0.2 * d_score).clamp(0.0, 100.0)
        } else {
            0.0
        };

        Ok(PracticeEvalTelemetry {
            timing_offset_ms: sanitize_output(timing_offset_ms),
            pitch_deviation_cents: sanitize_output(pitch_deviation_cents),
            dynamics_delta_db: sanitize_output(dynamics_delta_db),
            ref_rms_db: sanitize_output(ref_rms_db),
            student_rms_db: sanitize_output(student_rms_db),
            loudness_match_gain_db: sanitize_output(self.smooth_match_gain_db),
            timing_in_tolerance,
            pitch_in_tolerance,
            dynamics_in_tolerance,
            composite_score_0_100: sanitize_output(composite_score_0_100),
            non_finite_input_sanitized: sanitized,
        })
    }

    fn estimate_timing_offset_ms(&self) -> f32 {
        if let (Some(rf), Some(sf)) = (self.last_ref_onset_frame, self.last_stu_onset_frame) {
            let delta = (sf as i128) - (rf as i128);
            let max_frames = (self.config.sample_rate_hz * 0.25) as i128;
            if delta.abs() <= max_frames {
                return (delta as f32) * 1000.0 / self.config.sample_rate_hz;
            }
        }
        if self.ring_filled < MAX_XCORR_LAG * 4 {
            return 0.0;
        }
        let max_lag = MAX_XCORR_LAG.min(self.ring_filled / 4);
        let compare_len = self.ring_filled - 2 * max_lag;
        let mut best_lag = 0_isize;
        let mut best_corr = f32::NEG_INFINITY;
        let mut lag = -(max_lag as isize);
        while lag <= max_lag as isize {
            let mut sum = 0.0_f32;
            for k in 0..compare_len {
                let r_idx =
                    (self.ring_write_pos + ANALYSIS_RING_FRAMES - self.ring_filled + max_lag + k)
                        % ANALYSIS_RING_FRAMES;
                let s_idx = ((r_idx as isize) + lag + (ANALYSIS_RING_FRAMES as isize)) as usize
                    % ANALYSIS_RING_FRAMES;
                sum += self.ref_ring[r_idx] * self.stu_ring[s_idx];
            }
            if sum > best_corr + 1.0e-6 || (lag == 0 && sum >= best_corr - 1.0e-6) {
                best_corr = sum;
                best_lag = lag;
            }
            lag += 1;
        }
        (best_lag as f32) * 1000.0 / self.config.sample_rate_hz
    }

    fn estimate_pitch_deviation_cents(&self) -> f32 {
        let min_lag = ((self.config.sample_rate_hz / MAX_PITCH_HZ) as usize).max(4);
        let max_lag = ((self.config.sample_rate_hz / MIN_PITCH_HZ) as usize)
            .min(self.ring_filled / 2)
            .max(min_lag + 1);
        let f_ref = estimate_pitch_hz(
            &self.ref_ring,
            self.ring_write_pos,
            self.ring_filled,
            self.config.sample_rate_hz,
            min_lag,
            max_lag,
        );
        let f_stu = estimate_pitch_hz(
            &self.stu_ring,
            self.ring_write_pos,
            self.ring_filled,
            self.config.sample_rate_hz,
            min_lag,
            max_lag,
        );
        if let (Some(fr), Some(fs)) = (f_ref, f_stu)
            && fr > 0.0
            && fs > 0.0
        {
            return (1200.0 * (fs / fr).log2()).clamp(-MAX_TOLERANCE_CENTS, MAX_TOLERANCE_CENTS);
        }
        0.0
    }
}

fn validate_config(config: &PracticeEvalConfig) -> Result<(), PracticeEvalDspError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(PracticeEvalDspError::InvalidSampleRate);
    }
    if !config.onset_sensitivity.is_finite()
        || config.onset_sensitivity < 0.0
        || config.onset_sensitivity > 1.0
    {
        return Err(PracticeEvalDspError::InvalidConfigParameter);
    }
    if !config.pitch_tolerance_cents.is_finite()
        || config.pitch_tolerance_cents <= 0.0
        || config.pitch_tolerance_cents > MAX_TOLERANCE_CENTS
    {
        return Err(PracticeEvalDspError::InvalidConfigParameter);
    }
    if !config.timing_tolerance_ms.is_finite()
        || config.timing_tolerance_ms <= 0.0
        || config.timing_tolerance_ms > MAX_TOLERANCE_MS
    {
        return Err(PracticeEvalDspError::InvalidConfigParameter);
    }
    if !config.dynamics_tolerance_db.is_finite()
        || config.dynamics_tolerance_db <= 0.0
        || config.dynamics_tolerance_db > MAX_TOLERANCE_DB
    {
        return Err(PracticeEvalDspError::InvalidConfigParameter);
    }
    if !config.xfade_ms.is_finite() || config.xfade_ms < 0.0 || config.xfade_ms > MAX_XFADE_MS {
        return Err(PracticeEvalDspError::InvalidConfigParameter);
    }
    Ok(())
}

fn source_weights(source: AuditionSource) -> (f32, f32, f32) {
    match source {
        AuditionSource::StudentTake => (1.0, 0.0, 0.0),
        AuditionSource::InstructorReference => (0.0, 1.0, 0.0),
        AuditionSource::SplitLeftRefRightStudent => (0.0, 0.0, 1.0),
    }
}

fn compute_xfade_step(sample_rate_hz: f32, xfade_ms: f32) -> f32 {
    if xfade_ms <= 0.0 {
        return 1.0;
    }
    let samples = (xfade_ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 / samples).clamp(1.0e-6, 1.0)
}

fn approach(current: f32, target: f32, step: f32) -> f32 {
    if current < target {
        (current + step).min(target)
    } else if current > target {
        (current - step).max(target)
    } else {
        target
    }
}

fn sanitize_sample(x: f32) -> (f32, bool) {
    if !x.is_finite() || x.is_subnormal() || (x != 0.0 && x.abs() < SUBNORMAL_FLUSH_THRESHOLD) {
        (0.0, true)
    } else {
        (x, false)
    }
}

fn sanitize_output(x: f32) -> f32 {
    if !x.is_finite() || x.is_subnormal() || (x != 0.0 && x.abs() < SUBNORMAL_FLUSH_THRESHOLD) {
        0.0
    } else {
        x
    }
}

fn linear_to_db(rms: f32) -> f32 {
    let clamped = rms.max(SILENCE_LINEAR_FLOOR);
    (20.0 * clamped.log10()).max(SILENCE_DB_FLOOR)
}

fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

fn axis_score(abs_err: f32, tolerance: f32) -> f32 {
    let ratio = (abs_err / tolerance.max(1.0e-6)).min(4.0);
    if ratio <= 1.0 {
        100.0 - 20.0 * ratio
    } else {
        (80.0 - 25.0 * (ratio - 1.0)).max(0.0)
    }
}

fn estimate_pitch_hz(
    ring: &[f32; ANALYSIS_RING_FRAMES],
    write_pos: usize,
    filled: usize,
    sample_rate_hz: f32,
    min_lag: usize,
    max_lag: usize,
) -> Option<f32> {
    let start = (write_pos + ANALYSIS_RING_FRAMES - filled) % ANALYSIS_RING_FRAMES;
    let window = filled.saturating_sub(max_lag);
    if window < 32 {
        return None;
    }
    let mut best_lag = 0_usize;
    let mut best_corr = 0.0_f32;
    let mut energy = 0.0_f32;
    for k in 0..window {
        let a = ring[(start + k) % ANALYSIS_RING_FRAMES];
        energy += a * a;
    }
    if energy <= 1.0e-6 {
        return None;
    }
    for lag in min_lag..max_lag {
        let mut corr = 0.0_f32;
        for k in 0..window {
            let a = ring[(start + k) % ANALYSIS_RING_FRAMES];
            let b = ring[(start + k + lag) % ANALYSIS_RING_FRAMES];
            corr += a * b;
        }
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }
    if best_lag == 0 || best_corr < energy * 0.25 {
        return None;
    }
    Some(sample_rate_hz / (best_lag as f32))
}
