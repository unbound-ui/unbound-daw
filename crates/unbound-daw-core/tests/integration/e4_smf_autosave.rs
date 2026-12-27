use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use unbound_daw_core::autosave::{
    AutosaveError, AutosavePolicy, RecoveryAction, RecoveryOutcome, apply_recovery_action,
    detect_recovery_candidate, mark_clean_shutdown, write_autosave_slot,
};
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{load_file, sync_file_write_handle, write_bytes_atomic};
use unbound_daw_core::smf::{
    SmfError, SmfExportOptions, SmfFormat, SmfImportOptions, SmfImportWarning, SmfTrackSplitMode,
    UnclosedNotePolicy, export_smf_bytes, import_smf_bytes,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, RoundingMode, Tick, TickDuration, TimeSignature, Timebase,
};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.poly").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("out").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    registry
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_e4_{label}_{pid}_{nanos}_{seq}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

type NoteSpec = (u64, u64, u8, u8);
type TrackNotes = (String, Vec<NoteSpec>);

fn build_two_track_project(bpm_milli: u32, numerator: u8, beat_unit: BeatUnit) -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(bpm_milli).expect("bpm"),
        TimeSignature::new(numerator, beat_unit).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("Roundtrip Song").expect("name"),
        timebase,
    );

    let track_specs: [(&str, &[NoteSpec]); 2] = [
        (
            "Lead Synth",
            &[
                (0, 480, 60, 100),
                (480, 480, 60, 90),
                (960, 960, 64, 110),
                (960, 960, 67, 105),
            ],
        ),
        ("Bass Line", &[(0, 960, 36, 120), (1920, 480, 43, 115)]),
    ];

    for (name, note_specs) in track_specs {
        let track_id = project.id_allocator.allocate_track().expect("track");
        let node_id = project.id_allocator.allocate_patch_node().expect("node");
        let clip_id = project.id_allocator.allocate_clip().expect("clip");
        let mut notes = BTreeMap::new();
        let mut max_end = 0_u64;
        for &(start, dur, pitch, vel) in note_specs {
            let note_id = project.id_allocator.allocate_note().expect("note");
            max_end = max_end.max(start + dur);
            notes.insert(
                note_id,
                MidiNote {
                    id: note_id,
                    start_offset: Tick::new(start),
                    duration: TickDuration::new(dur).expect("dur"),
                    pitch: MidiPitch::new(pitch).expect("pitch"),
                    velocity: MidiVelocity::new(vel).expect("vel"),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        let track_name = NonEmptyString::new(name).expect("name");
        let mut clips = BTreeMap::new();
        clips.insert(
            clip_id,
            MidiClip {
                id: clip_id,
                name: track_name.clone(),
                start: Tick::ZERO,
                duration: TickDuration::new(max_end).expect("clip dur"),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );
        let patch = PatchGraph::new(PatchNode {
            id: node_id,
            kind: NodeKindId::new("synth.poly").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        });
        project.tracks.insert(
            track_id,
            Track {
                id: track_id,
                name: track_name,
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                color_index: 0,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch,
                clips,
                audio_clips: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    project
}

fn collect_track_notes(project: &Project) -> Vec<TrackNotes> {
    let mut out = Vec::new();
    for track in project.tracks.values() {
        let mut notes = Vec::new();
        for clip in track.clips.values() {
            for note in clip.notes.values() {
                notes.push((
                    clip.start.get() + note.start_offset.get(),
                    note.duration.get(),
                    note.pitch.get(),
                    note.velocity.get(),
                ));
            }
        }
        notes.sort();
        out.push((track.name.as_str().to_owned(), notes));
    }
    out
}

fn make_smf(format: u16, division: u16, chunks: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let mtrk_count = chunks.iter().filter(|(id, _)| id == b"MTrk").count() as u16;
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&format.to_be_bytes());
    out.extend_from_slice(&mtrk_count.to_be_bytes());
    out.extend_from_slice(&division.to_be_bytes());
    for (id, body) in chunks {
        out.extend_from_slice(id);
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(body);
    }
    out
}

#[test]
fn smf_format1_and_format0_lossless_roundtrip() {
    let registry = build_registry();
    let project = build_two_track_project(128_000, 3, BeatUnit::Quarter);
    project.validate(&registry).expect("valid source project");

    let export_f1 = SmfExportOptions::default();
    let bytes_f1 = export_smf_bytes(&project, &export_f1).expect("export format 1");
    let imported_f1 =
        import_smf_bytes(&bytes_f1, &SmfImportOptions::default(), &registry).expect("import f1");

    assert_eq!(imported_f1.report.format, SmfFormat::Format1);
    assert_eq!(imported_f1.report.source_ppq, PPQ as u16);
    assert_eq!(imported_f1.report.imported_track_count, 2);
    assert_eq!(imported_f1.report.imported_note_count, 6);
    assert_eq!(
        imported_f1.project.timebase.time_signature(),
        project.timebase.time_signature()
    );
    let bpm_diff = imported_f1
        .project
        .timebase
        .bpm_milli()
        .get()
        .abs_diff(project.timebase.bpm_milli().get());
    assert!(bpm_diff <= 1);
    assert_eq!(
        collect_track_notes(&imported_f1.project),
        collect_track_notes(&project)
    );

    let export_f0 = SmfExportOptions {
        format: SmfFormat::Format0,
        ..SmfExportOptions::default()
    };
    let bytes_f0 = export_smf_bytes(&project, &export_f0).expect("export format 0");
    let opts_by_channel = SmfImportOptions {
        track_split_mode: SmfTrackSplitMode::ByMidiChannel,
        ..SmfImportOptions::default()
    };
    let imported_f0 =
        import_smf_bytes(&bytes_f0, &opts_by_channel, &registry).expect("import f0 by channel");
    assert_eq!(imported_f0.report.format, SmfFormat::Format0);
    assert_eq!(imported_f0.report.source_track_count, 1);
    assert_eq!(imported_f0.report.imported_track_count, 2);
    assert_eq!(imported_f0.report.imported_note_count, 6);

    let opts_single = SmfImportOptions {
        track_split_mode: SmfTrackSplitMode::SingleTrack,
        ..SmfImportOptions::default()
    };
    let imported_single =
        import_smf_bytes(&bytes_f0, &opts_single, &registry).expect("import f0 single");
    assert_eq!(imported_single.report.imported_track_count, 1);
    assert_eq!(imported_single.report.imported_note_count, 6);
}

#[test]
fn smf_running_status_note_on_vel_zero_and_non_960_ppq_mapping() {
    let registry = build_registry();
    let trk: Vec<u8> = vec![
        0x00, 0xFF, 0x03, 0x05, b'P', b'i', b'a', b'n', b'o', 0x00, 0x90, 60, 100, 0x81, 0x70, 60,
        0, 0x00, 0xF8, 0x00, 64, 95, 0x81, 0x70, 64, 0, 0x00, 0xB0, 64, 127, 0x00, 0xC0, 5, 0x00,
        0xFF, 0x2F, 0x00,
    ];
    let bytes = make_smf(0, 480, &[(*b"XTRK", &[1, 2, 3, 4]), (*b"MTrk", &trk)]);
    let output = import_smf_bytes(&bytes, &SmfImportOptions::default(), &registry).expect("import");

    assert_eq!(output.report.source_ppq, 480);
    assert_eq!(output.report.imported_track_count, 1);
    assert_eq!(output.report.imported_note_count, 2);
    assert_eq!(output.report.ignored_event_count, 3);
    assert!(
        output
            .report
            .warnings
            .contains(&SmfImportWarning::UnknownChunkSkipped {
                chunk_id: *b"XTRK",
                byte_len: 4,
            })
    );

    let tracks = collect_track_notes(&output.project);
    assert_eq!(tracks[0].0, "Piano");
    assert_eq!(tracks[0].1, vec![(0, 480, 60, 100), (480, 480, 64, 95)]);

    for ppq in [192_u16, 384_u16, 480_u16] {
        let single_beat = vec![
            0x00, 0x90, 69, 80, 0x81, 0x40, 69, 0, 0x00, 0xFF, 0x2F, 0x00,
        ];
        let smf = make_smf(0, ppq, &[(*b"MTrk", &single_beat)]);
        let res = import_smf_bytes(&smf, &SmfImportOptions::default(), &registry).expect("ppq");
        let expected_dur =
            ((192_u128 * u128::from(PPQ) + (u128::from(ppq) / 2)) / u128::from(ppq)) as u64;
        let parsed = collect_track_notes(&res.project);
        assert_eq!(parsed[0].1[0].1, expected_dur);
    }
}

#[test]
fn smf_warnings_and_unclosed_note_policies() {
    let registry = build_registry();
    let trk: Vec<u8> = vec![
        0x00, 0xFF, 0x51, 0x03, 0x00, 0x03, 0xE8, 0x00, 0xFF, 0x58, 0x04, 7, 5, 24, 8, 0x00, 0x90,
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
            denominator_power: 5,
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

#[test]
fn autosave_rotation_corrupt_slot_fallback_and_recovery_actions() {
    let registry = build_registry();
    let slot_dir = unique_temp_dir("autosave_flow");
    let policy = AutosavePolicy {
        max_slots: 3,
        ..AutosavePolicy::default()
    };

    let mut project = build_two_track_project(120_000, 4, BeatUnit::Quarter);
    let mut entries = Vec::new();
    for rev in 1_u64..=5 {
        project.revision = ProjectRevision::new(rev);
        let entry = write_autosave_slot(
            &slot_dir,
            "session-main",
            Some(&slot_dir.join("main.udaw.json")),
            &project,
            &policy,
            1_760_000_000_000 + rev * 1000,
        )
        .expect("write slot");
        entries.push(entry);
    }

    assert!(!slot_dir.join(&entries[0].relative_file_name).exists());
    assert!(!slot_dir.join(&entries[1].relative_file_name).exists());
    assert!(slot_dir.join(&entries[2].relative_file_name).exists());
    assert!(slot_dir.join(&entries[3].relative_file_name).exists());
    assert!(slot_dir.join(&entries[4].relative_file_name).exists());

    let newest_path = slot_dir.join(&entries[4].relative_file_name);
    fs::write(&newest_path, b"corrupted truncated json").expect("corrupt newest slot");

    let candidate = detect_recovery_candidate(&slot_dir, &registry)
        .expect("detect")
        .expect("candidate");
    assert_eq!(candidate.sequence, 4);
    assert_eq!(candidate.project_revision, ProjectRevision::new(4));
    assert_eq!(candidate.skipped_corrupt_slots, 1);

    let recovered =
        apply_recovery_action(&slot_dir, RecoveryAction::Recover, &registry).expect("recover");
    match recovered {
        RecoveryOutcome::Recovered { outcome, slot } => {
            assert_eq!(slot.sequence, 4);
            assert_eq!(outcome.project.revision, ProjectRevision::new(4));
        }
        other => panic!("expected Recovered, got {other:?}"),
    }

    let backed_up = apply_recovery_action(&slot_dir, RecoveryAction::KeepBackup, &registry)
        .expect("keep backup");
    match backed_up {
        RecoveryOutcome::BackedUp {
            backup_path,
            removed_slots,
        } => {
            assert_eq!(removed_slots, 3);
            assert!(backup_path.exists());
            let loaded = load_file(&backup_path, &registry).expect("load backup");
            assert_eq!(loaded.project.revision, ProjectRevision::new(4));
        }
        other => panic!("expected BackedUp, got {other:?}"),
    }
    assert!(
        detect_recovery_candidate(&slot_dir, &registry)
            .expect("detect after backup")
            .is_none()
    );

    project.revision = ProjectRevision::new(6);
    write_autosave_slot(
        &slot_dir,
        "session-main",
        None,
        &project,
        &policy,
        2_000_000,
    )
    .expect("write slot 6");
    mark_clean_shutdown(&slot_dir, ProjectRevision::new(6)).expect("clean shutdown");
    assert!(
        detect_recovery_candidate(&slot_dir, &registry)
            .expect("detect after clean shutdown")
            .is_none()
    );

    project.revision = ProjectRevision::new(7);
    write_autosave_slot(
        &slot_dir,
        "session-main",
        None,
        &project,
        &policy,
        2_001_000,
    )
    .expect("write slot 7");
    assert!(
        detect_recovery_candidate(&slot_dir, &registry)
            .expect("detect dirty rev 7")
            .is_some()
    );

    let discarded =
        apply_recovery_action(&slot_dir, RecoveryAction::Discard, &registry).expect("discard");
    assert_eq!(discarded, RecoveryOutcome::Discarded { removed_slots: 2 });
    assert!(
        detect_recovery_candidate(&slot_dir, &registry)
            .expect("detect after discard")
            .is_none()
    );
    assert!(matches!(
        apply_recovery_action(&slot_dir, RecoveryAction::Recover, &registry),
        Err(AutosaveError::NoRecoveryCandidate)
    ));

    let atomic_path = slot_dir.join("atomic_overwrite.bin");
    write_bytes_atomic(&atomic_path, b"first payload").expect("atomic write 1");
    write_bytes_atomic(&atomic_path, b"second payload").expect("atomic write 2");
    sync_file_write_handle(&atomic_path).expect("sync write handle");
    assert_eq!(fs::read(&atomic_path).expect("read"), b"second payload");

    let _ = fs::remove_dir_all(&slot_dir);
}
