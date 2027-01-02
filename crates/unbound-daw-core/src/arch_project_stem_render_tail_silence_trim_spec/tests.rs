use super::*;
use core::f64::consts::TAU;

fn make_tone_with_decay(
    sample_rate_hz: u32,
    channels: u16,
    lead_silence_ms: f64,
    active_ms: f64,
    decay_ms: f64,
    tail_silence_ms: f64,
    freq_hz: f64,
    amp: f64,
    dc_bias: f64,
) -> (Vec<f64>, u64, u64) {
    let lead_f = ms_to_frames(lead_silence_ms, sample_rate_hz) as usize;
    let active_f = ms_to_frames(active_ms, sample_rate_hz) as usize;
    let decay_f = ms_to_frames(decay_ms, sample_rate_hz) as usize;
    let tail_f = ms_to_frames(tail_silence_ms, sample_rate_hz) as usize;
    let total_f = lead_f + active_f + decay_f + tail_f;
    let ch = channels as usize;
    let mut out = Vec::with_capacity(total_f * ch);

    for f in 0..total_f {
        let env = if f < lead_f {
            0.0
        } else if f < lead_f + active_f {
            amp
        } else if f < lead_f + active_f + decay_f {
            let p = ((f - lead_f - active_f) as f64) / (decay_f.max(1) as f64);
            amp * 10.0_f64.powf((-90.0 * p) / 20.0)
        } else {
            0.0
        };
        let phase = TAU * freq_hz * (f as f64) / (sample_rate_hz as f64);
        let sample = env * phase.sin() + dc_bias;
        for _ in 0..ch {
            out.push(sample);
        }
    }

    (out, lead_f as u64, (lead_f + active_f) as u64)
}

#[test]
fn test_reverb_tail_detection_and_silence_trimming() {
    let sr = 48_000;
    let (samples, nom_start, nom_end) =
        make_tone_with_decay(sr, 2, 0.0, 200.0, 600.0, 1_200.0, 440.0, 0.5, 0.0);
    let stem_id = match StemId::new("stem_vocal_reverb") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let buffer = match StemAudioBuffer::new(
        stem_id,
        StemRole::Vocal,
        sr,
        2,
        nom_start,
        nom_end,
        samples,
        None,
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let policy = match StemTailTrimPolicy::preset_stem_export_standard(sr) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let plan = match plan_stem_tail_trim(&buffer, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(!plan.is_all_silent);
    assert!(plan.trim_end_frame > nom_end);
    assert!(plan.trim_end_frame < buffer.total_frames());
    assert!(plan.trailing_trimmed_frames > 0);
    assert!(plan.fade_out_frames > 0);
    assert!(plan.tail_profile.tail_extension_ms > 200.0);
    assert!(plan.tail_profile.estimated_rt60_ms.is_some());
    assert!(plan.plan_fingerprint.starts_with("tail-v1:"));

    let trimmed = match apply_trim_plan(&buffer, &plan) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(trimmed.output_frames, plan.output_frames());
    assert_eq!(
        trimmed.interleaved_samples.len(),
        (plan.output_frames() as usize) * 2
    );
    let last_l = trimmed.interleaved_samples[trimmed.interleaved_samples.len() - 2];
    let last_r = trimmed.interleaved_samples[trimmed.interleaved_samples.len() - 1];
    assert_eq!(last_l, 0.0);
    assert_eq!(last_r, 0.0);
    assert!(trimmed.pcm_fingerprint.starts_with("pcm-v1:"));
}

#[test]
fn test_dc_offset_compensation_prevents_false_infinite_tail() {
    let sr = 48_000;
    let (samples, nom_start, nom_end) =
        make_tone_with_decay(sr, 1, 0.0, 100.0, 150.0, 800.0, 330.0, 0.5, 0.02);
    let stem_id = match StemId::new("stem_dc_bias") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let buffer = match StemAudioBuffer::new(
        stem_id,
        StemRole::Bass,
        sr,
        1,
        nom_start,
        nom_end,
        samples,
        None,
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let policy_comp = match StemTailTrimPolicy::preset_stem_export_standard(sr) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let plan_comp = match plan_stem_tail_trim(&buffer, &policy_comp) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(plan_comp.tail_profile.dc_offset_warning);
    assert!(plan_comp.trim_end_frame < buffer.total_frames());
    assert!(
        plan_comp
            .warnings
            .iter()
            .any(|w| matches!(w, TrimWarning::DcOffsetDetected { .. }))
    );

    let mut policy_no_comp = policy_comp;
    policy_no_comp.window.dc_offset_compensate = false;
    let plan_no_comp = match plan_stem_tail_trim(&buffer, &policy_no_comp) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(plan_no_comp.trim_end_frame, buffer.total_frames());
}

#[test]
fn test_max_tail_cap_with_forced_fade_out() {
    let sr = 48_000;
    let (samples, nom_start, nom_end) =
        make_tone_with_decay(sr, 2, 0.0, 100.0, 1_500.0, 200.0, 220.0, 0.6, 0.0);
    let stem_id = match StemId::new("stem_infinite_delay") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let buffer = match StemAudioBuffer::new(
        stem_id,
        StemRole::EffectsReturn,
        sr,
        2,
        nom_start,
        nom_end,
        samples,
        None,
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let mut policy = match StemTailTrimPolicy::preset_stem_export_standard(sr) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    policy.guard.max_tail_extension_ms = 300.0;
    policy.guard.snap_mode = BoundarySnapMode::ExactSample;
    policy.guard.tail_cap_behavior = TailCapBehavior::ClampWithFadeOut;

    let plan = match plan_stem_tail_trim(&buffer, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let max_cap_frame = nom_end + ms_to_frames(300.0, sr);
    assert!(plan.tail_profile.capped_by_max_tail);
    assert_eq!(plan.trim_end_frame, max_cap_frame);
    assert!(plan.fade_out_frames > 0);
    assert!(
        plan.warnings
            .iter()
            .any(|w| matches!(w, TrimWarning::MaxTailCapReached { .. }))
    );
}

#[test]
fn test_leading_and_trailing_tight_trim_for_sfx() {
    let sr = 48_000;
    let (samples, _, nom_end) =
        make_tone_with_decay(sr, 1, 200.0, 100.0, 120.0, 400.0, 880.0, 0.7, 0.0);
    let stem_id = match StemId::new("sfx_hit_01") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let buffer =
        match StemAudioBuffer::new(stem_id, StemRole::Custom, sr, 1, 0, nom_end, samples, None) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };

    let policy = match StemTailTrimPolicy::preset_sfx_tight_trim(sr) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let plan = match plan_stem_tail_trim(&buffer, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(plan.leading_trimmed_frames > 0);
    assert!(plan.trailing_trimmed_frames > 0);
    assert!(plan.fade_in_frames > 0);
    assert!(plan.fade_out_frames > 0);
    assert!(plan.output_frames() < buffer.total_frames());
}

#[test]
fn test_full_silence_policies_all_variants() {
    let sr = 48_000;
    let total_frames = ms_to_frames(500.0, sr) as usize;
    let samples = vec![0.0_f64; total_frames];
    let nom_end = ms_to_frames(300.0, sr);
    let stem_id = match StemId::new("stem_empty_track") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let buffer = match StemAudioBuffer::new(
        stem_id,
        StemRole::Ambience,
        sr,
        1,
        0,
        nom_end,
        samples,
        None,
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let mut policy = match StemTailTrimPolicy::preset_stem_export_standard(sr) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    policy.guard.full_silence_policy = FullSilencePolicy::KeepNominalRange;
    let p_nom = match plan_stem_tail_trim(&buffer, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(p_nom.is_all_silent);
    assert_eq!(p_nom.trim_start_frame, 0);
    assert_eq!(p_nom.trim_end_frame, nom_end);

    policy.guard.full_silence_policy = FullSilencePolicy::KeepMinimalFrame;
    let p_min = match plan_stem_tail_trim(&buffer, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(p_min.output_frames(), 1);

    policy.guard.full_silence_policy = FullSilencePolicy::EmitEmptyMarker;
    let p_empty = match plan_stem_tail_trim(&buffer, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(p_empty.output_frames(), 0);

    policy.guard.full_silence_policy = FullSilencePolicy::RejectAsError;
    let res = plan_stem_tail_trim(&buffer, &policy);
    assert!(matches!(
        res,
        Err(TailTrimError::FullSilenceRejected { .. })
    ));
    if let Err(err) = res {
        assert!(err.message_zh().contains("静音门限"));
    }
}

#[test]
fn test_batch_session_sync_group_locks_to_longest_tail() {
    let sr = 48_000;
    let (dry_samples, s1, e1) =
        make_tone_with_decay(sr, 2, 0.0, 200.0, 100.0, 1_000.0, 220.0, 0.5, 0.0);
    let (wet_samples, s2, e2) =
        make_tone_with_decay(sr, 2, 0.0, 200.0, 600.0, 500.0, 440.0, 0.5, 0.0);

    let id_dry = match StemId::new("drums_dry") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let id_wet = match StemId::new("drums_room_fx") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let buf_dry = match StemAudioBuffer::new(
        id_dry.clone(),
        StemRole::Drums,
        sr,
        2,
        s1,
        e1,
        dry_samples,
        Some(String::from("drum_kit_bus")),
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let buf_wet = match StemAudioBuffer::new(
        id_wet.clone(),
        StemRole::EffectsReturn,
        sr,
        2,
        s2,
        e2,
        wet_samples,
        Some(String::from("drum_kit_bus")),
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let default_policy = match StemTailTrimPolicy::preset_stem_export_standard(sr) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut session = match BatchStemRenderSession::new(default_policy) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(
        session
            .set_group_sync_mode("drum_kit_bus", StemGroupSyncMode::LockToLongestTail)
            .is_ok()
    );
    assert!(session.add_stem(buf_dry).is_ok());
    assert!(session.add_stem(buf_wet).is_ok());

    let report = match session.plan_all() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let dry_plan = match report.plans.get(&id_dry) {
        Some(p) => p,
        None => {
            assert!(false, "missing dry plan");
            return;
        }
    };
    let wet_plan = match report.plans.get(&id_wet) {
        Some(p) => p,
        None => {
            assert!(false, "missing wet plan");
            return;
        }
    };

    assert_eq!(dry_plan.trim_end_frame, wet_plan.trim_end_frame);
    assert!(
        dry_plan
            .warnings
            .iter()
            .any(|w| matches!(w, TrimWarning::SyncGroupExtendedTail { .. }))
    );
    assert!(report.session_fingerprint.starts_with("batch-tail-v1:"));
    assert!(report.estimated_saved_bytes_pcm24 > 0);
    assert!(report.estimated_saved_bytes_f32 > report.estimated_saved_bytes_pcm24);

    let outputs = match session.execute_all() {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(outputs.len(), 2);
}

#[test]
fn test_bar_grid_quantize_and_block_align_modes() {
    let sr = 48_000;
    let (samples, nom_start, nom_end) =
        make_tone_with_decay(sr, 1, 0.0, 500.0, 200.0, 1_800.0, 440.0, 0.5, 0.0);
    let stem_id = match StemId::new("loop_synth") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let buffer = match StemAudioBuffer::new(
        stem_id,
        StemRole::Synth,
        sr,
        1,
        nom_start,
        nom_end,
        samples,
        None,
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let policy_bar = match StemTailTrimPolicy::preset_loop_seamless(sr, 120.0, 4) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let plan_bar = match plan_stem_tail_trim(&buffer, &policy_bar) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let bar_frames = 96_000_u64;
    assert_eq!(plan_bar.trim_end_frame % bar_frames, 0);

    let mut policy_block = policy_bar;
    policy_block.guard.snap_mode = BoundarySnapMode::FrameBlockAlign;
    policy_block.guard.snap_block_frames = 512;
    let plan_block = match plan_stem_tail_trim(&buffer, &policy_block) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(plan_block.trim_end_frame % 512, 0);
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let err_id = StemId::new("   ");
    assert!(err_id.is_err());
    if let Err(e) = err_id {
        assert!(e.message_zh().contains("分轨标识"));
    }

    let err_sr = StemTailTrimPolicy::preset_mastering_strict(1_000);
    assert!(err_sr.is_err());
    if let Err(e) = err_sr {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut bad_policy = match StemTailTrimPolicy::preset_stem_export_standard(48_000) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    bad_policy.threshold.silence_threshold_dbfs = -10.0;
    bad_policy.threshold.reopen_hysteresis_db = 15.0;
    let err_hyst = bad_policy.validate();
    assert!(matches!(
        err_hyst,
        Err(TailTrimError::InvalidHysteresis { .. })
    ));
    if let Err(e) = err_hyst {
        assert!(e.message_zh().contains("迟滞"));
    }

    let id = match StemId::new("nan_stem") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let err_nan = StemAudioBuffer::new(
        id,
        StemRole::Master,
        48_000,
        2,
        0,
        1,
        vec![0.0, f64::NAN],
        None,
    );
    assert!(matches!(
        err_nan,
        Err(TailTrimError::NonFiniteSample { .. })
    ));
    if let Err(e) = err_nan {
        assert!(e.message_zh().contains("非有限浮点值"));
    }
}

#[test]
fn test_fade_curves_and_dbfs_roundtrip() {
    let linear = dbfs_to_linear(-20.0);
    assert!((linear - 0.1).abs() < 1e-12);
    let db = linear_to_dbfs(linear);
    assert!((db - (-20.0)).abs() < 1e-9);
    assert_eq!(linear_to_dbfs(0.0), -160.0);

    for shape in [
        FadeCurveShape::Linear,
        FadeCurveShape::EqualPowerSine,
        FadeCurveShape::ExponentialDecay,
        FadeCurveShape::SCurveSmoothstep,
    ] {
        assert!((shape.gain_at(0.0, true) - 0.0).abs() < 1e-9);
        assert!((shape.gain_at(1.0, true) - 1.0).abs() < 1e-9);
        assert!((shape.gain_at(0.0, false) - 1.0).abs() < 1e-9);
        assert!((shape.gain_at(1.0, false) - 0.0).abs() < 1e-9);
    }
    assert_eq!(StemRole::EffectsReturn.label_zh(), "效果返回轨");
}
