use super::{
    AdsrEnvelopeVoice, AdsrSpec, AdsrSpecError, AdsrStageCurves, AttackTimeScaling, CurveShape,
    EnvelopeStage, LegatoPolicy, NotePriority, PolyAllocationKind, PolyphonicAdsrPool,
    ReleaseOutcome, RetriggerMode, StealProtectionSpec, TriggerOutcome, VelocityModulationSpec,
    VoiceStealStrategy,
};

fn build_voice(spec: AdsrSpec) -> AdsrEnvelopeVoice {
    match AdsrEnvelopeVoice::new(spec) {
        Ok(voice) => voice,
        Err(err) => {
            assert!(false, "创建包络声部失败：{err}");
            loop {}
        }
    }
}

fn build_pool(spec: AdsrSpec, max_voices: usize) -> PolyphonicAdsrPool {
    match PolyphonicAdsrPool::new(spec, max_voices) {
        Ok(pool) => pool,
        Err(err) => {
            assert!(false, "创建复音声部池失败：{err}");
            loop {}
        }
    }
}

#[test]
fn curve_shapes_satisfy_endpoints_and_monotonic_ordering() {
    let linear = CurveShape::Linear;
    let expo = CurveShape::Exponential { tension: 4.0 };
    let log = CurveShape::Logarithmic { tension: 4.0 };

    for shape in [linear, expo, log] {
        assert!((shape.evaluate(0.0) - 0.0).abs() <= 1e-12);
        assert!((shape.evaluate(1.0) - 1.0).abs() <= 1e-12);
        let mut prev = 0.0;
        for step in 1..=20 {
            let t = step as f64 / 20.0;
            let val = shape.evaluate(t);
            assert!(val >= prev, "曲率输出必须单调不减");
            prev = val;
        }
    }

    let mid_linear = linear.evaluate(0.5);
    let mid_expo = expo.evaluate(0.5);
    let mid_log = log.evaluate(0.5);
    assert!(mid_expo < mid_linear, "指数曲率中点应低于线性曲率");
    assert!(mid_log > mid_linear, "对数曲率中点应高于线性曲率");
}

#[test]
fn adsr_full_lifecycle_reaches_all_stages_and_truncates_to_idle() {
    let spec = AdsrSpec {
        sample_rate_hz: 10_000.0,
        attack_ms: 20.0,
        decay_ms: 30.0,
        sustain_level: 0.6,
        release_ms: 40.0,
        curves: AdsrStageCurves {
            attack: CurveShape::Logarithmic { tension: 2.5 },
            decay: CurveShape::Exponential { tension: 3.0 },
            release: CurveShape::Exponential { tension: 3.0 },
        },
        velocity_mod: VelocityModulationSpec {
            level_sensitivity: 0.0,
            attack_time_sensitivity: 0.0,
            release_time_sensitivity: 0.0,
            velocity_curve_gamma: 1.0,
            legato_level_slew_ms: 5.0,
        },
        ..AdsrSpec::default()
    };

    let mut voice = build_voice(spec);
    assert_eq!(voice.stage(), EnvelopeStage::Idle);
    assert_eq!(voice.stage().label_zh(), "空闲");

    let trigger = voice.note_on(60, 1.0);
    assert_eq!(trigger, Ok(TriggerOutcome::FreshAttack));
    assert_eq!(voice.stage(), EnvelopeStage::Attack);

    let attack_samples = voice.render_block(200);
    assert_eq!(attack_samples.len(), 200);
    assert!((attack_samples[199] - 1.0).abs() <= 1e-6);
    assert_eq!(voice.stage(), EnvelopeStage::Decay);

    let decay_samples = voice.render_block(300);
    assert!((decay_samples[299] - 0.6).abs() <= 1e-6);
    assert_eq!(voice.stage(), EnvelopeStage::Sustain);

    let sustain_samples = voice.render_block(50);
    for sample in sustain_samples {
        assert!((sample - 0.6).abs() <= 1e-9);
    }

    assert_eq!(voice.note_off(60), ReleaseOutcome::EnteredRelease);
    assert_eq!(voice.stage(), EnvelopeStage::Release);

    let release_samples = voice.render_block(450);
    assert_eq!(voice.stage(), EnvelopeStage::Idle);
    assert!((release_samples[449] - 0.0).abs() <= 1e-12);
    assert!(voice.audit_report().truncation_snaps >= 1);
    assert_eq!(voice.audit_report().click_violations, 0);
}

#[test]
fn analog_retrigger_continues_from_current_level_without_click() {
    let spec = AdsrSpec {
        sample_rate_hz: 10_000.0,
        attack_ms: 40.0,
        decay_ms: 40.0,
        sustain_level: 0.5,
        release_ms: 80.0,
        retrigger_mode: RetriggerMode::AnalogContinue,
        attack_time_scaling: AttackTimeScaling::ProportionalRemaining,
        legato_policy: LegatoPolicy::Disabled,
        steal_protection: StealProtectionSpec {
            click_step_threshold: 0.05,
            ..StealProtectionSpec::default()
        },
        ..AdsrSpec::default()
    };

    let mut voice = build_voice(spec);
    assert_eq!(voice.note_on(60, 0.9), Ok(TriggerOutcome::FreshAttack));
    let _ = voice.render_block(600);
    assert_eq!(voice.note_off(60), ReleaseOutcome::EnteredRelease);
    let _ = voice.render_block(150);

    let level_before = voice.current_level();
    assert!(level_before > 0.15);

    let outcome = voice.note_on(64, 1.0);
    assert_eq!(outcome, Ok(TriggerOutcome::AnalogRetriggerFromCurrent));

    let first_after = voice.next_sample();
    assert!(
        (first_after - level_before).abs() <= spec.steal_protection.click_step_threshold,
        "模拟重触发不得出现电平骤降跳变"
    );
    let _ = voice.render_block(500);
    assert_eq!(voice.audit_report().click_violations, 0);
    assert_eq!(voice.audit_report().retrigger_count, 1);
}

#[test]
fn hard_reset_with_declick_inserts_fast_fade_then_attacks_from_zero() {
    let spec = AdsrSpec {
        sample_rate_hz: 1_000.0,
        attack_ms: 30.0,
        decay_ms: 20.0,
        sustain_level: 0.8,
        release_ms: 60.0,
        retrigger_mode: RetriggerMode::HardResetWithDeclick,
        legato_policy: LegatoPolicy::Disabled,
        steal_protection: StealProtectionSpec {
            declick_ms: 10.0,
            click_step_threshold: 0.12,
            ..StealProtectionSpec::default()
        },
        ..AdsrSpec::default()
    };

    let mut voice = build_voice(spec);
    assert_eq!(voice.note_on(60, 1.0), Ok(TriggerOutcome::FreshAttack));
    let _ = voice.render_block(55);
    assert_eq!(voice.stage(), EnvelopeStage::Sustain);
    assert!(voice.current_level() > 0.7);

    let outcome = voice.note_on(62, 1.0);
    assert_eq!(outcome, Ok(TriggerOutcome::DeclickFadeThenAttack));
    assert_eq!(voice.stage(), EnvelopeStage::FastFadeOut);

    let fade_samples = voice.render_block(10);
    assert!((fade_samples[9] - 0.0).abs() <= 1e-9);
    assert_eq!(voice.stage(), EnvelopeStage::Attack);

    let _ = voice.render_block(30);
    assert_eq!(voice.stage(), EnvelopeStage::Decay);
    assert_eq!(voice.audit_report().click_violations, 0);
}

#[test]
fn hard_reset_immediate_requires_explicit_opt_in_and_records_click_diagnostic() {
    let blocked_spec = AdsrSpec {
        retrigger_mode: RetriggerMode::HardResetImmediate,
        steal_protection: StealProtectionSpec {
            allow_hard_step_click: false,
            ..StealProtectionSpec::default()
        },
        ..AdsrSpec::default()
    };
    let err = AdsrEnvelopeVoice::new(blocked_spec);
    assert!(matches!(err, Err(AdsrSpecError::HardResetClickDisallowed)));
    if let Err(reason) = err {
        assert!(reason.to_string().contains("硬重触发"));
    }

    let allowed_spec = AdsrSpec {
        sample_rate_hz: 1_000.0,
        attack_ms: 20.0,
        decay_ms: 20.0,
        sustain_level: 0.85,
        retrigger_mode: RetriggerMode::HardResetImmediate,
        legato_policy: LegatoPolicy::Disabled,
        steal_protection: StealProtectionSpec {
            allow_hard_step_click: true,
            click_step_threshold: 0.05,
            ..StealProtectionSpec::default()
        },
        ..AdsrSpec::default()
    };
    let mut voice = build_voice(allowed_spec);
    assert_eq!(voice.note_on(60, 1.0), Ok(TriggerOutcome::FreshAttack));
    let _ = voice.render_block(45);
    assert_eq!(
        voice.note_on(61, 1.0),
        Ok(TriggerOutcome::HardResetImmediateAttack)
    );
    assert!(voice.audit_report().click_violations >= 1);
    assert!(
        voice
            .audit_report()
            .diagnostics
            .iter()
            .any(|msg| msg.contains("硬重触发产生瞬间电平跳变"))
    );
}

#[test]
fn monophonic_legato_skip_attack_holds_gate_and_slews_velocity_smoothly() {
    let spec = AdsrSpec {
        sample_rate_hz: 1_000.0,
        attack_ms: 25.0,
        decay_ms: 25.0,
        sustain_level: 0.7,
        release_ms: 50.0,
        legato_policy: LegatoPolicy::SkipAttackHoldGate,
        note_priority: NotePriority::LastNote,
        velocity_mod: VelocityModulationSpec {
            level_sensitivity: 0.8,
            attack_time_sensitivity: 0.0,
            release_time_sensitivity: 0.0,
            velocity_curve_gamma: 1.0,
            legato_level_slew_ms: 15.0,
        },
        steal_protection: StealProtectionSpec {
            click_step_threshold: 0.06,
            ..StealProtectionSpec::default()
        },
        ..AdsrSpec::default()
    };

    let mut voice = build_voice(spec);
    assert_eq!(voice.note_on(60, 0.4), Ok(TriggerOutcome::FreshAttack));
    let _ = voice.render_block(55);
    assert_eq!(voice.stage(), EnvelopeStage::Sustain);
    let low_vel_level = voice.current_level();

    let second = voice.note_on(64, 1.0);
    assert_eq!(second, Ok(TriggerOutcome::LegatoAttackSkipped));
    assert_eq!(voice.stage(), EnvelopeStage::Sustain);
    assert_eq!(voice.active_pitch(), Some(64));

    let slew_samples = voice.render_block(15);
    assert!(slew_samples[14] > low_vel_level + 0.15);
    assert_eq!(voice.audit_report().click_violations, 0);
    assert_eq!(voice.audit_report().legato_skips, 1);

    let fallback = voice.note_off(64);
    assert_eq!(
        fallback,
        ReleaseOutcome::LegatoFallbackToHeldNote { pitch: 60 }
    );
    assert_eq!(voice.stage(), EnvelopeStage::Sustain);
    assert!(voice.is_gate_open());

    let final_release = voice.note_off(60);
    assert_eq!(final_release, ReleaseOutcome::EnteredRelease);
    assert!(!voice.is_gate_open());
    assert_eq!(voice.stage(), EnvelopeStage::Release);
}

#[test]
fn velocity_modulation_scales_peak_and_attack_duration() {
    let spec = AdsrSpec {
        sample_rate_hz: 1_000.0,
        attack_ms: 40.0,
        decay_ms: 20.0,
        sustain_level: 0.8,
        release_ms: 60.0,
        velocity_mod: VelocityModulationSpec {
            level_sensitivity: 0.8,
            attack_time_sensitivity: -0.6,
            release_time_sensitivity: 0.4,
            velocity_curve_gamma: 1.2,
            legato_level_slew_ms: 5.0,
        },
        ..AdsrSpec::default()
    };

    let soft_peak = spec.velocity_mod.modulated_peak(0.25);
    let hard_peak = spec.velocity_mod.modulated_peak(1.0);
    assert!(hard_peak > soft_peak + 0.4);

    let soft_attack = spec.velocity_mod.modulated_attack_ms(spec.attack_ms, 0.25);
    let hard_attack = spec.velocity_mod.modulated_attack_ms(spec.attack_ms, 1.0);
    assert!(hard_attack < soft_attack, "高力度应缩短起音时长");

    let soft_release = spec
        .velocity_mod
        .modulated_release_ms(spec.release_ms, 0.25);
    let hard_release = spec.velocity_mod.modulated_release_ms(spec.release_ms, 1.0);
    assert!(
        hard_release > soft_release,
        "正灵敏度下高力度应延长释放时长"
    );
}

#[test]
fn polyphonic_pool_steals_releasing_voice_with_click_free_fast_fade_out() {
    let spec = AdsrSpec {
        sample_rate_hz: 10_000.0,
        attack_ms: 20.0,
        decay_ms: 20.0,
        sustain_level: 0.8,
        release_ms: 120.0,
        steal_protection: StealProtectionSpec {
            strategy: VoiceStealStrategy::OldestReleasingFirst,
            steal_fade_ms: 12.0,
            click_step_threshold: 0.1,
            ..StealProtectionSpec::default()
        },
        ..AdsrSpec::default()
    };

    let mut pool = build_pool(spec, 2);
    let r0 = pool.note_on(60, 1.0);
    let r1 = pool.note_on(64, 1.0);
    assert!(matches!(
        r0,
        Ok(report) if report.voice_id == 0 && report.allocation_kind == PolyAllocationKind::FreshIdleVoice
    ));
    assert!(matches!(
        r1,
        Ok(report) if report.voice_id == 1 && report.allocation_kind == PolyAllocationKind::FreshIdleVoice
    ));

    let _ = pool.render_mix_block(450);
    let released = pool.note_off(60);
    assert_eq!(released, vec![0]);
    let _ = pool.render_mix_block(50);

    let stolen = pool.note_on(67, 0.9);
    assert!(matches!(
        stolen,
        Ok(report)
            if report.voice_id == 0
                && report.allocation_kind == PolyAllocationKind::StolenVoiceWithFadeOut
                && report.replaced_pitch == Some(60)
    ));

    let voice0_stage = match pool.voice(0) {
        Ok(v) => v.stage(),
        Err(_) => EnvelopeStage::Idle,
    };
    assert_eq!(voice0_stage, EnvelopeStage::FastFadeOut);

    let per_voice = pool.render_per_voice_block(400);
    assert_eq!(per_voice.len(), 2);

    let summary = pool.audit_summary();
    assert_eq!(summary.total_steals, 1);
    assert_eq!(summary.total_click_violations, 0);
    assert_eq!(summary.active_voices, 2);
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_diagnostics() {
    let bad_sr = AdsrSpec {
        sample_rate_hz: 100.0,
        ..AdsrSpec::default()
    };
    if let Err(err) = bad_sr.validate() {
        assert!(err.to_string().contains("采样率无效"));
    } else {
        assert!(false, "低采样率应当被拒绝");
    }

    let bad_curve = AdsrSpec {
        curves: AdsrStageCurves {
            attack: CurveShape::Exponential { tension: -2.0 },
            ..AdsrStageCurves::default()
        },
        ..AdsrSpec::default()
    };
    if let Err(err) = bad_curve.validate() {
        assert!(err.to_string().contains("包络曲率张力无效"));
    } else {
        assert!(false, "负曲率张力应当被拒绝");
    }

    let bad_pool = PolyphonicAdsrPool::new(AdsrSpec::default(), 0);
    if let Err(err) = bad_pool {
        assert!(err.to_string().contains("复音声部上限无效"));
    } else {
        assert!(false, "零声部上限应当被拒绝");
    }
}

#[test]
fn note_priority_lowest_and_highest_select_target_held_pitch() {
    let low_spec = AdsrSpec {
        note_priority: NotePriority::LowestNote,
        ..AdsrSpec::default()
    };
    let mut low_voice = build_voice(low_spec);
    assert!(low_voice.note_on(64, 0.8).is_ok());
    assert!(low_voice.note_on(60, 0.8).is_ok());
    assert!(low_voice.note_on(67, 0.8).is_ok());
    assert_eq!(low_voice.active_pitch(), Some(60));
    assert_eq!(
        low_voice.note_off(60),
        ReleaseOutcome::LegatoFallbackToHeldNote { pitch: 64 }
    );

    let high_spec = AdsrSpec {
        note_priority: NotePriority::HighestNote,
        ..AdsrSpec::default()
    };
    let mut high_voice = build_voice(high_spec);
    assert!(high_voice.note_on(60, 0.8).is_ok());
    assert!(high_voice.note_on(67, 0.8).is_ok());
    assert!(high_voice.note_on(64, 0.8).is_ok());
    assert_eq!(high_voice.active_pitch(), Some(67));
    assert_eq!(high_voice.held_pitches().len(), 3);
}

#[test]
fn polyphonic_pool_quietest_steal_strategy_picks_lowest_level_voice() {
    let spec = AdsrSpec {
        sample_rate_hz: 10_000.0,
        attack_ms: 10.0,
        decay_ms: 10.0,
        sustain_level: 0.8,
        release_ms: 100.0,
        steal_protection: StealProtectionSpec {
            strategy: VoiceStealStrategy::QuietestVoiceFirst,
            steal_fade_ms: 5.0,
            click_step_threshold: 0.05,
            ..StealProtectionSpec::default()
        },
        ..AdsrSpec::default()
    };
    let mut pool = build_pool(spec, 2);
    assert!(pool.note_on(60, 1.0).is_ok());
    assert!(pool.note_on(64, 0.25).is_ok());
    let _ = pool.render_mix_block(250);

    let stolen = pool.note_on(67, 0.9);
    assert!(matches!(
        stolen,
        Ok(report)
            if report.voice_id == 1
                && report.allocation_kind == PolyAllocationKind::StolenVoiceWithFadeOut
                && report.replaced_pitch == Some(64)
    ));
    let _ = pool.render_mix_block(200);
    assert_eq!(pool.audit_summary().total_click_violations, 0);
}
