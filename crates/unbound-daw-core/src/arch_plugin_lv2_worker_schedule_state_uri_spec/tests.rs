use super::*;

#[test]
fn urid_zero_is_rejected_as_invalid() {
    assert_eq!(Urid::try_new(0), Err(Lv2SpecError::InvalidZeroUrid));
    let valid = Urid::try_new(1);
    assert!(valid.is_ok());
    if let Ok(u) = valid {
        assert_eq!(u.get(), 1);
    }
}

#[test]
fn urid_map_is_monotonic_and_idempotent() -> Result<(), Lv2SpecError> {
    let mut map = UridMap::new();
    let u1 = map.map_or_register(Lv2WellKnownUris::atom_int())?;
    let u2 = map.map_or_register(Lv2WellKnownUris::atom_float())?;
    let u1_again = map.map_or_register(Lv2WellKnownUris::atom_int())?;
    assert_eq!(u1.get(), 1);
    assert_eq!(u2.get(), 2);
    assert_eq!(u1, u1_again);
    assert_eq!(map.lookup(Lv2WellKnownUris::atom_float()), Some(u2));
    assert_eq!(map.unmap(u1), Some(Lv2WellKnownUris::atom_int()));
    assert_eq!(map.unmap_raw(2)?, Lv2WellKnownUris::atom_float());
    map.verify_bijection()?;
    Ok(())
}

#[test]
fn urid_map_prevents_immutable_conflicts() -> Result<(), Lv2SpecError> {
    let mut map = UridMap::new();
    let u10 = Urid::try_new(10)?;
    let u20 = Urid::try_new(20)?;
    map.register_fixed("urn:example:param#gain", u10)?;
    map.register_fixed("urn:example:param#gain", u10)?;
    let conflict_uri = map.register_fixed("urn:example:param#gain", u20);
    assert!(matches!(
        conflict_uri,
        Err(Lv2SpecError::UriImmutableConflict { .. })
    ));
    let conflict_id = map.register_fixed("urn:example:param#pan", u10);
    assert!(matches!(
        conflict_id,
        Err(Lv2SpecError::UridAlreadyAssigned { .. })
    ));
    let auto_next = map.map_or_register("urn:example:param#cutoff")?;
    assert_eq!(auto_next.get(), 11);
    map.verify_bijection()?;
    Ok(())
}

#[test]
fn urid_map_detects_u32_max_exhaustion() -> Result<(), Lv2SpecError> {
    let mut map = UridMap::new();
    map.set_next_cursor_for_limit(u32::MAX)?;
    let last = map.map_or_register("urn:example:last")?;
    assert_eq!(last.get(), u32::MAX);
    assert_eq!(map.next_candidate_raw(), None);
    let overflow = map.map_or_register("urn:example:overflow");
    assert_eq!(overflow, Err(Lv2SpecError::UridExhausted));
    Ok(())
}

#[test]
fn urid_map_rejects_malformed_uris() {
    let mut map = UridMap::new();
    assert!(matches!(
        map.map_or_register(""),
        Err(Lv2SpecError::InvalidUriFormat(_))
    ));
    assert!(matches!(
        map.map_or_register("no-colon-here"),
        Err(Lv2SpecError::InvalidUriFormat(_))
    ));
    assert!(matches!(
        map.map_or_register("urn:bad uri with space"),
        Err(Lv2SpecError::InvalidUriFormat(_))
    ));
}

#[test]
fn lock_free_queue_enforces_capacity_and_fifo_order() -> Result<(), Lv2SpecError> {
    let queue = LockFreeRingQueue::new(4, 32)?;
    assert_eq!(queue.capacity(), 4);
    for seq in 1u64..=4u64 {
        let payload = format!("msg-{}", seq);
        let meta = WorkerSlotMeta {
            sequence: seq,
            instance_id: 99,
            urid: 7,
            kind_or_status: 0,
            payload_len: payload.len(),
        };
        queue.push(meta, payload.as_bytes())?;
    }
    let full = queue.push(
        WorkerSlotMeta {
            sequence: 5,
            instance_id: 99,
            urid: 7,
            kind_or_status: 0,
            payload_len: 1,
        },
        b"x",
    );
    assert_eq!(full, Err(Lv2SpecError::QueueFull));
    assert_eq!(queue.dropped_count(), 1);
    let mut out = [0u8; 32];
    for seq in 1u64..=4u64 {
        let popped = queue.pop(&mut out)?;
        assert!(popped.is_some());
        if let Some(meta) = popped {
            assert_eq!(meta.sequence, seq);
            assert_eq!(
                core::str::from_utf8(&out[..meta.payload_len]).ok(),
                Some(format!("msg-{}", seq).as_str())
            );
        }
    }
    assert_eq!(queue.pop(&mut out)?, None);
    Ok(())
}

#[test]
fn worker_scheduler_roundtrip_and_end_run_protocol() -> Result<(), Lv2SpecError> {
    let mut map = UridMap::new();
    let work_uri = map.map_or_register(Lv2WellKnownUris::worker_schedule())?;
    let mut sched = WorkerScheduler::new(4, 64, 1)?;
    let s1 = sched.schedule_work(10, work_uri, WorkerRequestKind::Work, b"load:ir1")?;
    let s2 = sched.schedule_work(10, work_uri, WorkerRequestKind::Free, b"free:ir0")?;
    assert_eq!(s1, 1);
    assert_eq!(s2, 2);
    assert_eq!(sched.pending_requests(), 2);

    while let Some(req) = sched.take_next_request()? {
        let reply = format!("ok:{}", req.sequence);
        sched.submit_response(
            req.sequence,
            req.instance_id,
            req.urid,
            WorkerStatus::Success,
            reply.as_bytes(),
        )?;
    }
    assert_eq!(sched.pending_responses(), 2);

    let out_of_order = sched.deliver_work_responses();
    assert!(matches!(
        out_of_order,
        Err(Lv2SpecError::InvalidProtocolPhase { .. })
    ));

    sched.begin_run_cycle();
    let first_batch = sched.deliver_work_responses()?;
    assert_eq!(first_batch.len(), 1);
    assert_eq!(first_batch[0].payload, b"ok:1");
    let end1 = sched.finish_end_run()?;
    assert_eq!(end1.processed_responses, 1);
    assert_eq!(end1.remaining_responses, 1);
    sched.reset_cycle_to_idle()?;

    sched.begin_run_cycle();
    let second_batch = sched.deliver_work_responses()?;
    assert_eq!(second_batch.len(), 1);
    assert_eq!(second_batch[0].payload, b"ok:2");
    let end2 = sched.finish_end_run()?;
    assert_eq!(end2.processed_responses, 1);
    assert_eq!(end2.remaining_responses, 0);
    sched.reset_cycle_to_idle()?;
    Ok(())
}

#[test]
fn state_portability_validates_pod_and_paths() -> Result<(), Lv2SpecError> {
    let mut map = UridMap::new();
    let float_type = map.map_or_register(Lv2WellKnownUris::atom_float())?;
    let gain_key = map.map_or_register("urn:example:state#gain")?;
    let ir_key = map.map_or_register("urn:example:state#irFile")?;

    let mut snap = StateSnapshot::new("urn:example:reverb", 1)?;
    snap.insert_property(StateProperty {
        key_urid: gain_key,
        kind: StateValueKind::Pod {
            type_urid: float_type,
        },
        flags: StateFlags::pod_and_portable(),
        data: 0.75f32.to_le_bytes().to_vec(),
    })?;
    snap.insert_property(StateProperty {
        key_urid: ir_key,
        kind: StateValueKind::Path,
        flags: StateFlags::portable(),
        data: b"/Users/demo/ir/hall.wav".to_vec(),
    })?;
    let bad_report = validate_state_portability(&snap, &map)?;
    assert!(!bad_report.portable);
    assert_eq!(bad_report.issues.len(), 1);

    let abstract_rel =
        convert_local_path_to_abstract("/Users/demo/project/ir/hall.wav", "/Users/demo/project")?;
    assert_eq!(abstract_rel, "ir/hall.wav");
    snap.insert_property(StateProperty {
        key_urid: ir_key,
        kind: StateValueKind::AbstractPath,
        flags: StateFlags::portable(),
        data: abstract_rel.into_bytes(),
    })?;
    let good_report = validate_state_portability(&snap, &map)?;
    assert!(good_report.portable);
    assert!(good_report.issues.is_empty());
    Ok(())
}

#[test]
fn atomic_state_store_stages_commits_and_rolls_back() -> Result<(), Lv2SpecError> {
    let mut map = UridMap::new();
    let int_type = map.map_or_register(Lv2WellKnownUris::atom_int())?;
    let mode_key = map.map_or_register("urn:example:state#mode")?;

    let mut store = AtomicStateStore::new("reverb-slot-1");

    let mut v1 = StateSnapshot::new("urn:example:reverb", 1)?;
    v1.insert_property(StateProperty {
        key_urid: mode_key,
        kind: StateValueKind::Pod {
            type_urid: int_type,
        },
        flags: StateFlags::pod_and_portable(),
        data: 1i32.to_le_bytes().to_vec(),
    })?;
    let staged1 = store.stage_snapshot(v1, &map)?;
    assert!(staged1.temp_filename.ends_with(".tmp"));
    let rec1 = store.commit_staged(staged1.staged_id)?;
    assert_eq!(rec1.revision, 1);
    assert!(store.verify_active_checksum()?);

    let mut v2 = StateSnapshot::new("urn:example:reverb", 2)?;
    v2.insert_property(StateProperty {
        key_urid: mode_key,
        kind: StateValueKind::Pod {
            type_urid: int_type,
        },
        flags: StateFlags::pod_and_portable(),
        data: 2i32.to_le_bytes().to_vec(),
    })?;
    let staged2 = store.stage_snapshot(v2, &map)?;
    let rec2 = store.commit_staged(staged2.staged_id)?;
    assert_eq!(rec2.revision, 2);
    assert_eq!(store.active_record().map(|r| r.revision), Some(2));

    let restored = store.rollback_to_previous()?;
    assert_eq!(restored.revision, 1);
    assert_eq!(store.active_record().map(|r| r.revision), Some(1));
    assert!(store.verify_active_checksum()?);
    Ok(())
}
