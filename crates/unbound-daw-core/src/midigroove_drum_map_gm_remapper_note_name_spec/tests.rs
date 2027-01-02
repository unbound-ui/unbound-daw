use super::*;

#[test]
fn test_midi_pitch_naming_and_parsing() -> DrumMapResult<()> {
    let c4 = MidiPitch::new(60)?;
    assert_eq!(
        format_midi_pitch_name(c4, OctaveConvention::RolandC4, AccidentalStyle::Sharp),
        "C4"
    );
    assert_eq!(
        format_midi_pitch_name(c4, OctaveConvention::YamahaC3, AccidentalStyle::Sharp),
        "C3"
    );
    assert_eq!(
        format_midi_pitch_name(c4, OctaveConvention::FlStudioC5, AccidentalStyle::Sharp),
        "C5"
    );
    assert_eq!(
        format_midi_pitch_name(c4, OctaveConvention::MidiNumberOnly, AccidentalStyle::Sharp),
        "60"
    );

    let fs1 = MidiPitch::new(42)?;
    assert_eq!(
        format_midi_pitch_name(fs1, OctaveConvention::RolandC4, AccidentalStyle::Sharp),
        "F#2"
    );
    assert_eq!(
        format_midi_pitch_name(fs1, OctaveConvention::RolandC4, AccidentalStyle::Flat),
        "Gb2"
    );
    assert_eq!(
        format_midi_pitch_name(fs1, OctaveConvention::RolandC4, AccidentalStyle::Both),
        "F#2/Gb2"
    );

    assert_eq!(parse_midi_pitch_name("C4", OctaveConvention::RolandC4)?, c4);
    assert_eq!(parse_midi_pitch_name("C3", OctaveConvention::YamahaC3)?, c4);
    assert_eq!(
        parse_midi_pitch_name("F#2", OctaveConvention::RolandC4)?,
        fs1
    );
    assert_eq!(
        parse_midi_pitch_name("Gb2", OctaveConvention::RolandC4)?,
        fs1
    );
    assert_eq!(
        parse_midi_pitch_name("36", OctaveConvention::RolandC4)?,
        MidiPitch::new(36)?
    );
    assert!(MidiPitch::new(128).is_err());
    Ok(())
}

#[test]
fn test_display_label_formats_and_chinese_errors() -> DrumMapResult<()> {
    let gm = build_gm_standard_map()?;
    let kick = MidiPitch::new(36)?;
    let lbl_zh = gm.resolve_display_label(
        kick,
        DisplayNameLanguage::SimplifiedChinese,
        NoteLabelFormat::PitchAndName,
        AccidentalStyle::Sharp,
    );
    assert_eq!(lbl_zh, "C2 · 主底鼓");

    let lbl_bi = gm.resolve_display_label(
        kick,
        DisplayNameLanguage::Bilingual,
        NoteLabelFormat::MidiPitchAndName,
        AccidentalStyle::Sharp,
    );
    assert_eq!(lbl_bi, "[36] C2 主底鼓 (Bass Drum 1)");

    let lbl_unmapped = gm.resolve_display_label(
        MidiPitch::new(100)?,
        DisplayNameLanguage::SimplifiedChinese,
        NoteLabelFormat::PitchAndName,
        AccidentalStyle::Sharp,
    );
    assert_eq!(lbl_unmapped, "E7 · 未定义");

    let err_text = format!("{}", DrumMapError::InvalidPitch { value: 200 });
    assert!(err_text.contains("无效的 MIDI 音高值"));
    Ok(())
}

#[test]
fn test_gm_and_ezdrummer_remap_with_half_open_hihat() -> DrumMapResult<()> {
    let gm = build_gm_standard_map()?;
    let ez = build_ezdrummer_like_map()?;
    let to_gm = compile_remap_table(
        &ez,
        &gm,
        UnmappedPolicy::PassThrough,
        DuplicateTargetPolicy::AllowManyToOne,
    )?;

    let events = vec![
        DrumMidiEvent {
            tick: 0,
            channel: 0,
            pitch: 36,
            velocity: 110,
            duration_ticks: 120,
        },
        DrumMidiEvent {
            tick: 240,
            channel: 0,
            pitch: 24,
            velocity: 90,
            duration_ticks: 240,
        },
        DrumMidiEvent {
            tick: 480,
            channel: 0,
            pitch: 48,
            velocity: 100,
            duration_ticks: 120,
        },
    ];
    let report = remap_events(&to_gm, &events, Some(9))?;
    assert_eq!(report.mapped_count, 3);
    assert_eq!(report.dropped_count, 0);
    assert_eq!(report.events[0].pitch, 36);
    assert_eq!(report.events[0].channel, 9);
    assert_eq!(report.events[1].pitch, 46);
    assert_eq!(report.events[2].pitch, 50);
    Ok(())
}

#[test]
fn test_round_trip_gm_ssd_gm_fidelity() -> DrumMapResult<()> {
    let gm = build_gm_standard_map()?;
    let ssd = build_ssd_like_map()?;
    let fwd = compile_remap_table(
        &ssd,
        &gm,
        UnmappedPolicy::Drop,
        DuplicateTargetPolicy::PreferMainHit,
    )?;
    let bwd = compile_remap_table(
        &gm,
        &ssd,
        UnmappedPolicy::Drop,
        DuplicateTargetPolicy::PreferMainHit,
    )?;
    let metrics = evaluate_round_trip(&ssd, &fwd, &bwd)?;
    assert_eq!(metrics.total_slots, ssd.slots.len());
    assert!(metrics.exact_pitch_matches >= 15);
    assert!(metrics.fidelity_bps >= 9000);
    Ok(())
}

#[test]
fn test_choke_group_truncation_and_velocity_transform() -> DrumMapResult<()> {
    let gm = build_gm_standard_map()?;
    let events = vec![
        DrumMidiEvent {
            tick: 0,
            channel: 9,
            pitch: 46,
            velocity: 100,
            duration_ticks: 960,
        },
        DrumMidiEvent {
            tick: 240,
            channel: 9,
            pitch: 42,
            velocity: 95,
            duration_ticks: 120,
        },
        DrumMidiEvent {
            tick: 480,
            channel: 9,
            pitch: 46,
            velocity: 100,
            duration_ticks: 480,
        },
    ];
    let choked = apply_choke_groups(&gm, &events)?;
    assert_eq!(choked[0].duration_ticks, 240);
    assert_eq!(choked[1].duration_ticks, 120);
    assert_eq!(choked[2].duration_ticks, 480);

    assert_eq!(apply_velocity_transform(0, 10, 120)?, 0);
    assert_eq!(apply_velocity_transform(100, 10, 120)?, 127);
    assert_eq!(apply_velocity_transform(10, -20, 50)?, 1);
    assert!(apply_velocity_transform(128, 0, 100).is_err());
    Ok(())
}

#[test]
fn test_text_codec_round_trip_checksum_diff_and_audit() -> DrumMapResult<()> {
    let gm = build_gm_standard_map()?;
    let encoded = encode_profile_text(&gm)?;
    let decoded = decode_profile_text(&encoded)?;
    assert_eq!(gm, decoded);

    let tampered = encoded.replace("主底鼓", "篡改底鼓");
    let err = decode_profile_text(&tampered);
    assert!(matches!(err, Err(DrumMapError::ChecksumMismatch { .. })));

    let ez = build_ezdrummer_like_map()?;
    let diff = diff_profiles(&gm, &ez);
    assert!(diff.added_pitches.contains(&24));
    assert!(diff.removed_pitches.contains(&35));

    let audit = audit_profile(&gm)?;
    assert_eq!(audit.slot_count, gm.slots.len());
    assert_eq!(audit.gm_linked_count, gm.slots.len());
    assert_eq!(audit.choke_group_counts.get(&1), Some(&3));
    assert!(audit.unlinked_pitches.is_empty());
    Ok(())
}
