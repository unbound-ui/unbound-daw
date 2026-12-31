use std::collections::BTreeMap;

use super::{
    BinaryCollabCodec, COLLAB_PROTOCOL_EXT_KEY, COLLAB_WIRE_MAGIC, COLLAB_WIRE_VERSION,
    CausalStamp, CollabEventCodec, CollabEventPayload, CollabProtocolError, CollabReviewSessionFsm,
    CollabWireEnvelope, MAX_ACTIVE_PEERS, MAX_REVIEW_THREADS, PeerPresenceState, PeerRole,
    ReviewThreadStatus, VectorClock, compute_envelope_crc32c, crc32c, export_session_bytes,
    export_session_ext_value, import_session_bytes, import_session_ext_value,
    is_valid_status_transition,
};

fn make_peer(peer_id: &str, name: &str, role: PeerRole, heartbeat_ms: u64) -> PeerPresenceState {
    PeerPresenceState {
        peer_id: peer_id.to_owned(),
        display_name: name.to_owned(),
        role,
        playhead_sample: 0,
        is_playing: false,
        follow_target_peer_id: None,
        last_heartbeat_ms: heartbeat_ms,
    }
}

fn make_env(
    sender_id: &str,
    lamport: u64,
    timestamp_unix_ms: u64,
    payload: CollabEventPayload,
) -> CollabWireEnvelope {
    let mut vc = VectorClock::new();
    vc.observe(sender_id, lamport);
    let mut env = CollabWireEnvelope {
        protocol_version: COLLAB_WIRE_VERSION,
        sender_id: sender_id.to_owned(),
        causal: CausalStamp::new(lamport, sender_id),
        vector_clock: vc,
        timestamp_unix_ms,
        payload,
        crc32c: 0,
    };
    env.crc32c = compute_envelope_crc32c(&env).expect("crc32c");
    env
}

#[test]
fn wire_roundtrip_all_payload_variants() {
    let samples = vec![
        make_env(
            "peer-a",
            1,
            1000,
            CollabEventPayload::OpenThread {
                thread_id: "t-1".to_owned(),
                timecode_sample: 48_000,
                track_id: Some("trk-vocal".to_owned()),
                title: "人声齿音微调".to_owned(),
                initial_body: "01:02 处略偏尖".to_owned(),
            },
        ),
        make_env(
            "peer-b",
            2,
            1005,
            CollabEventPayload::AppendReply {
                thread_id: "t-1".to_owned(),
                comment_id: "c-2".to_owned(),
                body_text: "已加入 De-Esser 3.5dB".to_owned(),
            },
        ),
        make_env(
            "peer-a",
            3,
            1010,
            CollabEventPayload::SetThreadStatus {
                thread_id: "t-1".to_owned(),
                status: ReviewThreadStatus::Approved,
            },
        ),
        make_env(
            "peer-c",
            4,
            1015,
            CollabEventPayload::UpdatePresence {
                playhead_sample: 96_000,
                is_playing: true,
                follow_target_peer_id: Some("peer-a".to_owned()),
            },
        ),
    ];

    for env in samples {
        let encoded = BinaryCollabCodec::encode_envelope(&env).expect("encode");
        assert_eq!(&encoded[..4], &COLLAB_WIRE_MAGIC);
        let decoded = BinaryCollabCodec::decode_envelope(&encoded).expect("decode");
        assert_eq!(decoded, env);
    }
}

#[test]
fn wire_rejects_invalid_magic() {
    let env = make_env(
        "peer-a",
        1,
        1000,
        CollabEventPayload::UpdatePresence {
            playhead_sample: 0,
            is_playing: false,
            follow_target_peer_id: None,
        },
    );
    let mut encoded = BinaryCollabCodec::encode_envelope(&env).expect("encode");
    encoded[0] ^= 0xFF;
    assert_eq!(
        BinaryCollabCodec::decode_envelope(&encoded),
        Err(CollabProtocolError::InvalidMagic)
    );
}

#[test]
fn wire_rejects_unsupported_version() {
    let env = make_env(
        "peer-a",
        1,
        1000,
        CollabEventPayload::UpdatePresence {
            playhead_sample: 0,
            is_playing: false,
            follow_target_peer_id: None,
        },
    );
    let mut encoded = BinaryCollabCodec::encode_envelope(&env).expect("encode");
    encoded[4] = 9;
    encoded[5] = 0;
    assert_eq!(
        BinaryCollabCodec::decode_envelope(&encoded),
        Err(CollabProtocolError::UnsupportedVersion(9))
    );
}

#[test]
fn wire_rejects_truncated_frame() {
    let env = make_env(
        "peer-a",
        1,
        1000,
        CollabEventPayload::SetThreadStatus {
            thread_id: "t-1".to_owned(),
            status: ReviewThreadStatus::Resolved,
        },
    );
    let encoded = BinaryCollabCodec::encode_envelope(&env).expect("encode");
    assert_eq!(
        BinaryCollabCodec::decode_envelope(&encoded[..encoded.len() - 1]),
        Err(CollabProtocolError::TruncatedFrame)
    );
    assert_eq!(
        BinaryCollabCodec::decode_envelope(&encoded[..4]),
        Err(CollabProtocolError::TruncatedFrame)
    );
}

#[test]
fn wire_rejects_single_bit_flip_with_checksum_mismatch() {
    let env = make_env(
        "peer-a",
        1,
        1000,
        CollabEventPayload::AppendReply {
            thread_id: "t-1".to_owned(),
            comment_id: "c-1".to_owned(),
            body_text: "hello world".to_owned(),
        },
    );
    let encoded = BinaryCollabCodec::encode_envelope(&env).expect("encode");
    for idx in 10..encoded.len() {
        let mut corrupted = encoded.clone();
        corrupted[idx] ^= 0x01;
        assert_eq!(
            BinaryCollabCodec::decode_envelope(&corrupted),
            Err(CollabProtocolError::ChecksumMismatch)
        );
    }
}

#[test]
fn wire_crc32c_standard_vector() {
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);
}

#[test]
fn vector_clock_partial_order_and_merge() {
    let mut a = VectorClock::new();
    a.tick("p1");
    a.tick("p1");

    let mut b = VectorClock::new();
    b.tick("p2");

    assert!(a.is_concurrent(&b));
    assert!(b.is_concurrent(&a));

    let mut c = a.clone();
    c.merge(&b);
    assert!(a.happens_before(&c));
    assert!(b.happens_before(&c));
    assert!(!c.happens_before(&a));
}

#[test]
fn out_of_order_six_events_four_permutations_converge() {
    let events = vec![
        make_env(
            "alice",
            1,
            100,
            CollabEventPayload::OpenThread {
                thread_id: "t-mix".to_owned(),
                timecode_sample: 24_000,
                track_id: Some("trk-1".to_owned()),
                title: "低频共振".to_owned(),
                initial_body: "120Hz 偏厚".to_owned(),
            },
        ),
        make_env(
            "bob",
            2,
            101,
            CollabEventPayload::AppendReply {
                thread_id: "t-mix".to_owned(),
                comment_id: "c-bob-1".to_owned(),
                body_text: "切 2dB".to_owned(),
            },
        ),
        make_env(
            "carol",
            2,
            102,
            CollabEventPayload::AppendReply {
                thread_id: "t-mix".to_owned(),
                comment_id: "c-carol-1".to_owned(),
                body_text: "同时做动态 EQ".to_owned(),
            },
        ),
        make_env(
            "bob",
            3,
            103,
            CollabEventPayload::SetThreadStatus {
                thread_id: "t-mix".to_owned(),
                status: ReviewThreadStatus::ChangesRequested,
            },
        ),
        make_env(
            "alice",
            4,
            104,
            CollabEventPayload::AppendReply {
                thread_id: "t-mix".to_owned(),
                comment_id: "c-alice-2".to_owned(),
                body_text: "已重混并导出".to_owned(),
            },
        ),
        make_env(
            "carol",
            5,
            105,
            CollabEventPayload::SetThreadStatus {
                thread_id: "t-mix".to_owned(),
                status: ReviewThreadStatus::Approved,
            },
        ),
    ];

    let permutations: [[usize; 6]; 4] = [
        [0, 1, 2, 3, 4, 5],
        [5, 4, 3, 2, 1, 0],
        [3, 1, 5, 0, 4, 2],
        [2, 5, 0, 4, 1, 3],
    ];

    let mut baseline = None;
    for perm in permutations {
        let mut fsm = CollabReviewSessionFsm::new("local");
        fsm.register_peer(make_peer("alice", "Alice", PeerRole::Owner, 100))
            .expect("peer");
        fsm.register_peer(make_peer("bob", "Bob", PeerRole::MixEngineer, 100))
            .expect("peer");
        fsm.register_peer(make_peer(
            "carol",
            "Carol",
            PeerRole::MasteringEngineer,
            100,
        ))
        .expect("peer");

        let reordered: Vec<CollabWireEnvelope> = perm.iter().map(|&i| events[i].clone()).collect();
        let applied = fsm.ingest_batch_sorted(&reordered).expect("ingest");
        assert_eq!(applied, 6);

        let thread = fsm.thread("t-mix").expect("thread").clone();
        assert_eq!(thread.status, ReviewThreadStatus::Approved);
        assert_eq!(thread.comments.len(), 4);
        match &baseline {
            None => baseline = Some(thread),
            Some(expected) => assert_eq!(&thread, expected),
        }
    }
}

#[test]
fn out_of_order_buffered_single_apply_converges() {
    let open = make_env(
        "alice",
        1,
        10,
        CollabEventPayload::OpenThread {
            thread_id: "t-buf".to_owned(),
            timecode_sample: 1024,
            track_id: None,
            title: "缓冲测试".to_owned(),
            initial_body: "首条".to_owned(),
        },
    );
    let reply = make_env(
        "bob",
        2,
        20,
        CollabEventPayload::AppendReply {
            thread_id: "t-buf".to_owned(),
            comment_id: "c-2".to_owned(),
            body_text: "后发先至".to_owned(),
        },
    );
    let status = make_env(
        "alice",
        3,
        30,
        CollabEventPayload::SetThreadStatus {
            thread_id: "t-buf".to_owned(),
            status: ReviewThreadStatus::Resolved,
        },
    );

    let mut fsm = CollabReviewSessionFsm::new("alice");
    assert!(fsm.apply_envelope_buffered(&status).expect("status"));
    assert!(fsm.apply_envelope_buffered(&reply).expect("reply"));
    assert!(fsm.thread("t-buf").is_none());
    assert!(fsm.apply_envelope_buffered(&open).expect("open"));

    let thread = fsm.thread("t-buf").expect("thread");
    assert_eq!(thread.status, ReviewThreadStatus::Resolved);
    assert_eq!(thread.comments.len(), 2);
}

#[test]
fn duplicate_causal_stamp_is_idempotently_ignored() {
    let mut fsm = CollabReviewSessionFsm::new("alice");
    let env = make_env(
        "alice",
        1,
        100,
        CollabEventPayload::OpenThread {
            thread_id: "t-dup".to_owned(),
            timecode_sample: 0,
            track_id: None,
            title: "去重".to_owned(),
            initial_body: "body".to_owned(),
        },
    );
    fsm.apply_envelope(&env).expect("first");
    assert_eq!(
        fsm.apply_envelope(&env),
        Err(CollabProtocolError::DuplicateEventIgnored)
    );
    assert_eq!(fsm.thread("t-dup").expect("thread").comments.len(), 1);
}

#[test]
fn observer_cannot_mutate_threads_or_status() {
    let mut fsm = CollabReviewSessionFsm::new("owner");
    fsm.register_peer(make_peer("owner", "Owner", PeerRole::Owner, 10))
        .expect("owner");
    fsm.register_peer(make_peer("obs", "Observer", PeerRole::Observer, 10))
        .expect("observer");

    let open = make_env(
        "owner",
        1,
        20,
        CollabEventPayload::OpenThread {
            thread_id: "t-perm".to_owned(),
            timecode_sample: 0,
            track_id: None,
            title: "权限测试".to_owned(),
            initial_body: "init".to_owned(),
        },
    );
    fsm.apply_envelope(&open).expect("open");

    let obs_open = make_env(
        "obs",
        2,
        21,
        CollabEventPayload::OpenThread {
            thread_id: "t-obs".to_owned(),
            timecode_sample: 0,
            track_id: None,
            title: "x".to_owned(),
            initial_body: "y".to_owned(),
        },
    );
    assert_eq!(
        fsm.apply_envelope(&obs_open),
        Err(CollabProtocolError::PermissionDenied {
            role: PeerRole::Observer,
            action: "open_thread",
        })
    );

    let obs_reply = make_env(
        "obs",
        3,
        22,
        CollabEventPayload::AppendReply {
            thread_id: "t-perm".to_owned(),
            comment_id: "c-obs".to_owned(),
            body_text: "nope".to_owned(),
        },
    );
    assert_eq!(
        fsm.apply_envelope(&obs_reply),
        Err(CollabProtocolError::PermissionDenied {
            role: PeerRole::Observer,
            action: "append_reply",
        })
    );

    let obs_status = make_env(
        "obs",
        4,
        23,
        CollabEventPayload::SetThreadStatus {
            thread_id: "t-perm".to_owned(),
            status: ReviewThreadStatus::Approved,
        },
    );
    assert_eq!(
        fsm.apply_envelope(&obs_status),
        Err(CollabProtocolError::PermissionDenied {
            role: PeerRole::Observer,
            action: "set_thread_status",
        })
    );

    let obs_presence = make_env(
        "obs",
        5,
        24,
        CollabEventPayload::UpdatePresence {
            playhead_sample: 12_345,
            is_playing: true,
            follow_target_peer_id: Some("owner".to_owned()),
        },
    );
    fsm.apply_envelope(&obs_presence)
        .expect("observer presence");
    assert_eq!(fsm.peers()["obs"].playhead_sample, 12_345);
}

#[test]
fn reviewer_cannot_archive_thread() {
    let mut fsm = CollabReviewSessionFsm::new("owner");
    fsm.register_peer(make_peer("owner", "Owner", PeerRole::Owner, 10))
        .expect("owner");
    fsm.register_peer(make_peer("rev", "Reviewer", PeerRole::Reviewer, 10))
        .expect("rev");

    fsm.apply_envelope(&make_env(
        "owner",
        1,
        20,
        CollabEventPayload::OpenThread {
            thread_id: "t-r".to_owned(),
            timecode_sample: 0,
            track_id: None,
            title: "t".to_owned(),
            initial_body: "b".to_owned(),
        },
    ))
    .expect("open");

    assert_eq!(
        fsm.apply_envelope(&make_env(
            "rev",
            2,
            21,
            CollabEventPayload::SetThreadStatus {
                thread_id: "t-r".to_owned(),
                status: ReviewThreadStatus::Archived,
            },
        )),
        Err(CollabProtocolError::PermissionDenied {
            role: PeerRole::Reviewer,
            action: "archive_thread",
        })
    );
}

#[test]
fn archived_thread_rejects_reopen_transition() {
    assert!(!is_valid_status_transition(
        ReviewThreadStatus::Archived,
        ReviewThreadStatus::Open
    ));
    assert!(is_valid_status_transition(
        ReviewThreadStatus::Archived,
        ReviewThreadStatus::Archived
    ));

    let mut fsm = CollabReviewSessionFsm::new("owner");
    fsm.register_peer(make_peer("owner", "Owner", PeerRole::Owner, 0))
        .expect("owner");

    fsm.produce_envelope(
        10,
        CollabEventPayload::OpenThread {
            thread_id: "t-arc".to_owned(),
            timecode_sample: 0,
            track_id: None,
            title: "归档".to_owned(),
            initial_body: "init".to_owned(),
        },
    )
    .expect("open");

    fsm.produce_envelope(
        20,
        CollabEventPayload::SetThreadStatus {
            thread_id: "t-arc".to_owned(),
            status: ReviewThreadStatus::Archived,
        },
    )
    .expect("archive");

    let err = fsm.produce_envelope(
        30,
        CollabEventPayload::SetThreadStatus {
            thread_id: "t-arc".to_owned(),
            status: ReviewThreadStatus::Open,
        },
    );
    assert_eq!(
        err,
        Err(CollabProtocolError::InvalidTransition {
            from: ReviewThreadStatus::Archived,
            to: ReviewThreadStatus::Open,
        })
    );
}

#[test]
fn strict_apply_returns_thread_not_found() {
    let mut fsm = CollabReviewSessionFsm::new("alice");
    let err = fsm.apply_envelope(&make_env(
        "alice",
        1,
        100,
        CollabEventPayload::AppendReply {
            thread_id: "missing".to_owned(),
            comment_id: "c-1".to_owned(),
            body_text: "body".to_owned(),
        },
    ));
    assert_eq!(
        err,
        Err(CollabProtocolError::ThreadNotFound("missing".to_owned()))
    );
}

#[test]
fn presence_timeout_eviction_clears_follow_targets() {
    let mut fsm = CollabReviewSessionFsm::new("p1");
    fsm.register_peer(make_peer("p1", "P1", PeerRole::Owner, 1000))
        .expect("p1");
    let mut follower = make_peer("p2", "P2", PeerRole::MixEngineer, 50_000);
    follower.follow_target_peer_id = Some("p1".to_owned());
    fsm.register_peer(follower).expect("p2");

    let evicted = fsm.evict_stale_peers(55_000, 30_000);
    assert_eq!(evicted, vec!["p1".to_owned()]);
    assert!(!fsm.peers().contains_key("p1"));
    assert_eq!(fsm.peers()["p2"].follow_target_peer_id, None);
}

#[test]
fn peer_capacity_limit_enforced() {
    let mut fsm = CollabReviewSessionFsm::new("owner");
    for i in 0..MAX_ACTIVE_PEERS {
        fsm.register_peer(make_peer(
            &format!("peer-{i:02}"),
            "P",
            PeerRole::Reviewer,
            100,
        ))
        .expect("within cap");
    }
    let err = fsm.register_peer(make_peer("peer-overflow", "X", PeerRole::Reviewer, 100));
    assert_eq!(
        err,
        Err(CollabProtocolError::CapacityExceeded {
            kind: "active_peers",
            max: MAX_ACTIVE_PEERS,
        })
    );
}

#[test]
fn thread_capacity_limit_enforced() {
    let mut fsm = CollabReviewSessionFsm::new("owner");
    for i in 0..MAX_REVIEW_THREADS {
        fsm.produce_envelope(
            u64::try_from(i).expect("idx"),
            CollabEventPayload::OpenThread {
                thread_id: format!("t-{i:03}"),
                timecode_sample: 0,
                track_id: None,
                title: "t".to_owned(),
                initial_body: "b".to_owned(),
            },
        )
        .expect("open");
    }
    let err = fsm.produce_envelope(
        999,
        CollabEventPayload::OpenThread {
            thread_id: "t-overflow".to_owned(),
            timecode_sample: 0,
            track_id: None,
            title: "t".to_owned(),
            initial_body: "b".to_owned(),
        },
    );
    assert_eq!(
        err,
        Err(CollabProtocolError::CapacityExceeded {
            kind: "review_threads",
            max: MAX_REVIEW_THREADS,
        })
    );
}

#[test]
fn persistence_ext_value_roundtrip_is_byte_deterministic() {
    assert_eq!(COLLAB_PROTOCOL_EXT_KEY, "collab_review_protocol_v1");

    let mut fsm = CollabReviewSessionFsm::new("alice");
    fsm.register_peer(make_peer("alice", "Alice", PeerRole::Owner, 100))
        .expect("alice");
    fsm.register_peer(make_peer("bob", "Bob", PeerRole::MixEngineer, 100))
        .expect("bob");

    fsm.produce_envelope(
        101,
        CollabEventPayload::OpenThread {
            thread_id: "t-1".to_owned(),
            timecode_sample: 96_000,
            track_id: Some("trk-bass".to_owned()),
            title: "贝斯压缩比例".to_owned(),
            initial_body: "建议改为 3:1".to_owned(),
        },
    )
    .expect("open");
    fsm.apply_envelope(&make_env(
        "bob",
        2,
        102,
        CollabEventPayload::AppendReply {
            thread_id: "t-1".to_owned(),
            comment_id: "c-2".to_owned(),
            body_text: "同意，已修改".to_owned(),
        },
    ))
    .expect("reply");
    fsm.produce_envelope(
        103,
        CollabEventPayload::SetThreadStatus {
            thread_id: "t-1".to_owned(),
            status: ReviewThreadStatus::Approved,
        },
    )
    .expect("approve");

    let mut extra_fields = BTreeMap::new();
    let exported_a = export_session_ext_value(&fsm).expect("export a");
    extra_fields.insert(COLLAB_PROTOCOL_EXT_KEY.to_owned(), exported_a.clone());

    let restored =
        import_session_ext_value(&extra_fields[COLLAB_PROTOCOL_EXT_KEY]).expect("import");
    assert_eq!(restored, fsm);

    let exported_b = export_session_ext_value(&restored).expect("export b");
    assert_eq!(exported_a, exported_b);
}

#[test]
fn persistence_bytes_rejects_corruption() {
    let fsm = CollabReviewSessionFsm::new("alice");
    let mut bytes = export_session_bytes(&fsm).expect("export");
    bytes[10] ^= 0x04;
    assert_eq!(
        import_session_bytes(&bytes),
        Err(CollabProtocolError::ChecksumMismatch)
    );
}

#[test]
fn wire_rejects_extra_trailing_bytes() {
    let env = make_env(
        "peer-a",
        1,
        1000,
        CollabEventPayload::UpdatePresence {
            playhead_sample: 0,
            is_playing: false,
            follow_target_peer_id: None,
        },
    );
    let mut encoded = BinaryCollabCodec::encode_envelope(&env).expect("encode");
    encoded.push(0xAA);
    assert_eq!(
        BinaryCollabCodec::decode_envelope(&encoded),
        Err(CollabProtocolError::TruncatedFrame)
    );
}

#[test]
fn presence_update_creates_and_refreshes_peer_state() {
    let mut fsm = CollabReviewSessionFsm::new("host");
    let ev1 = make_env(
        "guest-1",
        1,
        5000,
        CollabEventPayload::UpdatePresence {
            playhead_sample: 44_100,
            is_playing: true,
            follow_target_peer_id: Some("host".to_owned()),
        },
    );
    fsm.apply_envelope(&ev1).expect("first presence");
    assert_eq!(fsm.peers()["guest-1"].playhead_sample, 44_100);
    assert!(fsm.peers()["guest-1"].is_playing);
    assert_eq!(fsm.peers()["guest-1"].last_heartbeat_ms, 5000);

    let ev2 = make_env(
        "guest-1",
        2,
        7500,
        CollabEventPayload::UpdatePresence {
            playhead_sample: 88_200,
            is_playing: false,
            follow_target_peer_id: None,
        },
    );
    fsm.apply_envelope(&ev2).expect("second presence");
    assert_eq!(fsm.peers()["guest-1"].playhead_sample, 88_200);
    assert!(!fsm.peers()["guest-1"].is_playing);
    assert_eq!(fsm.peers()["guest-1"].follow_target_peer_id, None);
    assert_eq!(fsm.peers()["guest-1"].last_heartbeat_ms, 7500);
}

#[test]
fn status_stamp_lww_ignores_older_status_event() {
    let mut fsm = CollabReviewSessionFsm::new("alice");
    let open = make_env(
        "alice",
        1,
        10,
        CollabEventPayload::OpenThread {
            thread_id: "t-lww".to_owned(),
            timecode_sample: 0,
            track_id: None,
            title: "LWW".to_owned(),
            initial_body: "init".to_owned(),
        },
    );
    let newer = make_env(
        "bob",
        5,
        50,
        CollabEventPayload::SetThreadStatus {
            thread_id: "t-lww".to_owned(),
            status: ReviewThreadStatus::Approved,
        },
    );
    let older = make_env(
        "alice",
        2,
        20,
        CollabEventPayload::SetThreadStatus {
            thread_id: "t-lww".to_owned(),
            status: ReviewThreadStatus::ChangesRequested,
        },
    );
    fsm.apply_envelope(&open).expect("open");
    fsm.apply_envelope(&newer).expect("newer");
    fsm.apply_envelope(&older).expect("older ignored");
    assert_eq!(
        fsm.thread("t-lww").expect("thread").status,
        ReviewThreadStatus::Approved
    );
}

#[test]
fn error_display_and_std_error_trait() {
    let err: Box<dyn std::error::Error> = Box::new(CollabProtocolError::ChecksumMismatch);
    assert!(!err.to_string().is_empty());
    assert!(
        CollabProtocolError::UnsupportedVersion(42)
            .to_string()
            .contains("42")
    );
    assert!(
        CollabProtocolError::ThreadNotFound("t-x".to_owned())
            .to_string()
            .contains("t-x")
    );
}
