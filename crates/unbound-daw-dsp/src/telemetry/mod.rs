mod features;
mod filters;
mod stem;

pub use unbound_daw_core::acoustic::*;
pub use unbound_daw_core::freeze::StemTelemetryReport;
use unbound_daw_core::timebase::SampleRate;

use features::{compute_bs1770_4_integrated_lufs, extract_extended_acoustic_features};
use filters::TruePeakDetector;
pub use filters::{KWeightingFilter, SixBandCrossover, ThreeBandCrossover};
pub use stem::{
    STEM_CPU_BASE_WEIGHT, STEM_CPU_SAVING_RATIO_MAX, STEM_FREEZE_RECOMMEND_MIN_NODES,
    STEM_FREEZE_RECOMMEND_MIN_SAVING_RATIO, analyze_project_stems, analyze_track_stem,
    count_active_dsp_nodes, estimate_track_cpu_saving_ratio, node_kind_cpu_weight,
    recommend_track_freeze, render_and_analyze_project_stems, sort_stem_freeze_recommendations,
};

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return SILENCE_DBFS;
    }
    let db = 20.0 * amplitude.log10();
    db.max(SILENCE_DBFS)
}

pub fn analyze_interleaved_stereo(samples: &[f32], sample_rate: SampleRate) -> AcousticReport {
    analyze_interleaved_stereo_detailed(samples, sample_rate).core
}

pub fn analyze_interleaved_stereo_detailed(
    samples: &[f32],
    sample_rate: SampleRate,
) -> DetailedAcousticReport {
    let frame_count = samples.len() / 2;
    let mut left = Vec::with_capacity(frame_count);
    let mut right = Vec::with_capacity(frame_count);
    for &[l, r] in samples.as_chunks::<2>().0 {
        left.push(l);
        right.push(r);
    }
    analyze_stereo_slices_detailed(&left, &right, sample_rate)
}

pub fn analyze_stereo_slices(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> AcousticReport {
    analyze_stereo_slices_detailed(left, right, sample_rate).core
}

pub fn analyze_stereo_slices_detailed(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> DetailedAcousticReport {
    let frame_count = left.len().min(right.len());
    if frame_count == 0 {
        return DetailedAcousticReport {
            core: AcousticReport {
                frame_count: 0,
                peak_abs: 0.0,
                peak_dbfs: SILENCE_DBFS,
                rms_abs: 0.0,
                rms_dbfs: SILENCE_DBFS,
                dc_offset_l: 0.0,
                dc_offset_r: 0.0,
                clip_sample_count: 0,
                nan_inf_count: 0,
                band_energies: BandEnergies {
                    low_dbfs: SILENCE_DBFS,
                    mid_dbfs: SILENCE_DBFS,
                    high_dbfs: SILENCE_DBFS,
                },
                approx_lufs: SILENCE_DBFS,
                max_step_delta: 0.0,
            },
            sample_rate_hz: sample_rate.get(),
            integrated_lufs: SILENCE_DBFS,
            lufs_gated: false,
            true_peak_abs: 0.0,
            true_peak_dbtp: SILENCE_DBFS,
            clip_ratio: 0.0,
            spectral_bands: SpectralBandProfile::silence(),
            acoustic_features: None,
        };
    }

    let mut peak_abs = 0.0_f64;
    let mut true_peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sum_l = 0.0_f64;
    let mut sum_r = 0.0_f64;
    let mut finite_l = 0_u64;
    let mut finite_r = 0_u64;
    let mut clip_sample_count = 0_u64;
    let mut nan_inf_count = 0_u64;
    let mut max_step_delta = 0.0_f64;

    let mut prev_l: Option<f64> = None;
    let mut prev_r: Option<f64> = None;

    let mut crossover = ThreeBandCrossover::new(sample_rate);
    let mut low_sq = 0.0_f64;
    let mut mid_sq = 0.0_f64;
    let mut high_sq = 0.0_f64;

    let mut six_band = SixBandCrossover::new(sample_rate);
    let mut six_sq = [0.0_f64; 6];

    let mut kw_l = KWeightingFilter::new(sample_rate);
    let mut kw_r = KWeightingFilter::new(sample_rate);
    let mut kw_prefix = Vec::with_capacity(frame_count + 1);
    kw_prefix.push(0.0_f64);

    let mut mono_signal = Vec::with_capacity(frame_count);
    let mut true_peak = TruePeakDetector::new();

    for i in 0..frame_count {
        let raw_l = f64::from(left[i]);
        let raw_r = f64::from(right[i]);

        let clean_l = if raw_l.is_finite() {
            let abs_l = raw_l.abs();
            if abs_l > peak_abs {
                peak_abs = abs_l;
            }
            if abs_l >= 1.0 {
                clip_sample_count += 1;
            }
            sum_sq += raw_l * raw_l;
            sum_l += raw_l;
            finite_l += 1;
            if let Some(prev) = prev_l {
                let delta = (raw_l - prev).abs();
                if delta > max_step_delta {
                    max_step_delta = delta;
                }
            }
            prev_l = Some(raw_l);
            raw_l
        } else {
            nan_inf_count += 1;
            prev_l = None;
            0.0
        };

        let clean_r = if raw_r.is_finite() {
            let abs_r = raw_r.abs();
            if abs_r > peak_abs {
                peak_abs = abs_r;
            }
            if abs_r >= 1.0 {
                clip_sample_count += 1;
            }
            sum_sq += raw_r * raw_r;
            sum_r += raw_r;
            finite_r += 1;
            if let Some(prev) = prev_r {
                let delta = (raw_r - prev).abs();
                if delta > max_step_delta {
                    max_step_delta = delta;
                }
            }
            prev_r = Some(raw_r);
            raw_r
        } else {
            nan_inf_count += 1;
            prev_r = None;
            0.0
        };

        let tp = true_peak.process_frame(clean_l, clean_r);
        if tp > true_peak_abs {
            true_peak_abs = tp;
        }

        let mono = 0.5 * (clean_l + clean_r);
        mono_signal.push(mono);

        let (low, mid, high) = crossover.process_mono(mono);
        low_sq += low * low;
        mid_sq += mid * mid;
        high_sq += high * high;

        let bands6 = six_band.process_mono(mono);
        for (acc, b) in six_sq.iter_mut().zip(bands6.iter()) {
            *acc += b * b;
        }

        let filtered_l = kw_l.process(clean_l);
        let filtered_r = kw_r.process(clean_r);
        let frame_kw_energy = filtered_l * filtered_l + filtered_r * filtered_r;
        let last_acc = kw_prefix[kw_prefix.len() - 1];
        kw_prefix.push(last_acc + frame_kw_energy);
    }

    let finite_samples = finite_l + finite_r;
    let rms_abs = if finite_samples > 0 {
        (sum_sq / (finite_samples as f64)).sqrt()
    } else {
        0.0
    };
    let dc_offset_l = if finite_l > 0 {
        sum_l / (finite_l as f64)
    } else {
        0.0
    };
    let dc_offset_r = if finite_r > 0 {
        sum_r / (finite_r as f64)
    } else {
        0.0
    };
    let clip_ratio = if finite_samples > 0 {
        (clip_sample_count as f64) / (finite_samples as f64)
    } else {
        0.0
    };

    let frames_f64 = frame_count as f64;
    let low_rms = (low_sq / frames_f64).sqrt();
    let mid_rms = (mid_sq / frames_f64).sqrt();
    let high_rms = (high_sq / frames_f64).sqrt();

    let spectral_bands = SpectralBandProfile {
        sub_bass_dbfs: linear_to_dbfs((six_sq[0] / frames_f64).sqrt()),
        bass_dbfs: linear_to_dbfs((six_sq[1] / frames_f64).sqrt()),
        low_mid_dbfs: linear_to_dbfs((six_sq[2] / frames_f64).sqrt()),
        high_mid_dbfs: linear_to_dbfs((six_sq[3] / frames_f64).sqrt()),
        presence_dbfs: linear_to_dbfs((six_sq[4] / frames_f64).sqrt()),
        brilliance_dbfs: linear_to_dbfs((six_sq[5] / frames_f64).sqrt()),
    };

    let (integrated_lufs, lufs_gated) =
        compute_bs1770_4_integrated_lufs(&kw_prefix, frame_count, sample_rate);
    let features = extract_extended_acoustic_features(&mono_signal, sample_rate, peak_abs, rms_abs);

    DetailedAcousticReport {
        core: AcousticReport {
            frame_count,
            peak_abs,
            peak_dbfs: linear_to_dbfs(peak_abs),
            rms_abs,
            rms_dbfs: linear_to_dbfs(rms_abs),
            dc_offset_l,
            dc_offset_r,
            clip_sample_count,
            nan_inf_count,
            band_energies: BandEnergies {
                low_dbfs: linear_to_dbfs(low_rms),
                mid_dbfs: linear_to_dbfs(mid_rms),
                high_dbfs: linear_to_dbfs(high_rms),
            },
            approx_lufs: integrated_lufs,
            max_step_delta,
        },
        sample_rate_hz: sample_rate.get(),
        integrated_lufs,
        lufs_gated,
        true_peak_abs,
        true_peak_dbtp: linear_to_dbfs(true_peak_abs),
        clip_ratio,
        spectral_bands,
        acoustic_features: Some(features),
    }
}
