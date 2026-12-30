use std::collections::BTreeMap;

use super::{
    CueSheetDocument, CueSheetEntry, CueTimecode, CueUsageKind, FilmSolverError,
    HitPointImportance, HitPointMarker, MeterSignature, RightsShare, TempoConformRequest,
    export_cmx3600_edl, export_cue_sheet_csv, export_cue_sheet_markdown, solve_tempo_conform,
    validate_and_sort_hitpoints,
};

fn build_synthetic_hitpoints(
    bpm: f64,
    meter: MeterSignature,
    anchor_seconds: f64,
    frame_rate: f64,
    beat_offsets: &[(f64, HitPointImportance, bool, f64)],
) -> Vec<HitPointMarker> {
    let beat_sec = (60.0 / bpm) * meter.beat_unit_quarters();
    let mut out = Vec::with_capacity(beat_offsets.len());
    for (idx, &(beats, importance, force_downbeat, jitter_ms)) in beat_offsets.iter().enumerate() {
        let time_seconds = anchor_seconds + beats * beat_sec + (jitter_ms / 1000.0);
        let marker = HitPointMarker::from_seconds(
            format!("hp_{idx:02}"),
            format!("Cut {idx}"),
            time_seconds,
            frame_rate,
            importance,
            force_downbeat,
            "",
        );
        assert!(marker.is_ok());
        if let Ok(m) = marker {
            out.push(m);
        }
    }
    out
}

#[test]
fn tempo_conform_recovers_120_bpm_4_4_within_tolerance() {
    let meter = MeterSignature {
        numerator: 4,
        denominator: 4,
    };
    let hitpoints = build_synthetic_hitpoints(
        120.0,
        meter,
        0.0,
        24.0,
        &[
            (0.0, HitPointImportance::Critical, true, 0.0),
            (4.0, HitPointImportance::Critical, true, 4.0),
            (7.0, HitPointImportance::Major, false, -5.0),
            (12.0, HitPointImportance::Critical, true, 3.0),
            (18.0, HitPointImportance::Minor, false, -4.0),
            (24.0, HitPointImportance::Critical, true, 2.0),
        ],
    );

    let req = TempoConformRequest {
        hitpoints,
        frame_rate: 24.0,
        anchor_seconds: 0.0,
        bpm_min: 80.0,
        bpm_max: 160.0,
        bpm_step: 0.5,
        candidate_meters: vec![
            MeterSignature {
                numerator: 4,
                denominator: 4,
            },
            MeterSignature {
                numerator: 3,
                denominator: 4,
            },
        ],
        downbeat_weight: 2.0,
        smoothness_weight: 0.05,
        reference_bpm: Some(118.0),
        hit_tolerance_ms: 15.0,
        top_k: 5,
    };

    let result = solve_tempo_conform(&req);
    assert!(result.is_ok());
    let Ok(candidates) = result else { return };
    assert!(!candidates.is_empty());
    assert!(candidates.len() <= 5);

    let top = &candidates[0];
    assert_eq!(top.rank, 1);
    assert_eq!(top.meter, meter);
    assert!(
        (top.bpm - 120.0).abs() <= 0.1,
        "expected ~120.0 BPM, got {}",
        top.bpm
    );
    assert!(
        top.max_error_ms <= 15.0,
        "expected max error <= 15 ms, got {}",
        top.max_error_ms
    );
    assert_eq!(top.downbeat_hits, 4);
    assert_eq!(top.beat_hits, 6);
}

#[test]
fn tempo_conform_recovers_96_bpm_3_4_and_132_bpm_4_4() {
    let meter_3_4 = MeterSignature {
        numerator: 3,
        denominator: 4,
    };
    let hp_96 = build_synthetic_hitpoints(
        96.0,
        meter_3_4,
        10.0,
        25.0,
        &[
            (0.0, HitPointImportance::Critical, true, 0.0),
            (3.0, HitPointImportance::Critical, true, -4.0),
            (6.0, HitPointImportance::Critical, true, 5.0),
            (11.0, HitPointImportance::Major, false, 3.0),
            (15.0, HitPointImportance::Critical, true, -2.0),
        ],
    );

    let req_96 = TempoConformRequest {
        hitpoints: hp_96,
        frame_rate: 25.0,
        anchor_seconds: 10.0,
        bpm_min: 70.0,
        bpm_max: 140.0,
        bpm_step: 0.25,
        candidate_meters: vec![
            MeterSignature {
                numerator: 4,
                denominator: 4,
            },
            meter_3_4,
        ],
        downbeat_weight: 2.5,
        smoothness_weight: 0.0,
        reference_bpm: None,
        hit_tolerance_ms: 15.0,
        top_k: 5,
    };

    let res_96 = solve_tempo_conform(&req_96);
    assert!(res_96.is_ok());
    if let Ok(cands) = res_96 {
        let top = &cands[0];
        assert_eq!(top.meter, meter_3_4);
        assert!((top.bpm - 96.0).abs() <= 0.1, "got {}", top.bpm);
        assert!(top.max_error_ms <= 15.0, "got {}", top.max_error_ms);
    }

    let meter_4_4 = MeterSignature {
        numerator: 4,
        denominator: 4,
    };
    let hp_132 = build_synthetic_hitpoints(
        132.0,
        meter_4_4,
        3600.0,
        29.97,
        &[
            (0.0, HitPointImportance::Critical, true, 0.0),
            (4.0, HitPointImportance::Critical, true, 3.0),
            (8.0, HitPointImportance::Critical, true, -3.0),
            (14.0, HitPointImportance::Major, false, 4.0),
            (20.0, HitPointImportance::Critical, true, -2.0),
            (28.0, HitPointImportance::Critical, true, 1.0),
        ],
    );

    let req_132 = TempoConformRequest {
        hitpoints: hp_132,
        frame_rate: 29.97,
        anchor_seconds: 3600.0,
        bpm_min: 90.0,
        bpm_max: 170.0,
        bpm_step: 0.25,
        candidate_meters: vec![meter_4_4, meter_3_4],
        downbeat_weight: 2.0,
        smoothness_weight: 0.02,
        reference_bpm: Some(130.0),
        hit_tolerance_ms: 15.0,
        top_k: 5,
    };

    let res_132 = solve_tempo_conform(&req_132);
    assert!(res_132.is_ok());
    if let Ok(cands) = res_132 {
        let top = &cands[0];
        assert_eq!(top.meter, meter_4_4);
        assert!((top.bpm - 132.0).abs() <= 0.1, "got {}", top.bpm);
        assert!(top.max_error_ms <= 15.0, "got {}", top.max_error_ms);
    }
}

#[test]
fn tempo_conform_is_deterministic_across_runs_and_input_permutations() {
    let meter = MeterSignature {
        numerator: 4,
        denominator: 4,
    };
    let hitpoints = build_synthetic_hitpoints(
        108.5,
        meter,
        0.0,
        24.0,
        &[
            (0.0, HitPointImportance::Critical, true, 0.0),
            (4.0, HitPointImportance::Critical, true, 2.0),
            (9.0, HitPointImportance::Major, false, -3.0),
            (16.0, HitPointImportance::Critical, true, 1.0),
        ],
    );

    let mut reversed = hitpoints.clone();
    reversed.reverse();

    let req_a = TempoConformRequest {
        hitpoints,
        frame_rate: 24.0,
        anchor_seconds: 0.0,
        bpm_min: 80.0,
        bpm_max: 140.0,
        bpm_step: 0.5,
        candidate_meters: vec![
            meter,
            MeterSignature {
                numerator: 3,
                denominator: 4,
            },
        ],
        downbeat_weight: 2.0,
        smoothness_weight: 0.0,
        reference_bpm: None,
        hit_tolerance_ms: 15.0,
        top_k: 5,
    };

    let mut req_b = req_a.clone();
    req_b.hitpoints = reversed;
    req_b.candidate_meters.reverse();

    let res_a = solve_tempo_conform(&req_a);
    let res_b = solve_tempo_conform(&req_b);
    assert_eq!(res_a, res_b);
    if let Ok(cands) = res_a {
        assert!((cands[0].bpm - 108.5).abs() <= 0.1, "got {}", cands[0].bpm);
        for (idx, c) in cands.iter().enumerate() {
            assert_eq!(c.rank, idx + 1);
        }
    }
}

#[test]
fn hitpoint_and_request_validation_rejects_invalid_inputs() {
    assert_eq!(
        validate_and_sort_hitpoints(&[]),
        Err(FilmSolverError::EmptyHitPointSet)
    );

    let dup = vec![
        HitPointMarker {
            id: "a".to_owned(),
            title: "One".to_owned(),
            time_seconds: 1.0,
            frame_index: 24,
            importance: HitPointImportance::Major,
            weight_override: None,
            force_downbeat: false,
            locked: true,
            notes: String::new(),
        },
        HitPointMarker {
            id: "a".to_owned(),
            title: "Two".to_owned(),
            time_seconds: 2.0,
            frame_index: 48,
            importance: HitPointImportance::Minor,
            weight_override: None,
            force_downbeat: false,
            locked: true,
            notes: String::new(),
        },
    ];
    assert_eq!(
        validate_and_sort_hitpoints(&dup),
        Err(FilmSolverError::DuplicateHitPointId("a".to_owned()))
    );

    let bad_req = TempoConformRequest {
        hitpoints: vec![],
        frame_rate: 24.0,
        anchor_seconds: 0.0,
        bpm_min: 140.0,
        bpm_max: 100.0,
        bpm_step: 0.5,
        candidate_meters: vec![MeterSignature {
            numerator: 4,
            denominator: 4,
        }],
        downbeat_weight: 1.0,
        smoothness_weight: 0.0,
        reference_bpm: None,
        hit_tolerance_ms: 15.0,
        top_k: 3,
    };
    assert!(matches!(
        solve_tempo_conform(&bad_req),
        Err(FilmSolverError::InvalidBpmRange { .. })
    ));

    assert!(MeterSignature::new(0, 4).is_err());
    assert!(MeterSignature::new(4, 3).is_err());
}

#[test]
fn drop_frame_timecode_handles_minute_and_ten_minute_boundaries() {
    let f_59_29 = CueTimecode {
        hours: 0,
        minutes: 0,
        seconds: 59,
        frames: 29,
        drop_frame: true,
    }
    .to_frame_index(29.97);
    assert_eq!(f_59_29, 1799);

    let next_tc = CueTimecode::from_frame_index(1800, 29.97, true);
    assert_eq!(next_tc.format_smpte(), "00:01:00;02");
    assert_eq!(next_tc.to_frame_index(29.97), 1800);

    let ten_min_tc = CueTimecode::from_frame_index(17_982, 29.97, true);
    assert_eq!(ten_min_tc.format_smpte(), "00:10:00;00");
    assert_eq!(ten_min_tc.to_frame_index(29.97), 17_982);
}

fn sample_cue_sheet_document() -> CueSheetDocument {
    let mut metadata = BTreeMap::new();
    metadata.insert("Director".to_owned(), "Zhang Wei".to_owned());
    metadata.insert("Studio".to_owned(), "Unbound Pictures".to_owned());

    CueSheetDocument {
        production_title: "Midnight Horizon: Reel 1".to_owned(),
        episode_or_reel: "R1".to_owned(),
        frame_rate: 24.0,
        drop_frame: false,
        entries: vec![
            CueSheetEntry {
                cue_number: "1M2".to_owned(),
                title: "Chase, \"Alley\" | Rain\nCut".to_owned(),
                start_frame: 2400,
                end_frame: 4800,
                bpm: 132.0,
                meter: MeterSignature {
                    numerator: 4,
                    denominator: 4,
                },
                usage: CueUsageKind::BackgroundInstrumental,
                composer: "Lin, Hao".to_owned(),
                publisher: "Starlight Music".to_owned(),
                rights_owner: "Unbound Publishing".to_owned(),
                rights_shares: vec![
                    RightsShare {
                        name: "Lin, Hao".to_owned(),
                        role: "Composer".to_owned(),
                        pro_affiliation: "MCSC".to_owned(),
                        share_percent: 50,
                    },
                    RightsShare {
                        name: "Unbound Publishing".to_owned(),
                        role: "Publisher".to_owned(),
                        pro_affiliation: "MCSC".to_owned(),
                        share_percent: 50,
                    },
                ],
                reel_name: "REEL_01A".to_owned(),
                notes: "Sync hit, \"door slam\"\nfade out".to_owned(),
            },
            CueSheetEntry {
                cue_number: "1M1".to_owned(),
                title: "Main Title".to_owned(),
                start_frame: 240,
                end_frame: 1440,
                bpm: 96.0,
                meter: MeterSignature {
                    numerator: 3,
                    denominator: 4,
                },
                usage: CueUsageKind::MainTitle,
                composer: "Lin Hao".to_owned(),
                publisher: "Starlight Music".to_owned(),
                rights_owner: "Unbound Publishing".to_owned(),
                rights_shares: vec![],
                reel_name: "AX".to_owned(),
                notes: String::new(),
            },
        ],
        metadata,
    }
}

#[test]
fn exporters_produce_deterministic_escaped_edl_csv_and_markdown() {
    let doc = sample_cue_sheet_document();
    assert!(doc.validate().is_ok());

    let edl_1 = export_cmx3600_edl(&doc);
    let edl_2 = export_cmx3600_edl(&doc);
    assert!(edl_1.is_ok());
    assert_eq!(edl_1, edl_2);
    if let Ok(edl) = edl_1 {
        assert!(edl.starts_with("TITLE: Midnight Horizon: Reel 1\nFCM: NON-DROP FRAME\n"));
        assert!(edl.contains(
            "001  AX       AA    C        00:00:00:00 00:00:50:00 00:00:10:00 00:01:00:00"
        ));
        assert!(edl.contains("* FROM CLIP NAME: 1M1 - Main Title"));
        assert!(edl.contains(
            "002  REEL_01A AA    C        00:00:00:00 00:01:40:00 00:01:40:00 00:03:20:00"
        ));
        assert!(edl.contains("* FROM CLIP NAME: 1M2 - Chase, \"Alley\" | Rain Cut"));
        assert!(edl.contains("USAGE=MT BPM=96.00 METER=3/4"));
        assert!(edl.contains("USAGE=BI BPM=132.00 METER=4/4"));
    }

    let csv_1 = export_cue_sheet_csv(&doc);
    let csv_2 = export_cue_sheet_csv(&doc);
    assert!(csv_1.is_ok());
    assert_eq!(csv_1, csv_2);
    if let Ok(csv) = csv_1 {
        assert!(csv.starts_with("cue_number,title,start_tc,end_tc,duration_tc,"));
        assert!(csv.contains("\"Chase, \"\"Alley\"\" | Rain\nCut\""));
        assert!(csv.contains("\"Lin, Hao\""));
        assert!(csv.contains("\"Sync hit, \"\"door slam\"\"\nfade out\""));
    }

    let md_1 = export_cue_sheet_markdown(&doc);
    let md_2 = export_cue_sheet_markdown(&doc);
    assert!(md_1.is_ok());
    assert_eq!(md_1, md_2);
    if let Ok(md) = md_1 {
        assert!(md.contains("# Midnight Horizon: Reel 1"));
        assert!(md.contains("- Director: Zhang Wei"));
        assert!(md.contains("- Studio: Unbound Pictures"));
        assert!(md.contains("Chase, \"Alley\" \\| Rain Cut"));
    }
}

#[test]
fn exporters_handle_empty_cue_sheet_and_validation_errors() {
    let empty_doc = CueSheetDocument {
        production_title: "Empty Reel".to_owned(),
        episode_or_reel: "R0".to_owned(),
        frame_rate: 29.97,
        drop_frame: true,
        entries: vec![],
        metadata: BTreeMap::new(),
    };

    let edl = export_cmx3600_edl(&empty_doc);
    assert_eq!(edl, Ok("TITLE: Empty Reel\nFCM: DROP FRAME\n".to_owned()));

    let csv = export_cue_sheet_csv(&empty_doc);
    assert!(csv.is_ok());
    if let Ok(text) = csv {
        assert_eq!(text.lines().count(), 1);
    }

    let md = export_cue_sheet_markdown(&empty_doc);
    assert!(md.is_ok());
    if let Ok(text) = md {
        assert!(text.contains("(No cues)"));
        assert!(text.contains("(DF)"));
    }

    let mut invalid_doc = sample_cue_sheet_document();
    invalid_doc.entries[0].rights_shares[0].share_percent = 30;
    assert_eq!(
        invalid_doc.validate(),
        Err(FilmSolverError::InvalidRightsShareTotal {
            cue_number: "1M2".to_owned(),
            total_percent: 80,
        })
    );
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("film_hitpoint_solver");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 7);
}
