use super::{
    DualEnvelopeTransientShaper, TransientShaperConfig, TransientShaperError, db_to_linear,
    linear_to_db,
};

fn build_shaper(config: TransientShaperConfig) -> DualEnvelopeTransientShaper {
    match DualEnvelopeTransientShaper::new(config) {
        Ok(shaper) => shaper,
        Err(err) => {
            assert!(false, "初始化双包络瞬态塑形器失败: {err}");
            loop {}
        }
    }
}

fn measure_rms(samples: &[f32]) -> f32 {
    let mut sum_sq = 0.0_f32;
    let mut idx = 0usize;
    while idx < samples.len() {
        sum_sq += samples[idx] * samples[idx];
        idx += 1;
    }
    let mean = sum_sq / (samples.len().max(1) as f32);
    sqrt_approx(mean)
}

fn sqrt_approx(value: f32) -> f32 {
    if value <= 0.0 {
        return 0.0;
    }
    let mut guess = value.max(1.0e-6);
    let mut iter = 0usize;
    while iter < 12 {
        guess = 0.5 * (guess + value / guess);
        iter += 1;
    }
    guess
}

fn fill_burst_and_tail(buf: &mut [f32], amplitude: f32, silence_len: usize, hold_len: usize) {
    let mut idx = 0usize;
    while idx < buf.len() {
        let sign = if (idx / 8) % 2 == 0 { 1.0 } else { -1.0 };
        if idx < silence_len {
            buf[idx] = 0.0;
        } else if idx < silence_len + hold_len {
            buf[idx] = amplitude * sign;
        } else {
            let decay_idx = idx - (silence_len + hold_len);
            let decay = 1.0 / (1.0 + (decay_idx as f32) * 0.004);
            buf[idx] = amplitude * decay * sign;
        }
        idx += 1;
    }
}

#[test]
fn db_and_linear_roundtrip_accuracy() {
    let test_dbs = [-60.0_f32, -24.0, -6.0, 0.0, 6.0, 18.0];
    let mut idx = 0usize;
    while idx < test_dbs.len() {
        let db = test_dbs[idx];
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 0.02);
        idx += 1;
    }
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-5);
    assert!((db_to_linear(6.020_6) - 2.0).abs() < 0.005);
}

#[test]
fn attack_boost_and_cut_shape_onset_transient() {
    let mut cfg_boost = TransientShaperConfig::default();
    cfg_boost.attack_gain_db = 12.0;
    cfg_boost.soft_clip_enabled = false;
    cfg_boost.gain_smooth_ms = 0.5;

    let mut cfg_cut = cfg_boost;
    cfg_cut.attack_gain_db = -12.0;

    let mut shaper_boost = build_shaper(cfg_boost);
    let mut shaper_cut = build_shaper(cfg_cut);

    let mut buf_dry = [0.0_f32; 2_048];
    fill_burst_and_tail(&mut buf_dry, 0.25, 256, 512);

    let mut buf_boost = buf_dry;
    let mut buf_cut = buf_dry;
    shaper_boost.process_block_mono(&mut buf_boost);
    shaper_cut.process_block_mono(&mut buf_cut);

    let dry_onset_rms = measure_rms(&buf_dry[256..512]);
    let boost_onset_rms = measure_rms(&buf_boost[256..512]);
    let cut_onset_rms = measure_rms(&buf_cut[256..512]);

    assert!(boost_onset_rms > dry_onset_rms * 1.25);
    assert!(cut_onset_rms < dry_onset_rms * 0.85);
}

#[test]
fn sustain_boost_and_cut_shape_decay_tail() {
    let mut cfg_boost = TransientShaperConfig::default();
    cfg_boost.sustain_gain_db = 12.0;
    cfg_boost.soft_clip_enabled = false;
    cfg_boost.gain_smooth_ms = 1.0;

    let mut cfg_cut = cfg_boost;
    cfg_cut.sustain_gain_db = -12.0;

    let mut shaper_boost = build_shaper(cfg_boost);
    let mut shaper_cut = build_shaper(cfg_cut);

    let mut buf_dry = [0.0_f32; 6_000];
    fill_burst_and_tail(&mut buf_dry, 0.25, 128, 1_500);

    let mut buf_boost = buf_dry;
    let mut buf_cut = buf_dry;
    shaper_boost.process_block_mono(&mut buf_boost);
    shaper_cut.process_block_mono(&mut buf_cut);

    let dry_tail_rms = measure_rms(&buf_dry[2_200..5_500]);
    let boost_tail_rms = measure_rms(&buf_boost[2_200..5_500]);
    let cut_tail_rms = measure_rms(&buf_cut[2_200..5_500]);

    assert!(boost_tail_rms > dry_tail_rms * 1.15);
    assert!(cut_tail_rms < dry_tail_rms * 0.88);
}

#[test]
fn log_domain_detection_is_level_independent() {
    let mut cfg = TransientShaperConfig::default();
    cfg.attack_gain_db = 10.0;
    cfg.sustain_gain_db = -8.0;
    cfg.soft_clip_enabled = false;

    let mut shaper_loud = build_shaper(cfg);
    let mut shaper_quiet = build_shaper(cfg);

    let mut peak_attack_loud = 0.0_f32;
    let mut peak_attack_quiet = 0.0_f32;
    let mut peak_sustain_loud = 0.0_f32;
    let mut peak_sustain_quiet = 0.0_f32;

    let mut buf_loud = [0.0_f32; 4_096];
    let mut buf_quiet = [0.0_f32; 4_096];
    fill_burst_and_tail(&mut buf_loud, 0.4, 128, 1_024);
    fill_burst_and_tail(&mut buf_quiet, 0.05, 128, 1_024);

    let mut idx = 0usize;
    while idx < buf_loud.len() {
        let _ = shaper_loud.process_sample_mono(buf_loud[idx]);
        let _ = shaper_quiet.process_sample_mono(buf_quiet[idx]);
        let tl = shaper_loud.telemetry();
        let tq = shaper_quiet.telemetry();
        if tl.attack_diff_left_db > peak_attack_loud {
            peak_attack_loud = tl.attack_diff_left_db;
        }
        if tq.attack_diff_left_db > peak_attack_quiet {
            peak_attack_quiet = tq.attack_diff_left_db;
        }
        if tl.sustain_diff_left_db > peak_sustain_loud {
            peak_sustain_loud = tl.sustain_diff_left_db;
        }
        if tq.sustain_diff_left_db > peak_sustain_quiet {
            peak_sustain_quiet = tq.sustain_diff_left_db;
        }
        idx += 1;
    }

    assert!(peak_attack_loud > 3.0);
    assert!(peak_sustain_loud > 1.5);
    assert!((peak_attack_loud - peak_attack_quiet).abs() < 0.05);
    assert!((peak_sustain_loud - peak_sustain_quiet).abs() < 0.05);
}

#[test]
fn stereo_link_matches_gains_while_unlinked_stays_independent() {
    let mut cfg_linked = TransientShaperConfig::default();
    cfg_linked.attack_gain_db = 12.0;
    cfg_linked.stereo_link = 1.0;
    cfg_linked.soft_clip_enabled = false;

    let mut cfg_unlinked = cfg_linked;
    cfg_unlinked.stereo_link = 0.0;

    let mut shaper_linked = build_shaper(cfg_linked);
    let mut shaper_unlinked = build_shaper(cfg_unlinked);

    let mut left_a = [0.0_f32; 512];
    let mut right_a = [0.0_f32; 512];
    fill_burst_and_tail(&mut left_a, 0.5, 64, 256);

    let mut left_b = left_a;
    let mut right_b = right_a;

    assert!(
        shaper_linked
            .process_block_stereo(&mut left_a, &mut right_a)
            .is_ok()
    );
    assert!(
        shaper_unlinked
            .process_block_stereo(&mut left_b, &mut right_b)
            .is_ok()
    );

    let tel_linked = shaper_linked.telemetry();
    let tel_unlinked = shaper_unlinked.telemetry();

    assert!((tel_linked.applied_gain_left_db - tel_linked.applied_gain_right_db).abs() < 1.0e-5);
    assert!(tel_unlinked.applied_gain_left_db > 0.5);
    assert!(tel_unlinked.applied_gain_right_db.abs() < 1.0e-5);
}

#[test]
fn soft_clip_prevents_overshoot_and_preserves_quiet_linearity() {
    let mut cfg = TransientShaperConfig::default();
    cfg.attack_gain_db = 24.0;
    cfg.output_gain_db = 12.0;
    cfg.soft_clip_enabled = true;
    cfg.soft_clip_ceiling_db = -1.0;

    let ceiling_lin = db_to_linear(-1.0);
    let mut shaper = build_shaper(cfg);

    let mut idx = 0usize;
    let mut saw_clip = false;
    while idx < 512 {
        let input = if idx < 32 { 0.0 } else { 0.95 };
        let out = shaper.process_sample_mono(input);
        assert!(out.is_finite());
        assert!(out.abs() <= ceiling_lin + 1.0e-5);
        if shaper.telemetry().soft_clip_engaged {
            saw_clip = true;
        }
        idx += 1;
    }
    assert!(saw_clip);

    let mut cfg_quiet = TransientShaperConfig::default();
    cfg_quiet.soft_clip_enabled = true;
    cfg_quiet.soft_clip_ceiling_db = 0.0;
    let mut shaper_quiet = build_shaper(cfg_quiet);
    let out_quiet = shaper_quiet.process_sample_mono(0.2);
    assert!((out_quiet - 0.2).abs() < 1.0e-5);
    assert!(!shaper_quiet.telemetry().soft_clip_engaged);
}

#[test]
fn non_finite_inputs_and_reset_remain_safe() {
    let mut shaper = build_shaper(TransientShaperConfig::default());
    let out_nan = shaper.process_sample_mono(f32::NAN);
    let out_inf = shaper.process_sample_mono(f32::INFINITY);
    let (out_l, out_r) = shaper.process_frame_stereo(f32::NEG_INFINITY, 0.25);

    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert!(out_l.is_finite());
    assert!(out_r.is_finite());

    shaper.reset();
    let tel = shaper.telemetry();
    assert_eq!(tel.attack_diff_left_db, 0.0);
    assert_eq!(tel.sustain_diff_left_db, 0.0);
    assert_eq!(tel.applied_gain_left_db, 0.0);
}

#[test]
fn invalid_configs_and_mismatched_buffers_return_chinese_errors() {
    let mut bad_sr = TransientShaperConfig::default();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        DualEnvelopeTransientShaper::new(bad_sr).err(),
        Some(TransientShaperError::InvalidSampleRate)
    );
    assert!(
        TransientShaperError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let mut bad_attack_order = TransientShaperConfig::default();
    bad_attack_order.fast_attack_ms = 20.0;
    bad_attack_order.slow_attack_ms = 10.0;
    assert_eq!(
        DualEnvelopeTransientShaper::new(bad_attack_order).err(),
        Some(TransientShaperError::InvalidAttackOrder)
    );
    assert!(
        TransientShaperError::InvalidAttackOrder
            .message()
            .contains("快包络起音时间")
    );

    let mut bad_sustain_order = TransientShaperConfig::default();
    bad_sustain_order.fast_sustain_release_ms = 300.0;
    bad_sustain_order.slow_sustain_release_ms = 100.0;
    assert_eq!(
        DualEnvelopeTransientShaper::new(bad_sustain_order).err(),
        Some(TransientShaperError::InvalidSustainOrder)
    );

    let mut bad_link = TransientShaperConfig::default();
    bad_link.stereo_link = 1.5;
    assert_eq!(
        DualEnvelopeTransientShaper::new(bad_link).err(),
        Some(TransientShaperError::InvalidStereoLink)
    );

    let mut bad_ceiling = TransientShaperConfig::default();
    bad_ceiling.soft_clip_ceiling_db = 1.0;
    assert_eq!(
        DualEnvelopeTransientShaper::new(bad_ceiling).err(),
        Some(TransientShaperError::InvalidSoftClipCeilingDb)
    );

    let mut shaper = build_shaper(TransientShaperConfig::default());
    let mut left = [0.0_f32; 8];
    let mut right = [0.0_f32; 4];
    assert_eq!(
        shaper.process_block_stereo(&mut left, &mut right),
        Err(TransientShaperError::StereoBufferLengthMismatch)
    );
    assert!(
        TransientShaperError::StereoBufferLengthMismatch
            .message()
            .contains("长度不一致")
    );
}
