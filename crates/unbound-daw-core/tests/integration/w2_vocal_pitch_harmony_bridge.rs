use unbound_daw_core::NonEmptyString;
use unbound_daw_core::harmony_assistant::{
    HarmonyAssistantState, KeyMode, KeySignature, store_harmony_assistant_state,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_fx::PitchClass;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};
use unbound_daw_core::vocal_harmony_align_planner::{BlobSegmentConfig, PitchAnalysisConfig};
use unbound_daw_core::vocal_harmony_model::{
    HarmonyDriveMode, VOCAL_HARMONY_SCHEMA_KEY, VocalHarmonyStudioState,
};
use unbound_daw_core::vocal_pitch_blob_model::{
    VOCAL_PITCH_HARMONY_SCHEMA_KEY, VocalPitchHarmonyDocument,
};
use unbound_daw_core::vocal_pitch_harmony_studio_bridge::{
    DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ, VocalPitchHarmonyEdit, VocalPitchHarmonyHistory,
    analyze_track_pcm_to_blobs, load_or_default_vocal_pitch_harmony_project,
    load_vocal_studio_dual_keys, plan_document_scale_and_harmony,
    project_has_vocal_harmony_studio_extension, project_has_vocal_pitch_harmony_extension,
    read_scale_reference_from_harmony_assistant, run_multitrack_vocal_alignment_into_document,
    save_and_verify_vocal_pitch_harmony_project, save_and_verify_vocal_studio_dual_keys,
};
use unbound_daw_core::vocal_voice_leading::{
    ChordSpan, KeyContext, VoiceLeadingRequest, VoiceMode,
};

fn make_project() -> Project {
    let name = NonEmptyString::new("VocalBlobW2Core").expect("project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn synth_two_note_vocal(sample_rate: u32, offset_samples: usize) -> Vec<f32> {
    let sr = f64::from(sample_rate);
    let total = (sample_rate as usize) * 2;
    let mut out = vec![0.0_f32; total];
    let n1_start = offset_samples.min(total);
    let n1_end = (offset_samples + (sample_rate as usize) / 2).min(total);
    let n2_start = (offset_samples + (sample_rate as usize) * 3 / 5).min(total);
    let n2_end = (offset_samples + (sample_rate as usize) * 11 / 10).min(total);

    for (i, sample) in out.iter_mut().enumerate().take(n1_end).skip(n1_start) {
        let t = (i - n1_start) as f64 / sr;
        *sample = (0.55 * (2.0 * std::f64::consts::PI * 265.0 * t).sin()) as f32;
    }
    for (i, sample) in out.iter_mut().enumerate().take(n2_end).skip(n2_start) {
        let t = (i - n2_start) as f64 / sr;
        *sample = (0.55 * (2.0 * std::f64::consts::PI * 334.0 * t).sin()) as f32;
    }
    out
}

#[test]
fn w2_vocal_pitch_harmony_persistence_undo_redo_and_sibling_isolation() {
    let mut project = make_project();
    project.extra_fields.insert(
        "vocal_pitch_v1".to_owned(),
        serde_json::json!({"legacy": true}),
    );
    project.extra_fields.insert(
        "vocal_harmony_studio_v1".to_owned(),
        serde_json::json!({"choir_voices": 8}),
    );

    assert!(!project_has_vocal_pitch_harmony_extension(&project));
    let mut doc = load_or_default_vocal_pitch_harmony_project(&project).expect("default doc");
    let mut history = VocalPitchHarmonyHistory::default();

    let track_id = TrackId::new(10);
    let pcm = synth_two_note_vocal(DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ, 2400);
    let blobs = analyze_track_pcm_to_blobs(
        track_id,
        &pcm,
        DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ,
        &PitchAnalysisConfig::default(),
        &BlobSegmentConfig::default(),
        100,
    )
    .expect("analyze pcm");
    assert!(!blobs.is_empty());

    let changed = history
        .apply_edit(
            &mut doc,
            VocalPitchHarmonyEdit::ReplaceTrackBlobs {
                track_id,
                blobs: blobs.clone(),
            },
        )
        .expect("replace blobs");
    assert!(changed);
    assert!(history.can_undo());

    let first_blob_id = blobs[0].blob_id;
    let orig_target = doc.blobs_by_track[&track_id][0].target_midi_cents;
    let shifted_target = orig_target + 100;

    assert!(
        history
            .apply_edit(
                &mut doc,
                VocalPitchHarmonyEdit::AdjustBlobPitchCents {
                    track_id,
                    blob_id: first_blob_id,
                    target_midi_cents: shifted_target,
                },
            )
            .expect("adjust pitch")
    );
    assert_eq!(
        doc.blobs_by_track[&track_id][0].target_midi_cents,
        shifted_target
    );

    assert!(history.undo(&mut doc));
    assert_eq!(
        doc.blobs_by_track[&track_id][0].target_midi_cents,
        orig_target
    );
    assert!(history.can_redo());

    assert!(history.redo(&mut doc));
    assert_eq!(
        doc.blobs_by_track[&track_id][0].target_midi_cents,
        shifted_target
    );

    let fp = save_and_verify_vocal_pitch_harmony_project(&mut project, &doc).expect("save doc");
    assert!(project_has_vocal_pitch_harmony_extension(&project));
    assert!(
        project
            .extra_fields
            .contains_key(VOCAL_PITCH_HARMONY_SCHEMA_KEY)
    );
    assert_eq!(
        project.extra_fields.get("vocal_pitch_v1"),
        Some(&serde_json::json!({"legacy": true}))
    );
    assert_eq!(
        project.extra_fields.get("vocal_harmony_studio_v1"),
        Some(&serde_json::json!({"choir_voices": 8}))
    );

    let reloaded = load_or_default_vocal_pitch_harmony_project(&project).expect("reload");
    assert_eq!(reloaded.canonical_fingerprint(), fp);
}

#[test]
fn w2_vocal_multitrack_alignment_and_harmony_assistant_readonly_bridge() {
    let mut project = make_project();
    let ha_state = HarmonyAssistantState {
        key: KeySignature::new(PitchClass::D, KeyMode::NaturalMinor),
        ..HarmonyAssistantState::default()
    };
    store_harmony_assistant_state(&mut project, &ha_state).expect("store harmony assistant");

    let scale_ref = read_scale_reference_from_harmony_assistant(&project).expect("read scale ref");
    assert_eq!(scale_ref.0, PitchClass::D.semitone());
    assert_ne!(scale_ref.1, 0);

    let mut doc = VocalPitchHarmonyDocument::default();
    doc.macro_ctrl.root_pc = scale_ref.0;
    doc.macro_ctrl.scale_mask_12 = scale_ref.1;
    doc.voices[0].enabled = true;
    doc.voices[1].enabled = true;

    let guide_id = TrackId::new(1);
    let dub_id = TrackId::new(2);
    let guide_pcm = synth_two_note_vocal(DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ, 2400);
    let dub_pcm = synth_two_note_vocal(DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ, 5280);

    let blobs = analyze_track_pcm_to_blobs(
        guide_id,
        &guide_pcm,
        DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ,
        &PitchAnalysisConfig::default(),
        &BlobSegmentConfig::default(),
        1,
    )
    .expect("analyze guide");
    doc.blobs_by_track.insert(guide_id, blobs);

    let arrangement = plan_document_scale_and_harmony(&doc, guide_id);
    assert!(!arrangement.lead_corrected_cents.is_empty());
    assert!(!arrangement.voice_tracks[0].is_empty());
    assert!(!arrangement.voice_tracks[1].is_empty());

    let align_plan = run_multitrack_vocal_alignment_into_document(
        &mut doc,
        guide_id,
        &guide_pcm,
        dub_id,
        &dub_pcm,
        DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ,
        &PitchAnalysisConfig::default(),
    )
    .expect("multitrack align");
    assert!(!align_plan.anchors.is_empty());
    assert_eq!(doc.align_cfg.guide_track_id, Some(guide_id));
    assert!(doc.align_cfg.follow_track_ids.contains(&dub_id));
    assert!(doc.validate().is_ok());
}

#[test]
fn w2_vocal_studio_unified_undo_redo_choir_satb_and_dual_key_persistence() {
    let mut project = make_project();
    assert!(!project_has_vocal_pitch_harmony_extension(&project));
    assert!(!project_has_vocal_harmony_studio_extension(&project));

    let mut doc = VocalPitchHarmonyDocument::default();
    let mut choir = VocalHarmonyStudioState::default();
    let mut history = VocalPitchHarmonyHistory::default();

    let track_id = TrackId::new(21);
    let pcm = synth_two_note_vocal(DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ, 2400);
    let blobs = analyze_track_pcm_to_blobs(
        track_id,
        &pcm,
        DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ,
        &PitchAnalysisConfig::default(),
        &BlobSegmentConfig::default(),
        500,
    )
    .expect("analyze pcm");
    assert!(!blobs.is_empty());

    assert!(
        history
            .apply_studio_edit(
                &mut doc,
                &mut choir,
                VocalPitchHarmonyEdit::ReplaceTrackBlobs {
                    track_id,
                    blobs: blobs.clone(),
                },
            )
            .expect("replace track blobs")
    );

    let mut custom_choir = choir.clone();
    custom_choir.dry_wet_q12 = 3072;
    custom_choir.drive_mode = HarmonyDriveMode::ScaleLock;
    if let Some(v0) = custom_choir.voices.get_mut(&0) {
        v0.enabled = true;
        v0.interval_semitones = 4;
    }
    if let Some(v1) = custom_choir.voices.get_mut(&1) {
        v1.enabled = true;
        v1.interval_semitones = 7;
    }
    assert!(
        history
            .apply_studio_edit(
                &mut doc,
                &mut choir,
                VocalPitchHarmonyEdit::UpdateChoirHarmonyState(custom_choir.clone()),
            )
            .expect("update choir harmony state")
    );
    assert_eq!(choir.dry_wet_q12, 3072);
    assert_eq!(history.undo_depth(), 2);

    let c_major_mask: u16 = (1 << 0) | (1 << 4) | (1 << 7);
    let g_major_mask: u16 = (1 << 7) | (1 << 11) | (1 << 2);
    let satb_request = VoiceLeadingRequest::new(
        VoiceMode::EightPartChoir,
        vec![
            ChordSpan::new(Tick::new(0), Tick::new(960), 0, c_major_mask),
            ChordSpan::new(Tick::new(960), Tick::new(1920), 7, g_major_mask),
        ],
    )
    .with_key(KeyContext::new(0, false));

    assert!(
        history
            .apply_studio_edit(
                &mut doc,
                &mut choir,
                VocalPitchHarmonyEdit::ApplySatbVoiceLeading {
                    request: satb_request,
                    lead_reference_midi: 60,
                },
            )
            .expect("apply satb voice leading")
    );
    assert_eq!(choir.drive_mode, HarmonyDriveMode::AutoSatbSolver);
    assert_eq!(choir.effective_audible_slots().len(), 8);
    assert_eq!(history.undo_depth(), 3);

    let post_satb_choir_fp = choir.fingerprint_fnv1a_64().expect("satb choir fp");
    assert!(history.undo_studio(&mut doc, &mut choir));
    assert_eq!(choir.drive_mode, HarmonyDriveMode::ScaleLock);
    assert_eq!(choir.dry_wet_q12, 3072);

    assert!(history.undo_studio(&mut doc, &mut choir));
    assert_eq!(choir.dry_wet_q12, 2048);

    assert!(history.redo_studio(&mut doc, &mut choir));
    assert_eq!(choir.dry_wet_q12, 3072);

    assert!(history.redo_studio(&mut doc, &mut choir));
    assert_eq!(
        choir.fingerprint_fnv1a_64().expect("redone choir fp"),
        post_satb_choir_fp
    );

    let digest = save_and_verify_vocal_studio_dual_keys(&mut project, &doc, &choir)
        .expect("dual-key save and FNV-1a verify");
    assert!(project_has_vocal_pitch_harmony_extension(&project));
    assert!(project_has_vocal_harmony_studio_extension(&project));
    assert!(
        project
            .extra_fields
            .contains_key(VOCAL_PITCH_HARMONY_SCHEMA_KEY)
    );
    assert!(project.extra_fields.contains_key(VOCAL_HARMONY_SCHEMA_KEY));

    let (reloaded_doc, reloaded_choir) =
        load_vocal_studio_dual_keys(&project).expect("dual-key reload");
    assert_eq!(
        reloaded_doc.canonical_fingerprint(),
        digest.pitch_harmony_fnv1a
    );
    assert_eq!(
        reloaded_choir
            .fingerprint_fnv1a_64()
            .expect("reloaded choir fp"),
        digest.choir_harmony_fnv1a
    );
}
