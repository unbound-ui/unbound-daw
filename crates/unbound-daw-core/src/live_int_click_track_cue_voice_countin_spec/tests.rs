use super::*;

#[test]
fn test_presets_and_validation() {
    let stage = stage_iem_standard_config();
    assert!(stage.validate().is_ok());

    let jazz = acoustic_jazz_pickup_config();
    assert!(jazz.validate().is_ok());

    let odd = odd_meter_rehearsal_config();
    assert!(odd.validate().is_ok());

    let mut bad_sr = stage.clone();
    bad_sr.sample_rate_hz = 8000;
    let err = bad_sr.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.message_zh().contains("采样率无效"));
    }

    let mut bad_foh = stage;
    bad_foh.iem_bus_id = bad_foh.foh_bus_id.clone();
    let err_foh = bad_foh.validate();
    assert!(matches!(
        err_foh,
        Err(CueCountInError::FohSafetyViolation { .. })
    ));
}

#[test]
fn test_frames_per_beat_exact_math() {
    let frames_120_48k = frames_per_beat(48000, 120000, 4);
    assert_eq!(frames_120_48k, Ok(24000));

    let frames_60_44k = frames_per_beat(44100, 60000, 4);
    assert_eq!(frames_60_44k, Ok(44100));

    let frames_eighth = frames_per_beat(48000, 120000, 8);
    assert_eq!(frames_eighth, Ok(12000));
}

#[test]
fn test_fixed_bars_count_in_and_section_cues() {
    let cfg = stage_iem_standard_config();
    let clips = default_cue_clips(cfg.cue_language);
    let section_cues = vec![SectionCueRequest {
        bar_index: 0,
        beat_index: 0,
        clip_id: String::from("sec_intro"),
        target_bus_id: String::from("bus_iem_click"),
    }];
    let downbeat: u64 = 48000 * 4;
    let plan = match build_count_in_and_click_plan(&cfg, downbeat, 4, &section_cues, &clips) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };

    assert_eq!(plan.count_in_total_frames, 48000 * 4);
    assert_eq!(plan.count_in_start_sample, 0);
    assert_eq!(plan.song_downbeat_sample, downbeat);
    assert!(plan.foh_leak_prevented);
    assert!(verify_plan_fingerprint(&plan, plan.fingerprint).is_ok());

    let findings = audit_schedule_plan(&cfg, &plan);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].severity, AuditSeverity::Info);
    assert_eq!(findings[0].code, "AUDIT_CLEAN");

    let has_section = plan.events.iter().any(|ev| {
        ev.kind == ScheduledEventKind::CueVoiceTrigger
            && ev.cue_clip_id.as_deref() == Some("sec_intro")
    });
    assert!(has_section);
}

#[test]
fn test_foh_guard_blocks_section_cue_to_main() {
    let cfg = stage_iem_standard_config();
    let clips = default_cue_clips(cfg.cue_language);
    let bad_cues = vec![SectionCueRequest {
        bar_index: 0,
        beat_index: 0,
        clip_id: String::from("sec_chorus"),
        target_bus_id: String::from("bus_foh_main"),
    }];
    let res = build_count_in_and_click_plan(&cfg, 48000 * 4, 2, &bad_cues, &clips);
    assert!(matches!(
        res,
        Err(CueCountInError::FohSafetyViolation { .. })
    ));
}

#[test]
fn test_adaptive_tempo_ramp_and_interpolation() {
    let spec = TempoRampSpec {
        start_bpm_milli: 100000,
        target_bpm_milli: 120000,
        bars: 3,
        curve: RampCurve::Linear,
    };
    assert_eq!(interpolate_ramp_bpm_milli(&spec, 0), 100000);
    assert_eq!(interpolate_ramp_bpm_milli(&spec, 1), 110000);
    assert_eq!(interpolate_ramp_bpm_milli(&spec, 2), 120000);

    let mut cfg = stage_iem_standard_config();
    cfg.count_in_policy.mode = CountInMode::AdaptiveTempoRamp(spec);
    let clips = default_cue_clips(cfg.cue_language);
    let res = build_count_in_and_click_plan(&cfg, 48000 * 10, 2, &[], &clips);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert!(plan.count_in_total_frames > 0);
        assert!(
            plan.events
                .iter()
                .any(|e| e.kind == ScheduledEventKind::CountInComplete)
        );
    }
}

#[test]
fn test_odd_meter_subdivision_and_polyphony_cap() {
    let mut cfg = odd_meter_rehearsal_config();
    cfg.max_polyphony = 1;
    let clips = default_cue_clips(cfg.cue_language);
    let res = build_count_in_and_click_plan(&cfg, 48000 * 12, 2, &[], &clips);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert!(plan.preempted_cue_count > 0);
        let findings = audit_schedule_plan(&cfg, &plan);
        assert!(findings.iter().any(|f| f.code == "POLYPHONY_PREEMPTED"));
    }
}

#[test]
fn test_controller_state_machine_and_mute_flow() {
    let cfg = stage_iem_standard_config();
    let clips = default_cue_clips(cfg.cue_language);
    let plan = match build_count_in_and_click_plan(&cfg, 48000 * 4, 2, &[], &clips) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };

    let mut ctrl = LiveClickCueController::new();
    assert_eq!(ctrl.phase(), ControllerPhase::Idle);
    assert!(ctrl.start_count_in(0).is_err());

    assert!(ctrl.arm(plan.clone()).is_ok());
    assert_eq!(ctrl.phase(), ControllerPhase::Armed);

    assert!(ctrl.start_count_in(0).is_ok());
    assert_eq!(ctrl.phase(), ControllerPhase::CountingIn);

    let first_batch = ctrl.advance_to(24000);
    assert!(first_batch.is_ok());
    if let Ok(evs) = first_batch {
        assert!(!evs.is_empty());
    }

    assert!(ctrl.advance_to(1000).is_err());

    let after_downbeat = ctrl.advance_to(plan.song_downbeat_sample);
    assert!(after_downbeat.is_ok());
    assert_eq!(ctrl.phase(), ControllerPhase::PlayingWithClick);

    ctrl.set_click_muted(true);
    assert_eq!(ctrl.phase(), ControllerPhase::ClickMuted);
    ctrl.set_click_muted(false);
    assert_eq!(ctrl.phase(), ControllerPhase::PlayingWithClick);

    assert!(ctrl.status_summary_zh().contains("节拍器播放中"));
    ctrl.emergency_stop();
    assert_eq!(ctrl.phase(), ControllerPhase::EmergencyStopped);
    ctrl.reset();
    assert_eq!(ctrl.phase(), ControllerPhase::Idle);
}

#[test]
fn test_fingerprint_tamper_detection() {
    let cfg = acoustic_jazz_pickup_config();
    let clips = default_cue_clips(cfg.cue_language);
    let mut plan = match build_count_in_and_click_plan(&cfg, 48000 * 4, 1, &[], &clips) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let original_fp = plan.fingerprint;
    if let Some(first) = plan.events.first_mut() {
        first.sample_frame = first.sample_frame.saturating_add(7);
    }
    let check = verify_plan_fingerprint(&plan, original_fp);
    assert!(matches!(
        check,
        Err(CueCountInError::ChecksumMismatch { .. })
    ));
    let findings = audit_schedule_plan(&cfg, &plan);
    assert!(findings.iter().any(|f| f.code == "FINGERPRINT_DRIFT"));
}
