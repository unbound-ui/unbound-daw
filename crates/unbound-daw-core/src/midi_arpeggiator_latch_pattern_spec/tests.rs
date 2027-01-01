use super::{
    ArpDirection, ArpPatternConfig, ArpSpecError, GateSpec, LatchMode, LatchState, OctaveSpan,
    build_arp_sequence, expand_pitch_with_clamp, validate_pitch,
};

fn cfg(direction: ArpDirection, octave_span: u8, gate_ratio: f64, seed: u64) -> ArpPatternConfig {
    ArpPatternConfig {
        direction,
        octave_span,
        gate_ratio,
        seed,
        include_turnaround_endpoints: false,
    }
}

#[test]
fn up_down_as_played_single_octave() -> Result<(), String> {
    assert_eq!(ArpDirection::Up.label_zh(), "上行");
    assert_eq!(ArpDirection::Down.label_zh(), "下行");
    assert_eq!(ArpDirection::UpDown.label_zh(), "往返");
    assert_eq!(ArpDirection::AsPlayed.label_zh(), "按序");
    assert_eq!(ArpDirection::Random.label_zh(), "随机");

    let input = [64, 60, 67, 60];
    let up = build_arp_sequence(&input, &cfg(ArpDirection::Up, 1, 0.5, 0))
        .map_err(|e| format!("上行构建失败: {e}"))?;
    assert_eq!(up.pitches(), vec![60, 64, 67]);
    assert_eq!(up.clamped_count, 0);

    let down = build_arp_sequence(&input, &cfg(ArpDirection::Down, 1, 0.5, 0))
        .map_err(|e| format!("下行构建失败: {e}"))?;
    assert_eq!(down.pitches(), vec![67, 64, 60]);

    let as_played = build_arp_sequence(&input, &cfg(ArpDirection::AsPlayed, 1, 0.5, 0))
        .map_err(|e| format!("按序构建失败: {e}"))?;
    assert_eq!(as_played.pitches(), vec![64, 60, 67]);
    Ok(())
}

#[test]
fn up_down_ping_pong_modes() -> Result<(), String> {
    let input = [60, 64, 67];
    let exclusive = build_arp_sequence(&input, &cfg(ArpDirection::UpDown, 1, 0.8, 0))
        .map_err(|e| format!("往返构建失败: {e}"))?;
    assert_eq!(exclusive.pitches(), vec![60, 64, 67, 64]);

    let inclusive_cfg = ArpPatternConfig {
        include_turnaround_endpoints: true,
        ..cfg(ArpDirection::UpDown, 1, 0.8, 0)
    };
    let inclusive = build_arp_sequence(&input, &inclusive_cfg)
        .map_err(|e| format!("含端点往返构建失败: {e}"))?;
    assert_eq!(inclusive.pitches(), vec![60, 64, 67, 67, 64, 60]);
    Ok(())
}

#[test]
fn multi_octave_expansion_and_clamping() -> Result<(), String> {
    let input = [110, 120];
    let report = build_arp_sequence(&input, &cfg(ArpDirection::Up, 4, 0.75, 0))
        .map_err(|e| format!("跨八度构建失败: {e}"))?;
    assert_eq!(report.steps.len(), 8);
    assert_eq!(
        report.pitches(),
        vec![110, 120, 122, 127, 127, 127, 127, 127]
    );
    assert_eq!(report.clamped_count, 5);

    let (p, clamped) = expand_pitch_with_clamp(60, 2);
    assert_eq!(p, 84);
    assert!(!clamped);

    let (p_hi, clamped_hi) = expand_pitch_with_clamp(120, 1);
    assert_eq!(p_hi, 127);
    assert!(clamped_hi);
    Ok(())
}

#[test]
fn deterministic_random_sequence_and_digest() -> Result<(), String> {
    let input = [48, 52, 55, 59];
    let first = build_arp_sequence(&input, &cfg(ArpDirection::Random, 2, 0.6, 42))
        .map_err(|e| format!("随机构建失败: {e}"))?;
    let second = build_arp_sequence(&input, &cfg(ArpDirection::Random, 2, 0.6, 42))
        .map_err(|e| format!("随机复现构建失败: {e}"))?;
    assert_eq!(first.pitches(), second.pitches());
    assert_eq!(first.digest, second.digest);
    assert_eq!(first.steps.len(), 8);

    let other = build_arp_sequence(&input, &cfg(ArpDirection::Random, 2, 0.6, 99))
        .map_err(|e| format!("不同种子构建失败: {e}"))?;
    assert_ne!(first.digest, other.digest);
    Ok(())
}

#[test]
fn gate_ratio_validation_and_durations() -> Result<(), String> {
    let gate = GateSpec::new(1.25).map_err(|e| format!("门控构造失败: {e}"))?;
    assert!(gate.is_legato());
    assert_eq!(gate.compute_duration_ms(200.0), Ok(250.0));
    assert_eq!(gate.compute_duration_ticks(480), Ok(600));
    assert_eq!(
        gate.compute_duration_ms(0.0),
        Err(ArpSpecError::InvalidStepDuration { duration_ms: 0.0 })
    );
    assert_eq!(
        gate.compute_duration_ticks(0),
        Err(ArpSpecError::InvalidTicksPerStep { ticks: 0 })
    );

    assert!(GateSpec::new(0.04).is_err());
    assert!(GateSpec::new(2.1).is_err());
    assert!(GateSpec::new(f64::NAN).is_err());
    assert!(GateSpec::new(f64::INFINITY).is_err());
    Ok(())
}

#[test]
fn latch_toggle_hold_replace_and_clear() -> Result<(), String> {
    let mut state = LatchState::new(LatchMode::On);
    assert_eq!(state.mode(), LatchMode::On);
    assert_eq!(state.physical_count(), 0);
    assert!(!state.is_holding());

    let t1 = state
        .note_on(60)
        .map_err(|e| format!("按下 C4 失败: {e}"))?;
    assert_eq!(t1.held_notes, vec![60]);
    assert_eq!(state.physical_count(), 1);
    assert!(!t1.replaced_previous_latch);

    let _ = state
        .note_on(64)
        .map_err(|e| format!("按下 E4 失败: {e}"))?;
    assert_eq!(state.physical_count(), 2);
    let _ = state
        .note_off(60)
        .map_err(|e| format!("松开 C4 失败: {e}"))?;
    assert_eq!(state.physical_count(), 1);
    assert_eq!(state.current_notes(), &[60, 64]);
    assert!(!state.is_holding());

    let t_release = state
        .note_off(64)
        .map_err(|e| format!("松开 E4 失败: {e}"))?;
    assert_eq!(state.physical_count(), 0);
    assert!(t_release.active_notes.is_empty());
    assert_eq!(t_release.held_notes, vec![60, 64]);
    assert!(state.is_holding());

    let t_fresh = state
        .note_on(67)
        .map_err(|e| format!("按下新和弦 G4 失败: {e}"))?;
    assert!(t_fresh.replaced_previous_latch);
    assert_eq!(t_fresh.held_notes, vec![67]);

    let (next_mode, after_toggle) = state.toggle_mode();
    assert_eq!(next_mode, LatchMode::Off);
    assert_eq!(after_toggle, vec![67]);

    let _ = state
        .note_off(67)
        .map_err(|e| format!("关闭锁定后松开 G4 失败: {e}"))?;
    assert!(state.current_notes().is_empty());

    assert_eq!(state.set_mode(LatchMode::On), Vec::<u8>::new());
    let _ = state
        .note_on(62)
        .map_err(|e| format!("按下 D4 失败: {e}"))?;
    let _ = state
        .note_off(62)
        .map_err(|e| format!("松开 D4 失败: {e}"))?;
    assert_eq!(state.current_notes(), &[62]);
    assert!(state.clear_latched().is_empty());
    Ok(())
}

#[test]
fn validation_errors_are_chinese() -> Result<(), String> {
    assert_eq!(
        validate_pitch(128),
        Err(ArpSpecError::InvalidPitch { pitch: 128 })
    );
    let err_pitch = ArpSpecError::InvalidPitch { pitch: 128 };
    assert!(err_pitch.to_string().contains("音高"));

    assert_eq!(
        OctaveSpan::new(0),
        Err(ArpSpecError::InvalidOctaveSpan { octaves: 0 })
    );
    assert_eq!(
        OctaveSpan::new(5),
        Err(ArpSpecError::InvalidOctaveSpan { octaves: 5 })
    );
    let err_oct = ArpSpecError::InvalidOctaveSpan { octaves: 5 };
    assert!(err_oct.to_string().contains("跨八度"));

    let empty_res = build_arp_sequence(&[], &cfg(ArpDirection::Up, 1, 0.5, 0));
    assert_eq!(empty_res, Err(ArpSpecError::EmptyInputNotes));
    assert!(ArpSpecError::EmptyInputNotes.to_string().contains("为空"));

    let report = build_arp_sequence(&[60], &cfg(ArpDirection::Up, 1, 0.5, 0))
        .map_err(|e| format!("单音构建失败: {e}"))?;
    assert_eq!(
        report.step_at(3),
        Err(ArpSpecError::InvalidStepIndex { index: 3, len: 1 })
    );
    Ok(())
}
