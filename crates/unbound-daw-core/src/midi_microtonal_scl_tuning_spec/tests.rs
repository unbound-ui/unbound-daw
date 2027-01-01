use super::{
    KbmMapping, MpePitchBend, MpeTuningSpec, PitchInterval, SclScale, SclTuningError, TuningTable,
};

#[test]
fn parse_standard_12tet_with_comments_and_labels() {
    let scl = "\u{feff}! 12-TET.scl\n!\n12 平均律\n12\n! 音级表\n 100.0 C#\n 200.0 D\n 300.0 Eb\n 400.0 E\n 500.0 F\n 600.0 F#\n 700.0 G\n 800.0 Ab\n 900.0 A\n 1000.0 Bb\n 1100.0 B\n 2/1 C\n";
    let parsed = SclScale::parse(scl);
    assert!(parsed.is_ok());
    if let Ok(scale) = parsed {
        assert_eq!(scale.description, "12 平均律");
        assert_eq!(scale.degree_count(), 12);
        assert!((scale.period_cents() - 1200.0).abs() < 1e-6);
        assert!((scale.degree_cents(0) - 0.0).abs() < 1e-6);
        assert!((scale.degree_cents(7) - 700.0).abs() < 1e-6);
        assert!((scale.degree_cents(12) - 1200.0).abs() < 1e-6);
        assert!((scale.degree_cents(-1) - (-100.0)).abs() < 1e-6);
    }
}

#[test]
fn parse_just_intonation_and_integer_ratio() {
    let scl = "纯律测试\n3\n5/4\n3/2\n2\n";
    let parsed = SclScale::parse(scl);
    assert!(parsed.is_ok());
    if let Ok(scale) = parsed {
        assert_eq!(
            scale.degrees[0],
            PitchInterval::Ratio {
                numerator: 5,
                denominator: 4,
            }
        );
        assert_eq!(
            scale.degrees[1],
            PitchInterval::Ratio {
                numerator: 3,
                denominator: 2,
            }
        );
        assert_eq!(
            scale.degrees[2],
            PitchInterval::Ratio {
                numerator: 2,
                denominator: 1,
            }
        );
        assert!((scale.degrees[0].to_cents() - 386.313714).abs() < 1e-4);
        assert!((scale.degrees[1].to_ratio() - 1.5).abs() < 1e-9);
    }
}

#[test]
fn parse_rejects_invalid_inputs_with_chinese_errors() {
    let empty_err = SclScale::parse("   \n  ");
    assert_eq!(empty_err, Err(SclTuningError::EmptyDocument));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("空"));
    }

    let zero_err = SclScale::parse("零音级\n0\n");
    assert_eq!(zero_err, Err(SclTuningError::ZeroDegreeCount));

    let mismatch_err = SclScale::parse("数量不符\n3\n100.0\n200.0\n");
    assert_eq!(
        mismatch_err,
        Err(SclTuningError::DegreeCountMismatch {
            declared: 3,
            actual: 2,
        })
    );

    let bad_ratio = SclScale::parse("零分母\n1\n2/0\n");
    assert_eq!(
        bad_ratio,
        Err(SclTuningError::NonPositiveRatio {
            line: 3,
            raw: "2/0".to_string(),
        })
    );

    let bad_syntax = SclScale::parse("非法语法\n1\n1.5/2\n");
    assert_eq!(
        bad_syntax,
        Err(SclTuningError::InvalidPitchSyntax {
            line: 3,
            raw: "1.5/2".to_string(),
        })
    );
}

#[test]
fn roundtrip_format_scl_preserves_intervals() {
    let original = SclScale::just_intonation_12();
    let text = original.format_scl();
    let parsed = SclScale::parse(&text);
    assert!(parsed.is_ok());
    if let Ok(scale) = parsed {
        assert_eq!(scale.degree_count(), 12);
        for i in 0..12 {
            let diff = (scale.degrees[i].to_cents() - original.degrees[i].to_cents()).abs();
            assert!(diff < 1e-6);
        }
    }
}

#[test]
fn compile_12tet_and_query_frequencies() {
    let scale_res = SclScale::equal_temperament(12);
    assert!(scale_res.is_ok());
    if let Ok(scale) = scale_res {
        let table_res = TuningTable::compile(scale, KbmMapping::standard_a440());
        assert!(table_res.is_ok());
        if let Ok(table) = table_res {
            if let Ok(f69) = table.frequency_hz(69) {
                assert!((f69 - 440.0).abs() < 1e-6);
            } else {
                assert!(false);
            }
            if let Ok(f57) = table.frequency_hz(57) {
                assert!((f57 - 220.0).abs() < 1e-6);
            } else {
                assert!(false);
            }
            if let Ok(f81) = table.frequency_hz(81) {
                assert!((f81 - 880.0).abs() < 1e-6);
            } else {
                assert!(false);
            }
            if let Ok(dev60) = table.cents_deviation_from_12tet(60) {
                assert!(dev60.abs() < 1e-6);
            } else {
                assert!(false);
            }

            let nearest = table.nearest_midi_note(440.0);
            assert!(nearest.is_ok());
            if let Ok((note, cents)) = nearest {
                assert_eq!(note, 69);
                assert!(cents.abs() < 1e-6);
            }
        }
    }
}

#[test]
fn compile_24tet_quarter_tone_and_mpe_roundtrip() {
    let scale_res = SclScale::equal_temperament(24);
    assert!(scale_res.is_ok());
    if let Ok(scale) = scale_res {
        let table_res = TuningTable::compile(scale, KbmMapping::standard_a440());
        assert!(table_res.is_ok());
        if let Ok(table) = table_res {
            let dev_70 = match table.cents_deviation_from_12tet(70) {
                Ok(val) => val,
                Err(_) => 0.0,
            };
            assert!((dev_70 - (-50.0)).abs() < 1e-4);

            let mpe_res = MpeTuningSpec::new(48.0);
            assert!(mpe_res.is_ok());
            if let Ok(mpe) = mpe_res {
                let encoded = mpe.encode_note(&table, 70);
                assert!(encoded.is_ok());
                if let Ok(bend) = encoded {
                    let bytes = bend.to_midi_bytes();
                    let rebuilt = MpePitchBend::from_midi_bytes(bytes[0], bytes[1]);
                    assert_eq!(rebuilt, bend.bend_14bit);
                    let decoded = mpe.decode_cents(bend);
                    assert!((decoded - dev_70).abs() < 1.0);
                }
            }
        }
    }
}

#[test]
fn pythagorean_and_mpe_range_boundaries() {
    let table_res = TuningTable::compile(SclScale::pythagorean_12(), KbmMapping::standard_a440());
    assert!(table_res.is_ok());
    if let Ok(table) = table_res {
        if let Ok(fifth_hz) = table.frequency_hz(64) {
            assert!(fifth_hz > 320.0 && fifth_hz < 340.0);
        } else {
            assert!(false);
        }
    }

    let tight = MpeTuningSpec::new(2.0);
    assert!(tight.is_ok());
    if let Ok(mpe) = tight {
        let out_of_range = mpe.encode_deviation_cents(60, 250.0);
        assert!(matches!(
            out_of_range,
            Err(SclTuningError::PitchOutOfRange { .. })
        ));
        let freq_bend = mpe.encode_frequency_hz(440.0 * 2.0_f64.powf(1.0 / 12.0), 69, 440.0);
        assert!(freq_bend.is_ok());
        if let Ok(bend) = freq_bend {
            assert!((mpe.decode_cents(bend) - 100.0).abs() < 0.5);
        }
    }

    assert!(matches!(
        MpeTuningSpec::new(0.0),
        Err(SclTuningError::InvalidBendRange { .. })
    ));
    assert!(matches!(
        MpeTuningSpec::new(120.0),
        Err(SclTuningError::InvalidBendRange { .. })
    ));
    assert_eq!(
        MpeTuningSpec::new(48.0)
            .ok()
            .and_then(|m| m.encode_deviation_cents(128, 0.0).err()),
        Some(SclTuningError::InvalidMidiNote { note: 128 })
    );
}
