#[path = "../src/cloud_stem_session_engine/acl.rs"]
mod acl;
#[path = "../src/cloud_stem_session_engine/codec.rs"]
mod codec;
#[path = "../src/cloud_stem_session_engine/error.rs"]
mod error;
#[path = "../src/cloud_stem_session_engine/types.rs"]
mod types;
#[path = "../src/cloud_stem_session_engine/validator.rs"]
mod validator;

use std::collections::BTreeMap;

use acl::{
    authorize_recipient, grant_recipient_envelope, revoke_recipient_envelope,
    rotate_recipient_envelope, transition_render_state,
};
use codec::{decode_session_json, encode_session_json};
use error::CloudStemSessionError;
use types::{
    CloudStemSession, CollabRole, SessionAuditEvent, StemAccessAction, StemChunkDescriptor,
    StemCipherSuite, StemKeyEnvelope, StemRenderState,
};
use validator::{
    compute_session_integrity_tag_hex, is_valid_lowercase_hex, summarize_session, validate_session,
};

const CLOUD_STEM_SESSION_EXT_KEY: &str = "cloud_stem_session_engine_v1";
const CLOUD_STEM_SCHEMA_VERSION: u32 = 1;
const MAX_STEM_CHUNK_COUNT: usize = 4096;
const MAX_COLLAB_RECIPIENTS: usize = 64;
const MAX_CHANNEL_COUNT: u16 = 64;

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
        expected_crc32c: 0x2030_4050 + index,
        expected_digest_hex: "abcdef0123456789abcdef0123456789".to_owned(),
        nonce_hex: "00112233445566778899aabb".to_owned(),
    }
}

fn baseline_session() -> CloudStemSession {
    let mut recipients = BTreeMap::new();
    recipients.insert(
        "owner-1".to_owned(),
        make_envelope(
            "owner-1",
            "key-owner-v1",
            CollabRole::Owner,
            5000,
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
            5000,
            true,
            true,
        ),
    );
    recipients.insert(
        "master-1".to_owned(),
        make_envelope(
            "master-1",
            "key-master-v1",
            CollabRole::MasteringEngineer,
            5000,
            true,
            false,
        ),
    );
    recipients.insert(
        "producer-1".to_owned(),
        make_envelope(
            "producer-1",
            "key-producer-v1",
            CollabRole::ProducerReviewer,
            5000,
            false,
            true,
        ),
    );
    recipients.insert(
        "guest-1".to_owned(),
        make_envelope(
            "guest-1",
            "key-guest-v1",
            CollabRole::ReadOnlyGuest,
            5000,
            true,
            true,
        ),
    );
    let chunks = vec![
        make_chunk(0, 0, 2048, 0, 512),
        make_chunk(1, 2048, 4096, 512, 1024),
    ];
    CloudStemSession {
        schema_version: CLOUD_STEM_SCHEMA_VERSION,
        session_id: "sess-suite-001".to_owned(),
        project_id: "proj-cloudstem-w1".to_owned(),
        stem_name: "主唱干声".to_owned(),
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
fn schema_and_metadata_boundaries() {
    assert_eq!(CLOUD_STEM_SESSION_EXT_KEY, "cloud_stem_session_engine_v1");
    assert!(validate_session(&baseline_session()).is_ok());

    for bad_ver in [0u32, 2u32, u32::MAX] {
        let mut s = baseline_session();
        s.schema_version = bad_ver;
        assert_eq!(
            validate_session(&s),
            Err(CloudStemSessionError::UnsupportedSchemaVersion(bad_ver))
        );
    }

    let mut empty_sid = baseline_session();
    empty_sid.session_id = "  \t ".to_owned();
    assert_eq!(
        validate_session(&empty_sid),
        Err(CloudStemSessionError::EmptyField("session_id"))
    );

    let mut empty_pid = baseline_session();
    empty_pid.project_id = String::new();
    assert_eq!(
        validate_session(&empty_pid),
        Err(CloudStemSessionError::EmptyField("project_id"))
    );

    let mut empty_name = baseline_session();
    empty_name.stem_name = "\n".to_owned();
    assert_eq!(
        validate_session(&empty_name),
        Err(CloudStemSessionError::EmptyField("stem_name"))
    );

    let mut bad_rate = baseline_session();
    bad_rate.sample_rate_hz = 0;
    assert_eq!(
        validate_session(&bad_rate),
        Err(CloudStemSessionError::InvalidSampleRate(0))
    );

    for ch in [1u16, MAX_CHANNEL_COUNT] {
        let mut s = baseline_session();
        s.channel_count = ch;
        assert!(validate_session(&s).is_ok());
    }
    for ch in [0u16, MAX_CHANNEL_COUNT + 1] {
        let mut s = baseline_session();
        s.channel_count = ch;
        assert_eq!(
            validate_session(&s),
            Err(CloudStemSessionError::InvalidChannelCount(ch))
        );
    }

    let mut key_mismatch = baseline_session();
    if let Some(env) = key_mismatch.recipients.get_mut("owner-1") {
        env.recipient_id = "other-owner".to_owned();
    }
    assert!(matches!(
        validate_session(&key_mismatch),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let mut empty_key_id = baseline_session();
    if let Some(env) = empty_key_id.recipients.get_mut("owner-1") {
        env.key_id = "   ".to_owned();
    }
    assert_eq!(
        validate_session(&empty_key_id),
        Err(CloudStemSessionError::EmptyField("key_id"))
    );

    assert!(is_valid_lowercase_hex("", 0));
    assert!(!is_valid_lowercase_hex("", 2));
    assert!(!is_valid_lowercase_hex("0123456789abcde", 14));
    assert!(!is_valid_lowercase_hex("0123456789abcd", 16));
    assert!(!is_valid_lowercase_hex("0123456789ABCDEf", 16));
    assert!(!is_valid_lowercase_hex("0123456789abcdeg", 16));
    assert!(is_valid_lowercase_hex("0123456789abcdef", 16));
    assert!(is_valid_lowercase_hex(
        "00112233445566778899aabbccddeeff",
        16
    ));
}

#[test]
fn chunk_contiguity_overflow_and_limits() {
    let mut empty_chunks = baseline_session();
    empty_chunks.chunks.clear();
    empty_chunks.total_frames = 9999;
    assert!(validate_session(&empty_chunks).is_ok());

    let mut zero_byte = baseline_session();
    zero_byte.chunks[0].byte_len = 0;
    assert_eq!(
        validate_session(&zero_byte),
        Err(CloudStemSessionError::ZeroChunkLength(0))
    );

    let mut zero_frame = baseline_session();
    zero_frame.chunks[1].frame_len = 0;
    assert_eq!(
        validate_session(&zero_frame),
        Err(CloudStemSessionError::ZeroChunkLength(1))
    );

    let mut dup_idx = baseline_session();
    dup_idx.chunks.push(make_chunk(0, 6144, 512, 1536, 128));
    dup_idx.total_frames = 1664;
    assert_eq!(
        validate_session(&dup_idx),
        Err(CloudStemSessionError::DuplicateChunkIndex(0))
    );

    let mut byte_gap = baseline_session();
    byte_gap.chunks[1].byte_offset = 2049;
    assert_eq!(
        validate_session(&byte_gap),
        Err(CloudStemSessionError::NonContiguousByteRange {
            chunk_index: 1,
            expected: 2048,
            actual: 2049,
        })
    );

    let mut byte_overlap = baseline_session();
    byte_overlap.chunks[1].byte_offset = 2047;
    assert_eq!(
        validate_session(&byte_overlap),
        Err(CloudStemSessionError::NonContiguousByteRange {
            chunk_index: 1,
            expected: 2048,
            actual: 2047,
        })
    );

    let mut frame_gap = baseline_session();
    frame_gap.chunks[1].frame_start = 520;
    assert_eq!(
        validate_session(&frame_gap),
        Err(CloudStemSessionError::NonContiguousFrameRange {
            chunk_index: 1,
            expected: 512,
            actual: 520,
        })
    );

    let mut total_mismatch = baseline_session();
    total_mismatch.total_frames = 2000;
    assert_eq!(
        validate_session(&total_mismatch),
        Err(CloudStemSessionError::TotalFramesMismatch {
            expected: 2000,
            actual: 1536,
        })
    );

    let mut byte_overflow = baseline_session();
    byte_overflow.chunks = vec![
        make_chunk(0, 0, u64::MAX, 0, 10),
        make_chunk(1, u64::MAX, 1, 10, 10),
    ];
    byte_overflow.total_frames = 20;
    assert_eq!(
        validate_session(&byte_overflow),
        Err(CloudStemSessionError::NumericOverflow("byte_offset"))
    );

    let mut frame_overflow = baseline_session();
    frame_overflow.chunks = vec![
        make_chunk(0, 0, 10, 0, u64::MAX),
        make_chunk(1, 10, 10, u64::MAX, 1),
    ];
    frame_overflow.total_frames = u64::MAX;
    assert_eq!(
        validate_session(&frame_overflow),
        Err(CloudStemSessionError::NumericOverflow("frame_start"))
    );

    let mut bad_digest = baseline_session();
    bad_digest.chunks[0].expected_digest_hex = "DEADbeef01234567".to_owned();
    assert!(matches!(
        validate_session(&bad_digest),
        Err(CloudStemSessionError::InvalidHex {
            field: "expected_digest_hex",
            ..
        })
    ));

    let mut bad_nonce = baseline_session();
    bad_nonce.chunks[1].nonce_hex = "0123".to_owned();
    assert!(matches!(
        validate_session(&bad_nonce),
        Err(CloudStemSessionError::InvalidHex {
            field: "nonce_hex",
            ..
        })
    ));

    let mut at_limit = baseline_session();
    at_limit.chunks.clear();
    for i in 0..MAX_STEM_CHUNK_COUNT {
        let idx = i as u32;
        at_limit
            .chunks
            .push(make_chunk(idx, i as u64 * 32, 32, i as u64 * 16, 16));
    }
    at_limit.total_frames = (MAX_STEM_CHUNK_COUNT as u64) * 16;
    assert!(validate_session(&at_limit).is_ok());

    at_limit.chunks.push(make_chunk(
        MAX_STEM_CHUNK_COUNT as u32,
        (MAX_STEM_CHUNK_COUNT as u64) * 32,
        32,
        (MAX_STEM_CHUNK_COUNT as u64) * 16,
        16,
    ));
    at_limit.total_frames += 16;
    assert_eq!(
        validate_session(&at_limit),
        Err(CloudStemSessionError::TooManyChunks {
            count: MAX_STEM_CHUNK_COUNT + 1,
            max: MAX_STEM_CHUNK_COUNT,
        })
    );
}

#[test]
fn acl_role_matrix_and_enum_round_trips() {
    let s = baseline_session();

    assert!(
        authorize_recipient(
            &s,
            "owner-1",
            "key-owner-v1",
            StemAccessAction::RotateKeys,
            1500
        )
        .is_ok()
    );
    assert!(
        authorize_recipient(
            &s,
            "owner-1",
            "key-owner-v1",
            StemAccessAction::TransitionState,
            1500
        )
        .is_ok()
    );
    assert!(
        authorize_recipient(
            &s,
            "mixer-1",
            "key-mixer-v1",
            StemAccessAction::TransitionState,
            1500
        )
        .is_ok()
    );
    assert!(matches!(
        authorize_recipient(
            &s,
            "mixer-1",
            "key-mixer-v1",
            StemAccessAction::RotateKeys,
            1500
        ),
        Err(CloudStemSessionError::PermissionDenied { .. })
    ));
    assert!(matches!(
        authorize_recipient(
            &s,
            "master-1",
            "key-master-v1",
            StemAccessAction::ExportReviewBundle,
            1500
        ),
        Err(CloudStemSessionError::PermissionDenied { .. })
    ));
    assert!(
        authorize_recipient(
            &s,
            "master-1",
            "key-master-v1",
            StemAccessAction::TransitionState,
            1500
        )
        .is_ok()
    );
    assert!(matches!(
        authorize_recipient(
            &s,
            "producer-1",
            "key-producer-v1",
            StemAccessAction::DownloadRawStem,
            1500
        ),
        Err(CloudStemSessionError::PermissionDenied { .. })
    ));
    assert!(matches!(
        authorize_recipient(
            &s,
            "producer-1",
            "key-producer-v1",
            StemAccessAction::TransitionState,
            1500
        ),
        Err(CloudStemSessionError::PermissionDenied { .. })
    ));
    assert!(matches!(
        authorize_recipient(
            &s,
            "guest-1",
            "key-guest-v1",
            StemAccessAction::DownloadRawStem,
            1500
        ),
        Err(CloudStemSessionError::PermissionDenied { .. })
    ));
    assert!(
        authorize_recipient(
            &s,
            "guest-1",
            "key-guest-v1",
            StemAccessAction::ExportReviewBundle,
            1500
        )
        .is_ok()
    );
    assert!(
        authorize_recipient(
            &s,
            "guest-1",
            "key-guest-v1",
            StemAccessAction::ViewMetadata,
            4999
        )
        .is_ok()
    );
    assert_eq!(
        authorize_recipient(
            &s,
            "guest-1",
            "key-guest-v1",
            StemAccessAction::ViewMetadata,
            5000
        ),
        Err(CloudStemSessionError::EnvelopeExpired {
            recipient_id: "guest-1".to_owned(),
            expires_at: 5000,
            now: 5000,
        })
    );

    for suite in [
        StemCipherSuite::ChaCha20Poly1305EnvelopeV1,
        StemCipherSuite::Aes256GcmEnvelopeV1,
    ] {
        assert_eq!(StemCipherSuite::from_str_id(suite.as_str()), Some(suite));
        assert!(!suite.label_zh().is_empty());
    }
    assert_eq!(StemCipherSuite::from_str_id("unknown_cipher"), None);

    for role in [
        CollabRole::Owner,
        CollabRole::Mixer,
        CollabRole::MasteringEngineer,
        CollabRole::ProducerReviewer,
        CollabRole::ReadOnlyGuest,
    ] {
        assert_eq!(CollabRole::from_str_id(role.as_str()), Some(role));
        assert!(!role.label_zh().is_empty());
    }
    assert_eq!(CollabRole::from_str_id("unknown_role"), None);

    for state in [
        StemRenderState::Draft,
        StemRenderState::Queued,
        StemRenderState::Rendering,
        StemRenderState::Sealed,
        StemRenderState::Revoked,
    ] {
        assert_eq!(StemRenderState::from_str_id(state.as_str()), Some(state));
        assert!(!state.label_zh().is_empty());
    }
    assert_eq!(StemRenderState::from_str_id("unknown_state"), None);
}

#[test]
fn grant_revoke_rotate_and_capacity_recovery() {
    let mut s = baseline_session();
    let rev0 = s.session_revision;

    let extra = make_envelope(
        "extra-1",
        "key-extra-v1",
        CollabRole::ProducerReviewer,
        6000,
        false,
        true,
    );
    assert!(matches!(
        grant_recipient_envelope(&mut s, "mixer-1", extra.clone(), 1200),
        Err(CloudStemSessionError::PermissionDenied { .. })
    ));
    assert_eq!(
        grant_recipient_envelope(&mut s, "owner-1", extra.clone(), 5000),
        Err(CloudStemSessionError::EnvelopeExpired {
            recipient_id: "owner-1".to_owned(),
            expires_at: 5000,
            now: 5000,
        })
    );
    assert_eq!(s.session_revision, rev0);
    assert!(s.audit_log.is_empty());

    let mut bad_env = extra.clone();
    bad_env.wrapped_key_hex = "ZZ".to_owned();
    assert!(matches!(
        grant_recipient_envelope(&mut s, "owner-1", bad_env, 1200),
        Err(CloudStemSessionError::InvalidHex {
            field: "wrapped_key_hex",
            ..
        })
    ));
    assert_eq!(
        grant_recipient_envelope(
            &mut s,
            "owner-1",
            make_envelope("mixer-1", "key-dup", CollabRole::Mixer, 6000, true, true),
            1200
        ),
        Err(CloudStemSessionError::RecipientAlreadyExists(
            "mixer-1".to_owned()
        ))
    );
    assert_eq!(s.session_revision, rev0);
    assert!(s.audit_log.is_empty());

    assert_eq!(
        rotate_recipient_envelope(
            &mut s,
            "owner-1",
            "mixer-1",
            "key-mixer-v1",
            "fedcba9876543210fedcba9876543210",
            7000,
            1250
        ),
        Err(CloudStemSessionError::KeyRotationUnchanged {
            recipient_id: "mixer-1".to_owned(),
        })
    );
    assert_eq!(
        rotate_recipient_envelope(
            &mut s,
            "owner-1",
            "mixer-1",
            "   ",
            "fedcba9876543210fedcba9876543210",
            7000,
            1250
        ),
        Err(CloudStemSessionError::EmptyField("new_key_id"))
    );
    assert!(matches!(
        rotate_recipient_envelope(
            &mut s,
            "owner-1",
            "mixer-1",
            "key-mixer-v2",
            "BAD",
            7000,
            1250
        ),
        Err(CloudStemSessionError::InvalidHex {
            field: "new_wrapped_key_hex",
            ..
        })
    ));
    assert_eq!(s.session_revision, rev0);

    assert!(
        rotate_recipient_envelope(
            &mut s,
            "owner-1",
            "mixer-1",
            "key-mixer-v2",
            "fedcba9876543210fedcba9876543210",
            7000,
            1300
        )
        .is_ok()
    );
    assert_eq!(s.session_revision, rev0 + 1);
    assert_eq!(s.updated_at_unix_sec, 1300);
    assert_eq!(s.audit_log.len(), 1);
    assert_eq!(s.audit_log[0].sequence, 1);
    assert_eq!(
        authorize_recipient(
            &s,
            "mixer-1",
            "key-mixer-v1",
            StemAccessAction::DownloadRawStem,
            1301
        ),
        Err(CloudStemSessionError::RecipientKeyMismatch {
            recipient_id: "mixer-1".to_owned(),
        })
    );
    assert!(
        authorize_recipient(
            &s,
            "mixer-1",
            "key-mixer-v2",
            StemAccessAction::DownloadRawStem,
            6999
        )
        .is_ok()
    );

    assert_eq!(
        revoke_recipient_envelope(&mut s, "owner-1", "missing-user", 1350),
        Err(CloudStemSessionError::RecipientNotFound(
            "missing-user".to_owned()
        ))
    );
    let removed = revoke_recipient_envelope(&mut s, "owner-1", "guest-1", 1400);
    assert!(removed.is_ok());
    assert_eq!(s.session_revision, rev0 + 2);
    assert_eq!(s.audit_log.len(), 2);
    assert_eq!(s.audit_log[1].sequence, 2);

    while s.recipients.len() < MAX_COLLAB_RECIPIENTS {
        let id = format!("collab-{:02}", s.recipients.len());
        let env = make_envelope(&id, "key-v1", CollabRole::ReadOnlyGuest, 9000, false, true);
        assert!(grant_recipient_envelope(&mut s, "owner-1", env, 1500).is_ok());
    }
    let overflow = make_envelope(
        "collab-overflow",
        "key-v1",
        CollabRole::ReadOnlyGuest,
        9000,
        false,
        true,
    );
    assert_eq!(
        grant_recipient_envelope(&mut s, "owner-1", overflow, 1501),
        Err(CloudStemSessionError::TooManyRecipients {
            count: MAX_COLLAB_RECIPIENTS + 1,
            max: MAX_COLLAB_RECIPIENTS,
        })
    );
    assert_eq!(s.recipients.len(), MAX_COLLAB_RECIPIENTS);
}

#[test]
fn render_state_machine_exhaustion_and_revoked_lockdown() {
    let mut s = baseline_session();

    assert!(transition_render_state(&mut s, "mixer-1", StemRenderState::Queued, 1100).is_ok());
    assert!(transition_render_state(&mut s, "mixer-1", StemRenderState::Draft, 1110).is_ok());
    assert_eq!(
        transition_render_state(&mut s, "owner-1", StemRenderState::Rendering, 1120),
        Err(CloudStemSessionError::InvalidStateTransition {
            from: "草稿",
            to: "渲染中",
        })
    );
    assert_eq!(
        transition_render_state(&mut s, "owner-1", StemRenderState::Sealed, 1120),
        Err(CloudStemSessionError::InvalidStateTransition {
            from: "草稿",
            to: "已封存",
        })
    );
    assert!(matches!(
        transition_render_state(&mut s, "producer-1", StemRenderState::Queued, 1120),
        Err(CloudStemSessionError::PermissionDenied { .. })
    ));

    assert!(transition_render_state(&mut s, "owner-1", StemRenderState::Queued, 1130).is_ok());
    assert_eq!(
        transition_render_state(&mut s, "owner-1", StemRenderState::Sealed, 1135),
        Err(CloudStemSessionError::InvalidStateTransition {
            from: "排队中",
            to: "已封存",
        })
    );
    assert!(transition_render_state(&mut s, "master-1", StemRenderState::Rendering, 1140).is_ok());
    assert_eq!(
        transition_render_state(&mut s, "master-1", StemRenderState::Draft, 1145),
        Err(CloudStemSessionError::InvalidStateTransition {
            from: "渲染中",
            to: "草稿",
        })
    );
    assert!(transition_render_state(&mut s, "owner-1", StemRenderState::Sealed, 1150).is_ok());
    assert_eq!(
        transition_render_state(&mut s, "owner-1", StemRenderState::Rendering, 1155),
        Err(CloudStemSessionError::InvalidStateTransition {
            from: "已封存",
            to: "渲染中",
        })
    );
    assert!(transition_render_state(&mut s, "owner-1", StemRenderState::Revoked, 1160).is_ok());

    assert_eq!(
        authorize_recipient(
            &s,
            "owner-1",
            "key-owner-v1",
            StemAccessAction::ViewMetadata,
            1161
        ),
        Err(CloudStemSessionError::SessionRevoked)
    );
    assert_eq!(
        grant_recipient_envelope(
            &mut s,
            "owner-1",
            make_envelope(
                "new-1",
                "k-1",
                CollabRole::ReadOnlyGuest,
                9000,
                false,
                false
            ),
            1162
        ),
        Err(CloudStemSessionError::SessionRevoked)
    );
    assert_eq!(
        revoke_recipient_envelope(&mut s, "owner-1", "mixer-1", 1163),
        Err(CloudStemSessionError::SessionRevoked)
    );
    assert_eq!(
        rotate_recipient_envelope(
            &mut s,
            "owner-1",
            "mixer-1",
            "key-mixer-v2",
            "fedcba9876543210fedcba9876543210",
            9000,
            1164
        ),
        Err(CloudStemSessionError::SessionRevoked)
    );
    assert_eq!(
        transition_render_state(&mut s, "owner-1", StemRenderState::Draft, 1165),
        Err(CloudStemSessionError::SessionRevoked)
    );

    let mut seq_overflow = baseline_session();
    seq_overflow.audit_log.push(SessionAuditEvent {
        sequence: u64::MAX,
        timestamp_unix_sec: 1000,
        actor_id: "owner-1".to_owned(),
        summary_zh: "边界测试事件".to_owned(),
    });
    assert_eq!(
        transition_render_state(&mut seq_overflow, "owner-1", StemRenderState::Queued, 1001),
        Err(CloudStemSessionError::NumericOverflow("audit_sequence"))
    );

    let mut rev_overflow = baseline_session();
    rev_overflow.session_revision = u64::MAX;
    assert_eq!(
        transition_render_state(&mut rev_overflow, "owner-1", StemRenderState::Queued, 1001),
        Err(CloudStemSessionError::NumericOverflow("session_revision"))
    );
}

#[test]
fn codec_strict_json_rejection_and_escaping_round_trip() {
    let mut s = baseline_session();
    s.cipher_suite = StemCipherSuite::Aes256GcmEnvelopeV1;
    s.stem_name = "轨\"A\"\\B\nC\rD\tE\x01\x1f".to_owned();
    assert!(transition_render_state(&mut s, "owner-1", StemRenderState::Queued, 1200).is_ok());
    assert!(
        rotate_recipient_envelope(
            &mut s,
            "owner-1",
            "mixer-1",
            "key-mixer-v2",
            "0123456789abcdef0123456789abcdef",
            8000,
            1300
        )
        .is_ok()
    );

    let encoded = match encode_session_json(&s) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let decoded = match decode_session_json(&encoded) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(decoded, s);

    let mut recovered = decoded;
    assert!(
        transition_render_state(&mut recovered, "mixer-1", StemRenderState::Rendering, 1400)
            .is_ok()
    );
    assert_eq!(recovered.audit_log.len(), 3);
    assert_eq!(recovered.audit_log[2].sequence, 3);

    let unicode_escaped = encoded.replacen("proj-cloudstem-w1", "\\u0070roj-cloudstem-w1", 1);
    let unicode_decoded = match decode_session_json(&unicode_escaped) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(unicode_decoded.project_id, "proj-cloudstem-w1");

    for bad_json in [
        "[]",
        "\"hello\"",
        "123",
        "true",
        "{",
        "{\"schema_version\":1,\"schema_version\":1}",
    ] {
        assert!(matches!(
            decode_session_json(bad_json),
            Err(CloudStemSessionError::CodecError(_))
        ));
    }

    let trailing = format!("{encoded} true");
    assert!(matches!(
        decode_session_json(&trailing),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let bad_escape = encoded.replacen("proj-cloudstem-w1", "proj\\x20test", 1);
    assert!(matches!(
        decode_session_json(&bad_escape),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let bad_hex4 = encoded.replacen("proj-cloudstem-w1", "\\u12zz", 1);
    assert!(matches!(
        decode_session_json(&bad_hex4),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let bad_cipher = encoded.replacen("aes_256_gcm_envelope_v1", "bogus_cipher", 1);
    assert!(matches!(
        decode_session_json(&bad_cipher),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let bad_state = encoded.replacen("\"state\":\"queued\"", "\"state\":\"unknown\"", 1);
    assert!(matches!(
        decode_session_json(&bad_state),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let bad_role = encoded.replacen("\"role\":\"owner\"", "\"role\":\"admin\"", 1);
    assert!(matches!(
        decode_session_json(&bad_role),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let u32_overflow = encoded.replacen(
        "\"sample_rate_hz\":48000",
        "\"sample_rate_hz\":5000000000",
        1,
    );
    assert!(matches!(
        decode_session_json(&u32_overflow),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let u16_overflow = encoded.replacen("\"channel_count\":2", "\"channel_count\":70000", 1);
    assert!(matches!(
        decode_session_json(&u16_overflow),
        Err(CloudStemSessionError::CodecError(_))
    ));

    let mut invalid_session = baseline_session();
    invalid_session.sample_rate_hz = 0;
    assert_eq!(
        encode_session_json(&invalid_session),
        Err(CloudStemSessionError::InvalidSampleRate(0))
    );
}

#[test]
fn integrity_tag_determinism_and_tamper_sensitivity() {
    let base = baseline_session();
    let tag_base = compute_session_integrity_tag_hex(&base);
    assert!(is_valid_lowercase_hex(&tag_base, 16));
    assert_eq!(tag_base.len(), 16);
    assert_eq!(compute_session_integrity_tag_hex(&base), tag_base);

    let mut mutated_name = base.clone();
    mutated_name.stem_name = "主唱干声-修改".to_owned();
    assert_ne!(compute_session_integrity_tag_hex(&mutated_name), tag_base);

    let mut mutated_cipher = base.clone();
    mutated_cipher.cipher_suite = StemCipherSuite::Aes256GcmEnvelopeV1;
    assert_ne!(compute_session_integrity_tag_hex(&mutated_cipher), tag_base);

    let mut mutated_state = base.clone();
    mutated_state.state = StemRenderState::Queued;
    assert_ne!(compute_session_integrity_tag_hex(&mutated_state), tag_base);

    let mut mutated_chunk = base.clone();
    mutated_chunk.chunks[0].expected_crc32c ^= 1;
    assert_ne!(compute_session_integrity_tag_hex(&mutated_chunk), tag_base);

    let mut mutated_recipient = base.clone();
    if let Some(env) = mutated_recipient.recipients.get_mut("owner-1") {
        env.allow_export_review_bundle = false;
    }
    assert_ne!(
        compute_session_integrity_tag_hex(&mutated_recipient),
        tag_base
    );

    let summary = match summarize_session(&base) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(summary.session_id, "sess-suite-001");
    assert_eq!(summary.recipient_count, 5);
    assert_eq!(summary.chunk_count, 2);
    assert_eq!(summary.total_bytes, 6144);
    assert_eq!(summary.total_frames, 1536);
    assert_eq!(summary.state_label_zh, "草稿");
    assert_eq!(summary.integrity_tag_hex, tag_base);

    let sample_err = CloudStemSessionError::SessionRevoked.to_string();
    assert!(sample_err.contains("吊销"));
}
