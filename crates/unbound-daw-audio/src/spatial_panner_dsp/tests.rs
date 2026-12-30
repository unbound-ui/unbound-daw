use super::{
    DEFAULT_HEAD_RADIUS_M, DEFAULT_SAFETY_CEILING_LINEAR, MAX_SPEAKER_CHANNELS, SpatialPannerDsp,
    SpatialPannerError, SpatialPannerParams, SpeakerArrayConfig, SpeakerLayoutKind,
    SpeakerUnitVector, compute_binaural_cues, compute_distance_attenuation,
    compute_woodworth_itd_samples, normalize_vbap_gains, sanitize_input_sample, sanitize_sample,
};

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

fn gain_energy(gains: &[f32; MAX_SPEAKER_CHANNELS], count: usize) -> f32 {
    let mut sum = 0.0f32;
    let mut i = 0usize;
    while i < count {
        sum += gains[i] * gains[i];
        i += 1;
    }
    sum
}

fn rms_energy(samples: &[f32]) -> f32 {
    let mut sum = 0.0f32;
    let mut i = 0usize;
    while i < samples.len() {
        sum += samples[i] * samples[i];
        i += 1;
    }
    sum / (samples.len().max(1) as f32)
}

#[test]
fn constructor_rejects_invalid_sample_rate_and_speaker_count() {
    assert_eq!(
        SpatialPannerDsp::new(4_000, SpeakerLayoutKind::Atmos714).err(),
        Some(SpatialPannerError::InvalidSampleRate(4_000))
    );
    assert_eq!(
        SpatialPannerDsp::new(500_000, SpeakerLayoutKind::Atmos714).err(),
        Some(SpatialPannerError::InvalidSampleRate(500_000))
    );
    assert_eq!(
        SpatialPannerDsp::from_speaker_count(48_000, 3).err(),
        Some(SpatialPannerError::InvalidSpeakerCount(3))
    );
    assert!(SpatialPannerDsp::from_speaker_count(48_000, 16).is_ok());
}

#[test]
fn vbap_energy_conservation_across_layouts_and_directions() {
    let layouts = [
        SpeakerLayoutKind::Stereo20,
        SpeakerLayoutKind::Surround51,
        SpeakerLayoutKind::Surround71,
        SpeakerLayoutKind::Atmos714,
        SpeakerLayoutKind::Atmos916,
    ];
    let azimuths = [-150.0f32, -90.0, -30.0, 0.0, 30.0, 90.0, 150.0];
    let elevations = [0.0f32, 22.5, 45.0, 80.0];
    let spreads = [0.0f32, 0.4, 1.0];
    for layout_kind in layouts {
        let layout = SpeakerArrayConfig::for_layout(layout_kind);
        let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
        for az in azimuths {
            for el in elevations {
                for spread in spreads {
                    let (active, _tri) = layout.compute_vbap_gains(az, el, spread, &mut gains);
                    assert!(active >= 1);
                    let e = gain_energy(&gains, layout.speaker_count());
                    assert!(approx_eq(e, 1.0, 1.0e-5));
                    let mut c = layout.speaker_count();
                    while c < MAX_SPEAKER_CHANNELS {
                        assert_eq!(gains[c], 0.0);
                        c += 1;
                    }
                }
            }
        }
    }
}

#[test]
fn vbap_speaker_exact_direction_concentrates_on_target_speaker() {
    let layout = SpeakerArrayConfig::for_layout(SpeakerLayoutKind::Atmos714);
    let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
    let (_active, _tri) = layout.compute_vbap_gains(0.0, 0.0, 0.0, &mut gains);
    assert!(gains[2] > 0.99);
    let (_active_top, _tri_top) = layout.compute_vbap_gains(0.0, 90.0, 0.0, &mut gains);
    assert!(gains[11] > 0.99);
}

#[test]
fn normalize_vbap_gains_cleans_non_finite_and_negative_values() {
    let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
    gains[0] = -1.5;
    gains[1] = f32::NAN;
    gains[2] = 3.0;
    gains[3] = 4.0;
    gains[8] = 9.0;
    normalize_vbap_gains(&mut gains, 4);
    assert_eq!(gains[0], 0.0);
    assert_eq!(gains[1], 0.0);
    assert!(approx_eq(gains[2], 0.6, 1.0e-5));
    assert!(approx_eq(gains[3], 0.8, 1.0e-5));
    assert_eq!(gains[8], 0.0);
    assert!(approx_eq(gain_energy(&gains, 4), 1.0, 1.0e-5));
}

#[test]
fn vbap_spread_distributes_energy_to_more_speakers() {
    let layout = SpeakerArrayConfig::for_layout(SpeakerLayoutKind::Atmos916);
    let mut focused = [0.0f32; MAX_SPEAKER_CHANNELS];
    let mut wide = [0.0f32; MAX_SPEAKER_CHANNELS];
    let (active_focused, _) = layout.compute_vbap_gains(0.0, 20.0, 0.0, &mut focused);
    let (active_wide, _) = layout.compute_vbap_gains(0.0, 20.0, 0.9, &mut wide);
    assert!(active_wide > active_focused);
    assert!(approx_eq(
        gain_energy(&wide, layout.speaker_count()),
        1.0,
        1.0e-5
    ));
}

#[test]
fn woodworth_itd_is_antisymmetric_and_scales_with_sample_rate() {
    let itd_r_48 = compute_woodworth_itd_samples(90.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    let itd_l_48 = compute_woodworth_itd_samples(-90.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    let itd_r_96 = compute_woodworth_itd_samples(90.0, 0.0, DEFAULT_HEAD_RADIUS_M, 96_000);
    let itd_top = compute_woodworth_itd_samples(90.0, 90.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    assert!(itd_r_48 > 25.0);
    assert!(approx_eq(itd_r_48, -itd_l_48, 1.0e-4));
    assert!(approx_eq(itd_r_96, itd_r_48 * 2.0, 1.0e-3));
    assert!(approx_eq(itd_top, 0.0, 1.0e-4));
}

#[test]
fn ild_and_elevation_cues_follow_expected_polarity() {
    let right = compute_binaural_cues(90.0, 0.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    let left = compute_binaural_cues(-90.0, 0.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    let up = compute_binaural_cues(0.0, 60.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    let down = compute_binaural_cues(0.0, -60.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    assert!(right.gain_right > right.gain_left);
    assert!(left.gain_left > left.gain_right);
    assert!(right.itd_samples_left > 0.0 && right.itd_samples_right == 0.0);
    assert!(left.itd_samples_right > 0.0 && left.itd_samples_left == 0.0);
    assert!(up.elevation_gain_db > 0.0);
    assert!(down.elevation_gain_db < 0.0);
    assert!(up.elevation_high_gain > down.elevation_high_gain);
}

#[test]
fn distance_attenuation_is_monotonically_decreasing() {
    let near = compute_distance_attenuation(0.0);
    let mid = compute_distance_attenuation(0.5);
    let far = compute_distance_attenuation(1.0);
    assert!(approx_eq(near, 1.0, 1.0e-6));
    assert!(near > mid && mid > far);
    assert!(far > 0.0);
}

#[test]
fn binaural_render_produces_louder_ipsilateral_ear_and_delayed_contralateral_ear() {
    let mut dsp = match SpatialPannerDsp::new(48_000, SpeakerLayoutKind::Atmos714) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut mono = [0.0f32; 256];
    mono[0] = 0.9;
    let mut out_l = [0.0f32; 256];
    let mut out_r = [0.0f32; 256];
    let params = SpatialPannerParams {
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        distance_norm: 0.0,
        ..SpatialPannerParams::default()
    };
    let res = dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &params);
    assert!(res.is_ok());
    assert!(rms_energy(&out_r) > rms_energy(&out_l));
    let mut peak_l_idx = 0usize;
    let mut peak_r_idx = 0usize;
    let mut peak_l = 0.0f32;
    let mut peak_r = 0.0f32;
    let mut i = 0usize;
    while i < 256 {
        if out_l[i].abs() > peak_l {
            peak_l = out_l[i].abs();
            peak_l_idx = i;
        }
        if out_r[i].abs() > peak_r {
            peak_r = out_r[i].abs();
            peak_r_idx = i;
        }
        i += 1;
    }
    assert!(peak_l_idx > peak_r_idx);
}

#[test]
fn elevation_rendering_changes_high_frequency_energy() {
    let mut dsp_up = match SpatialPannerDsp::new(48_000, SpeakerLayoutKind::Atmos714) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut dsp_down = match SpatialPannerDsp::new(48_000, SpeakerLayoutKind::Atmos714) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut mono = [0.0f32; 256];
    let mut i = 0usize;
    while i < mono.len() {
        mono[i] = if i % 2 == 0 { 0.4 } else { -0.4 };
        i += 1;
    }
    let mut up_l = [0.0f32; 256];
    let mut up_r = [0.0f32; 256];
    let mut dn_l = [0.0f32; 256];
    let mut dn_r = [0.0f32; 256];
    let up_params = SpatialPannerParams {
        elevation_deg: 75.0,
        distance_norm: 0.0,
        ..SpatialPannerParams::default()
    };
    let dn_params = SpatialPannerParams {
        elevation_deg: -75.0,
        distance_norm: 0.0,
        ..SpatialPannerParams::default()
    };
    assert!(
        dsp_up
            .process_binaural_block(&mono, &mut up_l, &mut up_r, &up_params)
            .is_ok()
    );
    assert!(
        dsp_down
            .process_binaural_block(&mono, &mut dn_l, &mut dn_r, &dn_params)
            .is_ok()
    );
    assert!(rms_energy(&up_l) > rms_energy(&dn_l));
}

#[test]
fn sanitizer_flushes_nan_inf_denormal_and_clamps_ceiling() {
    assert_eq!(sanitize_input_sample(f32::NAN), (0.0, true, false));
    assert_eq!(sanitize_input_sample(f32::INFINITY), (0.0, true, false));
    assert_eq!(sanitize_input_sample(f32::NEG_INFINITY), (0.0, true, false));
    assert_eq!(sanitize_input_sample(1.0e-28), (0.0, false, true));
    assert_eq!(sanitize_input_sample(-0.0).0.to_bits(), 0.0f32.to_bits());
    assert_eq!(sanitize_sample(f32::NAN, 0.999), (0.0, true, false));
    assert_eq!(sanitize_sample(2.0, 0.9), (0.9, false, true));
    assert_eq!(sanitize_sample(-2.0, 0.9), (-0.9, false, true));
    assert_eq!(sanitize_sample(1.0e-28, 0.9), (0.0, false, false));
}

#[test]
fn binaural_block_sanitizes_corrupted_input_and_enforces_ceiling() {
    let mut dsp = match SpatialPannerDsp::new(48_000, SpeakerLayoutKind::Atmos714) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mono = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-28,
        -1.0e-32,
        12.0,
        -12.0,
        0.25,
    ];
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];
    let params = SpatialPannerParams {
        safety_ceiling: 0.75,
        distance_norm: 0.0,
        ..SpatialPannerParams::default()
    };
    let telemetry = match dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &params) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(telemetry.sanitized_non_finite_count, 3);
    assert_eq!(telemetry.sanitized_denormal_count, 2);
    assert!(telemetry.clamped_sample_count > 0);
    assert!(telemetry.peak_abs_output <= 0.75);
    let mut i = 0usize;
    while i < 8 {
        assert!(out_l[i].is_finite() && out_l[i].abs() <= 0.75);
        assert!(out_r[i].is_finite() && out_r[i].abs() <= 0.75);
        i += 1;
    }
}

#[test]
fn reset_restores_bit_exact_deterministic_output() {
    let mut dsp = match SpatialPannerDsp::new(48_000, SpeakerLayoutKind::Surround51) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut mono = [0.0f32; 64];
    let mut i = 0usize;
    while i < mono.len() {
        mono[i] = ((i as f32) * 0.23).sin() * 0.6;
        i += 1;
    }
    let params = SpatialPannerParams {
        azimuth_deg: -42.0,
        elevation_deg: 18.0,
        distance_norm: 0.35,
        spread: 0.2,
        ..SpatialPannerParams::default()
    };
    let mut l1 = [0.0f32; 64];
    let mut r1 = [0.0f32; 64];
    let mut l2 = [0.0f32; 64];
    let mut r2 = [0.0f32; 64];
    assert!(
        dsp.process_binaural_block(&mono, &mut l1, &mut r1, &params)
            .is_ok()
    );
    dsp.reset();
    assert!(
        dsp.process_binaural_block(&mono, &mut l2, &mut r2, &params)
            .is_ok()
    );
    let mut k = 0usize;
    while k < 64 {
        assert_eq!(l1[k].to_bits(), l2[k].to_bits());
        assert_eq!(r1[k].to_bits(), r2[k].to_bits());
        k += 1;
    }
}

#[test]
fn bypass_and_buffer_errors_behave_safely() {
    let mut dsp = match SpatialPannerDsp::new(48_000, SpeakerLayoutKind::Surround51) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mono = [0.25f32, -0.5, 0.75, 0.0];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    let bypass_params = SpatialPannerParams {
        bypass_binaural: true,
        safety_ceiling: DEFAULT_SAFETY_CEILING_LINEAR,
        ..SpatialPannerParams::default()
    };
    assert!(
        dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &bypass_params)
            .is_ok()
    );
    assert_eq!(out_l, mono);
    assert_eq!(out_r, mono);
    let mut short_r = [0.0f32; 2];
    assert_eq!(
        dsp.process_binaural_block(&mono, &mut out_l, &mut short_r, &bypass_params)
            .err(),
        Some(SpatialPannerError::BufferLengthMismatch)
    );
    let bad_ceiling = SpatialPannerParams {
        safety_ceiling: f32::NAN,
        ..SpatialPannerParams::default()
    };
    assert_eq!(
        dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &bad_ceiling)
            .err(),
        Some(SpatialPannerError::InvalidSafetyCeiling)
    );
    let bad_radius = SpatialPannerParams {
        head_radius_m: 0.01,
        ..SpatialPannerParams::default()
    };
    assert_eq!(
        dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &bad_radius)
            .err(),
        Some(SpatialPannerError::InvalidHeadRadius)
    );
}

#[test]
fn vbap_block_renders_energy_conserving_multichannel_output() {
    let mut dsp = match SpatialPannerDsp::new(48_000, SpeakerLayoutKind::Surround51) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mono = [0.5f32; 16];
    let mut c0 = [0.0f32; 16];
    let mut c1 = [0.0f32; 16];
    let mut c2 = [0.0f32; 16];
    let mut c3 = [0.0f32; 16];
    let mut c4 = [0.0f32; 16];
    let mut c5 = [0.0f32; 16];
    let mut outputs: [&mut [f32]; 6] = [&mut c0, &mut c1, &mut c2, &mut c3, &mut c4, &mut c5];
    let params = SpatialPannerParams {
        azimuth_deg: 15.0,
        elevation_deg: 10.0,
        distance_norm: 0.0,
        ..SpatialPannerParams::default()
    };
    let telemetry = match dsp.process_vbap_block(&mono, &mut outputs, &params) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(telemetry.active_speaker_count >= 1);
    assert!(telemetry.last_active_triangle.is_some());
    let mut frame_energy = 0.0f32;
    let mut ch = 0usize;
    while ch < 6 {
        frame_energy += outputs[ch][0] * outputs[ch][0];
        ch += 1;
    }
    assert!(approx_eq(frame_energy, 0.25, 1.0e-5));
}

#[test]
fn speaker_unit_vector_handles_degenerate_input() {
    let v = SpeakerUnitVector::from_cartesian(0.0, 0.0, 0.0);
    assert_eq!(v.x, 0.0);
    assert_eq!(v.y, 1.0);
    assert_eq!(v.z, 0.0);
    let v_nan = SpeakerUnitVector::from_cartesian(f32::NAN, f32::INFINITY, 0.0);
    assert_eq!(v_nan.y, 1.0);
}
