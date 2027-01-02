use super::*;

fn sample_entries() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert(String::from("ProjectName"), String::from("DemoSession"));
    map.insert(
        String::from("ProjectVariant"),
        String::from("logicx_package"),
    );
    map.insert(String::from("FormatVersion"), String::from("1102"));
    map.insert(String::from("SampleRate"), String::from("48000"));
    map.insert(String::from("TimeSignature"), String::from("4/4"));
    map.insert(String::from("TempoBPM"), String::from("124.50"));
    map.insert(String::from("ActiveAlternative"), String::from("000"));
    map.insert(String::from("HasAssetsAudio"), String::from("true"));
    map.insert(String::from("CustomTag"), String::from("master"));
    map
}

fn sample_audio_refs() -> Result<Vec<BundledAudioRef>, LogicPlistError> {
    Ok(vec![
        BundledAudioRef::new(
            String::from("Media/Audio Files/Kick.wav"),
            1024,
            Some(String::from("deadbeef")),
            true,
        )?,
        BundledAudioRef::new(String::from("Media/Audio Files/Pad.caf"), 2048, None, false)?,
    ])
}

#[test]
fn metadata_version_parses_logic_10_and_11() -> Result<(), LogicPlistError> {
    let v10 = LogicMetadataVersion::parse_code("1079")?;
    assert_eq!(v10.major, 10);
    assert_eq!(v10.minor, 79);
    assert_eq!(v10.tier(), LogicMetadataTier::LogicProX);

    let v11 = LogicMetadataVersion::parse_code("1102")?;
    assert_eq!(v11.major, 11);
    assert_eq!(v11.minor, 2);
    assert_eq!(v11.tier(), LogicMetadataTier::LogicPro11);

    let err = LogicMetadataVersion::parse_code("999");
    assert!(matches!(
        err,
        Err(LogicPlistError::UnsupportedMetadataVersion { found: 999, .. })
    ));

    let mismatch = LogicMetadataVersion::new(10, 1, 1101);
    assert!(matches!(
        mismatch,
        Err(LogicPlistError::InvalidPlistKeyValue { .. })
    ));
    Ok(())
}

#[test]
fn sample_rate_mapping_and_properties() -> Result<(), LogicPlistError> {
    let sr44 = LogicSampleRate::from_hz(44_100)?;
    assert!(!sr44.is_high_resolution());
    assert!(sr44.is_multiple_of_44100());
    assert!(!sr44.is_multiple_of_48000());
    assert_eq!(sr44.nyquist_hz(), 22_050);

    let sr96 = LogicSampleRate::parse_plist_value("96000")?;
    assert!(sr96.is_high_resolution());
    assert!(sr96.is_multiple_of_48000());
    assert_eq!(sr96.nyquist_hz(), 48_000);

    let unsupported = LogicSampleRate::from_hz(32_000);
    assert!(matches!(
        unsupported,
        Err(LogicPlistError::UnsupportedSampleRate {
            sample_rate_hz: 32_000
        })
    ));
    Ok(())
}

#[test]
fn time_signature_validation_and_compound_check() -> Result<(), LogicPlistError> {
    let four_four = LogicTimeSignature::parse_plist_value("4/4")?;
    assert!(!four_four.is_compound());
    assert_eq!(four_four.canonical_label(), "4/4");
    assert!((four_four.quarter_notes_per_bar() - 4.0).abs() < 1e-9);

    let six_eight = LogicTimeSignature::parse_plist_value("6 / 8")?;
    assert!(six_eight.is_compound());
    assert_eq!(six_eight.canonical_label(), "6/8");
    assert!((six_eight.quarter_notes_per_bar() - 3.0).abs() < 1e-9);

    let bad_denom = LogicTimeSignature::new(5, 6);
    assert!(matches!(
        bad_denom,
        Err(LogicPlistError::InvalidTimeSignature { .. })
    ));
    let bad_num = LogicTimeSignature::new(0, 4);
    assert!(matches!(
        bad_num,
        Err(LogicPlistError::InvalidTimeSignature { .. })
    ));
    Ok(())
}

#[test]
fn bundled_audio_path_validation_rejects_unsafe_paths() {
    let traversal = BundledAudioRef::new(String::from("../escape.wav"), 10, None, true);
    assert!(matches!(
        traversal,
        Err(LogicPlistError::InvalidPathTraversal { .. })
    ));

    let abs_unix = BundledAudioRef::new(String::from("/etc/audio.wav"), 10, None, true);
    assert!(matches!(
        abs_unix,
        Err(LogicPlistError::AbsoluteAudioPath { .. })
    ));

    let abs_win = BundledAudioRef::new(String::from("C:/audio.wav"), 10, None, true);
    assert!(matches!(
        abs_win,
        Err(LogicPlistError::AbsoluteAudioPath { .. })
    ));

    let bad_ext = BundledAudioRef::new(String::from("Media/notes.txt"), 10, None, true);
    assert!(matches!(
        bad_ext,
        Err(LogicPlistError::UnsupportedAudioFormat { .. })
    ));

    let bad_hex = BundledAudioRef::new(
        String::from("Media/ok.aiff"),
        10,
        Some(String::from("not_hex!")),
        true,
    );
    assert!(matches!(
        bad_hex,
        Err(LogicPlistError::InvalidPlistKeyValue { .. })
    ));
}

#[test]
fn project_roundtrip_and_extra_keys_preserved() -> Result<(), LogicPlistError> {
    let entries = sample_entries();
    let refs = sample_audio_refs()?;
    let spec = LogicPlistProjectSpec::from_plist_entries(&entries, refs)?;
    assert_eq!(spec.variant, LogicProjectVariant::Package);
    assert_eq!(
        spec.extra_keys.get("CustomTag").map(String::as_str),
        Some("master")
    );

    let exported = spec.to_plist_entries();
    assert_eq!(exported, entries);

    let summary = spec.summary_lines();
    assert_eq!(summary.len(), 7);
    assert!(summary[0].contains("DemoSession"));
    Ok(())
}

#[test]
fn duplicate_audio_reference_is_rejected() -> Result<(), LogicPlistError> {
    let entries = sample_entries();
    let dup = vec![
        BundledAudioRef::new(String::from("Media/Audio Files/Lead.wav"), 512, None, true)?,
        BundledAudioRef::new(String::from("Media/Audio Files/Lead.wav"), 512, None, true)?,
    ];
    let err = LogicPlistProjectSpec::from_plist_entries(&entries, dup);
    assert!(matches!(
        err,
        Err(LogicPlistError::DuplicateAudioReference { .. })
    ));
    Ok(())
}

#[test]
fn bundled_audio_audit_reports_missing_and_unreferenced() -> Result<(), LogicPlistError> {
    let spec = LogicPlistProjectSpec::from_plist_entries(&sample_entries(), sample_audio_refs()?)?;

    let mut present = BTreeSet::new();
    present.insert(String::from("Media/Audio Files/Kick.wav"));
    present.insert(String::from("Media/Audio Files/Unused.flac"));

    let audit = spec.require_complete_audio(&present)?;
    assert!(audit.is_complete());
    assert_eq!(audit.total_references, 2);
    assert_eq!(audit.total_bytes, 3072);
    assert_eq!(audit.format_counts.get("wav"), Some(&1));
    assert_eq!(audit.format_counts.get("caf"), Some(&1));
    assert!(audit.missing_optional.contains("Media/Audio Files/Pad.caf"));
    assert!(
        audit
            .unreferenced_bundled_files
            .contains("Media/Audio Files/Unused.flac")
    );

    let empty = BTreeSet::new();
    let missing = spec.require_complete_audio(&empty);
    assert!(matches!(
        missing,
        Err(LogicPlistError::MissingBundledAudio { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_descriptive() {
    let err = LogicPlistError::UnsupportedSampleRate {
        sample_rate_hz: 11_025,
    };
    let text = err.to_string();
    assert!(text.contains("不支持的采样率"));
    assert!(text.contains("11025"));
}

#[test]
fn invalid_tempo_is_rejected() -> Result<(), LogicPlistError> {
    let mut entries = sample_entries();
    entries.insert(String::from("TempoBPM"), String::from("10.0"));
    let err = LogicPlistProjectSpec::from_plist_entries(&entries, sample_audio_refs()?);
    assert!(matches!(err, Err(LogicPlistError::InvalidTempo { .. })));
    Ok(())
}
