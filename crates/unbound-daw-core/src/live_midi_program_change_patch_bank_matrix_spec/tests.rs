use std::collections::BTreeSet;

use super::*;

fn make_tags(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| String::from(*s)).collect()
}

fn build_sample_catalog() -> Result<PatchBankCatalog, PatchBankError> {
    let mut catalog = PatchBankCatalog::new();

    let mut synth_a = DevicePatchBank::new(
        "nord-stage",
        "Nord Stage 4",
        "USB-MIDI-1",
        MidiChannel::from_one_based(1)?,
        25,
        1_200,
    )?;
    let p_grand = PatchAddress::new(0, 1, 0)?;
    let p_pad = PatchAddress::new(1, 2, 14)?;
    let p_safe = PatchAddress::new(0, 0, 0)?;
    synth_a.register_patch(PatchEntry::new(
        p_safe,
        "Init Grand",
        PatchCategory::Piano,
        make_tags(&["safe", "acoustic"]),
        600,
        true,
    )?)?;
    synth_a.register_patch(PatchEntry::new(
        p_grand,
        "Concert Grand",
        PatchCategory::Piano,
        make_tags(&["ballad", "acoustic"]),
        1_500,
        true,
    )?)?;
    synth_a.register_patch(PatchEntry::new(
        p_pad,
        "Warm Analog Pad",
        PatchCategory::SynthPad,
        make_tags(&["ambient", "warm"]),
        2_400,
        false,
    )?)?;
    synth_a.set_fallback_address(p_safe)?;

    let mut synth_b = DevicePatchBank::new(
        "prophet-6",
        "Sequential Prophet-6",
        "USB-MIDI-1",
        MidiChannel::from_one_based(2)?,
        40,
        800,
    )?;
    let b_lead = PatchAddress::new(2, 5, 33)?;
    let b_bass = PatchAddress::new(2, 5, 10)?;
    synth_b.register_patch(PatchEntry::new(
        b_lead,
        "Saw Lead",
        PatchCategory::SynthLead,
        make_tags(&["solo", "warm"]),
        500,
        true,
    )?)?;
    synth_b.register_patch(PatchEntry::new(
        b_bass,
        "Sub Punch Bass",
        PatchCategory::Bass,
        make_tags(&["groove", "lowend"]),
        400,
        true,
    )?)?;
    synth_b.set_fallback_address(b_bass)?;

    catalog.register_device(synth_a)?;
    catalog.register_device(synth_b)?;
    Ok(catalog)
}

#[test]
fn test_patch_address_boundaries_and_encoding() -> Result<(), PatchBankError> {
    assert_eq!(midi_data_max(), 127);
    assert_eq!(midi_channel_max(), 15);
    assert_eq!(cc_bank_select_msb(), 0);
    assert_eq!(cc_bank_select_lsb(), 32);

    let addr = PatchAddress::new(12, 34, 56)?;
    assert_eq!(addr.bank_14bit(), (12 << 7) | 34);
    let roundtrip_14 = PatchAddress::from_14bit_bank(addr.bank_14bit(), 56)?;
    assert_eq!(roundtrip_14, addr);

    let packed = addr.packed_21bit();
    let roundtrip_21 = PatchAddress::from_packed_21bit(packed)?;
    assert_eq!(roundtrip_21, addr);

    assert_eq!(
        addr.to_display(DisplayIndexingMode::ZeroBased),
        (12, 34, 56)
    );
    assert_eq!(addr.to_display(DisplayIndexingMode::OneBased), (13, 35, 57));
    assert_eq!(
        addr.format_display(DisplayIndexingMode::OneBased),
        "013:035:057"
    );

    let from_one = PatchAddress::from_display(1, 1, 128, DisplayIndexingMode::OneBased)?;
    assert_eq!(from_one, PatchAddress::new(0, 0, 127)?);

    let err_msb = PatchAddress::new(128, 0, 0);
    assert!(err_msb.is_err());
    if let Err(err) = err_msb {
        assert!(err.to_string().contains("超出合法范围"));
    }

    let err_14 = PatchAddress::from_14bit_bank(16_384, 0);
    assert!(err_14.is_err());

    let err_21 = PatchAddress::from_packed_21bit(0x0020_0000);
    assert!(err_21.is_err());

    let err_one = PatchAddress::from_display(0, 1, 1, DisplayIndexingMode::OneBased);
    assert!(err_one.is_err());
    if let Err(err) = err_one {
        assert!(err.to_string().contains("显示索引"));
    }

    let err_ch = MidiChannel::from_one_based(17);
    assert!(err_ch.is_err());
    if let Err(err) = err_ch {
        assert!(err.to_string().contains("无效的 MIDI 通道编号"));
    }
    Ok(())
}

#[test]
fn test_catalog_category_and_tag_search() -> Result<(), PatchBankError> {
    let mut catalog = build_sample_catalog()?;
    let warm_across = catalog.query_across_devices_by_tag("warm");
    assert_eq!(warm_across.len(), 2);
    assert!(warm_across.contains_key("nord-stage"));
    assert!(warm_across.contains_key("prophet-6"));

    let piano_across = catalog.query_across_devices_by_category(&PatchCategory::Piano);
    assert_eq!(piano_across.len(), 1);
    if let Some(addrs) = piano_across.get("nord-stage") {
        assert_eq!(addrs.len(), 2);
    } else {
        assert!(false);
    }

    if let Some(bank) = catalog.get_device_mut("nord-stage") {
        let req = make_tags(&["ballad", "acoustic"]);
        let matched = bank.search_by_tags_all(&req);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].name, "Concert Grand");
    } else {
        assert!(false);
    }

    Ok(())
}

#[test]
fn test_ordered_cc0_cc32_pc_sequence_and_raw_bytes() -> Result<(), PatchBankError> {
    let catalog = build_sample_catalog()?;
    let config = LiveSwitchConfig {
        preload_lead_ms: 3_000,
        inter_message_gap_ms: 3,
        enable_deduplication: true,
        enable_spillover_protection: true,
        strict_channel_conflict_check: true,
    };
    let mut engine = LivePatchMatrixEngine::new(catalog, config);

    let mut snap = MultiDeviceRigSnapshot::new("snap-1", "song-1", "序曲")?;
    snap.add_binding(DevicePatchBinding {
        device_id: String::from("nord-stage"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: PatchAddress::new(1, 2, 14)?,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;

    let report = engine.switch_to_snapshot(&snap, 1_000)?;
    assert_eq!(report.scheduled_events.len(), 3);
    assert_eq!(report.scheduled_events[0].timestamp_ms, 1_000);
    assert_eq!(report.scheduled_events[1].timestamp_ms, 1_003);
    assert_eq!(report.scheduled_events[2].timestamp_ms, 1_006);

    assert_eq!(report.scheduled_events[0].to_raw_bytes(), vec![0xb0, 0, 1]);
    assert_eq!(report.scheduled_events[1].to_raw_bytes(), vec![0xb0, 32, 2]);
    assert_eq!(report.scheduled_events[2].to_raw_bytes(), vec![0xc0, 14]);
    assert_ne!(compute_events_digest(&report.scheduled_events), 0);
    Ok(())
}

#[test]
fn test_throttling_deduplication_and_spillover_window() -> Result<(), PatchBankError> {
    let catalog = build_sample_catalog()?;
    let config = LiveSwitchConfig::default();
    let mut engine = LivePatchMatrixEngine::new(catalog, config);

    let mut snap1 = MultiDeviceRigSnapshot::new("snap-a", "song-a", "第一首")?;
    snap1.add_binding(DevicePatchBinding {
        device_id: String::from("nord-stage"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: PatchAddress::new(0, 1, 0)?,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;

    let r1 = engine.switch_to_snapshot(&snap1, 100)?;
    assert_eq!(r1.scheduled_events.len(), 3);
    assert!(r1.spillover_windows.is_empty());

    let r_dup = engine.switch_to_snapshot(&snap1, 110)?;
    assert!(r_dup.scheduled_events.is_empty());
    assert!(r_dup.deduplicated_devices.contains("nord-stage"));

    let mut snap2 = MultiDeviceRigSnapshot::new("snap-b", "song-b", "第二首")?;
    snap2.add_binding(DevicePatchBinding {
        device_id: String::from("nord-stage"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: PatchAddress::new(1, 2, 14)?,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;

    let r2 = engine.switch_to_snapshot(&snap2, 110)?;
    assert_eq!(r2.scheduled_events.len(), 3);
    assert_eq!(r2.scheduled_events[0].timestamp_ms, 129);
    assert_eq!(r2.spillover_windows.len(), 1);
    assert_eq!(r2.spillover_windows[0].hold_start_ms, 129);
    assert_eq!(r2.spillover_windows[0].hold_end_ms, 1_629);

    if let Some(st) = engine.device_state("nord-stage") {
        assert_eq!(st.active_address, Some(PatchAddress::new(1, 2, 14)?));
        assert_eq!(st.active_spillover_until_ms, Some(1_629));
    } else {
        assert!(false);
    }
    Ok(())
}

#[test]
fn test_missing_slot_fallback_policies() -> Result<(), PatchBankError> {
    let catalog = build_sample_catalog()?;
    let mut engine = LivePatchMatrixEngine::new(catalog, LiveSwitchConfig::default());

    let missing_addr = PatchAddress::new(99, 99, 99)?;

    let mut strict_snap = MultiDeviceRigSnapshot::new("snap-strict", "song-1", "严格校验")?;
    strict_snap.add_binding(DevicePatchBinding {
        device_id: String::from("nord-stage"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: missing_addr,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;
    let strict_err = engine.switch_to_snapshot(&strict_snap, 100);
    assert!(strict_err.is_err());
    if let Err(err) = strict_err {
        assert!(err.to_string().contains("缺少音色槽位"));
    }

    let mut fallback_snap = MultiDeviceRigSnapshot::new("snap-fb", "song-2", "自动回退")?;
    fallback_snap.add_binding(DevicePatchBinding {
        device_id: String::from("nord-stage"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: missing_addr,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::UseDeviceFallback,
    })?;
    fallback_snap.add_binding(DevicePatchBinding {
        device_id: String::from("prophet-6"),
        channel: MidiChannel::from_one_based(2)?,
        target_address: missing_addr,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::SkipMissingSlot,
    })?;

    let report = engine.switch_to_snapshot(&fallback_snap, 200)?;
    assert_eq!(
        report.fallback_devices.get("nord-stage"),
        Some(&PatchAddress::new(0, 0, 0)?)
    );
    assert!(report.skipped_devices.contains("prophet-6"));
    assert_eq!(report.scheduled_events.len(), 3);

    let mut explicit_snap = MultiDeviceRigSnapshot::new("snap-exp", "song-3", "显式回退")?;
    explicit_snap.add_binding(DevicePatchBinding {
        device_id: String::from("prophet-6"),
        channel: MidiChannel::from_one_based(2)?,
        target_address: missing_addr,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::UseExplicitFallback(PatchAddress::new(2, 5, 33)?),
    })?;
    let exp_report = engine.switch_to_snapshot(&explicit_snap, 500)?;
    assert_eq!(
        exp_report.fallback_devices.get("prophet-6"),
        Some(&PatchAddress::new(2, 5, 33)?)
    );
    Ok(())
}

#[test]
fn test_preload_window_channel_conflict_and_deterministic_audit_digest()
-> Result<(), PatchBankError> {
    let catalog = build_sample_catalog()?;
    let config = LiveSwitchConfig {
        preload_lead_ms: 5_000,
        inter_message_gap_ms: 2,
        enable_deduplication: true,
        enable_spillover_protection: true,
        strict_channel_conflict_check: true,
    };

    let mut conflict_snap = MultiDeviceRigSnapshot::new("snap-conflict", "song-c", "通道冲突")?;
    conflict_snap.add_binding(DevicePatchBinding {
        device_id: String::from("nord-stage"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: PatchAddress::new(0, 1, 0)?,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;
    conflict_snap.add_binding(DevicePatchBinding {
        device_id: String::from("prophet-6"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: PatchAddress::new(2, 5, 33)?,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;

    let mut engine_a = LivePatchMatrixEngine::new(catalog.clone(), config);
    let conflict_res = engine_a.switch_to_snapshot(&conflict_snap, 100);
    assert!(conflict_res.is_err());
    if let Err(err) = conflict_res {
        assert!(err.to_string().contains("通道存在冲突"));
    }

    let mut snap1 = MultiDeviceRigSnapshot::new("snap-1", "song-1", "开场曲")?;
    snap1.add_binding(DevicePatchBinding {
        device_id: String::from("nord-stage"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: PatchAddress::new(0, 1, 0)?,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;

    let mut snap2 = MultiDeviceRigSnapshot::new("snap-2", "song-2", "副歌爆发")?;
    snap2.add_binding(DevicePatchBinding {
        device_id: String::from("nord-stage"),
        channel: MidiChannel::from_one_based(1)?,
        target_address: PatchAddress::new(1, 2, 14)?,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;
    snap2.add_binding(DevicePatchBinding {
        device_id: String::from("prophet-6"),
        channel: MidiChannel::from_one_based(2)?,
        target_address: PatchAddress::new(2, 5, 33)?,
        spillover_override_ms: None,
        fallback_policy: FallbackPolicy::StrictReject,
    })?;

    let run_scenario = |cat: PatchBankCatalog| -> Result<u64, PatchBankError> {
        let mut eng = LivePatchMatrixEngine::new(cat, config);
        eng.add_setlist_entry(SetlistEntry {
            order_index: 0,
            snapshot: snap1.clone(),
            planned_start_ms: 0,
        })?;
        eng.add_setlist_entry(SetlistEntry {
            order_index: 1,
            snapshot: snap2.clone(),
            planned_start_ms: 60_000,
        })?;

        let _ = eng.switch_to_snapshot(&snap1, 0)?;
        let too_early = eng.schedule_next_song_preload(0, 50_000)?;
        assert!(too_early.is_none());

        let pre = eng.schedule_next_song_preload(0, 56_000)?;
        if let Some(report) = pre {
            assert_eq!(report.scheduled_events.len(), 6);
            assert!(report.scheduled_events.iter().all(|e| e.is_preload));
            assert_eq!(report.audit_digest_fnv1a64, eng.audit_digest_fnv1a64());
        } else {
            assert!(false);
        }

        let pre_dup = eng.schedule_next_song_preload(0, 57_000)?;
        if let Some(report) = pre_dup {
            assert!(report.scheduled_events.is_empty());
            assert_eq!(report.deduplicated_devices.len(), 2);
        } else {
            assert!(false);
        }

        assert_eq!(eng.setlist().len(), 2);
        assert_eq!(eng.catalog().devices.len(), 2);
        assert_eq!(eng.config().preload_lead_ms, 5_000);
        assert!(!eng.audit_log().is_empty());
        Ok(eng.audit_digest_fnv1a64())
    };

    let digest_1 = run_scenario(catalog.clone())?;
    let digest_2 = run_scenario(catalog)?;
    assert_eq!(digest_1, digest_2);
    assert_ne!(digest_1, 0);
    Ok(())
}
