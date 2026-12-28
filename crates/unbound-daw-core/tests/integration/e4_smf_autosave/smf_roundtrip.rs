use unbound_daw_core::smf::{
    SmfExportOptions, SmfFormat, SmfImportOptions, SmfImportWarning, SmfTrackSplitMode,
    export_smf_bytes, import_smf_bytes,
};
use unbound_daw_core::timebase::{BeatUnit, PPQ};

use super::{build_registry, build_two_track_project, collect_track_notes, make_smf};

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
