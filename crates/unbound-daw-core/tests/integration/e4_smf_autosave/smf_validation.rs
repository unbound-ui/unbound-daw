use unbound_daw_core::smf::{
    SmfError, SmfExportOptions, SmfImportOptions, SmfImportWarning, UnclosedNotePolicy,
    export_smf_bytes, import_smf_bytes,
};
use unbound_daw_core::timebase::{BeatUnit, RoundingMode};

use super::{build_registry, build_two_track_project, make_smf};

#[test]
fn smf_warnings_and_unclosed_note_policies() {
    let registry = build_registry();
    let trk: Vec<u8> = vec![
        0x00, 0xFF, 0x51, 0x03, 0x00, 0x03, 0xE8, 0x00, 0xFF, 0x58, 0x04, 7, 6, 24, 8, 0x00, 0x90,
        60, 100, 0x00, 0x80, 60, 0, 0x10, 0x90, 62, 90, 0x10, 0xB0, 1, 64,
    ];
    let bytes = make_smf(0, 960, &[(*b"MTrk", &trk)]);

    let trim_out =
        import_smf_bytes(&bytes, &SmfImportOptions::default(), &registry).expect("import trim");
    assert_eq!(trim_out.report.unclosed_notes_fixed, 1);
    assert_eq!(trim_out.report.imported_note_count, 2);
    assert_eq!(trim_out.project.timebase.bpm_milli().get(), 400_000);
    assert!(trim_out.report.warnings.iter().any(|w| matches!(
        w,
        SmfImportWarning::ClampedTempoBpm {
            clamped_bpm_milli: 400_000,
            ..
        }
    )));
    assert!(trim_out.report.warnings.contains(
        &SmfImportWarning::UnsupportedTimeSignatureDenominator {
            numerator: 7,
            denominator_power: 6,
        }
    ));
    assert!(
        trim_out
            .report
            .warnings
            .contains(&SmfImportWarning::MissingEndOfTrack { track_index: 0 })
    );
    assert!(
        trim_out
            .report
            .warnings
            .contains(&SmfImportWarning::ZeroDurationNoteClamped {
                track_index: 0,
                start_tick: 0,
                pitch: 60,
            })
    );

    let drop_opts = SmfImportOptions {
        unclosed_note_policy: UnclosedNotePolicy::DropNote,
        ..SmfImportOptions::default()
    };
    let drop_out = import_smf_bytes(&bytes, &drop_opts, &registry).expect("import drop");
    assert_eq!(drop_out.report.unclosed_notes_fixed, 1);
    assert_eq!(drop_out.report.imported_note_count, 1);
}

#[test]
fn smf_rejects_malformed_and_out_of_budget_inputs() {
    let registry = build_registry();
    let opts = SmfImportOptions::default();

    assert_eq!(
        import_smf_bytes(&[], &opts, &registry),
        Err(SmfError::UnexpectedEof)
    );
    assert_eq!(
        import_smf_bytes(b"MT", &opts, &registry),
        Err(SmfError::UnexpectedEof)
    );
    assert_eq!(
        import_smf_bytes(
            b"RIFF\x00\x00\x00\x06\x00\x00\x00\x01\x01\xE0",
            &opts,
            &registry
        ),
        Err(SmfError::InvalidHeader)
    );
    assert_eq!(
        import_smf_bytes(b"MThd\x00\x00", &opts, &registry),
        Err(SmfError::UnexpectedEof)
    );
    assert_eq!(
        import_smf_bytes(b"MThd\x00\x00\x00\x04\x00\x00\x00\x01", &opts, &registry),
        Err(SmfError::InvalidHeader)
    );
    assert_eq!(
        import_smf_bytes(b"MThd\x00\x00\x00\x06\x00\x00", &opts, &registry),
        Err(SmfError::UnexpectedEof)
    );
    assert_eq!(
        import_smf_bytes(
            b"MThd\x00\x00\x00\x06\x00\x02\x00\x01\x01\xE0",
            &opts,
            &registry
        ),
        Err(SmfError::UnsupportedFormat(2))
    );
    assert_eq!(
        import_smf_bytes(
            b"MThd\x00\x00\x00\x06\x00\x01\x00\x00\x01\xE0",
            &opts,
            &registry
        ),
        Err(SmfError::ZeroTracks)
    );
    assert_eq!(
        import_smf_bytes(
            b"MThd\x00\x00\x00\x06\x00\x01\x00\x01\x00\x00",
            &opts,
            &registry
        ),
        Err(SmfError::InvalidDivision)
    );
    assert_eq!(
        import_smf_bytes(
            b"MThd\x00\x00\x00\x06\x00\x01\x00\x01\xE7\x28",
            &opts,
            &registry
        ),
        Err(SmfError::UnsupportedSmpteDivision(0xE728))
    );
    assert_eq!(
        import_smf_bytes(
            b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x01\xE0",
            &opts,
            &registry
        ),
        Err(SmfError::UnexpectedEof)
    );
    assert_eq!(
        import_smf_bytes(
            b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x01\xE0\x00\x01\x02\x03\x00\x00\x00\x00",
            &opts,
            &registry
        ),
        Err(SmfError::InvalidTrackHeader { track_index: 0 })
    );
    assert_eq!(
        import_smf_bytes(
            b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x01\xE0MTrk\x00\x00\x00\x10\x00\xFF",
            &opts,
            &registry
        ),
        Err(SmfError::UnexpectedEof)
    );

    let five_byte_vlq = make_smf(0, 480, &[(*b"MTrk", &[0x81, 0x81, 0x81, 0x81, 0x00])]);
    assert_eq!(
        import_smf_bytes(&five_byte_vlq, &opts, &registry),
        Err(SmfError::InvalidVlq)
    );

    let truncated_vlq = make_smf(0, 480, &[(*b"MTrk", &[0x81])]);
    assert_eq!(
        import_smf_bytes(&truncated_vlq, &opts, &registry),
        Err(SmfError::InvalidVlq)
    );

    let no_running = make_smf(0, 480, &[(*b"MTrk", &[0x00, 60, 100])]);
    assert_eq!(
        import_smf_bytes(&no_running, &opts, &registry),
        Err(SmfError::MissingRunningStatus)
    );

    let meta_clears_running = make_smf(
        0,
        480,
        &[(
            *b"MTrk",
            &[
                0x00, 0x90, 60, 100, 0x00, 0xFF, 0x01, 0x01, b'A', 0x00, 60, 0,
            ],
        )],
    );
    assert_eq!(
        import_smf_bytes(&meta_clears_running, &opts, &registry),
        Err(SmfError::MissingRunningStatus)
    );

    let sysex_clears_running = make_smf(
        0,
        480,
        &[(
            *b"MTrk",
            &[0x00, 0x90, 60, 100, 0x00, 0xF0, 0x01, 0xF7, 0x00, 60, 0],
        )],
    );
    assert_eq!(
        import_smf_bytes(&sysex_clears_running, &opts, &registry),
        Err(SmfError::MissingRunningStatus)
    );

    let zero_tempo = make_smf(0, 480, &[(*b"MTrk", &[0x00, 0xFF, 0x51, 0x03, 0, 0, 0])]);
    assert_eq!(
        import_smf_bytes(&zero_tempo, &opts, &registry),
        Err(SmfError::ZeroTempo)
    );

    let bad_tempo_len = make_smf(0, 480, &[(*b"MTrk", &[0x00, 0xFF, 0x51, 0x02, 0x07, 0xA1])]);
    assert!(matches!(
        import_smf_bytes(&bad_tempo_len, &opts, &registry),
        Err(SmfError::InvalidMetaEvent {
            meta_type: 0x51,
            ..
        })
    ));

    let bad_ts_num = make_smf(
        0,
        480,
        &[(*b"MTrk", &[0x00, 0xFF, 0x58, 0x04, 0, 2, 24, 8])],
    );
    assert!(matches!(
        import_smf_bytes(&bad_ts_num, &opts, &registry),
        Err(SmfError::InvalidMetaEvent {
            meta_type: 0x58,
            ..
        })
    ));

    let bad_eot_len = make_smf(0, 480, &[(*b"MTrk", &[0x00, 0xFF, 0x2F, 0x01, 0x00])]);
    assert!(matches!(
        import_smf_bytes(&bad_eot_len, &opts, &registry),
        Err(SmfError::InvalidMetaEvent {
            meta_type: 0x2F,
            ..
        })
    ));

    let small_budget_bytes = SmfImportOptions {
        max_bytes: 8,
        ..SmfImportOptions::default()
    };
    assert_eq!(
        import_smf_bytes(&zero_tempo, &small_budget_bytes, &registry),
        Err(SmfError::LimitExceeded {
            kind: "max_bytes",
            limit: 8,
        })
    );

    let small_budget_tracks = SmfImportOptions {
        max_tracks: 1,
        ..SmfImportOptions::default()
    };
    let two_tracks = make_smf(
        1,
        480,
        &[
            (*b"MTrk", &[0x00, 0xFF, 0x2F, 0x00]),
            (*b"MTrk", &[0x00, 0xFF, 0x2F, 0x00]),
        ],
    );
    assert_eq!(
        import_smf_bytes(&two_tracks, &small_budget_tracks, &registry),
        Err(SmfError::LimitExceeded {
            kind: "max_tracks",
            limit: 1,
        })
    );

    let small_budget_events = SmfImportOptions {
        max_events_per_track: 1,
        ..SmfImportOptions::default()
    };
    let two_events = make_smf(
        0,
        480,
        &[(
            *b"MTrk",
            &[
                0x00, 0x90, 60, 100, 0x10, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00,
            ],
        )],
    );
    assert_eq!(
        import_smf_bytes(&two_events, &small_budget_events, &registry),
        Err(SmfError::LimitExceeded {
            kind: "max_events_per_track",
            limit: 1,
        })
    );

    let project = build_two_track_project(120_000, 4, BeatUnit::Quarter);
    let bad_export_zero = SmfExportOptions {
        ppq: 0,
        rounding_mode: RoundingMode::Nearest,
        ..SmfExportOptions::default()
    };
    assert_eq!(
        export_smf_bytes(&project, &bad_export_zero),
        Err(SmfError::InvalidExportPpq(0))
    );
    let bad_export_high = SmfExportOptions {
        ppq: 0x8000,
        ..SmfExportOptions::default()
    };
    assert_eq!(
        export_smf_bytes(&project, &bad_export_high),
        Err(SmfError::InvalidExportPpq(0x8000))
    );
}
