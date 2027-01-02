use super::*;

fn must_uuid(raw: &str) -> SessionUuid {
    match SessionUuid::parse_non_nil(raw) {
        Ok(val) => val,
        Err(err) => panic_test(&err.to_string()),
    }
}

fn must_port(client: &str, port: &str) -> JackPortId {
    match JackPortId::new(client, port) {
        Ok(val) => val,
        Err(err) => panic_test(&err.to_string()),
    }
}

fn panic_test(msg: &str) -> ! {
    assert!(false, "{}", msg);
    loop {}
}

fn sample_snapshot() -> SessionSnapshot {
    let sess_uuid = must_uuid("11111111-2222-3333-4444-555555555555");
    let mut snap = match SessionSnapshot::new(sess_uuid, 48_000, 128, 1_700_000_000_000) {
        Ok(s) => s,
        Err(e) => panic_test(&e.to_string()),
    };

    let daw_uuid = must_uuid("aaaaaaaa-1111-2222-3333-bbbbbbbbbbbb");
    let mut daw = match JackClientRecord::new(
        daw_uuid.clone(),
        "unbound-daw",
        "unbound-daw",
        Some("unbound-daw --session-uuid $SESSION_UUID".to_owned()),
        Some("/tmp/daw-session".to_owned()),
    ) {
        Ok(c) => c,
        Err(e) => panic_test(&e.to_string()),
    };

    let daw_out_l = match JackPortDescriptor::new(
        must_port("unbound-daw", "master_out_L"),
        JackPortKind::AudioOutput,
        Some(must_uuid("aaaaaaaa-0000-0000-0000-000000000001")),
        Some("daw_main_l".to_owned()),
        JackPortFlags::default(),
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    let daw_midi_out = match JackPortDescriptor::new(
        must_port("unbound-daw", "midi_out"),
        JackPortKind::MidiOutput,
        Some(must_uuid("aaaaaaaa-0000-0000-0000-000000000002")),
        None,
        JackPortFlags::default(),
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(daw.add_port(daw_out_l).is_ok());
    assert!(daw.add_port(daw_midi_out).is_ok());

    let sys_uuid = must_uuid("cccccccc-1111-2222-3333-dddddddddddd");
    let mut sys = match JackClientRecord::new(sys_uuid.clone(), "system", "system", None, None) {
        Ok(c) => c,
        Err(e) => panic_test(&e.to_string()),
    };
    let sys_pb_1 = match JackPortDescriptor::new(
        must_port("system", "playback_1"),
        JackPortKind::AudioInput,
        Some(must_uuid("cccccccc-0000-0000-0000-000000000001")),
        Some("hw_main_l".to_owned()),
        JackPortFlags {
            is_physical: true,
            is_terminal: true,
            can_monitor: false,
        },
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    let sys_midi_in = match JackPortDescriptor::new(
        must_port("system", "midi_playback_1"),
        JackPortKind::MidiInput,
        Some(must_uuid("cccccccc-0000-0000-0000-000000000002")),
        None,
        JackPortFlags {
            is_physical: true,
            is_terminal: true,
            can_monitor: false,
        },
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(sys.add_port(sys_pb_1).is_ok());
    assert!(sys.add_port(sys_midi_in).is_ok());

    assert!(snap.register_client(daw).is_ok());
    assert!(snap.register_client(sys).is_ok());
    assert!(
        snap.add_connection(PatchbayConnection {
            source: must_port("unbound-daw", "master_out_L"),
            target: must_port("system", "playback_1"),
            source_client_uuid: Some(daw_uuid.clone()),
            target_client_uuid: Some(sys_uuid.clone()),
            source_port_uuid: Some(must_uuid("aaaaaaaa-0000-0000-0000-000000000001")),
            target_port_uuid: Some(must_uuid("cccccccc-0000-0000-0000-000000000001")),
            kind: JackPortKind::AudioOutput,
            priority: 1,
            optional: false,
        })
        .is_ok()
    );
    assert!(
        snap.add_connection(PatchbayConnection {
            source: must_port("unbound-daw", "midi_out"),
            target: must_port("system", "midi_playback_1"),
            source_client_uuid: Some(daw_uuid),
            target_client_uuid: Some(sys_uuid),
            source_port_uuid: Some(must_uuid("aaaaaaaa-0000-0000-0000-000000000002")),
            target_port_uuid: Some(must_uuid("cccccccc-0000-0000-0000-000000000002")),
            kind: JackPortKind::MidiOutput,
            priority: 2,
            optional: true,
        })
        .is_ok()
    );
    snap
}

#[test]
fn uuid_parse_normalizes_and_rejects_invalid() {
    let parsed = SessionUuid::parse("  AAAAAAAA-1111-2222-3333-BBBBBBBBBBBB ");
    assert_eq!(
        parsed.ok().map(|u| u.as_str().to_owned()),
        Some("aaaaaaaa-1111-2222-3333-bbbbbbbbbbbb".to_owned())
    );
    assert!(matches!(
        SessionUuid::parse_non_nil("00000000-0000-0000-0000-000000000000"),
        Err(JackSessionError::NilUuidForbidden)
    ));
    assert!(matches!(
        SessionUuid::parse("not-a-uuid"),
        Err(JackSessionError::InvalidUuid(_))
    ));
}

#[test]
fn snapshot_canonical_roundtrip_and_checksum_validation() {
    let snap = sample_snapshot();
    let encoded = snap.to_canonical_lines();
    let decoded = SessionSnapshot::from_canonical_lines(&encoded);
    assert_eq!(decoded, Ok(snap));

    let tampered = encoded.replace("playback_1", "playback_9");
    assert!(matches!(
        SessionSnapshot::from_canonical_lines(&tampered),
        Err(JackSessionError::ChecksumMismatch { .. })
    ));
}

#[test]
fn snapshot_validation_detects_feedback_cycle() {
    let mut snap = sample_snapshot();
    assert!(
        snap.add_connection(PatchbayConnection {
            source: must_port("system", "capture_1"),
            target: must_port("unbound-daw", "in_1"),
            source_client_uuid: None,
            target_client_uuid: None,
            source_port_uuid: None,
            target_port_uuid: None,
            kind: JackPortKind::AudioOutput,
            priority: 10,
            optional: false,
        })
        .is_ok()
    );
    let err = snap.validate(&RestorePolicy::default());
    assert!(matches!(
        err,
        Err(JackSessionError::FeedbackCycleDetected(_))
    ));
}

#[test]
fn restore_plan_resolves_by_uuid_client_and_alias() {
    let snap = sample_snapshot();
    let mut live = LivePortGraph::new();

    let mut daw_live = match JackClientRecord::new(
        must_uuid("aaaaaaaa-1111-2222-3333-bbbbbbbbbbbb"),
        "unbound-daw",
        "unbound-daw-02",
        None,
        None,
    ) {
        Ok(c) => c,
        Err(e) => panic_test(&e.to_string()),
    };
    let daw_out_renamed = match JackPortDescriptor::new(
        must_port("unbound-daw-02", "out_renamed_L"),
        JackPortKind::AudioOutput,
        Some(must_uuid("aaaaaaaa-0000-0000-0000-000000000001")),
        Some("daw_main_l".to_owned()),
        JackPortFlags::default(),
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    let daw_midi_renamed = match JackPortDescriptor::new(
        must_port("unbound-daw-02", "midi_out"),
        JackPortKind::MidiOutput,
        None,
        None,
        JackPortFlags::default(),
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(daw_live.add_port(daw_out_renamed).is_ok());
    assert!(daw_live.add_port(daw_midi_renamed).is_ok());

    let mut sys_live = match JackClientRecord::new(
        must_uuid("cccccccc-1111-2222-3333-dddddddddddd"),
        "system",
        "system",
        None,
        None,
    ) {
        Ok(c) => c,
        Err(e) => panic_test(&e.to_string()),
    };
    let sys_pb_alias = match JackPortDescriptor::new(
        must_port("system", "dac_left"),
        JackPortKind::AudioInput,
        None,
        Some("hw_main_l".to_owned()),
        JackPortFlags {
            is_physical: true,
            is_terminal: true,
            can_monitor: false,
        },
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    let sys_midi_live = match JackPortDescriptor::new(
        must_port("system", "midi_playback_1"),
        JackPortKind::MidiInput,
        None,
        None,
        JackPortFlags {
            is_physical: true,
            is_terminal: true,
            can_monitor: false,
        },
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(sys_live.add_port(sys_pb_alias).is_ok());
    assert!(sys_live.add_port(sys_midi_live).is_ok());

    assert!(live.register_live_client(daw_live).is_ok());
    assert!(live.register_live_client(sys_live).is_ok());
    assert!(
        live.register_existing_connection(
            &must_port("unbound-daw-02", "out_renamed_L"),
            &must_port("system", "dac_left")
        )
        .is_ok()
    );
    assert!(
        live.register_existing_connection(
            &must_port("stale-client", "out_1"),
            &must_port("system", "dac_left")
        )
        .is_ok()
    );

    let plan = match plan_restore(&snap, &live, 96_000, 128, true, &RestorePolicy::default()) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(plan.sample_rate_mismatch);
    assert!(!plan.buffer_frames_mismatch);
    assert_eq!(plan.resolved.len(), 2);
    assert_eq!(
        plan.resolved[0].source_method,
        PortResolutionMethod::PortUuid
    );
    assert_eq!(
        plan.resolved[0].target_method,
        PortResolutionMethod::PortAlias
    );
    assert!(plan.resolved[0].already_connected);
    assert_eq!(
        plan.resolved[1].source_method,
        PortResolutionMethod::ClientUuidAndPortName
    );
    assert_eq!(
        plan.resolved[1].target_method,
        PortResolutionMethod::ClientUuidAndPortName
    );
    assert!(!plan.resolved[1].already_connected);
    assert_eq!(plan.client_remaps.len(), 1);
    assert!(
        plan.actions
            .iter()
            .any(|a| matches!(a, RestoreAction::DisconnectStale { .. }))
    );
}

#[test]
fn restore_plan_resolves_exact_name_and_numeric_suffix_fallback() {
    let mut snap = match SessionSnapshot::new(
        must_uuid("22222222-3333-4444-5555-666666666666"),
        48_000,
        256,
        1_700_000_001_000,
    ) {
        Ok(s) => s,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(
        snap.add_connection(PatchbayConnection {
            source: must_port("synth", "out_l"),
            target: must_port("mixer", "in_1"),
            source_client_uuid: None,
            target_client_uuid: None,
            source_port_uuid: None,
            target_port_uuid: None,
            kind: JackPortKind::AudioOutput,
            priority: 1,
            optional: false,
        })
        .is_ok()
    );

    let mut live = LivePortGraph::new();
    let mut synth_live = match JackClientRecord::new(
        must_uuid("eeeeeeee-1111-2222-3333-ffffffffffff"),
        "synth",
        "synth-03",
        None,
        None,
    ) {
        Ok(c) => c,
        Err(e) => panic_test(&e.to_string()),
    };
    let synth_out = match JackPortDescriptor::new(
        must_port("synth-03", "out_l"),
        JackPortKind::AudioOutput,
        None,
        None,
        JackPortFlags::default(),
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(synth_live.add_port(synth_out).is_ok());

    let mut mixer_live = match JackClientRecord::new(
        must_uuid("12345678-1111-2222-3333-999999999999"),
        "mixer",
        "mixer",
        None,
        None,
    ) {
        Ok(c) => c,
        Err(e) => panic_test(&e.to_string()),
    };
    let mixer_in = match JackPortDescriptor::new(
        must_port("mixer", "in_1"),
        JackPortKind::AudioInput,
        None,
        None,
        JackPortFlags::default(),
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(mixer_live.add_port(mixer_in).is_ok());

    assert!(live.register_live_client(synth_live).is_ok());
    assert!(live.register_live_client(mixer_live).is_ok());

    let plan = match plan_restore(&snap, &live, 48_000, 256, false, &RestorePolicy::default()) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert_eq!(plan.resolved.len(), 1);
    assert_eq!(
        plan.resolved[0].source_method,
        PortResolutionMethod::SuffixedClientFallback
    );
    assert_eq!(
        plan.resolved[0].target_method,
        PortResolutionMethod::ExactFullName
    );
    assert_eq!(
        plan.resolved[0].resolved_source,
        must_port("synth-03", "out_l")
    );
}

#[test]
fn restore_plan_skips_missing_and_incompatible_ports() {
    let snap = sample_snapshot();
    let mut live = LivePortGraph::new();

    let mut daw_live = match JackClientRecord::new(
        must_uuid("aaaaaaaa-1111-2222-3333-bbbbbbbbbbbb"),
        "unbound-daw",
        "unbound-daw",
        None,
        None,
    ) {
        Ok(c) => c,
        Err(e) => panic_test(&e.to_string()),
    };
    let daw_out = match JackPortDescriptor::new(
        must_port("unbound-daw", "master_out_L"),
        JackPortKind::AudioOutput,
        Some(must_uuid("aaaaaaaa-0000-0000-0000-000000000001")),
        None,
        JackPortFlags::default(),
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(daw_live.add_port(daw_out).is_ok());

    let mut sys_live = match JackClientRecord::new(
        must_uuid("cccccccc-1111-2222-3333-dddddddddddd"),
        "system",
        "system",
        None,
        None,
    ) {
        Ok(c) => c,
        Err(e) => panic_test(&e.to_string()),
    };
    let sys_wrong_kind = match JackPortDescriptor::new(
        must_port("system", "playback_1"),
        JackPortKind::MidiInput,
        Some(must_uuid("cccccccc-0000-0000-0000-000000000001")),
        None,
        JackPortFlags::default(),
        Some(0),
    ) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert!(sys_live.add_port(sys_wrong_kind).is_ok());
    assert!(live.register_live_client(daw_live).is_ok());
    assert!(live.register_live_client(sys_live).is_ok());

    let plan = match plan_restore(&snap, &live, 48_000, 128, false, &RestorePolicy::default()) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };
    assert_eq!(plan.resolved.len(), 0);
    assert_eq!(plan.skipped.len(), 2);
    assert!(matches!(
        plan.skipped[0].reason,
        JackSessionError::IncompatiblePortKinds { .. }
    ));
    assert!(matches!(
        plan.skipped[1].reason,
        JackSessionError::MissingEndpoint(_)
    ));
}

#[test]
fn reconnect_tracker_handles_backoff_exhaustion_and_fatal_errors() {
    let snap = sample_snapshot();
    let mut live = LivePortGraph::new();
    for client in snap.clients.values() {
        assert!(live.register_live_client(client.clone()).is_ok());
    }
    let plan = match plan_restore(&snap, &live, 48_000, 128, false, &RestorePolicy::default()) {
        Ok(p) => p,
        Err(e) => panic_test(&e.to_string()),
    };

    let mut tracker = ReconnectTracker::from_plan(&plan, 2);
    let src_a = must_port("unbound-daw", "master_out_L");
    let dst_a = must_port("system", "playback_1");
    let src_m = must_port("unbound-daw", "midi_out");
    let dst_m = must_port("system", "midi_playback_1");

    assert_eq!(
        tracker.record_failure(
            &src_a,
            &dst_a,
            JackSessionError::MissingEndpoint("system:playback_1".to_owned()),
        ),
        Ok(RetryDisposition::RetryAfterMs(250))
    );
    assert_eq!(
        tracker.record_failure(
            &src_a,
            &dst_a,
            JackSessionError::MissingEndpoint("system:playback_1".to_owned()),
        ),
        Ok(RetryDisposition::RetryAfterMs(500))
    );
    assert_eq!(
        tracker.record_failure(
            &src_a,
            &dst_a,
            JackSessionError::MissingEndpoint("system:playback_1".to_owned()),
        ),
        Ok(RetryDisposition::Exhausted)
    );
    assert_eq!(
        tracker.record_failure(
            &src_m,
            &dst_m,
            JackSessionError::IncompatiblePortKinds {
                source: JackPortKind::MidiOutput,
                target: JackPortKind::AudioInput,
            },
        ),
        Ok(RetryDisposition::Fatal)
    );

    let summary = tracker.summary();
    assert_eq!(
        summary,
        ReconnectSummary {
            total: 2,
            connected: 0,
            pending_or_retrying: 0,
            failed: 2,
        }
    );
}
