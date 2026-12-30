use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::content_pack::{
    ContentPackError, PackAssetInput, PackAssetKind, PackCategory, PackMetadataDraft,
    PackPayloadEncoding, PackUnpackLimits, PackVersion, SignatureTrustLevel, TrustedKeyEntry,
    TrustedKeyring, build_signed_pack, ed25519_public_key_from_seed, ed25519_sign, ed25519_verify,
    parse_and_verify_pack, rle_decode_bounded, rle_encode, unpack_verified_pack_to_dir,
    validate_pack_rel_path, validate_svg_asset,
};

fn decode_hex(hex: &str) -> Vec<u8> {
    let bytes = hex.as_bytes();
    assert_eq!(bytes.len() % 2, 0);
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.as_chunks::<2>().0 {
        let s = std::str::from_utf8(chunk).unwrap();
        out.push(u8::from_str_radix(s, 16).unwrap());
    }
    out
}

fn decode_hex_32(hex: &str) -> [u8; 32] {
    let v = decode_hex(hex);
    let mut out = [0_u8; 32];
    out.copy_from_slice(&v);
    out
}

fn decode_hex_64(hex: &str) -> [u8; 64] {
    let v = decode_hex(hex);
    let mut out = [0_u8; 64];
    out.copy_from_slice(&v);
    out
}

fn sample_draft() -> PackMetadataDraft {
    let mut tags = BTreeSet::new();
    tags.insert("合成器".to_string());
    tags.insert("白盒音色".to_string());
    PackMetadataDraft {
        pack_id: "unbound.official.analog_starter".to_string(),
        semver: PackVersion::new(1, 2, 0),
        display_name_zh: "模拟白盒音色扩展包".to_string(),
        publisher_zh: "无界官方音色工坊".to_string(),
        description_zh: "纯内置程序化合成器、效果链与鼓组参数集合".to_string(),
        category: PackCategory::MixedBundle,
        tags_zh: tags,
        min_daw_version: PackVersion::new(1, 0, 0),
        license_notice_zh: "纯内置引擎生成，零外部采样版权限制".to_string(),
    }
}

fn sample_whitebox_inputs() -> Vec<PackAssetInput> {
    vec![
        PackAssetInput {
            asset_id: "synth.warm_lead".to_string(),
            rel_path: "presets/synth/warm_lead.json".to_string(),
            kind: PackAssetKind::SynthPatch,
            encoding: PackPayloadEncoding::RawJson,
            payload: r#"{"schema_version":1,"kind":"synth_patch","name":"温暖主音","cutoff_hz":1420.0}"#.as_bytes().to_vec(),
        },
        PackAssetInput {
            asset_id: "fx.master_glue".to_string(),
            rel_path: "presets/fx/master_glue.json".to_string(),
            kind: PackAssetKind::FxChain,
            encoding: PackPayloadEncoding::RleBounded,
            payload: r#"{"schema_version":1,"kind":"mastering_chain","name":"母带粘合","ceiling_db":-1.0,"pad":"AAAAAAAAAAAAAAAAAAAA"}"#.as_bytes().to_vec(),
        },
        PackAssetInput {
            asset_id: "drum.electro_kit".to_string(),
            rel_path: "presets/drums/electro_kit.json".to_string(),
            kind: PackAssetKind::ProceduralDrumKit,
            encoding: PackPayloadEncoding::RawJson,
            payload: r#"{"schema_version":1,"kind":"drum_sampler_kit","name":"电子鼓组","kick_hz":54.0}"#.as_bytes().to_vec(),
        },
        PackAssetInput {
            asset_id: "tpl.synthwave".to_string(),
            rel_path: "templates/synthwave_118bpm.json".to_string(),
            kind: PackAssetKind::ProjectTemplate,
            encoding: PackPayloadEncoding::RawJson,
            payload: br#"{"schema_version":1,"bpm":118.0,"tracks":8}"#.to_vec(),
        },
        PackAssetInput {
            asset_id: "icon.pack".to_string(),
            rel_path: "icons/pack_badge.svg".to_string(),
            kind: PackAssetKind::PackIconSvg,
            encoding: PackPayloadEncoding::RawJson,
            payload: br#"<svg xmlns="urn:unbound:svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10"/></svg>"#.to_vec(),
        },
    ]
}

fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "unbound_daw_content_pack_{tag}_{}_{nanos}",
        std::process::id()
    ))
}

#[test]
fn rfc8032_ed25519_official_vectors_and_tamper_rejection() {
    let seed1 = decode_hex_32("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
    let pk1 = decode_hex_32("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    let sig1 = decode_hex_64(
        "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
         5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
    );
    assert_eq!(ed25519_public_key_from_seed(&seed1), pk1);
    assert_eq!(ed25519_sign(&seed1, b""), sig1);
    assert!(ed25519_verify(&pk1, b"", &sig1));

    let mut bad_sig1 = sig1;
    bad_sig1[0] ^= 0x01;
    assert!(!ed25519_verify(&pk1, b"", &bad_sig1));
    assert!(!ed25519_verify(&pk1, b"\x00", &sig1));

    let seed2 = decode_hex_32("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb");
    let pk2 = decode_hex_32("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
    let sig2 = decode_hex_64(
        "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
         085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
    );
    assert_eq!(ed25519_public_key_from_seed(&seed2), pk2);
    assert_eq!(ed25519_sign(&seed2, &[0x72]), sig2);
    assert!(ed25519_verify(&pk2, &[0x72], &sig2));
    assert!(!ed25519_verify(&pk2, &[0x73], &sig2));

    let seed3 = decode_hex_32("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7");
    let pk3 = decode_hex_32("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025");
    let sig3 = decode_hex_64(
        "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac\
         18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
    );
    assert_eq!(ed25519_public_key_from_seed(&seed3), pk3);
    assert_eq!(ed25519_sign(&seed3, &[0xaf, 0x82]), sig3);
    assert!(ed25519_verify(&pk3, &[0xaf, 0x82], &sig3));
}

#[test]
fn whitebox_pack_roundtrip_and_sandbox_unpack() {
    let seed = [0x42_u8; 32];
    let pk = ed25519_public_key_from_seed(&seed);
    let mut keyring = TrustedKeyring::new();
    keyring.insert(TrustedKeyEntry {
        key_id: "official-root-2026".to_string(),
        publisher_zh: "无界官方音色工坊".to_string(),
        public_key: pk,
        is_official: true,
    });

    let draft = sample_draft();
    let inputs = sample_whitebox_inputs();
    let limits = PackUnpackLimits::default();
    let archive = build_signed_pack(&draft, &inputs, "official-root-2026", &seed, &limits).unwrap();

    let verified = parse_and_verify_pack(&archive, &keyring, &limits).unwrap();
    assert_eq!(verified.trust_level, SignatureTrustLevel::OfficialVerified);
    assert_eq!(verified.manifest.pack_id, draft.pack_id);
    assert_eq!(verified.manifest.semver, draft.semver);
    assert_eq!(verified.assets.len(), inputs.len());
    for item in &inputs {
        assert_eq!(verified.assets.get(&item.rel_path), Some(&item.payload));
    }

    let root = unique_temp_dir("roundtrip");
    let staging = root.join("staging");
    let target = root.join("installed");
    let unpack =
        unpack_verified_pack_to_dir(&archive, &keyring, &limits, &staging, &target).unwrap();
    assert_eq!(unpack.written_files.len(), inputs.len());
    assert!(!staging.exists());
    for path in &unpack.written_files {
        assert!(path.exists());
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn adversarial_security_matrix_rejects_all_with_zero_residual() {
    let seed = [0x77_u8; 32];
    let pk = ed25519_public_key_from_seed(&seed);
    let mut keyring = TrustedKeyring::new();
    keyring.insert(TrustedKeyEntry {
        key_id: "official-root".to_string(),
        publisher_zh: "无界官方".to_string(),
        public_key: pk,
        is_official: true,
    });
    let limits = PackUnpackLimits::default();

    for bad_path in [
        "../escape.json",
        "presets/../../escape.json",
        "/etc/passwd.json",
        "C:/Windows/win.json",
        "presets\\back.json",
        "presets/CON.json",
        "presets/NUL.json",
        "presets/COM1.json",
        "a/b/c/d/too_deep.json",
        "presets/bad.exe",
        "presets/nul\0byte.json",
    ] {
        assert!(
            matches!(
                validate_pack_rel_path(bad_path, &limits),
                Err(ContentPackError::UnsafePath { .. })
            ),
            "expected unsafe path rejection for {bad_path}"
        );
    }

    assert!(matches!(
        validate_svg_asset("icon.svg", b"<svg><script>alert(1)</script></svg>"),
        Err(ContentPackError::UnsafeSvgAsset { .. })
    ));

    let valid = build_signed_pack(
        &sample_draft(),
        &sample_whitebox_inputs(),
        "official-root",
        &seed,
        &limits,
    )
    .unwrap();

    let root = unique_temp_dir("adversarial");
    let staging = root.join("staging");
    let target = root.join("target");

    let mut bad_magic = valid.clone();
    bad_magic[0] ^= 0xff;
    assert!(matches!(
        unpack_verified_pack_to_dir(&bad_magic, &keyring, &limits, &staging, &target),
        Err(ContentPackError::InvalidMagic)
    ));
    assert!(!staging.exists());

    let mut manifest_tampered = valid.clone();
    let manifest_byte_idx = 86 + "official-root".len() + 10;
    manifest_tampered[manifest_byte_idx] ^= 0x01;
    assert!(
        unpack_verified_pack_to_dir(&manifest_tampered, &keyring, &limits, &staging, &target)
            .is_err()
    );
    assert!(!staging.exists());

    let mut payload_tampered = valid.clone();
    let last_idx = payload_tampered.len() - 1;
    payload_tampered[last_idx] ^= 0x01;
    assert!(matches!(
        unpack_verified_pack_to_dir(&payload_tampered, &keyring, &limits, &staging, &target),
        Err(ContentPackError::EntryHashMismatch { .. })
            | Err(ContentPackError::InvalidCompressedPayload { .. })
    ));
    assert!(!staging.exists());

    let empty_keyring = TrustedKeyring::new();
    assert!(matches!(
        unpack_verified_pack_to_dir(&valid, &empty_keyring, &limits, &staging, &target),
        Err(ContentPackError::UntrustedKey(_))
    ));
    assert!(!staging.exists());

    let tiny_archive_limit = PackUnpackLimits {
        max_archive_bytes: 64,
        ..PackUnpackLimits::default()
    };
    assert!(matches!(
        parse_and_verify_pack(&valid, &keyring, &tiny_archive_limit),
        Err(ContentPackError::ArchiveTooLarge { .. })
    ));

    let tiny_total_limit = PackUnpackLimits {
        max_uncompressed_total_bytes: 32,
        ..PackUnpackLimits::default()
    };
    assert!(matches!(
        parse_and_verify_pack(&valid, &keyring, &tiny_total_limit),
        Err(ContentPackError::TotalUncompressedTooLarge { .. })
    ));

    let tiny_single_limit = PackUnpackLimits {
        max_single_entry_bytes: 16,
        ..PackUnpackLimits::default()
    };
    assert!(matches!(
        parse_and_verify_pack(&valid, &keyring, &tiny_single_limit),
        Err(ContentPackError::SingleEntryTooLarge { .. })
    ));

    let tiny_count_limit = PackUnpackLimits {
        max_entry_count: 2,
        ..PackUnpackLimits::default()
    };
    assert!(matches!(
        parse_and_verify_pack(&valid, &keyring, &tiny_count_limit),
        Err(ContentPackError::TooManyEntries { .. })
    ));

    let bomb_raw = vec![b'A'; 4096];
    let bomb_rle = rle_encode(&bomb_raw);
    assert!(matches!(
        rle_decode_bounded(&bomb_rle, bomb_raw.len(), 65536, 16, "bomb.json"),
        Err(ContentPackError::ExpansionRatioExceeded { .. })
    ));

    let dup_inputs = vec![
        PackAssetInput {
            asset_id: "a".to_string(),
            rel_path: "presets/Lead.json".to_string(),
            kind: PackAssetKind::SynthPatch,
            encoding: PackPayloadEncoding::RawJson,
            payload: b"{}".to_vec(),
        },
        PackAssetInput {
            asset_id: "b".to_string(),
            rel_path: "presets/lead.json".to_string(),
            kind: PackAssetKind::SynthPatch,
            encoding: PackPayloadEncoding::RawJson,
            payload: b"{}".to_vec(),
        },
    ];
    assert!(matches!(
        build_signed_pack(
            &sample_draft(),
            &dup_inputs,
            "official-root",
            &seed,
            &limits
        ),
        Err(ContentPackError::DuplicatePath(_))
    ));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/content_pack");
    let entries = fs::read_dir(&dir).unwrap();
    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).unwrap();
        assert!(!content.contains(concat!("/", "/")), "comment in {name}");
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token {forbidden} in {name}"
                );
            }
        }
        checked.insert(name);
    }
    assert!(checked.len() >= 6);
}
