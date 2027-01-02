use super::{
    KbmMapping, KbmMappingEntry, MicrotonalTuningMap, MpeZoneAllocator, PitchBend14Bit, ScalaPitch,
    ScalaScale, TuningMapError,
};
use std::collections::BTreeSet;

fn assert_close(actual: f64, target: f64, tolerance: f64) {
    let diff = (actual - target).abs();
    assert!(
        diff <= tolerance,
        "actual={actual} target={target} diff={diff} tolerance={tolerance}"
    );
}

fn just_12_scl() -> &'static str {
    "! just_12.scl\n!\n12-tone Just Intonation\n 12\n!\n 16/15\n 9/8\n 6/5\n 5/4\n 4/3\n 45/32\n 3/2\n 8/5\n 5/3\n 9/5\n 15/8\n 2/1\n"
}

fn quarter_tone_24_scl() -> &'static str {
    "! 24tet.scl\n24-TET\n24\n50.0\n100.0\n150.0\n200.0\n250.0\n300.0\n350.0\n400.0\n450.0\n500.0\n550.0\n600.0\n650.0\n700.0\n750.0\n800.0\n850.0\n900.0\n950.0\n1000.0\n1050.0\n1100.0\n1150.0\n1200.0\n"
}

#[test]
fn parse_scl_ratios_and_cents() -> Result<(), TuningMapError> {
    let scale = ScalaScale::parse_scl(just_12_scl())?;
    assert_eq!(scale.description, "12-tone Just Intonation");
    assert_eq!(scale.degree_count(), 12);
    assert_eq!(
        scale.degrees[6],
        ScalaPitch::Ratio {
            numerator: 3,
            denominator: 2
        }
    );
    assert_close(scale.degrees[6].cents(), 701.955_000_865, 1e-6);
    assert_close(scale.period_cents(), 1200.0, 1e-9);

    let mixed = "! mixed\nMixed Scale\n2\n701.955 perfect fifth\n2 octave\n";
    let mixed_scale = ScalaScale::parse_scl(mixed)?;
    assert_eq!(mixed_scale.degrees[0], ScalaPitch::Cents(701.955));
    assert_eq!(
        mixed_scale.degrees[1],
        ScalaPitch::Ratio {
            numerator: 2,
            denominator: 1
        }
    );
    Ok(())
}

#[test]
fn parse_scl_errors_use_chinese_messages() {
    let empty_err = ScalaScale::parse_scl("");
    assert!(matches!(empty_err, Err(TuningMapError::EmptyScalaFile)));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("空"));
    }

    let mismatch = "! m\nMismatch\n3\n3/2\n2/1\n";
    let mismatch_err = ScalaScale::parse_scl(mismatch);
    assert!(matches!(
        mismatch_err,
        Err(TuningMapError::ScalaEntryCountMismatch {
            required: 3,
            actual: 2
        })
    ));

    let zero_den = "! z\nZero\n1\n3/0\n";
    assert!(matches!(
        ScalaScale::parse_scl(zero_den),
        Err(TuningMapError::NonPositiveScalaPitch { .. })
    ));
}

#[test]
fn parse_kbm_with_unmapped_keys() -> Result<(), TuningMapError> {
    let kbm_text = "! custom kbm\n4\n48\n84\n60\n60\n261.625565\n12\n0\nx\n2\n7\n";
    let kbm = KbmMapping::parse_kbm(kbm_text)?;
    assert_eq!(kbm.map_size, 4);
    assert_eq!(kbm.first_midi_note, 48);
    assert_eq!(kbm.last_midi_note, 84);
    assert_eq!(kbm.middle_note, 60);
    assert_eq!(kbm.reference_midi_note, 60);
    assert_close(kbm.reference_frequency_hz, 261.625_565, 1e-6);
    assert_eq!(kbm.entries[1], KbmMappingEntry::Unmapped);
    assert_eq!(kbm.entries[3], KbmMappingEntry::Degree(7));

    let scale = ScalaScale::parse_scl(just_12_scl())?;
    let map = MicrotonalTuningMap::new(scale, kbm)?;
    assert!(matches!(
        map.resolve_midi_note(61),
        Err(TuningMapError::UnmappedMidiKey { note: 61 })
    ));
    assert!(matches!(
        map.resolve_midi_note(47),
        Err(TuningMapError::UnmappedMidiKey { note: 47 })
    ));
    assert!(map.unmapped_notes().contains(&61));
    assert!(map.unmapped_notes().contains(&47));

    let fifth = map.resolve_midi_note(63)?;
    assert_eq!(fifth.scale_degree, 7);
    assert_close(fifth.target_hz, 261.625_565 * 1.5, 1e-4);
    Ok(())
}

#[test]
fn resolve_just_intonation_and_quarter_tone_offsets() -> Result<(), TuningMapError> {
    let kbm_c4 = "0\n0\n127\n60\n60\n261.625565\n0\n";
    let ji_map = MicrotonalTuningMap::from_scl_kbm(just_12_scl(), kbm_c4)?;
    let root = ji_map.resolve_midi_note(60)?;
    assert_close(root.semitone_offset, 0.0, 1e-9);
    assert_close(root.target_hz, 261.625_565, 1e-6);

    let fifth = ji_map.resolve_midi_note(67)?;
    assert_close(fifth.target_hz, 261.625_565 * 1.5, 1e-4);
    assert_close(fifth.cents_offset, 1.955_000_865, 1e-5);
    assert_close(fifth.semitone_offset, 0.019_550_009, 1e-6);

    let major_third = ji_map.resolve_midi_note(64)?;
    assert_close(major_third.target_hz, 261.625_565 * 1.25, 1e-4);
    assert_close(major_third.cents_offset, -13.686_286, 1e-4);

    let qt_map = MicrotonalTuningMap::from_scl_kbm(quarter_tone_24_scl(), kbm_c4)?;
    let step_one = qt_map.resolve_midi_note(61)?;
    assert_close(step_one.semitone_offset, -0.5, 1e-9);
    let step_two = qt_map.resolve_midi_note(62)?;
    assert_close(step_two.semitone_offset, -1.0, 1e-9);

    let table = qt_map.build_full_table();
    assert_eq!(table.len(), 128);
    Ok(())
}

#[test]
fn pitch_bend_14_bit_encode_decode_roundtrip() -> Result<(), TuningMapError> {
    let center = PitchBend14Bit::encode(0.0, 48.0, false)?;
    assert_eq!(center.value, 8192);
    assert_eq!(center.lsb, 0);
    assert_eq!(center.msb, 64);

    let plus_one = PitchBend14Bit::encode(1.0, 48.0, false)?;
    let decoded_pos = plus_one.decode_semitones(48.0)?;
    assert_close(decoded_pos, 1.0, 0.01);

    let minus_half = PitchBend14Bit::encode(-0.5, 2.0, false)?;
    let decoded_neg = minus_half.decode_semitones(2.0)?;
    assert_close(decoded_neg, -0.5, 0.001);

    let exceeded = PitchBend14Bit::encode(5.0, 2.0, false);
    assert!(matches!(
        exceeded,
        Err(TuningMapError::MpePitchBendExceeded { .. })
    ));

    let clamped = PitchBend14Bit::encode(5.0, 2.0, true)?;
    assert_eq!(clamped.value, 16383);
    Ok(())
}

#[test]
fn mpe_allocator_assigns_steals_and_reclaims() -> Result<(), TuningMapError> {
    let kbm_c4 = "0\n0\n127\n60\n60\n261.625565\n0\n";
    let tuning = MicrotonalTuningMap::from_scl_kbm(just_12_scl(), kbm_c4)?;
    let mut alloc = MpeZoneAllocator::new_lower_zone(2, 48.0, false, false)?;
    assert_eq!(alloc.free_count(), 2);
    assert_eq!(alloc.active_count(), 0);

    let v1 = alloc.allocate_note(60, &tuning)?;
    let v2 = alloc.allocate_note(67, &tuning)?;
    assert_eq!(v1.channel, 1);
    assert_eq!(v2.channel, 2);
    assert_eq!(alloc.free_count(), 0);
    assert_eq!(alloc.channel_for_note(67), Some(2));
    assert!(matches!(
        alloc.allocate_note(64, &tuning),
        Err(TuningMapError::MpeNoFreeChannel { note: 64 })
    ));

    let (released_ch, reset_pb) = alloc.release_note(60)?;
    assert_eq!(released_ch, 1);
    assert_eq!(reset_pb.value, 8192);
    assert_eq!(alloc.free_count(), 1);
    assert_eq!(alloc.channel_for_note(60), None);

    let v3 = alloc.allocate_note(64, &tuning)?;
    assert_eq!(v3.channel, 1);
    assert_eq!(v3.stolen_from_note, None);

    let mut stealing = MpeZoneAllocator::new_lower_zone(2, 48.0, true, false)?;
    let s1 = stealing.allocate_note(60, &tuning)?;
    let s2 = stealing.allocate_note(64, &tuning)?;
    let s3 = stealing.allocate_note(67, &tuning)?;
    assert_eq!(s1.channel, 1);
    assert_eq!(s2.channel, 2);
    assert_eq!(s3.channel, 1);
    assert_eq!(s3.stolen_from_note, Some(60));
    assert_eq!(stealing.channel_for_note(60), None);
    assert_eq!(stealing.channel_for_note(67), Some(1));

    let (reclaimed_note, reclaimed_pb) = stealing.reclaim_channel(2)?;
    assert_eq!(reclaimed_note, 64);
    assert_eq!(reclaimed_pb.value, 8192);

    let resets = stealing.reset_all();
    assert_eq!(resets.len(), 1);
    assert_eq!(stealing.active_count(), 0);
    assert_eq!(stealing.free_count(), 2);

    let mut bad_channels = BTreeSet::new();
    bad_channels.insert(0);
    assert!(matches!(
        MpeZoneAllocator::new_custom(bad_channels, 48.0, false, false),
        Err(TuningMapError::InvalidMpeMemberChannels)
    ));

    let default_kbm = KbmMapping::default_a440();
    assert_eq!(default_kbm.reference_midi_note, 69);
    assert_close(default_kbm.reference_frequency_hz, 440.0, 1e-9);
    Ok(())
}
