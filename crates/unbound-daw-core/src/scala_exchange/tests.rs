use super::{
    DEFAULT_SCALA_MPE_BEND_RANGE_SEMITONES, MPE_PITCH_BEND_CENTER, MTS_BULK_DUMP_SYSEX_LEN,
    MTS_SINGLE_NOTE_SYSEX_LEN, ScalaExchangeError, ScalaKbmDoc, ScalaPitchValue, ScalaScaleDoc,
    TuningKeyFreqSnapshot, compute_mpe_bend_for_freq, decode_mts_bulk_dump_sysex,
    encode_mts_bulk_dump_sysex, encode_mts_single_note_sysex, evaluate_scala_table_hz, format_kbm,
    format_scl, freq_hz_to_mts_word, is_within_default_mpe_bend_limits, mts_word_to_freq_hz,
    parse_kbm, parse_scl, recommended_mpe_bend_range_for_cent_precision,
};

fn cent_diff(a_hz: f64, b_hz: f64) -> f64 {
    (1200.0 * (a_hz / b_hz).log2()).abs()
}

fn sanfen_sunyi_scl_text() -> &'static str {
    concat!(
        "! sanfen_sunyi.scl\r\n",
        "! Chinese Sanfen Sunyi 12-tone tuning\r\n",
        "Sanfen Sunyi 12-Tone\r\n",
        " 12\r\n",
        "!\r\n",
        " 2187/2048  Dalu\r\n",
        " 9/8        Taicu\r\n",
        " 19683/16384 Jiazhong\r\n",
        " 81/64      Guxi\r\n",
        " 177147/131072 Zhonglu\r\n",
        " 729/512    Ruibin\r\n",
        " 3/2        Linzhong\r\n",
        " 6561/4096  Yize\r\n",
        " 27/16      Nanlu\r\n",
        " 59049/32768 Wuyi\r\n",
        " 243/128    Yingzhong\r\n",
        " 2\r\n",
    )
}

#[test]
fn parse_and_roundtrip_sanfen_sunyi_scl() -> Result<(), ScalaExchangeError> {
    let doc = parse_scl(sanfen_sunyi_scl_text())?;
    assert_eq!(doc.description, "Sanfen Sunyi 12-Tone");
    assert_eq!(doc.degrees.len(), 12);
    assert_eq!(
        doc.degrees[4],
        ScalaPitchValue::Ratio {
            numerator: 177147,
            denominator: 131072,
        }
    );
    assert_eq!(
        doc.degrees[6],
        ScalaPitchValue::Ratio {
            numerator: 3,
            denominator: 2,
        }
    );
    assert_eq!(
        doc.degrees[11],
        ScalaPitchValue::Ratio {
            numerator: 2,
            denominator: 1,
        }
    );

    let zhonglu_cents = doc.degrees[4].to_cents()?;
    let expected_zhonglu = 1200.0 * (177_147.0_f64 / 131_072.0_f64).log2();
    assert!((zhonglu_cents - expected_zhonglu).abs() < 1e-12);
    let pythagorean_comma = zhonglu_cents - 1200.0 * (4.0_f64 / 3.0_f64).log2();
    assert!((pythagorean_comma - 23.460_010_384_649).abs() < 1e-6);

    let formatted = format_scl(&doc)?;
    let reparsed = parse_scl(&formatted)?;
    assert_eq!(doc, reparsed);

    let table_a = evaluate_scala_table_hz(&doc, None)?;
    let table_b = evaluate_scala_table_hz(&reparsed, None)?;
    let mut max_err_cents = 0.0f64;
    for key in 0..128 {
        match (table_a[key], table_b[key]) {
            (Some(fa), Some(fb)) => {
                max_err_cents = max_err_cents.max(cent_diff(fa, fb));
            }
            _ => {
                return Err(ScalaExchangeError::InvalidScale {
                    message: format!("键 {key} 意外为空"),
                });
            }
        }
    }
    assert!(max_err_cents <= 1e-6);
    if let Some(a4_hz) = table_a[69] {
        assert!((a4_hz - 440.0).abs() <= 1e-12);
    }
    Ok(())
}

#[test]
fn parse_and_roundtrip_cents_scale_and_bohlen_pierce() -> Result<(), ScalaExchangeError> {
    let mut degrees = Vec::with_capacity(19);
    for idx in 1..=19 {
        degrees.push(ScalaPitchValue::Cents(1200.0 * (idx as f64) / 19.0));
    }
    let edo19 = ScalaScaleDoc {
        description: "19-EDO Precision".to_string(),
        degrees,
    };
    let text = format_scl(&edo19)?;
    let reparsed = parse_scl(&text)?;
    let table_orig = evaluate_scala_table_hz(&edo19, None)?;
    let table_rt = evaluate_scala_table_hz(&reparsed, None)?;
    for key in 0..128 {
        if let (Some(fa), Some(fb)) = (table_orig[key], table_rt[key]) {
            assert!(cent_diff(fa, fb) <= 1e-6);
        } else {
            return Err(ScalaExchangeError::InvalidScale {
                message: "19-EDO 键位缺失".to_string(),
            });
        }
    }

    let bp_text = "Bohlen-Pierce 13-ED3\n13\n146.3042307\n292.6084615\n438.9126922\n585.2169230\n731.5211537\n877.8253845\n1024.1296152\n1170.4338460\n1316.7380767\n1463.0423075\n1609.3465382\n1755.6507690\n3/1\n";
    let bp = parse_scl(bp_text)?;
    let bp_table = evaluate_scala_table_hz(&bp, None)?;
    if let (Some(f60), Some(f73)) = (bp_table[60], bp_table[73]) {
        assert!((f73 / f60 - 3.0).abs() < 1e-9);
    } else {
        return Err(ScalaExchangeError::InvalidScale {
            message: "Bohlen-Pierce 键位缺失".to_string(),
        });
    }
    Ok(())
}

#[test]
fn scl_parse_rejects_invalid_inputs_with_line_numbers() {
    let neg_cents = parse_scl("Bad\n1\n-100.0\n");
    assert!(matches!(
        neg_cents,
        Err(ScalaExchangeError::SclParse { line: 3, .. })
    ));

    let zero_den = parse_scl("! comment\nBad\n1\n3/0\n");
    assert!(matches!(
        zero_den,
        Err(ScalaExchangeError::SclParse { line: 4, .. })
    ));

    let missing_line = parse_scl("Bad\n2\n5/4\n");
    assert!(matches!(
        missing_line,
        Err(ScalaExchangeError::SclParse { line: 3, .. })
    ));

    let zero_count = parse_scl("Bad\n0\n");
    assert!(matches!(
        zero_count,
        Err(ScalaExchangeError::SclParse { line: 2, .. })
    ));

    let extra_line = parse_scl("Bad\n1\n2/1\n3/2\n");
    assert!(matches!(
        extra_line,
        Err(ScalaExchangeError::SclParse { line: 4, .. })
    ));
}

#[test]
fn kbm_parse_format_and_evaluate_with_unmapped_keys() -> Result<(), ScalaExchangeError> {
    let kbm_text = concat!(
        "! Pentatonic keyboard mapping\r\n",
        "12\r\n",
        "36\r\n",
        "84\r\n",
        "60\r\n",
        "69\r\n",
        "432.0\r\n",
        "5\r\n",
        "0\r\n",
        "x\r\n",
        "1\r\n",
        "x\r\n",
        "2\r\n",
        "x\r\n",
        "x\r\n",
        "3\r\n",
        "x\r\n",
        "4\r\n",
        "x\r\n",
        "x\r\n",
    );
    let kbm = parse_kbm(kbm_text)?;
    assert_eq!(kbm.map_size, 12);
    assert_eq!(kbm.first_midi_key, 36);
    assert_eq!(kbm.last_midi_key, 84);
    assert_eq!(kbm.reference_midi_key, 69);
    assert!((kbm.reference_freq_hz - 432.0).abs() <= 1e-12);
    assert_eq!(kbm.key_mapping[1], None);
    assert_eq!(kbm.key_mapping[9], Some(4));

    let formatted = format_kbm(&kbm)?;
    let reparsed = parse_kbm(&formatted)?;
    assert_eq!(kbm, reparsed);

    let pentatonic_scl = parse_scl("Pentatonic\n5\n9/8\n5/4\n3/2\n5/3\n2/1\n")?;
    let table_a = evaluate_scala_table_hz(&pentatonic_scl, Some(&kbm))?;
    let table_b = evaluate_scala_table_hz(&pentatonic_scl, Some(&reparsed))?;

    assert!(table_a[35].is_none());
    assert!(table_a[85].is_none());
    assert!(table_a[61].is_none());
    if let Some(ref_hz) = table_a[69] {
        assert!((ref_hz - 432.0).abs() <= 1e-12);
    } else {
        return Err(ScalaExchangeError::InvalidKbm {
            message: "参考键 69 不应为空".to_string(),
        });
    }
    for key in 0..128 {
        match (table_a[key], table_b[key]) {
            (Some(fa), Some(fb)) => assert!(cent_diff(fa, fb) <= 1e-6),
            (None, None) => {}
            _ => {
                return Err(ScalaExchangeError::InvalidKbm {
                    message: "往返后映射状态不一致".to_string(),
                });
            }
        }
    }

    let snapshot = TuningKeyFreqSnapshot::from_optional_table(&table_a, kbm.reference_freq_hz);
    assert!(snapshot.active[69]);
    assert!(!snapshot.active[61]);
    assert!(!snapshot.active[35]);
    assert!((snapshot.entries_hz[69] - 432.0).abs() <= 1e-12);
    Ok(())
}

#[test]
fn kbm_rejects_unmapped_reference_key_and_invalid_ranges() -> Result<(), ScalaExchangeError> {
    let scl = parse_scl(
        "12-TET\n12\n100.0\n200.0\n300.0\n400.0\n500.0\n600.0\n700.0\n800.0\n900.0\n1000.0\n1100.0\n1200.0\n",
    )?;
    let bad_kbm = ScalaKbmDoc {
        map_size: 2,
        first_midi_key: 0,
        last_midi_key: 127,
        middle_midi_key: 60,
        reference_midi_key: 61,
        reference_freq_hz: 440.0,
        formal_octave_degree: 12,
        key_mapping: vec![Some(0), None],
    };
    assert!(matches!(
        evaluate_scala_table_hz(&scl, Some(&bad_kbm)),
        Err(ScalaExchangeError::InvalidKbm { .. })
    ));

    let bad_range = parse_kbm("0\n80\n40\n60\n69\n440.0\n12\n");
    assert!(matches!(
        bad_range,
        Err(ScalaExchangeError::KbmParse { line: 3, .. })
    ));
    Ok(())
}

#[test]
fn mts_single_note_and_bulk_dump_precision_and_checksum() -> Result<(), ScalaExchangeError> {
    let a4_word = freq_hz_to_mts_word(440.0)?;
    assert_eq!(a4_word.semitone, 69);
    assert_eq!(a4_word.msb, 0);
    assert_eq!(a4_word.lsb, 0);
    assert!((mts_word_to_freq_hz(a4_word) - 440.0).abs() <= 1e-12);

    let single = encode_mts_single_note_sysex(0x7F, 0x00, 69, 440.0)?;
    assert_eq!(single.len(), MTS_SINGLE_NOTE_SYSEX_LEN);
    assert_eq!(single[0], 0xF0);
    assert_eq!(single[1], 0x7F);
    assert_eq!(single[3], 0x08);
    assert_eq!(single[4], 0x02);
    assert_eq!(single[7], 69);
    assert_eq!(single[8], 69);
    assert_eq!(single[11], 0xF7);

    let doc = parse_scl(sanfen_sunyi_scl_text())?;
    let c_anchored_kbm = ScalaKbmDoc {
        map_size: 0,
        first_midi_key: 0,
        last_midi_key: 127,
        middle_midi_key: 60,
        reference_midi_key: 60,
        reference_freq_hz: 440.0 * 2.0_f64.powf(-9.0 / 12.0),
        formal_octave_degree: 12,
        key_mapping: Vec::new(),
    };
    let opt_table = evaluate_scala_table_hz(&doc, Some(&c_anchored_kbm))?;
    let mut freqs = [440.0f64; 128];
    for (idx, slot) in freqs.iter_mut().enumerate() {
        if let Some(hz) = opt_table[idx] {
            *slot = hz;
        }
    }

    let dump = encode_mts_bulk_dump_sysex(0x00, 0x03, "SanfenSunyi12", &freqs)?;
    assert_eq!(dump.len(), MTS_BULK_DUMP_SYSEX_LEN);
    let (decoded_name, decoded_freqs) = decode_mts_bulk_dump_sysex(&dump)?;
    assert_eq!(decoded_name, "SanfenSunyi12");

    let mut max_err_cents = 0.0f64;
    for key in 0..128 {
        max_err_cents = max_err_cents.max(cent_diff(freqs[key], decoded_freqs[key]));
    }
    assert!(max_err_cents <= 0.005);

    let mut tampered = dump;
    tampered[50] ^= 0x01;
    assert!(matches!(
        decode_mts_bulk_dump_sysex(&tampered),
        Err(ScalaExchangeError::SysexChecksumMismatch { .. })
    ));

    assert!(matches!(
        freq_hz_to_mts_word(0.0),
        Err(ScalaExchangeError::InvalidFrequency { .. })
    ));
    assert!(matches!(
        encode_mts_single_note_sysex(0x80, 0, 69, 440.0),
        Err(ScalaExchangeError::InvalidMidiParameter { .. })
    ));
    Ok(())
}

#[test]
fn mpe_bend_precision_and_recommended_range() -> Result<(), ScalaExchangeError> {
    assert_eq!(DEFAULT_SCALA_MPE_BEND_RANGE_SEMITONES, 48);
    assert!(is_within_default_mpe_bend_limits(0.0));
    assert!(is_within_default_mpe_bend_limits(48.0));
    assert!(!is_within_default_mpe_bend_limits(49.0));

    let exact_a4 = compute_mpe_bend_for_freq(440.0, 440.0, DEFAULT_SCALA_MPE_BEND_RANGE_SEMITONES)?;
    assert_eq!(exact_a4.base_midi_key, 69);
    assert_eq!(exact_a4.pitch_bend_14bit, MPE_PITCH_BEND_CENTER);
    assert!(exact_a4.residual_error_cents.abs() <= 1e-12);

    let rec_range = recommended_mpe_bend_range_for_cent_precision(50.0, 0.01);
    assert_eq!(rec_range, 1);

    let doc = parse_scl(sanfen_sunyi_scl_text())?;
    let opt_table = evaluate_scala_table_hz(&doc, None)?;
    let mut max_err_cents = 0.0f64;
    for hz in opt_table.into_iter().flatten() {
        let bend = compute_mpe_bend_for_freq(hz, 440.0, rec_range)?;
        max_err_cents = max_err_cents.max(bend.residual_error_cents.abs());
        assert!(bend.pitch_bend_14bit <= 16383);
    }
    assert!(max_err_cents <= 0.01);

    assert!(matches!(
        compute_mpe_bend_for_freq(440.0, 440.0, 0),
        Err(ScalaExchangeError::InvalidMpeParameter { .. })
    ));
    assert!(matches!(
        compute_mpe_bend_for_freq(440.0, 440.0, 97),
        Err(ScalaExchangeError::InvalidMpeParameter { .. })
    ));
    Ok(())
}
