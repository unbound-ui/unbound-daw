use super::{
    Accidental, AccidentalOverride, AuxiliaryDirection, DiagnosticCode, DiagnosticSeverity,
    ErrorCategory, HostNote, IntervalQuality, KeyMode, KeySignature, NoteLetter, OrnamentEventRole,
    OrnamentExpansionEngine, OrnamentKind, OrnamentSpec, PerformanceStyle, SpelledPitch,
    TempoContext, TerminationKind, TrillStartPolicy, derive_auxiliary_pitch,
};

fn ok_or_err<T, E: std::fmt::Display>(res: Result<T, E>, ctx: &str) -> Result<T, String> {
    res.map_err(|e| format!("{}：{}", ctx, e))
}

#[test]
fn test_key_signature_and_diatonic_auxiliary_derivation() -> Result<(), String> {
    let c_maj = KeySignature::c_major();
    let e4 = ok_or_err(
        SpelledPitch::new(NoteLetter::E, Accidental::Natural, 4),
        "构造E4",
    )?;
    let upper_e = ok_or_err(
        derive_auxiliary_pitch(e4, c_maj, AuxiliaryDirection::Upper, None),
        "推导E4上方辅助音",
    )?;
    assert_eq!(upper_e.auxiliary.letter, NoteLetter::F);
    assert_eq!(upper_e.auxiliary.accidental, Accidental::Natural);
    assert_eq!(upper_e.signed_semitones, 1);
    assert_eq!(upper_e.interval, IntervalQuality::MinorSecond);
    assert!(!upper_e.overridden);

    let g_maj = KeySignature::g_major();
    let upper_e_in_g = ok_or_err(
        derive_auxiliary_pitch(e4, g_maj, AuxiliaryDirection::Upper, None),
        "推导G大调E4上方辅助音",
    )?;
    assert_eq!(upper_e_in_g.auxiliary.letter, NoteLetter::F);
    assert_eq!(upper_e_in_g.auxiliary.accidental, Accidental::Sharp);
    assert_eq!(upper_e_in_g.signed_semitones, 2);
    assert_eq!(upper_e_in_g.interval, IntervalQuality::MajorSecond);

    let d_harm = KeySignature::d_minor_harmonic();
    let b_flat4 = ok_or_err(
        SpelledPitch::new(NoteLetter::B, Accidental::Flat, 4),
        "构造降B4",
    )?;
    let upper_bb = ok_or_err(
        derive_auxiliary_pitch(b_flat4, d_harm, AuxiliaryDirection::Upper, None),
        "推导d和声小调降B4上方导音",
    )?;
    assert_eq!(upper_bb.auxiliary.letter, NoteLetter::C);
    assert_eq!(upper_bb.auxiliary.accidental, Accidental::Sharp);
    assert_eq!(upper_bb.auxiliary.octave, 5);
    assert_eq!(upper_bb.signed_semitones, 3);
    assert_eq!(upper_bb.interval, IntervalQuality::AugmentedSecond);

    let overridden = ok_or_err(
        derive_auxiliary_pitch(
            e4,
            c_maj,
            AuxiliaryDirection::Upper,
            Some(Accidental::Sharp),
        ),
        "临时升号覆写",
    )?;
    assert_eq!(overridden.auxiliary.accidental, Accidental::Sharp);
    assert_eq!(overridden.signed_semitones, 2);
    assert!(overridden.overridden);
    Ok(())
}

#[test]
fn test_baroque_trill_on_beat_with_nachschlag_termination() -> Result<(), String> {
    let tempo = ok_or_err(TempoContext::standard(120.0), "构造标准速度")?;
    let engine = ok_or_err(
        OrnamentExpansionEngine::new(KeySignature::c_major(), tempo),
        "初始化引擎",
    )?;
    let d5 = ok_or_err(
        SpelledPitch::new(NoteLetter::D, Accidental::Natural, 5),
        "构造D5",
    )?;
    let e5 = ok_or_err(
        SpelledPitch::new(NoteLetter::E, Accidental::Natural, 5),
        "构造E5",
    )?;

    let note = HostNote {
        note_id: 101,
        start_tick: 960,
        duration_ticks: 1920,
        pitch: d5,
        velocity: 92,
        next_pitch: Some(e5),
    };
    let spec = OrnamentSpec::new(OrnamentKind::Trill, PerformanceStyle::Baroque);
    let res = ok_or_err(engine.expand_note(&note, &spec), "展开巴洛克颤音")?;

    assert!(res.termination_applied);
    assert_eq!(res.pre_beat_ticks_used, 0);
    assert_eq!(res.on_beat_duration_ticks, 1920);
    assert!(res.events.len() >= 6);

    let first = res
        .events
        .first()
        .ok_or_else(|| String::from("事件序列为空"))?;
    assert_eq!(first.start_tick, 960);
    assert_eq!(first.role, OrnamentEventRole::UpperAuxiliary);
    assert_eq!(first.spelled_pitch.letter, NoteLetter::E);
    assert!(!first.is_pre_beat);

    let len = res.events.len();
    assert_eq!(
        res.events[len - 2].role,
        OrnamentEventRole::TerminationLower
    );
    assert_eq!(res.events[len - 2].spelled_pitch.letter, NoteLetter::C);
    assert_eq!(res.events[len - 1].role, OrnamentEventRole::TerminationMain);
    assert_eq!(res.events[len - 1].spelled_pitch.letter, NoteLetter::D);

    let total_ticks: u64 = res.events.iter().map(|e| e.duration_ticks).sum();
    assert_eq!(total_ticks, note.duration_ticks);
    Ok(())
}

#[test]
fn test_romantic_trill_pre_beat_and_origin_clamp() -> Result<(), String> {
    let tempo = ok_or_err(TempoContext::standard(100.0), "构造速度")?;
    let engine = ok_or_err(
        OrnamentExpansionEngine::new(KeySignature::g_major(), tempo),
        "初始化引擎",
    )?;
    let a4 = ok_or_err(
        SpelledPitch::new(NoteLetter::A, Accidental::Natural, 4),
        "构造A4",
    )?;

    let note = HostNote {
        note_id: 201,
        start_tick: 480,
        duration_ticks: 960,
        pitch: a4,
        velocity: 84,
        next_pitch: None,
    };
    let mut spec = OrnamentSpec::new(OrnamentKind::Trill, PerformanceStyle::Romantic);
    spec.termination = TerminationKind::None;

    let res = ok_or_err(engine.expand_note(&note, &spec), "展开浪漫派颤音")?;
    assert!(res.pre_beat_ticks_used > 0);
    let first = res
        .events
        .first()
        .ok_or_else(|| String::from("缺少首事件"))?;
    assert!(first.is_pre_beat);
    assert_eq!(first.role, OrnamentEventRole::PreBeatGrace);
    assert_eq!(first.start_tick + first.duration_ticks, note.start_tick);

    let on_beat_sum: u64 = res
        .events
        .iter()
        .filter(|e| !e.is_pre_beat)
        .map(|e| e.duration_ticks)
        .sum();
    assert_eq!(on_beat_sum, note.duration_ticks);

    let origin_note = HostNote {
        note_id: 202,
        start_tick: 0,
        duration_ticks: 960,
        pitch: a4,
        velocity: 84,
        next_pitch: None,
    };
    let origin_res = ok_or_err(
        engine.expand_note(&origin_note, &spec),
        "展开起点浪漫派颤音",
    )?;
    assert_eq!(origin_res.pre_beat_ticks_used, 0);
    assert!(
        origin_res
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::PreBeatClampedAtTimelineOrigin)
    );
    Ok(())
}

#[test]
fn test_upper_and_lower_mordent_baroque_vs_romantic() -> Result<(), String> {
    let tempo = ok_or_err(TempoContext::standard(112.0), "构造速度")?;
    let engine = ok_or_err(
        OrnamentExpansionEngine::new(KeySignature::f_major(), tempo),
        "初始化引擎",
    )?;
    let c5 = ok_or_err(
        SpelledPitch::new(NoteLetter::C, Accidental::Natural, 5),
        "构造C5",
    )?;

    let note = HostNote {
        note_id: 301,
        start_tick: 960,
        duration_ticks: 960,
        pitch: c5,
        velocity: 88,
        next_pitch: None,
    };

    let lower_baroque = OrnamentSpec::new(OrnamentKind::LowerMordent, PerformanceStyle::Baroque);
    let res_b = ok_or_err(
        engine.expand_note(&note, &lower_baroque),
        "展开巴洛克下波音",
    )?;
    assert_eq!(res_b.events.len(), 3);
    assert_eq!(res_b.events[0].role, OrnamentEventRole::Principal);
    assert_eq!(res_b.events[1].role, OrnamentEventRole::LowerAuxiliary);
    assert_eq!(res_b.events[1].spelled_pitch.letter, NoteLetter::B);
    assert_eq!(res_b.events[1].spelled_pitch.accidental, Accidental::Flat);
    assert_eq!(res_b.events[2].role, OrnamentEventRole::Principal);
    let sum_b: u64 = res_b.events.iter().map(|e| e.duration_ticks).sum();
    assert_eq!(sum_b, note.duration_ticks);

    let upper_romantic = OrnamentSpec::new(OrnamentKind::UpperMordent, PerformanceStyle::Romantic);
    let res_r = ok_or_err(
        engine.expand_note(&note, &upper_romantic),
        "展开浪漫派上波音",
    )?;
    assert_eq!(res_r.events.len(), 3);
    assert!(res_r.events[0].is_pre_beat);
    assert!(res_r.events[1].is_pre_beat);
    assert!(!res_r.events[2].is_pre_beat);
    assert_eq!(res_r.events[2].start_tick, note.start_tick);
    assert_eq!(res_r.events[2].duration_ticks, note.duration_ticks);
    Ok(())
}

#[test]
fn test_turn_and_inverted_turn_including_delayed_mode() -> Result<(), String> {
    let tempo = ok_or_err(TempoContext::standard(96.0), "构造速度")?;
    let engine = ok_or_err(
        OrnamentExpansionEngine::new(KeySignature::c_major(), tempo),
        "初始化引擎",
    )?;
    let g4 = ok_or_err(
        SpelledPitch::new(NoteLetter::G, Accidental::Natural, 4),
        "构造G4",
    )?;

    let note = HostNote {
        note_id: 401,
        start_tick: 1920,
        duration_ticks: 1920,
        pitch: g4,
        velocity: 80,
        next_pitch: None,
    };

    let mut turn_spec = OrnamentSpec::new(OrnamentKind::Turn, PerformanceStyle::Baroque);
    turn_spec.accidental_override = AccidentalOverride::with_lower(Accidental::Sharp);
    let res_turn = ok_or_err(engine.expand_note(&note, &turn_spec), "展开顺回音")?;
    assert_eq!(res_turn.events.len(), 4);
    assert_eq!(res_turn.events[0].spelled_pitch.letter, NoteLetter::A);
    assert_eq!(res_turn.events[1].spelled_pitch.letter, NoteLetter::G);
    assert_eq!(res_turn.events[2].spelled_pitch.letter, NoteLetter::F);
    assert_eq!(
        res_turn.events[2].spelled_pitch.accidental,
        Accidental::Sharp
    );
    assert_eq!(res_turn.events[3].spelled_pitch.letter, NoteLetter::G);
    let sum_turn: u64 = res_turn.events.iter().map(|e| e.duration_ticks).sum();
    assert_eq!(sum_turn, note.duration_ticks);

    let mut delayed_inv = OrnamentSpec::new(OrnamentKind::InvertedTurn, PerformanceStyle::Baroque);
    delayed_inv.turn_delayed = true;
    let res_inv = ok_or_err(engine.expand_note(&note, &delayed_inv), "展开延迟逆回音")?;
    assert_eq!(res_inv.events.len(), 5);
    assert_eq!(res_inv.events[0].role, OrnamentEventRole::Principal);
    assert_eq!(res_inv.events[1].role, OrnamentEventRole::LowerAuxiliary);
    assert_eq!(res_inv.events[3].role, OrnamentEventRole::UpperAuxiliary);
    let sum_inv: u64 = res_inv.events.iter().map(|e| e.duration_ticks).sum();
    assert_eq!(sum_inv, note.duration_ticks);
    Ok(())
}

#[test]
fn test_tempo_adaptive_clamping_and_short_duration_degradation() -> Result<(), String> {
    let mut fast_tempo = ok_or_err(TempoContext::standard(240.0), "构造极快速度")?;
    fast_tempo.min_audible_ms = 90.0;
    fast_tempo.target_trill_hz = 12.0;
    fast_tempo.max_oscillation_hz = 16.0;
    ok_or_err(fast_tempo.validate(), "校验极快速度上下文")?;

    let (step_ticks, eff_hz, clamped) = fast_tempo.adaptive_trill_step_ticks();
    assert!(clamped);
    assert!(step_ticks >= fast_tempo.min_audible_ticks());
    assert!(eff_hz <= 11.5);

    let engine = ok_or_err(
        OrnamentExpansionEngine::new(KeySignature::c_major(), fast_tempo),
        "初始化引擎",
    )?;
    let c5 = ok_or_err(
        SpelledPitch::new(NoteLetter::C, Accidental::Natural, 5),
        "构造C5",
    )?;
    let tiny_note = HostNote {
        note_id: 501,
        start_tick: 0,
        duration_ticks: 120,
        pitch: c5,
        velocity: 76,
        next_pitch: None,
    };
    let spec = OrnamentSpec::new(OrnamentKind::Trill, PerformanceStyle::Baroque);
    let res = ok_or_err(engine.expand_note(&tiny_note, &spec), "极短音符降级展开")?;
    assert_eq!(res.events.len(), 1);
    assert_eq!(res.events[0].duration_ticks, 120);
    assert!(res.diagnostics.iter().any(|d| {
        d.code == DiagnosticCode::DurationTooShortForFullOrnament
            && d.severity == DiagnosticSeverity::Degraded
    }));
    Ok(())
}

#[test]
fn test_batch_expansion_deterministic_snapshot_and_verification() -> Result<(), String> {
    let tempo = ok_or_err(TempoContext::standard(116.0), "构造速度")?;
    let engine = ok_or_err(
        OrnamentExpansionEngine::new(KeySignature::d_minor_harmonic(), tempo),
        "初始化引擎",
    )?;
    let d4 = ok_or_err(
        SpelledPitch::new(NoteLetter::D, Accidental::Natural, 4),
        "构造D4",
    )?;
    let a4 = ok_or_err(
        SpelledPitch::new(NoteLetter::A, Accidental::Natural, 4),
        "构造A4",
    )?;
    let b_flat4 = ok_or_err(
        SpelledPitch::new(NoteLetter::B, Accidental::Flat, 4),
        "构造降B4",
    )?;

    let mut trill_spec = OrnamentSpec::new(OrnamentKind::Trill, PerformanceStyle::Baroque);
    trill_spec.trill_start_policy = TrillStartPolicy::ForceUpperAuxiliary;

    let items = vec![
        (
            HostNote {
                note_id: 601,
                start_tick: 0,
                duration_ticks: 1920,
                pitch: d4,
                velocity: 86,
                next_pitch: Some(a4),
            },
            trill_spec,
        ),
        (
            HostNote {
                note_id: 602,
                start_tick: 1920,
                duration_ticks: 960,
                pitch: a4,
                velocity: 90,
                next_pitch: Some(b_flat4),
            },
            OrnamentSpec::new(OrnamentKind::UpperMordent, PerformanceStyle::Romantic),
        ),
        (
            HostNote {
                note_id: 603,
                start_tick: 2880,
                duration_ticks: 1920,
                pitch: b_flat4,
                velocity: 82,
                next_pitch: None,
            },
            OrnamentSpec::new(OrnamentKind::Turn, PerformanceStyle::Baroque),
        ),
    ];

    let report_a = ok_or_err(engine.expand_batch(&items), "首次批量展开")?;
    let report_b = ok_or_err(engine.expand_batch(&items), "二次批量展开")?;

    assert_eq!(report_a.snapshot, report_b.snapshot);
    assert_eq!(report_a.snapshot.total_host_notes, 3);
    assert_eq!(report_a.snapshot.total_on_beat_ticks, 1920 + 960 + 1920);
    assert!(report_a.summary_zh.contains("确定性指纹"));

    ok_or_err(
        OrnamentExpansionEngine::verify_snapshot(&report_a.results, &report_a.snapshot),
        "校验一致快照",
    )?;

    let mut tampered = report_a.snapshot.clone();
    tampered.fingerprint_fnv1a64 ^= 0x55aa;
    let err_res = OrnamentExpansionEngine::verify_snapshot(&report_a.results, &tampered);
    match err_res {
        Err(err) => {
            assert_eq!(err.category, ErrorCategory::SnapshotMismatch);
            assert!(err.message_zh.contains("状态快照校验失败"));
        }
        Ok(()) => return Err(String::from("篡改后的快照应当校验失败")),
    }
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() -> Result<(), String> {
    match KeySignature::new(9, KeyMode::Major) {
        Err(e) => {
            assert_eq!(e.category, ErrorCategory::InvalidKeySignature);
            assert!(e.message_zh.contains("调号五度圈编号超出范围"));
        }
        Ok(_) => return Err(String::from("非法五度圈编号应当报错")),
    }

    match TempoContext::standard(500.0) {
        Err(e) => {
            assert_eq!(e.category, ErrorCategory::InvalidTempoContext);
            assert!(e.message_zh.contains("速度 BPM 数值非法"));
        }
        Ok(_) => return Err(String::from("非法速度应当报错")),
    }

    match SpelledPitch::new(NoteLetter::G, Accidental::Sharp, 10) {
        Err(e) => {
            assert_eq!(e.category, ErrorCategory::PitchOutOfRange);
            assert!(e.message_zh.contains("超出合法范围"));
        }
        Ok(_) => return Err(String::from("超界音高应当报错")),
    }

    let c4 = ok_or_err(
        SpelledPitch::new(NoteLetter::C, Accidental::Natural, 4),
        "构造C4",
    )?;
    let zero_note = HostNote {
        note_id: 999,
        start_tick: 0,
        duration_ticks: 0,
        pitch: c4,
        velocity: 80,
        next_pitch: None,
    };
    match zero_note.validate() {
        Err(e) => {
            assert_eq!(e.category, ErrorCategory::InvalidHostNote);
            assert!(e.message_zh.contains("时值为 0 刻"));
        }
        Ok(()) => return Err(String::from("零时值音符应当报错")),
    }
    Ok(())
}
