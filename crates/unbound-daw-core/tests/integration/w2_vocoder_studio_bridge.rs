use unbound_daw_core::NonEmptyString;
use unbound_daw_core::channel_vocoder_model::{
    AbSlot, BandCountPreset, CarrierSourceKind, VOCODER_EXTRA_FIELD_KEY, VocoderEngineMode,
    VocoderModelError, VocoderStudioState,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::vocoder_filterbank_planner::COMMERCIAL_VOCODER_PRESETS;
use unbound_daw_core::vocoder_studio_bridge::{
    DEFAULT_VOCODER_SAMPLE_RATE_HZ, VocoderStudioEdit, VocoderStudioHistory,
    apply_commercial_preset_to_studio, canonical_vocoder_fingerprint,
    load_or_default_vocoder_studio_project, load_vocoder_studio_with_corruption_fallback,
    plan_studio_filterbank, predict_studio_formant_curve, project_has_vocoder_studio_extension,
    save_and_verify_vocoder_studio_project, verify_studio_lpc_autocorr,
};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("VocoderW2CoreBridge").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn vocoder_presets_and_planner_bridge_cover_all_24_presets() {
    assert_eq!(COMMERCIAL_VOCODER_PRESETS.len(), 24);
    for preset in COMMERCIAL_VOCODER_PRESETS {
        let mut studio = VocoderStudioState::default();
        let applied = apply_commercial_preset_to_studio(&mut studio, preset.id);
        assert!(applied.is_some());
        assert_eq!(studio.active_engine().active_preset_id, preset.id);

        let plan = plan_studio_filterbank(&studio, DEFAULT_VOCODER_SAMPLE_RATE_HZ);
        assert_eq!(
            plan.active_bands,
            studio.active_engine().band_count.as_usize()
        );
        for i in 1..plan.active_bands {
            assert!(plan.bands[i].center_hz > plan.bands[i - 1].center_hz);
        }

        let formant_curve = predict_studio_formant_curve(&studio, DEFAULT_VOCODER_SAMPLE_RATE_HZ);
        assert!(formant_curve.iter().all(|v| v.is_finite()));
    }

    let studio = VocoderStudioState::default();
    let autocorr = [
        1.0, 0.72, 0.41, 0.12, -0.08, -0.11, -0.05, 0.02, 0.04, 0.02, 0.0, -0.01, -0.01, 0.0, 0.0,
        0.0, 0.0,
    ];
    let lpc = verify_studio_lpc_autocorr(&studio, &autocorr, 48_000.0);
    assert!(lpc.is_strictly_stable);
    assert!(lpc.max_abs_reflection < 1.0);
}

#[test]
fn vocoder_history_undo_redo_and_ab_slot_roundtrip() {
    let mut studio = VocoderStudioState::default();
    let mut history = VocoderStudioHistory::default();
    let fp0 = canonical_vocoder_fingerprint(&studio).expect("fp0");

    assert!(
        history
            .apply_edit(
                &mut studio,
                VocoderStudioEdit::SetMode(VocoderEngineMode::LpcTalkbox)
            )
            .expect("set mode")
    );
    assert!(
        history
            .apply_edit(
                &mut studio,
                VocoderStudioEdit::SetBandGainDb {
                    band_index: 6,
                    gain_db: 7.5,
                },
            )
            .expect("set gain")
    );
    assert!(
        history
            .apply_edit(
                &mut studio,
                VocoderStudioEdit::SetCarrierSource(CarrierSourceKind::ExternalSidechain),
            )
            .expect("set carrier")
    );
    assert!(
        history
            .apply_edit(&mut studio, VocoderStudioEdit::CopyActiveToInactive)
            .expect("copy a->b")
    );
    assert!(
        history
            .apply_edit(&mut studio, VocoderStudioEdit::SwitchAbSlot(AbSlot::SlotB))
            .expect("switch b")
    );
    assert!(
        history
            .apply_edit(
                &mut studio,
                VocoderStudioEdit::SetBandCount(BandCountPreset::Bands16)
            )
            .expect("set bands")
    );
    assert_eq!(history.undo_depth(), 6);
    assert_eq!(studio.active_slot, AbSlot::SlotB);
    assert_eq!(studio.active_engine().band_count, BandCountPreset::Bands16);

    while history.can_undo() {
        assert!(history.undo(&mut studio));
    }
    assert_eq!(
        canonical_vocoder_fingerprint(&studio).expect("fp_back"),
        fp0
    );
    assert_eq!(history.redo_depth(), 6);

    while history.can_redo() {
        assert!(history.redo(&mut studio));
    }
    assert_eq!(studio.active_slot, AbSlot::SlotB);
    assert_eq!(studio.active_engine().band_count, BandCountPreset::Bands16);
}

#[test]
fn vocoder_project_persistence_fnv1a_and_corruption_fallback() {
    let mut project = make_test_project();
    assert!(!project_has_vocoder_studio_extension(&project));

    let mut studio = VocoderStudioState::default();
    assert!(apply_commercial_preset_to_studio(&mut studio, 11).is_some());
    studio.active_engine_mut().bands[4].gain_db = 6.0;
    studio.active_engine_mut().bands[5].mute = true;
    studio.sanitize();

    let digest =
        save_and_verify_vocoder_studio_project(&mut project, &studio).expect("save and verify");
    assert!(project_has_vocoder_studio_extension(&project));

    let loaded = load_or_default_vocoder_studio_project(&project).expect("reload");
    assert_eq!(
        canonical_vocoder_fingerprint(&loaded).expect("loaded fp"),
        digest
    );
    assert_eq!(loaded, studio);

    if let Some(val) = project.extra_fields.get_mut(VOCODER_EXTRA_FIELD_KEY)
        && let Some(obj) = val.as_object_mut()
    {
        obj.insert("fnv1a_checksum".to_owned(), serde_json::json!(12345_u64));
    }
    let err = load_or_default_vocoder_studio_project(&project).expect_err("tampered checksum");
    assert!(matches!(err, VocoderModelError::ChecksumMismatch { .. }));

    let (fallback, recovered) = load_vocoder_studio_with_corruption_fallback(&project);
    assert!(recovered);
    assert_eq!(fallback, VocoderStudioState::default());
}
