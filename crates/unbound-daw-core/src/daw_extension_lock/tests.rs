use super::{
    CAP_ALLOWED_MASK, CAP_AUDIO_SIDECHAIN_IN, CAP_AUDIO_STEREO_IN_OUT,
    CAP_DETERMINISTIC_PRESET_STATE, CAP_MIDI_EVENT_IN, CAP_MIDI_EVENT_OUT, CAP_OFFLINE_RENDER_ONLY,
    CAP_TEMPO_SYNC_READ, DUAL_TIMEBASE_PPQ, EXTENSION_LOCK_SCHEMA_VERSION,
    EXTRA_KEY_EXTENSION_LOCK, ExtensionLockEntry, ExtensionLockError, ExtensionLockManifest,
    LockAbiVersion, LockEntryDiffKind, MAX_EXTENSION_LOCK_ENTRIES, build_deduped_lock_manifest,
    check_abi_compatible, compute_extension_lock_merkle, decode_extension_lock_json,
    diff_extension_locks, encode_extension_lock_json, encode_hex_lower, is_valid_extension_id,
    is_valid_semver, is_valid_sha256_hex, read_extension_lock_extra_field, sha256_bytes,
    validate_capability_bits, validate_extension_lock, write_extension_lock_extra_field,
};
use std::collections::BTreeMap;

fn sample_digest(byte: u8) -> String {
    encode_hex_lower(&[byte; 32])
}

fn sample_host_abi() -> LockAbiVersion {
    LockAbiVersion::new(1, 3, 0)
}

fn sample_entry(extension_id: &str, seed: u8) -> ExtensionLockEntry {
    ExtensionLockEntry {
        extension_id: extension_id.to_string(),
        version: "1.2.3".to_string(),
        abi_version: LockAbiVersion::new(1, 2, 0),
        capability_bits: CAP_AUDIO_STEREO_IN_OUT
            | CAP_TEMPO_SYNC_READ
            | CAP_DETERMINISTIC_PRESET_STATE,
        payload_sha256_hex: sample_digest(seed),
        key_id: "key.studio.2027".to_string(),
        preset_sha256_hex: sample_digest(seed.wrapping_add(1)),
        timebase_ppq: DUAL_TIMEBASE_PPQ,
        optional: false,
    }
}

fn sample_manifest() -> ExtensionLockManifest {
    let mut entries = BTreeMap::new();
    entries.insert(
        "unbound.eq.parametric".to_string(),
        sample_entry("unbound.eq.parametric", 0x11),
    );
    entries.insert(
        "unbound.comp.bus".to_string(),
        sample_entry("unbound.comp.bus", 0x22),
    );
    ExtensionLockManifest {
        schema_version: EXTENSION_LOCK_SCHEMA_VERSION,
        timebase_ppq: DUAL_TIMEBASE_PPQ,
        host_abi_version: sample_host_abi(),
        entries,
    }
}

#[test]
fn sha256_matches_nist_vectors() {
    assert_eq!(
        encode_hex_lower(&sha256_bytes(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        encode_hex_lower(&sha256_bytes(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn empty_manifest_valid_and_merkle_deterministic() -> Result<(), ExtensionLockError> {
    let manifest = ExtensionLockManifest {
        schema_version: EXTENSION_LOCK_SCHEMA_VERSION,
        timebase_ppq: DUAL_TIMEBASE_PPQ,
        host_abi_version: sample_host_abi(),
        entries: BTreeMap::new(),
    };
    assert_eq!(validate_extension_lock(&manifest), Ok(()));
    let root1 = compute_extension_lock_merkle(&manifest)?;
    let root2 = compute_extension_lock_merkle(&manifest)?;
    assert_eq!(root1, root2);
    assert!(is_valid_sha256_hex(&root1));
    Ok(())
}

#[test]
fn max_256_entries_accepted_and_257_rejected() -> Result<(), ExtensionLockError> {
    let mut entries = Vec::with_capacity(MAX_EXTENSION_LOCK_ENTRIES);
    for idx in 0..MAX_EXTENSION_LOCK_ENTRIES {
        entries.push(sample_entry(&format!("unbound.ext.{idx:03}"), idx as u8));
    }
    let manifest = build_deduped_lock_manifest(sample_host_abi(), entries.clone())?;
    assert_eq!(manifest.entries.len(), MAX_EXTENSION_LOCK_ENTRIES);
    let root = compute_extension_lock_merkle(&manifest)?;
    assert!(is_valid_sha256_hex(&root));

    entries.push(sample_entry("unbound.ext.overflow", 0xfe));
    assert_eq!(
        build_deduped_lock_manifest(sample_host_abi(), entries),
        Err(ExtensionLockError::TooManyEntries {
            count: MAX_EXTENSION_LOCK_ENTRIES + 1,
            limit: MAX_EXTENSION_LOCK_ENTRIES,
        })
    );
    Ok(())
}

#[test]
fn duplicate_id_dedup_and_sorting_deterministic() -> Result<(), ExtensionLockError> {
    let a = sample_entry("unbound.z.reverb", 0x10);
    let b = sample_entry("unbound.a.eq", 0x20);
    let m1 = build_deduped_lock_manifest(sample_host_abi(), vec![a.clone(), b.clone(), a.clone()])?;
    let m2 = build_deduped_lock_manifest(sample_host_abi(), vec![b, a])?;

    let keys: Vec<&String> = m1.entries.keys().collect();
    assert_eq!(keys, vec!["unbound.a.eq", "unbound.z.reverb"]);
    assert_eq!(
        encode_extension_lock_json(&m1)?,
        encode_extension_lock_json(&m2)?
    );
    assert_eq!(
        compute_extension_lock_merkle(&m1)?,
        compute_extension_lock_merkle(&m2)?
    );

    let mut conflicting = sample_entry("unbound.z.reverb", 0x10);
    conflicting.version = "1.2.4".to_string();
    assert_eq!(
        build_deduped_lock_manifest(
            sample_host_abi(),
            vec![sample_entry("unbound.z.reverb", 0x10), conflicting],
        ),
        Err(ExtensionLockError::DuplicateExtensionId {
            extension_id: "unbound.z.reverb".to_string(),
        })
    );
    Ok(())
}

#[test]
fn abi_compatibility_and_mismatch_rejected() {
    let host = LockAbiVersion::new(2, 3, 1);
    assert!(check_abi_compatible(host, LockAbiVersion::new(2, 3, 9)));
    assert!(check_abi_compatible(host, LockAbiVersion::new(2, 0, 0)));
    assert!(!check_abi_compatible(host, LockAbiVersion::new(2, 4, 0)));
    assert!(!check_abi_compatible(host, LockAbiVersion::new(1, 3, 0)));

    let mut manifest = sample_manifest();
    if let Some(entry) = manifest.entries.get_mut("unbound.eq.parametric") {
        entry.abi_version = LockAbiVersion::new(2, 0, 0);
    }
    assert_eq!(
        validate_extension_lock(&manifest),
        Err(ExtensionLockError::IncompatibleAbi {
            extension_id: "unbound.eq.parametric".to_string(),
            host_major: 1,
            host_minor: 3,
            ext_major: 2,
            ext_minor: 0,
        })
    );
}

#[test]
fn capability_bitmask_boundaries_and_forbidden_bits_rejected() {
    let all_allowed = CAP_AUDIO_STEREO_IN_OUT
        | CAP_AUDIO_SIDECHAIN_IN
        | CAP_MIDI_EVENT_IN
        | CAP_MIDI_EVENT_OUT
        | CAP_TEMPO_SYNC_READ
        | CAP_DETERMINISTIC_PRESET_STATE
        | CAP_OFFLINE_RENDER_ONLY;
    assert_eq!(all_allowed, CAP_ALLOWED_MASK);
    assert_eq!(validate_capability_bits("unbound.ok", all_allowed), Ok(()));

    let forbidden = CAP_AUDIO_STEREO_IN_OUT | (1 << 7);
    assert_eq!(
        validate_capability_bits("unbound.bad", forbidden),
        Err(ExtensionLockError::CapabilityBitsOutOfRange {
            extension_id: "unbound.bad".to_string(),
            bits: forbidden,
            allowed: CAP_ALLOWED_MASK,
        })
    );

    assert_eq!(
        validate_capability_bits("unbound.no_io", CAP_TEMPO_SYNC_READ),
        Err(ExtensionLockError::MissingIoCapability {
            extension_id: "unbound.no_io".to_string(),
        })
    );
}

#[test]
fn timebase_ppq_binding_enforced() {
    let mut manifest = sample_manifest();
    manifest.timebase_ppq = 480;
    assert_eq!(
        validate_extension_lock(&manifest),
        Err(ExtensionLockError::UnsupportedTimebasePpq { found: 480 })
    );

    let mut manifest_entry = sample_manifest();
    if let Some(entry) = manifest_entry.entries.get_mut("unbound.comp.bus") {
        entry.timebase_ppq = 480;
    }
    assert_eq!(
        validate_extension_lock(&manifest_entry),
        Err(ExtensionLockError::UnsupportedTimebasePpq { found: 480 })
    );
}

#[test]
fn invalid_id_semver_and_digest_rejected() {
    assert!(is_valid_extension_id("unbound.eq.v1"));
    assert!(!is_valid_extension_id(""));
    assert!(!is_valid_extension_id(".bad"));
    assert!(!is_valid_extension_id("a..b"));

    assert!(is_valid_semver("1.0.0"));
    assert!(is_valid_semver("2.1.3-rc.1"));
    assert!(!is_valid_semver("01.0.0"));
    assert!(!is_valid_semver("1.0"));
    assert!(!is_valid_semver("1.0.0-"));

    let mut manifest = sample_manifest();
    if let Some(entry) = manifest.entries.get_mut("unbound.comp.bus") {
        entry.payload_sha256_hex = "ABCD".to_string();
    }
    assert_eq!(
        validate_extension_lock(&manifest),
        Err(ExtensionLockError::InvalidDigestHex {
            extension_id: "unbound.comp.bus".to_string(),
            field: "载荷摘要",
        })
    );
}

#[test]
fn extra_fields_roundtrip_and_canonical_json() -> Result<(), ExtensionLockError> {
    assert_eq!(EXTRA_KEY_EXTENSION_LOCK, "daw_extension_lock_v1");
    let manifest = sample_manifest();
    let mut extra_fields = BTreeMap::new();
    write_extension_lock_extra_field(&mut extra_fields, &manifest)?;
    let restored = read_extension_lock_extra_field(&extra_fields)?;
    assert_eq!(manifest, restored);

    let json_a = encode_extension_lock_json(&manifest)?;
    let json_b = encode_extension_lock_json(&restored)?;
    assert_eq!(json_a, json_b);

    let missing: BTreeMap<String, String> = BTreeMap::new();
    assert_eq!(
        read_extension_lock_extra_field(&missing),
        Err(ExtensionLockError::MissingExtraField {
            key: EXTRA_KEY_EXTENSION_LOCK,
        })
    );
    Ok(())
}

#[test]
fn decode_rejects_malformed_duplicate_key_and_trailing_data() -> Result<(), ExtensionLockError> {
    assert!(matches!(
        decode_extension_lock_json("{bad"),
        Err(ExtensionLockError::CodecError { .. })
    ));

    let valid = encode_extension_lock_json(&sample_manifest())?;
    let trailing = format!("{valid} 123");
    assert!(matches!(
        decode_extension_lock_json(&trailing),
        Err(ExtensionLockError::CodecError { .. })
    ));

    let dup_key = r#"{"entries":{},"entries":{},"host_abi_version":{"major":1,"minor":0,"patch":0},"schema_version":1,"timebase_ppq":960}"#;
    assert!(matches!(
        decode_extension_lock_json(dup_key),
        Err(ExtensionLockError::CodecError { .. })
    ));

    let bad_schema = r#"{"entries":{},"host_abi_version":{"major":1,"minor":0,"patch":0},"schema_version":9,"timebase_ppq":960}"#;
    assert_eq!(
        decode_extension_lock_json(bad_schema),
        Err(ExtensionLockError::UnsupportedSchema { found: 9 })
    );
    Ok(())
}

#[test]
fn diff_reports_added_removed_and_changed_fields() -> Result<(), ExtensionLockError> {
    let base = sample_manifest();
    let mut target = sample_manifest();
    target.entries.remove("unbound.comp.bus");
    target.entries.insert(
        "unbound.limiter.master".to_string(),
        sample_entry("unbound.limiter.master", 0x55),
    );
    if let Some(entry) = target.entries.get_mut("unbound.eq.parametric") {
        entry.version = "1.3.0".to_string();
        entry.payload_sha256_hex = sample_digest(0x99);
        entry.optional = true;
    }

    let diff = diff_extension_locks(&base, &target)?;
    assert!(!diff.is_empty());
    assert_eq!(
        diff.entries.get("unbound.comp.bus"),
        Some(&LockEntryDiffKind::Removed)
    );
    assert_eq!(
        diff.entries.get("unbound.limiter.master"),
        Some(&LockEntryDiffKind::Added)
    );
    assert_eq!(
        diff.entries.get("unbound.eq.parametric"),
        Some(&LockEntryDiffKind::Changed {
            version_changed: true,
            abi_changed: false,
            capability_changed: false,
            payload_digest_changed: true,
            key_id_changed: false,
            preset_digest_changed: false,
            optional_changed: true,
        })
    );
    assert!(diff_extension_locks(&base, &base)?.is_empty());
    Ok(())
}

#[test]
fn merkle_sensitive_to_entry_mutation() -> Result<(), ExtensionLockError> {
    let base = sample_manifest();
    let root_base = compute_extension_lock_merkle(&base)?;
    let mut changed = sample_manifest();
    if let Some(entry) = changed.entries.get_mut("unbound.eq.parametric") {
        entry.preset_sha256_hex = sample_digest(0xaa);
    }
    let root_changed = compute_extension_lock_merkle(&changed)?;
    assert_ne!(root_base, root_changed);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        ExtensionLockError::UnsupportedSchema { found: 2 },
        ExtensionLockError::UnsupportedTimebasePpq { found: 480 },
        ExtensionLockError::InvalidExtensionId {
            extension_id: "bad".to_string(),
        },
        ExtensionLockError::InvalidVersion {
            extension_id: "ext".to_string(),
            version: "bad".to_string(),
        },
        ExtensionLockError::InvalidKeyId {
            extension_id: "ext".to_string(),
            key_id: "bad".to_string(),
        },
        ExtensionLockError::MapKeyMismatch {
            map_key: "a".to_string(),
            entry_id: "b".to_string(),
        },
        ExtensionLockError::DuplicateExtensionId {
            extension_id: "dup".to_string(),
        },
        ExtensionLockError::TooManyEntries {
            count: 257,
            limit: 256,
        },
        ExtensionLockError::CapabilityBitsOutOfRange {
            extension_id: "ext".to_string(),
            bits: 0x80,
            allowed: 0x7f,
        },
        ExtensionLockError::MissingIoCapability {
            extension_id: "ext".to_string(),
        },
        ExtensionLockError::InvalidDigestHex {
            extension_id: "ext".to_string(),
            field: "载荷摘要",
        },
        ExtensionLockError::IncompatibleAbi {
            extension_id: "ext".to_string(),
            host_major: 1,
            host_minor: 0,
            ext_major: 2,
            ext_minor: 0,
        },
        ExtensionLockError::MissingExtraField {
            key: EXTRA_KEY_EXTENSION_LOCK,
        },
        ExtensionLockError::CodecError {
            message: "格式非法".to_string(),
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn redline_source_scan_passes() {
    let files = [include_str!("mod.rs"), include_str!("tests.rs")];
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let banned = [
        slash_slash,
        slash_star,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        [".un", "wrap("].concat(),
        [".ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["unreach", "able!"].concat(),
    ];
    for content in files {
        for needle in &banned {
            assert!(!content.contains(needle), "检测到违禁片段：{needle}");
        }
    }
}
