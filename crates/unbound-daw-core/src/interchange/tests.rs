use std::collections::BTreeMap;

use crate::arranger_track::{
    ArrangerSection, ArrangerSectionId, ArrangerSectionKind, ArrangerTrackDocument,
    load_arranger_track, store_arranger_track,
};
use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget};
use crate::folder_vca::{
    FolderMember, ProjectFolderVcaState, TrackFolder, load_project_folder_vca,
    store_project_folder_vca,
};
use crate::midi_record::TrackRecordArm;
use crate::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use crate::patch::{
    FiniteF64, NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, StaticNodeRegistry,
};
use crate::tempo_map::{TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint};
use crate::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase};

use super::archive::{build_dawproject_zip, crc32_ieee};
use super::{
    DAWPROJECT_FORMAT_VERSION, DAWPROJECT_METADATA_ENTRY, DAWPROJECT_PROJECT_ENTRY,
    DawprojectExportOptions, DawprojectImportOptions, InterchangeDirection, InterchangeError,
    InterchangeFormat, InterchangeSeverity, SecurityLimits, color_index_to_hex,
    export_dawproject_archive, export_dawproject_xml, hex_to_color_index,
    import_dawproject_archive, import_dawproject_xml, validate_archive_entry_path,
};

fn test_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    let kind = NodeKindId::new("synth.poly").unwrap();
    registry.register(NodeSpec {
        kind,
        ports: Vec::new(),
        params: BTreeMap::new(),
    });
    registry
}

fn build_rich_project() -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(128_500).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(
        NonEmptyString::new("霓虹夜行 & <主工程>").unwrap(),
        timebase,
    );

    let tempo_map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: BpmMilli::new(128_500).unwrap(),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(PPQ * 8),
                bpm_milli: BpmMilli::new(140_000).unwrap(),
                curve: TempoCurve::Step,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
            },
            TimeSignaturePoint {
                tick: Tick::new(PPQ * 16),
                time_signature: TimeSignature::new(3, BeatUnit::Quarter).unwrap(),
            },
        ],
    )
    .unwrap();
    project.tempo_map = Some(tempo_map);

    let kind = NodeKindId::new("synth.poly").unwrap();

    let t1_id = project.id_allocator.allocate_track().unwrap();
    let t1_node = project.id_allocator.allocate_patch_node().unwrap();
    let c1_id = project.id_allocator.allocate_clip().unwrap();
    let mut c1_notes = BTreeMap::new();
    for (idx, (start, dur, pitch, vel)) in [
        (0, PPQ, 60u8, 1u8),
        (PPQ, PPQ / 2, 64u8, 64u8),
        (PPQ * 2, PPQ, 67u8, 127u8),
    ]
    .into_iter()
    .enumerate()
    {
        let _ = idx;
        let note_id = project.id_allocator.allocate_note().unwrap();
        c1_notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(start),
                duration: TickDuration::new(dur).unwrap(),
                pitch: MidiPitch::new(pitch).unwrap(),
                velocity: MidiVelocity::new(vel).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    let mut t1_clips = BTreeMap::new();
    t1_clips.insert(
        c1_id,
        MidiClip {
            id: c1_id,
            name: NonEmptyString::new("主旋律 <A>").unwrap(),
            start: Tick::new(PPQ * 4),
            duration: TickDuration::new(PPQ * 8).unwrap(),
            notes: c1_notes,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        t1_id,
        Track {
            id: t1_id,
            name: NonEmptyString::new("主音合成器 & Lead").unwrap(),
            mute: false,
            solo: true,
            gain_db: GainDb::new(-3.5).unwrap(),
            pan: Pan::new(-0.25).unwrap(),
            color_index: 4,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: PatchGraph::new(PatchNode {
                id: t1_node,
                kind: kind.clone(),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: t1_clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let t2_id = project.id_allocator.allocate_track().unwrap();
    let t2_node = project.id_allocator.allocate_patch_node().unwrap();
    project.tracks.insert(
        t2_id,
        Track {
            id: t2_id,
            name: NonEmptyString::new("贝斯低频").unwrap(),
            mute: true,
            solo: false,
            gain_db: GainDb::new(-6.25).unwrap(),
            pan: Pan::new(0.5).unwrap(),
            color_index: 9,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: PatchGraph::new(PatchNode {
                id: t2_node,
                kind: kind.clone(),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let t3_id = project.id_allocator.allocate_track().unwrap();
    let t3_node = project.id_allocator.allocate_patch_node().unwrap();
    project.tracks.insert(
        t3_id,
        Track {
            id: t3_id,
            name: NonEmptyString::new("顶层鼓组").unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(1.5).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: PatchGraph::new(PatchNode {
                id: t3_node,
                kind,
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let mut folder_state = ProjectFolderVcaState::default();
    let root_folder_id = folder_state.allocate_folder_id().unwrap();
    let sub_folder_id = folder_state.allocate_folder_id().unwrap();
    folder_state.folders.insert(
        root_folder_id,
        TrackFolder {
            id: root_folder_id,
            name: NonEmptyString::new("旋律总组").unwrap(),
            color_index: 2,
            collapsed: false,
            parent_folder_id: None,
            members: vec![
                FolderMember::Track(t1_id),
                FolderMember::Folder(sub_folder_id),
            ],
            extra_fields: BTreeMap::new(),
        },
    );
    folder_state.folders.insert(
        sub_folder_id,
        TrackFolder {
            id: sub_folder_id,
            name: NonEmptyString::new("低音子组").unwrap(),
            color_index: 7,
            collapsed: false,
            parent_folder_id: Some(root_folder_id),
            members: vec![FolderMember::Track(t2_id)],
            extra_fields: BTreeMap::new(),
        },
    );
    store_project_folder_vca(&mut project, &folder_state).unwrap();

    let vol_lane_id = project.id_allocator.allocate_automation_lane().unwrap();
    let vp1 = project.id_allocator.allocate_automation_point().unwrap();
    let vp2 = project.id_allocator.allocate_automation_point().unwrap();
    let mut vol_points = BTreeMap::new();
    vol_points.insert(
        vp1,
        AutomationPoint {
            id: vp1,
            tick: Tick::ZERO,
            value: FiniteF64::new(-12.0).unwrap(),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    vol_points.insert(
        vp2,
        AutomationPoint {
            id: vp2,
            tick: Tick::new(PPQ * 4),
            value: FiniteF64::new(-1.5).unwrap(),
            curve: AutomationCurve::Step,
            extra_fields: BTreeMap::new(),
        },
    );
    project.automation_lanes.insert(
        vol_lane_id,
        AutomationLane {
            id: vol_lane_id,
            target: AutomationTarget::TrackGainDb { track_id: t1_id },
            enabled: true,
            points: vol_points,
            extra_fields: BTreeMap::new(),
        },
    );

    let pan_lane_id = project.id_allocator.allocate_automation_lane().unwrap();
    let pp1 = project.id_allocator.allocate_automation_point().unwrap();
    let pp2 = project.id_allocator.allocate_automation_point().unwrap();
    let mut pan_points = BTreeMap::new();
    pan_points.insert(
        pp1,
        AutomationPoint {
            id: pp1,
            tick: Tick::ZERO,
            value: FiniteF64::new(-0.75).unwrap(),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    pan_points.insert(
        pp2,
        AutomationPoint {
            id: pp2,
            tick: Tick::new(PPQ * 8),
            value: FiniteF64::new(0.75).unwrap(),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    project.automation_lanes.insert(
        pan_lane_id,
        AutomationLane {
            id: pan_lane_id,
            target: AutomationTarget::TrackPan { track_id: t1_id },
            enabled: true,
            points: pan_points,
            extra_fields: BTreeMap::new(),
        },
    );

    let mut arranger = ArrangerTrackDocument::new();
    arranger.sections.push(ArrangerSection {
        id: ArrangerSectionId::new(1),
        name: NonEmptyString::new("前奏").unwrap(),
        kind: ArrangerSectionKind::Intro,
        start_tick: Tick::ZERO,
        duration_ticks: TickDuration::new(PPQ * 16).unwrap(),
        color_index: 0,
        extra_fields: BTreeMap::new(),
    });
    arranger.sections.push(ArrangerSection {
        id: ArrangerSectionId::new(2),
        name: NonEmptyString::new("副歌爆发").unwrap(),
        kind: ArrangerSectionKind::Chorus,
        start_tick: Tick::new(PPQ * 16),
        duration_ticks: TickDuration::new(PPQ * 12).unwrap(),
        color_index: 3,
        extra_fields: BTreeMap::new(),
    });
    arranger.next_section_id = 3;
    store_arranger_track(&mut project, &arranger).unwrap();

    project
}

#[test]
fn dawproject_archive_roundtrip_preserves_full_project_fidelity() {
    let original = build_rich_project();
    let registry = test_registry();
    original.validate(&registry).unwrap();

    let exported =
        export_dawproject_archive(&original, &DawprojectExportOptions::default()).unwrap();
    assert_eq!(exported.report.direction, InterchangeDirection::Export);
    assert_eq!(exported.report.format, InterchangeFormat::DawprojectArchive);
    assert_eq!(exported.report.format_version, DAWPROJECT_FORMAT_VERSION);
    assert!(!exported.report.has_warnings());
    assert_eq!(exported.report.counts.folders, 2);
    assert_eq!(exported.report.counts.tracks, 3);
    assert_eq!(exported.report.counts.midi_clips, 1);
    assert_eq!(exported.report.counts.midi_notes, 3);
    assert_eq!(exported.report.counts.automation_lanes, 2);
    assert_eq!(exported.report.counts.automation_points, 4);
    assert_eq!(exported.report.counts.markers, 2);
    assert!(exported.report.summary_zh.contains("无损迁移"));

    let imported =
        import_dawproject_archive(&exported.archive_bytes, &DawprojectImportOptions::default())
            .unwrap();
    imported.project.validate(&registry).unwrap();
    assert_eq!(imported.report.direction, InterchangeDirection::Import);
    assert!(!imported.report.has_warnings());

    let p = &imported.project;
    assert_eq!(p.name, original.name);
    assert_eq!(p.timebase, original.timebase);
    assert_eq!(p.effective_tempo_map(), original.effective_tempo_map());
    assert_eq!(p.tracks.len(), 3);

    let orig_tracks: Vec<&Track> = original.tracks.values().collect();
    let imp_tracks: Vec<&Track> = p.tracks.values().collect();
    for (ot, it) in orig_tracks.iter().zip(imp_tracks.iter()) {
        assert_eq!(it.name, ot.name);
        assert_eq!(it.color_index, ot.color_index);
        assert_eq!(it.mute, ot.mute);
        assert_eq!(it.solo, ot.solo);
        assert!((it.gain_db.get() - ot.gain_db.get()).abs() < 1e-6);
        assert!((it.pan.get() - ot.pan.get()).abs() < 1e-6);
        assert_eq!(it.clips.len(), ot.clips.len());
        for (oc, ic) in ot.clips.values().zip(it.clips.values()) {
            assert_eq!(ic.name, oc.name);
            assert_eq!(ic.start, oc.start);
            assert_eq!(ic.duration, oc.duration);
            assert_eq!(ic.notes.len(), oc.notes.len());
            for (on, inote) in oc.notes.values().zip(ic.notes.values()) {
                assert_eq!(inote.start_offset, on.start_offset);
                assert_eq!(inote.duration, on.duration);
                assert_eq!(inote.pitch, on.pitch);
                assert_eq!(inote.velocity, on.velocity);
            }
        }
    }

    let orig_folders = load_project_folder_vca(&original).unwrap();
    let imp_folders = load_project_folder_vca(p).unwrap();
    assert_eq!(imp_folders.folders.len(), orig_folders.folders.len());
    let root_folder = imp_folders
        .folders
        .values()
        .find(|f| f.parent_folder_id.is_none())
        .unwrap();
    assert_eq!(root_folder.name.as_str(), "旋律总组");
    assert_eq!(root_folder.color_index, 2);
    let sub_folder = imp_folders
        .folders
        .values()
        .find(|f| f.parent_folder_id == Some(root_folder.id))
        .unwrap();
    assert_eq!(sub_folder.name.as_str(), "低音子组");
    assert_eq!(sub_folder.color_index, 7);

    assert_eq!(p.automation_lanes.len(), 2);
    let imp_arranger = load_arranger_track(p).unwrap();
    let orig_arranger = load_arranger_track(&original).unwrap();
    assert_eq!(imp_arranger.sections.len(), orig_arranger.sections.len());
    for (os, is) in orig_arranger
        .sections
        .iter()
        .zip(imp_arranger.sections.iter())
    {
        assert_eq!(is.name, os.name);
        assert_eq!(is.kind, os.kind);
        assert_eq!(is.start_tick, os.start_tick);
        assert_eq!(is.duration_ticks, os.duration_ticks);
        assert_eq!(is.color_index, os.color_index);
    }
}

#[test]
fn dawproject_xml_roundtrip_and_palette_exact_mapping() {
    for idx in 0..=11u8 {
        let hex = color_index_to_hex(idx);
        assert_eq!(hex_to_color_index(hex), Some(idx));
    }

    let original = build_rich_project();
    let exported = export_dawproject_xml(&original, &DawprojectExportOptions::default()).unwrap();
    let imported =
        import_dawproject_xml(&exported.project_xml, &DawprojectImportOptions::default()).unwrap();
    assert_eq!(imported.project.tracks.len(), original.tracks.len());
    assert_eq!(
        imported.project.effective_tempo_map(),
        original.effective_tempo_map()
    );
    assert_eq!(imported.report.counts.midi_notes, 3);
}

#[test]
fn external_daw_xml_with_linear_volume_and_devices_generates_chinese_degradation_report() {
    let xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<Project version="1.0" name="Bitwig Session">
  <Application name="Bitwig Studio" version="5.2"/>
  <Transport>
    <Tempo id="tempo" value="124.0" unit="bpm"/>
    <TimeSignature id="timesig" numerator="4" denominator="4"/>
  </Transport>
  <Structure>
    <Track id="t1" name="Synth Pad" color="#8B5CF6" contentType="notes">
      <Channel id="ch1" role="regular" audioChannels="2">
        <Mute value="false"/>
        <Solo value="true"/>
        <Volume id="v1" value="0.5" unit="linear"/>
        <Pan id="p1" value="0.75" unit="normalized"/>
        <Devices>
          <Vst3Plugin id="vst1" name="ThirdPartySynth"/>
        </Devices>
      </Channel>
    </Track>
    <Track id="master" name="Master" contentType="audio">
      <Channel id="mch" role="master" audioChannels="2"/>
    </Track>
  </Structure>
  <Arrangement id="arr">
    <Markers>
      <Marker time="0" name="Intro"/>
      <Marker time="16" name="Drop"/>
    </Markers>
    <Lanes timeUnit="beats">
      <Lanes track="t1">
        <Clips>
          <Clip time="0" duration="4" name="Chord">
            <Notes>
              <Note time="0" duration="2" key="60" vel="0.8"/>
            </Notes>
          </Clip>
        </Clips>
        <Points target="v1" unit="linear">
          <RealPoint time="0" value="0.5" interpolation="linear"/>
          <RealPoint time="4" value="1.0" interpolation="hold"/>
        </Points>
        <Points target="unknown-param" unit="normalized">
          <RealPoint time="0" value="0.5" interpolation="linear"/>
        </Points>
      </Lanes>
    </Lanes>
  </Arrangement>
</Project>"##;

    let imported = import_dawproject_xml(xml, &DawprojectImportOptions::default()).unwrap();
    let registry = test_registry();
    imported.project.validate(&registry).unwrap();

    assert_eq!(imported.project.name.as_str(), "Bitwig Session");
    assert_eq!(imported.project.tracks.len(), 1);
    let track = imported.project.tracks.values().next().unwrap();
    assert_eq!(track.name.as_str(), "Synth Pad");
    assert!(track.solo);
    assert!(!track.mute);
    assert!((track.gain_db.get() - (20.0 * 0.5_f64.log10())).abs() < 1e-6);
    assert!((track.pan.get() - 0.5).abs() < 1e-6);

    assert!(imported.report.has_warnings());
    assert!(imported.report.diagnostics.iter().any(|d| {
        d.code == "import.devices_skipped" && d.severity == InterchangeSeverity::Warning
    }));
    assert!(imported.report.diagnostics.iter().any(|d| {
        d.code == "import.unknown_automation_target" && d.severity == InterchangeSeverity::Warning
    }));
    assert!(imported.report.summary_zh.contains("Bitwig Session"));
    assert!(imported.report.summary_zh.contains("兼容性提示"));
}

#[test]
fn rejects_xml_entity_and_doctype_injection() {
    let xxe_entity = r#"<?xml version="1.0"?>
<!DOCTYPE foo [ <!ENTITY xxe SYSTEM "file:///etc/passwd"> ]>
<Project version="1.0"><Transport><Tempo value="&xxe;"/></Transport></Project>"#;
    let err = import_dawproject_xml(xxe_entity, &DawprojectImportOptions::default()).unwrap_err();
    assert_eq!(err, InterchangeError::XmlEntityForbidden);

    let lowercase_entity = r#"<!entity x "boom"><Project version="1.0"/>"#;
    let err2 =
        import_dawproject_xml(lowercase_entity, &DawprojectImportOptions::default()).unwrap_err();
    assert_eq!(err2, InterchangeError::XmlEntityForbidden);

    let custom_entity_ref = r#"<Project version="1.0" name="&secret;"/>"#;
    let err3 =
        import_dawproject_xml(custom_entity_ref, &DawprojectImportOptions::default()).unwrap_err();
    assert_eq!(err3, InterchangeError::XmlEntityForbidden);
}

#[test]
fn rejects_xml_depth_and_node_and_size_limits() {
    let mut deep_xml = String::from("<Project version=\"1.0\"><Structure>");
    for i in 0..80 {
        deep_xml.push_str(&format!("<Track id=\"t{i}\" contentType=\"tracks\">"));
    }
    for _ in 0..80 {
        deep_xml.push_str("</Track>");
    }
    deep_xml.push_str("</Structure></Project>");

    let err = import_dawproject_xml(&deep_xml, &DawprojectImportOptions::default()).unwrap_err();
    assert!(matches!(
        err,
        InterchangeError::XmlDepthLimitExceeded { .. }
    ));

    let small_node_opts = DawprojectImportOptions {
        limits: SecurityLimits {
            max_xml_nodes: 3,
            ..SecurityLimits::default()
        },
        ..DawprojectImportOptions::default()
    };
    let simple = "<Project version=\"1.0\"><Transport><Tempo value=\"120\"/><TimeSignature numerator=\"4\" denominator=\"4\"/></Transport></Project>";
    let err_nodes = import_dawproject_xml(simple, &small_node_opts).unwrap_err();
    assert!(matches!(
        err_nodes,
        InterchangeError::XmlNodeLimitExceeded { .. }
    ));

    let small_size_opts = DawprojectImportOptions {
        limits: SecurityLimits {
            max_entry_bytes: 32,
            ..SecurityLimits::default()
        },
        ..DawprojectImportOptions::default()
    };
    let err_size = import_dawproject_xml(simple, &small_size_opts).unwrap_err();
    assert!(matches!(err_size, InterchangeError::EntryTooLarge { .. }));
}

#[test]
fn rejects_path_traversal_and_malicious_archives() {
    for bad_path in [
        "../project.xml",
        "foo/../../etc/passwd",
        "/etc/passwd",
        "\\windows\\system32\\cmd.exe",
        "C:/project.xml",
        "project.xml\0.txt",
        "./project.xml",
        "",
        "dir/",
    ] {
        let err = validate_archive_entry_path(bad_path).unwrap_err();
        assert!(
            matches!(err, InterchangeError::UnsafeArchivePath { .. }),
            "expected unsafe path error for {bad_path:?}"
        );
    }

    let valid_xml = br#"<Project version="1.0"/>"#;
    let malicious_zip = build_raw_test_zip("../project.xml", valid_xml, 0, valid_xml.len() as u32);
    let err =
        import_dawproject_archive(&malicious_zip, &DawprojectImportOptions::default()).unwrap_err();
    assert!(matches!(err, InterchangeError::UnsafeArchivePath { .. }));

    let zip_bomb_header = build_raw_test_zip(
        DAWPROJECT_PROJECT_ENTRY,
        valid_xml,
        0,
        (DEFAULT_TEST_BOMB_SIZE) as u32,
    );
    let err_bomb = import_dawproject_archive(&zip_bomb_header, &DawprojectImportOptions::default())
        .unwrap_err();
    assert!(matches!(err_bomb, InterchangeError::EntryTooLarge { .. }));

    let deflated_zip = build_raw_test_zip(
        DAWPROJECT_PROJECT_ENTRY,
        valid_xml,
        8,
        valid_xml.len() as u32,
    );
    let err_method =
        import_dawproject_archive(&deflated_zip, &DawprojectImportOptions::default()).unwrap_err();
    assert!(matches!(
        err_method,
        InterchangeError::UnsupportedCompressionMethod { method: 8, .. }
    ));

    let mut tampered = build_dawproject_zip(&[(DAWPROJECT_PROJECT_ENTRY, valid_xml)]).unwrap();
    let payload_offset = 30 + DAWPROJECT_PROJECT_ENTRY.len();
    tampered[payload_offset] ^= 0xFF;
    let err_crc =
        import_dawproject_archive(&tampered, &DawprojectImportOptions::default()).unwrap_err();
    assert!(matches!(
        err_crc,
        InterchangeError::ArchiveCrcMismatch { .. }
    ));

    let missing_project =
        build_dawproject_zip(&[(DAWPROJECT_METADATA_ENTRY, b"<MetaData/>")]).unwrap();
    let err_missing =
        import_dawproject_archive(&missing_project, &DawprojectImportOptions::default())
            .unwrap_err();
    assert_eq!(err_missing, InterchangeError::MissingProjectXml);

    let err_truncated =
        import_dawproject_archive(b"not a zip", &DawprojectImportOptions::default()).unwrap_err();
    assert!(matches!(
        err_truncated,
        InterchangeError::InvalidArchiveFormat { .. }
    ));
}

#[test]
fn rejects_unsupported_version_and_malformed_xml_without_panicking() {
    let err_ver = import_dawproject_xml(
        "<Project version=\"2.0\"/>",
        &DawprojectImportOptions::default(),
    )
    .unwrap_err();
    assert!(matches!(
        err_ver,
        InterchangeError::UnsupportedFormatVersion { .. }
    ));

    for bad_xml in [
        "",
        "<Project version=\"1.0\">",
        "<Project version=\"1.0\"></Other>",
        "<WrongRoot version=\"1.0\"/>",
        "<Project version=\"1.0\" attr=unquoted/>",
        "<Project version=\"1.0\"><!-- unclosed",
    ] {
        let res = import_dawproject_xml(bad_xml, &DawprojectImportOptions::default());
        assert!(res.is_err(), "expected error for {bad_xml:?}");
    }
}

const DEFAULT_TEST_BOMB_SIZE: usize = 64 * 1024 * 1024;

fn build_raw_test_zip(
    entry_name: &str,
    data: &[u8],
    method: u16,
    claimed_uncompressed: u32,
) -> Vec<u8> {
    let mut out = Vec::new();
    let name_bytes = entry_name.as_bytes();
    let name_len = name_bytes.len() as u16;
    let comp_len = data.len() as u32;
    let crc = crc32_ieee(data);

    out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&(1u16 << 11).to_le_bytes());
    out.extend_from_slice(&method.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&comp_len.to_le_bytes());
    out.extend_from_slice(&claimed_uncompressed.to_le_bytes());
    out.extend_from_slice(&name_len.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(name_bytes);
    out.extend_from_slice(data);

    let cd_offset = out.len() as u32;
    let mut cd = Vec::new();
    cd.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
    cd.extend_from_slice(&20u16.to_le_bytes());
    cd.extend_from_slice(&20u16.to_le_bytes());
    cd.extend_from_slice(&(1u16 << 11).to_le_bytes());
    cd.extend_from_slice(&method.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&crc.to_le_bytes());
    cd.extend_from_slice(&comp_len.to_le_bytes());
    cd.extend_from_slice(&claimed_uncompressed.to_le_bytes());
    cd.extend_from_slice(&name_len.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(name_bytes);

    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
