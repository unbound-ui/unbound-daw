use super::{
    PathResolutionPolicy, RppSourceKind, RppSpecError, normalize_guid, parse_rpp_chunks,
    parse_rpp_project, resolve_media_path, tokenize_rpp_line,
};

fn sample_rpp() -> String {
    [
        "<REAPER_PROJECT 0.1 \"7.18/win64\" 1720000000",
        "  SAMPLERATE 48000 0 0",
        "  TEMPO 128 4 4",
        "  RECORD_PATH \"Audio\"",
        "  <TRACK {11111111-1111-1111-1111-111111111111}",
        "    NAME \"Drums Bus\"",
        "    VOLPAN 0.85 -0.1 1 -1 1",
        "    MUTESOLO 0 1 0",
        "    IPHASE 0",
        "    ISBUS 1 1",
        "    TRACKID {11111111-1111-1111-1111-111111111111}",
        "  >",
        "  <TRACK {22222222-2222-2222-2222-222222222222}",
        "    NAME \"Kick\"",
        "    VOLPAN 1.0 0.0 1 -1 1",
        "    MUTESOLO 0 0 0",
        "    IPHASE 1",
        "    ISBUS 2 -1",
        "    TRACKID {22222222-2222-2222-2222-222222222222}",
        "    AUXRECV 0 0 1 0 0 0 0 0 0 -1:U 0 -1 ''",
        "    <ITEM",
        "      POSITION 2.5",
        "      LENGTH 4.0",
        "      IGUID {aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}",
        "      <SOURCE WAVE",
        "        FILE \"kick_01.wav\"",
        "      >",
        "    >",
        "  >",
        "  <TRACK {33333333-3333-3333-3333-333333333333}",
        "    NAME \"Synth\"",
        "    TRACKID {33333333-3333-3333-3333-333333333333}",
        "    <ITEM",
        "      POSITION 0.0",
        "      LENGTH 8.0",
        "      <SOURCE FLAC",
        "        FILE \"C:\\Samples\\pad.flac\"",
        "      >",
        "    >",
        "  >",
        ">",
    ]
    .join("\n")
}

#[test]
fn tokenize_handles_mixed_quotes() -> Result<(), RppSpecError> {
    let tokens = tokenize_rpp_line("FILE \"my kick.wav\" 'alt.wav' `backtick.wav` plain", 1)?;
    assert_eq!(
        tokens,
        vec!["FILE", "my kick.wav", "alt.wav", "backtick.wav", "plain"]
    );
    Ok(())
}

#[test]
fn tokenize_rejects_unclosed_quote() {
    let err = tokenize_rpp_line("NAME \"unterminated", 7);
    assert_eq!(err, Err(RppSpecError::InvalidQuoteSyntax { line: 7 }));
}

#[test]
fn normalize_guid_accepts_braced_and_bare() -> Result<(), RppSpecError> {
    let a = normalize_guid("{11111111-2222-3333-4444-abcdefabcdef}")?;
    let b = normalize_guid("11111111-2222-3333-4444-ABCDEFABCDEF")?;
    assert_eq!(a, "{11111111-2222-3333-4444-ABCDEFABCDEF}");
    assert_eq!(a, b);
    assert!(normalize_guid("{bad-guid}").is_err());
    Ok(())
}

#[test]
fn parse_chunks_counts_nesting_accurately() -> Result<(), RppSpecError> {
    let root = parse_rpp_chunks(&sample_rpp())?;
    assert_eq!(root.tag, "REAPER_PROJECT");
    assert_eq!(root.find_children("TRACK").len(), 3);
    assert_eq!(root.total_chunk_count(), 8);
    Ok(())
}

#[test]
fn parse_chunks_reports_unclosed_and_unexpected_close() {
    let unclosed = parse_rpp_chunks("<REAPER_PROJECT 0.1\n  <TRACK\n>");
    assert_eq!(
        unclosed,
        Err(RppSpecError::UnclosedChunk {
            tag: "REAPER_PROJECT".to_string(),
            line: 1,
        })
    );

    let extra = parse_rpp_chunks("<REAPER_PROJECT 0.1\n>\n>");
    assert_eq!(extra, Err(RppSpecError::UnexpectedClosingTag { line: 3 }));
}

#[test]
fn parse_project_maps_tracks_folders_and_media() -> Result<(), RppSpecError> {
    let spec = parse_rpp_project(
        &sample_rpp(),
        "/studio/proj",
        PathResolutionPolicy::default(),
    )?;

    assert_eq!(spec.version, "7.18/win64");
    assert_eq!(spec.tempo_bpm, 128.0);
    assert_eq!(spec.time_sig_num, 4);
    assert_eq!(spec.time_sig_den, 4);
    assert_eq!(spec.sample_rate, Some(48000));
    assert_eq!(spec.record_path.as_deref(), Some("Audio"));
    assert_eq!(spec.track_map.unique_guids().len(), 3);
    assert!(spec.missing_parent_refs.is_empty());

    let kick_chain = spec
        .track_map
        .resolve_parent_chain("22222222-2222-2222-2222-222222222222")?;
    assert_eq!(
        kick_chain,
        vec!["{11111111-1111-1111-1111-111111111111}".to_string()]
    );

    let kick = spec
        .track_map
        .get_by_guid("22222222-2222-2222-2222-222222222222")?;
    assert!(kick.is_some());
    if let Some(track) = kick {
        assert_eq!(track.name, "Kick");
        assert!(track.phase_inverted);
        assert_eq!(track.folder_depth, 1);
        assert_eq!(track.receive_sources, vec![0]);
        assert_eq!(track.item_count, 1);
    }

    assert_eq!(spec.media_refs.len(), 2);
    assert_eq!(spec.media_refs[0].source_kind, RppSourceKind::Wave);
    assert_eq!(
        spec.media_refs[0].resolved_path,
        "/studio/proj/Audio/kick_01.wav"
    );
    assert!(spec.media_refs[0].is_relative);
    assert_eq!(spec.media_refs[1].source_kind, RppSourceKind::Flac);
    assert_eq!(spec.media_refs[1].resolved_path, "C:/Samples/pad.flac");
    assert!(!spec.media_refs[1].is_relative);
    Ok(())
}

#[test]
fn resolve_media_path_blocks_escape_when_policy_disallows() {
    let blocked = resolve_media_path(
        "/studio/proj",
        Some("Audio"),
        "../../secret.wav",
        PathResolutionPolicy::default(),
    );
    assert!(matches!(blocked, Err(RppSpecError::PathEscapesRoot { .. })));

    let allowed = resolve_media_path(
        "/studio/proj",
        Some("Audio"),
        "../shared/snare.wav",
        PathResolutionPolicy {
            allow_parent_escape: true,
            normalize_separators: true,
        },
    );
    assert_eq!(
        allowed,
        Ok(("/studio/proj/shared/snare.wav".to_string(), true))
    );
}

#[test]
fn parse_project_rejects_duplicate_track_guid() {
    let dup = [
        "<REAPER_PROJECT 0.1 \"7.18\" 1",
        "  <TRACK",
        "    TRACKID {11111111-1111-1111-1111-111111111111}",
        "  >",
        "  <TRACK",
        "    TRACKID {11111111-1111-1111-1111-111111111111}",
        "  >",
        ">",
    ]
    .join("\n");
    assert_eq!(
        parse_rpp_project(&dup, "/proj", PathResolutionPolicy::default()),
        Err(RppSpecError::DuplicateTrackGuid {
            guid: "{11111111-1111-1111-1111-111111111111}".to_string(),
        })
    );
}
