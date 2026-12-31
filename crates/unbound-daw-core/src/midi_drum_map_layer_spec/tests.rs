use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::*;

#[test]
fn all_presets_are_valid_and_have_complete_coverage() {
    let presets = DrumMapPresetId::all();
    assert_eq!(presets.len(), 8);
    let mut codes = BTreeSet::new();
    for preset in presets {
        let map = preset.build_map();
        assert!(map.validate().is_ok());
        assert_eq!(DrumMapPresetId::from_code(&map.code), Some(preset));
        assert!(build_preset_map(&map.code).is_ok());
        assert!(!map.name_zh.is_empty());
        assert!(codes.insert(map.code.clone()));

        let coverage = map.coverage_report();
        assert_eq!(coverage.piece_count, map.pieces.len());
        assert_eq!(coverage.fully_covered_pieces, map.pieces.len());
        assert!(coverage.total_layer_count >= coverage.piece_count);
        assert!(coverage.max_layers_on_single_piece >= 2);
    }
    assert!(matches!(
        build_preset_map("unknown_kit"),
        Err(DrumMapLayerError::PresetNotFound { .. })
    ));
}

#[test]
fn velocity_curves_respect_bounds_and_monotonicity() {
    assert_eq!(VelocityCurveMode::Linear.apply(1, 100), 1);
    assert_eq!(VelocityCurveMode::Linear.apply(64, 100), 64);
    assert_eq!(VelocityCurveMode::Linear.apply(127, 100), 127);
    assert_eq!(VelocityCurveMode::Fixed.apply(20, 96), 96);
    assert_eq!(VelocityCurveMode::Fixed.apply(127, 96), 96);

    assert!(VelocityCurveMode::Soft.apply(64, 100) > VelocityCurveMode::Linear.apply(64, 100));
    assert!(VelocityCurveMode::Hard.apply(64, 100) < VelocityCurveMode::Linear.apply(64, 100));
    assert!(
        VelocityCurveMode::Logarithmic.apply(40, 100)
            > VelocityCurveMode::Exponential.apply(40, 100)
    );

    for mode in [
        VelocityCurveMode::Linear,
        VelocityCurveMode::Soft,
        VelocityCurveMode::Hard,
        VelocityCurveMode::Logarithmic,
        VelocityCurveMode::Exponential,
    ] {
        let mut prev = 1_u8;
        for v in 1..=127_u8 {
            let out = mode.apply(v, 100);
            assert!((1..=127).contains(&out));
            assert!(out >= prev);
            prev = out;
        }
    }
}

#[test]
fn hard_split_detects_gaps_and_overlaps() {
    let mut map = DrumMapPresetId::GeneralMidiAcoustic.build_map();
    let Some(kick) = map.pieces.get_mut(&36) else {
        return;
    };
    kick.layers[0].max_velocity = 40;
    let (gaps, overlaps) = find_velocity_gaps_and_overlaps(kick);
    assert!(!gaps.is_empty());
    assert!(overlaps.is_empty());
    assert!(matches!(
        kick.validate(),
        Err(DrumMapLayerError::VelocityGap { velocity: 41, .. })
    ));

    kick.layers[0].max_velocity = 60;
    let (gaps2, overlaps2) = find_velocity_gaps_and_overlaps(kick);
    assert!(gaps2.is_empty());
    assert!(!overlaps2.is_empty());
    assert!(matches!(
        kick.validate(),
        Err(DrumMapLayerError::VelocityOverlap { velocity: 49, .. })
    ));
}

#[test]
fn crossfade_and_stacked_weights_sum_to_thousand() {
    let rock = DrumMapPresetId::StudioRockTight.build_map();
    let events = vec![
        DrumTriggerInput {
            event_id: 1,
            start_tick: 0,
            input_note: 36,
            velocity: 68,
            channel: 9,
        },
        DrumTriggerInput {
            event_id: 2,
            start_tick: 240,
            input_note: 38,
            velocity: 92,
            channel: 9,
        },
    ];
    let res = resolve_drum_events(&events, &rock, 777, true);
    assert!(res.is_ok());
    let Ok((hits, report)) = res else {
        return;
    };
    assert_eq!(hits.len(), 2);
    assert_eq!(report.crossfade_hit_count, 2);
    for hit in &hits {
        let sum: u16 = hit.layer_hits.iter().map(|lh| lh.weight_permille).sum();
        assert_eq!(sum, 1000);
        assert!(hit.layer_hits.len() >= 2);
    }

    let trap = DrumMapPresetId::TrapSubKit.build_map();
    let trap_events = vec![DrumTriggerInput {
        event_id: 10,
        start_tick: 0,
        input_note: 36,
        velocity: 110,
        channel: 9,
    }];
    let Ok((trap_hits, _)) = resolve_drum_events(&trap_events, &trap, 111, true) else {
        return;
    };
    let sum: u16 = trap_hits[0]
        .layer_hits
        .iter()
        .map(|lh| lh.weight_permille)
        .sum();
    assert_eq!(sum, 1000);
    assert_eq!(trap_hits[0].layer_hits.len(), 2);
}

#[test]
fn choke_groups_and_round_robin_behave_deterministically() {
    let gm = DrumMapPresetId::GeneralMidiAcoustic.build_map();
    let events = vec![
        DrumTriggerInput {
            event_id: 101,
            start_tick: 0,
            input_note: 46,
            velocity: 100,
            channel: 9,
        },
        DrumTriggerInput {
            event_id: 102,
            start_tick: 240,
            input_note: 42,
            velocity: 90,
            channel: 9,
        },
        DrumTriggerInput {
            event_id: 103,
            start_tick: 480,
            input_note: 42,
            velocity: 92,
            channel: 9,
        },
        DrumTriggerInput {
            event_id: 104,
            start_tick: 720,
            input_note: 42,
            velocity: 94,
            channel: 9,
        },
        DrumTriggerInput {
            event_id: 105,
            start_tick: 960,
            input_note: 42,
            velocity: 96,
            channel: 9,
        },
        DrumTriggerInput {
            event_id: 106,
            start_tick: 1200,
            input_note: 42,
            velocity: 98,
            channel: 9,
        },
    ];
    let res_a = resolve_drum_events(&events, &gm, 2026, true);
    let res_b = resolve_drum_events(&events, &gm, 2026, true);
    assert_eq!(res_a, res_b);
    let Ok((hits, report)) = res_a else {
        return;
    };
    assert_eq!(hits[0].choked_event_ids, Vec::<u64>::new());
    assert_eq!(hits[1].choked_event_ids, vec![101]);
    assert_eq!(report.choke_trigger_count, 5);
    assert_eq!(hits[1].layer_hits[0].round_robin_index, 0);
    assert_eq!(hits[2].layer_hits[0].round_robin_index, 1);
    assert_eq!(hits[3].layer_hits[0].round_robin_index, 2);
    assert_eq!(hits[4].layer_hits[0].round_robin_index, 3);
    assert_eq!(hits[5].layer_hits[0].round_robin_index, 0);
}

#[test]
fn mute_solo_and_unmapped_note_handling() {
    let mut gm = DrumMapPresetId::GeneralMidiAcoustic.build_map();
    if let Some(snare) = gm.pieces.get_mut(&38) {
        snare.solo = true;
    }
    let events = vec![
        DrumTriggerInput {
            event_id: 1,
            start_tick: 0,
            input_note: 36,
            velocity: 100,
            channel: 9,
        },
        DrumTriggerInput {
            event_id: 2,
            start_tick: 480,
            input_note: 38,
            velocity: 100,
            channel: 9,
        },
        DrumTriggerInput {
            event_id: 3,
            start_tick: 960,
            input_note: 99,
            velocity: 80,
            channel: 9,
        },
    ];
    assert!(matches!(
        resolve_drum_events(&events, &gm, 1, true),
        Err(DrumMapLayerError::UnmappedNote { note: 99 })
    ));
    let Ok((hits, report)) = resolve_drum_events(&events, &gm, 1, false) else {
        return;
    };
    assert_eq!(report.unmapped_count, 1);
    assert_eq!(report.muted_count, 1);
    assert!(hits[0].is_muted);
    assert!(!hits[1].is_muted);
    assert_eq!(remap_note_table(&gm).get(&36), Some(&36));
}

#[test]
fn errors_are_all_simplified_chinese() {
    let errors = [
        DrumMapLayerError::InvalidNotePitch { pitch: 200 },
        DrumMapLayerError::InvalidVelocity { velocity: 0 },
        DrumMapLayerError::InvalidVelocityRange { min: 80, max: 40 },
        DrumMapLayerError::InvalidChannel { channel: 16 },
        DrumMapLayerError::InvalidGainPermille {
            actual: 3000,
            max: 2000,
        },
        DrumMapLayerError::InvalidPanPermille {
            actual: 1500,
            min: -1000,
            max: 1000,
        },
        DrumMapLayerError::InvalidTranspose {
            semitones: 30,
            limit: 24,
        },
        DrumMapLayerError::InvalidRoundRobinCount { actual: 0, max: 16 },
        DrumMapLayerError::InvalidCrossfadeWidth {
            actual: 40,
            max: 32,
        },
        DrumMapLayerError::InvalidChokeGroup {
            group_id: 0,
            max: 16,
        },
        DrumMapLayerError::EmptyLayerList {
            piece_code: "kick".to_owned(),
        },
        DrumMapLayerError::TooManyLayers {
            piece_code: "kick".to_owned(),
            actual: 20,
            max: 16,
        },
        DrumMapLayerError::TooManyPieces {
            actual: 130,
            max: 128,
        },
        DrumMapLayerError::EmptyPieceCode,
        DrumMapLayerError::EmptyPieceName,
        DrumMapLayerError::EmptySampleKey,
        DrumMapLayerError::DuplicateInputNote { note: 36 },
        DrumMapLayerError::DuplicatePieceCode {
            piece_code: "kick".to_owned(),
        },
        DrumMapLayerError::DuplicateLayerId { layer_id: 1 },
        DrumMapLayerError::VelocityGap {
            piece_code: "kick".to_owned(),
            velocity: 50,
        },
        DrumMapLayerError::VelocityOverlap {
            piece_code: "kick".to_owned(),
            velocity: 50,
        },
        DrumMapLayerError::EmptyEventList,
        DrumMapLayerError::UnmappedNote { note: 99 },
        DrumMapLayerError::PresetNotFound {
            code: "missing".to_owned(),
        },
        DrumMapLayerError::MapKeyMismatch {
            key_note: 36,
            piece_note: 38,
        },
        DrumMapLayerError::EmptyMapCode,
        DrumMapLayerError::EmptyMapName,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn source_hygiene_redline_guard() {
    let base = Path::new(file!()).parent();
    assert!(base.is_some());
    let Some(dir) = base else { return };
    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let pub_c = concat!("pub ", "const");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_tr = concat!("trans", "mute");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");
    let macro_ur = concat!("unreach", "able!");

    for name in ["mod.rs", "tests.rs"] {
        let path = dir.join(name);
        let Ok(content) = fs::read_to_string(&path) else {
            return;
        };
        assert!(!content.contains(slash_slash));
        assert!(!content.contains(slash_star));
        assert!(!content.contains(star_slash));
        assert!(!content.contains(pub_c));
        assert!(!content.contains(kw_u));
        assert!(!content.contains(kw_e));
        assert!(!content.contains(kw_tr));
        assert!(!content.contains(kw_hm));
        assert!(!content.contains(kw_hs));
        assert!(!content.contains(call_uw));
        assert!(!content.contains(call_ex));
        assert!(!content.contains(macro_p));
        assert!(!content.contains(macro_t));
        assert!(!content.contains(macro_ui));
        assert!(!content.contains(macro_ur));
    }
}
