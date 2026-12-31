use std::f64::consts::PI;

use unbound_daw_core::acoustic::SILENCE_DBFS;
use unbound_daw_core::automix::AutoMixTrackRole;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::timebase::{SampleRate, TimebaseError};

use super::{
    DualStemMaskingMeter, MIX_DOCTOR_BAND_CENTERS_HZ, MixDoctorDspAnalyzer, MixDoctorDspConfig,
    StemMaskingAudioRef, analyze_stems_masking, analyze_stereo_mix_doctor,
    compute_band_masking_severity, pan_separation_weight,
};

fn test_sample_rate() -> Result<SampleRate, TimebaseError> {
    SampleRate::new(48_000)
}

fn synth_sine_mono(freq_hz: f64, amplitude: f32, sample_rate_hz: u32, frames: usize) -> Vec<f32> {
    let sr = f64::from(sample_rate_hz);
    let mut out = Vec::with_capacity(frames);
    for idx in 0..frames {
        let phase = 2.0 * PI * freq_hz * (idx as f64) / sr;
        out.push((phase.sin() as f32) * amplitude);
    }
    out
}

#[test]
fn mix_doctor_dsp_zero_alloc_realtime_processing() -> Result<(), TimebaseError> {
    let sr = test_sample_rate()?;
    let left = synth_sine_mono(100.0, 0.4, sr.get(), 512);
    let right = synth_sine_mono(100.0, 0.4, sr.get(), 512);
    let mut analyzer = MixDoctorDspAnalyzer::new(MixDoctorDspConfig::new(sr));
    let mut masking_meter = DualStemMaskingMeter::new(
        sr,
        0.0,
        0.0,
        AutoMixTrackRole::Drums,
        AutoMixTrackRole::Bass,
    );

    let (snap, mask_snap) = assert_no_alloc::assert_no_alloc(|| {
        analyzer.process_block(&left, &right);
        masking_meter.process_block(&left, &right, &left, &right);
        (analyzer.snapshot(), masking_meter.snapshot())
    });

    assert_eq!(snap.spectrum.frame_count, 512);
    assert!(snap.dynamics.rms_dbfs > SILENCE_DBFS);
    assert!(mask_snap.worst_severity > 0.0);
    Ok(())
}

#[test]
fn mix_doctor_dsp_24_band_spectrum_isolates_target_frequencies() -> Result<(), TimebaseError> {
    let sr = test_sample_rate()?;
    let frames = 24_000;
    let sine_80 = synth_sine_mono(80.0, 0.5, sr.get(), frames);
    let snap_80 = analyze_stereo_mix_doctor(&sine_80, &sine_80, sr);
    let mut peak_idx_80 = 0;
    let mut peak_db_80 = SILENCE_DBFS;
    for (idx, &db) in snap_80.spectrum.band_energies_dbfs.iter().enumerate() {
        if db > peak_db_80 {
            peak_db_80 = db;
            peak_idx_80 = idx;
        }
    }
    assert!((MIX_DOCTOR_BAND_CENTERS_HZ[peak_idx_80] - 80.0).abs() < 1.0);
    assert!(peak_db_80 > -15.0);

    let sine_3150 = synth_sine_mono(3_150.0, 0.5, sr.get(), frames);
    let snap_3150 = analyze_stereo_mix_doctor(&sine_3150, &sine_3150, sr);
    let mut peak_idx_3150 = 0;
    let mut peak_db_3150 = SILENCE_DBFS;
    for (idx, &db) in snap_3150.spectrum.band_energies_dbfs.iter().enumerate() {
        if db > peak_db_3150 {
            peak_db_3150 = db;
            peak_idx_3150 = idx;
        }
    }
    assert!((MIX_DOCTOR_BAND_CENTERS_HZ[peak_idx_3150] - 3_150.0).abs() < 1.0);
    Ok(())
}

#[test]
fn mix_doctor_dsp_frequency_masking_pan_separation_reduces_severity() -> Result<(), TimebaseError> {
    let sr = test_sample_rate()?;
    let frames = 24_000;
    let kick = synth_sine_mono(80.0, 0.5, sr.get(), frames);
    let bass = synth_sine_mono(80.0, 0.45, sr.get(), frames);

    let t1 = TrackId::new(1);
    let t2 = TrackId::new(2);

    let centered_report = analyze_stems_masking(
        &[
            StemMaskingAudioRef {
                track_id: t1,
                role: AutoMixTrackRole::Drums,
                pan: 0.0,
                left: &kick,
                right: &kick,
            },
            StemMaskingAudioRef {
                track_id: t2,
                role: AutoMixTrackRole::Bass,
                pan: 0.0,
                left: &bass,
                right: &bass,
            },
        ],
        sr,
        8,
    );

    let panned_report = analyze_stems_masking(
        &[
            StemMaskingAudioRef {
                track_id: t1,
                role: AutoMixTrackRole::Drums,
                pan: -0.8,
                left: &kick,
                right: &kick,
            },
            StemMaskingAudioRef {
                track_id: t2,
                role: AutoMixTrackRole::Bass,
                pan: 0.8,
                left: &bass,
                right: &bass,
            },
        ],
        sr,
        8,
    );

    assert!(!centered_report.collisions.is_empty());
    assert!(centered_report.worst_severity > 0.6);
    assert!(panned_report.worst_severity <= centered_report.worst_severity * 0.45);
    assert!(pan_separation_weight(-0.8, 0.8) <= 0.36);
    Ok(())
}

#[test]
fn mix_doctor_dsp_masking_respects_floor_threshold() {
    let silent_sev = compute_band_masking_severity(
        -55.0,
        -52.0,
        0.0,
        0.0,
        AutoMixTrackRole::Vocal,
        AutoMixTrackRole::Pad,
        1_000.0,
    );
    assert!((silent_sev - 0.0).abs() < 1.0e-12);
}

#[test]
fn mix_doctor_dsp_low_freq_phase_cancellation_detects_inverted_polarity()
-> Result<(), TimebaseError> {
    let sr = test_sample_rate()?;
    let frames = 24_000;
    let left = synth_sine_mono(70.0, 0.5, sr.get(), frames);
    let inverted_right: Vec<f32> = left.iter().map(|&s| -s).collect();

    let in_phase = analyze_stereo_mix_doctor(&left, &left, sr);
    assert!(in_phase.phase.low_freq_correlation > 0.98);
    assert!(!in_phase.phase.has_low_freq_phase_cancellation);
    assert!(in_phase.phase.low_freq_mono_loss_db < 0.2);

    let out_of_phase = analyze_stereo_mix_doctor(&left, &inverted_right, sr);
    assert!(out_of_phase.phase.low_freq_correlation < -0.98);
    assert!(out_of_phase.phase.has_low_freq_phase_cancellation);
    assert!(out_of_phase.phase.low_freq_mono_loss_db > 20.0);
    assert!(out_of_phase.phase.low_freq_negative_frame_ratio > 0.9);
    Ok(())
}

#[test]
fn mix_doctor_dsp_dynamics_crest_factor_and_true_peak() -> Result<(), TimebaseError> {
    let sr = test_sample_rate()?;
    let frames = 24_000;
    let sine = synth_sine_mono(1_000.0, 0.5, sr.get(), frames);
    let sine_snap = analyze_stereo_mix_doctor(&sine, &sine, sr);
    assert!((sine_snap.dynamics.crest_factor_db - 3.01).abs() < 0.15);

    let mut impulse = vec![0.0_f32; frames];
    for idx in (0..frames).step_by(2400) {
        impulse[idx] = 0.9;
    }
    let impulse_snap = analyze_stereo_mix_doctor(&impulse, &impulse, sr);
    assert!(impulse_snap.dynamics.crest_factor_db > 15.0);

    let mut isp = vec![0.0_f32; 4096];
    for (idx, slot) in isp.iter_mut().enumerate() {
        *slot = match idx % 4 {
            0 | 1 => 0.95,
            _ => -0.95,
        };
    }
    let isp_snap = analyze_stereo_mix_doctor(&isp, &isp, sr);
    assert!(isp_snap.dynamics.true_peak_dbtp > isp_snap.dynamics.sample_peak_dbfs + 0.5);
    Ok(())
}

#[test]
fn mix_doctor_dsp_lufs_k_weighting_calibration() -> Result<(), TimebaseError> {
    let sr = test_sample_rate()?;
    let frames = 48_000;
    let amp_minus_20_db = 0.1_f32;
    let sine = synth_sine_mono(1_000.0, amp_minus_20_db, sr.get(), frames);
    let snap = analyze_stereo_mix_doctor(&sine, &sine, sr);
    assert!(
        (snap.dynamics.integrated_lufs - (-20.0)).abs() < 2.0,
        "expected integrated LUFS near -20.0, got {}",
        snap.dynamics.integrated_lufs
    );
    assert!(snap.dynamics.max_short_term_lufs >= snap.dynamics.integrated_lufs - 0.1);
    Ok(())
}

#[test]
fn mix_doctor_dsp_harshness_2_to_5khz_distinguishes_harsh_from_warm() -> Result<(), TimebaseError> {
    let sr = test_sample_rate()?;
    let frames = 24_000;
    let harsh = synth_sine_mono(3_150.0, 0.4, sr.get(), frames);
    let warm = synth_sine_mono(200.0, 0.4, sr.get(), frames);

    let harsh_snap = analyze_stereo_mix_doctor(&harsh, &harsh, sr);
    assert!(harsh_snap.harshness.is_harsh);
    assert!(harsh_snap.harshness.harshness_score > 0.5);
    assert!((2_000.0..=5_000.0).contains(&harsh_snap.harshness.peak_harsh_hz));

    let warm_snap = analyze_stereo_mix_doctor(&warm, &warm, sr);
    assert!(!warm_snap.harshness.is_harsh);
    assert!(warm_snap.harshness.harshness_score < 0.05);
    Ok(())
}

#[test]
fn mix_doctor_dsp_deterministic_and_nan_safe() -> Result<(), TimebaseError> {
    let sr = test_sample_rate()?;
    let mut left = synth_sine_mono(440.0, 0.3, sr.get(), 4096);
    let mut right = synth_sine_mono(440.0, 0.3, sr.get(), 4096);
    left[10] = f32::NAN;
    right[20] = f32::INFINITY;

    let first = analyze_stereo_mix_doctor(&left, &right, sr);
    let second = analyze_stereo_mix_doctor(&left, &right, sr);
    assert_eq!(first, second);
    assert!(first.dynamics.integrated_lufs.is_finite());
    assert!(first.phase.low_freq_correlation.is_finite());
    assert!(first.harshness.harshness_score.is_finite());

    let silent = analyze_stereo_mix_doctor(&[], &[], sr);
    assert_eq!(silent.spectrum.frame_count, 0);
    assert!((silent.dynamics.integrated_lufs - SILENCE_DBFS).abs() < 1.0e-9);
    Ok(())
}
