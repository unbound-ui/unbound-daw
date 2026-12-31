use assert_no_alloc::{AllocDisabler, assert_no_alloc};

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

#[path = "../src/spatial_panner_dsp/mod.rs"]
mod spatial_panner_dsp;

use spatial_panner_dsp::{
    DEFAULT_HEAD_RADIUS_M, DEFAULT_SAFETY_CEILING_LINEAR, DENORMAL_FLUSH_THRESHOLD,
    MAX_HEAD_RADIUS_M, MAX_ITD_DELAY_SAMPLES, MAX_SAMPLE_RATE_HZ, MAX_SPEAKER_CHANNELS,
    MAX_VBAP_TRIANGLES, MIN_HEAD_RADIUS_M, MIN_SAMPLE_RATE_HZ, SPEED_OF_SOUND_MPS,
    SpatialPannerDsp, SpatialPannerError, SpatialPannerParams, SpeakerArrayConfig,
    SpeakerLayoutKind, SpeakerUnitVector, VbapTriangle, compute_binaural_cues,
    compute_distance_attenuation, compute_woodworth_itd_samples, normalize_vbap_gains,
    sanitize_input_sample, sanitize_sample,
};

const ALL_LAYOUTS: [SpeakerLayoutKind; 5] = [
    SpeakerLayoutKind::Stereo20,
    SpeakerLayoutKind::Surround51,
    SpeakerLayoutKind::Surround71,
    SpeakerLayoutKind::Atmos714,
    SpeakerLayoutKind::Atmos916,
];

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= eps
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

fn must_new_dsp(sample_rate_hz: u32, layout: SpeakerLayoutKind) -> Result<SpatialPannerDsp, String> {
    SpatialPannerDsp::new(sample_rate_hz, layout)
        .map_err(|err| format!("初始化空间声像器失败：{err}"))
}

fn run_vbap_energy_check(
    layout_kind: SpeakerLayoutKind,
    expected_channels: usize,
) -> Result<(), String> {
    let mut dsp = must_new_dsp(48_000, layout_kind)?;
    let mono = [
        0.5f32, -0.5, 0.25, -0.25, 0.6, -0.6, 0.1, -0.1, 0.4, -0.4, 0.3, -0.3, 0.2, -0.2, 0.0, 0.5,
    ];
    let mut storage = [[0.0f32; 16]; MAX_SPEAKER_CHANNELS];
    let (active_slice, _) = storage.split_at_mut(expected_channels);
    let mut out_refs: Vec<&mut [f32]> = active_slice.iter_mut().map(|b| &mut b[..]).collect();
    let params = SpatialPannerParams {
        azimuth_deg: 27.5,
        elevation_deg: 18.0,
        distance_norm: 0.0,
        spread: 0.35,
        ..SpatialPannerParams::default()
    };
    let telemetry = dsp
        .process_vbap_block(&mono, &mut out_refs, &params)
        .map_err(|err| format!("执行声场分配块处理失败：{err}"))?;
    assert!(telemetry.active_speaker_count >= 1);
    if matches!(layout_kind, SpeakerLayoutKind::Stereo20) {
        assert!(telemetry.last_active_triangle.is_none());
    } else {
        assert!(telemetry.last_active_triangle.is_some());
    }
    let mut frame = 0usize;
    while frame < mono.len() {
        let mut frame_energy = 0.0f32;
        let mut ch = 0usize;
        while ch < expected_channels {
            let s = out_refs[ch][frame];
            assert!(s.is_finite());
            assert!(s.abs() <= params.safety_ceiling);
            frame_energy += s * s;
            ch += 1;
        }
        let expected_energy = mono[frame] * mono[frame];
        assert!(approx_eq(frame_energy, expected_energy, 1.0e-4));
        frame += 1;
    }
    Ok(())
}

#[test]
fn constants_and_type_surface_match_contract() -> Result<(), String> {
    assert_eq!(MAX_SPEAKER_CHANNELS, 16);
    assert_eq!(MAX_VBAP_TRIANGLES, 32);
    assert_eq!(MAX_ITD_DELAY_SAMPLES, 128);
    assert!(DEFAULT_SAFETY_CEILING_LINEAR > 0.0 && DEFAULT_SAFETY_CEILING_LINEAR <= 1.0);
    assert!(DENORMAL_FLUSH_THRESHOLD > 0.0 && DENORMAL_FLUSH_THRESHOLD < 1.0e-15);
    assert!(approx_eq(SPEED_OF_SOUND_MPS, 343.0, 1.0e-3));
    assert!(MIN_HEAD_RADIUS_M < DEFAULT_HEAD_RADIUS_M && DEFAULT_HEAD_RADIUS_M < MAX_HEAD_RADIUS_M);
    assert!(MIN_SAMPLE_RATE_HZ < MAX_SAMPLE_RATE_HZ);

    let defaults = SpatialPannerParams::default();
    assert!(!defaults.bypass_binaural);
    assert!(approx_eq(
        defaults.safety_ceiling,
        DEFAULT_SAFETY_CEILING_LINEAR,
        1.0e-6
    ));
    assert!(approx_eq(
        defaults.head_radius_m,
        DEFAULT_HEAD_RADIUS_M,
        1.0e-6
    ));

    let dsp = must_new_dsp(48_000, SpeakerLayoutKind::Atmos714)?;
    assert_eq!(dsp.sample_rate_hz(), 48_000);
    assert_eq!(dsp.speaker_count(), 12);
    assert_eq!(dsp.layout().speaker_count(), 12);
    assert_eq!(dsp.telemetry().active_speaker_count, 0);

    let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
    assert!(dsp.compute_speaker_gains(0.0, 0.0, 0.0, &mut gains) >= 1);

    let vx = SpeakerUnitVector::from_cartesian(1.0, 0.0, 0.0);
    let vy = SpeakerUnitVector::from_cartesian(0.0, 1.0, 0.0);
    let vz = vx.cross(vy);
    assert!(approx_eq(vx.dot(vy), 0.0, 1.0e-6));
    assert!(approx_eq(vz.z, 1.0, 1.0e-6));

    assert!(VbapTriangle::try_new(0, 1, 2, vx, vx, vy).is_none());
    let tri = VbapTriangle::try_new(0, 1, 2, vx, vy, vz)
        .ok_or_else(|| "期望正交三角形构建成功".to_owned())?;
    let solved = tri.solve(SpeakerUnitVector::from_cartesian(1.0, 1.0, 1.0));
    let inv_sqrt3 = 1.0 / 3.0f32.sqrt();
    assert!(approx_eq(solved[0], inv_sqrt3, 1.0e-5));
    assert!(approx_eq(solved[1], inv_sqrt3, 1.0e-5));
    assert!(approx_eq(solved[2], inv_sqrt3, 1.0e-5));

    let errors = [
        SpatialPannerError::InvalidSampleRate(100),
        SpatialPannerError::InvalidSpeakerCount(3),
        SpatialPannerError::BufferLengthMismatch,
        SpatialPannerError::InvalidSafetyCeiling,
        SpatialPannerError::InvalidHeadRadius,
    ];
    for err in errors {
        let err_ref: &dyn core::error::Error = &err;
        assert!(!err_ref.to_string().is_empty());
    }
    Ok(())
}

#[test]
fn vbap_energy_conservation_across_all_five_layouts() {
    let expected_counts = [
        (SpeakerLayoutKind::Stereo20, 2usize, 0usize),
        (SpeakerLayoutKind::Surround51, 6usize, 5usize),
        (SpeakerLayoutKind::Surround71, 8usize, 7usize),
        (SpeakerLayoutKind::Atmos714, 12usize, 15usize),
        (SpeakerLayoutKind::Atmos916, 16usize, 21usize),
    ];
    let azimuths = [
        -180.0f32, -135.0, -90.0, -45.0, -30.0, 0.0, 15.0, 30.0, 60.0, 90.0, 135.0, 180.0,
    ];
    let elevations = [-30.0f32, 0.0, 22.5, 45.0, 75.0, 90.0];
    let spreads = [0.0f32, 0.25, 0.6, 1.0];

    for (layout_kind, exp_speakers, exp_triangles) in expected_counts {
        let cfg = SpeakerArrayConfig::for_layout(layout_kind);
        assert_eq!(cfg.speaker_count(), exp_speakers);
        assert_eq!(cfg.triangle_count(), exp_triangles);
        assert!(cfg.speaker(exp_speakers).is_none());

        let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
        for az in azimuths {
            for el in elevations {
                for spread in spreads {
                    let (active, _tri) = cfg.compute_vbap_gains(az, el, spread, &mut gains);
                    assert!(active >= 1 && active <= exp_speakers);
                    let mut ch = 0usize;
                    while ch < exp_speakers {
                        assert!(gains[ch].is_finite() && gains[ch] >= 0.0);
                        ch += 1;
                    }
                    let energy = gain_energy(&gains, exp_speakers);
                    assert!(approx_eq(energy, 1.0, 1.0e-5));
                    let mut trail = exp_speakers;
                    while trail < MAX_SPEAKER_CHANNELS {
                        assert_eq!(gains[trail], 0.0);
                        trail += 1;
                    }
                }
            }
        }
    }
}

#[test]
fn vbap_speaker_exact_alignment_and_spread_distribution() -> Result<(), String> {
    let layout = SpeakerArrayConfig::for_layout(SpeakerLayoutKind::Atmos916);
    let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
    let mut idx = 0usize;
    while idx < layout.speaker_count() {
        let speaker = layout
            .speaker(idx)
            .ok_or_else(|| "期望有效索引处存在扬声器".to_owned())?;
        let az_deg = speaker.x.atan2(speaker.y).to_degrees();
        let el_deg = speaker.z.clamp(-1.0, 1.0).asin().to_degrees();
        let (_active, _tri) = layout.compute_vbap_gains(az_deg, el_deg, 0.0, &mut gains);
        assert!(gains[idx] > 0.99);
        assert!(approx_eq(
            gain_energy(&gains, layout.speaker_count()),
            1.0,
            1.0e-5
        ));
        idx += 1;
    }

    let mut focused = [0.0f32; MAX_SPEAKER_CHANNELS];
    let mut wide = [0.0f32; MAX_SPEAKER_CHANNELS];
    let (focused_count, _) = layout.compute_vbap_gains(12.0, 20.0, 0.0, &mut focused);
    let (wide_count, _) = layout.compute_vbap_gains(12.0, 20.0, 0.95, &mut wide);
    assert!(wide_count > focused_count);
    assert!(approx_eq(
        gain_energy(&focused, layout.speaker_count()),
        1.0,
        1.0e-5
    ));
    assert!(approx_eq(
        gain_energy(&wide, layout.speaker_count()),
        1.0,
        1.0e-5
    ));
    Ok(())
}

#[test]
fn vbap_block_conserves_energy_for_all_five_layouts() -> Result<(), String> {
    let layouts_and_counts = [
        (SpeakerLayoutKind::Stereo20, 2usize),
        (SpeakerLayoutKind::Surround51, 6usize),
        (SpeakerLayoutKind::Surround71, 8usize),
        (SpeakerLayoutKind::Atmos714, 12usize),
        (SpeakerLayoutKind::Atmos916, 16usize),
    ];
    for (layout, count) in layouts_and_counts {
        run_vbap_energy_check(layout, count)?;
    }
    Ok(())
}

#[test]
fn normalize_vbap_gains_sanitizes_invalid_and_trailing_slots() {
    let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
    gains[0] = f32::NAN;
    gains[1] = f32::INFINITY;
    gains[2] = f32::NEG_INFINITY;
    gains[3] = -2.0;
    gains[4] = 3.0;
    gains[5] = 4.0;
    gains[10] = 7.0;
    normalize_vbap_gains(&mut gains, 6);
    assert_eq!(gains[0], 0.0);
    assert_eq!(gains[1], 0.0);
    assert_eq!(gains[2], 0.0);
    assert_eq!(gains[3], 0.0);
    assert!(approx_eq(gains[4], 0.6, 1.0e-5));
    assert!(approx_eq(gains[5], 0.8, 1.0e-5));
    assert_eq!(gains[10], 0.0);
    assert!(approx_eq(gain_energy(&gains, 6), 1.0, 1.0e-5));

    let mut all_bad = [f32::NAN; MAX_SPEAKER_CHANNELS];
    normalize_vbap_gains(&mut all_bad, MAX_SPEAKER_CHANNELS);
    for g in all_bad {
        assert_eq!(g, 0.0);
    }
}

#[test]
fn constructors_and_processors_reject_invalid_inputs() -> Result<(), String> {
    assert_eq!(
        SpatialPannerDsp::new(MIN_SAMPLE_RATE_HZ - 1, SpeakerLayoutKind::Stereo20).err(),
        Some(SpatialPannerError::InvalidSampleRate(MIN_SAMPLE_RATE_HZ - 1))
    );
    assert_eq!(
        SpatialPannerDsp::new(MAX_SAMPLE_RATE_HZ + 1, SpeakerLayoutKind::Atmos916).err(),
        Some(SpatialPannerError::InvalidSampleRate(MAX_SAMPLE_RATE_HZ + 1))
    );
    for invalid_count in [0usize, 1, 3, 4, 5, 7, 17] {
        assert_eq!(
            SpatialPannerDsp::from_speaker_count(48_000, invalid_count).err(),
            Some(SpatialPannerError::InvalidSpeakerCount(invalid_count))
        );
    }
    for valid_count in [2usize, 6, 8, 12, 16] {
        assert!(SpatialPannerDsp::from_speaker_count(48_000, valid_count).is_ok());
    }

    let mut dsp = must_new_dsp(48_000, SpeakerLayoutKind::Surround51)?;
    let mono = [0.1f32; 8];
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];
    let mut short = [0.0f32; 4];
    let params = SpatialPannerParams::default();

    assert_eq!(
        dsp.process_binaural_block(&mono, &mut short, &mut out_r, &params)
            .err(),
        Some(SpatialPannerError::BufferLengthMismatch)
    );
    assert_eq!(
        dsp.process_binaural_block(&mono, &mut out_l, &mut short, &params)
            .err(),
        Some(SpatialPannerError::BufferLengthMismatch)
    );

    let mut c0 = [0.0f32; 8];
    let mut c1 = [0.0f32; 8];
    let mut c2 = [0.0f32; 8];
    let mut c3 = [0.0f32; 8];
    let mut c4 = [0.0f32; 8];
    let mut c_short = [0.0f32; 4];
    let mut too_few: [&mut [f32]; 5] = [&mut c0, &mut c1, &mut c2, &mut c3, &mut c4];
    assert_eq!(
        dsp.process_vbap_block(&mono, &mut too_few, &params).err(),
        Some(SpatialPannerError::InvalidSpeakerCount(5))
    );
    let mut mismatch_ch: [&mut [f32]; 6] = [
        &mut c0,
        &mut c1,
        &mut c2,
        &mut c3,
        &mut c4,
        &mut c_short,
    ];
    assert_eq!(
        dsp.process_vbap_block(&mono, &mut mismatch_ch, &params)
            .err(),
        Some(SpatialPannerError::BufferLengthMismatch)
    );

    for bad_ceiling in [0.0f32, -0.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let bad = SpatialPannerParams {
            safety_ceiling: bad_ceiling,
            ..SpatialPannerParams::default()
        };
        assert_eq!(
            dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &bad)
                .err(),
            Some(SpatialPannerError::InvalidSafetyCeiling)
        );
    }
    for bad_radius in [
        MIN_HEAD_RADIUS_M - 0.01,
        MAX_HEAD_RADIUS_M + 0.01,
        f32::NAN,
        f32::INFINITY,
    ] {
        let bad = SpatialPannerParams {
            head_radius_m: bad_radius,
            ..SpatialPannerParams::default()
        };
        assert_eq!(
            dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &bad)
                .err(),
            Some(SpatialPannerError::InvalidHeadRadius)
        );
    }
    Ok(())
}

#[test]
fn binaural_bypass_passes_clean_signal_and_suppresses_itd_ild() -> Result<(), String> {
    let mut dsp_bypass = must_new_dsp(48_000, SpeakerLayoutKind::Atmos714)?;
    let mut dsp_active = must_new_dsp(48_000, SpeakerLayoutKind::Atmos714)?;
    let mut mono = [0.0f32; 128];
    mono[0] = 0.85;
    mono[1] = -0.45;
    mono[17] = 0.6;
    mono[63] = -0.3;

    let bypass_params = SpatialPannerParams {
        azimuth_deg: 90.0,
        elevation_deg: 60.0,
        distance_norm: 0.9,
        spread: 0.5,
        head_radius_m: MAX_HEAD_RADIUS_M,
        bypass_binaural: true,
        safety_ceiling: DEFAULT_SAFETY_CEILING_LINEAR,
    };
    let active_params = SpatialPannerParams {
        bypass_binaural: false,
        ..bypass_params
    };

    let mut bl = [0.0f32; 128];
    let mut br = [0.0f32; 128];
    let mut al = [0.0f32; 128];
    let mut ar = [0.0f32; 128];

    let bt = dsp_bypass
        .process_binaural_block(&mono, &mut bl, &mut br, &bypass_params)
        .map_err(|err| format!("执行双耳旁通块处理失败：{err}"))?;
    let at = dsp_active
        .process_binaural_block(&mono, &mut al, &mut ar, &active_params)
        .map_err(|err| format!("执行双耳主动块处理失败：{err}"))?;

    let mut i = 0usize;
    while i < mono.len() {
        assert_eq!(bl[i].to_bits(), mono[i].to_bits());
        assert_eq!(br[i].to_bits(), mono[i].to_bits());
        i += 1;
    }
    assert!(approx_eq(bt.last_itd_samples, at.last_itd_samples, 1.0e-6));
    assert!(approx_eq(bt.last_ild_db, at.last_ild_db, 1.0e-6));
    assert!(rms_energy(&ar) > rms_energy(&al));
    assert!((rms_energy(&bl) - rms_energy(&al)).abs() > 1.0e-4);
    Ok(())
}

#[test]
fn binaural_itd_ild_elevation_and_distance_match_physics() -> Result<(), String> {
    let itd_right_48 = compute_woodworth_itd_samples(90.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    let itd_left_48 = compute_woodworth_itd_samples(-90.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    let itd_right_96 = compute_woodworth_itd_samples(90.0, 0.0, DEFAULT_HEAD_RADIUS_M, 96_000);
    let itd_zenith = compute_woodworth_itd_samples(90.0, 90.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    assert!(itd_right_48 > 25.0);
    assert!(approx_eq(itd_right_48, -itd_left_48, 1.0e-4));
    assert!(approx_eq(itd_right_96, itd_right_48 * 2.0, 1.0e-3));
    assert!(approx_eq(itd_zenith, 0.0, 1.0e-4));

    let right = compute_binaural_cues(90.0, 0.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    let left = compute_binaural_cues(-90.0, 0.0, 0.0, DEFAULT_HEAD_RADIUS_M, 48_000);
    assert!(right.gain_right > right.gain_left);
    assert!(left.gain_left > left.gain_right);
    assert!(right.itd_samples_left > 0.0 && right.itd_samples_right == 0.0);
    assert!(left.itd_samples_right > 0.0 && left.itd_samples_left == 0.0);
    assert!(right.shadow_lp_left > right.shadow_lp_right);
    assert!(left.shadow_lp_right > left.shadow_lp_left);

    let d0 = compute_distance_attenuation(0.0);
    let d1 = compute_distance_attenuation(0.5);
    let d2 = compute_distance_attenuation(1.0);
    assert!(approx_eq(d0, 1.0, 1.0e-6));
    assert!(d0 > d1 && d1 > d2 && d2 > 0.0);

    let mut dsp = must_new_dsp(48_000, SpeakerLayoutKind::Atmos714)?;
    let mut impulse = [0.0f32; 256];
    impulse[0] = 0.9;
    let mut out_l = [0.0f32; 256];
    let mut out_r = [0.0f32; 256];
    let right_params = SpatialPannerParams {
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        distance_norm: 0.0,
        ..SpatialPannerParams::default()
    };
    assert!(
        dsp.process_binaural_block(&impulse, &mut out_l, &mut out_r, &right_params)
            .is_ok()
    );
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
    assert!(rms_energy(&out_r) > rms_energy(&out_l));
    Ok(())
}

#[test]
fn sanitizer_and_blocks_clean_nan_inf_subnormals_and_clamp() -> Result<(), String> {
    let tiny_subnormal = f32::from_bits(1);
    let neg_subnormal = f32::from_bits(0x8000_0001);
    let below_threshold = DENORMAL_FLUSH_THRESHOLD * 0.5;

    assert_eq!(sanitize_input_sample(f32::NAN), (0.0, true, false));
    assert_eq!(sanitize_input_sample(f32::INFINITY), (0.0, true, false));
    assert_eq!(sanitize_input_sample(f32::NEG_INFINITY), (0.0, true, false));
    assert_eq!(sanitize_input_sample(tiny_subnormal), (0.0, false, true));
    assert_eq!(sanitize_input_sample(neg_subnormal), (0.0, false, true));
    assert_eq!(sanitize_input_sample(below_threshold), (0.0, false, true));
    assert_eq!(sanitize_input_sample(-0.0).0.to_bits(), 0.0f32.to_bits());
    assert_eq!(
        sanitize_input_sample(DENORMAL_FLUSH_THRESHOLD),
        (DENORMAL_FLUSH_THRESHOLD, false, false)
    );

    assert_eq!(sanitize_sample(f32::NAN, 0.8), (0.0, true, false));
    assert_eq!(sanitize_sample(f32::INFINITY, 0.8), (0.0, true, false));
    assert_eq!(sanitize_sample(f32::NEG_INFINITY, 0.8), (0.0, true, false));
    assert_eq!(sanitize_sample(tiny_subnormal, 0.8), (0.0, false, false));
    assert_eq!(sanitize_sample(2.0, 0.8), (0.8, false, true));
    assert_eq!(sanitize_sample(-2.0, 0.8), (-0.8, false, true));
    assert_eq!(
        sanitize_sample(2.0, f32::NAN),
        (DEFAULT_SAFETY_CEILING_LINEAR, false, true)
    );
    assert_eq!(
        sanitize_sample(-2.0, 0.0),
        (-DEFAULT_SAFETY_CEILING_LINEAR, false, true)
    );

    let corrupted = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        tiny_subnormal,
        neg_subnormal,
        below_threshold,
        -0.0,
        12.0,
        -12.0,
        0.25,
    ];
    let ceiling = 0.7;

    for bypass in [false, true] {
        let mut dsp = must_new_dsp(48_000, SpeakerLayoutKind::Atmos714)?;
        let mut out_l = [0.0f32; 10];
        let mut out_r = [0.0f32; 10];
        let params = SpatialPannerParams {
            bypass_binaural: bypass,
            distance_norm: 0.0,
            safety_ceiling: ceiling,
            ..SpatialPannerParams::default()
        };
        let tel = dsp
            .process_binaural_block(&corrupted, &mut out_l, &mut out_r, &params)
            .map_err(|err| format!("执行双耳清洗块处理失败：{err}"))?;
        assert_eq!(tel.sanitized_non_finite_count, 3);
        assert_eq!(tel.sanitized_denormal_count, 3);
        assert!(tel.clamped_sample_count > 0);
        assert!(tel.peak_abs_output <= ceiling);
        let mut i = 0usize;
        while i < corrupted.len() {
            assert!(out_l[i].is_finite() && out_l[i].abs() <= ceiling);
            assert!(out_r[i].is_finite() && out_r[i].abs() <= ceiling);
            i += 1;
        }
        if bypass {
            assert_eq!(out_l[0].to_bits(), 0.0f32.to_bits());
            assert_eq!(out_l[3].to_bits(), 0.0f32.to_bits());
            assert_eq!(out_l[7], ceiling);
            assert_eq!(out_l[8], -ceiling);
            assert_eq!(out_l[9], 0.25);
        }
    }

    let mut dsp_vbap = must_new_dsp(48_000, SpeakerLayoutKind::Surround51)?;
    let mut storage = [[0.0f32; 10]; 6];
    let mut outs: Vec<&mut [f32]> = storage.iter_mut().map(|b| &mut b[..]).collect();
    let vbap_params = SpatialPannerParams {
        distance_norm: 0.0,
        safety_ceiling: ceiling,
        ..SpatialPannerParams::default()
    };
    let tel = dsp_vbap
        .process_vbap_block(&corrupted, &mut outs, &vbap_params)
        .map_err(|err| format!("执行声场分配清洗块处理失败：{err}"))?;
    assert_eq!(tel.sanitized_non_finite_count, 3);
    assert_eq!(tel.sanitized_denormal_count, 3);
    assert!(tel.clamped_sample_count > 0);
    assert!(tel.peak_abs_output <= ceiling);
    for ch in &outs {
        for &s in ch.iter() {
            assert!(s.is_finite() && s.abs() <= ceiling);
        }
    }
    Ok(())
}

#[test]
fn degenerate_directions_and_cues_stay_finite() {
    let v_zero = SpeakerUnitVector::from_cartesian(0.0, 0.0, 0.0);
    assert_eq!(v_zero.x, 0.0);
    assert_eq!(v_zero.y, 1.0);
    assert_eq!(v_zero.z, 0.0);
    let v_bad = SpeakerUnitVector::from_cartesian(f32::NAN, f32::INFINITY, f32::NEG_INFINITY);
    assert_eq!(v_bad.y, 1.0);
    let v_sph = SpeakerUnitVector::from_spherical_deg(f32::NAN, f32::INFINITY);
    assert!(v_sph.x.is_finite() && v_sph.y.is_finite() && v_sph.z.is_finite());

    let cues = compute_binaural_cues(f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 10.0, 48_000);
    assert!(cues.itd_samples_left.is_finite());
    assert!(cues.itd_samples_right.is_finite());
    assert!(cues.signed_itd_samples.is_finite());
    assert!(cues.gain_left.is_finite());
    assert!(cues.gain_right.is_finite());
    assert!(cues.ild_db.is_finite());
    assert!(cues.shadow_lp_left.is_finite());
    assert!(cues.shadow_lp_right.is_finite());
    assert!(cues.elevation_high_gain.is_finite());
    assert!(cues.elevation_gain_db.is_finite());
    assert!(cues.distance_gain.is_finite());
    assert!(cues.air_absorption_lp.is_finite());
}

#[test]
fn reset_restores_bit_exact_determinism() -> Result<(), String> {
    let mut dsp = must_new_dsp(48_000, SpeakerLayoutKind::Surround71)?;
    let mut mono = [0.0f32; 64];
    let mut i = 0usize;
    while i < mono.len() {
        mono[i] = ((i as f32) * 0.27).sin() * 0.6;
        i += 1;
    }
    let params = SpatialPannerParams {
        azimuth_deg: -58.0,
        elevation_deg: 24.0,
        distance_norm: 0.4,
        spread: 0.3,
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
    while k < mono.len() {
        assert_eq!(l1[k].to_bits(), l2[k].to_bits());
        assert_eq!(r1[k].to_bits(), r2[k].to_bits());
        k += 1;
    }
    Ok(())
}

#[test]
fn realtime_processing_is_zero_allocation_across_layouts_and_modes() -> Result<(), String> {
    let mut mono = [0.0f32; 64];
    let mut i = 0usize;
    while i < mono.len() {
        mono[i] = ((i as f32) * 0.19).sin() * 0.5;
        i += 1;
    }
    let mut out_l = [0.0f32; 64];
    let mut out_r = [0.0f32; 64];
    let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
    let mut ch_storage = [[0.0f32; 64]; MAX_SPEAKER_CHANNELS];

    let params_active = SpatialPannerParams {
        azimuth_deg: 42.0,
        elevation_deg: 15.0,
        distance_norm: 0.3,
        spread: 0.4,
        bypass_binaural: false,
        ..SpatialPannerParams::default()
    };
    let params_bypass = SpatialPannerParams {
        bypass_binaural: true,
        ..params_active
    };

    for layout_kind in ALL_LAYOUTS {
        let mut dsp = must_new_dsp(48_000, layout_kind)?;
        let count = dsp.speaker_count();
        let (active_slice, _) = ch_storage.split_at_mut(count);
        let mut out_refs: [&mut [f32]; MAX_SPEAKER_CHANNELS] =
            core::array::from_fn(|_| &mut [][..]);
        let mut iter = active_slice.iter_mut();
        let mut idx = 0usize;
        while idx < count {
            if let Some(buf) = iter.next() {
                out_refs[idx] = &mut buf[..];
            }
            idx += 1;
        }
        let vbap_slices = &mut out_refs[..count];

        assert_no_alloc(|| {
            let _ = dsp.compute_speaker_gains(42.0, 15.0, 0.4, &mut gains);
            let _ = compute_woodworth_itd_samples(42.0, 15.0, DEFAULT_HEAD_RADIUS_M, 48_000);
            let _ = compute_distance_attenuation(0.3);
            let _ = compute_binaural_cues(42.0, 15.0, 0.3, DEFAULT_HEAD_RADIUS_M, 48_000);
            let active_res =
                dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &params_active);
            assert!(active_res.is_ok());
            let bypass_res =
                dsp.process_binaural_block(&mono, &mut out_l, &mut out_r, &params_bypass);
            assert!(bypass_res.is_ok());
            let vbap_res = dsp.process_vbap_block(&mono, vbap_slices, &params_active);
            assert!(vbap_res.is_ok());
            dsp.reset();
        });
    }
    Ok(())
}
