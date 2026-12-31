use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::{
    DIST_ARCHIVE_FORMAT_VERSION, DIST_ARCHIVE_MAGIC, DOMAIN_ARCHIVE_V1, DistError, DistLimits,
    DistProjectPayload, DistSealOptions, EXTRA_KEY_ARCHIVE_DIST, KdfProfile, UnpackJournal,
    UnpackState, compute_payload_merkle_root, inspect_distribution_header,
    open_project_distribution, seal_project_distribution, unpack_distribution_atomic,
    validate_dist_rel_path, validate_svg_asset,
};

fn test_limits() -> DistLimits {
    DistLimits {
        min_kdf_iterations: 4,
        ..DistLimits::default()
    }
}

fn sample_payload() -> DistProjectPayload {
    let mut assets = BTreeMap::new();
    assets.insert(
        "assets/audio/kick.wav".to_string(),
        b"RIFF\x24\x00\x00\x00WAVEfmt ".to_vec(),
    );
    assets.insert(
        "assets/midi/chords.mid".to_string(),
        b"MThd\x00\x00\x00\x06\x00\x01".to_vec(),
    );
    assets.insert(
        "assets/icons/cover.svg".to_string(),
        b"<svg xmlns=\"urn:local\" width=\"16\" height=\"16\"></svg>".to_vec(),
    );
    DistProjectPayload {
        project_json:
            b"{\"name\":\"\xe6\xb5\x8b\xe8\xaf\x95\xe5\xb7\xa5\xe7\xa8\x8b\",\"ppq\":960}".to_vec(),
        bundle_manifest_json: b"{\"schema\":2,\"files\":3}".to_vec(),
        extension_lock_json: b"{\"extensions\":[]}".to_vec(),
        assets,
    }
}

fn sample_options(passphrase: &str) -> DistSealOptions {
    DistSealOptions {
        archive_id: "pkg-2027-001".to_string(),
        passphrase: passphrase.to_string(),
        kdf_iterations: 8,
        salt: [0x5au8; 32],
        nonce: [0xa5u8; 12],
        signer_key_id: "key-studio-01".to_string(),
        signature_hex: "ab".repeat(64),
        created_at_unix_s: 1_798_748_800,
        limits: test_limits(),
    }
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("udawpkg_{tag}_{}_{nanos}", std::process::id()))
}

fn cleanup_path(path: &PathBuf) {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() || meta.is_file() {
            let _ = fs::remove_file(path);
        } else {
            let _ = fs::remove_dir_all(path);
        }
    }
}

#[test]
fn round_trip_seal_inspect_and_open() -> Result<(), String> {
    let payload = sample_payload();
    let passphrase = "CorrectHorseBatteryStaple-中文口令-99";
    let options = sample_options(passphrase);

    let archive = seal_project_distribution(&payload, &options).map_err(|e| e.to_string())?;
    let header =
        inspect_distribution_header(&archive, &options.limits).map_err(|e| e.to_string())?;
    assert_eq!(header.magic, DIST_ARCHIVE_MAGIC);
    assert_eq!(header.format_version, DIST_ARCHIVE_FORMAT_VERSION);
    assert_eq!(header.archive_id, "pkg-2027-001");
    assert_eq!(header.signer_key_id, "key-studio-01");
    assert_eq!(header.signature_hex.len(), 128);
    assert_eq!(header.payload_merkle_root_hex.len(), 64);
    assert_eq!(header.ext_lock_sha256_hex.len(), 64);
    assert_eq!(header.entry_count, 6);
    assert_eq!(EXTRA_KEY_ARCHIVE_DIST, "daw_archive_dist_v1");
    assert_eq!(DOMAIN_ARCHIVE_V1, b"UBDAW-ARC-SIGN-V1\0");

    match &header.kdf_profile {
        KdfProfile::Pbkdf2HmacSha256 { iterations, salt } => {
            assert_eq!(*iterations, 8);
            assert_eq!(*salt, [0x5au8; 32]);
        }
    }

    let (opened_header, opened_payload) =
        open_project_distribution(&archive, passphrase, &options.limits)
            .map_err(|e| e.to_string())?;
    assert_eq!(opened_header, header);
    assert_eq!(opened_payload, payload);

    let signing_msg = header.signing_message();
    assert!(signing_msg.starts_with(DOMAIN_ARCHIVE_V1));
    assert_eq!(header.header_sha256_hex().len(), 64);
    Ok(())
}

#[test]
fn wrong_passphrase_rejected() -> Result<(), String> {
    let payload = sample_payload();
    let options = sample_options("real-passphrase-123");
    let archive = seal_project_distribution(&payload, &options).map_err(|e| e.to_string())?;

    let err = open_project_distribution(&archive, "wrong-passphrase-456", &options.limits)
        .err()
        .ok_or_else(|| "预期错误口令被拒绝".to_string())?;
    assert_eq!(err, DistError::AuthenticationFailed);
    Ok(())
}

#[test]
fn header_aad_tamper_rejected() -> Result<(), String> {
    let payload = sample_payload();
    let options = sample_options("tamper-guard-pass");
    let archive = seal_project_distribution(&payload, &options).map_err(|e| e.to_string())?;

    let mut tampered = archive.clone();
    let idx = 8 + 2 + 4 + 1;
    tampered[idx] ^= 0x01;

    let err = open_project_distribution(&tampered, "tamper-guard-pass", &options.limits)
        .err()
        .ok_or_else(|| "预期认证头篡改被拒绝".to_string())?;
    assert_eq!(err, DistError::AuthenticationFailed);

    let mut ct_tampered = archive;
    let last = ct_tampered.len() - 1;
    ct_tampered[last] ^= 0x80;
    let err_ct = open_project_distribution(&ct_tampered, "tamper-guard-pass", &options.limits)
        .err()
        .ok_or_else(|| "预期密文篡改被拒绝".to_string())?;
    assert_eq!(err_ct, DistError::AuthenticationFailed);
    Ok(())
}

#[test]
fn structural_and_trailing_byte_errors() -> Result<(), String> {
    let payload = sample_payload();
    let options = sample_options("struct-pass");
    let archive = seal_project_distribution(&payload, &options).map_err(|e| e.to_string())?;

    let mut bad_magic = archive.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        inspect_distribution_header(&bad_magic, &options.limits),
        Err(DistError::InvalidMagic)
    );

    let mut bad_ver = archive.clone();
    bad_ver[8] = 0x00;
    bad_ver[9] = 0x02;
    assert_eq!(
        inspect_distribution_header(&bad_ver, &options.limits),
        Err(DistError::UnsupportedFormatVersion(2))
    );

    let truncated = &archive[..archive.len() - 1];
    assert_eq!(
        inspect_distribution_header(truncated, &options.limits),
        Err(DistError::TruncatedArchive)
    );

    let mut trailing = archive;
    trailing.push(0x42);
    assert_eq!(
        inspect_distribution_header(&trailing, &options.limits),
        Err(DistError::TrailingBytes)
    );

    assert_eq!(
        seal_project_distribution(&payload, &sample_options("")),
        Err(DistError::EmptyPassphrase)
    );

    let mut bad_sig = sample_options("sig-pass");
    bad_sig.signature_hex = "not-hex".to_string();
    assert_eq!(
        seal_project_distribution(&payload, &bad_sig),
        Err(DistError::InvalidSignatureHex)
    );

    let mut bad_iter = sample_options("iter-pass");
    bad_iter.kdf_iterations = 1;
    assert_eq!(
        seal_project_distribution(&payload, &bad_iter),
        Err(DistError::InvalidKdfIterations(1))
    );
    Ok(())
}

#[test]
fn path_traversal_and_reserved_names_blocked() {
    let limits = test_limits();
    let bad_paths = [
        "",
        "../secret.json",
        "assets/../../evil.wav",
        "assets\\audio.wav",
        "/assets/audio.wav",
        "assets/audio/",
        "assets/a:b.wav",
        "assets/CON.wav",
        "assets/nul.json",
        "assets/COM1.preset",
        "assets/lpt9.mid",
        "assets/bad.exe",
        &["assets", "/", "/", "double.wav"].concat(),
        "assets/./dot.wav",
        "assets/trail./file.wav",
        "assets/trail /file.wav",
    ];
    for path in bad_paths {
        assert!(
            matches!(
                validate_dist_rel_path(path, &limits),
                Err(DistError::UnsafePath { .. })
            ),
            "应拒绝不安全路径: {path}"
        );
    }

    assert!(validate_dist_rel_path("project.json", &limits).is_ok());
    assert!(validate_dist_rel_path("assets/audio/loop.flac", &limits).is_ok());
    assert!(validate_dist_rel_path("assets/midi/lead.midi", &limits).is_ok());
    assert!(validate_dist_rel_path("assets/presets/warm.preset", &limits).is_ok());
}

#[test]
fn svg_active_content_rejected() {
    let safe_svg = b"<svg width=\"10\" height=\"10\"><rect width=\"10\" height=\"10\"/></svg>";
    assert!(validate_svg_asset("assets/ok.svg", safe_svg).is_ok());

    let bad_svgs: &[&[u8]] = &[
        b"<div>not svg</div>",
        b"<svg><script>alert(1)</script></svg>",
        b"<svg onload=\"x()\"></svg>",
        b"<svg onerror=\"x()\"></svg>",
        b"<svg><a href=\"javascript:void(0)\"></a></svg>",
        b"<svg><image xlink:href=\"a.png\"/></svg>",
        &[
            b"<svg><image href=\"https:".as_slice(),
            b"/",
            b"/evil.local/a.png\"/></svg>",
        ]
        .concat(),
        b"<svg><foreignObject></foreignObject></svg>",
    ];
    for svg in bad_svgs {
        assert!(matches!(
            validate_svg_asset("assets/bad.svg", svg),
            Err(DistError::UnsafeSvgAsset { .. })
        ));
    }
}

#[test]
fn no_plaintext_passphrase_or_key_residue() -> Result<(), String> {
    let secret = "UltraSecretPassphrase-不会明文出现-7788";
    let payload = sample_payload();
    let options = sample_options(secret);
    let archive = seal_project_distribution(&payload, &options).map_err(|e| e.to_string())?;
    let header =
        inspect_distribution_header(&archive, &options.limits).map_err(|e| e.to_string())?;

    let needle = secret.as_bytes();
    assert!(!archive.windows(needle.len()).any(|w| w == needle));

    let extra_json = header.to_extra_field_json();
    assert!(!extra_json.contains(secret));
    assert!(extra_json.contains("pkg-2027-001"));
    assert!(extra_json.contains("pbkdf2-hmac-sha256"));
    Ok(())
}

#[test]
fn atomic_unpack_commit_and_rollback_preserve_target() -> Result<(), String> {
    let payload = sample_payload();
    let options = sample_options("atomic-pass-987");
    let archive = seal_project_distribution(&payload, &options).map_err(|e| e.to_string())?;

    let root = unique_temp_dir("atomic");
    let staging = root.join("staging");
    let target = root.join("target");
    cleanup_path(&root);
    fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    fs::write(target.join("keep.txt"), b"original-data").map_err(|e| e.to_string())?;

    let fail_res =
        unpack_distribution_atomic(&archive, "bad-pass", &options.limits, &staging, &target);
    assert!(matches!(fail_res, Err(DistError::AuthenticationFailed)));
    assert!(!staging.exists());
    let preserved = fs::read(target.join("keep.txt")).map_err(|e| e.to_string())?;
    assert_eq!(preserved, b"original-data");

    let outcome = unpack_distribution_atomic(
        &archive,
        "atomic-pass-987",
        &options.limits,
        &staging,
        &target,
    )
    .map_err(|e| e.to_string())?;
    assert!(!staging.exists());
    assert_eq!(outcome.journal.state(), &UnpackState::Committed);
    assert_eq!(outcome.written_files.len(), 6);
    assert_eq!(
        fs::read(target.join("project.json")).map_err(|e| e.to_string())?,
        payload.project_json
    );
    assert_eq!(
        fs::read(target.join("assets/audio/kick.wav")).map_err(|e| e.to_string())?,
        payload
            .assets
            .get("assets/audio/kick.wav")
            .cloned()
            .unwrap_or_default()
    );

    cleanup_path(&root);
    Ok(())
}

#[test]
fn rollback_state_machine_enforces_order() -> Result<(), String> {
    let mut journal = UnpackJournal::new();
    assert_eq!(journal.state(), &UnpackState::Idle);
    assert!(matches!(
        journal.transition(UnpackState::Committed),
        Err(DistError::InvalidStateTransition { .. })
    ));

    journal
        .transition(UnpackState::HeaderVerified)
        .map_err(|e| e.to_string())?;
    journal
        .transition(UnpackState::DecryptedVerified)
        .map_err(|e| e.to_string())?;
    journal
        .transition(UnpackState::Staging)
        .map_err(|e| e.to_string())?;
    journal
        .transition(UnpackState::Swapping)
        .map_err(|e| e.to_string())?;
    journal
        .transition(UnpackState::Committed)
        .map_err(|e| e.to_string())?;

    journal.rollback("已提交状态不应被回滚");
    assert_eq!(journal.state(), &UnpackState::Committed);
    assert_eq!(journal.history().len(), 6);

    let mut failed = UnpackJournal::new();
    failed
        .transition(UnpackState::HeaderVerified)
        .map_err(|e| e.to_string())?;
    failed.rollback("校验失败");
    assert!(matches!(failed.state(), UnpackState::RolledBack { .. }));
    assert!(matches!(
        failed.transition(UnpackState::Staging),
        Err(DistError::InvalidStateTransition { .. })
    ));
    Ok(())
}

#[test]
fn merkle_root_deterministic() {
    let a = [
        ("assets/a.wav", b"111".as_slice()),
        ("assets/b.wav", b"222".as_slice()),
    ];
    let b = [
        ("assets/a.wav", b"111".as_slice()),
        ("assets/b.wav", b"223".as_slice()),
    ];
    assert_eq!(
        compute_payload_merkle_root(&a),
        compute_payload_merkle_root(&a)
    );
    assert_ne!(
        compute_payload_merkle_root(&a),
        compute_payload_merkle_root(&b)
    );
}

#[test]
fn error_messages_use_simplified_chinese() {
    let samples = [
        DistError::EmptyPassphrase,
        DistError::InvalidMagic,
        DistError::UnsupportedFormatVersion(9),
        DistError::TruncatedArchive,
        DistError::TrailingBytes,
        DistError::InvalidSignatureHex,
        DistError::AuthenticationFailed,
        DistError::MerkleMismatch,
        DistError::ExtensionLockDigestMismatch,
        DistError::LimitExceeded("测试项"),
        DistError::MalformedPayload("测试损坏"),
        DistError::MissingRequiredEntry("project.json"),
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(
            msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "错误文案应为简体中文: {msg}"
        );
    }
}

#[test]
fn static_redline_guard() -> Result<(), String> {
    let mod_src = include_str!("mod.rs");
    let tests_src = include_str!("tests.rs");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let forbidden_tokens = [
        slash_slash,
        slash_star,
        star_slash,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        [".un", "wrap("].concat(),
        [".ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["to", "do!("].concat(),
        ["unimple", "mented!("].concat(),
        ["unreach", "able!("].concat(),
    ];

    for (name, content) in [("mod.rs", mod_src), ("tests.rs", tests_src)] {
        for token in &forbidden_tokens {
            if content.contains(token.as_str()) {
                return Err(format!("{name} 命中禁用片段"));
            }
        }
    }
    Ok(())
}
