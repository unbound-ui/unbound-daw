use super::{
    AccidentalSystem, DiatonicLetter, EdoSystem, EighthToneAccidental, JiLatticeCoord, JustRatio,
    KeyboardMappingSpec, MicrotonalAccidental, MicrotonalError, QuarterToneAccidental,
    ReferencePitch, SagittalAccidental, TuningTable, compare_edos_for_intervals, find_best_edo,
    spell_cents, spell_edo_step,
};

fn assert_close(actual: f64, target: f64, tolerance: f64) {
    let diff = (actual - target).abs();
    assert!(
        diff <= tolerance,
        "数值偏差超限：实际={actual}，目标={target}，容差={tolerance}，差值={diff}"
    );
}

#[test]
fn edo_presets_and_basic_conversions() -> Result<(), MicrotonalError> {
    let presets = [
        (EdoSystem::edo_12(), 12, 100.0),
        (EdoSystem::edo_19(), 19, 1200.0 / 19.0),
        (EdoSystem::edo_24(), 24, 50.0),
        (EdoSystem::edo_31(), 31, 1200.0 / 31.0),
        (EdoSystem::edo_53(), 53, 1200.0 / 53.0),
        (EdoSystem::edo_72(), 72, 1200.0 / 72.0),
    ];

    for (edo, want_div, want_step) in presets {
        assert_eq!(edo.divisions(), want_div);
        assert_close(edo.step_size_cents(), want_step, 1e-9);
        assert_close(edo.step_to_cents(i32::from(want_div)), 1200.0, 1e-9);
        assert_close(edo.step_to_ratio(i32::from(want_div)), 2.0, 1e-12);
        assert_eq!(edo.cents_to_nearest_step(1200.0)?, i32::from(want_div));
        assert_eq!(edo.reduce_step_to_octave(-1), want_div - 1);
        assert_eq!(edo.octave_and_degree(-1), (-1, want_div - 1));
        assert_eq!(edo.interval_steps(3, 10), 7);
    }

    let edo_custom = EdoSystem::new(41)?;
    assert_eq!(edo_custom.divisions(), 41);
    assert_eq!(
        EdoSystem::new(0),
        Err(MicrotonalError::InvalidEdoDivisions { divisions: 0 })
    );
    assert_eq!(
        EdoSystem::new(1201),
        Err(MicrotonalError::InvalidEdoDivisions { divisions: 1201 })
    );
    Ok(())
}

#[test]
fn reference_pitch_and_frequency_roundtrip() -> Result<(), MicrotonalError> {
    let a440 = ReferencePitch::a440();
    assert_close(a440.c4_frequency_hz(), 261.625_565_3, 1e-6);
    assert_close(a440.c0_frequency_hz(), 16.351_597_83, 1e-6);

    let edo24 = EdoSystem::edo_24();
    let quarter_tone_up = edo24.step_to_frequency_hz(1, a440)?;
    assert_close(quarter_tone_up, 440.0 * 2.0_f64.powf(1.0 / 24.0), 1e-9);

    let back = edo24.frequency_hz_to_nearest_step(quarter_tone_up, a440)?;
    assert_eq!(back.step, 1);
    assert_close(back.abs_error_cents, 0.0, 1e-9);

    let a432 = ReferencePitch::new(69, 432.0)?;
    assert_close(a432.frequency_hz, 432.0, 1e-12);
    assert!(ReferencePitch::new(128, 440.0).is_err());
    assert!(ReferencePitch::new(69, 0.0).is_err());
    assert!(ReferencePitch::new(69, f64::NAN).is_err());
    assert!(edo24.frequency_hz_to_nearest_step(-10.0, a440).is_err());
    Ok(())
}

#[test]
fn accidentals_and_microtonal_spelling() -> Result<(), MicrotonalError> {
    let qt_all = [
        QuarterToneAccidental::DoubleFlat,
        QuarterToneAccidental::ThreeQuarterFlat,
        QuarterToneAccidental::Flat,
        QuarterToneAccidental::QuarterFlat,
        QuarterToneAccidental::Natural,
        QuarterToneAccidental::QuarterSharp,
        QuarterToneAccidental::Sharp,
        QuarterToneAccidental::ThreeQuarterSharp,
        QuarterToneAccidental::DoubleSharp,
    ];
    for acc in qt_all {
        let mapped = QuarterToneAccidental::from_cents_nearest(acc.cents());
        assert_eq!(mapped, acc);
        assert!(!acc.chinese_name().is_empty());
        let wrapped = MicrotonalAccidental::QuarterTone(acc);
        assert_close(wrapped.cents(), acc.cents(), 1e-9);
        assert_eq!(wrapped.ascii_symbol(), acc.ascii_symbol());
        assert_eq!(wrapped.chinese_name(), acc.chinese_name());
    }

    let et_all = [
        EighthToneAccidental::DoubleFlat,
        EighthToneAccidental::SevenEighthsFlat,
        EighthToneAccidental::ThreeQuarterFlat,
        EighthToneAccidental::FiveEighthsFlat,
        EighthToneAccidental::Flat,
        EighthToneAccidental::ThreeEighthsFlat,
        EighthToneAccidental::QuarterFlat,
        EighthToneAccidental::EighthFlat,
        EighthToneAccidental::Natural,
        EighthToneAccidental::EighthSharp,
        EighthToneAccidental::QuarterSharp,
        EighthToneAccidental::ThreeEighthsSharp,
        EighthToneAccidental::Sharp,
        EighthToneAccidental::FiveEighthsSharp,
        EighthToneAccidental::ThreeQuarterSharp,
        EighthToneAccidental::SevenEighthsSharp,
        EighthToneAccidental::DoubleSharp,
    ];
    for acc in et_all {
        let mapped = EighthToneAccidental::from_cents_nearest(acc.cents());
        assert_eq!(mapped, acc);
        assert!(!acc.chinese_name().is_empty());
        let wrapped = MicrotonalAccidental::EighthTone(acc);
        assert_close(wrapped.cents(), acc.cents(), 1e-9);
        assert_eq!(wrapped.ascii_symbol(), acc.ascii_symbol());
        assert_eq!(wrapped.chinese_name(), acc.chinese_name());
    }

    for acc in SagittalAccidental::all() {
        let mapped = SagittalAccidental::from_cents_nearest(acc.cents());
        assert_eq!(mapped, acc);
        assert!(!acc.chinese_name().is_empty());
        let wrapped = MicrotonalAccidental::Sagittal(acc);
        assert_close(wrapped.cents(), acc.cents(), 1e-9);
        assert_eq!(wrapped.ascii_symbol(), acc.ascii_symbol());
        assert_eq!(wrapped.chinese_name(), acc.chinese_name());
    }

    let edo24 = EdoSystem::edo_24();
    let c4_quarter_sharp = spell_edo_step(edo24, 97, AccidentalSystem::QuarterTone)?;
    assert_eq!(c4_quarter_sharp.letter, DiatonicLetter::C);
    assert_eq!(c4_quarter_sharp.octave, 4);
    assert_eq!(
        c4_quarter_sharp.accidental,
        MicrotonalAccidental::QuarterTone(QuarterToneAccidental::QuarterSharp)
    );
    assert_eq!(c4_quarter_sharp.format_label(), "C+4");

    let c4_eighth_sharp = spell_cents(4825.0, AccidentalSystem::EighthTone)?;
    assert_eq!(c4_eighth_sharp.letter, DiatonicLetter::C);
    assert_eq!(c4_eighth_sharp.format_label(), "C+1/84");

    let edo53 = EdoSystem::edo_53();
    let comma_up = spell_edo_step(edo53, 53 * 4 + 1, AccidentalSystem::SagittalSpartan)?;
    assert_eq!(comma_up.letter, DiatonicLetter::C);
    assert_eq!(
        comma_up.accidental,
        MicrotonalAccidental::Sagittal(SagittalAccidental::UpComma)
    );
    assert!(comma_up.residual_cents.abs() < 2.0);
    assert!(comma_up.format_label().starts_with("C/|4"));

    assert!(spell_cents(f64::INFINITY, AccidentalSystem::QuarterTone).is_err());
    Ok(())
}

#[test]
fn just_intonation_lattice_ratios_and_operations() -> Result<(), MicrotonalError> {
    let fifth = JiLatticeCoord::perfect_fifth();
    let fifth_ratio = fifth.to_ratio()?;
    assert_eq!(fifth_ratio.numerator(), 3);
    assert_eq!(fifth_ratio.denominator(), 2);
    assert_eq!(fifth_ratio.to_string(), "3/2");
    assert_close(fifth.to_cents(), 701.955_000_865, 1e-6);
    assert_eq!(fifth.prime_limit(), 3);
    assert_eq!(fifth.format_monzo(), "|-1 1 0 0>");

    let major_third = JiLatticeCoord::major_third();
    assert_eq!(major_third.to_ratio()?.to_string(), "5/4");
    assert_eq!(major_third.prime_limit(), 5);
    assert_close(major_third.to_cents(), 386.313_713_865, 1e-6);

    let minor_third = JiLatticeCoord::minor_third();
    assert_eq!(minor_third.to_ratio()?.to_string(), "6/5");
    assert_eq!(major_third.add(minor_third), fifth);
    assert_eq!(fifth.sub(major_third), minor_third);
    assert_eq!(fifth.negate().add(fifth), JiLatticeCoord::unison());
    assert_eq!(JiLatticeCoord::unison().prime_limit(), 1);
    assert_eq!(JiLatticeCoord::octave().prime_limit(), 2);

    let seventh = JiLatticeCoord::harmonic_seventh();
    assert_eq!(seventh.to_ratio()?.to_string(), "7/4");
    assert_eq!(seventh.prime_limit(), 7);
    assert_close(seventh.to_cents(), 968.825_906_469, 1e-6);

    let tritone = JiLatticeCoord::septimal_tritone();
    assert_eq!(tritone.to_ratio()?.to_string(), "7/5");
    let fourth = JiLatticeCoord::perfect_fourth();
    assert_eq!(fourth.to_ratio()?.to_string(), "4/3");

    let syntonic = JiLatticeCoord::syntonic_comma();
    assert_eq!(syntonic.to_ratio()?.to_string(), "81/80");
    assert_close(syntonic.to_cents(), 21.506_289_596, 1e-6);

    let septimal = JiLatticeCoord::septimal_comma();
    assert_eq!(septimal.to_ratio()?.to_string(), "64/63");
    assert_close(septimal.to_cents(), 27.264_091_8, 1e-5);

    let pyth = JiLatticeCoord::pythagorean_comma();
    assert_eq!(pyth.to_ratio()?.to_string(), "531441/524288");
    assert_close(pyth.to_cents(), 23.460_010_384, 1e-6);

    let diesis = JiLatticeCoord::lesser_diesis();
    assert_eq!(diesis.to_ratio()?.to_string(), "128/125");

    let scaled = fifth.scale(2);
    assert_eq!(scaled.to_ratio()?.to_string(), "9/4");
    assert_eq!(scaled.to_ratio()?.octave_reduced()?.to_string(), "9/8");
    assert_close(scaled.octave_reduced_cents(), 203.910_001_73, 1e-6);
    assert_eq!(fifth.manhattan_distance(major_third), 3);

    let r1 = JustRatio::new(6, 4)?;
    let r2 = JustRatio::new(10, 8)?;
    let prod = r1.multiply(r2)?;
    assert_eq!(prod.to_string(), "15/8");
    assert_eq!(prod.divide(r2)?, r1);
    assert_eq!(r1.benedetti_height()?, 6);
    assert_close(r1.tenney_height(), 6.0_f64.log2(), 1e-9);

    assert!(JustRatio::new(0, 2).is_err());
    assert!(JustRatio::new(3, 0).is_err());
    assert_eq!(
        JiLatticeCoord::new(0, 200, 0, 0).to_ratio(),
        Err(MicrotonalError::RatioOverflow)
    );
    Ok(())
}

#[test]
fn edo_ji_approximation_commas_and_comparison() -> Result<(), MicrotonalError> {
    let edo12 = EdoSystem::edo_12();
    let edo19 = EdoSystem::edo_19();
    let edo31 = EdoSystem::edo_31();
    let edo53 = EdoSystem::edo_53();
    let edo72 = EdoSystem::edo_72();

    let syntonic = JiLatticeCoord::syntonic_comma();
    assert!(edo12.comma_vanishes(syntonic));
    assert!(edo19.comma_vanishes(syntonic));
    assert!(edo31.comma_vanishes(syntonic));
    assert!(!edo53.comma_vanishes(syntonic));

    let map31 = edo31.prime_mapping();
    assert_eq!(map31.octave_steps, 31);
    assert_eq!(map31.fifth_steps, 18);
    assert_eq!(map31.major_third_steps, 10);
    assert_eq!(map31.harmonic_seventh_steps, 25);
    assert!(map31.major_third_error_cents.abs() < 1.0);
    assert!(map31.harmonic_seventh_error_cents.abs() < 1.5);
    assert!(map31.rms_error_cents < 4.0);

    let map53 = edo53.prime_mapping();
    assert_eq!(map53.fifth_steps, 31);
    assert!(map53.fifth_error_cents.abs() < 0.1);
    assert!(map53.major_third_error_cents.abs() < 1.5);

    let ratio_approx = edo72.approximate_ratio(JustRatio::new(7, 4)?)?;
    assert_eq!(ratio_approx.divisions, 72);
    assert!(ratio_approx.abs_error_cents < 5.0);

    let intervals = [
        JiLatticeCoord::perfect_fifth(),
        JiLatticeCoord::major_third(),
        JiLatticeCoord::harmonic_seventh(),
    ];
    let comparison = compare_edos_for_intervals(&[12, 19, 24, 31, 53, 72], &intervals)?;
    assert_eq!(comparison.len(), 6);
    assert!(comparison[&31].rms_error_cents < comparison[&12].rms_error_cents);
    assert!(comparison[&53].max_abs_error_cents < comparison[&12].max_abs_error_cents);

    let best = find_best_edo(&[12, 19, 24, 31, 53], &intervals)?;
    assert!(best == 31 || best == 53);

    let grid = edo31.build_lattice_error_grid((-1, 1), (-1, 1), (0, 1))?;
    assert_eq!(grid.len(), 18);

    assert!(
        edo31
            .build_lattice_error_grid((2, 1), (0, 0), (0, 0))
            .is_err()
    );
    assert!(
        edo31
            .build_lattice_error_grid((0, 0), (2, 1), (0, 0))
            .is_err()
    );
    assert!(
        edo31
            .build_lattice_error_grid((0, 0), (0, 0), (2, 1))
            .is_err()
    );
    assert!(
        edo31
            .build_lattice_error_grid((-10, 10), (-10, 10), (-10, 10))
            .is_err()
    );
    assert!(compare_edos_for_intervals(&[], &intervals).is_err());
    assert!(compare_edos_for_intervals(&[12], &[]).is_err());
    Ok(())
}

#[test]
fn tuning_table_exports_scala_kbm_mts_and_tsv() -> Result<(), MicrotonalError> {
    let ref_pitch = ReferencePitch::a440();
    let table31 = TuningTable::from_edo(
        EdoSystem::edo_31(),
        ref_pitch,
        AccidentalSystem::SagittalSpartan,
    )?;
    assert_eq!(table31.entries.len(), 32);
    assert_eq!(table31.divisions_per_octave, Some(31));
    assert!(!table31.distinct_pitch_classes().is_empty());

    let scl = table31.export_scala_scl()?;
    assert!(scl.starts_with("! edo_31.scl\n"));
    assert!(scl.contains(" 31\n"));
    assert!(scl.contains(" 1200.000000\n"));

    let kbm_spec = KeyboardMappingSpec::linear_default(31, ref_pitch)?;
    let kbm = table31.export_scala_kbm(&kbm_spec)?;
    assert!(kbm.starts_with("! edo_31.kbm\n"));
    assert!(kbm.contains("440.000000\n"));

    let midi_table = table31.export_midi_128_table(60)?;
    assert_eq!(midi_table.len(), 128);
    let root_entry = &midi_table[&60];
    assert_eq!(root_entry.scale_degree, 0);
    assert_eq!(root_entry.octave_offset, 0);
    assert_close(root_entry.frequency_hz, ref_pitch.c4_frequency_hz(), 1e-6);
    assert_eq!(root_entry.mts_bytes[0], 60);

    let octave_up = &midi_table[&91];
    assert_eq!(octave_up.scale_degree, 0);
    assert_eq!(octave_up.octave_offset, 1);
    assert_close(octave_up.frequency_hz, root_entry.frequency_hz * 2.0, 1e-5);

    let tsv = table31.export_tsv();
    assert!(
        tsv.starts_with("degree\tcents\tratio\tfrequency_hz\tspelling\tji_monzo\tji_error_cents\n")
    );
    assert_eq!(tsv.lines().count(), 33);

    let ji_coords = [
        JiLatticeCoord::unison(),
        JiLatticeCoord::major_third(),
        JiLatticeCoord::perfect_fourth(),
        JiLatticeCoord::perfect_fifth(),
        JiLatticeCoord::harmonic_seventh(),
    ];
    let ji_table = TuningTable::from_ji_coords(
        "ji_7limit_pentatonic",
        "七限纯律五声调律表",
        &ji_coords,
        ref_pitch,
        AccidentalSystem::SagittalSpartan,
    )?;
    assert_eq!(ji_table.entries.len(), 6);
    assert_eq!(ji_table.divisions_per_octave, None);
    let ji_tsv = ji_table.export_tsv();
    assert!(ji_tsv.contains("|-1 1 0 0>"));
    let ji_scl = ji_table.export_scala_scl()?;
    assert!(ji_scl.contains(" 5\n"));

    assert!(
        TuningTable::from_ji_coords(
            "empty",
            "空表",
            &[],
            ref_pitch,
            AccidentalSystem::QuarterTone
        )
        .is_err()
    );
    assert!(table31.export_midi_128_table(128).is_err());
    assert!(KeyboardMappingSpec::linear_default(0, ref_pitch).is_err());
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        MicrotonalError::InvalidEdoDivisions { divisions: 0 },
        MicrotonalError::InvalidFrequencyHz { frequency_hz: -1.0 },
        MicrotonalError::InvalidCentsValue { cents: f64::NAN },
        MicrotonalError::InvalidRatio {
            numerator: 0,
            denominator: 1,
        },
        MicrotonalError::RatioOverflow,
        MicrotonalError::InvalidLatticeRange {
            axis: "五度轴",
            min: 2,
            max: 1,
        },
        MicrotonalError::LatticeGridTooLarge {
            requested: 5000,
            max_allowed: 4096,
        },
        MicrotonalError::EmptyTuningTable,
        MicrotonalError::InvalidMidiNote { note: 200 },
        MicrotonalError::EmptyEdoComparisonList,
        MicrotonalError::EmptyIntervalList,
        MicrotonalError::InvalidKbmMapping {
            message: String::from("范围非法"),
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
