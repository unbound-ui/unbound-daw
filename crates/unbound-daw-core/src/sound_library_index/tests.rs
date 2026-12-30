use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::{Duration, Instant};

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    ContentHash, LibraryQuery, MusicalKey, MusicalMode, RelinkCandidate, RelinkMatchReason,
    SOUND_LIBRARY_EXTRA_KEY, SOUND_LIBRARY_SCHEMA_VERSION, SampleId, SampleLoopKind, SampleRecord,
    SampleSortOrder, ScannedFileEntry, SmartCollection, SoundLibraryError, SoundLibraryState,
};

fn hash_from_u64(seed: u64) -> ContentHash {
    let mut bytes = [0_u8; 32];
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
    for chunk in bytes.as_chunks_mut::<8>().0.iter_mut() {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let out = x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_le_bytes();
        chunk.copy_from_slice(&out);
    }
    ContentHash::new(bytes)
}

fn tag_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn make_record(id: u64, name: &str, path: &str) -> SampleRecord {
    SampleRecord {
        id: SampleId(id),
        content_hash: hash_from_u64(id),
        relative_path: path.to_owned(),
        display_name: name.to_owned(),
        file_size_bytes: 128_000 + id * 16,
        modified_epoch_ms: 1_700_000_000_000 + id,
        sample_rate_hz: 48_000,
        channels: 2,
        duration_ms: 2_000,
        loop_kind: SampleLoopKind::Loop,
        bpm: Some(120.0),
        key: Some(MusicalKey {
            pitch_class: 0,
            mode: MusicalMode::Major,
        }),
        integrated_lufs: Some(-14.0),
        peak_dbfs: Some(-1.0),
        rating: 4,
        favorite: false,
        missing: false,
        instruments: tag_set(&["synth"]),
        genres: tag_set(&["house"]),
        moods: tag_set(&["energetic"]),
        custom_tags: tag_set(&["warm"]),
    }
}

#[test]
fn ten_thousand_samples_compound_query_under_five_ms_and_deterministic()
-> Result<(), SoundLibraryError> {
    let instruments = [
        "kick", "snare", "hihat", "bass", "synth", "piano", "guitar", "strings", "brass", "vocal",
    ];
    let genres = [
        "house", "techno", "hiphop", "trap", "lofi", "ambient", "dnb", "pop",
    ];
    let moods = ["dark", "bright", "warm", "energetic", "chill", "aggressive"];
    let custom_pool = ["analog", "tape", "vintage", "punchy", "wide", "dry", "wet"];

    let mut state = SoundLibraryState::new();
    for i in 1_u64..=10_000 {
        let is_target_cohort = i.is_multiple_of(200);
        let inst = if is_target_cohort {
            "synth"
        } else {
            instruments[(i as usize) % instruments.len()]
        };
        let genre = if is_target_cohort {
            "house"
        } else {
            genres[((i / 3) as usize) % genres.len()]
        };
        let mood = if is_target_cohort {
            "warm"
        } else {
            moods[((i / 7) as usize) % moods.len()]
        };
        let custom = custom_pool[((i / 11) as usize) % custom_pool.len()];
        let bpm = if is_target_cohort {
            116.0 + ((i / 200) % 18) as f32
        } else {
            70.0 + ((i % 100) as f32)
        };
        let (pitch_class, mode) = if is_target_cohort {
            if (i / 200).is_multiple_of(2) {
                (0_u8, MusicalMode::Major)
            } else {
                (9_u8, MusicalMode::Minor)
            }
        } else {
            (
                ((i / 19) % 12) as u8,
                if (i / 23).is_multiple_of(2) {
                    MusicalMode::Major
                } else {
                    MusicalMode::Minor
                },
            )
        };
        let loop_kind = if is_target_cohort {
            SampleLoopKind::Loop
        } else if (i / 13).is_multiple_of(3) {
            SampleLoopKind::OneShot
        } else {
            SampleLoopKind::Loop
        };
        let rating = if is_target_cohort {
            4
        } else {
            ((i / 17) % 6) as u8
        };
        let favorite = i.is_multiple_of(10);

        let record = SampleRecord {
            id: SampleId(i),
            content_hash: hash_from_u64(i),
            relative_path: format!("packs/{genre}/{inst}_{i:05}.wav"),
            display_name: format!("{inst}_{genre}_{i:05}"),
            file_size_bytes: 64_000 + i * 32,
            modified_epoch_ms: 1_700_000_000_000 + i,
            sample_rate_hz: 48_000,
            channels: 2,
            duration_ms: 1_000 + ((i % 4_000) as u32),
            loop_kind,
            bpm: Some(bpm),
            key: Some(MusicalKey { pitch_class, mode }),
            integrated_lufs: Some(-14.0),
            peak_dbfs: Some(-0.8),
            rating,
            favorite,
            missing: i % 500 == 0,
            instruments: tag_set(&[inst]),
            genres: tag_set(&[genre]),
            moods: tag_set(&[mood]),
            custom_tags: tag_set(&[custom]),
        };
        state.upsert_record(record)?;
    }

    assert_eq!(state.len(), 10_000);

    let filter = LibraryQuery {
        instruments: tag_set(&["synth"]),
        genres: tag_set(&["house"]),
        moods: tag_set(&["warm"]),
        loop_kind: Some(SampleLoopKind::Loop),
        bpm_min: Some(115.0),
        bpm_max: Some(135.0),
        key_filter: Some(MusicalKey {
            pitch_class: 0,
            mode: MusicalMode::Major,
        }),
        include_relative_keys: true,
        min_rating: 3,
        hide_missing: true,
        sort_by: SampleSortOrder::Bpm,
        sort_desc: false,
        limit: 50,
        offset: 0,
        ..LibraryQuery::default()
    };

    let warm = state.query(&filter);
    let started = Instant::now();
    let result = state.query(&filter);
    let elapsed = started.elapsed();

    assert!(
        elapsed < Duration::from_millis(5),
        "compound query over 10,000 samples took {elapsed:?}, exceeding 5ms budget"
    );
    assert_eq!(warm, result);
    assert!(result.total_matches > 0);
    assert_eq!(result.sample_ids.len(), result.total_matches.min(50));

    let repeated = state.query(&filter);
    assert_eq!(result.sample_ids, repeated.sample_ids);
    Ok(())
}

#[test]
fn multidimensional_filter_bpm_key_relative_tags_text_and_pagination()
-> Result<(), SoundLibraryError> {
    let mut state = SoundLibraryState::new();

    let mut c_major = make_record(1, "Warm Pad Cmaj", "pads/warm_pad_cmaj.wav");
    c_major.bpm = Some(122.0);
    c_major.key = Some(MusicalKey::new(0, MusicalMode::Major)?);
    c_major.rating = 5;
    c_major.favorite = true;
    c_major.instruments = tag_set(&["Pad", "Synth"]);
    c_major.custom_tags = tag_set(&["Analog", "Lush"]);
    state.upsert_record(c_major)?;

    let mut a_minor = make_record(2, "Dark Pad Amin", "pads/dark_pad_amin.wav");
    a_minor.bpm = Some(124.0);
    a_minor.key = Some(MusicalKey::new(9, MusicalMode::Minor)?);
    a_minor.rating = 4;
    a_minor.favorite = true;
    a_minor.instruments = tag_set(&["pad"]);
    a_minor.custom_tags = tag_set(&["analog"]);
    state.upsert_record(a_minor)?;

    let mut d_minor = make_record(3, "Punchy Kick", "drums/punchy_kick.wav");
    d_minor.loop_kind = SampleLoopKind::OneShot;
    d_minor.bpm = Some(128.0);
    d_minor.key = Some(MusicalKey::new(2, MusicalMode::Minor)?);
    d_minor.rating = 3;
    d_minor.favorite = false;
    d_minor.instruments = tag_set(&["kick"]);
    state.upsert_record(d_minor)?;

    let exact_key_query = LibraryQuery {
        key_filter: Some(MusicalKey::new(0, MusicalMode::Major)?),
        include_relative_keys: false,
        ..LibraryQuery::default()
    };
    let exact_res = state.query(&exact_key_query);
    assert_eq!(exact_res.sample_ids, vec![SampleId(1)]);

    let relative_key_query = LibraryQuery {
        key_filter: Some(MusicalKey::new(0, MusicalMode::Major)?),
        include_relative_keys: true,
        bpm_min: Some(120.0),
        bpm_max: Some(125.0),
        favorites_only: true,
        custom_tags: tag_set(&["ANALOG"]),
        text_tokens: tag_set(&["pad"]),
        sort_by: SampleSortOrder::Bpm,
        sort_desc: true,
        ..LibraryQuery::default()
    };
    let rel_res = state.query(&relative_key_query);
    assert_eq!(rel_res.total_matches, 2);
    assert_eq!(rel_res.sample_ids, vec![SampleId(2), SampleId(1)]);

    let paged_query = LibraryQuery {
        sort_by: SampleSortOrder::SampleId,
        limit: 1,
        offset: 1,
        ..LibraryQuery::default()
    };
    let paged = state.query(&paged_query);
    assert_eq!(paged.total_matches, 3);
    assert_eq!(paged.sample_ids, vec![SampleId(2)]);

    let oneshot_query = LibraryQuery {
        loop_kind: Some(SampleLoopKind::OneShot),
        text_tokens: tag_set(&["punch"]),
        ..LibraryQuery::default()
    };
    let oneshot_res = state.query(&oneshot_query);
    assert_eq!(oneshot_res.sample_ids, vec![SampleId(3)]);
    Ok(())
}

#[test]
fn smart_collections_crud_and_evaluation() -> Result<(), SoundLibraryError> {
    let mut state = SoundLibraryState::new();
    let mut fav = make_record(1, "Lead 128", "leads/lead_128.wav");
    fav.favorite = true;
    fav.rating = 5;
    state.upsert_record(fav)?;

    let mut non_fav = make_record(2, "Lead 120", "leads/lead_120.wav");
    non_fav.favorite = false;
    non_fav.rating = 2;
    state.upsert_record(non_fav)?;

    state.upsert_smart_collection(SmartCollection {
        id: "z-all".to_owned(),
        name: "All Loops".to_owned(),
        query: LibraryQuery {
            loop_kind: Some(SampleLoopKind::Loop),
            ..LibraryQuery::default()
        },
        pinned: false,
    })?;
    state.upsert_smart_collection(SmartCollection {
        id: "a-fav".to_owned(),
        name: "Top Favorites".to_owned(),
        query: LibraryQuery {
            favorites_only: true,
            min_rating: 4,
            ..LibraryQuery::default()
        },
        pinned: true,
    })?;

    let listed = state.list_smart_collections();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].id, "a-fav");
    assert_eq!(listed[1].id, "z-all");

    let eval = state.evaluate_smart_collection("a-fav")?;
    assert_eq!(eval.sample_ids, vec![SampleId(1)]);

    let missing_err = state.evaluate_smart_collection("nonexistent");
    assert!(matches!(
        missing_err,
        Err(SoundLibraryError::SmartCollectionNotFound { .. })
    ));

    let removed = state.remove_smart_collection("z-all");
    assert!(removed.is_some());
    assert_eq!(state.list_smart_collections().len(), 1);
    Ok(())
}

#[test]
fn incremental_scan_skip_dedup_move_and_missing() -> Result<(), SoundLibraryError> {
    let mut state = SoundLibraryState::new();
    let hash_a = hash_from_u64(101);
    let hash_b = hash_from_u64(202);

    let initial = vec![
        ScannedFileEntry {
            relative_path: "./drums\\kick_01.wav".to_owned(),
            display_name: "Kick 01".to_owned(),
            content_hash: hash_a,
            file_size_bytes: 50_000,
            modified_epoch_ms: 1_000,
            sample_rate_hz: 48_000,
            channels: 1,
            duration_ms: 400,
            loop_kind: SampleLoopKind::OneShot,
            bpm: None,
            key: None,
            integrated_lufs: Some(-10.0),
            peak_dbfs: Some(-0.5),
            instruments: tag_set(&["kick"]),
            genres: tag_set(&["techno"]),
            moods: BTreeSet::new(),
            custom_tags: tag_set(&["punchy"]),
        },
        ScannedFileEntry {
            relative_path: "drums/kick_01_duplicate.wav".to_owned(),
            display_name: "Kick 01 Duplicate".to_owned(),
            content_hash: hash_a,
            file_size_bytes: 50_000,
            modified_epoch_ms: 1_000,
            sample_rate_hz: 48_000,
            channels: 1,
            duration_ms: 400,
            loop_kind: SampleLoopKind::OneShot,
            bpm: None,
            key: None,
            integrated_lufs: Some(-10.0),
            peak_dbfs: Some(-0.5),
            instruments: tag_set(&["kick"]),
            genres: tag_set(&["techno"]),
            moods: BTreeSet::new(),
            custom_tags: BTreeSet::new(),
        },
        ScannedFileEntry {
            relative_path: "bass/sub_loop.wav".to_owned(),
            display_name: "Sub Loop".to_owned(),
            content_hash: hash_b,
            file_size_bytes: 180_000,
            modified_epoch_ms: 2_000,
            sample_rate_hz: 48_000,
            channels: 2,
            duration_ms: 4_000,
            loop_kind: SampleLoopKind::Loop,
            bpm: Some(126.0),
            key: Some(MusicalKey::new(5, MusicalMode::Minor)?),
            integrated_lufs: Some(-12.0),
            peak_dbfs: Some(-1.0),
            instruments: tag_set(&["bass"]),
            genres: tag_set(&["house"]),
            moods: tag_set(&["dark"]),
            custom_tags: BTreeSet::new(),
        },
    ];

    let report_1 = state.incremental_scan(&initial);
    assert_eq!(report_1.added.len(), 2);
    assert_eq!(
        report_1.deduplicated_paths,
        vec!["drums/kick_01_duplicate.wav"]
    );
    assert!(report_1.marked_missing.is_empty());

    let kick_id = report_1.added[0];
    let bass_id = report_1.added[1];
    assert!(state.set_favorite(kick_id, true));
    assert!(state.set_rating(kick_id, 5)?);

    let second = vec![ScannedFileEntry {
        relative_path: "drums/kick_01.wav".to_owned(),
        display_name: "Kick 01".to_owned(),
        content_hash: hash_a,
        file_size_bytes: 50_000,
        modified_epoch_ms: 1_000,
        sample_rate_hz: 48_000,
        channels: 1,
        duration_ms: 400,
        loop_kind: SampleLoopKind::OneShot,
        bpm: None,
        key: None,
        integrated_lufs: Some(-10.0),
        peak_dbfs: Some(-0.5),
        instruments: tag_set(&["kick"]),
        genres: tag_set(&["techno"]),
        moods: BTreeSet::new(),
        custom_tags: BTreeSet::new(),
    }];

    let report_2 = state.incremental_scan(&second);
    assert_eq!(report_2.skipped_unchanged, 1);
    assert_eq!(report_2.marked_missing, vec![bass_id]);
    assert!(state.get_record(bass_id).is_some_and(|r| r.missing));

    let third = vec![ScannedFileEntry {
        relative_path: "drums/renamed_kick_01.wav".to_owned(),
        display_name: "Renamed Kick 01".to_owned(),
        content_hash: hash_a,
        file_size_bytes: 50_000,
        modified_epoch_ms: 1_500,
        sample_rate_hz: 48_000,
        channels: 1,
        duration_ms: 400,
        loop_kind: SampleLoopKind::OneShot,
        bpm: None,
        key: None,
        integrated_lufs: Some(-10.0),
        peak_dbfs: Some(-0.5),
        instruments: tag_set(&["kick"]),
        genres: tag_set(&["techno"]),
        moods: BTreeSet::new(),
        custom_tags: tag_set(&["moved"]),
    }];

    let report_3 = state.incremental_scan(&third);
    assert_eq!(report_3.updated, vec![kick_id]);
    assert!(report_3.added.is_empty());
    let moved_record = state.get_record(kick_id);
    assert!(moved_record.is_some_and(|r| {
        r.relative_path == "drums/renamed_kick_01.wav"
            && r.favorite
            && r.rating == 5
            && !r.missing
            && r.custom_tags.contains("punchy")
            && r.custom_tags.contains("moved")
    }));
    Ok(())
}

#[test]
fn hash_relink_signature_relink_ambiguity_guard_and_missing_report() -> Result<(), SoundLibraryError>
{
    let mut state = SoundLibraryState::new();

    let mut rec_hash = make_record(1, "Chord Loop", "old/chords.wav");
    rec_hash.missing = true;
    state.upsert_record(rec_hash)?;

    let mut rec_sig = make_record(2, "Snare Hit", "old/snare.wav");
    rec_sig.duration_ms = 650;
    rec_sig.sample_rate_hz = 44_100;
    rec_sig.channels = 1;
    rec_sig.file_size_bytes = 57_330;
    rec_sig.missing = true;
    state.upsert_record(rec_sig)?;

    let mut rec_ambig = make_record(3, "Hat Hit", "old/hat_orig.wav");
    rec_ambig.duration_ms = 300;
    rec_ambig.sample_rate_hz = 48_000;
    rec_ambig.channels = 1;
    rec_ambig.file_size_bytes = 28_800;
    rec_ambig.missing = true;
    state.upsert_record(rec_ambig)?;

    let mut rec_gone = make_record(4, "Lost Vocal", "old/vocal.wav");
    rec_gone.duration_ms = 9_999;
    rec_gone.missing = true;
    state.upsert_record(rec_gone)?;

    let candidates = vec![
        RelinkCandidate {
            relative_path: "archive/moved_chords.wav".to_owned(),
            content_hash: hash_from_u64(1),
            file_size_bytes: 128_016,
            modified_epoch_ms: 1_800_000_000_000,
            sample_rate_hz: 48_000,
            channels: 2,
            duration_ms: 2_000,
        },
        RelinkCandidate {
            relative_path: "kits/reencoded_snare.wav".to_owned(),
            content_hash: hash_from_u64(999),
            file_size_bytes: 57_330,
            modified_epoch_ms: 1_800_000_000_100,
            sample_rate_hz: 44_100,
            channels: 1,
            duration_ms: 650,
        },
        RelinkCandidate {
            relative_path: "kits/hat_a.wav".to_owned(),
            content_hash: hash_from_u64(888),
            file_size_bytes: 28_800,
            modified_epoch_ms: 1_800_000_000_200,
            sample_rate_hz: 48_000,
            channels: 1,
            duration_ms: 300,
        },
        RelinkCandidate {
            relative_path: "kits/hat_b.wav".to_owned(),
            content_hash: hash_from_u64(889),
            file_size_bytes: 28_800,
            modified_epoch_ms: 1_800_000_000_201,
            sample_rate_hz: 48_000,
            channels: 1,
            duration_ms: 300,
        },
    ];

    let report = state.relink_missing(&candidates);
    assert_eq!(report.relinked.len(), 2);
    assert_eq!(report.relinked[0].sample_id, SampleId(1));
    assert_eq!(report.relinked[0].new_path, "archive/moved_chords.wav");
    assert_eq!(
        report.relinked[0].reason,
        RelinkMatchReason::ExactContentHash
    );
    assert_eq!(report.relinked[1].sample_id, SampleId(2));
    assert_eq!(report.relinked[1].new_path, "kits/reencoded_snare.wav");
    assert_eq!(report.relinked[1].reason, RelinkMatchReason::SignatureMatch);

    assert_eq!(report.ambiguous_skipped, vec![SampleId(3)]);
    assert_eq!(report.still_missing.len(), 2);
    assert_eq!(report.still_missing[0].sample_id, SampleId(3));
    assert_eq!(report.still_missing[1].sample_id, SampleId(4));

    assert!(state.get_record(SampleId(1)).is_some_and(|r| !r.missing));
    assert!(state.get_record(SampleId(2)).is_some_and(|r| !r.missing));
    assert!(state.get_record(SampleId(3)).is_some_and(|r| r.missing));
    assert!(state.get_record(SampleId(4)).is_some_and(|r| r.missing));
    Ok(())
}

#[test]
fn project_extra_fields_roundtrip_and_backward_compatibility()
-> Result<(), Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("SoundLibraryTest")?;
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    let mut project = Project::new(name, timebase);
    let empty_loaded = SoundLibraryState::load_from_project_extra(&project.extra_fields)?;
    assert!(empty_loaded.is_empty());
    assert_eq!(empty_loaded.schema_version, SOUND_LIBRARY_SCHEMA_VERSION);

    let mut state = SoundLibraryState::new();
    let mut rec = make_record(1, "Piano Chords", "keys/piano_chords.wav");
    rec.favorite = true;
    rec.key = Some(MusicalKey::new(7, MusicalMode::Minor)?);
    state.upsert_record(rec)?;
    state.upsert_smart_collection(SmartCollection {
        id: "favs".to_owned(),
        name: "Favorites".to_owned(),
        query: LibraryQuery {
            favorites_only: true,
            ..LibraryQuery::default()
        },
        pinned: true,
    })?;

    state.save_to_project_extra(&mut project.extra_fields)?;
    assert!(project.extra_fields.contains_key(SOUND_LIBRARY_EXTRA_KEY));

    let restored = SoundLibraryState::load_from_project_extra(&project.extra_fields)?;
    assert_eq!(restored, state);
    assert_eq!(
        restored.evaluate_smart_collection("favs")?.sample_ids,
        vec![SampleId(1)]
    );

    let mut minimal_extra = BTreeMap::new();
    minimal_extra.insert(
        SOUND_LIBRARY_EXTRA_KEY.to_owned(),
        serde_json::json!({
            "schema_version": SOUND_LIBRARY_SCHEMA_VERSION,
            "next_sample_id": 2,
            "records": {
                "1": serde_json::to_value(state.get_record(SampleId(1)))?
            }
        }),
    );
    let rebuilt = SoundLibraryState::load_from_project_extra(&minimal_extra)?;
    assert_eq!(rebuilt.len(), 1);
    assert!(rebuilt.favorites.contains(&SampleId(1)));
    assert!(
        rebuilt
            .by_key
            .contains_key(&MusicalKey::new(7, MusicalMode::Minor)?)
    );

    let mut bad_version_extra = BTreeMap::new();
    bad_version_extra.insert(
        SOUND_LIBRARY_EXTRA_KEY.to_owned(),
        serde_json::json!({
            "schema_version": 99,
            "next_sample_id": 1,
            "records": {}
        }),
    );
    let err = SoundLibraryState::load_from_project_extra(&bad_version_extra);
    assert!(matches!(
        err,
        Err(SoundLibraryError::UnsupportedSchemaVersion {
            found: Some(99),
            supported: 1
        })
    ));
    Ok(())
}

#[test]
fn atomic_json_file_roundtrip_and_validation_boundaries() -> Result<(), SoundLibraryError> {
    let mut state = SoundLibraryState::new();
    state.upsert_record(make_record(1, "Bassline", "bass/line.wav"))?;
    state.upsert_record(make_record(2, "Pad", "pads/pad.wav"))?;

    let unique = format!(
        "unbound_sound_library_test_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let dir = std::env::temp_dir().join(unique);
    fs::create_dir_all(&dir).map_err(|source| SoundLibraryError::AtomicWrite {
        target: dir.clone(),
        source,
    })?;
    let file_path = dir.join("sound_library.json");

    state.save_atomic_json(&file_path)?;
    let loaded = SoundLibraryState::load_atomic_json(&file_path)?;
    assert_eq!(loaded, state);

    state.remove_record(SampleId(2));
    state.save_atomic_json(&file_path)?;
    let overwritten = SoundLibraryState::load_atomic_json(&file_path)?;
    assert_eq!(overwritten.len(), 1);
    assert!(overwritten.get_record(SampleId(2)).is_none());

    let _ = fs::remove_dir_all(&dir);

    let mut invalid_bpm = make_record(10, "Bad BPM", "bad/bpm.wav");
    invalid_bpm.bpm = Some(f32::NAN);
    assert!(matches!(
        state.upsert_record(invalid_bpm),
        Err(SoundLibraryError::InvalidBpm { .. })
    ));

    let mut invalid_rating = make_record(11, "Bad Rating", "bad/rating.wav");
    invalid_rating.rating = 6;
    assert!(matches!(
        state.upsert_record(invalid_rating),
        Err(SoundLibraryError::InvalidRating { rating: 6 })
    ));

    let mut invalid_key = make_record(12, "Bad Key", "bad/key.wav");
    invalid_key.key = Some(MusicalKey {
        pitch_class: 12,
        mode: MusicalMode::Major,
    });
    assert!(matches!(
        state.upsert_record(invalid_key),
        Err(SoundLibraryError::InvalidPitchClass { pitch_class: 12 })
    ));

    let mut zero_sr = make_record(13, "Zero SR", "bad/sr.wav");
    zero_sr.sample_rate_hz = 0;
    assert!(matches!(
        state.upsert_record(zero_sr),
        Err(SoundLibraryError::InvalidSampleRate { sample_rate_hz: 0 })
    ));

    let mut empty_path = make_record(14, "No Path", "   ");
    empty_path.relative_path = "   ".to_owned();
    assert!(matches!(
        state.upsert_record(empty_path),
        Err(SoundLibraryError::EmptyRelativePath)
    ));
    Ok(())
}
