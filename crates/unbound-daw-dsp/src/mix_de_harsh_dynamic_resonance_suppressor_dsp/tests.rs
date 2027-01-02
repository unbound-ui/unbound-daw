use super::*;

fn synth_sine(freq_hz: f64, sample_rate: f64, index: usize, amp: f64) -> f32 {
    let phase = TWO_PI * freq_hz * (index as f64) / sample_rate;
    (sin_f64(phase) * amp) as f32
}

fn synth_harsh_tone(
    sample_rate: f64,
    len: usize,
    base_freq: f64,
    harsh_freq: f64,
    harsh_amp: f64,
    out_l: &mut [f32],
    out_r: &mut [f32],
) {
    let mut i = 0;
    while i < len {
        let base = synth_sine(base_freq, sample_rate, i, 0.08);
        let harsh = synth_sine(harsh_freq, sample_rate, i, harsh_amp);
        let sample = base + harsh;
        out_l[i] = sample;
        out_r[i] = sample;
        i += 1;
    }
}

fn measure_rms_db(samples: &[f32]) -> f32 {
    let (rms_db, _) = compute_energy_summary_db(samples);
    rms_db
}

fn goertzel_mag_db(samples: &[f32], sample_rate: f64, target_freq: f64) -> f64 {
    if samples.is_empty() {
        return MIN_DB_FLOOR;
    }
    let w = TWO_PI * target_freq / sample_rate;
    let coeff = 2.0 * cos_f64(w);
    let mut s1 = 0.0f64;
    let mut s2 = 0.0f64;
    let mut i = 0;
    while i < samples.len() {
        let s0 = (samples[i] as f64) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
        i += 1;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    let norm = sqrt_f64(if power > 0.0 { power } else { 0.0 }) / (samples.len() as f64 * 0.5);
    linear_to_db_f64(norm)
}

#[test]
fn test_error_messages_are_non_empty_chinese() {
    let errors = [
        ResonanceSuppressorError::InvalidSampleRate,
        ResonanceSuppressorError::InvalidBlockSize,
        ResonanceSuppressorError::InvalidBandCount,
        ResonanceSuppressorError::InvalidFrequencyRange,
        ResonanceSuppressorError::InvalidThreshold,
        ResonanceSuppressorError::InvalidDepth,
        ResonanceSuppressorError::InvalidQFactor,
        ResonanceSuppressorError::InvalidAttackRelease,
        ResonanceSuppressorError::InvalidSensitivity,
        ResonanceSuppressorError::InvalidSoftKnee,
        ResonanceSuppressorError::InvalidMix,
        ResonanceSuppressorError::InvalidOutputTrim,
        ResonanceSuppressorError::InvalidSmoothing,
        ResonanceSuppressorError::InvalidSpectralTilt,
        ResonanceSuppressorError::InvalidHysteresis,
        ResonanceSuppressorError::InvalidBandIndex,
        ResonanceSuppressorError::InvalidPresetId,
        ResonanceSuppressorError::BufferLengthMismatch,
        ResonanceSuppressorError::NonFiniteInput,
        ResonanceSuppressorError::InvalidPinnedFrequency,
        ResonanceSuppressorError::InvalidSharpness,
        ResonanceSuppressorError::InvalidChannelCount,
    ];
    for err in errors {
        let msg = err.as_str();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| c as u32 > 0x4E00));
    }
}

#[test]
fn test_config_validation_rejects_invalid_params() {
    assert_eq!(
        SuppressorConfig::new(4_000.0),
        Err(ResonanceSuppressorError::InvalidSampleRate)
    );
    assert_eq!(
        SuppressorConfig::new(f64::NAN),
        Err(ResonanceSuppressorError::InvalidSampleRate)
    );
    assert_eq!(
        SuppressorConfig::new(48_000.0)
            .ok()
            .map(|c| c.with_max_bands(0).validate()),
        Some(Err(ResonanceSuppressorError::InvalidBandCount))
    );
    assert_eq!(
        SuppressorConfig::new(48_000.0)
            .ok()
            .map(|c| c.with_max_bands(MAX_NOTCH_BANDS + 1).validate()),
        Some(Err(ResonanceSuppressorError::InvalidBandCount))
    );
    assert_eq!(
        SuppressorConfig::new(48_000.0)
            .ok()
            .map(|c| c.with_freq_range(5_000.0, 2_000.0).validate()),
        Some(Err(ResonanceSuppressorError::InvalidFrequencyRange))
    );
    assert_eq!(
        SuppressorConfig::new(16_000.0)
            .ok()
            .map(|c| c.with_freq_range(500.0, 10_000.0).validate()),
        Some(Err(ResonanceSuppressorError::InvalidFrequencyRange))
    );
    assert_eq!(
        SuppressorConfig::new(48_000.0)
            .ok()
            .map(|c| c.with_threshold_db(5.0).validate()),
        Some(Err(ResonanceSuppressorError::InvalidThreshold))
    );
    assert_eq!(
        SuppressorConfig::new(48_000.0)
            .ok()
            .map(|c| c.with_max_depth_db(40.0).validate()),
        Some(Err(ResonanceSuppressorError::InvalidDepth))
    );
    assert_eq!(
        SuppressorConfig::new(48_000.0)
            .ok()
            .map(|c| c.with_q_range(12.0, 4.0).validate()),
        Some(Err(ResonanceSuppressorError::InvalidQFactor))
    );
    assert_eq!(
        SuppressorConfig::new(48_000.0)
            .ok()
            .map(|c| c.with_wet_mix(1.5).validate()),
        Some(Err(ResonanceSuppressorError::InvalidMix))
    );
}

#[test]
fn test_presets_all_valid_across_sample_rates() {
    let rates = [16_000.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0];
    let mut idx = 0usize;
    while idx < 6 {
        let preset_res = SuppressorPreset::from_index(idx);
        assert!(preset_res.is_ok());
        if let Ok(preset) = preset_res {
            assert!(!preset.display_name().is_empty());
            for &sr in &rates {
                let engine_res = DynamicResonanceSuppressor::from_preset(sr, preset);
                assert!(engine_res.is_ok());
            }
        }
        idx += 1;
    }
    assert_eq!(
        SuppressorPreset::from_index(9),
        Err(ResonanceSuppressorError::InvalidPresetId)
    );
}

#[test]
fn test_math_helpers_accuracy() {
    assert!(abs_f64(sqrt_f64(4.0) - 2.0) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(1.5)) - 1.5) < 1.0e-10);
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(HALF_PI) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(cos_f64(PI) + 1.0) < 1.0e-10);
    assert!(abs_f64(db_to_linear_f64(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(db_to_linear_f64(-6.0205999) - 0.5) < 1.0e-4);
    assert!(abs_f64(linear_to_db_f64(1.0)) < 1.0e-10);
    assert!(abs_f64(linear_to_db_f64(0.1) + 20.0) < 1.0e-5);
}

#[test]
fn test_biquad_peaking_eq_and_notch_stability() {
    let sr = 48_000.0;
    let peak = BiquadCoeffs::peaking_eq(sr, 3_500.0, 10.0, -12.0);
    assert!(peak.is_stable());
    let mag_at_center = peak.magnitude_response_db(sr, 3_500.0);
    let mag_far = peak.magnitude_response_db(sr, 300.0);
    assert!(mag_at_center < -11.0 && mag_at_center > -13.0);
    assert!(abs_f64(mag_far) < 0.2);

    let notch = BiquadCoeffs::notch(sr, 4_200.0, 12.0, 1.0);
    assert!(notch.is_stable());
    assert!(notch.magnitude_response_db(sr, 4_200.0) < -30.0);
    assert!(abs_f64(notch.magnitude_response_db(sr, 250.0)) < 0.2);

    let bp = BiquadCoeffs::bandpass_constant_peak(sr, 2_800.0, 8.0);
    assert!(bp.is_stable());
    assert!(abs_f64(bp.magnitude_response_db(sr, 2_800.0)) < 0.2);
    assert!(bp.magnitude_response_db(sr, 400.0) < -15.0);
}

#[test]
fn test_dynamic_suppression_attenuates_narrowband_resonance() {
    let sr = 48_000.0;
    let cfg_res = SuppressorConfig::new(sr);
    assert!(cfg_res.is_ok());
    let cfg = match cfg_res {
        Ok(c) => c
            .with_threshold_db(-30.0)
            .with_max_depth_db(18.0)
            .with_max_bands(6)
            .with_freq_range(1_200.0, 12_000.0),
        Err(_) => return,
    };
    let mut dsp = match DynamicResonanceSuppressor::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let len = 4_096;
    let mut buf_l = [0.0f32; 4_096];
    let mut buf_r = [0.0f32; 4_096];
    synth_harsh_tone(sr, len, 400.0, 3_600.0, 0.5, &mut buf_l, &mut buf_r);
    let in_harsh_db = goertzel_mag_db(&buf_l[2_048..], sr, 3_600.0);
    let in_base_db = goertzel_mag_db(&buf_l[2_048..], sr, 400.0);

    let proc_res = dsp.process_stereo_block(&mut buf_l, &mut buf_r);
    assert!(proc_res.is_ok());

    let out_harsh_db = goertzel_mag_db(&buf_l[2_048..], sr, 3_600.0);
    let out_base_db = goertzel_mag_db(&buf_l[2_048..], sr, 400.0);

    assert!(dsp.active_bands() >= 1);
    assert!(dsp.max_current_reduction_db() > 1.5);
    assert!(out_harsh_db < in_harsh_db - 2.0);
    assert!(abs_f64(out_base_db - in_base_db) < 1.5);

    let tele = dsp.telemetry();
    assert_eq!(tele.total_frames_processed, len as u64);
    assert!(tele.active_band_count >= 1);
    assert!(tele.peak_resonance_freq_hz > 2_500.0 && tele.peak_resonance_freq_hz < 5_000.0);
}

#[test]
fn test_delta_and_bypass_listen_modes() {
    let sr = 48_000.0;
    let mut dsp = match DynamicResonanceSuppressor::from_preset(sr, SuppressorPreset::VocalDeHarsh)
    {
        Ok(d) => d,
        Err(_) => return,
    };
    let pin_res = dsp.pin_band(0, 3_200.0, 10.0, 9.0);
    assert!(pin_res.is_ok());

    let len = 512;
    let mut dry_l = [0.0f32; 512];
    let mut dry_r = [0.0f32; 512];
    synth_harsh_tone(sr, len, 300.0, 3_200.0, 0.4, &mut dry_l, &mut dry_r);

    let mut byp_l = dry_l;
    let mut byp_r = dry_r;
    dsp.set_listen_mode(ListenMode::Bypass);
    assert!(dsp.process_stereo_block(&mut byp_l, &mut byp_r).is_ok());
    let mut max_diff = 0.0f32;
    let mut i = 0;
    while i < len {
        let d = (byp_l[i] - dry_l[i]).abs();
        if d > max_diff {
            max_diff = d;
        }
        i += 1;
    }
    assert!(max_diff < 1.0e-5);

    dsp.reset();
    let _ = dsp.pin_band(0, 3_200.0, 10.0, 9.0);
    let mut proc_l = dry_l;
    let mut proc_r = dry_r;
    dsp.set_listen_mode(ListenMode::Processed);
    assert!(dsp.process_stereo_block(&mut proc_l, &mut proc_r).is_ok());

    dsp.reset();
    let _ = dsp.pin_band(0, 3_200.0, 10.0, 9.0);
    let mut delta_l = dry_l;
    let mut delta_r = dry_r;
    dsp.set_listen_mode(ListenMode::Delta);
    assert!(dsp.process_stereo_block(&mut delta_l, &mut delta_r).is_ok());

    let delta_rms = measure_rms_db(&delta_l[128..]);
    assert!(delta_rms > -40.0);
    let mut err_max = 0.0f32;
    let mut j = 0;
    while j < len {
        let reconstructed = proc_l[j] + delta_l[j];
        let e = (reconstructed - dry_l[j]).abs();
        if e > err_max {
            err_max = e;
        }
        j += 1;
    }
    assert!(err_max < 1.0e-4);
}

#[test]
fn test_stereo_modes_mid_only_and_side_only() {
    let sr = 48_000.0;
    let cfg = match SuppressorConfig::new(sr) {
        Ok(c) => c.with_stereo_mode(StereoMode::MidOnly),
        Err(_) => return,
    };
    let mut mid_dsp = match DynamicResonanceSuppressor::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(mid_dsp.pin_band(0, 4_000.0, 8.0, 8.0).is_ok());

    let mut side_l = [0.0f32; 512];
    let mut side_r = [0.0f32; 512];
    let mut i = 0;
    while i < 512 {
        let s = synth_sine(4_000.0, sr, i, 0.3);
        side_l[i] = s;
        side_r[i] = -s;
        i += 1;
    }
    let orig_l = side_l;
    assert!(
        mid_dsp
            .process_stereo_block(&mut side_l, &mut side_r)
            .is_ok()
    );
    let mut diff = 0.0f32;
    let mut k = 0;
    while k < 512 {
        let d = (side_l[k] - orig_l[k]).abs();
        if d > diff {
            diff = d;
        }
        k += 1;
    }
    assert!(diff < 1.0e-4);

    let cfg_s = match SuppressorConfig::new(sr) {
        Ok(c) => c.with_stereo_mode(StereoMode::SideOnly),
        Err(_) => return,
    };
    let mut side_dsp = match DynamicResonanceSuppressor::new(cfg_s) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(side_dsp.pin_band(0, 4_000.0, 8.0, 8.0).is_ok());
    let mut mid_l = [0.0f32; 512];
    let mut mid_r = [0.0f32; 512];
    let mut m = 0;
    while m < 512 {
        let s = synth_sine(4_000.0, sr, m, 0.3);
        mid_l[m] = s;
        mid_r[m] = s;
        m += 1;
    }
    let orig_m = mid_l;
    assert!(
        side_dsp
            .process_stereo_block(&mut mid_l, &mut mid_r)
            .is_ok()
    );
    let mut diff_m = 0.0f32;
    let mut n = 0;
    while n < 512 {
        let d = (mid_l[n] - orig_m[n]).abs();
        if d > diff_m {
            diff_m = d;
        }
        n += 1;
    }
    assert!(diff_m < 1.0e-4);
}

#[test]
fn test_pin_unpin_and_response_curve() {
    let sr = 48_000.0;
    let mut dsp = match DynamicResonanceSuppressor::from_preset(sr, SuppressorPreset::MasterPolish)
    {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(dsp.pin_band(0, 3_000.0, 10.0, 6.0).is_ok());
    assert!(dsp.pin_band(0, 50.0, 10.0, 6.0).is_err());
    assert!(dsp.pin_band(15, 3_000.0, 10.0, 6.0).is_err());

    let mut i = 0;
    while i < 2_048 {
        let _ = dsp.process_sample(0.0, 0.0);
        i += 1;
    }
    let freqs = [200.0, 3_000.0, 10_000.0];
    let mut curve = [0.0f64; 3];
    assert!(dsp.sample_response_curve(&freqs, &mut curve).is_ok());
    assert!(curve[1] < -2.0);
    assert!(abs_f64(curve[0]) < 0.5);

    assert_eq!(
        dsp.sample_response_curve(&freqs, &mut curve[..2]),
        Err(ResonanceSuppressorError::BufferLengthMismatch)
    );
    assert!(dsp.unpin_band(0).is_ok());
}

#[test]
fn test_interleaved_and_mono_buffers_plus_nan_guard() {
    let sr = 48_000.0;
    let mut dsp = match DynamicResonanceSuppressor::from_preset(sr, SuppressorPreset::SynthLead) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut odd = [0.0f32; 3];
    assert_eq!(
        dsp.process_interleaved_stereo(&mut odd),
        Err(ResonanceSuppressorError::InvalidChannelCount)
    );
    let mut interleaved = [0.1f32, -0.1f32, f32::NAN, f32::INFINITY, 0.2f32, -0.2f32];
    assert!(dsp.process_interleaved_stereo(&mut interleaved).is_ok());
    for &s in &interleaved {
        assert!(s.is_finite());
    }

    let mut mono = [0.2f32; 128];
    assert!(dsp.process_mono_block(&mut mono).is_ok());
    for &s in &mono {
        assert!(s.is_finite());
    }

    let mut l = [0.0f32; 4];
    let mut r = [0.0f32; 5];
    assert_eq!(
        dsp.process_stereo_block(&mut l, &mut r),
        Err(ResonanceSuppressorError::BufferLengthMismatch)
    );
}

#[test]
fn test_filter_topologies_and_tracking_modes() {
    let topologies = [
        FilterTopology::PeakingNotch,
        FilterTopology::PureNotch,
        FilterTopology::DynamicBell,
    ];
    let modes = [
        TrackingMode::Adaptive,
        TrackingMode::HarmonicLock,
        TrackingMode::Stationary,
    ];
    let mut buf_l = [0.0f32; 1_024];
    let mut buf_r = [0.0f32; 1_024];
    synth_harsh_tone(
        48_000.0, 1_024, 350.0, 4_500.0, 0.45, &mut buf_l, &mut buf_r,
    );

    for topo in topologies {
        for mode in modes {
            let cfg = match SuppressorConfig::new(48_000.0) {
                Ok(c) => c
                    .with_topology(topo)
                    .with_tracking_mode(mode)
                    .with_threshold_db(-30.0),
                Err(_) => return,
            };
            let mut dsp = match DynamicResonanceSuppressor::new(cfg) {
                Ok(d) => d,
                Err(_) => return,
            };
            let mut l = buf_l;
            let mut r = buf_r;
            assert!(dsp.process_stereo_block(&mut l, &mut r).is_ok());
            let snap = dsp.spectrum_snapshot();
            let idx = estimate_harshness_index(&snap);
            assert!(idx >= 0.0 && idx <= 1.0);
        }
    }
}

#[test]
fn test_reconfigure_reset_and_runtime_setters() {
    let mut dsp =
        match DynamicResonanceSuppressor::from_preset(48_000.0, SuppressorPreset::CymbalTamer) {
            Ok(d) => d,
            Err(_) => return,
        };
    assert!(dsp.set_threshold_db(-18.0).is_ok());
    assert!(dsp.set_threshold_db(2.0).is_err());
    assert!(dsp.set_max_depth_db(10.0).is_ok());
    assert!(dsp.set_max_depth_db(-1.0).is_err());
    assert!(dsp.set_wet_mix(0.5).is_ok());
    assert!(dsp.set_wet_mix(-0.2).is_err());
    assert!(dsp.set_output_trim_db(3.0).is_ok());
    assert!(dsp.set_output_trim_db(30.0).is_err());

    let new_cfg = match SuppressorConfig::from_preset(96_000.0, SuppressorPreset::BroadcastVoice) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(dsp.reconfigure(new_cfg).is_ok());
    assert_eq!(dsp.config().sample_rate, 96_000.0);

    dsp.force_update_detection();
    let (_, peak_count) = dsp.detected_peaks();
    assert_eq!(peak_count, 0);
    dsp.reset();
    assert_eq!(dsp.telemetry().total_frames_processed, 0);
    assert!(dsp.band_telemetry(0).is_ok());
    assert_eq!(
        dsp.band_telemetry(MAX_NOTCH_BANDS),
        Err(ResonanceSuppressorError::InvalidBandIndex)
    );
}
