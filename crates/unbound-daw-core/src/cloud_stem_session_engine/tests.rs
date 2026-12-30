use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::{
    CLOUD_STEM_SCHEMA_VERSION, CLOUD_STEM_SESSION_EXT_KEY, CloudStemSession, CloudStemSessionError,
    CollabRole, MAX_COLLAB_RECIPIENTS, MAX_STEM_CHUNK_COUNT, StemAccessAction, StemChunkDescriptor,
    StemCipherSuite, StemKeyEnvelope, StemRenderState, authorize_recipient, decode_session_json,
    encode_session_json, grant_recipient_envelope, revoke_recipient_envelope,
    rotate_recipient_envelope, summarize_session, transition_render_state, validate_session,
};

fn make_envelope(
    recipient_id: &str,
    key_id: &str,
    role: CollabRole,
    expires_at: u64,
    allow_download_raw: bool,
    allow_export_review_bundle: bool,
) -> StemKeyEnvelope {
    StemKeyEnvelope {
        recipient_id: recipient_id.to_owned(),
        key_id: key_id.to_owned(),
        role,
        wrapped_key_hex: "0123456789abcdef0123456789abcdef".to_owned(),
        expires_at_unix_sec: expires_at,
        allow_download_raw,
        allow_export_review_bundle,
    }
}

fn make_chunk(
    index: u32,
    byte_offset: u64,
    byte_len: u64,
    frame_start: u64,
    frame_len: u64,
) -> StemChunkDescriptor {
    StemChunkDescriptor {
        chunk_index: index,
        byte_offset,
        byte_len,
        frame_start,
        frame_len,
        expected_crc32c: 0x1020_3040 + index,
        expected_digest_hex: "abcdef0123456789abcdef0123456789".to_owned(),
        nonce_hex: "00112233445566778899aabb".to_owned(),
    }
}

fn sample_session() -> CloudStemSession {
    let mut recipients = BTreeMap::new();
    recipients.insert(
        "owner-1".to_owned(),
        make_envelope(
            "owner-1",
            "key-owner-v1",
            CollabRole::Owner,
            2000,
            true,
            true,
        ),
    );
    recipients.insert(
        "mixer-1".to_owned(),
        make_envelope(
            "mixer-1",
            "key-mixer-v1",
            CollabRole::Mixer,
            2000,
            true,
            true,
        ),
    );
    recipients.insert(
        "guest-1".to_owned(),
        make_envelope(
            "guest-1",
            "key-guest-v1",
            CollabRole::ReadOnlyGuest,
            2000,
            true,
            true,
        ),
    );
    let chunks = vec![
        make_chunk(0, 0, 1024, 0, 512),
        make_chunk(1, 1024, 2048, 512, 1024),
    ];
    CloudStemSession {
        schema_version: CLOUD_STEM_SCHEMA_VERSION,
        session_id: "sess-cloudstem-001".to_owned(),
        project_id: "proj-mix-2026".to_owned(),
        stem_name: "主唱干声 \"混响前\"\\第一轨".to_owned(),
        cipher_suite: StemCipherSuite::ChaCha20Poly1305EnvelopeV1,
        state: StemRenderState::Draft,
        sample_rate_hz: 48_000,
        channel_count: 2,
        total_frames: 1536,
        session_revision: 1,
        created_at_unix_sec: 1000,
        updated_at_unix_sec: 1000,
        recipients,
        chunks,
        audit_log: Vec::new(),
    }
}

#[test]
fn test_codec_round_trip_and_summary() {
    let session = sample_session();
    assert_eq!(CLOUD_STEM_SESSION_EXT_KEY, "cloud_stem_session_engine_v1");
    let encoded = match encode_session_json(&session) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    let decoded = match decode_session_json(&encoded) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(decoded, session);
    let summary = match summarize_session(&decoded) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(summary.total_bytes, 3072);
    assert_eq!(summary.total_frames, 1536);
    assert_eq!(summary.state_label_zh, "草稿");
    assert_eq!(summary.integrity_tag_hex.len(), 16);
}

#[test]
fn test_reject_duplicate_chunk_index() {
    let mut session = sample_session();
    session.chunks.push(make_chunk(1, 3072, 512, 1536, 256));
    session.total_frames = 1792;
    assert_eq!(
        validate_session(&session),
        Err(CloudStemSessionError::DuplicateChunkIndex(1))
    );
}

#[test]
fn test_reject_non_contiguous_byte_and_frame_ranges() {
    let mut bad_bytes = sample_session();
    bad_bytes.chunks[1].byte_offset = 1025;
    assert_eq!(
        validate_session(&bad_bytes),
        Err(CloudStemSessionError::NonContiguousByteRange {
            chunk_index: 1,
            expected: 1024,
            actual: 1025,
        })
    );

    let mut bad_frames = sample_session();
    bad_frames.chunks[1].frame_start = 600;
    assert_eq!(
        validate_session(&bad_frames),
        Err(CloudStemSessionError::NonContiguousFrameRange {
            chunk_index: 1,
            expected: 512,
            actual: 600,
        })
    );
}

#[test]
fn test_chunk_limit_boundary_4096() {
    let mut session = sample_session();
    session.chunks.clear();
    for i in 0..MAX_STEM_CHUNK_COUNT {
        let idx = i as u32;
        session
            .chunks
            .push(make_chunk(idx, i as u64 * 16, 16, i as u64 * 8, 8));
    }
    session.total_frames = (MAX_STEM_CHUNK_COUNT as u64) * 8;
    assert!(validate_session(&session).is_ok());

    let extra_idx = MAX_STEM_CHUNK_COUNT as u32;
    session.chunks.push(make_chunk(
        extra_idx,
        (MAX_STEM_CHUNK_COUNT as u64) * 16,
        16,
        (MAX_STEM_CHUNK_COUNT as u64) * 8,
        8,
    ));
    session.total_frames += 8;
    assert_eq!(
        validate_session(&session),
        Err(CloudStemSessionError::TooManyChunks {
            count: MAX_STEM_CHUNK_COUNT + 1,
            max: MAX_STEM_CHUNK_COUNT,
        })
    );
}

#[test]
fn test_recipient_limit_boundary_64() {
    let mut session = sample_session();
    session.recipients.clear();
    for i in 0..MAX_COLLAB_RECIPIENTS {
        let id = format!("user-{i:02}");
        session.recipients.insert(
            id.clone(),
            make_envelope(
                &id,
                "key-v1",
                CollabRole::ProducerReviewer,
                2000,
                false,
                true,
            ),
        );
    }
    assert!(validate_session(&session).is_ok());

    let extra = "user-overflow".to_owned();
    session.recipients.insert(
        extra.clone(),
        make_envelope(
            &extra,
            "key-v1",
            CollabRole::ReadOnlyGuest,
            2000,
            false,
            true,
        ),
    );
    assert_eq!(
        validate_session(&session),
        Err(CloudStemSessionError::TooManyRecipients {
            count: MAX_COLLAB_RECIPIENTS + 1,
            max: MAX_COLLAB_RECIPIENTS,
        })
    );
}

#[test]
fn test_reject_expired_envelope() {
    let session = sample_session();
    let err = authorize_recipient(
        &session,
        "mixer-1",
        "key-mixer-v1",
        StemAccessAction::DownloadRawStem,
        2000,
    );
    assert_eq!(
        err,
        Err(CloudStemSessionError::EnvelopeExpired {
            recipient_id: "mixer-1".to_owned(),
            expires_at: 2000,
            now: 2000,
        })
    );
}

#[test]
fn test_read_only_guest_cannot_download_raw_but_can_export_review_bundle() {
    let session = sample_session();
    let raw_res = authorize_recipient(
        &session,
        "guest-1",
        "key-guest-v1",
        StemAccessAction::DownloadRawStem,
        1500,
    );
    assert_eq!(
        raw_res,
        Err(CloudStemSessionError::PermissionDenied {
            recipient_id: "guest-1".to_owned(),
            role: "只读访客",
            action: "下载原始干声",
        })
    );
    let review_res = authorize_recipient(
        &session,
        "guest-1",
        "key-guest-v1",
        StemAccessAction::ExportReviewBundle,
        1500,
    );
    assert!(review_res.is_ok());
}

#[test]
fn test_key_rotation_invalidates_old_key_and_bumps_revision() {
    let mut session = sample_session();
    let initial_rev = session.session_revision;
    let rotate_res = rotate_recipient_envelope(
        &mut session,
        "owner-1",
        "mixer-1",
        "key-mixer-v2",
        "fedcba9876543210fedcba9876543210",
        3000,
        1200,
    );
    assert!(rotate_res.is_ok());
    assert_eq!(session.session_revision, initial_rev + 1);
    assert_eq!(session.updated_at_unix_sec, 1200);
    assert_eq!(
        authorize_recipient(
            &session,
            "mixer-1",
            "key-mixer-v1",
            StemAccessAction::DownloadRawStem,
            1500,
        ),
        Err(CloudStemSessionError::RecipientKeyMismatch {
            recipient_id: "mixer-1".to_owned(),
        })
    );
    assert!(
        authorize_recipient(
            &session,
            "mixer-1",
            "key-mixer-v2",
            StemAccessAction::DownloadRawStem,
            2500,
        )
        .is_ok()
    );
    assert_eq!(session.audit_log.len(), 1);
    assert!(session.audit_log[0].summary_zh.contains("key-mixer-v2"));
}

#[test]
fn test_grant_and_revoke_recipient_updates_access() {
    let mut session = sample_session();
    let new_env = make_envelope(
        "master-1",
        "key-master-v1",
        CollabRole::MasteringEngineer,
        2500,
        true,
        true,
    );
    assert!(grant_recipient_envelope(&mut session, "owner-1", new_env, 1100).is_ok());
    assert!(
        authorize_recipient(
            &session,
            "master-1",
            "key-master-v1",
            StemAccessAction::TransitionState,
            1150,
        )
        .is_ok()
    );
    let removed = revoke_recipient_envelope(&mut session, "owner-1", "master-1", 1200);
    assert!(removed.is_ok());
    assert_eq!(
        authorize_recipient(
            &session,
            "master-1",
            "key-master-v1",
            StemAccessAction::ViewMetadata,
            1250,
        ),
        Err(CloudStemSessionError::RecipientNotFound(
            "master-1".to_owned()
        ))
    );
}

#[test]
fn test_render_state_machine_valid_and_invalid_transitions() {
    let mut session = sample_session();
    assert!(
        transition_render_state(&mut session, "mixer-1", StemRenderState::Queued, 1100).is_ok()
    );
    assert!(
        transition_render_state(&mut session, "mixer-1", StemRenderState::Rendering, 1200).is_ok()
    );
    assert!(
        transition_render_state(&mut session, "owner-1", StemRenderState::Sealed, 1300).is_ok()
    );
    assert_eq!(
        transition_render_state(&mut session, "owner-1", StemRenderState::Draft, 1400),
        Err(CloudStemSessionError::InvalidStateTransition {
            from: "已封存",
            to: "草稿",
        })
    );
    assert!(
        transition_render_state(&mut session, "owner-1", StemRenderState::Revoked, 1500).is_ok()
    );
    assert_eq!(
        transition_render_state(&mut session, "owner-1", StemRenderState::Rendering, 1600),
        Err(CloudStemSessionError::SessionRevoked)
    );
}

#[test]
fn test_decode_rejects_trailing_garbage_and_bad_schema() {
    let session = sample_session();
    let encoded = match encode_session_json(&session) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    let trailing = format!("{encoded} {{}}");
    assert!(matches!(
        decode_session_json(&trailing),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let bad_schema = encoded.replacen("\"schema_version\":1", "\"schema_version\":99", 1);
    assert_eq!(
        decode_session_json(&bad_schema),
        Err(CloudStemSessionError::UnsupportedSchemaVersion(99))
    );
}

#[test]
fn test_validation_rejects_invalid_metadata_and_hex() {
    let mut bad_rate = sample_session();
    bad_rate.sample_rate_hz = 0;
    assert_eq!(
        validate_session(&bad_rate),
        Err(CloudStemSessionError::InvalidSampleRate(0))
    );

    let mut bad_channels = sample_session();
    bad_channels.channel_count = 0;
    assert_eq!(
        validate_session(&bad_channels),
        Err(CloudStemSessionError::InvalidChannelCount(0))
    );

    let mut bad_name = sample_session();
    bad_name.stem_name = "   ".to_owned();
    assert_eq!(
        validate_session(&bad_name),
        Err(CloudStemSessionError::EmptyField("stem_name"))
    );

    let mut bad_hex = sample_session();
    bad_hex.chunks[0].nonce_hex = "ABCDEF0123456789".to_owned();
    assert!(matches!(
        validate_session(&bad_hex),
        Err(CloudStemSessionError::InvalidHex {
            field: "nonce_hex",
            ..
        })
    ));
}

#[test]
fn test_source_hygiene_redlines() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let module_dir = if dir.join("src/cloud_stem_session_engine").exists() {
        dir.join("src/cloud_stem_session_engine")
    } else {
        dir.to_path_buf()
    };
    let forbidden = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
    ];
    let entries = match fs::read_dir(&module_dir) {
        Ok(it) => it,
        Err(err) => return assert!(false, "{err}"),
    };
    let mut checked = 0usize;
    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => return assert!(false, "{err}"),
        };
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(err) => return assert!(false, "{err}"),
            };
            checked += 1;
            for token in forbidden {
                assert!(
                    !content.contains(token),
                    "文件 {:?} 命中禁用词 {}",
                    path,
                    token
                );
            }
        }
    }
    assert!(checked >= 6);
}
