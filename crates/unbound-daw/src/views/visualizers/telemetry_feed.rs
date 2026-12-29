use std::f32::consts::TAU;

pub const SPECTRUM_BIN_COUNT: usize = 64;
pub const SCOPE_SAMPLE_COUNT: usize = 128;
pub const SPECTRUM_MIN_HZ: f32 = 20.0;
pub const SPECTRUM_MAX_HZ: f32 = 20_000.0;
pub const SPECTRUM_FLOOR_DB: f32 = -90.0;
pub const LOUDNESS_FLOOR_LUFS: f32 = -70.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumBandBins {
    pub magnitudes_db: [f32; SPECTRUM_BIN_COUNT],
}

impl Default for SpectrumBandBins {
    fn default() -> Self {
        Self {
            magnitudes_db: [SPECTRUM_FLOOR_DB; SPECTRUM_BIN_COUNT],
        }
    }
}

impl SpectrumBandBins {
    pub fn sanitized(&self) -> Self {
        let mut out = [SPECTRUM_FLOOR_DB; SPECTRUM_BIN_COUNT];
        for (dst, &src) in out.iter_mut().zip(self.magnitudes_db.iter()) {
            *dst = sanitize_db(src, SPECTRUM_FLOOR_DB, 6.0);
        }
        Self { magnitudes_db: out }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoScopeWindow {
    pub left: [f32; SCOPE_SAMPLE_COUNT],
    pub right: [f32; SCOPE_SAMPLE_COUNT],
    pub valid_len: usize,
}

impl Default for StereoScopeWindow {
    fn default() -> Self {
        Self {
            left: [0.0; SCOPE_SAMPLE_COUNT],
            right: [0.0; SCOPE_SAMPLE_COUNT],
            valid_len: 0,
        }
    }
}

impl StereoScopeWindow {
    pub fn len(&self) -> usize {
        self.valid_len.min(SCOPE_SAMPLE_COUNT)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn sanitized_pair(&self, idx: usize) -> (f32, f32) {
        if idx >= self.len() {
            return (0.0, 0.0);
        }
        (
            sanitize_sample(self.left[idx]),
            sanitize_sample(self.right[idx]),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessSnapshot {
    pub momentary_lufs: f32,
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub loudness_range_lu: f32,
    pub true_peak_l_dbtp: f32,
    pub true_peak_r_dbtp: f32,
}

impl Default for LoudnessSnapshot {
    fn default() -> Self {
        Self {
            momentary_lufs: LOUDNESS_FLOOR_LUFS,
            short_term_lufs: LOUDNESS_FLOOR_LUFS,
            integrated_lufs: LOUDNESS_FLOOR_LUFS,
            loudness_range_lu: 0.0,
            true_peak_l_dbtp: SPECTRUM_FLOOR_DB,
            true_peak_r_dbtp: SPECTRUM_FLOOR_DB,
        }
    }
}

impl LoudnessSnapshot {
    pub fn sanitized(&self) -> Self {
        Self {
            momentary_lufs: sanitize_db(self.momentary_lufs, LOUDNESS_FLOOR_LUFS, 6.0),
            short_term_lufs: sanitize_db(self.short_term_lufs, LOUDNESS_FLOOR_LUFS, 6.0),
            integrated_lufs: sanitize_db(self.integrated_lufs, LOUDNESS_FLOOR_LUFS, 6.0),
            loudness_range_lu: if self.loudness_range_lu.is_finite() {
                self.loudness_range_lu.clamp(0.0, 60.0)
            } else {
                0.0
            },
            true_peak_l_dbtp: sanitize_db(self.true_peak_l_dbtp, SPECTRUM_FLOOR_DB, 12.0),
            true_peak_r_dbtp: sanitize_db(self.true_peak_r_dbtp, SPECTRUM_FLOOR_DB, 12.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RealtimeAcousticFrame {
    pub sequence: u64,
    pub sample_rate_hz: u32,
    pub spectrum: SpectrumBandBins,
    pub scope: StereoScopeWindow,
    pub loudness: LoudnessSnapshot,
}

impl Default for RealtimeAcousticFrame {
    fn default() -> Self {
        Self {
            sequence: 0,
            sample_rate_hz: 48_000,
            spectrum: SpectrumBandBins::default(),
            scope: StereoScopeWindow::default(),
            loudness: LoudnessSnapshot::default(),
        }
    }
}

impl RealtimeAcousticFrame {
    pub fn sanitized(&self) -> Self {
        Self {
            sequence: self.sequence,
            sample_rate_hz: if self.sample_rate_hz == 0 {
                48_000
            } else {
                self.sample_rate_hz
            },
            spectrum: self.spectrum.sanitized(),
            scope: self.scope,
            loudness: self.loudness.sanitized(),
        }
    }
}

pub fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-4.0, 4.0)
    } else {
        0.0
    }
}

pub fn sanitize_db(value: f32, floor_db: f32, ceil_db: f32) -> f32 {
    if value.is_finite() {
        value.clamp(floor_db, ceil_db)
    } else {
        floor_db
    }
}

pub fn linear_amplitude_to_db(amplitude: f32, floor_db: f32) -> f32 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return floor_db;
    }
    let db = 20.0 * amplitude.log10();
    if db.is_finite() {
        db.max(floor_db)
    } else {
        floor_db
    }
}

pub fn bin_index_to_freq_hz(bin_index: usize) -> f32 {
    let clamped = bin_index.min(SPECTRUM_BIN_COUNT.saturating_sub(1));
    let t = clamped as f32 / (SPECTRUM_BIN_COUNT.saturating_sub(1).max(1) as f32);
    let ratio = SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ;
    SPECTRUM_MIN_HZ * ratio.powf(t)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestExcitationKind {
    Silence,
    InPhaseSine440,
    AntiPhaseSine440,
    MonoLeftOnly,
    WideStereoQuadrature,
    PinkNoiseProgram,
    ClippingTransient,
    NanAndInfFault,
}

#[derive(Debug, Clone)]
pub struct AcousticTelemetryAnalyzer {
    sample_rate_hz: u32,
    sequence: u64,
    momentary_energy: f32,
    short_term_energy: f32,
    integrated_energy_sum: f64,
    integrated_frames: u64,
    min_short_term_lufs: f32,
    max_short_term_lufs: f32,
}

impl Default for AcousticTelemetryAnalyzer {
    fn default() -> Self {
        Self::new(48_000)
    }
}

impl AcousticTelemetryAnalyzer {
    pub fn new(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz: if sample_rate_hz == 0 {
                48_000
            } else {
                sample_rate_hz
            },
            sequence: 0,
            momentary_energy: 0.0,
            short_term_energy: 0.0,
            integrated_energy_sum: 0.0,
            integrated_frames: 0,
            min_short_term_lufs: f32::INFINITY,
            max_short_term_lufs: f32::NEG_INFINITY,
        }
    }

    pub fn reset_integrated(&mut self) {
        self.integrated_energy_sum = 0.0;
        self.integrated_frames = 0;
        self.min_short_term_lufs = f32::INFINITY;
        self.max_short_term_lufs = f32::NEG_INFINITY;
    }

    pub fn analyze_block(&mut self, left: &[f32], right: &[f32]) -> RealtimeAcousticFrame {
        self.sequence = self.sequence.wrapping_add(1);
        let n = left.len().min(right.len());
        let mut scope = StereoScopeWindow::default();
        if n == 0 {
            return RealtimeAcousticFrame {
                sequence: self.sequence,
                sample_rate_hz: self.sample_rate_hz,
                ..RealtimeAcousticFrame::default()
            };
        }

        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        let mut sum_sq = 0.0_f64;

        let step = (n as f32 / SCOPE_SAMPLE_COUNT as f32).max(1.0);
        let out_count = n.min(SCOPE_SAMPLE_COUNT);
        for i in 0..out_count {
            let src_idx = ((i as f32 * step) as usize).min(n - 1);
            let l = sanitize_sample(left[src_idx]);
            let r = sanitize_sample(right[src_idx]);
            scope.left[i] = l;
            scope.right[i] = r;
        }
        scope.valid_len = out_count;

        for i in 0..n {
            let l = sanitize_sample(left[i]);
            let r = sanitize_sample(right[i]);
            peak_l = peak_l.max(l.abs());
            peak_r = peak_r.max(r.abs());
            sum_sq += f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r);
        }

        let mean_energy = (sum_sq / (2.0 * n as f64)) as f32;
        let dt_secs = n as f32 / self.sample_rate_hz as f32;
        let alpha_m = 1.0 - (-dt_secs / 0.4).exp();
        let alpha_s = 1.0 - (-dt_secs / 3.0).exp();
        self.momentary_energy += alpha_m * (mean_energy - self.momentary_energy);
        self.short_term_energy += alpha_s * (mean_energy - self.short_term_energy);

        let momentary_lufs = energy_to_lufs(self.momentary_energy);
        let short_term_lufs = energy_to_lufs(self.short_term_energy);
        if momentary_lufs > -70.0 {
            self.integrated_energy_sum += f64::from(mean_energy);
            self.integrated_frames = self.integrated_frames.saturating_add(1);
        }
        if short_term_lufs > -69.5 {
            self.min_short_term_lufs = self.min_short_term_lufs.min(short_term_lufs);
            self.max_short_term_lufs = self.max_short_term_lufs.max(short_term_lufs);
        }

        let integrated_lufs = if self.integrated_frames > 0 {
            let avg = (self.integrated_energy_sum / self.integrated_frames as f64) as f32;
            energy_to_lufs(avg)
        } else {
            LOUDNESS_FLOOR_LUFS
        };
        let loudness_range_lu =
            if self.min_short_term_lufs.is_finite() && self.max_short_term_lufs.is_finite() {
                (self.max_short_term_lufs - self.min_short_term_lufs).clamp(0.0, 60.0)
            } else {
                0.0
            };

        let mut spectrum = SpectrumBandBins::default();
        let window_n = n.min(256);
        let sr = self.sample_rate_hz as f32;
        for (bin, mag_slot) in spectrum.magnitudes_db.iter_mut().enumerate() {
            let freq = bin_index_to_freq_hz(bin);
            let omega = TAU * freq / sr;
            let mut re = 0.0_f32;
            let mut im = 0.0_f32;
            for i in 0..window_n {
                let hann = 0.5
                    * (1.0 - (TAU * i as f32 / (window_n.saturating_sub(1).max(1) as f32)).cos());
                let mono = 0.5 * (sanitize_sample(left[i]) + sanitize_sample(right[i])) * hann;
                let angle = omega * i as f32;
                re += mono * angle.cos();
                im -= mono * angle.sin();
            }
            let mag = (re * re + im * im).sqrt() * (4.0 / window_n as f32);
            *mag_slot = linear_amplitude_to_db(mag, SPECTRUM_FLOOR_DB);
        }

        RealtimeAcousticFrame {
            sequence: self.sequence,
            sample_rate_hz: self.sample_rate_hz,
            spectrum,
            scope,
            loudness: LoudnessSnapshot {
                momentary_lufs,
                short_term_lufs,
                integrated_lufs,
                loudness_range_lu,
                true_peak_l_dbtp: linear_amplitude_to_db(peak_l, SPECTRUM_FLOOR_DB),
                true_peak_r_dbtp: linear_amplitude_to_db(peak_r, SPECTRUM_FLOOR_DB),
            },
        }
    }
}

fn energy_to_lufs(energy: f32) -> f32 {
    if !energy.is_finite() || energy <= 1e-12 {
        return LOUDNESS_FLOOR_LUFS;
    }
    let val = -0.691 + 10.0 * energy.log10();
    if val.is_finite() {
        val.clamp(LOUDNESS_FLOOR_LUFS, 6.0)
    } else {
        LOUDNESS_FLOOR_LUFS
    }
}

pub fn synthesize_deterministic_frame(
    kind: TestExcitationKind,
    sequence: u64,
) -> RealtimeAcousticFrame {
    let sr = 48_000_u32;
    let phase_offset = (sequence as f32) * 0.17;
    let mut left = [0.0_f32; SCOPE_SAMPLE_COUNT];
    let mut right = [0.0_f32; SCOPE_SAMPLE_COUNT];
    let mut spectrum = SpectrumBandBins::default();

    match kind {
        TestExcitationKind::Silence => RealtimeAcousticFrame {
            sequence,
            sample_rate_hz: sr,
            ..RealtimeAcousticFrame::default()
        },
        TestExcitationKind::InPhaseSine440 => {
            for i in 0..SCOPE_SAMPLE_COUNT {
                let s = 0.5 * (TAU * 440.0 * (i as f32) / sr as f32 + phase_offset).sin();
                left[i] = s;
                right[i] = s;
            }
            for (bin, dst) in spectrum.magnitudes_db.iter_mut().enumerate() {
                let f = bin_index_to_freq_hz(bin);
                let dist = (f / 440.0).log2().abs();
                *dst = (-6.0 - dist * 32.0).max(SPECTRUM_FLOOR_DB);
            }
            RealtimeAcousticFrame {
                sequence,
                sample_rate_hz: sr,
                spectrum,
                scope: StereoScopeWindow {
                    left,
                    right,
                    valid_len: SCOPE_SAMPLE_COUNT,
                },
                loudness: LoudnessSnapshot {
                    momentary_lufs: -12.0,
                    short_term_lufs: -12.4,
                    integrated_lufs: -13.1,
                    loudness_range_lu: 2.8,
                    true_peak_l_dbtp: -6.0,
                    true_peak_r_dbtp: -6.0,
                },
            }
        }
        TestExcitationKind::AntiPhaseSine440 => {
            for i in 0..SCOPE_SAMPLE_COUNT {
                let s = 0.5 * (TAU * 440.0 * (i as f32) / sr as f32 + phase_offset).sin();
                left[i] = s;
                right[i] = -s;
            }
            for (bin, dst) in spectrum.magnitudes_db.iter_mut().enumerate() {
                let f = bin_index_to_freq_hz(bin);
                let dist = (f / 440.0).log2().abs();
                *dst = (-9.0 - dist * 28.0).max(SPECTRUM_FLOOR_DB);
            }
            RealtimeAcousticFrame {
                sequence,
                sample_rate_hz: sr,
                spectrum,
                scope: StereoScopeWindow {
                    left,
                    right,
                    valid_len: SCOPE_SAMPLE_COUNT,
                },
                loudness: LoudnessSnapshot {
                    momentary_lufs: -13.5,
                    short_term_lufs: -13.8,
                    integrated_lufs: -14.0,
                    loudness_range_lu: 3.1,
                    true_peak_l_dbtp: -6.0,
                    true_peak_r_dbtp: -6.0,
                },
            }
        }
        TestExcitationKind::MonoLeftOnly => {
            for i in 0..SCOPE_SAMPLE_COUNT {
                let s = 0.6 * (TAU * 330.0 * (i as f32) / sr as f32 + phase_offset).sin();
                left[i] = s;
                right[i] = 0.0;
            }
            for (bin, dst) in spectrum.magnitudes_db.iter_mut().enumerate() {
                let f = bin_index_to_freq_hz(bin);
                let dist = (f / 330.0).log2().abs();
                *dst = (-10.0 - dist * 26.0).max(SPECTRUM_FLOOR_DB);
            }
            RealtimeAcousticFrame {
                sequence,
                sample_rate_hz: sr,
                spectrum,
                scope: StereoScopeWindow {
                    left,
                    right,
                    valid_len: SCOPE_SAMPLE_COUNT,
                },
                loudness: LoudnessSnapshot {
                    momentary_lufs: -15.2,
                    short_term_lufs: -15.5,
                    integrated_lufs: -15.8,
                    loudness_range_lu: 4.0,
                    true_peak_l_dbtp: -4.4,
                    true_peak_r_dbtp: SPECTRUM_FLOOR_DB,
                },
            }
        }
        TestExcitationKind::WideStereoQuadrature => {
            for i in 0..SCOPE_SAMPLE_COUNT {
                let angle = TAU * 500.0 * (i as f32) / sr as f32 + phase_offset;
                left[i] = 0.55 * angle.sin();
                right[i] = 0.55 * angle.cos();
            }
            for (bin, dst) in spectrum.magnitudes_db.iter_mut().enumerate() {
                let f = bin_index_to_freq_hz(bin);
                let oct = (f / 1000.0).log2();
                *dst = (-18.0 - oct.abs() * 5.0).max(SPECTRUM_FLOOR_DB);
            }
            RealtimeAcousticFrame {
                sequence,
                sample_rate_hz: sr,
                spectrum,
                scope: StereoScopeWindow {
                    left,
                    right,
                    valid_len: SCOPE_SAMPLE_COUNT,
                },
                loudness: LoudnessSnapshot {
                    momentary_lufs: -13.0,
                    short_term_lufs: -13.6,
                    integrated_lufs: -14.2,
                    loudness_range_lu: 6.4,
                    true_peak_l_dbtp: -5.2,
                    true_peak_r_dbtp: -5.2,
                },
            }
        }
        TestExcitationKind::PinkNoiseProgram => {
            for i in 0..SCOPE_SAMPLE_COUNT {
                let t = i as f32 / SCOPE_SAMPLE_COUNT as f32;
                let a = (TAU * (2.0 * t + phase_offset * 0.1)).sin();
                let b = (TAU * (7.0 * t + phase_offset * 0.23)).cos();
                let c = (TAU * (19.0 * t + phase_offset * 0.31)).sin();
                left[i] = (0.35 * a + 0.22 * b + 0.12 * c).clamp(-0.9, 0.9);
                right[i] = (0.35 * a + 0.16 * b - 0.14 * c).clamp(-0.9, 0.9);
            }
            for (bin, dst) in spectrum.magnitudes_db.iter_mut().enumerate() {
                let f = bin_index_to_freq_hz(bin);
                let oct = (f / 1000.0).log2();
                let ripple = (bin as f32 * 0.45 + phase_offset).sin() * 2.2;
                *dst = (-20.0 - 3.0 * oct + ripple).clamp(SPECTRUM_FLOOR_DB, -3.0);
            }
            RealtimeAcousticFrame {
                sequence,
                sample_rate_hz: sr,
                spectrum,
                scope: StereoScopeWindow {
                    left,
                    right,
                    valid_len: SCOPE_SAMPLE_COUNT,
                },
                loudness: LoudnessSnapshot {
                    momentary_lufs: -13.4,
                    short_term_lufs: -14.1,
                    integrated_lufs: -14.3,
                    loudness_range_lu: 5.8,
                    true_peak_l_dbtp: -1.6,
                    true_peak_r_dbtp: -1.9,
                },
            }
        }
        TestExcitationKind::ClippingTransient => {
            for i in 0..SCOPE_SAMPLE_COUNT {
                let s = 1.15 * (TAU * 1000.0 * (i as f32) / sr as f32 + phase_offset).sin();
                left[i] = s;
                right[i] = s * 0.95;
            }
            for (bin, dst) in spectrum.magnitudes_db.iter_mut().enumerate() {
                let f = bin_index_to_freq_hz(bin);
                let dist = (f / 1000.0).log2().abs();
                *dst = (-1.0 - dist * 16.0).max(SPECTRUM_FLOOR_DB);
            }
            RealtimeAcousticFrame {
                sequence,
                sample_rate_hz: sr,
                spectrum,
                scope: StereoScopeWindow {
                    left,
                    right,
                    valid_len: SCOPE_SAMPLE_COUNT,
                },
                loudness: LoudnessSnapshot {
                    momentary_lufs: -6.8,
                    short_term_lufs: -7.5,
                    integrated_lufs: -8.2,
                    loudness_range_lu: 1.9,
                    true_peak_l_dbtp: 1.2,
                    true_peak_r_dbtp: 0.7,
                },
            }
        }
        TestExcitationKind::NanAndInfFault => {
            left.fill(f32::NAN);
            right.fill(f32::INFINITY);
            left[0] = f32::NEG_INFINITY;
            right[1] = f32::NAN;
            spectrum.magnitudes_db.fill(f32::NAN);
            spectrum.magnitudes_db[0] = f32::INFINITY;
            spectrum.magnitudes_db[1] = f32::NEG_INFINITY;
            RealtimeAcousticFrame {
                sequence,
                sample_rate_hz: 0,
                spectrum,
                scope: StereoScopeWindow {
                    left,
                    right,
                    valid_len: SCOPE_SAMPLE_COUNT,
                },
                loudness: LoudnessSnapshot {
                    momentary_lufs: f32::NAN,
                    short_term_lufs: f32::INFINITY,
                    integrated_lufs: f32::NEG_INFINITY,
                    loudness_range_lu: f32::NAN,
                    true_peak_l_dbtp: f32::NAN,
                    true_peak_r_dbtp: f32::INFINITY,
                },
            }
        }
    }
}
