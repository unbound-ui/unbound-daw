use super::{
    ExpressionCurve, ExpressionDimension, MidiNoteExpressionTuningMapper, MtsSysExKind,
    MtsTuningTable, MtsTuningWord, NoteExpressionLane, PitchBendMapping, TuningCombineMode,
    TuningSpecError, decode_single_note_change, encode_single_note_change, xor_checksum,
};

#[test]
fn mts_tuning_word_conversions_and_no_change_sentinel() {
    let nc = MtsTuningWord::no_change();
    assert!(nc.is_no_change());
    assert_eq!(nc.to_bytes(), [0x7F, 0x7F, 0x7F]);
    assert_eq!(nc.to_semitones_f64(), None);
    let nc_hz = nc.to_frequency_hz(440.0);
    assert_eq!(nc_hz, Ok(None));

    let a4 = match MtsTuningWord::from_frequency_hz(440.0, 440.0) {
        Ok(w) => w,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };
    assert_eq!(a4.semitone(), 69);
    assert_eq!(a4.msb(), 0);
    assert_eq!(a4.lsb(), 0);

    let hz = match a4.to_frequency_hz(440.0) {
        Ok(Some(v)) => v,
        _ => {
            assert!(false, "频率还原失败");
            return;
        }
    };
    assert!((hz - 440.0).abs() < 1e-6);

    let shifted = match MtsTuningWord::from_midi_and_cents(60, 125.0) {
        Ok(w) => w,
        Err(e) => {
            assert!(false, "音分转换失败：{}", e);
            return;
        }
    };
    assert_eq!(shifted.semitone(), 61);
    let semi = match shifted.to_semitones_f64() {
        Some(v) => v,
        None => {
            assert!(false, "半音还原失败");
            return;
        }
    };
    assert!((semi - 61.25).abs() < 1e-3);

    assert!(matches!(
        MtsTuningWord::from_bytes([0x80, 0x00, 0x00]),
        Err(TuningSpecError::InvalidMtsBytes { .. })
    ));
    assert!(matches!(
        MtsTuningWord::from_midi_and_cents(128, 0.0),
        Err(TuningSpecError::InvalidMidiNote(128))
    ));
    assert!(matches!(
        MtsTuningWord::from_midi_and_cents(60, f64::NAN),
        Err(TuningSpecError::InvalidCentsOffset(_))
    ));
    assert!(matches!(
        MtsTuningWord::from_frequency_hz(1.0, 440.0),
        Err(TuningSpecError::InvalidFrequency(_))
    ));
    assert!(matches!(
        MtsTuningWord::from_frequency_hz(440.0, 100.0),
        Err(TuningSpecError::InvalidReferencePitch(_))
    ));
}

#[test]
fn mts_bulk_dump_roundtrip_and_checksum_validation() {
    let table = match MtsTuningTable::just_intonation_major("ji-c", 60, 440.0) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "创建纯律表失败：{}", e);
            return;
        }
    };
    assert_eq!(table.table_id(), "ji-c");
    assert_eq!(table.bank_index(), 0);
    assert_eq!(table.program_index(), 1);
    assert_eq!(table.reference_note(), 69);
    assert!((table.reference_hz() - 440.0).abs() < 1e-9);
    assert_eq!(table.name(), "Just Intonation");

    let e4_cents = match table.cents_offset_for_note(64) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "计算音分失败：{}", e);
            return;
        }
    };
    assert!((e4_cents - (-13.686)).abs() < 0.05);

    let encoded = match table.encode_bulk_dump(0x7F) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "全量转储编码失败：{}", e);
            return;
        }
    };
    assert_eq!(encoded.len(), 408);
    assert_eq!(encoded[4], MtsSysExKind::BulkDumpNonRealTime.sub_id_2());

    let decoded = match MtsTuningTable::decode_bulk_dump(&encoded) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "全量转储解码失败：{}", e);
            return;
        }
    };
    assert_eq!(decoded.program_index(), 1);
    assert_eq!(decoded.name(), "Just Intonation");
    for note in 0..=127 {
        assert_eq!(decoded.word_for_note(note), table.word_for_note(note));
    }

    let mut tampered = encoded.clone();
    tampered[200] ^= 0x01;
    assert!(matches!(
        MtsTuningTable::decode_bulk_dump(&tampered),
        Err(TuningSpecError::InvalidMtsChecksum { .. })
    ));

    let oct_msg = match table.encode_scale_octave_2byte(0, true, 0xFFFF) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "八度双字节编码失败：{}", e);
            return;
        }
    };
    assert_eq!(oct_msg.len(), 33);
    assert_eq!(oct_msg[4], MtsSysExKind::ScaleOctave2Byte.sub_id_2());
    assert_eq!(xor_checksum(&[0x01, 0x03]), 0x02);
    assert_eq!(
        MtsSysExKind::BulkDumpNonRealTime.label_zh(),
        "非实时全量律表转储"
    );
    assert_eq!(
        MtsSysExKind::SingleNoteRealTime.label_zh(),
        "实时单音微调变更"
    );
    assert_eq!(
        MtsSysExKind::ScaleOctave1Byte.label_zh(),
        "八度单字节微调映射"
    );
    assert_eq!(
        MtsSysExKind::ScaleOctave2Byte.label_zh(),
        "八度双字节微调映射"
    );
}

#[test]
fn single_note_realtime_sysex_roundtrip_and_errors() {
    let w1 = match MtsTuningWord::from_midi_and_cents(60, 50.0) {
        Ok(w) => w,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let w2 = match MtsTuningWord::from_midi_and_cents(64, -14.0) {
        Ok(w) => w,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let msg = match encode_single_note_change(5, 2, &[(60, w1), (64, w2)]) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(msg.len(), 16);
    assert_eq!(msg[4], MtsSysExKind::SingleNoteRealTime.sub_id_2());

    let (dev, prog, changes) = match decode_single_note_change(&msg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(dev, 5);
    assert_eq!(prog, 2);
    assert_eq!(changes, vec![(60, w1), (64, w2)]);

    assert!(matches!(
        encode_single_note_change(128, 0, &[(60, w1)]),
        Err(TuningSpecError::InvalidDeviceId(128))
    ));
    assert!(matches!(
        encode_single_note_change(0, 128, &[(60, w1)]),
        Err(TuningSpecError::UnsupportedProgramIndex(128))
    ));
    assert!(matches!(
        encode_single_note_change(0, 0, &[]),
        Err(TuningSpecError::EmptyBatchChange)
    ));
}

#[test]
fn preset_scales_and_fingerprint_determinism() {
    let tet = match MtsTuningTable::equal_temperament_12("tet", 440.0) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let pyth = match MtsTuningTable::pythagorean_12("pyth", 60, 440.0) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let mean = match MtsTuningTable::mean_tone_quarter_comma("mean", 60, 440.0) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let qt = match MtsTuningTable::quarter_tone_24_subset("qt", 60, 440.0) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    assert_ne!(tet.fingerprint_fnv1a64(), pyth.fingerprint_fnv1a64());
    assert_ne!(pyth.fingerprint_fnv1a64(), mean.fingerprint_fnv1a64());
    assert_ne!(mean.fingerprint_fnv1a64(), qt.fingerprint_fnv1a64());
    assert_eq!(tet.fingerprint_fnv1a64(), tet.fingerprint_fnv1a64());

    let pyth_g = match pyth.cents_offset_for_note(67) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!((pyth_g - 1.955).abs() < 0.05);

    let mut locked_tbl = tet.clone();
    locked_tbl.set_locked(true);
    assert!(locked_tbl.is_locked());
    assert!(matches!(
        locked_tbl.set_word_for_note(60, MtsTuningWord::no_change()),
        Err(TuningSpecError::ActiveTableLocked(_))
    ));
}

#[test]
fn note_expression_lane_interpolation_and_dimensions() {
    let mut lane = match NoteExpressionLane::new(
        "expr-1",
        ExpressionDimension::Tuning,
        1,
        42,
        60,
        -2.0,
        2.0,
    ) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(lane.dimension().label_zh(), "音高微调");
    assert_eq!(ExpressionDimension::Volume.label_zh(), "音量");
    assert_eq!(ExpressionDimension::Pan.label_zh(), "声像");
    assert_eq!(ExpressionDimension::Brightness.label_zh(), "明亮度");
    assert_eq!(ExpressionDimension::Vibrato.label_zh(), "颤音");
    assert_eq!(ExpressionDimension::Breath.label_zh(), "气息");
    assert_eq!(ExpressionDimension::Pressure.label_zh(), "触后压力");
    assert_eq!(ExpressionDimension::Timbre.label_zh(), "音色");
    assert_eq!(ExpressionDimension::Custom(7).label_zh(), "自定义维度(7)");

    assert!(lane.upsert_point(0, 0.0, ExpressionCurve::Linear).is_ok());
    assert!(
        lane.upsert_point(100, 1.0, ExpressionCurve::StepHold)
            .is_ok()
    );
    assert!(lane.upsert_point(200, 2.0, ExpressionCurve::SCurve).is_ok());
    assert_eq!(lane.point_count(), 3);

    let mid = match lane.evaluate_at_tick(50) {
        Some(v) => v,
        None => {
            assert!(false, "插值返回空");
            return;
        }
    };
    assert!((mid - 0.5).abs() < 1e-6);

    let hold = match lane.evaluate_at_tick(150) {
        Some(v) => v,
        None => {
            assert!(false, "阶梯保持插值返回空");
            return;
        }
    };
    assert!((hold - 1.0).abs() < 1e-6);

    assert!(matches!(
        lane.upsert_point(300, 5.0, ExpressionCurve::Linear),
        Err(TuningSpecError::InvalidExpressionValue(_))
    ));
    assert!(lane.remove_point(200).is_some());
    assert_eq!(lane.point_count(), 2);

    assert!((ExpressionCurve::Exponential.interpolate(0.0, 1.0, 0.5) - 0.25).abs() < 1e-6);
    assert!((ExpressionCurve::Logarithmic.interpolate(0.0, 1.0, 0.5) - 0.75).abs() < 1e-6);
    assert!((ExpressionCurve::SCurve.interpolate(0.0, 1.0, 0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn pitch_bend_mapping_and_combined_mapper_audit() {
    let pb = match PitchBendMapping::new(48.0) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!((pb.semitone_range() - 48.0).abs() < 1e-9);
    assert!(matches!(
        PitchBendMapping::new(0.1),
        Err(TuningSpecError::InvalidPitchBendRange(_))
    ));
    let (raw_zero, _) = pb.to_14bit(0.0);
    assert_eq!(raw_zero, 8192);
    assert!(pb.from_14bit(raw_zero).abs() < 1e-6);

    let mut mapper = MidiNoteExpressionTuningMapper::new(pb, TuningCombineMode::Additive);
    assert_eq!(mapper.combine_mode(), TuningCombineMode::Additive);
    assert!((mapper.pitch_bend_mapping().semitone_range() - 48.0).abs() < 1e-9);

    let ji = match MtsTuningTable::just_intonation_major("ji", 60, 440.0) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let tet = match MtsTuningTable::equal_temperament_12("tet", 440.0) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(mapper.register_table(ji).is_ok());
    assert!(mapper.register_table(tet).is_ok());
    assert!(mapper.pin_table("ji").is_ok());
    assert_eq!(mapper.active_table_id(), Some("ji"));

    let mut lane = match NoteExpressionLane::new(
        "tune-e4",
        ExpressionDimension::Tuning,
        2,
        100,
        64,
        -12.0,
        12.0,
    ) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(lane.upsert_point(0, 0.5, ExpressionCurve::Linear).is_ok());
    assert!(mapper.register_expression_lane(lane).is_ok());

    let frame = match mapper.resolve_pitch_frame(2, 100, 64, 0) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!((frame.expression_tuning_offset - 0.5).abs() < 1e-6);
    assert!((frame.table_semitone_offset - (-0.13686)).abs() < 0.01);
    assert!(!frame.clamped);

    mapper.set_combine_mode(TuningCombineMode::ExpressionOverridesTable);
    let override_frame = match mapper.resolve_pitch_frame(2, 100, 64, 0) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!((override_frame.total_cents_offset - 50.0).abs() < 1e-4);

    mapper.set_combine_mode(TuningCombineMode::TableOnly);
    let table_frame = match mapper.resolve_pitch_frame(2, 100, 64, 0) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!((table_frame.total_cents_offset - (-13.686)).abs() < 0.1);

    mapper.set_combine_mode(TuningCombineMode::ExpressionOnly);
    let expr_frame = match mapper.resolve_pitch_frame(2, 100, 64, 0) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!((expr_frame.total_cents_offset - 50.0).abs() < 1e-4);

    let report = match mapper.audit_invariants() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(report.is_healthy());
    let summary = report.render_summary_zh();
    assert!(summary.contains("正常"));
    assert!(summary.contains("律表数：2"));

    assert!(mapper.activate_table("tet").is_ok());
    assert!(mapper.unpin_table("ji"));
    assert!(mapper.remove_table("ji").is_ok());
    assert!(mapper.get_table("ji").is_none());
    assert!(mapper.get_table_mut("tet").is_some());
    assert!(mapper.get_expression_lane_mut("tune-e4").is_some());
    assert!(mapper.remove_expression_lane("tune-e4").is_ok());
    assert!(matches!(
        mapper.remove_expression_lane("missing"),
        Err(TuningSpecError::NoteExpressionNotFound(_))
    ));
    let small_pb = match PitchBendMapping::new(2.0) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    mapper.set_pitch_bend_mapping(small_pb);
    assert!((mapper.pitch_bend_mapping().semitone_range() - 2.0).abs() < 1e-9);
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let errs = vec![
        TuningSpecError::EmptyScaleName,
        TuningSpecError::EmptyTableId,
        TuningSpecError::EmptyExpressionId,
        TuningSpecError::InvalidChannel(16),
        TuningSpecError::InvalidMidiNote(200),
        TuningSpecError::UnsupportedBankIndex(128),
        TuningSpecError::InvalidScaleDegreeCount(0),
        TuningSpecError::InvalidExpressionRange("bad".to_string()),
        TuningSpecError::InvalidOctaveRatio("bad".to_string()),
        TuningSpecError::DuplicateTuningTable("a".to_string()),
        TuningSpecError::TuningTableNotFound("b".to_string()),
        TuningSpecError::DuplicateNoteExpression("c".to_string()),
        TuningSpecError::InvariantViolation("d".to_string()),
    ];
    for err in errs {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
