use unbound_daw_dsp::SILENCE_DBFS;

use crate::snapshot::MAX_METER_TRACKS;

pub const MAX_FFT_SIZE: usize = 2048;
pub const MAX_FFT_BINS: usize = MAX_FFT_SIZE / 2 + 1;
pub const LOG_BANDS_31: usize = 31;
pub const LOG_BANDS_64: usize = 64;
pub const DEFAULT_LOG_MIN_HZ: f64 = 20.0;
pub const DEFAULT_LOG_MAX_HZ: f64 = 20_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackGainReductionSnapshot {
    pub track_id: u64,
    pub gain_reduction_db: f32,
    pub peak_hold_db: f32,
    pub active: bool,
}

impl TrackGainReductionSnapshot {
    pub const fn empty() -> Self {
        Self {
            track_id: 0,
            gain_reduction_db: 0.0,
            peak_hold_db: 0.0,
            active: false,
        }
    }
}

impl Default for TrackGainReductionSnapshot {
    fn default() -> Self {
        Self::empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessSnapshot {
    pub momentary_lufs: f64,
    pub short_term_lufs: f64,
    pub integrated_lufs: f64,
    pub integrated_gated: bool,
    pub true_peak_dbtp: f64,
    pub true_peak_hold_dbtp: f64,
}

impl LoudnessSnapshot {
    pub const fn silent() -> Self {
        Self {
            momentary_lufs: SILENCE_DBFS,
            short_term_lufs: SILENCE_DBFS,
            integrated_lufs: SILENCE_DBFS,
            integrated_gated: true,
            true_peak_dbtp: SILENCE_DBFS,
            true_peak_hold_dbtp: SILENCE_DBFS,
        }
    }
}

impl Default for LoudnessSnapshot {
    fn default() -> Self {
        Self::silent()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TelemetryFftSnapshot {
    pub sample_rate_hz: u32,
    pub fft_size: usize,
    pub bin_count: usize,
    pub spectrum_dbfs: [f32; MAX_FFT_BINS],
    pub spectrum_peak_hold_dbfs: [f32; MAX_FFT_BINS],
    pub phase_correlation: f32,
    pub loudness: LoudnessSnapshot,
    pub track_gr_count: u8,
    pub track_gain_reductions: [TrackGainReductionSnapshot; MAX_METER_TRACKS],
    pub total_frames_processed: u64,
    pub dropped_raw_tap_frames: u64,
    pub sequence: u64,
}

impl TelemetryFftSnapshot {
    pub const fn initial(sample_rate_hz: u32, fft_size: usize) -> Self {
        let clamped_fft = if fft_size > MAX_FFT_SIZE {
            MAX_FFT_SIZE
        } else if fft_size < 2 {
            2
        } else {
            fft_size
        };
        let bin_count = clamped_fft / 2 + 1;
        Self {
            sample_rate_hz,
            fft_size: clamped_fft,
            bin_count,
            spectrum_dbfs: [SILENCE_DBFS as f32; MAX_FFT_BINS],
            spectrum_peak_hold_dbfs: [SILENCE_DBFS as f32; MAX_FFT_BINS],
            phase_correlation: 0.0,
            loudness: LoudnessSnapshot::silent(),
            track_gr_count: 0,
            track_gain_reductions: [TrackGainReductionSnapshot::empty(); MAX_METER_TRACKS],
            total_frames_processed: 0,
            dropped_raw_tap_frames: 0,
            sequence: 0,
        }
    }

    pub fn active_spectrum_dbfs(&self) -> &[f32] {
        &self.spectrum_dbfs[..self.bin_count.min(MAX_FFT_BINS)]
    }

    pub fn active_spectrum_peak_hold_dbfs(&self) -> &[f32] {
        &self.spectrum_peak_hold_dbfs[..self.bin_count.min(MAX_FFT_BINS)]
    }

    pub fn active_track_gain_reductions(&self) -> &[TrackGainReductionSnapshot] {
        let count = usize::from(self.track_gr_count).min(MAX_METER_TRACKS);
        &self.track_gain_reductions[..count]
    }

    pub fn track_gain_reduction(&self, track_id: u64) -> Option<TrackGainReductionSnapshot> {
        self.active_track_gain_reductions()
            .iter()
            .copied()
            .find(|entry| entry.active && entry.track_id == track_id)
    }

    pub fn bin_frequency_hz(&self, bin_index: usize) -> f64 {
        if self.fft_size == 0 {
            return 0.0;
        }
        (bin_index as f64) * f64::from(self.sample_rate_hz) / (self.fft_size as f64)
    }

    pub fn peak_bin_and_frequency_hz(&self) -> (usize, f64, f32) {
        let bins = self.active_spectrum_dbfs();
        if bins.len() <= 1 {
            let db = bins.first().copied().unwrap_or(SILENCE_DBFS as f32);
            return (0, 0.0, db);
        }
        let mut best_bin = 1_usize;
        let mut best_db = bins[1];
        for (idx, &db) in bins.iter().enumerate().skip(2) {
            if db > best_db {
                best_db = db;
                best_bin = idx;
            }
        }
        (best_bin, self.bin_frequency_hz(best_bin), best_db)
    }

    pub fn compress_log_bands<const N: usize>(&self, min_hz: f64, max_hz: f64) -> [f32; N] {
        compress_bins_logarithmic::<N>(
            self.active_spectrum_dbfs(),
            self.sample_rate_hz,
            self.fft_size,
            min_hz,
            max_hz,
        )
    }

    pub fn compress_log_bands_31(&self) -> [f32; LOG_BANDS_31] {
        self.compress_log_bands::<LOG_BANDS_31>(DEFAULT_LOG_MIN_HZ, DEFAULT_LOG_MAX_HZ)
    }

    pub fn compress_log_bands_64(&self) -> [f32; LOG_BANDS_64] {
        self.compress_log_bands::<LOG_BANDS_64>(DEFAULT_LOG_MIN_HZ, DEFAULT_LOG_MAX_HZ)
    }

    pub fn compress_peak_hold_log_bands<const N: usize>(
        &self,
        min_hz: f64,
        max_hz: f64,
    ) -> [f32; N] {
        compress_bins_logarithmic::<N>(
            self.active_spectrum_peak_hold_dbfs(),
            self.sample_rate_hz,
            self.fft_size,
            min_hz,
            max_hz,
        )
    }
}

fn compress_bins_logarithmic<const N: usize>(
    bins: &[f32],
    sample_rate_hz: u32,
    fft_size: usize,
    min_hz: f64,
    max_hz: f64,
) -> [f32; N] {
    let floor = SILENCE_DBFS as f32;
    let mut bands = [floor; N];
    if N == 0 || bins.len() <= 1 || sample_rate_hz == 0 || fft_size == 0 {
        return bands;
    }

    let nyquist = f64::from(sample_rate_hz) * 0.5;
    let f_min = if min_hz.is_finite() && min_hz > 1.0 {
        min_hz.min(nyquist * 0.9)
    } else {
        DEFAULT_LOG_MIN_HZ.min(nyquist * 0.9)
    };
    let f_max = if max_hz.is_finite() && max_hz > f_min {
        max_hz.min(nyquist)
    } else {
        nyquist
    };
    let ratio = f_max / f_min;
    let bin_hz = f64::from(sample_rate_hz) / (fft_size as f64);
    let max_bin = bins.len() - 1;

    for (band_idx, slot) in bands.iter_mut().enumerate() {
        let t0 = (band_idx as f64) / (N as f64);
        let t1 = ((band_idx + 1) as f64) / (N as f64);
        let f_lo = f_min * ratio.powf(t0);
        let f_hi = f_min * ratio.powf(t1);
        let lo_bin = ((f_lo / bin_hz).floor() as usize).clamp(1, max_bin);
        let hi_bin = ((f_hi / bin_hz).ceil() as usize).clamp(lo_bin, max_bin);

        let mut band_max = floor;
        for &val in &bins[lo_bin..=hi_bin] {
            if val.is_finite() && val > band_max {
                band_max = val;
            }
        }
        *slot = band_max;
    }

    bands
}
