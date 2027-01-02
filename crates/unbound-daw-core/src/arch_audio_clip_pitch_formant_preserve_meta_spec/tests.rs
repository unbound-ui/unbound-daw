use super::{
    ClipId, ConflictResolutionPolicy, ContentProfile, EvaluationPolicy, FormantEnvelopePoint,
    FormantPreserveMode, FormantPreset, MetadataAuditSeverity, PhaseCoherenceMode, PitchAlgorithm,
    PitchFormantError, PitchFormantMeta, PitchFormantRegistry, PresetId, QualityTier,
    SpectralRangeHz, TrackId, TransientHandling, WindowSpec, cents_to_ratio, diff_snapshots,
    resolve_meta_with_policy,
};

fn must_clip(s: &str) -> ClipId {
    match ClipId::new(s) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外的片段标识错误: {e}");
            loop {}
        }
    }
}

fn must_track(s: &str) -> TrackId {
    match TrackId::new(s) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外的轨道标识错误: {e}");
            loop {}
        }
    }
}

fn must_preset(s: &str) -> PresetId {
    match PresetId::new(s) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外的预设标识错误: {e}");
            loop {}
        }
    }
}

#[test]
fn test_identifier_and_value_validation() {
    assert!(matches!(
        ClipId::new("   "),
        Err(PitchFormantError::EmptyIdentifier { .. })
    ));
    assert!(matches!(
        TrackId::new(""),
        Err(PitchFormantError::EmptyIdentifier { .. })
    ));
    assert!(matches!(
        PresetId::new("\t"),
        Err(PitchFormantError::EmptyIdentifier { .. })
    ));

    let ratio_oct = cents_to_ratio(1200);
    assert!((ratio_oct - 2.0).abs() < 1e-9);
    let ratio_down = cents_to_ratio(-1200);
    assert!((ratio_down - 0.5).abs() < 1e-9);

    assert!(WindowSpec::new(1000, 250).is_err());
    assert!(WindowSpec::new(2048, 0).is_err());
    assert!(WindowSpec::new(2048, 4096).is_err());
    assert!(WindowSpec::new(2048, 512).is_ok());

    assert!(SpectralRangeHz::new(0, 4000, 48_000).is_err());
    assert!(SpectralRangeHz::new(4000, 25_000, 48_000).is_err());
    let band = SpectralRangeHz::new(250, 4500, 48_000);
    assert!(band.is_ok());
    if let Ok(b) = band {
        assert_eq!(b.bandwidth_hz(), 4250);
    }
}

#[test]
fn test_preset_and_clip_lifecycle_with_lock_guard() {
    let mut reg = PitchFormantRegistry::new(EvaluationPolicy::studio_default());
    let preset = FormantPreset {
        preset_id: must_preset("preset-vocal-warm"),
        name: "温暖主唱".to_string(),
        content_profile: ContentProfile::VocalSolo,
        algorithm: PitchAlgorithm::ElastiquePro,
        quality_tier: QualityTier::HighFidelityOffline,
        formant_mode: FormantPreserveMode::FullPreserve,
        formant_shift_cents: -120,
        preserve_strength_bps: 9_500,
        transient_handling: TransientHandling::PreserveSoft,
        phase_coherence: PhaseCoherenceMode::PeakLocked,
        stereo_link_bps: 10_000,
    };
    assert!(reg.register_preset(preset.clone()).is_ok());
    assert!(matches!(
        reg.register_preset(preset),
        Err(PitchFormantError::DuplicatePresetId { .. })
    ));

    let clip_id = must_clip("clip-vocal-01");
    let meta = PitchFormantMeta::new_default(
        clip_id.clone(),
        must_track("track-lead"),
        0,
        96_000,
        48_000,
        ContentProfile::VocalSolo,
    );
    assert!(meta.is_ok());
    if let Ok(m) = meta {
        assert!(reg.register_clip(m).is_ok());
    }

    assert!(
        reg.apply_preset_to_clip(&clip_id, &must_preset("preset-vocal-warm"))
            .is_ok()
    );
    if let Some(c) = reg.get_clip(&clip_id) {
        assert_eq!(c.algorithm, PitchAlgorithm::ElastiquePro);
        assert_eq!(c.formant_shift_cents, -120);
        assert_eq!(c.revision, 2);
    } else {
        assert!(false, "应当能够读取已注册片段");
    }

    assert!(reg.set_clip_locked(&clip_id, true).is_ok());
    assert!(matches!(
        reg.update_pitch_and_formant(&clip_id, 500, FormantPreserveMode::FullPreserve, 0, 10_000),
        Err(PitchFormantError::ClipLocked { .. })
    ));
    assert!(matches!(
        reg.remove_clip(&clip_id),
        Err(PitchFormantError::ClipLocked { .. })
    ));
    assert!(reg.set_clip_locked(&clip_id, false).is_ok());
    assert!(reg.remove_clip(&clip_id).is_ok());
    assert_eq!(reg.clip_count(), 0);
}

#[test]
fn test_envelope_interpolation_and_boundaries() {
    let mut reg = PitchFormantRegistry::new(EvaluationPolicy::studio_default());
    let clip_id = must_clip("clip-env-01");
    let meta = PitchFormantMeta::new_default(
        clip_id.clone(),
        must_track("track-vox"),
        10_000,
        110_000,
        48_000,
        ContentProfile::SpeechDialogue,
    );
    if let Ok(m) = meta {
        assert!(reg.register_clip(m).is_ok());
    }

    let p0 = FormantEnvelopePoint {
        frame_offset: 0,
        formant_shift_cents: 0,
        preserve_strength_bps: 10_000,
        curve_tension_bps: 0,
    };
    let p1 = FormantEnvelopePoint {
        frame_offset: 100_000,
        formant_shift_cents: 400,
        preserve_strength_bps: 6_000,
        curve_tension_bps: 0,
    };
    assert!(reg.add_envelope_point(&clip_id, p0).is_ok());
    assert!(reg.add_envelope_point(&clip_id, p1).is_ok());
    assert!(matches!(
        reg.add_envelope_point(&clip_id, p0),
        Err(PitchFormantError::DuplicateEnvelopeFrame { .. })
    ));
    assert!(matches!(
        reg.add_envelope_point(
            &clip_id,
            FormantEnvelopePoint {
                frame_offset: 100_001,
                formant_shift_cents: 0,
                preserve_strength_bps: 5_000,
                curve_tension_bps: 0,
            }
        ),
        Err(PitchFormantError::EnvelopeFrameOutOfRange { .. })
    ));

    if let Some(c) = reg.get_clip(&clip_id) {
        let mid = c.evaluate_envelope_at(50_000);
        assert_eq!(mid, (200, 8_000));
    } else {
        assert!(false, "应当找到包络片段");
    }
}

#[test]
fn test_policy_resolution_clamping_and_reject() {
    let mut meta = match PitchFormantMeta::new_default(
        must_clip("clip-res-01"),
        must_track("track-synth"),
        0,
        48_000,
        48_000,
        ContentProfile::VocalSolo,
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "创建默认元数据失败: {e}");
            return;
        }
    };
    meta.algorithm = PitchAlgorithm::TimeDomainResample;
    meta.formant_mode = FormantPreserveMode::LockedHzAnchor;
    meta.anchor_freq_hz = Some(1200);
    meta.pitch_shift_cents = 3000;
    meta.formant_shift_cents = 1500;
    meta.preserve_strength_bps = 10_000;

    let clamp_policy = EvaluationPolicy::studio_default();
    let plan = resolve_meta_with_policy(&meta, &clamp_policy);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.effective_algorithm, PitchAlgorithm::PsolaVoice);
        assert_eq!(p.effective_pitch_cents, 2400);
        assert_eq!(p.effective_formant_cents, 1200);
        assert_eq!(p.effective_stereo_link_bps, 0);
        assert!(!p.adjustments_zh.is_empty());
    }

    let strict_policy = EvaluationPolicy::strict_broadcast();
    assert_eq!(
        strict_policy.conflict_policy,
        ConflictResolutionPolicy::RejectOnConflict
    );
    assert!(matches!(
        resolve_meta_with_policy(&meta, &strict_policy),
        Err(PitchFormantError::UnsupportedFormantAlgorithm { .. })
    ));
}

#[test]
fn test_audit_snapshot_verify_and_diff() {
    let mut reg = PitchFormantRegistry::new(EvaluationPolicy::studio_default());
    let id_a = must_clip("clip-a");
    let id_b = must_clip("clip-b");

    if let Ok(mut m) = PitchFormantMeta::new_default(
        id_a.clone(),
        must_track("t1"),
        0,
        48_000,
        48_000,
        ContentProfile::VocalSolo,
    ) {
        m.pitch_shift_cents = 800;
        m.formant_mode = FormantPreserveMode::Disabled;
        m.preserve_strength_bps = 0;
        assert!(reg.register_clip(m).is_ok());
    }

    let snap_before = match reg.create_snapshot("基线快照") {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建快照失败: {e}");
            return;
        }
    };
    assert!(snap_before.verify().is_ok());

    let mut tampered = snap_before.clone();
    tampered.checksum = tampered.checksum.wrapping_add(1);
    assert!(matches!(
        tampered.verify(),
        Err(PitchFormantError::ChecksumMismatch { .. })
    ));

    if let Ok(m) = PitchFormantMeta::new_default(
        id_b.clone(),
        must_track("t2"),
        0,
        96_000,
        48_000,
        ContentProfile::PolyphonicMix,
    ) {
        assert!(reg.register_clip(m).is_ok());
    }
    assert!(
        reg.update_pitch_and_formant(&id_a, 800, FormantPreserveMode::FullPreserve, 0, 10_000)
            .is_ok()
    );

    let snap_after = match reg.create_snapshot("变更快照") {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建快照失败: {e}");
            return;
        }
    };
    let diff = diff_snapshots(&snap_before, &snap_after);
    assert!(diff.added_clips.contains(&id_b));
    assert!(diff.modified_clips.contains(&id_a));
    assert!(diff.removed_clips.is_empty());

    let report = reg.audit();
    assert_eq!(report.total_clips, 2);
    assert_eq!(report.critical_count, 0);
    assert!(report.render_summary_zh().contains("音频变调共振峰审计"));
    assert!(
        report
            .findings
            .iter()
            .all(|f| f.severity != MetadataAuditSeverity::Critical)
    );
}
