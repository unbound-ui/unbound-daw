use super::*;

#[test]
fn parse_and_compile_standard_12tet() {
    let scl_text = "\
! 12tet.scl
12-tone equal temperament
12
!
100.0
200.0
300.0
400.0
500.0
600.0
700.0
800.0
900.0
1000.0
1100.0
2/1
";
    let scale = parse_scl(scl_text).ok().into_iter().next();
    assert!(scale.is_some());
    let Some(scale) = scale else {
        return;
    };
    assert_eq!(scale.degree_count(), 12);
    assert!(scale.is_monotonic());
    assert!(scale.is_octave_equivalent(1e-6));

    let kbm = KbmMapping::standard_12tet();
    let table_res = compile_tuning_table(&scale, &kbm);
    assert!(table_res.is_ok());
    let Ok(table) = table_res else {
        return;
    };
    let stats = table.deviation_stats();
    assert_eq!(stats.mapped_count, 128);
    assert_eq!(stats.unmapped_count, 0);
    assert!(stats.max_abs_deviation_cents < 1e-6);

    let a4 = table.frequency_hz(69);
    assert!(a4.is_ok());
    if let Ok(freq) = a4 {
        assert!((freq - 440.0).abs() < 1e-6);
    }
    let c4 = table.frequency_hz(60);
    assert!(c4.is_ok());
    if let Ok(freq) = c4 {
        assert!((freq - 261.625_565_3).abs() < 1e-4);
    }
}

#[test]
fn scl_and_kbm_roundtrip_format() {
    let scale = build_preset_scale(ScalePresetKind::JustIntonation5Limit);
    let formatted_scl = scale.format_scl();
    let reparsed_scl = parse_scl(&formatted_scl);
    assert!(reparsed_scl.is_ok());
    if let Ok(parsed) = reparsed_scl {
        assert_eq!(parsed.degree_count(), scale.degree_count());
        assert!(parsed.is_octave_equivalent(1e-6));
    }

    let kbm = KbmMapping::standard_12tet();
    let formatted_kbm = kbm.format_kbm();
    let reparsed_kbm = parse_kbm(&formatted_kbm);
    assert!(reparsed_kbm.is_ok());
    if let Ok(parsed) = reparsed_kbm {
        assert_eq!(parsed.map_size, kbm.map_size);
        assert_eq!(parsed.reference_note, kbm.reference_note);
        assert!((parsed.reference_freq_hz - kbm.reference_freq_hz).abs() < 1e-6);
    }
}

#[test]
fn parse_kbm_with_unmapped_keys_and_bounds() {
    let kbm_text = "\
! custom map
5
48
72
60
60
261.625565
5
0
x
1
2
3
";
    let kbm_res = parse_kbm(kbm_text);
    assert!(kbm_res.is_ok());
    let Ok(kbm) = kbm_res else {
        return;
    };
    assert_eq!(kbm.entries, vec![Some(0), None, Some(1), Some(2), Some(3)]);

    let scale = build_preset_scale(ScalePresetKind::Slendro5);
    let table_res = compile_tuning_table(&scale, &kbm);
    assert!(table_res.is_ok());
    let Ok(table) = table_res else {
        return;
    };
    assert!(table.unmapped_keys.contains(&47));
    assert!(table.unmapped_keys.contains(&73));
    assert!(table.unmapped_keys.contains(&61));
    let mapped_entry = table.entry(60);
    assert!(mapped_entry.is_ok());
    if let Ok(entry) = mapped_entry {
        assert!(entry.mapped);
        assert!((entry.frequency_hz - 261.625_565).abs() < 1e-5);
    }
}

#[test]
fn preset_just_intonation_and_quarter_tone_offsets() {
    let ji = compile_preset_table(ScalePresetKind::JustIntonation5Limit, 60, 261.625_565);
    assert!(ji.is_ok());
    if let Ok(table) = ji {
        let major_third = table.cents_offset_from_12tet(64);
        assert!(major_third.is_ok());
        if let Ok(cents) = major_third {
            assert!((cents - (-13.686_286)).abs() < 1e-2);
        }
        let fifth = table.cents_offset_from_12tet(67);
        assert!(fifth.is_ok());
        if let Ok(cents) = fifth {
            assert!((cents - 1.955_001).abs() < 1e-2);
        }
    }

    let qt = compile_preset_table(ScalePresetKind::QuarterTone24, 60, 261.625_565);
    assert!(qt.is_ok());
    if let Ok(table) = qt {
        let step1 = table.cents_offset_from_12tet(61);
        assert!(step1.is_ok());
        if let Ok(cents) = step1 {
            assert!((cents - (-50.0)).abs() < 1e-4);
        }
    }
}

#[test]
fn mpe_pitch_bend_and_mts_bytes() {
    let table_res = compile_preset_table(ScalePresetKind::QuarterTone24, 69, 440.0);
    assert!(table_res.is_ok());
    let Ok(table) = table_res else {
        return;
    };
    let pb_map = table.build_mpe_pitch_bend_map(2.0);
    assert!(pb_map.is_ok());
    if let Ok(map) = pb_map {
        assert_eq!(map.get(&69).copied(), Some(8_192));
    }
    assert!(table.build_mpe_pitch_bend_map(0.0).is_err());

    let mts = table.to_mts_sysex_tuning_offsets();
    assert_eq!(mts.len(), 128);
    assert_eq!(quantize_cents_to_mts_bytes(69.0), [69, 0, 0]);
    let half = quantize_cents_to_mts_bytes(69.5);
    assert_eq!(half[0], 69);
    assert_eq!(half[1], 64);
    assert_eq!(half[2], 0);
}

#[test]
fn table_diff_nearest_key_and_checksum() {
    let eq = compile_preset_table(ScalePresetKind::Equal12, 69, 440.0);
    let mt = compile_preset_table(ScalePresetKind::MeanToneQuarterComma, 69, 440.0);
    assert!(eq.is_ok());
    assert!(mt.is_ok());
    let (Ok(eq), Ok(mt)) = (eq, mt) else {
        return;
    };

    assert_ne!(eq.checksum_fnv1a64(), mt.checksum_fnv1a64());
    assert_eq!(eq.nearest_mapped_key(440.0), Some(69));
    assert_eq!(eq.nearest_mapped_key(0.0), None);

    let report = diff_tables(&eq, &mt);
    assert!(report.changed_key_count > 0);
    assert!(report.max_delta_cents > 1.0);
    assert!(report.unmapped_mismatch_keys.is_empty());

    let summary = mt.export_summary_zh();
    assert!(summary.contains("参考键"));
    assert!(summary.contains("最大绝对偏移"));
}

#[test]
fn chinese_errors_on_invalid_inputs() {
    let err1 = parse_scl("   ");
    assert!(err1.is_err());
    if let Err(e) = err1 {
        assert!(e.message_zh().contains("为空"));
    }

    let err2 = parse_scl("bad\n3\n100.0\n200.0\n");
    assert!(err2.is_err());
    if let Err(e) = err2 {
        assert!(e.message_zh().contains("不匹配"));
    }

    let err3 = parse_scl("neg\n1\n-3/2\n");
    assert!(err3.is_err());
    if let Err(e) = err3 {
        assert!(e.message_zh().contains("正数"));
    }

    let err4 = parse_kbm("12\n80\n60\n60\n69\n440.0\n12\n");
    assert!(err4.is_err());
    if let Err(e) = err4 {
        assert!(e.message_zh().contains("起始键"));
    }

    let err5 = freq_ratio_to_cents(-1.0);
    assert!(err5.is_err());
    if let Err(e) = err5 {
        assert!(e.message_zh().contains("频率比值无效"));
    }
}

#[test]
fn bohlen_pierce_non_octave_period() {
    let bp = build_preset_scale(ScalePresetKind::BohlenPierce13);
    assert!(!bp.is_octave_equivalent(5.0));
    let period = bp.period_cents();
    assert!(period.is_ok());
    if let Ok(cents) = period {
        assert!((cents - 1_901.955_001).abs() < 1e-2);
    }
    let table = compile_preset_table(ScalePresetKind::BohlenPierce13, 60, 261.625_565);
    assert!(table.is_ok());
    if let Ok(t) = table {
        let tritave = t.frequency_hz(73);
        assert!(tritave.is_ok());
        if let Ok(freq) = tritave {
            assert!((freq - 261.625_565 * 3.0).abs() < 1e-3);
        }
    }
}
