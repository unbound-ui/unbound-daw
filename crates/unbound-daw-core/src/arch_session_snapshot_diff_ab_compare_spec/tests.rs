use std::collections::{BTreeMap, BTreeSet};

use super::{
    AbCompareEngine, AbSwitchConfig, BusId, BusSnapshot, ComparisonSlot, CrossfadeCurve,
    DiffCategory, DiffOpKind, DiffSeverity, DiffToleranceConfig, EqBandSnapshot, FaderSnapshot,
    InsertParamSnapshot, InsertSlotIndex, InsertSlotSnapshot, LoudnessEstimate, MasterSnapshot,
    PanMode, PanSnapshot, ParamId, PolarityState, RecallConflict, RecallScope, SampleFrame,
    ScopeBusFilter, ScopeTrackFilter, SendSlotIndex, SendSnapshot, SendTapPoint, SessionMetadata,
    SessionSnapshot, SnapshotId, SnapshotRegistry, SnapshotSpecError, SwitchPhase, TrackId,
    TrackKind, TrackRoutingSnapshot, TrackSnapshot, apply_scoped_recall, diff_snapshots,
    filter_patch_by_scope, invert_patch, merge_patches,
};

fn build_meta(name: &str, rev: u64, ts: u64) -> SessionMetadata {
    SessionMetadata {
        session_name: name.to_string(),
        sample_rate_hz: 48_000,
        tempo_bpm: 120.0,
        time_sig_num: 4,
        time_sig_den: 4,
        author: "混音师甲".to_string(),
        revision_number: rev,
        timestamp_epoch_ms: ts,
        notes: "初始参考".to_string(),
    }
}

fn build_param(id: &str, norm: f64) -> Result<(ParamId, InsertParamSnapshot), SnapshotSpecError> {
    let pid = ParamId::new(id)?;
    Ok((
        pid.clone(),
        InsertParamSnapshot {
            param_id: pid,
            normalized_value: norm,
            display_text: format!("{:.2}", norm),
            is_bypass_sensitive: false,
        },
    ))
}

fn build_insert(
    slot: u16,
    plugin_id: &str,
    plugin_name: &str,
    latency: u32,
    param_norm: f64,
) -> Result<(InsertSlotIndex, InsertSlotSnapshot), SnapshotSpecError> {
    let mut params = BTreeMap::new();
    let (pid, param) = build_param("threshold", param_norm)?;
    params.insert(pid, param);
    let idx = InsertSlotIndex(slot);
    Ok((
        idx,
        InsertSlotSnapshot {
            slot_index: idx,
            plugin_id: plugin_id.to_string(),
            plugin_name: plugin_name.to_string(),
            preset_name: "默认".to_string(),
            bypassed: false,
            mix_ratio: 1.0,
            latency_samples: latency,
            params,
        },
    ))
}

fn build_base_snapshot(id: &str) -> Result<SessionSnapshot, SnapshotSpecError> {
    let bus_fx = BusId::new("bus_reverb")?;
    let mut buses = BTreeMap::new();
    buses.insert(
        bus_fx.clone(),
        BusSnapshot {
            bus_id: bus_fx.clone(),
            name: "混响总线".to_string(),
            gain_db: -3.0,
            mute: false,
            solo: false,
            pan: PanSnapshot::default(),
            inserts: BTreeMap::new(),
            feed_track_ids: BTreeSet::new(),
        },
    );

    let t_vocal = TrackId::new("trk_vocal")?;
    let mut vocal_sends = BTreeMap::new();
    vocal_sends.insert(
        SendSlotIndex(0),
        SendSnapshot {
            slot_index: SendSlotIndex(0),
            target_bus_id: bus_fx.clone(),
            level_db: -12.0,
            pan: 0.0,
            tap_point: SendTapPoint::PostFader,
            enabled: true,
            follow_main_pan: true,
        },
    );
    let mut vocal_inserts = BTreeMap::new();
    let (ins_idx, ins_slot) = build_insert(0, "comp_v1", "光学压缩器", 64, 0.4)?;
    vocal_inserts.insert(ins_idx, ins_slot);
    let mut vocal_eq = BTreeMap::new();
    vocal_eq.insert(
        0,
        EqBandSnapshot {
            band_index: 0,
            enabled: true,
            freq_hz: 120.0,
            gain_db: -2.0,
            q_factor: 1.2,
        },
    );
    let mut vocal_tags = BTreeSet::new();
    vocal_tags.insert("vocal".to_string());

    let t_kick = TrackId::new("trk_kick")?;
    let mut kick_tags = BTreeSet::new();
    kick_tags.insert("drums".to_string());

    let mut tracks = BTreeMap::new();
    tracks.insert(
        t_vocal.clone(),
        TrackSnapshot {
            track_id: t_vocal,
            name: "主唱".to_string(),
            kind: TrackKind::Audio,
            color_tag: "#3B82F6".to_string(),
            display_order: 0,
            fader: FaderSnapshot::default(),
            pan: PanSnapshot::default(),
            routing: TrackRoutingSnapshot {
                input_source: "In 1".to_string(),
                output_bus_id: BusId::new("master")?,
                sidechain_source: None,
                delay_comp_samples: 0,
                group_ids: BTreeSet::new(),
            },
            sends: vocal_sends,
            inserts: vocal_inserts,
            eq_bands: vocal_eq,
            tags: vocal_tags,
        },
    );
    tracks.insert(
        t_kick.clone(),
        TrackSnapshot {
            track_id: t_kick,
            name: "底鼓".to_string(),
            kind: TrackKind::Audio,
            color_tag: "#EF4444".to_string(),
            display_order: 1,
            fader: FaderSnapshot {
                gain_db: -4.0,
                ..FaderSnapshot::default()
            },
            pan: PanSnapshot::default(),
            routing: TrackRoutingSnapshot {
                input_source: "In 2".to_string(),
                output_bus_id: BusId::new("master")?,
                sidechain_source: None,
                delay_comp_samples: 0,
                group_ids: BTreeSet::new(),
            },
            sends: BTreeMap::new(),
            inserts: BTreeMap::new(),
            eq_bands: BTreeMap::new(),
            tags: kick_tags,
        },
    );

    SessionSnapshot::new(
        SnapshotId::new(id)?,
        build_meta("演示工程", 1, 1_700_000_000_000),
        tracks,
        buses,
        MasterSnapshot::default(),
    )
}

#[test]
fn snapshot_validation_rejects_invalid_inputs() -> Result<(), SnapshotSpecError> {
    assert!(SnapshotId::new("   ").is_err());
    assert!(TrackId::new("").is_err());
    assert!(BusId::new(" ").is_err());
    assert!(ParamId::new("").is_err());

    let mut snap = build_base_snapshot("snap_bad")?;
    let vocal = TrackId::new("trk_vocal")?;
    if let Some(tr) = snap.tracks.get_mut(&vocal) {
        tr.fader.gain_db = f64::NAN;
    }
    assert!(snap.validate().is_err());

    let mut snap_rate = build_base_snapshot("snap_rate")?;
    snap_rate.metadata.sample_rate_hz = 1000;
    assert!(snap_rate.validate().is_err());

    let mut snap_pan = build_base_snapshot("snap_pan")?;
    if let Some(tr) = snap_pan.tracks.get_mut(&vocal) {
        tr.pan.pan_main = 1.5;
    }
    assert!(snap_pan.validate().is_err());
    Ok(())
}

#[test]
fn fingerprint_and_stats_are_deterministic() -> Result<(), SnapshotSpecError> {
    let a = build_base_snapshot("snap_a")?;
    let mut b = build_base_snapshot("snap_a")?;
    b.metadata.timestamp_epoch_ms += 9999;

    assert_ne!(a.fingerprint(), b.fingerprint());
    assert_eq!(
        a.fingerprint_with_options(true, false, false),
        b.fingerprint_with_options(true, false, false)
    );

    let stats = a.stats();
    assert_eq!(stats.track_count, 2);
    assert_eq!(stats.bus_count, 1);
    assert_eq!(stats.send_count, 1);
    assert_eq!(stats.insert_count, 1);
    assert_eq!(stats.insert_param_count, 1);
    assert_eq!(stats.eq_band_count, 1);
    assert_eq!(stats.max_latency_samples, 64);
    Ok(())
}

#[test]
fn diff_detects_mixer_send_insert_pan_changes() -> Result<(), SnapshotSpecError> {
    let src = build_base_snapshot("mix_v1")?;
    let mut dst = build_base_snapshot("mix_v2")?;
    let vocal = TrackId::new("trk_vocal")?;
    if let Some(tr) = dst.tracks.get_mut(&vocal) {
        tr.fader.gain_db = -2.5;
        tr.fader.polarity = PolarityState::Inverted;
        tr.pan.mode = PanMode::DualPan;
        tr.pan.pan_main = 0.35;
        if let Some(send) = tr.sends.get_mut(&SendSlotIndex(0)) {
            send.level_db = -8.0;
            send.tap_point = SendTapPoint::PreFader;
        }
        if let Some(ins) = tr.inserts.get_mut(&InsertSlotIndex(0)) {
            ins.bypassed = true;
            ins.latency_samples = 128;
            if let Some(param) = ins.params.get_mut(&ParamId::new("threshold")?) {
                param.normalized_value = 0.72;
            }
        }
        if let Some(band) = tr.eq_bands.get_mut(&0) {
            band.gain_db = 3.0;
        }
    }
    dst.master.limiter_enabled = true;
    dst.master.gain_db = -1.0;

    let patch = diff_snapshots(&src, &dst, &DiffToleranceConfig::default())?;
    assert!(!patch.is_empty());
    assert!(patch.summary.affected_tracks.contains(&vocal));
    assert!(patch.summary.by_category.contains_key(&DiffCategory::Fader));
    assert!(
        patch
            .summary
            .by_category
            .contains_key(&DiffCategory::Polarity)
    );
    assert!(patch.summary.by_category.contains_key(&DiffCategory::Pan));
    assert!(patch.summary.by_category.contains_key(&DiffCategory::Send));
    assert!(
        patch
            .summary
            .by_category
            .contains_key(&DiffCategory::InsertSlot)
    );
    assert!(
        patch
            .summary
            .by_category
            .contains_key(&DiffCategory::InsertParam)
    );
    assert!(
        patch
            .summary
            .by_category
            .contains_key(&DiffCategory::EqBand)
    );
    assert!(
        patch
            .summary
            .by_category
            .contains_key(&DiffCategory::Master)
    );

    let report = patch.format_summary_zh();
    assert!(report.contains("快照差异报告"));
    assert!(report.contains("mix_v1 -> mix_v2"));
    Ok(())
}

#[test]
fn diff_respects_tolerance_and_sample_rate_guard() -> Result<(), SnapshotSpecError> {
    let src = build_base_snapshot("tol_a")?;
    let mut dst = build_base_snapshot("tol_b")?;
    let vocal = TrackId::new("trk_vocal")?;
    if let Some(tr) = dst.tracks.get_mut(&vocal) {
        tr.fader.gain_db = 0.000_05;
    }
    let patch = diff_snapshots(&src, &dst, &DiffToleranceConfig::default())?;
    assert!(patch.is_empty());

    let mut wrong_sr = build_base_snapshot("sr_bad")?;
    wrong_sr.metadata.sample_rate_hz = 96_000;
    assert!(matches!(
        diff_snapshots(&src, &wrong_sr, &DiffToleranceConfig::default()),
        Err(SnapshotSpecError::SampleRateMismatch {
            source_hz: 48_000,
            target_hz: 96_000
        })
    ));
    Ok(())
}

#[test]
fn invert_and_merge_patches_cancel_out() -> Result<(), SnapshotSpecError> {
    let a = build_base_snapshot("p_a")?;
    let mut b = build_base_snapshot("p_b")?;
    let vocal = TrackId::new("trk_vocal")?;
    if let Some(tr) = b.tracks.get_mut(&vocal) {
        tr.fader.gain_db = -6.0;
    }
    let tol = DiffToleranceConfig::default();
    let forward = diff_snapshots(&a, &b, &tol)?;
    let inverse = invert_patch(&forward);
    assert_eq!(inverse.source_id, b.snapshot_id);
    assert_eq!(inverse.target_id, a.snapshot_id);
    assert_eq!(inverse.entries.len(), forward.entries.len());

    let merged = merge_patches(&forward, &inverse)?;
    assert!(merged.is_empty());
    assert_eq!(merged.summary.by_op.get(&DiffOpKind::Modified), None);

    let mismatched = diff_snapshots(&a, &a, &tol)?;
    assert!(matches!(
        merge_patches(&forward, &mismatched),
        Err(SnapshotSpecError::PatchFingerprintMismatch { .. })
    ));
    Ok(())
}

#[test]
fn recall_scope_filters_entries_and_applies_partially() -> Result<(), SnapshotSpecError> {
    let base = build_base_snapshot("rec_base")?;
    let mut cand = build_base_snapshot("rec_cand")?;
    let vocal = TrackId::new("trk_vocal")?;
    let kick = TrackId::new("trk_kick")?;
    if let Some(tr) = cand.tracks.get_mut(&vocal) {
        tr.fader.gain_db = -5.5;
        tr.pan.pan_main = -0.4;
        if let Some(s) = tr.sends.get_mut(&SendSlotIndex(0)) {
            s.level_db = -3.0;
        }
        if let Some(ins) = tr.inserts.get_mut(&InsertSlotIndex(0)) {
            ins.latency_samples = 256;
        }
    }
    if let Some(tr) = cand.tracks.get_mut(&kick) {
        tr.fader.gain_db = -1.0;
    }
    cand.master.gain_db = -2.0;

    let mut only_vocal = BTreeSet::new();
    only_vocal.insert(vocal.clone());
    let scope =
        RecallScope::levels_and_pan_only().with_tracks(ScopeTrackFilter::OnlyTracks(only_vocal));

    let tol = DiffToleranceConfig::default();
    let full = diff_snapshots(&base, &cand, &tol)?;
    let filtered = filter_patch_by_scope(&full, &scope);
    assert!(filtered.entries.iter().all(|e| {
        e.category == DiffCategory::Fader
            || e.category == DiffCategory::Pan
            || e.category == DiffCategory::MuteSolo
    }));

    let recalled = apply_scoped_recall(&base, &cand, &scope, &tol)?;
    let out = recalled.resulting_snapshot;
    let out_vocal = out
        .tracks
        .get(&vocal)
        .ok_or_else(|| SnapshotSpecError::MissingTrack {
            track_id: "trk_vocal".to_string(),
        })?;
    let out_kick = out
        .tracks
        .get(&kick)
        .ok_or_else(|| SnapshotSpecError::MissingTrack {
            track_id: "trk_kick".to_string(),
        })?;
    assert!((out_vocal.fader.gain_db + 5.5).abs() < 1e-6);
    assert!((out_vocal.pan.pan_main + 0.4).abs() < 1e-6);
    assert!((out_vocal.sends[&SendSlotIndex(0)].level_db + 12.0).abs() < 1e-6);
    assert!((out_kick.fader.gain_db + 4.0).abs() < 1e-6);
    assert!((out.master.gain_db).abs() < 1e-6);
    assert!(recalled.skipped_count > 0);
    Ok(())
}

#[test]
fn recall_scope_detects_orphaned_send_and_latency_conflicts() -> Result<(), SnapshotSpecError> {
    let base = build_base_snapshot("conf_base")?;
    let mut cand = build_base_snapshot("conf_cand")?;
    let ghost_bus = BusId::new("bus_ghost")?;
    let vocal = TrackId::new("trk_vocal")?;
    if let Some(tr) = cand.tracks.get_mut(&vocal) {
        if let Some(send) = tr.sends.get_mut(&SendSlotIndex(0)) {
            send.target_bus_id = ghost_bus.clone();
        }
        if let Some(ins) = tr.inserts.get_mut(&InsertSlotIndex(0)) {
            ins.latency_samples = 512;
        }
    }
    let scope = RecallScope::sends_only().with_buses(ScopeBusFilter::AllBuses);
    let recalled = apply_scoped_recall(&base, &cand, &scope, &DiffToleranceConfig::default())?;
    assert!(recalled.conflicts.iter().any(|c| matches!(
        c,
        RecallConflict::OrphanedSendTarget { missing_bus_id, .. } if missing_bus_id == &ghost_bus
    )));

    let insert_scope = RecallScope::inserts_and_eq_only();
    let recalled_ins =
        apply_scoped_recall(&base, &cand, &insert_scope, &DiffToleranceConfig::default())?;
    assert!(recalled_ins.conflicts.iter().any(|c| matches!(
        c,
        RecallConflict::LatencyDeltaWarning {
            delta_samples: 448,
            ..
        }
    )));
    Ok(())
}

#[test]
fn crossfade_curves_satisfy_endpoint_and_power_properties() {
    for curve in [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::CosineHalf,
    ] {
        let (a0, b0) = curve.weights(0.0);
        let (a1, b1) = curve.weights(1.0);
        assert!((a0 - 1.0).abs() < 1e-9);
        assert!(b0.abs() < 1e-9);
        assert!(a1.abs() < 1e-9);
        assert!((b1 - 1.0).abs() < 1e-9);
    }
    let (am, bm) = CrossfadeCurve::EqualPower.weights(0.5);
    assert!((am * am + bm * bm - 1.0).abs() < 1e-9);
}

#[test]
fn ab_engine_crossfade_is_pop_free_and_tracks_telemetry() -> Result<(), SnapshotSpecError> {
    let a = build_base_snapshot("slot_a")?;
    let mut b = build_base_snapshot("slot_b")?;
    let vocal = TrackId::new("trk_vocal")?;
    if let Some(tr) = b.tracks.get_mut(&vocal) {
        tr.fader.gain_db = -6.0;
        tr.pan.pan_main = 0.6;
    }

    let cfg = AbSwitchConfig {
        crossfade_samples: 256,
        curve: CrossfadeCurve::EqualPower,
        dc_block_enabled: true,
        dc_block_coeff: 0.995,
        auto_loudness_match: true,
        loudness_match_max_db: 6.0,
        debounce_samples: 32,
        ..AbSwitchConfig::default()
    };

    let mut engine = AbCompareEngine::new(a, b, cfg)?;
    engine.slot_a.set_loudness(LoudnessEstimate {
        integrated_lufs: -14.0,
        short_term_lufs: -13.5,
        true_peak_dbtp: -1.0,
    })?;
    engine.slot_b.set_loudness(LoudnessEstimate {
        integrated_lufs: -10.0,
        short_term_lufs: -9.5,
        true_peak_dbtp: -0.5,
    })?;

    let plan = engine.request_switch(ComparisonSlot::SlotB, None)?;
    assert_eq!(plan.from_slot, ComparisonSlot::SlotA);
    assert_eq!(plan.to_slot, ComparisonSlot::SlotB);
    assert!((plan.loudness_trim_db + 4.0).abs() < 1e-6);
    assert_eq!(engine.crossfade.phase, SwitchPhase::Crossfading);

    let len = 512_usize;
    let in_a: Vec<SampleFrame> = (0..len)
        .map(|i| {
            let phase = (i as f64) * 2.0 * std::f64::consts::PI * 440.0 / 48_000.0;
            SampleFrame {
                left: 0.4 * phase.sin(),
                right: 0.4 * phase.sin(),
            }
        })
        .collect();
    let in_b: Vec<SampleFrame> = (0..len)
        .map(|i| {
            let phase = (i as f64) * 2.0 * std::f64::consts::PI * 440.0 / 48_000.0;
            SampleFrame {
                left: 0.6 * phase.sin(),
                right: 0.6 * phase.sin(),
            }
        })
        .collect();
    let mut out = vec![SampleFrame::zero(); len];

    engine.process_stereo_block(&in_a, &in_b, &mut out)?;
    assert_eq!(engine.active_slot, ComparisonSlot::SlotB);
    assert_eq!(engine.crossfade.phase, SwitchPhase::Settled);
    assert!(AbCompareEngine::verify_continuity_bounds(&out, 0.25));
    assert_eq!(engine.telemetry.switch_count, 1);

    let mid_gain = engine.interpolate_fader_gain_db(&vocal)?;
    assert!((mid_gain + 6.0).abs() < 1e-6);

    let report = engine.export_report_zh();
    assert!(report.contains("A/B 切换引擎报告"));
    assert!(report.contains("槽位 B"));
    Ok(())
}

#[test]
fn ab_engine_supports_partial_copy_swap_and_pin_protection() -> Result<(), SnapshotSpecError> {
    let a = build_base_snapshot("copy_a")?;
    let mut b = build_base_snapshot("copy_b")?;
    let vocal = TrackId::new("trk_vocal")?;
    if let Some(tr) = b.tracks.get_mut(&vocal) {
        tr.fader.gain_db = -9.0;
        tr.pan.pan_main = 0.8;
    }

    let mut engine = AbCompareEngine::new(a, b, AbSwitchConfig::default())?;
    engine.slot_a.pinned = true;
    assert!(
        engine
            .copy_slot(
                ComparisonSlot::SlotB,
                ComparisonSlot::SlotA,
                &RecallScope::levels_and_pan_only(),
                &DiffToleranceConfig::default(),
            )
            .is_err()
    );
    assert!(engine.swap_slots().is_err());

    engine.slot_a.pinned = false;
    engine.copy_slot(
        ComparisonSlot::SlotB,
        ComparisonSlot::SlotA,
        &RecallScope::levels_and_pan_only(),
        &DiffToleranceConfig::default(),
    )?;
    let a_vocal = engine.slot_a.snapshot.tracks.get(&vocal).ok_or_else(|| {
        SnapshotSpecError::MissingTrack {
            track_id: "trk_vocal".to_string(),
        }
    })?;
    assert!((a_vocal.fader.gain_db + 9.0).abs() < 1e-6);

    engine.swap_slots()?;
    assert_eq!(engine.active_slot, ComparisonSlot::SlotB);
    Ok(())
}

#[test]
fn ab_engine_buffer_mismatch_and_debounce_guards() -> Result<(), SnapshotSpecError> {
    let a = build_base_snapshot("guard_a")?;
    let b = build_base_snapshot("guard_b")?;
    let mut engine = AbCompareEngine::new(a, b, AbSwitchConfig::default())?;
    let in_a = vec![SampleFrame::zero(); 16];
    let in_b = vec![SampleFrame::zero(); 8];
    let mut out = vec![SampleFrame::zero(); 16];
    assert!(matches!(
        engine.process_stereo_block(&in_a, &in_b, &mut out),
        Err(SnapshotSpecError::BufferLengthMismatch {
            input_a: 16,
            input_b: 8,
            output: 16
        })
    ));

    engine.crossfade.phase = SwitchPhase::Idle;
    let _ = engine.request_switch(ComparisonSlot::SlotB, None)?;
    engine.crossfade.phase = SwitchPhase::Idle;
    assert!(matches!(
        engine.request_switch(ComparisonSlot::SlotA, None),
        Err(SnapshotSpecError::DebounceActive { .. })
    ));
    assert_eq!(engine.telemetry.rejected_debounce_count, 1);
    Ok(())
}

#[test]
fn snapshot_registry_crud_labels_and_diff() -> Result<(), SnapshotSpecError> {
    let mut registry = SnapshotRegistry::new();
    let a = build_base_snapshot("reg_v1")?;
    let mut b = build_base_snapshot("reg_v2")?;
    b.master.gain_db = -1.5;

    registry.register(a.clone())?;
    assert!(registry.register(a.clone()).is_err());
    registry.register(b)?;
    assert_eq!(registry.len(), 2);
    assert!(!registry.is_empty());

    registry.assign_label("初版", SnapshotId::new("reg_v1")?)?;
    assert_eq!(
        registry.resolve_label("初版")?.snapshot_id.as_str(),
        "reg_v1"
    );

    let diff = registry.diff_pair(
        &SnapshotId::new("reg_v1")?,
        &SnapshotId::new("reg_v2")?,
        &DiffToleranceConfig::default(),
    )?;
    assert!(
        diff.summary
            .by_severity
            .contains_key(&DiffSeverity::GainLevel)
    );

    let removed = registry.remove(&SnapshotId::new("reg_v1")?)?;
    assert_eq!(removed.snapshot_id.as_str(), "reg_v1");
    assert!(registry.resolve_label("初版").is_err());
    assert_eq!(registry.list_ids().len(), 1);
    Ok(())
}
