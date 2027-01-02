use super::{
    RppError, RppPolicy, audit_rpp_text, parse_rpp_document, parse_rpp_tokens, validate_guid_format,
};

fn sample_valid_rpp() -> &'static str {
    concat!(
        "<REAPER_PROJECT 0.1 \"7.15/macOS-arm64\" 1700000000\n",
        "  SAMPLERATE 48000 0 0\n",
        "  TEMPO 128 4 4\n",
        "  MASTER_NCH 2\n",
        "  RECORD_PATH \"Audio Media\"\n",
        "  MARKER 1 0 \"前奏\" 0 0\n",
        "  MARKER 2 16 \"副歌\" 1 0\n",
        "  <TRACK {11111111-2222-3333-4444-555555555555}\n",
        "    NAME \"主唱 Vocal\"\n",
        "    NCHAN 2\n",
        "    VOLPAN 0.85 -0.1 1 -1 1\n",
        "    MUTESOLO 0 1 0\n",
        "    <FXCHAIN\n",
        "      <VST \"VST3: Comp\" comp.vst3 0 \"\" 12345\n",
        "      >\n",
        "    >\n",
        "    <ITEM\n",
        "      POSITION 0.0\n",
        "      LENGTH 12.5\n",
        "      NAME \"主唱片段 1\"\n",
        "      GUID {AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}\n",
        "      <SOURCE WAVE\n",
        "        FILE \"vocal_01.wav\"\n",
        "      >\n",
        "    >\n",
        "  >\n",
        ">\n",
    )
}

#[test]
fn parses_and_audits_valid_rpp_project() {
    let policy = RppPolicy {
        require_track_guid: true,
        ..RppPolicy::default()
    };
    let report = match audit_rpp_text(sample_valid_rpp(), &policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "预期合法工程通过审计，实际错误：{err}");
            return;
        }
    };
    assert_eq!(report.total_chunks, 6);
    assert_eq!(report.max_depth_seen, 3);
    assert_eq!(report.track_count, 1);
    assert_eq!(report.item_count, 1);
    assert_eq!(report.fx_count, 1);
    assert_eq!(report.unique_guid_count, 2);
    assert_eq!(report.project_meta.sample_rate_hz, Some(48000));
    assert_eq!(report.project_meta.tempo_bpm, Some(128.0));
    assert_eq!(report.project_meta.time_sig_num, Some(4));
    assert_eq!(report.project_meta.time_sig_den, Some(4));
    assert_eq!(report.project_meta.markers_count, 1);
    assert_eq!(report.project_meta.regions_count, 1);
    assert!(report.warnings.is_empty());
}

#[test]
fn parses_quoted_tokens_with_spaces_and_escapes() {
    let tokens = parse_rpp_tokens("NAME \"Main \\\"Lead\\\" Vox\" 42");
    assert_eq!(tokens, vec!["NAME", "Main \"Lead\" Vox", "42"]);
}

#[test]
fn rejects_invalid_hierarchy_and_unclosed_chunks() {
    let bad_hierarchy = concat!(
        "<REAPER_PROJECT 0.1 \"7.0\" 0\n",
        "  <SOURCE WAVE\n",
        "  >\n",
        ">\n",
    );
    let err = parse_rpp_document(bad_hierarchy, &RppPolicy::default()).err();
    assert!(matches!(err, Some(RppError::InvalidHierarchy { .. })));

    let unclosed = "<REAPER_PROJECT 0.1 \"7.0\" 0\n  <TRACK\n";
    let err2 = parse_rpp_document(unclosed, &RppPolicy::default()).err();
    assert!(matches!(err2, Some(RppError::UnclosedChunk { .. })));

    let extra_close = "<REAPER_PROJECT 0.1 \"7.0\" 0\n>\n>\n";
    let err3 = parse_rpp_document(extra_close, &RppPolicy::default()).err();
    assert!(matches!(err3, Some(RppError::UnexpectedClosingTag { .. })));
}

#[test]
fn rejects_duplicate_and_invalid_guids() {
    assert!(validate_guid_format("{12345678-1234-1234-1234-1234567890AB}").is_ok());
    assert!(validate_guid_format("12345678-1234-1234-1234-1234567890AB").is_err());
    assert!(validate_guid_format("{ZZZZ5678-1234-1234-1234-1234567890AB}").is_err());

    let dup_guid = concat!(
        "<REAPER_PROJECT 0.1 \"7.0\" 0\n",
        "  <TRACK {11111111-2222-3333-4444-555555555555}\n",
        "    NAME \"A\"\n",
        "  >\n",
        "  <TRACK {11111111-2222-3333-4444-555555555555}\n",
        "    NAME \"B\"\n",
        "  >\n",
        ">\n",
    );
    let err = parse_rpp_document(dup_guid, &RppPolicy::default()).err();
    assert!(matches!(err, Some(RppError::DuplicateGuid { .. })));
}

#[test]
fn rejects_out_of_range_metadata_and_emits_chinese_errors() {
    let bad_sr = "<REAPER_PROJECT 0.1 \"7.0\" 0\n  SAMPLERATE 1000 0 0\n>\n";
    let err = parse_rpp_document(bad_sr, &RppPolicy::default()).err();
    assert!(matches!(err, Some(RppError::SampleRateOutOfRange { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let bad_tempo = "<REAPER_PROJECT 0.1 \"7.0\" 0\n  TEMPO 1500 4 4\n>\n";
    let err2 = parse_rpp_document(bad_tempo, &RppPolicy::default()).err();
    assert!(matches!(err2, Some(RppError::TempoOutOfRange { .. })));

    let bad_sig = "<REAPER_PROJECT 0.1 \"7.0\" 0\n  TEMPO 120 4 3\n>\n";
    let err3 = parse_rpp_document(bad_sig, &RppPolicy::default()).err();
    assert!(matches!(err3, Some(RppError::TimeSignatureInvalid { .. })));

    let bad_chan = concat!(
        "<REAPER_PROJECT 0.1 \"7.0\" 0\n",
        "  <TRACK\n",
        "    NCHAN 3\n",
        "  >\n",
        ">\n",
    );
    let err4 = parse_rpp_document(bad_chan, &RppPolicy::default()).err();
    assert!(matches!(err4, Some(RppError::InvalidTrackChannels { .. })));
}

#[test]
fn enforces_depth_and_unknown_chunk_policies() {
    let mut policy = RppPolicy::default();
    policy.max_depth = 2;
    let deep = concat!(
        "<REAPER_PROJECT 0.1 \"7.0\" 0\n",
        "  <TRACK\n",
        "    <ITEM\n",
        "    >\n",
        "  >\n",
        ">\n",
    );
    let err = parse_rpp_document(deep, &policy).err();
    assert!(matches!(err, Some(RppError::MaxDepthExceeded { .. })));

    let strict_policy = RppPolicy {
        allow_unknown_chunks: false,
        ..RppPolicy::default()
    };
    let unknown = concat!(
        "<REAPER_PROJECT 0.1 \"7.0\" 0\n",
        "  <CUSTOM_EXT\n",
        "  >\n",
        ">\n",
    );
    let err2 = parse_rpp_document(unknown, &strict_policy).err();
    assert!(matches!(
        err2,
        Some(RppError::UnknownChunkDisallowed { .. })
    ));
}
