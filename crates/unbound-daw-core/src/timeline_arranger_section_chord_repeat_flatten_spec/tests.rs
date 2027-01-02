use std::collections::{BTreeMap, BTreeSet};

use super::{
    ArrangerSection, ChainEntryId, ChordEvent, ChordEventId, ChordQuality, ChordSymbol, ClipId,
    ClipRef, FlattenError, FlattenWarning, MarkerId, PitchClass, RepeatTailPolicy,
    SectionChainEntry, SectionId, SectionRole, SectionVariationKind, TimeSignature, TrackId,
    audit_flattened_arrangement, build_chord_timeline_map, compute_flatten_fingerprint,
    default_flatten_policy, export_chord_progression_summary, flatten_arranger_chain,
    live_performance_policy, remap_global_tick_to_source, scale_tick_to_ppq960,
    slice_chords_in_range, strict_boundary_policy, tick_to_bar_beat_tick,
};

fn sample_sections() -> BTreeMap<SectionId, ArrangerSection> {
    let mut map = BTreeMap::new();
    let verse_id = SectionId(1);
    let chorus_id = SectionId(2);
    let bridge_id = SectionId(3);

    map.insert(
        verse_id,
        ArrangerSection {
            id: verse_id,
            name: "主歌".to_string(),
            role: SectionRole::Verse,
            length_tick: 3840,
            time_signature: TimeSignature::four_four(),
            color_index: 1,
            chord_events: vec![
                ChordEvent {
                    id: ChordEventId(101),
                    local_start_tick: 0,
                    duration_tick: 1920,
                    chord: ChordSymbol::simple(PitchClass::C, ChordQuality::Major7),
                    label: "I".to_string(),
                    voicing_hint_octaves: vec![3, 4],
                },
                ChordEvent {
                    id: ChordEventId(102),
                    local_start_tick: 1920,
                    duration_tick: 1920,
                    chord: ChordSymbol::simple(PitchClass::A, ChordQuality::Minor7),
                    label: "vi".to_string(),
                    voicing_hint_octaves: vec![3, 4],
                },
            ],
            clips: vec![
                ClipRef {
                    id: ClipId(201),
                    track_id: TrackId(10),
                    local_start_tick: 0,
                    duration_tick: 3840,
                    is_midi: true,
                    name: "电钢琴主歌".to_string(),
                },
                ClipRef {
                    id: ClipId(202),
                    track_id: TrackId(11),
                    local_start_tick: 0,
                    duration_tick: 3840,
                    is_midi: false,
                    name: "人声干声".to_string(),
                },
            ],
        },
    );

    map.insert(
        chorus_id,
        ArrangerSection {
            id: chorus_id,
            name: "副歌".to_string(),
            role: SectionRole::Chorus,
            length_tick: 3840,
            time_signature: TimeSignature::four_four(),
            color_index: 2,
            chord_events: vec![
                ChordEvent {
                    id: ChordEventId(111),
                    local_start_tick: 0,
                    duration_tick: 1920,
                    chord: ChordSymbol::simple(PitchClass::F, ChordQuality::Major7),
                    label: "IV".to_string(),
                    voicing_hint_octaves: vec![3, 4],
                },
                ChordEvent {
                    id: ChordEventId(112),
                    local_start_tick: 1920,
                    duration_tick: 1920,
                    chord: ChordSymbol::simple(PitchClass::G, ChordQuality::Dominant7)
                        .with_bass(PitchClass::B),
                    label: "V/7".to_string(),
                    voicing_hint_octaves: vec![3, 4],
                },
            ],
            clips: vec![ClipRef {
                id: ClipId(211),
                track_id: TrackId(10),
                local_start_tick: 0,
                duration_tick: 3840,
                is_midi: true,
                name: "合成器副歌".to_string(),
            }],
        },
    );

    map.insert(
        bridge_id,
        ArrangerSection {
            id: bridge_id,
            name: "桥段".to_string(),
            role: SectionRole::Bridge,
            length_tick: 1920,
            time_signature: TimeSignature {
                numerator: 2,
                denominator: 4,
            },
            color_index: 3,
            chord_events: vec![ChordEvent {
                id: ChordEventId(121),
                local_start_tick: 0,
                duration_tick: 1920,
                chord: ChordSymbol::simple(PitchClass::D, ChordQuality::Minor7),
                label: "ii".to_string(),
                voicing_hint_octaves: vec![3],
            }],
            clips: Vec::new(),
        },
    );

    map
}

#[test]
fn test_timebase_and_bar_beat_tick() -> Result<(), FlattenError> {
    assert_eq!(scale_tick_to_ppq960(480, 480)?, 960);
    assert_eq!(scale_tick_to_ppq960(960, 960)?, 960);
    assert_eq!(scale_tick_to_ppq960(1, 3)?, 320);
    assert_eq!(
        scale_tick_to_ppq960(100, 0),
        Err(FlattenError::InvalidSourcePpq { source_ppq: 0 })
    );

    let bbt = tick_to_bar_beat_tick(3840 + 960 + 120, TimeSignature::four_four())?;
    assert_eq!(bbt.bar, 2);
    assert_eq!(bbt.beat, 2);
    assert_eq!(bbt.tick, 120);

    let bad_ts = TimeSignature {
        numerator: 4,
        denominator: 3,
    };
    assert!(matches!(
        bad_ts.validate(),
        Err(FlattenError::InvalidTimeSignature { .. })
    ));
    Ok(())
}

#[test]
fn test_chord_symbol_transpose_and_slash() {
    let mut tensions = BTreeSet::new();
    tensions.insert(14);
    let chord = ChordSymbol {
        root: PitchClass::G,
        quality: ChordQuality::Dominant7,
        bass: Some(PitchClass::B),
        tensions,
    };
    assert!(chord.is_slash_chord());
    assert_eq!(chord.symbol_text(), "G7(14)/B");

    let up2 = chord.transpose(2);
    assert_eq!(up2.root, PitchClass::A);
    assert_eq!(up2.bass, Some(PitchClass::Cs));
    assert_eq!(up2.symbol_text(), "A7(14)/C#");

    let pcs = chord.pitch_classes();
    assert!(pcs.contains(&PitchClass::G));
    assert!(pcs.contains(&PitchClass::B));
    assert!(pcs.contains(&PitchClass::D));
    assert!(pcs.contains(&PitchClass::F));
    assert!(pcs.contains(&PitchClass::A));
}

#[test]
fn test_repeat_expand_transpose_and_clip_rules() -> Result<(), FlattenError> {
    let sections = sample_sections();
    let chain = vec![
        SectionChainEntry {
            entry_id: ChainEntryId(1),
            section_id: SectionId(1),
            repeat_count: 2,
            transpose_semitones: 0,
            variation: SectionVariationKind::Original,
            muted: false,
            label_override: None,
        },
        SectionChainEntry {
            entry_id: ChainEntryId(2),
            section_id: SectionId(2),
            repeat_count: 1,
            transpose_semitones: 2,
            variation: SectionVariationKind::TransposeOnly,
            muted: false,
            label_override: Some("升调副歌".to_string()),
        },
    ];

    let policy = default_flatten_policy();
    let plan = flatten_arranger_chain(&sections, &chain, &policy)?;

    assert_eq!(plan.summary.total_sections_emitted, 3);
    assert_eq!(plan.summary.total_chord_events_emitted, 6);
    assert_eq!(plan.summary.total_clips_emitted, 5);
    assert_eq!(plan.summary.total_markers_emitted, 3);
    assert_eq!(plan.summary.total_duration_tick, 11520);
    assert_eq!(plan.summary.unique_sections_used, 2);

    assert_eq!(plan.instances[0].name, "主歌 #1");
    assert_eq!(plan.instances[1].name, "主歌 #2");
    assert_eq!(plan.instances[2].name, "升调副歌");
    assert_eq!(plan.markers[0].id, MarkerId(1));

    assert_eq!(plan.chords[4].chord.root, PitchClass::G);
    assert_eq!(plan.chords[5].chord.root, PitchClass::A);
    assert_eq!(plan.chords[5].chord.bass, Some(PitchClass::Cs));

    let audio_clip = &plan.clips[1];
    assert!(!audio_clip.is_midi);
    assert_eq!(audio_clip.transpose_semitones, 0);

    let chorus_midi_clip = &plan.clips[4];
    assert!(chorus_midi_clip.is_midi);
    assert_eq!(chorus_midi_clip.transpose_semitones, 2);

    let audit = audit_flattened_arrangement(&plan, &policy);
    assert!(audit.is_valid);
    assert!(audit.fingerprint_matches);
    assert!(audit.issues_zh.is_empty());
    Ok(())
}

#[test]
fn test_variations_halftime_doubletime_reverse_mute() -> Result<(), FlattenError> {
    let sections = sample_sections();
    let chain = vec![
        SectionChainEntry {
            entry_id: ChainEntryId(10),
            section_id: SectionId(1),
            repeat_count: 1,
            transpose_semitones: 0,
            variation: SectionVariationKind::HalfTime,
            muted: false,
            label_override: None,
        },
        SectionChainEntry {
            entry_id: ChainEntryId(11),
            section_id: SectionId(1),
            repeat_count: 1,
            transpose_semitones: 0,
            variation: SectionVariationKind::DoubleTime,
            muted: false,
            label_override: None,
        },
        SectionChainEntry {
            entry_id: ChainEntryId(12),
            section_id: SectionId(1),
            repeat_count: 1,
            transpose_semitones: 0,
            variation: SectionVariationKind::ReverseOrder,
            muted: false,
            label_override: None,
        },
        SectionChainEntry {
            entry_id: ChainEntryId(13),
            section_id: SectionId(3),
            repeat_count: 1,
            transpose_semitones: 0,
            variation: SectionVariationKind::MuteHarmony,
            muted: false,
            label_override: None,
        },
    ];

    let policy = default_flatten_policy();
    let plan = flatten_arranger_chain(&sections, &chain, &policy)?;

    assert_eq!(plan.instances[0].global_end_tick, 7680);
    assert_eq!(plan.instances[1].global_end_tick, 9600);
    assert_eq!(plan.instances[2].global_end_tick, 13440);
    assert_eq!(plan.instances[3].global_end_tick, 15360);

    assert_eq!(plan.chords[0].duration_tick, 3840);
    assert_eq!(plan.chords[2].duration_tick, 960);

    assert_eq!(plan.chords[4].chord.root, PitchClass::A);
    assert_eq!(plan.chords[5].chord.root, PitchClass::C);

    let muted_warning = plan.warnings.iter().any(|w| {
        matches!(
            w,
            FlattenWarning::HarmonyMutedByVariation {
                entry_id: ChainEntryId(13),
                ..
            }
        )
    });
    assert!(muted_warning);
    assert_eq!(plan.summary.total_chord_events_emitted, 6);
    Ok(())
}

#[test]
fn test_tail_policies_truncate_reject_carryover() -> Result<(), FlattenError> {
    let mut sections = BTreeMap::new();
    sections.insert(
        SectionId(9),
        ArrangerSection {
            id: SectionId(9),
            name: "越界测试段".to_string(),
            role: SectionRole::Outro,
            length_tick: 1920,
            time_signature: TimeSignature::four_four(),
            color_index: 4,
            chord_events: vec![ChordEvent {
                id: ChordEventId(901),
                local_start_tick: 960,
                duration_tick: 1920,
                chord: ChordSymbol::simple(PitchClass::E, ChordQuality::Minor),
                label: "iii".to_string(),
                voicing_hint_octaves: vec![3],
            }],
            clips: Vec::new(),
        },
    );
    let chain = vec![SectionChainEntry {
        entry_id: ChainEntryId(90),
        section_id: SectionId(9),
        repeat_count: 1,
        transpose_semitones: 0,
        variation: SectionVariationKind::Original,
        muted: false,
        label_override: None,
    }];

    let strict = strict_boundary_policy();
    assert!(matches!(
        flatten_arranger_chain(&sections, &chain, &strict),
        Err(FlattenError::ChordBoundaryOverflow { .. })
    ));

    let trunc = default_flatten_policy();
    let trunc_plan = flatten_arranger_chain(&sections, &chain, &trunc)?;
    assert_eq!(trunc_plan.chords[0].global_end_tick, 1920);
    assert!(trunc_plan.chords[0].was_truncated);
    assert_eq!(trunc_plan.summary.truncated_event_count, 1);

    let mut carry = live_performance_policy();
    carry.tail_policy = RepeatTailPolicy::CarryOver;
    let carry_plan = flatten_arranger_chain(&sections, &chain, &carry)?;
    assert_eq!(carry_plan.chords[0].global_end_tick, 2880);
    assert!(!carry_plan.chords[0].was_truncated);
    let audit = audit_flattened_arrangement(&carry_plan, &carry);
    assert!(audit.is_valid);
    Ok(())
}

#[test]
fn test_merge_adjacent_and_skip_muted_entries() -> Result<(), FlattenError> {
    let mut sections = BTreeMap::new();
    sections.insert(
        SectionId(5),
        ArrangerSection {
            id: SectionId(5),
            name: "持续和弦段".to_string(),
            role: SectionRole::Breakdown,
            length_tick: 1920,
            time_signature: TimeSignature::four_four(),
            color_index: 5,
            chord_events: vec![ChordEvent {
                id: ChordEventId(501),
                local_start_tick: 0,
                duration_tick: 1920,
                chord: ChordSymbol::simple(PitchClass::C, ChordQuality::Major),
                label: "I".to_string(),
                voicing_hint_octaves: vec![3],
            }],
            clips: Vec::new(),
        },
    );

    let chain = vec![
        SectionChainEntry {
            entry_id: ChainEntryId(1),
            section_id: SectionId(5),
            repeat_count: 3,
            transpose_semitones: 0,
            variation: SectionVariationKind::Original,
            muted: false,
            label_override: None,
        },
        SectionChainEntry {
            entry_id: ChainEntryId(2),
            section_id: SectionId(5),
            repeat_count: 2,
            transpose_semitones: 0,
            variation: SectionVariationKind::Original,
            muted: true,
            label_override: None,
        },
    ];

    let policy = live_performance_policy();
    let plan = flatten_arranger_chain(&sections, &chain, &policy)?;
    assert_eq!(plan.summary.muted_entries_skipped, 1);
    assert_eq!(plan.summary.total_sections_emitted, 3);
    assert_eq!(plan.summary.total_chord_events_emitted, 1);
    assert_eq!(plan.chords[0].duration_tick, 5760);
    assert_eq!(plan.chords[0].merged_count, 3);
    assert_eq!(plan.summary.merged_chord_count, 2);
    Ok(())
}

#[test]
fn test_remap_slice_timeline_map_and_export() -> Result<(), FlattenError> {
    let sections = sample_sections();
    let chain = vec![
        SectionChainEntry {
            entry_id: ChainEntryId(1),
            section_id: SectionId(1),
            repeat_count: 2,
            transpose_semitones: 0,
            variation: SectionVariationKind::Original,
            muted: false,
            label_override: None,
        },
        SectionChainEntry {
            entry_id: ChainEntryId(2),
            section_id: SectionId(2),
            repeat_count: 1,
            transpose_semitones: 3,
            variation: SectionVariationKind::TransposeOnly,
            muted: false,
            label_override: None,
        },
    ];
    let policy = default_flatten_policy();
    let plan = flatten_arranger_chain(&sections, &chain, &policy)?;

    let mapped = remap_global_tick_to_source(&plan, 4800);
    assert!(mapped.is_some());
    if let Some(m) = mapped {
        assert_eq!(m.instance_index, 1);
        assert_eq!(m.section_id, SectionId(1));
        assert_eq!(m.repeat_index, 1);
        assert_eq!(m.local_tick, 960);
        assert_eq!(m.effective_transpose, 0);
    }
    assert!(remap_global_tick_to_source(&plan, 999999).is_none());

    let sliced = slice_chords_in_range(&plan, 1000, 4000)?;
    assert_eq!(sliced.len(), 3);
    assert_eq!(sliced[0].global_start_tick, 1000);
    assert_eq!(sliced[2].global_end_tick, 4000);
    assert!(matches!(
        slice_chords_in_range(&plan, 500, 100),
        Err(FlattenError::InvalidRange { .. })
    ));

    let tl = build_chord_timeline_map(&plan.chords);
    assert_eq!(tl.len(), 6);

    let text = export_chord_progression_summary(&plan);
    assert!(text.contains("主歌 #1"));
    assert!(text.contains("Cmaj7 -> Am7"));
    assert!(text.contains("移调 +3"));
    Ok(())
}

#[test]
fn test_validation_errors_zh_and_audit_tamper() -> Result<(), FlattenError> {
    let sections = sample_sections();
    let policy = default_flatten_policy();

    let missing_chain = vec![SectionChainEntry {
        entry_id: ChainEntryId(77),
        section_id: SectionId(999),
        repeat_count: 1,
        transpose_semitones: 0,
        variation: SectionVariationKind::Original,
        muted: false,
        label_override: None,
    }];
    let err = flatten_arranger_chain(&sections, &missing_chain, &policy);
    assert!(matches!(err, Err(FlattenError::MissingSection { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("不存在"));
    }

    let bad_repeat = vec![SectionChainEntry {
        entry_id: ChainEntryId(78),
        section_id: SectionId(1),
        repeat_count: 0,
        transpose_semitones: 0,
        variation: SectionVariationKind::Original,
        muted: false,
        label_override: None,
    }];
    assert!(matches!(
        flatten_arranger_chain(&sections, &bad_repeat, &policy),
        Err(FlattenError::InvalidRepeatCount { .. })
    ));

    let bad_transpose = vec![SectionChainEntry {
        entry_id: ChainEntryId(79),
        section_id: SectionId(1),
        repeat_count: 1,
        transpose_semitones: 36,
        variation: SectionVariationKind::TransposeOnly,
        muted: false,
        label_override: None,
    }];
    assert!(matches!(
        flatten_arranger_chain(&sections, &bad_transpose, &policy),
        Err(FlattenError::TransposeOutOfBounds { .. })
    ));

    let ok_chain = vec![SectionChainEntry {
        entry_id: ChainEntryId(1),
        section_id: SectionId(1),
        repeat_count: 1,
        transpose_semitones: 0,
        variation: SectionVariationKind::Original,
        muted: false,
        label_override: None,
    }];
    let mut plan = flatten_arranger_chain(&sections, &ok_chain, &policy)?;
    let fp1 = compute_flatten_fingerprint(&plan);
    assert_eq!(fp1, plan.summary.fingerprint_fnv1a64);
    plan.summary.fingerprint_fnv1a64 ^= 1;
    let audit = audit_flattened_arrangement(&plan, &policy);
    assert!(!audit.is_valid);
    assert!(!audit.fingerprint_matches);
    Ok(())
}
