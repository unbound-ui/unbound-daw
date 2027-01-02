use super::*;

#[test]
fn kit_standard_parsing_and_display() {
    assert_eq!(KitStandard::parse_label("gm1"), Ok(KitStandard::GmLevel1));
    assert_eq!(
        KitStandard::parse_label("gm-level-2"),
        Ok(KitStandard::GmLevel2)
    );
    assert_eq!(
        KitStandard::parse_label("ROCK"),
        Ok(KitStandard::RockModern)
    );
    assert_eq!(
        KitStandard::parse_label("jazz-acoustic"),
        Ok(KitStandard::JazzAcoustic)
    );
    assert_eq!(
        KitStandard::parse_label("808"),
        Ok(KitStandard::ElectronicClassic)
    );
    assert_eq!(
        KitStandard::parse_label("orchestral"),
        Ok(KitStandard::OrchestralPercussion)
    );
    assert_eq!(KitStandard::parse_label("custom"), Ok(KitStandard::Custom));

    let err = KitStandard::parse_label("unknown-std");
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的套鼓标准类型"));
    }
    assert_eq!(KitStandard::GmLevel1.display_zh(), "GM1 标准套鼓");
    assert_eq!(KitStandard::JazzAcoustic.as_str(), "jazz-acoustic");
}

#[test]
fn instrument_family_defaults_and_cymbal_classification() {
    assert_eq!(
        InstrumentFamily::Kick.default_voice(),
        PercussionVoice::Foot
    );
    assert_eq!(
        InstrumentFamily::Snare.default_voice(),
        PercussionVoice::Hand
    );
    assert_eq!(
        InstrumentFamily::HiHat.default_voice(),
        PercussionVoice::Hand
    );
    assert!(InstrumentFamily::HiHat.is_cymbal_like());
    assert!(InstrumentFamily::RideCymbal.is_cymbal_like());
    assert!(InstrumentFamily::CrashCymbal.is_cymbal_like());
    assert!(InstrumentFamily::EffectCymbal.is_cymbal_like());
    assert!(!InstrumentFamily::Snare.is_cymbal_like());
    assert!(!InstrumentFamily::Tom.is_cymbal_like());
    assert!(!InstrumentFamily::Kick.is_cymbal_like());
}

#[test]
fn notehead_shapes_metadata_and_variants() {
    assert_eq!(NoteheadShape::Cross.smufl_glyph_name(), "noteheadXBlack");
    assert_eq!(NoteheadShape::Cross.musicxml_value(), "x");
    assert_eq!(NoteheadShape::CircledCross.musicxml_value(), "circle-x");
    assert_eq!(NoteheadShape::DiamondFilled.musicxml_value(), "diamond");
    assert_eq!(NoteheadShape::TriangleOpen.musicxml_value(), "triangle");
    assert_eq!(NoteheadShape::SquareFilled.musicxml_value(), "square");
    assert_eq!(NoteheadShape::Slash.musicxml_value(), "slash");
    assert_eq!(
        NoteheadShape::GhostParenthesized.smufl_glyph_name(),
        "noteheadParenthesis"
    );
    assert_eq!(
        NoteheadShape::MutedBracketed.smufl_glyph_name(),
        "noteheadBracket"
    );

    assert!(NoteheadShape::NormalOpen.is_open_variant());
    assert!(NoteheadShape::DiamondOpen.is_open_variant());
    assert!(NoteheadShape::TriangleOpen.is_open_variant());
    assert!(!NoteheadShape::Cross.is_open_variant());

    assert!(NoteheadShape::CircledCross.has_enclosure());
    assert!(NoteheadShape::GhostParenthesized.has_enclosure());
    assert!(NoteheadShape::MutedBracketed.has_enclosure());
    assert!(!NoteheadShape::NormalFilled.has_enclosure());

    assert_eq!(
        NoteheadShape::NormalFilled.with_open_duration(true),
        NoteheadShape::NormalOpen
    );
    assert_eq!(
        NoteheadShape::DiamondFilled.with_open_duration(true),
        NoteheadShape::DiamondOpen
    );
    assert_eq!(
        NoteheadShape::TriangleFilled.with_open_duration(true),
        NoteheadShape::TriangleOpen
    );
    assert_eq!(
        NoteheadShape::Cross.with_open_duration(true),
        NoteheadShape::Cross
    );
    assert_eq!(
        NoteheadShape::NormalFilled.with_open_duration(false),
        NoteheadShape::NormalFilled
    );
    assert_eq!(
        NoteheadShape::NormalFilled.with_ghost_wrapper(),
        NoteheadShape::GhostParenthesized
    );
    assert!(
        NoteheadShape::GhostParenthesized.width_ratio() > NoteheadShape::NormalFilled.width_ratio()
    );
    assert!(NoteheadShape::LargeCross.height_ratio() > NoteheadShape::Cross.height_ratio());
}

#[test]
fn staff_position_lines_spaces_and_ledgers() {
    let bottom = StaffPosition::new(0);
    assert!(bottom.is_ok());
    let bottom = bottom.ok().into_iter().next();
    if let Some(pos) = bottom {
        assert!(pos.is_line());
        assert!(!pos.is_space());
        assert!(pos.is_within_staff());
        assert_eq!(pos.line_number_from_bottom(), Some(1));
        assert_eq!(pos.space_number_from_bottom(), None);
        assert!(pos.ledger_line_steps().is_empty());
        assert_eq!(pos.display_pitch_proxy(), "E4");
    }

    let pedal = StaffPosition::new(-1);
    if let Ok(pos) = pedal {
        assert!(pos.is_space());
        assert!(!pos.is_within_staff());
        assert!(pos.ledger_line_steps().is_empty());
        assert_eq!(pos.display_pitch_proxy(), "D4");
    }

    let low = StaffPosition::new(-4);
    if let Ok(pos) = low {
        assert_eq!(pos.ledger_line_steps(), vec![-2, -4]);
    }

    let high = StaffPosition::new(12);
    if let Ok(pos) = high {
        assert_eq!(pos.ledger_line_steps(), vec![10, 12]);
        assert_eq!(pos.display_pitch_proxy(), "C6");
    }

    assert!(StaffPosition::new(-7).is_err());
    assert!(StaffPosition::new(15).is_err());
}

#[test]
fn voice_and_stem_direction_semantics() {
    assert_eq!(PercussionVoice::Hand.voice_number(), 1);
    assert_eq!(PercussionVoice::Foot.voice_number(), 2);
    assert_eq!(
        PercussionVoice::Hand.default_stem_direction(),
        StemDirection::Up
    );
    assert_eq!(
        PercussionVoice::Foot.default_stem_direction(),
        StemDirection::Down
    );
    assert_eq!(StemDirection::Up.sign(), 1.0);
    assert_eq!(StemDirection::Down.sign(), -1.0);
    assert_eq!(PercussionVoice::Hand.display_zh(), "手部声部");
    assert_eq!(PercussionVoice::Foot.display_zh(), "脚部声部");
}

#[test]
fn velocity_policy_validation_and_classification() {
    assert!(VelocityPolicy::new(0, 100, 120).is_err());
    assert!(VelocityPolicy::new(100, 100, 120).is_err());
    assert!(VelocityPolicy::new(40, 120, 110).is_err());
    assert!(VelocityPolicy::new(40, 128, 128).is_err());

    let kit_res = build_gm_standard_kit();
    assert!(kit_res.is_ok());
    let Ok(kit) = kit_res else { return };
    let Ok(snare) = kit.entry_for_pitch(38) else {
        return;
    };
    let policy = VelocityPolicy::standard();
    assert_eq!(
        policy.classify_velocity(28, snare),
        vec![PlayingTechnique::GhostNote]
    );
    assert_eq!(
        policy.classify_velocity(80, snare),
        Vec::<PlayingTechnique>::new()
    );
    assert_eq!(
        policy.classify_velocity(112, snare),
        vec![PlayingTechnique::Accent]
    );
    assert_eq!(
        policy.classify_velocity(125, snare),
        vec![PlayingTechnique::Marcato]
    );

    let Ok(kick) = kit.entry_for_pitch(36) else {
        return;
    };
    assert!(policy.classify_velocity(20, kick).is_empty());
}

#[test]
fn staff_metrics_validation_and_y_conversion() {
    let std_metrics = StaffMetrics::standard();
    assert!(std_metrics.validate().is_ok());
    assert!((std_metrics.step_to_y_px(8) - 0.0).abs() < f64::EPSILON);
    assert!((std_metrics.step_to_y_px(4) - 20.0).abs() < f64::EPSILON);
    assert!((std_metrics.step_to_y_px(0) - 40.0).abs() < f64::EPSILON);

    let mut bad = std_metrics.clone();
    bad.staff_space_px = 0.0;
    assert!(bad.validate().is_err());

    let mut bad_grace = std_metrics;
    bad_grace.grace_note_scale = 1.2;
    assert!(bad_grace.validate().is_err());
}

#[test]
fn gm_standard_kit_integrity_and_queries() {
    let Ok(kit) = build_gm_standard_kit() else {
        assert!(false);
        return;
    };
    assert_eq!(kit.len(), 32);
    assert!(!kit.is_empty());
    assert!(kit.entry_for_pitch(36).is_ok());
    assert!(kit.entry_for_instrument("hihat-open").is_ok());
    assert!(kit.entry_for_pitch(127).is_err());
    assert!(kit.entry_for_pitch(128).is_err());
    assert!(kit.entry_for_instrument("nonexistent").is_err());

    let foot_entries = kit.entries_by_voice(PercussionVoice::Foot);
    assert!(foot_entries.len() >= 3);
    assert!(foot_entries.iter().any(|e| e.midi_pitch == 36));
    assert!(foot_entries.iter().any(|e| e.midi_pitch == 44));

    let hihats = kit.entries_by_family(InstrumentFamily::HiHat);
    assert_eq!(hihats.len(), 3);

    let step9 = kit.entries_on_step(9);
    assert!(step9.iter().any(|e| e.midi_pitch == 42));
    assert!(step9.iter().any(|e| e.midi_pitch == 46));

    let warnings = validate_kit_spec(&kit);
    assert!(warnings.is_ok());
    let report = kit.coverage_report();
    assert_eq!(report.total_entries, 32);
    assert!(report.ledger_line_entries >= 4);
    assert!(report.notehead_counts.len() >= 6);
}

#[test]
fn preset_catalog_and_name_lookup() {
    let summaries = list_builtin_kit_summaries();
    assert!(summaries.is_ok());
    if let Ok(list) = summaries {
        assert_eq!(list.len(), 4);
        assert!(list.iter().all(|s| s.has_foot_voice));
        assert!(list.iter().all(|s| s.entry_count >= 5));
    }
    assert!(build_preset_by_name("jazz").is_ok());
    assert!(build_preset_by_name("808").is_ok());
    assert!(build_preset_by_name("").is_err());
    assert!(build_preset_by_name("bad-name").is_err());
}

#[test]
fn notehead_overrides_for_techniques_and_duration() {
    let Ok(kit) = build_gm_standard_kit() else {
        assert!(false);
        return;
    };
    let Ok(snare) = kit.entry_for_pitch(38) else {
        return;
    };
    let (shape, enc) = snare.effective_notehead(false, &[PlayingTechnique::GhostNote]);
    assert_eq!(shape, NoteheadShape::GhostParenthesized);
    assert_eq!(enc, EnclosureStyle::Parentheses);

    let (open_shape, _) = snare.effective_notehead(true, &[]);
    assert_eq!(open_shape, NoteheadShape::NormalOpen);

    let Ok(crash) = kit.entry_for_pitch(49) else {
        return;
    };
    let (choked, choke_enc) = crash.effective_notehead(false, &[PlayingTechnique::CymbalChoke]);
    assert_eq!(choked, NoteheadShape::MutedBracketed);
    assert_eq!(choke_enc, EnclosureStyle::SquareBrackets);

    let Ok(hat) = kit.entry_for_pitch(42) else {
        return;
    };
    let (opened, open_enc) = hat.effective_notehead(false, &[PlayingTechnique::OpenHiHat]);
    assert_eq!(opened, NoteheadShape::CircledCross);
    assert_eq!(open_enc, EnclosureStyle::Circle);
}

#[test]
fn kit_mutation_duplicate_and_conflict_rejection() {
    let Ok(mut kit) = PercussionKitSpec::new("custom-1", "测试套鼓", KitStandard::Custom)
    else {
        assert!(false);
        return;
    };
    assert!(PercussionKitSpec::new("", "空标识", KitStandard::Custom).is_err());
    assert!(PercussionKitSpec::new("ok", " ", KitStandard::Custom).is_err());

    let e1 = make_entry(
        36,
        "bd",
        "底鼓",
        "BD",
        InstrumentFamily::Kick,
        1,
        NoteheadShape::NormalFilled,
        EnclosureStyle::None,
        PercussionVoice::Foot,
        vec![],
        true,
        false,
        true,
        None,
        10,
    );
    assert!(e1.is_ok());
    if let Ok(entry) = e1 {
        assert!(kit.insert_entry(entry.clone()).is_ok());
        assert!(kit.insert_entry(entry).is_err());
    }

    let conflict = make_entry(
        38,
        "bd",
        "重复标识军鼓",
        "SD",
        InstrumentFamily::Snare,
        5,
        NoteheadShape::NormalFilled,
        EnclosureStyle::None,
        PercussionVoice::Hand,
        vec![],
        true,
        true,
        true,
        None,
        20,
    );
    if let Ok(entry) = conflict {
        assert!(kit.insert_entry(entry).is_err());
    }

    let valid_snare = make_entry(
        38,
        "sd",
        "军鼓",
        "SD",
        InstrumentFamily::Snare,
        5,
        NoteheadShape::NormalFilled,
        EnclosureStyle::None,
        PercussionVoice::Hand,
        vec![],
        true,
        true,
        true,
        None,
        20,
    );
    if let Ok(entry) = valid_snare {
        assert!(kit.replace_entry(entry).is_ok());
    }
    assert!(kit.remove_pitch(38).is_some());
    assert_eq!(kit.len(), 1);
}

#[test]
fn measure_layout_dual_voice_beams_and_chokes() {
    let Ok(kit) = build_gm_standard_kit() else {
        assert!(false);
        return;
    };
    let Ok(ts) = MeasureTimeSignature::four_four(480) else {
        assert!(false);
        return;
    };
    assert_eq!(ts.beat_ticks(), 480);
    assert_eq!(ts.measure_ticks(), 1920);

    let events = vec![
        PercussionEvent::new(0, 240, 36, 110).ok(),
        PercussionEvent::new(0, 240, 42, 95).ok(),
        PercussionEvent::new(240, 240, 42, 70).ok(),
        PercussionEvent::new(480, 240, 38, 30).ok(),
        PercussionEvent::new(480, 240, 46, 100).ok(),
        PercussionEvent::new(720, 240, 42, 85).ok(),
        PercussionEvent::new(960, 240, 49, 125)
            .ok()
            .map(|e| e.with_technique(PlayingTechnique::CymbalChoke)),
        PercussionEvent::new(1440, 240, 38, 90)
            .ok()
            .map(|e| e.as_grace_note().with_sticking(StickingMark::Left)),
    ];
    let event_list: Vec<PercussionEvent> = events.into_iter().flatten().collect();
    let plan = plan_measure_layout(&kit, 0, &ts, &event_list);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.total_events, 8);
        assert!(p.ghost_count >= 1);
        assert!(p.accent_count >= 2);
        assert_eq!(p.ledger_note_count, 1);
        assert_eq!(p.choke_pairs.len(), 1);
        assert_eq!(p.choke_pairs[0], (720, 46, 42));
        assert!(!p.beam_groups.is_empty());

        let hand_chords: Vec<&VoiceChordLayout> = p
            .chords
            .iter()
            .filter(|c| c.voice == PercussionVoice::Hand)
            .collect();
        let foot_chords: Vec<&VoiceChordLayout> = p
            .chords
            .iter()
            .filter(|c| c.voice == PercussionVoice::Foot)
            .collect();
        assert!(!hand_chords.is_empty());
        assert!(!foot_chords.is_empty());
        assert!(
            hand_chords
                .iter()
                .all(|c| c.stem_direction == StemDirection::Up)
        );
        assert!(
            foot_chords
                .iter()
                .all(|c| c.stem_direction == StemDirection::Down)
        );

        let grace_note = p
            .chords
            .iter()
            .flat_map(|c| c.notes.iter())
            .find(|n| n.is_grace_note);
        assert!(grace_note.is_some());
        if let Some(g) = grace_note {
            assert!(g.scale < 1.0);
            assert_eq!(g.sticking, Some(StickingMark::Left));
        }

        let summary = format_measure_plan_report(&p);
        assert!(summary.contains("第 1 小节"));
        assert!(summary.contains("手部声部"));
        assert!(summary.contains("脚部声部"));
    }
}

#[test]
fn measure_layout_error_cases() {
    let Ok(kit) = build_gm_standard_kit() else {
        assert!(false);
        return;
    };
    let Ok(ts) = MeasureTimeSignature::four_four(480) else {
        assert!(false);
        return;
    };
    assert!(plan_measure_layout(&kit, 0, &ts, &[]).is_err());

    let bad_order = vec![
        PercussionEvent::new(480, 240, 36, 90).ok(),
        PercussionEvent::new(240, 240, 38, 90).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    assert!(plan_measure_layout(&kit, 0, &ts, &bad_order).is_err());

    assert!(PercussionEvent::new(0, 0, 36, 90).is_err());
    assert!(PercussionEvent::new(0, 240, 36, 0).is_err());
    assert!(PercussionEvent::new(0, 240, 128, 90).is_err());
    assert!(MeasureTimeSignature::new(0, 4, 480).is_err());
    assert!(MeasureTimeSignature::new(4, 3, 480).is_err());
    assert!(MeasureTimeSignature::new(4, 4, 0).is_err());
}

#[test]
fn migration_plan_between_gm_and_jazz_kits() {
    let Ok(gm) = build_gm_standard_kit() else {
        assert!(false);
        return;
    };
    let Ok(jazz) = build_jazz_acoustic_kit() else {
        assert!(false);
        return;
    };
    let plan = build_migration_plan(&gm, &jazz);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(p.exact_matches >= 3);
        assert!(p.family_fallbacks >= 1);
        assert_eq!(p.entries.len(), gm.len());
    }

    let Ok(empty) = PercussionKitSpec::new("empty", "空套鼓", KitStandard::Custom) else {
        assert!(false);
        return;
    };
    assert!(build_migration_plan(&empty, &jazz).is_err());
}

#[test]
fn canonical_table_export_and_sticking_plan() {
    let Ok(kit) = build_electronic_classic_kit() else {
        assert!(false);
        return;
    };
    assert!(kit.export_canonical_table("").is_err());
    let exported = kit.export_canonical_table("TR-808");
    assert!(exported.is_ok());
    if let Ok(text) = exported {
        assert!(text.contains("套鼓规范=TR-808"));
        assert!(text.contains("808 低频底鼓"));
    }

    let marks = parse_sticking_tokens("R L K H RL");
    assert!(marks.is_ok());
    if let Ok(m) = marks {
        assert_eq!(m.len(), 5);
        assert_eq!(m[4], StickingMark::Both);
    }
    assert!(parse_sticking_tokens("").is_err());
    assert!(parse_sticking_tokens("X").is_err());

    let events = vec![
        PercussionEvent::new(0, 120, 36, 100).ok(),
        PercussionEvent::new(120, 120, 42, 80).ok(),
        PercussionEvent::new(240, 120, 38, 90).ok(),
        PercussionEvent::new(360, 120, 42, 80).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let sticking = build_sticking_plan(&events, &kit);
    assert!(sticking.is_ok());
    if let Ok(plan) = sticking {
        assert_eq!(plan.total_hits, 4);
        assert_eq!(plan.kick_hits, 1);
        assert_eq!(plan.right_hits, 2);
        assert_eq!(plan.left_hits, 1);
        assert_eq!(plan.tokens, vec!["K", "R", "L", "R"]);
    }
}

#[test]
fn custom_kit_builder_from_preset_and_manual_pieces() {
    let built = CustomKitBuilder::new("studio-custom", "棚录自定义套鼓")
        .and_then(|b| {
            b.add_piece(
                36,
                "kick",
                "底鼓",
                "BD",
                InstrumentFamily::Kick,
                1,
                NoteheadShape::NormalFilled,
                PercussionVoice::Foot,
            )
        })
        .and_then(|b| {
            b.add_piece(
                38,
                "snare",
                "军鼓",
                "SD",
                InstrumentFamily::Snare,
                5,
                NoteheadShape::NormalFilled,
                PercussionVoice::Hand,
            )
        })
        .and_then(|b| {
            b.add_piece(
                46,
                "hat-open",
                "开踩镲",
                "HHo",
                InstrumentFamily::HiHat,
                9,
                NoteheadShape::CircledCross,
                PercussionVoice::Hand,
            )
        })
        .and_then(|b| b.build());
    assert!(built.is_ok());
    if let Ok(kit) = built {
        assert_eq!(kit.len(), 3);
        let Ok(hat) = kit.entry_for_pitch(46) else {
            return;
        };
        assert_eq!(hat.enclosure, EnclosureStyle::Circle);
    }

    let from_jazz =
        CustomKitBuilder::from_preset(KitStandard::JazzAcoustic, "jazz-ext", "扩展爵士套鼓")
            .and_then(|b| {
                b.add_piece(
                    56,
                    "cowbell-ext",
                    "扩展牛铃",
                    "CB",
                    InstrumentFamily::Auxiliary,
                    7,
                    NoteheadShape::TriangleFilled,
                    PercussionVoice::Hand,
                )
            })
            .and_then(|b| b.build());
    assert!(from_jazz.is_ok());
    if let Ok(kit) = from_jazz {
        assert_eq!(kit.len(), 13);
    }
}

#[test]
fn simultaneous_head_shift_and_collision_detection() {
    let Ok(mut kit) = PercussionKitSpec::new("col-test", "重叠检测测试套鼓", KitStandard::Custom)
    else {
        assert!(false);
        return;
    };
    let a = make_entry(
        38,
        "snare-a",
        "军鼓A",
        "SA",
        InstrumentFamily::Snare,
        5,
        NoteheadShape::NormalFilled,
        EnclosureStyle::None,
        PercussionVoice::Hand,
        vec![],
        true,
        true,
        true,
        None,
        10,
    );
    let b = make_entry(
        40,
        "snare-b",
        "军鼓B",
        "SB",
        InstrumentFamily::Snare,
        5,
        NoteheadShape::NormalFilled,
        EnclosureStyle::None,
        PercussionVoice::Hand,
        vec![],
        true,
        true,
        true,
        None,
        20,
    );
    if let (Ok(ea), Ok(eb)) = (a, b) {
        assert!(kit.insert_entry(ea).is_ok());
        assert!(kit.insert_entry(eb).is_ok());
    }
    let collisions = kit.detect_visual_collisions();
    assert_eq!(collisions.len(), 1);
    assert_eq!(collisions[0].pitches, vec![38, 40]);

    let Ok(ts) = MeasureTimeSignature::four_four(480) else {
        assert!(false);
        return;
    };
    let events = vec![
        PercussionEvent::new(0, 240, 38, 90).ok(),
        PercussionEvent::new(0, 240, 40, 90).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let plan = plan_measure_layout(&kit, 0, &ts, &events);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.chords.len(), 1);
        assert_eq!(p.chords[0].notes.len(), 2);
        assert!(p.chords[0].notes[1].x_shift_spaces > 0.0);
    }
}
