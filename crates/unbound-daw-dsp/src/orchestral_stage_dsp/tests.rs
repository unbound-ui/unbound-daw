use std::f32::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;
use crate::orchestral_stage_dsp::{
    AirAbsorptionFilter, ExpressionControlFrame, MAX_ORCHESTRAL_SECTIONS, MicMixLevels,
    ORCHESTRAL_DENORMAL_THRESHOLD, OUTPUT_BOUND_LIMIT, OrchestralStageDsp, SPEED_OF_SOUND_MPS,
    SectionStagePlacement, StageDspError, StagePolarPosition, compute_decca_center_delay_ms,
    compute_decca_center_distance, compute_earliest_reflection_ms, compute_outrigger_distances,
};

fn rms_energy(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / samples.len() as f64).sqrt() as f32
}

fn high_to_low_energy_ratio(samples: &[f32]) -> f32 {
    if samples.len() < 4 {
        return 0.0;
    }
    let mut diff_energy = 0.0_f64;
    let mut total_energy = 0.0_f64;
    for pair in samples.windows(2) {
        let diff = f64::from(pair[1] - pair[0]);
        diff_energy += diff * diff;
        total_energy += f64::from(pair[1]) * f64::from(pair[1]);
    }
    if total_energy <= 1e-12 {
        0.0
    } else {
        (diff_energy / total_energy) as f32
    }
}

fn first_peak_index_above(samples: &[f32], threshold: f32) -> Option<usize> {
    let mut peak_idx = None;
    let mut peak_val = threshold;
    for (idx, &val) in samples.iter().enumerate() {
        let a = val.abs();
        if a > peak_val {
            peak_val = a;
            peak_idx = Some(idx);
        }
    }
    peak_idx
}

#[test]
fn constructor_rejects_invalid_sample_rate_and_section_count() {
    assert!(matches!(
        OrchestralStageDsp::new(0.0, 4),
        Err(StageDspError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        OrchestralStageDsp::new(-48_000.0, 4),
        Err(StageDspError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        OrchestralStageDsp::new(f32::NAN, 4),
        Err(StageDspError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        OrchestralStageDsp::new(f32::INFINITY, 4),
        Err(StageDspError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        OrchestralStageDsp::new(500_000.0, 4),
        Err(StageDspError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        OrchestralStageDsp::new(48_000.0, 0),
        Err(StageDspError::InvalidSectionCount {
            requested: 0,
            max: MAX_ORCHESTRAL_SECTIONS
        })
    ));
    assert!(matches!(
        OrchestralStageDsp::new(48_000.0, MAX_ORCHESTRAL_SECTIONS + 1),
        Err(StageDspError::InvalidSectionCount { .. })
    ));
    assert!(OrchestralStageDsp::new(48_000.0, MAX_ORCHESTRAL_SECTIONS).is_ok());
}

#[test]
fn polar_placement_roundtrip_and_stage_clamping() {
    let p = SectionStagePlacement::from_polar(8.0, 30.0, 1.0);
    assert!((p.stage_x_meters - 4.0).abs() < 1e-4);
    assert!((p.stage_y_meters - (8.0 * 30.0_f32.to_radians().cos())).abs() < 1e-4);

    let polar = p.to_polar();
    assert!((polar.radius_meters - 8.0).abs() < 1e-3);
    assert!((polar.azimuth_degrees - 30.0).abs() < 1e-2);

    let extreme = SectionStagePlacement::from_polar(50.0, -90.0, f32::NAN);
    assert!((-10.0..=10.0).contains(&extreme.stage_x_meters));
    assert!((0.0..=14.0).contains(&extreme.stage_y_meters));
    assert!((0.0..=2.0).contains(&extreme.solo_or_mute_gain));
}

#[test]
fn rt_process_block_zero_allocations_16_sections_1000_blocks() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let section_count = 16;
    let mut dsp = OrchestralStageDsp::new(sample_rate, section_count)?;

    for idx in 0..section_count {
        let angle = -65.0 + (idx as f32) * (130.0 / (section_count as f32 - 1.0));
        let radius = 3.0 + (idx % 4) as f32 * 2.5;
        dsp.set_section_polar_placement(idx, StagePolarPosition::new(radius, angle), 1.0);
        dsp.set_section_expression(
            idx,
            ExpressionControlFrame {
                cc1_dynamics: 0.65,
                cc11_expression: 0.9,
                cc7_volume: 0.85,
                vibrato_depth: 0.3,
                vibrato_rate_hz: 5.5,
            },
        );
    }

    let mut inputs_storage = vec![vec![0.0_f32; BLOCK_FRAMES]; section_count];
    for (sec_idx, buf) in inputs_storage.iter_mut().enumerate() {
        let freq = 220.0 + sec_idx as f32 * 37.0;
        for (i, sample) in buf.iter_mut().enumerate() {
            *sample = 0.08 * (TAU * freq * i as f32 / sample_rate).sin();
        }
    }
    let input_refs: Vec<&[f32]> = inputs_storage.iter().map(Vec::as_slice).collect();
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    let mut last_telemetry = None;
    assert_no_alloc(|| {
        for _ in 0..1000 {
            last_telemetry = Some(dsp.process_block(&input_refs, &mut out_l, &mut out_r));
        }
    });

    assert!(last_telemetry.is_some());
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    Ok(())
}

#[test]
fn rt_chunked_128_frames_matches_offline_within_1e_6() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let total_frames = BLOCK_FRAMES * 32;
    let section_count = 4;

    let mut rt_dsp = OrchestralStageDsp::new(sample_rate, section_count)?;
    let mut offline_dsp = OrchestralStageDsp::new(sample_rate, section_count)?;

    let placements = [
        SectionStagePlacement {
            stage_x_meters: -5.5,
            stage_y_meters: 2.8,
            solo_or_mute_gain: 1.0,
        },
        SectionStagePlacement {
            stage_x_meters: 4.2,
            stage_y_meters: 3.6,
            solo_or_mute_gain: 0.9,
        },
        SectionStagePlacement {
            stage_x_meters: -1.5,
            stage_y_meters: 7.5,
            solo_or_mute_gain: 0.85,
        },
        SectionStagePlacement {
            stage_x_meters: 2.0,
            stage_y_meters: 11.0,
            solo_or_mute_gain: 0.8,
        },
    ];
    let mix = MicMixLevels {
        close_gain: 0.3,
        decca_tree_gain: 0.8,
        outrigger_gain: 0.5,
        ambient_gain: 0.45,
        hall_decay_seconds: 2.1,
        stereo_width: 1.15,
    };

    rt_dsp.set_mic_mix(mix);
    offline_dsp.set_mic_mix(mix);
    for (idx, &placement) in placements.iter().enumerate() {
        rt_dsp.set_section_placement(idx, placement);
        offline_dsp.set_section_placement(idx, placement);
        let expr = ExpressionControlFrame {
            cc1_dynamics: 0.4 + idx as f32 * 0.15,
            cc11_expression: 0.85,
            cc7_volume: 0.95,
            vibrato_depth: 0.25,
            vibrato_rate_hz: 4.8 + idx as f32 * 0.4,
        };
        rt_dsp.set_section_expression(idx, expr);
        offline_dsp.set_section_expression(idx, expr);
    }

    let mut signals = vec![vec![0.0_f32; total_frames]; section_count];
    for (sec_idx, buf) in signals.iter_mut().enumerate() {
        let freq = 196.0 + sec_idx as f32 * 110.0;
        for (i, sample) in buf.iter_mut().enumerate() {
            let env = (1.0 - (i as f32 / total_frames as f32)).max(0.0);
            *sample = 0.2 * env * (TAU * freq * i as f32 / sample_rate).sin();
        }
    }

    let offline_refs: Vec<&[f32]> = signals.iter().map(Vec::as_slice).collect();
    let (off_l, off_r, _) = offline_dsp.render_offline(&offline_refs);

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    for block_start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let block_end = (block_start + BLOCK_FRAMES).min(total_frames);
        let chunk_refs: Vec<&[f32]> = signals
            .iter()
            .map(|buf| &buf[block_start..block_end])
            .collect();
        rt_dsp.process_block(
            &chunk_refs,
            &mut rt_l[block_start..block_end],
            &mut rt_r[block_start..block_end],
        );
    }

    let mut max_err_l = 0.0_f32;
    let mut max_err_r = 0.0_f32;
    for i in 0..total_frames {
        max_err_l = max_err_l.max((rt_l[i] - off_l[i]).abs());
        max_err_r = max_err_r.max((rt_r[i] - off_r[i]).abs());
    }
    assert!(max_err_l <= 1e-6, "left max abs error {max_err_l} > 1e-6");
    assert!(max_err_r <= 1e-6, "right max abs error {max_err_r} > 1e-6");
    Ok(())
}

#[test]
fn decca_tree_center_delay_increases_by_10ms_per_3_43m() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let y1 = 2.0_f32;
    let d1 = compute_decca_center_distance(0.0, y1);
    let d2_target = d1 + 3.43;
    let y2 = (d2_target * d2_target - 3.2 * 3.2).sqrt() - 1.7;
    let d2 = compute_decca_center_distance(0.0, y2);
    assert!((d2 - d1 - 3.43).abs() < 1e-4);

    let tel_delay_1 = compute_decca_center_delay_ms(0.0, y1);
    let tel_delay_2 = compute_decca_center_delay_ms(0.0, y2);
    assert!(((tel_delay_2 - tel_delay_1) - 10.0).abs() <= 0.01);

    let frames = 2048;
    let mut impulse = vec![0.0_f32; frames];
    impulse[0] = 1.0;

    let decca_only = MicMixLevels {
        close_gain: 0.0,
        decca_tree_gain: 1.0,
        outrigger_gain: 0.0,
        ambient_gain: 0.0,
        hall_decay_seconds: 1.0,
        stereo_width: 1.0,
    };
    let full_bright = ExpressionControlFrame {
        cc1_dynamics: 1.0,
        cc11_expression: 1.0,
        cc7_volume: 1.0,
        vibrato_depth: 0.0,
        vibrato_rate_hz: 5.0,
    };

    let mut dsp1 = OrchestralStageDsp::new(sample_rate, 1)?;
    dsp1.set_mic_mix(decca_only);
    dsp1.set_section_expression(0, full_bright);
    dsp1.set_section_placement(
        0,
        SectionStagePlacement {
            stage_x_meters: 0.0,
            stage_y_meters: y1,
            solo_or_mute_gain: 1.0,
        },
    );
    let (l1, _, tel1) = dsp1.render_offline(&[&impulse]);

    let mut dsp2 = OrchestralStageDsp::new(sample_rate, 1)?;
    dsp2.set_mic_mix(decca_only);
    dsp2.set_section_expression(0, full_bright);
    dsp2.set_section_placement(
        0,
        SectionStagePlacement {
            stage_x_meters: 0.0,
            stage_y_meters: y2,
            solo_or_mute_gain: 1.0,
        },
    );
    let (l2, _, tel2) = dsp2.render_offline(&[&impulse]);

    assert!(((tel2.decca_center_delay_ms - tel1.decca_center_delay_ms) - 10.0).abs() <= 0.01);

    let expected_c1 = ((d1 / SPEED_OF_SOUND_MPS) * sample_rate).round() as usize;
    let expected_c2 = ((d2 / SPEED_OF_SOUND_MPS) * sample_rate).round() as usize;
    let win1_start = expected_c1.saturating_sub(15);
    let win1_end = (expected_c1 + 25).min(frames);
    let win2_start = expected_c2.saturating_sub(15);
    let win2_end = (expected_c2 + 25).min(frames);

    let peak1 = first_peak_index_above(&l1[win1_start..win1_end], 0.01)
        .map(|i| i + win1_start)
        .unwrap_or(0);
    let peak2 = first_peak_index_above(&l2[win2_start..win2_end], 0.01)
        .map(|i| i + win2_start)
        .unwrap_or(0);

    let delta_ms = (peak2 as f32 - peak1 as f32) * 1000.0 / sample_rate;
    assert!(
        (delta_ms - 10.0).abs() <= 0.15,
        "measured Decca center impulse delay delta {delta_ms} ms outside 10.0 +- 0.15 ms"
    );
    Ok(())
}

#[test]
fn outrigger_right_placement_energy_and_itd_ild_monotonicity() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 4096;
    let mut impulse = vec![0.0_f32; frames];
    impulse[0] = 1.0;

    let outrigger_only = MicMixLevels {
        close_gain: 0.0,
        decca_tree_gain: 0.0,
        outrigger_gain: 1.0,
        ambient_gain: 0.0,
        hall_decay_seconds: 1.0,
        stereo_width: 1.0,
    };
    let expr = ExpressionControlFrame {
        cc1_dynamics: 1.0,
        cc11_expression: 1.0,
        cc7_volume: 1.0,
        vibrato_depth: 0.0,
        vibrato_rate_hz: 5.0,
    };

    let xs = [-6.0_f32, -3.0, 0.0, 3.0, 6.0];
    let mut prev_ild_ratio = 0.0_f32;
    let mut prev_itd_samples = i32::MIN;

    for &x in &xs {
        let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
        dsp.set_mic_mix(outrigger_only);
        dsp.set_section_expression(0, expr);
        dsp.set_section_placement(
            0,
            SectionStagePlacement {
                stage_x_meters: x,
                stage_y_meters: 4.0,
                solo_or_mute_gain: 1.0,
            },
        );
        let (l, r, _) = dsp.render_offline(&[&impulse]);

        let rms_l = rms_energy(&l);
        let rms_r = rms_energy(&r);
        let ild_ratio = rms_r / rms_l.max(1e-9);

        let peak_l = first_peak_index_above(&l, 0.005).unwrap_or(0) as i32;
        let peak_r = first_peak_index_above(&r, 0.005).unwrap_or(0) as i32;
        let itd_l_minus_r = peak_l - peak_r;

        assert!(
            ild_ratio > prev_ild_ratio,
            "ILD ratio not monotonic at x={x}: {ild_ratio} <= {prev_ild_ratio}"
        );
        assert!(
            itd_l_minus_r > prev_itd_samples,
            "ITD not monotonic at x={x}: {itd_l_minus_r} <= {prev_itd_samples}"
        );

        let (dist_l, dist_r) = compute_outrigger_distances(x, 4.0);
        if x > 0.0 {
            assert!(dist_r < dist_l);
            assert!(rms_r > rms_l);
        }
        if (x - 6.0).abs() < 1e-4 {
            assert!(
                rms_r > rms_l * 1.8,
                "at x=+6.0m outrigger right RMS {rms_r} should significantly exceed left {rms_l}"
            );
            assert!(peak_r < peak_l);
        }

        prev_ild_ratio = ild_ratio;
        prev_itd_samples = itd_l_minus_r;
    }
    Ok(())
}

#[test]
fn close_mic_constant_power_panning_preserves_power() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 2048;
    let signal: Vec<f32> = (0..frames)
        .map(|i| 0.5 * (TAU * 440.0 * i as f32 / sample_rate).sin())
        .collect();

    let close_only = MicMixLevels {
        close_gain: 1.0,
        decca_tree_gain: 0.0,
        outrigger_gain: 0.0,
        ambient_gain: 0.0,
        hall_decay_seconds: 1.0,
        stereo_width: 1.0,
    };

    let measure_power = |x: f32| -> Result<(f32, f32, f32), StageDspError> {
        let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
        dsp.set_mic_mix(close_only);
        dsp.set_section_placement(
            0,
            SectionStagePlacement {
                stage_x_meters: x,
                stage_y_meters: 4.0,
                solo_or_mute_gain: 1.0,
            },
        );
        let (l, r, _) = dsp.render_offline(&[&signal]);
        let el = rms_energy(&l[512..]);
        let er = rms_energy(&r[512..]);
        Ok((el, er, (el * el + er * er).sqrt()))
    };

    let (l_left, r_left, p_left) = measure_power(-10.0)?;
    let (l_mid, r_mid, p_mid) = measure_power(0.0)?;
    let (l_right, r_right, p_right) = measure_power(10.0)?;

    assert!(l_left > 0.1 && r_left < 1e-4);
    assert!((l_mid - r_mid).abs() < 1e-4);
    assert!(r_right > 0.1 && l_right < 1e-4);
    assert!((p_left - p_mid).abs() / p_mid < 0.02);
    assert!((p_right - p_mid).abs() / p_mid < 0.02);
    Ok(())
}

#[test]
fn distance_air_absorption_attenuates_high_frequencies_more_at_greater_distance() {
    let sample_rate = 48_000.0_f32;
    let frames = 2048;
    let input: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f32 / sample_rate;
            0.4 * (TAU * 300.0 * t).sin() + 0.4 * (TAU * 9_000.0 * t).sin()
        })
        .collect();

    let mut near_filter = AirAbsorptionFilter::new(sample_rate);
    let mut far_filter = AirAbsorptionFilter::new(sample_rate);
    let near_out: Vec<f32> = input.iter().map(|&s| near_filter.process(s, 2.0)).collect();
    let far_out: Vec<f32> = input.iter().map(|&s| far_filter.process(s, 24.0)).collect();

    let near_hf_ratio = high_to_low_energy_ratio(&near_out[256..]);
    let far_hf_ratio = high_to_low_energy_ratio(&far_out[256..]);
    assert!(
        far_hf_ratio < near_hf_ratio * 0.75,
        "far HF ratio {far_hf_ratio} should be significantly lower than near {near_hf_ratio}"
    );
}

#[test]
fn hall_early_reflections_and_ambient_telemetry_reflect_stage_geometry() -> Result<(), StageDspError>
{
    let sample_rate = 48_000.0_f32;
    let frames = 8192;
    let mut impulse = vec![0.0_f32; frames];
    impulse[0] = 1.0;

    let ambient_only = MicMixLevels {
        close_gain: 0.0,
        decca_tree_gain: 0.0,
        outrigger_gain: 0.0,
        ambient_gain: 1.0,
        hall_decay_seconds: 1.2,
        stereo_width: 1.0,
    };

    let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
    dsp.set_mic_mix(ambient_only);
    dsp.set_section_placement(
        0,
        SectionStagePlacement {
            stage_x_meters: -6.0,
            stage_y_meters: 5.0,
            solo_or_mute_gain: 1.0,
        },
    );
    let (l, r, tel) = dsp.render_offline(&[&impulse]);

    let er_ms = compute_earliest_reflection_ms(-6.0, 5.0);
    assert!((tel.early_reflection_ms - er_ms).abs() < 1e-3);
    assert!(tel.early_reflection_ms > tel.decca_center_delay_ms);
    assert!(tel.ambient_peak_db > -60.0);

    let tail_energy_l = rms_energy(&l[2000..6000]);
    let tail_energy_r = rms_energy(&r[2000..6000]);
    assert!(tail_energy_l > 1e-4);
    assert!(tail_energy_r > 1e-4);
    Ok(())
}

#[test]
fn longer_hall_decay_produces_higher_late_tail_energy() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 24_000;
    let mut impulse = vec![0.0_f32; frames];
    impulse[0] = 1.0;

    let run_with_decay = |decay_sec: f32| -> Result<f32, StageDspError> {
        let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
        dsp.set_mic_mix(MicMixLevels {
            close_gain: 0.0,
            decca_tree_gain: 0.0,
            outrigger_gain: 0.0,
            ambient_gain: 1.0,
            hall_decay_seconds: decay_sec,
            stereo_width: 1.0,
        });
        let (l, r, _) = dsp.render_offline(&[&impulse]);
        Ok(rms_energy(&l[12_000..]) + rms_energy(&r[12_000..]))
    };

    let short_tail = run_with_decay(0.5)?;
    let long_tail = run_with_decay(4.0)?;
    assert!(
        long_tail > short_tail * 2.0,
        "long decay tail {long_tail} should clearly exceed short decay tail {short_tail}"
    );
    Ok(())
}

#[test]
fn cc1_dynamics_controls_timbre_brightness() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 4096;
    let signal: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f32 / sample_rate;
            0.35 * (TAU * 250.0 * t).sin() + 0.35 * (TAU * 6_000.0 * t).sin()
        })
        .collect();

    let close_only = MicMixLevels {
        close_gain: 1.0,
        decca_tree_gain: 0.0,
        outrigger_gain: 0.0,
        ambient_gain: 0.0,
        hall_decay_seconds: 1.0,
        stereo_width: 1.0,
    };

    let measure_hf = |cc1: f32| -> Result<f32, StageDspError> {
        let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
        dsp.set_mic_mix(close_only);
        dsp.set_section_expression(
            0,
            ExpressionControlFrame {
                cc1_dynamics: cc1,
                cc11_expression: 1.0,
                cc7_volume: 1.0,
                vibrato_depth: 0.0,
                vibrato_rate_hz: 5.0,
            },
        );
        let (l, _, _) = dsp.render_offline(&[&signal]);
        Ok(high_to_low_energy_ratio(&l[512..]))
    };

    let soft_hf = measure_hf(0.05)?;
    let loud_hf = measure_hf(0.95)?;
    assert!(
        loud_hf > soft_hf * 2.0,
        "high cc1 HF ratio {loud_hf} should be much brighter than low cc1 {soft_hf}"
    );
    Ok(())
}

#[test]
fn cc11_and_cc7_expression_scale_and_mute_output() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 2048;
    let signal: Vec<f32> = (0..frames)
        .map(|i| 0.5 * (TAU * 440.0 * i as f32 / sample_rate).sin())
        .collect();

    let close_only = MicMixLevels {
        close_gain: 1.0,
        decca_tree_gain: 0.0,
        outrigger_gain: 0.0,
        ambient_gain: 0.0,
        hall_decay_seconds: 1.0,
        stereo_width: 1.0,
    };

    let run_expr = |cc11: f32, cc7: f32| -> Result<f32, StageDspError> {
        let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
        dsp.set_mic_mix(close_only);
        dsp.set_section_expression(
            0,
            ExpressionControlFrame {
                cc1_dynamics: 1.0,
                cc11_expression: cc11,
                cc7_volume: cc7,
                vibrato_depth: 0.0,
                vibrato_rate_hz: 5.0,
            },
        );
        let (l, _, _) = dsp.render_offline(&[&signal]);
        Ok(rms_energy(&l[512..]))
    };

    let full = run_expr(1.0, 1.0)?;
    let half = run_expr(0.5, 1.0)?;
    let muted = run_expr(0.0, 1.0)?;
    let vol_zero = run_expr(1.0, 0.0)?;

    assert!((half / full - 0.5).abs() < 0.02);
    assert!(muted < 1e-6);
    assert!(vol_zero < 1e-6);
    Ok(())
}

#[test]
fn vibrato_modulation_introduces_envelope_variation() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 24_000;
    let dc_signal = vec![0.5_f32; frames];

    let close_only = MicMixLevels {
        close_gain: 1.0,
        decca_tree_gain: 0.0,
        outrigger_gain: 0.0,
        ambient_gain: 0.0,
        hall_decay_seconds: 1.0,
        stereo_width: 1.0,
    };

    let mut dry_dsp = OrchestralStageDsp::new(sample_rate, 1)?;
    dry_dsp.set_mic_mix(close_only);
    dry_dsp.set_section_expression(
        0,
        ExpressionControlFrame {
            cc1_dynamics: 1.0,
            cc11_expression: 1.0,
            cc7_volume: 1.0,
            vibrato_depth: 0.0,
            vibrato_rate_hz: 5.0,
        },
    );
    let (dry_l, _, _) = dry_dsp.render_offline(&[&dc_signal]);

    let mut vib_dsp = OrchestralStageDsp::new(sample_rate, 1)?;
    vib_dsp.set_mic_mix(close_only);
    vib_dsp.set_section_expression(
        0,
        ExpressionControlFrame {
            cc1_dynamics: 1.0,
            cc11_expression: 1.0,
            cc7_volume: 1.0,
            vibrato_depth: 1.0,
            vibrato_rate_hz: 5.0,
        },
    );
    let (vib_l, _, _) = vib_dsp.render_offline(&[&dc_signal]);

    let dry_range = dry_l[2000..]
        .iter()
        .copied()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let vib_range = vib_l[2000..]
        .iter()
        .copied()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));

    assert!((dry_range.1 - dry_range.0) < 1e-4);
    assert!((vib_range.1 - vib_range.0) > 0.03);
    Ok(())
}

#[test]
fn stereo_width_zero_collapses_to_exact_mono() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 2048;
    let signal: Vec<f32> = (0..frames)
        .map(|i| 0.4 * (TAU * 330.0 * i as f32 / sample_rate).sin())
        .collect();

    let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
    dsp.set_section_placement(
        0,
        SectionStagePlacement {
            stage_x_meters: 7.5,
            stage_y_meters: 3.0,
            solo_or_mute_gain: 1.0,
        },
    );
    dsp.set_mic_mix(MicMixLevels {
        close_gain: 0.6,
        decca_tree_gain: 0.8,
        outrigger_gain: 0.7,
        ambient_gain: 0.5,
        hall_decay_seconds: 1.5,
        stereo_width: 0.0,
    });

    let (l, r, _) = dsp.render_offline(&[&signal]);
    for i in 0..frames {
        assert!((l[i] - r[i]).abs() <= 1e-6);
    }
    Ok(())
}

#[test]
fn numerical_firewall_handles_nan_inf_denormal_and_60dbfs_impulse() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 4096;
    let mut hostile = vec![0.0_f32; frames];
    hostile[0] = f32::NAN;
    hostile[1] = f32::INFINITY;
    hostile[2] = f32::NEG_INFINITY;
    hostile[3] = 1e-35;
    hostile[4] = -1e-35;
    hostile[5] = 1_000.0;
    hostile[6] = -1_000.0;
    hostile[100] = 1e-30;

    let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
    dsp.set_section_placement(
        0,
        SectionStagePlacement {
            stage_x_meters: f32::NAN,
            stage_y_meters: f32::INFINITY,
            solo_or_mute_gain: 1.0,
        },
    );
    dsp.set_section_expression(
        0,
        ExpressionControlFrame {
            cc1_dynamics: f32::NAN,
            cc11_expression: f32::INFINITY,
            cc7_volume: 1.0,
            vibrato_depth: f32::NEG_INFINITY,
            vibrato_rate_hz: f32::NAN,
        },
    );
    dsp.set_mic_mix(MicMixLevels {
        close_gain: 2.0,
        decca_tree_gain: 2.0,
        outrigger_gain: 2.0,
        ambient_gain: 2.0,
        hall_decay_seconds: f32::INFINITY,
        stereo_width: 2.0,
    });

    let (l, r, tel) = dsp.render_offline(&[&hostile]);

    for (&sl, &sr) in l.iter().zip(r.iter()) {
        assert!(sl.is_finite() && sr.is_finite());
        assert!(sl.abs() <= OUTPUT_BOUND_LIMIT);
        assert!(sr.abs() <= OUTPUT_BOUND_LIMIT);
        assert!(sl == 0.0 || sl.abs() >= ORCHESTRAL_DENORMAL_THRESHOLD);
        assert!(sr == 0.0 || sr.abs() >= ORCHESTRAL_DENORMAL_THRESHOLD);
    }
    assert!(tel.decca_center_delay_ms.is_finite());
    assert!(tel.early_reflection_ms.is_finite());
    assert!(tel.close_peak_db.is_finite());
    assert!(tel.decca_peak_db.is_finite());
    assert!(tel.outrigger_peak_db.is_finite());
    assert!(tel.ambient_peak_db.is_finite());
    Ok(())
}

#[test]
fn deterministic_execution_is_bit_exact() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 1024;
    let sig_a: Vec<f32> = (0..frames)
        .map(|i| 0.3 * (TAU * 261.63 * i as f32 / sample_rate).sin())
        .collect();
    let sig_b: Vec<f32> = (0..frames)
        .map(|i| 0.25 * (TAU * 392.0 * i as f32 / sample_rate).sin())
        .collect();

    let run = || -> Result<_, StageDspError> {
        let mut dsp = OrchestralStageDsp::new(sample_rate, 2)?;
        dsp.set_section_placement(
            0,
            SectionStagePlacement {
                stage_x_meters: -4.0,
                stage_y_meters: 3.0,
                solo_or_mute_gain: 1.0,
            },
        );
        dsp.set_section_placement(
            1,
            SectionStagePlacement {
                stage_x_meters: 5.0,
                stage_y_meters: 6.0,
                solo_or_mute_gain: 0.9,
            },
        );
        Ok(dsp.render_offline(&[&sig_a, &sig_b]))
    };

    let (l1, r1, t1) = run()?;
    let (l2, r2, t2) = run()?;
    assert_eq!(l1, l2);
    assert_eq!(r1, r2);
    assert_eq!(t1, t2);
    Ok(())
}

#[test]
fn reset_restores_clean_state_matching_fresh_engine() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let frames = 1024;
    let signal: Vec<f32> = (0..frames)
        .map(|i| 0.4 * (TAU * 523.25 * i as f32 / sample_rate).sin())
        .collect();

    let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
    dsp.set_section_placement(
        0,
        SectionStagePlacement {
            stage_x_meters: -3.5,
            stage_y_meters: 5.0,
            solo_or_mute_gain: 1.0,
        },
    );

    let (l_first, r_first, _) = dsp.render_offline(&[&signal]);
    let _ = dsp.render_offline(&[&signal]);
    dsp.reset();
    let (l_after_reset, r_after_reset, _) = dsp.render_offline(&[&signal]);

    assert_eq!(l_first, l_after_reset);
    assert_eq!(r_first, r_after_reset);
    Ok(())
}

#[test]
fn out_of_bounds_section_index_and_mismatched_buffers_are_safe() -> Result<(), StageDspError> {
    let mut dsp = OrchestralStageDsp::new(48_000.0, 2)?;
    dsp.set_section_placement(
        99,
        SectionStagePlacement {
            stage_x_meters: 1.0,
            stage_y_meters: 2.0,
            solo_or_mute_gain: 1.0,
        },
    );
    dsp.set_section_expression(99, ExpressionControlFrame::default());

    let short_in = [0.25_f32; 16];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 32];
    let tel = dsp.process_block(&[&short_in], &mut out_l, &mut out_r);
    assert!(tel.decca_center_delay_ms.is_finite());
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    Ok(())
}

#[test]
fn rt_parameter_automation_transitions_smoothly_without_clicks() -> Result<(), StageDspError> {
    let sample_rate = 48_000.0_f32;
    let mut dsp = OrchestralStageDsp::new(sample_rate, 1)?;
    let signal = [0.4_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    dsp.set_section_placement(
        0,
        SectionStagePlacement {
            stage_x_meters: -6.0,
            stage_y_meters: 3.0,
            solo_or_mute_gain: 1.0,
        },
    );
    let _ = dsp.process_block(&[&signal], &mut out_l, &mut out_r);

    dsp.set_section_placement(
        0,
        SectionStagePlacement {
            stage_x_meters: 6.0,
            stage_y_meters: 9.0,
            solo_or_mute_gain: 1.0,
        },
    );
    let mut prev_l = out_l[BLOCK_FRAMES - 1];
    let mut max_step = 0.0_f32;
    for _ in 0..8 {
        let _ = dsp.process_block(&[&signal], &mut out_l, &mut out_r);
        for &s in &out_l {
            max_step = max_step.max((s - prev_l).abs());
            prev_l = s;
        }
    }
    assert!(
        max_step < 0.25,
        "abrupt jump {max_step} detected during RT move"
    );
    Ok(())
}
