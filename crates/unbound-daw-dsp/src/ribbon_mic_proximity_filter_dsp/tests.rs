use super::*;

fn build_filter(config: RibbonProximityFilterConfig) -> Option<RibbonProximityFilter> {
    match RibbonProximityFilter::new(config) {
        Ok(filter) => Some(filter),
        Err(_) => None,
    }
}

fn measure_sine_rms(
    filter: &mut RibbonProximityFilter,
    sample_rate_hz: f32,
    freq_hz: f32,
    total_frames: usize,
    skip_frames: usize,
) -> f32 {
    let mut sum_sq = 0.0f64;
    let mut count = 0usize;
    let mut idx = 0usize;
    while idx < total_frames {
        let phase = 2.0 * PI_F64 * (freq_hz as f64) * (idx as f64) / (sample_rate_hz as f64);
        let input = (0.25 * sin_f64(phase)) as f32;
        let out = filter.process_sample(input) as f64;
        if idx >= skip_frames {
            sum_sq += out * out;
            count += 1;
        }
        idx += 1;
    }
    if count == 0 {
        0.0
    } else {
        sqrt_f64(sum_sq / (count as f64)) as f32
    }
}

#[test]
fn validates_parameters_and_chinese_errors() {
    let mut cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 2_000.0;
    assert_eq!(
        cfg.validate(),
        Err(RibbonProximityFilterError::InvalidSampleRate)
    );
    assert!(
        RibbonProximityFilterError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    cfg.distance_m = 0.005;
    assert_eq!(
        cfg.validate(),
        Err(RibbonProximityFilterError::InvalidDistanceRange)
    );
    assert!(
        RibbonProximityFilterError::InvalidDistanceRange
            .message_zh()
            .contains("距离")
    );

    cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    cfg.shelf_base_hz = 900.0;
    assert_eq!(
        cfg.validate(),
        Err(RibbonProximityFilterError::InvalidShelfFrequency)
    );

    cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    cfg.shelf_slope = 3.0;
    assert_eq!(
        cfg.validate(),
        Err(RibbonProximityFilterError::InvalidShelfSlope)
    );

    cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    cfg.rumble_cutoff_hz = 500.0;
    assert_eq!(
        cfg.validate(),
        Err(RibbonProximityFilterError::InvalidRumbleCutoff)
    );

    cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    cfg.mix = 1.25;
    assert_eq!(cfg.validate(), Err(RibbonProximityFilterError::InvalidMix));

    cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    cfg.output_trim_db = -24.0;
    assert_eq!(
        cfg.validate(),
        Err(RibbonProximityFilterError::InvalidTrimDb)
    );

    cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    cfg.bypass_ramp_ms = 500.0;
    assert_eq!(
        cfg.validate(),
        Err(RibbonProximityFilterError::InvalidSmoothingMs)
    );

    cfg = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    cfg.shelf_freq_tracking = -0.1;
    assert_eq!(
        cfg.validate(),
        Err(RibbonProximityFilterError::InvalidTrackingAmount)
    );
}

#[test]
fn distance_mapping_monotonicity_and_pattern_order() {
    let close = RibbonProximityFilterConfig::close_vocal_compensate(48_000.0);
    let mut mid = close;
    mid.distance_m = 0.25;
    let mut far = close;
    far.distance_m = 0.65;
    let mut cardioid = close;
    cardioid.pattern = RibbonPolarPattern::Cardioid;

    let snap_close = map_distance_parameters(&close);
    let snap_mid = map_distance_parameters(&mid);
    let snap_far = map_distance_parameters(&far);
    let snap_cardioid = map_distance_parameters(&cardioid);

    assert!(snap_close.normalized_proximity > snap_mid.normalized_proximity);
    assert_eq!(snap_far.normalized_proximity, 0.0);
    assert!(snap_close.raw_boost_db > snap_mid.raw_boost_db);
    assert!(snap_close.raw_boost_db > snap_cardioid.raw_boost_db);
    assert!(snap_close.applied_shelf_db < snap_mid.applied_shelf_db);
    assert!(snap_close.mapped_shelf_hz > snap_far.mapped_shelf_hz);
}

#[test]
fn low_shelf_compensation_attenuates_and_simulate_boosts_lows() {
    let sr = 48_000.0;
    let mut comp_cfg = RibbonProximityFilterConfig::close_vocal_compensate(sr);
    comp_cfg.rumble_slope = RumbleSlope::Off;
    let mut sim_cfg = RibbonProximityFilterConfig::broadcast_warm_simulate(sr);
    sim_cfg.rumble_slope = RumbleSlope::Off;
    let mut dry_cfg = comp_cfg;
    dry_cfg.bypassed = true;

    let (Some(mut comp), Some(mut sim), Some(mut dry)) = (
        build_filter(comp_cfg),
        build_filter(sim_cfg),
        build_filter(dry_cfg),
    ) else {
        assert!(false);
        return;
    };

    let comp_low = measure_sine_rms(&mut comp, sr, 90.0, 6_000, 2_000);
    let sim_low = measure_sine_rms(&mut sim, sr, 90.0, 6_000, 2_000);
    let dry_low = measure_sine_rms(&mut dry, sr, 90.0, 6_000, 2_000);

    assert!(comp_low < dry_low * 0.75);
    assert!(sim_low > dry_low * 1.2);
}

#[test]
fn rumble_hpf_slopes_increase_sub_bass_attenuation() {
    let sr = 48_000.0;
    let mut cfg_off = RibbonProximityFilterConfig::close_vocal_compensate(sr);
    cfg_off.mode = ProximityFilterMode::ManualTrim;
    cfg_off.manual_shelf_db = 0.0;
    cfg_off.rumble_cutoff_hz = 100.0;
    cfg_off.rumble_slope = RumbleSlope::Off;

    let mut cfg_6 = cfg_off;
    cfg_6.rumble_slope = RumbleSlope::Slope6dB;
    let mut cfg_12 = cfg_off;
    cfg_12.rumble_slope = RumbleSlope::Slope12dB;
    let mut cfg_24 = cfg_off;
    cfg_24.rumble_slope = RumbleSlope::Slope24dB;

    let (Some(mut f_off), Some(mut f_6), Some(mut f_12), Some(mut f_24)) = (
        build_filter(cfg_off),
        build_filter(cfg_6),
        build_filter(cfg_12),
        build_filter(cfg_24),
    ) else {
        assert!(false);
        return;
    };

    let rms_off = measure_sine_rms(&mut f_off, sr, 35.0, 8_000, 3_000);
    let rms_6 = measure_sine_rms(&mut f_6, sr, 35.0, 8_000, 3_000);
    let rms_12 = measure_sine_rms(&mut f_12, sr, 35.0, 8_000, 3_000);
    let rms_24 = measure_sine_rms(&mut f_24, sr, 35.0, 8_000, 3_000);

    assert!(rms_off > rms_6);
    assert!(rms_6 > rms_12);
    assert!(rms_12 > rms_24);
}

#[test]
fn bypass_transitions_smoothly_without_step_discontinuity() {
    let sr = 48_000.0;
    let mut cfg = RibbonProximityFilterConfig::close_vocal_compensate(sr);
    cfg.bypass_ramp_ms = 20.0;
    let Some(mut filter) = build_filter(cfg) else {
        assert!(false);
        return;
    };

    let mut prev = 0.0f32;
    let mut i = 0usize;
    while i < 1_000 {
        prev = filter.process_sample(0.4);
        i += 1;
    }

    filter.set_bypassed(true);
    assert!(filter.is_bypass_transitioning());
    let first_after_toggle = filter.process_sample(0.4);
    assert!(abs_f32(first_after_toggle - prev) < 0.02);

    let mut max_step = 0.0f32;
    let mut last = first_after_toggle;
    let mut settled_out = 0.0f32;
    let mut j = 0usize;
    while j < 20_000 {
        let out = filter.process_sample(0.4);
        let step = abs_f32(out - last);
        if step > max_step {
            max_step = step;
        }
        last = out;
        settled_out = out;
        j += 1;
    }

    assert!(max_step < 0.02);
    assert!(!filter.is_bypass_transitioning());
    assert!(abs_f32(settled_out - 0.4) < 1.0e-5);
    assert!(filter.telemetry().bypassed_frames > 0);
}

#[test]
fn reset_restores_bit_exact_initial_state() {
    let sr = 48_000.0;
    let cfg = RibbonProximityFilterConfig::close_vocal_compensate(sr);
    let (Some(mut fresh), Some(mut dirty)) = (build_filter(cfg), build_filter(cfg)) else {
        assert!(false);
        return;
    };

    let mut warmup = [0.0f32; 512];
    let mut idx = 0usize;
    while idx < warmup.len() {
        let phase = 2.0 * PI_F64 * 110.0 * (idx as f64) / (sr as f64);
        warmup[idx] = (0.5 * sin_f64(phase)) as f32;
        idx += 1;
    }
    dirty.process_mono_in_place(&mut warmup);
    dirty.set_bypassed(true);
    let _ = dirty.process_sample(0.3);
    dirty.set_bypassed(false);
    dirty.reset();

    let mut probe = 0usize;
    while probe < 256 {
        let phase = 2.0 * PI_F64 * 140.0 * (probe as f64) / (sr as f64);
        let sample = (0.3 * sin_f64(phase)) as f32;
        let a = fresh.process_sample(sample);
        let b = dirty.process_sample(sample);
        assert_eq!(a.to_bits(), b.to_bits());
        probe += 1;
    }
    assert_eq!(
        fresh.telemetry().processed_frames,
        dirty.telemetry().processed_frames
    );
}

#[test]
fn stereo_processing_checks_length_and_sanitizes_non_finite() {
    let sr = 48_000.0;
    let cfg = RibbonProximityFilterConfig::close_vocal_compensate(sr);
    let Some(mut filter) = build_filter(cfg) else {
        assert!(false);
        return;
    };

    let mut left = [0.2f32, f32::NAN, -0.2, f32::INFINITY];
    let mut bad_right = [0.2f32, 0.1];
    assert_eq!(
        filter.process_stereo_in_place(&mut left, &mut bad_right),
        Err(RibbonProximityFilterError::StereoLengthMismatch)
    );

    let mut right = [0.2f32, 0.0, -0.2, 0.0];
    assert!(
        filter
            .process_stereo_in_place(&mut left, &mut right)
            .is_ok()
    );
    assert!(left[1].is_finite());
    assert!(left[3].is_finite());
    assert!(filter.telemetry().sanitized_non_finite >= 2);
    assert_eq!(filter.telemetry().processed_frames, 4);
}
