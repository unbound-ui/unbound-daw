use super::{
    ChannelRewritePolicy, DropReason, DrumMapEntry, DrumMapError, DrumMapRemapEvent,
    DrumMapRemapOutcome, DrumMapTable, PitchRedirectPolicy, VelocityCurveMode,
    default_drum_channel, max_entries, schema_version,
};

#[test]
fn constants_and_gm_preset_are_valid() -> Result<(), DrumMapError> {
    assert_eq!(schema_version(), 1);
    assert_eq!(default_drum_channel(), 10);
    assert_eq!(max_entries(), 128);

    let table = DrumMapTable::preset_gm_standard("gm-kit-01", "标准 GM 鼓组")?;
    assert_eq!(table.len(), 10);
    assert!(!table.is_empty());
    assert_eq!(table.schema_version(), 1);
    assert_eq!(table.map_id(), "gm-kit-01");
    assert_eq!(table.map_name(), "标准 GM 鼓组");
    assert_eq!(table.default_output_channel(), 10);
    assert!(table.fallback_unmapped());
    assert_eq!(table.used_output_channels().len(), 1);
    assert!(table.used_output_channels().contains(&10));
    assert!(table.used_choke_groups().contains(&1));
    assert!(table.detect_output_conflicts().is_empty());

    let names = table.voice_names_by_pitch();
    assert_eq!(names.get(&36).map(String::as_str), Some("底鼓"));
    assert_eq!(names.get(&38).map(String::as_str), Some("军鼓"));
    assert_eq!(names.get(&42).map(String::as_str), Some("闭镲"));
    Ok(())
}

#[test]
fn pitch_redirect_and_channel_rewrite_work() -> Result<(), DrumMapError> {
    let mut table = DrumMapTable::new("studio-drum", "录音棚重映射", 10, true)?;

    let kick = DrumMapEntry::new(
        60,
        36,
        ChannelRewritePolicy::Force { output_channel: 10 },
        "低音底鼓",
    )?;
    let mut snare = DrumMapEntry::new(62, 38, ChannelRewritePolicy::PreserveInput, "主军鼓")?;
    snare.velocity_mode = VelocityCurveMode::ScalePercent(150);

    let mut ghost = DrumMapEntry::new(64, 64, ChannelRewritePolicy::PreserveInput, "禁用音符")?;
    ghost.redirect_policy = PitchRedirectPolicy::Drop;

    table.upsert_entry(kick)?;
    table.upsert_entry(snare)?;
    table.upsert_entry(ghost)?;

    let outcomes = table.remap_batch(&[
        DrumMapRemapEvent {
            input_pitch: 60,
            input_channel: 1,
            velocity: 100,
        },
        DrumMapRemapEvent {
            input_pitch: 62,
            input_channel: 3,
            velocity: 100,
        },
        DrumMapRemapEvent {
            input_pitch: 64,
            input_channel: 1,
            velocity: 80,
        },
        DrumMapRemapEvent {
            input_pitch: 70,
            input_channel: 5,
            velocity: 60,
        },
    ])?;

    assert_eq!(
        outcomes[0],
        DrumMapRemapOutcome::Mapped {
            output_pitch: 36,
            output_channel: 10,
            output_velocity: 100,
            voice_name: String::from("低音底鼓"),
            choke_group: None,
        }
    );
    assert_eq!(
        outcomes[1],
        DrumMapRemapOutcome::Mapped {
            output_pitch: 38,
            output_channel: 3,
            output_velocity: 127,
            voice_name: String::from("主军鼓"),
            choke_group: None,
        }
    );
    assert_eq!(
        outcomes[2],
        DrumMapRemapOutcome::Dropped {
            reason: DropReason::PolicyDrop
        }
    );
    assert_eq!(
        outcomes[3],
        DrumMapRemapOutcome::PassedThrough {
            output_pitch: 70,
            output_channel: 10,
            output_velocity: 60,
        }
    );
    Ok(())
}

#[test]
fn mute_solo_and_unmapped_drop_behave_as_expected() -> Result<(), DrumMapError> {
    let mut table = DrumMapTable::new("strict-map", "严格映射", 10, false)?;
    let mut kick = DrumMapEntry::new(
        36,
        36,
        ChannelRewritePolicy::Force { output_channel: 10 },
        "底鼓",
    )?;
    kick.muted = true;
    let mut snare = DrumMapEntry::new(
        38,
        38,
        ChannelRewritePolicy::Force { output_channel: 10 },
        "军鼓",
    )?;
    snare.solo = true;
    snare.velocity_mode = VelocityCurveMode::Fixed(96);

    table.upsert_entry(kick)?;
    table.upsert_entry(snare)?;

    let muted_out = table.remap_event(DrumMapRemapEvent {
        input_pitch: 36,
        input_channel: 1,
        velocity: 100,
    })?;
    assert_eq!(
        muted_out,
        DrumMapRemapOutcome::Dropped {
            reason: DropReason::SoloFiltered
        }
    );

    let solo_out = table.remap_event(DrumMapRemapEvent {
        input_pitch: 38,
        input_channel: 1,
        velocity: 40,
    })?;
    assert_eq!(
        solo_out,
        DrumMapRemapOutcome::Mapped {
            output_pitch: 38,
            output_channel: 10,
            output_velocity: 96,
            voice_name: String::from("军鼓"),
            choke_group: None,
        }
    );

    let unmapped_out = table.remap_event(DrumMapRemapEvent {
        input_pitch: 55,
        input_channel: 2,
        velocity: 90,
    })?;
    assert_eq!(
        unmapped_out,
        DrumMapRemapOutcome::Dropped {
            reason: DropReason::SoloFiltered
        }
    );

    if let Some(entry) = table.get_entry(38) {
        let mut updated = entry.clone();
        updated.solo = false;
        table.upsert_entry(updated)?;
    }

    let now_muted = table.remap_event(DrumMapRemapEvent {
        input_pitch: 36,
        input_channel: 1,
        velocity: 100,
    })?;
    assert_eq!(
        now_muted,
        DrumMapRemapOutcome::Dropped {
            reason: DropReason::Muted
        }
    );

    let unmapped_dropped = table.remap_event(DrumMapRemapEvent {
        input_pitch: 55,
        input_channel: 2,
        velocity: 90,
    })?;
    assert_eq!(
        unmapped_dropped,
        DrumMapRemapOutcome::Dropped {
            reason: DropReason::UnmappedDropped
        }
    );
    Ok(())
}

#[test]
fn conflict_detection_and_mutations_work() -> Result<(), DrumMapError> {
    let mut table = DrumMapTable::new("conflict-map", "冲突检测表", 10, true)?;
    let e1 = DrumMapEntry::new(
        35,
        36,
        ChannelRewritePolicy::Force { output_channel: 10 },
        "原底鼓",
    )?;
    let e2 = DrumMapEntry::new(
        36,
        36,
        ChannelRewritePolicy::Force { output_channel: 10 },
        "主底鼓",
    )?;
    table.upsert_entry(e1)?;
    table.upsert_entry(e2)?;

    let conflicts = table.detect_output_conflicts();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].output_pitch, 36);
    assert_eq!(conflicts[0].output_channel, Some(10));
    assert_eq!(conflicts[0].input_pitches, vec![35, 36]);

    let inverted = table.invert_pitch_map();
    assert_eq!(inverted.get(&36), Some(&vec![35, 36]));

    table.rename_voice(35, "副底鼓")?;
    table.set_pitch_redirect(35, PitchRedirectPolicy::Redirect { output_pitch: 37 })?;
    table.set_channel_rewrite(35, ChannelRewritePolicy::Force { output_channel: 11 })?;
    assert!(table.detect_output_conflicts().is_empty());
    assert_eq!(
        table.get_entry(35).map(|e| e.voice_name.as_str()),
        Some("副底鼓")
    );
    assert_eq!(table.used_output_channels().len(), 2);

    let removed = table.remove_entry(35)?;
    assert_eq!(removed.voice_name, "副底鼓");
    assert_eq!(table.len(), 1);
    Ok(())
}

#[test]
fn display_order_and_canonical_persistence_roundtrip() -> Result<(), DrumMapError> {
    let mut table = DrumMapTable::preset_gm_standard("persist-01", "持久化测试=A|B\\C")?;
    table.rename_voice(36, "主底鼓|重低音=1\\2")?;
    table.set_pitch_redirect(42, PitchRedirectPolicy::Redirect { output_pitch: 43 })?;

    let ordered = table.entries_in_display_order();
    assert_eq!(ordered[0].input_pitch, 36);
    assert_eq!(ordered[1].input_pitch, 38);

    let encoded = table.encode_canonical();
    let decoded = DrumMapTable::decode_canonical(&encoded)?;
    assert_eq!(decoded, table);
    assert_eq!(
        decoded.canonical_fingerprint(),
        table.canonical_fingerprint()
    );

    let mut modified = table.clone();
    modified.rename_voice(38, "清脆军鼓")?;
    assert_ne!(
        modified.canonical_fingerprint(),
        table.canonical_fingerprint()
    );
    Ok(())
}

#[test]
fn validation_and_parse_errors_are_chinese() {
    let bad_id = DrumMapTable::new("   ", "名称", 10, true);
    assert!(matches!(bad_id, Err(DrumMapError::EmptyIdentifier { .. })));
    if let Err(err) = bad_id {
        assert!(err.to_string().contains("不能为空"));
    }

    let bad_channel = DrumMapTable::new("ok", "名称", 17, true);
    assert!(matches!(
        bad_channel,
        Err(DrumMapError::ChannelOutOfRange { channel: 17 })
    ));

    let bad_pitch = DrumMapEntry::new(
        128,
        36,
        ChannelRewritePolicy::Force { output_channel: 10 },
        "越界",
    );
    assert!(matches!(
        bad_pitch,
        Err(DrumMapError::PitchOutOfRange { pitch: 128, .. })
    ));

    let bad_version = "format=unbound-drum-map\nversion=99\nmap_id=a\nmap_name=b\ndefault_channel=10\nfallback_unmapped=true\n";
    let err = DrumMapTable::decode_canonical(bad_version);
    assert!(matches!(
        err,
        Err(DrumMapError::UnsupportedSchemaVersion { version: 99 })
    ));

    let missing_format =
        "version=1\nmap_id=a\nmap_name=b\ndefault_channel=10\nfallback_unmapped=true\n";
    let err2 = DrumMapTable::decode_canonical(missing_format);
    assert!(matches!(
        err2,
        Err(DrumMapError::MissingField { field: "format" })
    ));

    let dup_entry = "format=unbound-drum-map\nversion=1\nmap_id=a\nmap_name=b\ndefault_channel=10\nfallback_unmapped=true\nentry=36|pass|ch:10|底鼓|底鼓|1|none|false|false|linear\nentry=36|pass|ch:10|重复|底鼓|2|none|false|false|linear\n";
    let err3 = DrumMapTable::decode_canonical(dup_entry);
    assert!(matches!(
        err3,
        Err(DrumMapError::DuplicateInputPitch { input_pitch: 36 })
    ));
}
