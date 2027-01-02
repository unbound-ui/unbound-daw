use super::*;

fn ev(tick: u64, sequence: u32, kind: MidiPedalEventKind) -> TimedPedalEvent {
    TimedPedalEvent {
        tick,
        sequence,
        kind,
    }
}

fn note_on(tick: u64, seq: u32, note: u8, velocity: u8) -> TimedPedalEvent {
    ev(
        tick,
        seq,
        MidiPedalEventKind::NoteOn {
            channel: 0,
            note,
            velocity,
        },
    )
}

fn note_off(tick: u64, seq: u32, note: u8) -> TimedPedalEvent {
    ev(
        tick,
        seq,
        MidiPedalEventKind::NoteOff {
            channel: 0,
            note,
            release_velocity: 64,
        },
    )
}

fn cc64(tick: u64, seq: u32, value: u8) -> TimedPedalEvent {
    ev(
        tick,
        seq,
        MidiPedalEventKind::DamperPedalCc64 { channel: 0, value },
    )
}

fn cc66(tick: u64, seq: u32, value: u8) -> TimedPedalEvent {
    ev(
        tick,
        seq,
        MidiPedalEventKind::SostenutoPedalCc66 { channel: 0, value },
    )
}

fn cc67(tick: u64, seq: u32, value: u8) -> TimedPedalEvent {
    ev(
        tick,
        seq,
        MidiPedalEventKind::UnaCordaPedalCc67 { channel: 0, value },
    )
}

#[test]
fn test_half_damper_curve_monotonicity_and_zones() -> Result<(), String> {
    let curves = [
        HalfDamperCurveKind::Linear,
        HalfDamperCurveKind::Logarithmic,
        HalfDamperCurveKind::Exponential,
        HalfDamperCurveKind::SmoothSCurve,
        HalfDamperCurveKind::ConcertGrandPiecewise,
    ];
    for curve in curves {
        let mut profile = HalfDamperProfile::concert_grand();
        profile.curve_kind = curve;
        profile.validate().map_err(|err| err.to_string())?;
        let mut prev_lift = -1.0_f64;
        let mut prev_decay = 0.0_f64;
        for cc in 0..=127_u8 {
            let eval = evaluate_half_damper(&profile, 60, cc);
            if eval.normalized_lift + 1e-12 < prev_lift {
                return Err(format!("曲线 {:?} 在 CC={cc} 处抬升量未单调递增", curve));
            }
            if eval.effective_decay_ms + 1e-9 < prev_decay {
                return Err(format!("曲线 {:?} 在 CC={cc} 处衰减时间未单调递增", curve));
            }
            prev_lift = eval.normalized_lift;
            prev_decay = eval.effective_decay_ms;
        }
        assert_eq!(
            evaluate_half_damper(&profile, 60, 0).zone,
            DamperZone::FullDamped
        );
        assert_eq!(
            evaluate_half_damper(&profile, 60, 64).zone,
            DamperZone::HalfPedalFriction
        );
        assert_eq!(
            evaluate_half_damper(&profile, 60, 127).zone,
            DamperZone::FullOpen
        );
        assert_eq!(
            evaluate_half_damper(&profile, 96, 0).zone,
            DamperZone::DamperlessRegister
        );
    }
    Ok(())
}

#[test]
fn test_register_decay_scaling_bass_longer_than_treble() -> Result<(), String> {
    let profile = HalfDamperProfile::concert_grand();
    profile.validate().map_err(|err| err.to_string())?;
    let bass = evaluate_half_damper(&profile, 36, 127);
    let mid = evaluate_half_damper(&profile, 60, 127);
    let treble = evaluate_half_damper(&profile, 84, 127);
    assert!(bass.effective_decay_ms > mid.effective_decay_ms);
    assert!(mid.effective_decay_ms > treble.effective_decay_ms);
    Ok(())
}

#[test]
fn test_re_pedaling_catches_residual_energy_within_window() -> Result<(), String> {
    let mut sm = PianoPedalStateMachine::new(PianoPedalSpecConfig::concert_grand())
        .map_err(|err| err.to_string())?;
    let batch = [
        note_on(0, 1, 60, 110),
        note_off(120, 2, 60),
        cc64(144, 3, 120),
    ];
    let summary = sm.process_batch(&batch).map_err(|err| err.to_string())?;
    assert_eq!(summary.recatch_event_count, 1);
    assert_eq!(summary.active_voice_count, 1);
    let voice = sm
        .active_voices()
        .values()
        .next()
        .ok_or_else(|| String::from("缺少复踩重捕后的活跃声部"))?;
    assert_eq!(voice.hold_state, VoiceHoldState::DamperSustained);
    assert_eq!(voice.recatch_count, 1);
    assert!(voice.energy > 0.05);
    assert!(sm.transitions().iter().any(|t| {
        t.reason == VoiceArbitrationReason::RePedalRecatch
            && t.from_state == Some(VoiceHoldState::DamperReleasing)
            && t.to_state == VoiceHoldState::DamperSustained
    }));
    Ok(())
}

#[test]
fn test_re_pedaling_misses_after_catch_window_expires() -> Result<(), String> {
    let mut cfg = PianoPedalSpecConfig::concert_grand();
    cfg.re_pedal.catch_window_ms = 60.0;
    let mut sm = PianoPedalStateMachine::new(cfg).map_err(|err| err.to_string())?;
    let batch = [
        note_on(0, 1, 60, 100),
        note_off(100, 2, 60),
        cc64(400, 3, 127),
    ];
    let summary = sm.process_batch(&batch).map_err(|err| err.to_string())?;
    assert_eq!(summary.recatch_event_count, 0);
    Ok(())
}

#[test]
fn test_sostenuto_captures_only_key_held_snapshot_and_arbitrates_release() -> Result<(), String> {
    let mut sm = PianoPedalStateMachine::new(PianoPedalSpecConfig::concert_grand())
        .map_err(|err| err.to_string())?;
    let batch = [
        cc64(0, 1, 127),
        note_on(10, 2, 48, 100),
        note_off(40, 3, 48),
        note_on(60, 4, 60, 105),
        cc66(80, 5, 127),
        note_on(100, 6, 67, 95),
        note_off(120, 7, 60),
        note_off(120, 8, 67),
        cc64(150, 9, 0),
    ];
    let summary = sm.process_batch(&batch).map_err(|err| err.to_string())?;
    assert_eq!(summary.sostenuto_capture_count, 1);

    let mut by_note = BTreeMap::new();
    for v in sm.active_voices().values() {
        by_note.insert(v.note, v.hold_state);
    }
    assert_eq!(by_note.get(&48), Some(&VoiceHoldState::DamperReleasing));
    assert_eq!(by_note.get(&60), Some(&VoiceHoldState::SostenutoLatched));
    assert_eq!(by_note.get(&67), Some(&VoiceHoldState::DamperReleasing));

    let rel_records = sm
        .process_event(&cc66(200, 10, 0))
        .map_err(|err| err.to_string())?;
    assert!(rel_records.iter().any(|r| {
        r.note == 60
            && r.reason == VoiceArbitrationReason::SostenutoReleaseArbitration
            && r.to_state == VoiceHoldState::DamperReleasing
    }));
    Ok(())
}

#[test]
fn test_sostenuto_release_hands_off_to_active_half_damper() -> Result<(), String> {
    let mut sm = PianoPedalStateMachine::new(PianoPedalSpecConfig::concert_grand())
        .map_err(|err| err.to_string())?;
    let batch = [
        note_on(0, 1, 55, 100),
        cc66(20, 2, 100),
        note_off(40, 3, 55),
        cc64(60, 4, 64),
        cc66(80, 5, 0),
    ];
    let _ = sm.process_batch(&batch).map_err(|err| err.to_string())?;
    let voice = sm
        .active_voices()
        .values()
        .next()
        .ok_or_else(|| String::from("缺少交接至半踏的活跃声部"))?;
    assert_eq!(voice.hold_state, VoiceHoldState::HalfPedalDecaying);
    Ok(())
}

#[test]
fn test_una_corda_continuous_and_binary_modes() -> Result<(), String> {
    let continuous_cfg = UnaCordaConfig::concert_grand();
    continuous_cfg.validate().map_err(|err| err.to_string())?;
    let off = evaluate_una_corda(&continuous_cfg, 0);
    let mid = evaluate_una_corda(&continuous_cfg, 64);
    let full = evaluate_una_corda(&continuous_cfg, 127);
    assert!((off.gain_linear - 1.0).abs() < 1e-9);
    assert!(mid.gain_linear < off.gain_linear && mid.gain_linear > full.gain_linear);
    assert!(mid.brightness_factor < off.brightness_factor);
    assert!(full.attack_extension_ms > mid.attack_extension_ms);
    assert!(full.coupled_resonance_factor > off.coupled_resonance_factor);

    let mut binary_cfg = continuous_cfg;
    binary_cfg.continuous_cc67 = false;
    assert!((evaluate_una_corda(&binary_cfg, 63).shift_amount - 0.0).abs() < 1e-9);
    assert!((evaluate_una_corda(&binary_cfg, 64).shift_amount - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_polyphony_arbitration_protects_bass_and_sostenuto() -> Result<(), String> {
    let mut cfg = PianoPedalSpecConfig::concert_grand();
    cfg.max_polyphony = 3;
    cfg.arbitration = VoiceArbitrationPolicy::ProtectBassAndSostenuto;
    let mut sm = PianoPedalStateMachine::new(cfg).map_err(|err| err.to_string())?;
    let batch = [
        cc64(0, 1, 127),
        note_on(10, 2, 36, 100),
        note_on(20, 3, 60, 100),
        cc66(30, 4, 127),
        note_off(40, 5, 36),
        note_off(40, 6, 60),
        note_on(50, 7, 76, 80),
        note_off(60, 8, 76),
        note_on(100, 9, 79, 110),
    ];
    let summary = sm.process_batch(&batch).map_err(|err| err.to_string())?;
    assert_eq!(summary.stolen_voice_count, 1);
    let active_notes: BTreeSet<u8> = sm.active_voices().values().map(|v| v.note).collect();
    assert!(active_notes.contains(&36));
    assert!(active_notes.contains(&60));
    assert!(active_notes.contains(&79));
    assert!(!active_notes.contains(&76));
    Ok(())
}

#[test]
fn test_damperless_high_register_and_channel_reset() -> Result<(), String> {
    let mut sm = PianoPedalStateMachine::new(PianoPedalSpecConfig::concert_grand())
        .map_err(|err| err.to_string())?;
    let batch = [note_on(0, 1, 96, 100), note_off(50, 2, 96)];
    let _ = sm.process_batch(&batch).map_err(|err| err.to_string())?;
    let voice = sm
        .active_voices()
        .values()
        .next()
        .ok_or_else(|| String::from("缺少高音无制音器声部"))?;
    assert_eq!(voice.hold_state, VoiceHoldState::DamperlessFreeDecay);

    let _ = sm
        .process_event(&ev(
            100,
            3,
            MidiPedalEventKind::AllSoundOffCc120 { channel: 0 },
        ))
        .map_err(|err| err.to_string())?;
    assert!(sm.active_voices().is_empty());
    Ok(())
}

#[test]
fn test_sympathetic_resonance_and_deterministic_fingerprint() -> Result<(), String> {
    let batch = [
        cc67(0, 1, 96),
        cc64(10, 2, 120),
        note_on(20, 3, 48, 100),
        note_on(20, 4, 55, 92),
        note_off(100, 5, 48),
    ];
    let mut sm_a = PianoPedalStateMachine::new(PianoPedalSpecConfig::concert_grand())
        .map_err(|err| err.to_string())?;
    let mut sm_b = PianoPedalStateMachine::new(PianoPedalSpecConfig::concert_grand())
        .map_err(|err| err.to_string())?;
    let sum_a = sm_a.process_batch(&batch).map_err(|err| err.to_string())?;
    let sum_b = sm_b.process_batch(&batch).map_err(|err| err.to_string())?;
    assert_eq!(sum_a.fingerprint_fnv1a64, sum_b.fingerprint_fnv1a64);
    assert!(sm_a.sympathetic_resonance_level(0) > 0.1);
    let report = sm_a.build_diagnostic_report();
    assert!(
        report
            .chinese_summary
            .contains("钢琴踏板物理阻尼状态机诊断")
    );
    Ok(())
}

#[test]
fn test_config_text_codec_roundtrip_and_chinese_errors() -> Result<(), String> {
    let original = PianoPedalSpecConfig::upright_studio();
    let encoded = encode_config_text(&original).map_err(|err| err.to_string())?;
    let decoded = decode_config_text(&encoded).map_err(|err| err.to_string())?;
    assert_eq!(original.ppq, decoded.ppq);
    assert_eq!(original.arbitration, decoded.arbitration);
    assert_eq!(
        original.half_damper.curve_kind,
        decoded.half_damper.curve_kind
    );
    assert!(
        (original.una_corda.level_attenuation_db - decoded.una_corda.level_attenuation_db).abs()
            < 1e-6
    );

    let err_dup = decode_config_text("ppq=960\nppq=480");
    assert!(err_dup.is_err());
    if let Err(err) = err_dup {
        assert!(err.to_string().contains("重复出现的配置字段"));
    }
    let err_bad = decode_config_text("unknown_key=1");
    assert!(err_bad.is_err());
    if let Err(err) = err_bad {
        assert!(err.to_string().contains("未识别的配置字段"));
    }
    Ok(())
}

#[test]
fn test_validation_and_monotonic_timestamp_errors_in_chinese() -> Result<(), String> {
    let mut cfg = PianoPedalSpecConfig::concert_grand();
    cfg.half_damper.engage_threshold_cc = 80;
    cfg.half_damper.half_pedal_sweet_spot_cc = 60;
    let err = cfg.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("半踏阈值顺序非法"));
    }

    let mut sm = PianoPedalStateMachine::new(PianoPedalSpecConfig::concert_grand())
        .map_err(|e| e.to_string())?;
    let _ = sm
        .process_event(&note_on(200, 1, 60, 100))
        .map_err(|e| e.to_string())?;
    let backward = sm.process_event(&note_off(100, 2, 60));
    assert!(backward.is_err());
    if let Err(e) = backward {
        assert!(e.to_string().contains("事件时间戳发生倒退"));
    }
    Ok(())
}

#[test]
fn test_same_note_retrigger_preserves_sostenuto_and_cc121_reset() -> Result<(), String> {
    let mut sm = PianoPedalStateMachine::new(PianoPedalSpecConfig::concert_grand())
        .map_err(|e| e.to_string())?;
    let batch = [
        note_on(0, 1, 64, 90),
        cc66(20, 2, 127),
        note_off(40, 3, 64),
        note_on(80, 4, 64, 115),
        note_off(120, 5, 64),
    ];
    let _ = sm.process_batch(&batch).map_err(|e| e.to_string())?;
    let voice = sm
        .active_voices()
        .values()
        .next()
        .ok_or_else(|| String::from("缺少同音重击后的活跃声部"))?;
    assert!(voice.sostenuto_captured);
    assert_eq!(voice.hold_state, VoiceHoldState::SostenutoLatched);

    let _ = sm
        .process_event(&ev(
            160,
            6,
            MidiPedalEventKind::ResetAllControllersCc121 { channel: 0 },
        ))
        .map_err(|e| e.to_string())?;
    let after = sm
        .active_voices()
        .values()
        .next()
        .ok_or_else(|| String::from("复位后声部应进入制音器快衰状态"))?;
    assert!(!after.sostenuto_captured);
    assert_eq!(after.hold_state, VoiceHoldState::DamperReleasing);
    Ok(())
}
