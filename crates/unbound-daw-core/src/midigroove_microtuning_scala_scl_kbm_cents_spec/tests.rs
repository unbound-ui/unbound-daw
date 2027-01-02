use super::{KbmMapping, MicrotuningError, PitchInterval, PureRatio, SclScale, TuningTable};

fn sample_just_12_scl() -> &'static str {
    "! just12.scl\n\
     ! 十二律纯律示例\n\
     12-tone just intonation\n\
     12\n\
     !\n\
     16/15\n\
     9/8\n\
     6/5\n\
     5/4\n\
     4/3\n\
     45/32\n\
     3/2\n\
     8/5\n\
     5/3\n\
     9/5\n\
     15/8\n\
     2/1\n"
}

fn sample_12tet_scl() -> &'static str {
    "! 12tet.scl\n\
     12-tone equal temperament\n\
     12\n\
     100.0\n\
     200.0\n\
     300.0\n\
     400.0\n\
     500.0\n\
     600.0\n\
     700.0\n\
     800.0\n\
     900.0\n\
     1000.0\n\
     1100.0\n\
     1200.0\n"
}

#[test]
fn pure_ratio_reduces_and_converts_cents() -> Result<(), String> {
    let ratio = match PureRatio::new(6, 4) {
        Some(r) => r,
        None => return Err("比值构造失败".to_string()),
    };
    assert_eq!(ratio.numerator(), 3);
    assert_eq!(ratio.denominator(), 2);
    let cents = ratio.to_cents();
    assert!((cents - 701.9550008653874).abs() < 1e-6);
    assert_eq!(PureRatio::new(0, 2), None);
    assert_eq!(PureRatio::new(3, 0), None);
    Ok(())
}

#[test]
fn parse_scl_with_ratios_and_comments() -> Result<(), String> {
    let scale = match SclScale::parse(sample_just_12_scl()) {
        Ok(s) => s,
        Err(err) => return Err(err.to_string()),
    };
    assert_eq!(scale.description(), "12-tone just intonation");
    assert_eq!(scale.len(), 12);
    assert!((scale.period_cents() - 1200.0).abs() < 1e-9);
    let fifth = scale.intervals()[6];
    match fifth {
        PitchInterval::Ratio(r) => {
            assert_eq!(r.numerator(), 3);
            assert_eq!(r.denominator(), 2);
        }
        PitchInterval::Cents(_) => return Err("纯律五度应解析为比值".to_string()),
    }
    let devs = scale.twelve_tet_deviation_cents();
    assert_eq!(devs.len(), 12);
    assert!((devs[6] - 1.9550008653874).abs() < 1e-6);
    Ok(())
}

#[test]
fn parse_scl_integer_treated_as_ratio() -> Result<(), String> {
    let scl = "整数比值测试\n2\n3/2\n2\n";
    let scale = match SclScale::parse(scl) {
        Ok(s) => s,
        Err(err) => return Err(err.to_string()),
    };
    assert_eq!(scale.len(), 2);
    assert!((scale.period_cents() - 1200.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn parse_scl_rejects_non_monotonic_intervals() {
    let scl = "非单调测试\n3\n200.0\n150.0\n1200.0\n";
    let err = SclScale::parse(scl);
    assert!(matches!(
        err,
        Err(MicrotuningError::NonMonotonicInterval { .. })
    ));
}

#[test]
fn parse_scl_rejects_zero_or_negative_or_bad_ratio() {
    let zero_scl = "零音程\n2\n0.0\n1200.0\n";
    assert!(matches!(
        SclScale::parse(zero_scl),
        Err(MicrotuningError::NonPositiveInterval { .. })
    ));

    let neg_scl = "负音程\n2\n-100.0\n1200.0\n";
    assert!(matches!(
        SclScale::parse(neg_scl),
        Err(MicrotuningError::NonPositiveInterval { .. })
    ));

    let bad_den = "零分母\n2\n3/0\n2/1\n";
    assert!(matches!(
        SclScale::parse(bad_den),
        Err(MicrotuningError::InvalidRatioDenominator { .. })
    ));

    let mismatch = "条目不足\n3\n100.0\n200.0\n";
    assert!(matches!(
        SclScale::parse(mismatch),
        Err(MicrotuningError::EntryCountMismatch {
            wanted: 3,
            actual: 2
        })
    ));
}

#[test]
fn standard_12tet_mapping_matches_a440() -> Result<(), String> {
    let scale = match SclScale::parse(sample_12tet_scl()) {
        Ok(s) => s,
        Err(err) => return Err(err.to_string()),
    };
    let kbm = match KbmMapping::standard_12tet(440.0) {
        Ok(m) => m,
        Err(err) => return Err(err.to_string()),
    };
    let table = match TuningTable::build(&scale, &kbm) {
        Ok(t) => t,
        Err(err) => return Err(err.to_string()),
    };
    assert!(table.is_strictly_monotonic());
    assert!(table.unmapped().is_empty());
    assert_eq!(table.mapped().len(), 128);
    assert!(table.max_abs_deviation_cents() < 1e-9);

    let a4 = match table.get(69) {
        Some(p) => p,
        None => return Err("缺少 MIDI 69".to_string()),
    };
    assert!((a4.frequency_hz - 440.0).abs() < 1e-9);

    let a5 = match table.get(81) {
        Some(p) => p,
        None => return Err("缺少 MIDI 81".to_string()),
    };
    assert!((a5.frequency_hz - 880.0).abs() < 1e-9);

    let c4 = match table.get(60) {
        Some(p) => p,
        None => return Err("缺少 MIDI 60".to_string()),
    };
    assert!((c4.frequency_hz - 261.6255653005986).abs() < 1e-6);
    Ok(())
}

#[test]
fn parse_kbm_with_unmapped_notes_and_reference_anchor() -> Result<(), String> {
    let scale = match SclScale::parse(sample_just_12_scl()) {
        Ok(s) => s,
        Err(err) => return Err(err.to_string()),
    };
    let kbm_text = "\
! 测试 KBM\n\
4\n\
60\n\
67\n\
60\n\
60\n\
256.0\n\
12\n\
0\n\
x\n\
4\n\
7\n";
    let kbm = match KbmMapping::parse(kbm_text) {
        Ok(m) => m,
        Err(err) => return Err(err.to_string()),
    };
    let table = match TuningTable::build(&scale, &kbm) {
        Ok(t) => t,
        Err(err) => return Err(err.to_string()),
    };
    assert!(table.is_strictly_monotonic());
    assert!(table.unmapped().contains(&61));
    assert!(table.unmapped().contains(&65));
    let root = match table.get(60) {
        Some(p) => p,
        None => return Err("缺少参考音 60".to_string()),
    };
    assert!((root.frequency_hz - 256.0).abs() < 1e-9);

    let major_third = match table.get(62) {
        Some(p) => p,
        None => return Err("缺少音符 62".to_string()),
    };
    assert!((major_third.frequency_hz - (256.0 * 5.0 / 4.0)).abs() < 1e-6);

    let fifth = match table.get(63) {
        Some(p) => p,
        None => return Err("缺少音符 63".to_string()),
    };
    assert!((fifth.frequency_hz - (256.0 * 3.0 / 2.0)).abs() < 1e-6);
    Ok(())
}

#[test]
fn detect_kbm_mapping_inversion() -> Result<(), String> {
    let scale = match SclScale::parse(sample_12tet_scl()) {
        Ok(s) => s,
        Err(err) => return Err(err.to_string()),
    };
    let kbm_text = "\
3\n\
60\n\
62\n\
60\n\
60\n\
440.0\n\
12\n\
0\n\
5\n\
2\n";
    let kbm = match KbmMapping::parse(kbm_text) {
        Ok(m) => m,
        Err(err) => return Err(err.to_string()),
    };
    let table = match TuningTable::build(&scale, &kbm) {
        Ok(t) => t,
        Err(err) => return Err(err.to_string()),
    };
    assert!(!table.is_strictly_monotonic());
    assert_eq!(table.inversions().len(), 1);
    assert_eq!(table.inversions()[0].lower_midi_note, 61);
    assert_eq!(table.inversions()[0].upper_midi_note, 62);
    Ok(())
}

#[test]
fn kbm_rejects_unmapped_reference_or_bad_bounds() {
    let scale_res = SclScale::parse(sample_12tet_scl());
    let scale = match scale_res {
        Ok(s) => s,
        Err(_) => return,
    };

    let unmapped_ref = "2\n60\n63\n60\n61\n440.0\n12\n0\nx\n";
    let kbm_res = KbmMapping::parse(unmapped_ref);
    assert!(kbm_res.is_ok());
    if let Ok(kbm) = kbm_res {
        assert!(matches!(
            TuningTable::build(&scale, &kbm),
            Err(MicrotuningError::ReferenceNoteUnmapped { note: 61 })
        ));
    }

    let bad_range = "0\n70\n60\n60\n69\n440.0\n0\n";
    assert!(matches!(
        KbmMapping::parse(bad_range),
        Err(MicrotuningError::KbmInvalidMidiRange {
            first: 70,
            last: 60
        })
    ));

    let bad_freq = "0\n0\n127\n60\n69\n0.0\n0\n";
    assert!(matches!(
        KbmMapping::parse(bad_freq),
        Err(MicrotuningError::KbmInvalidFrequency { .. })
    ));
}
