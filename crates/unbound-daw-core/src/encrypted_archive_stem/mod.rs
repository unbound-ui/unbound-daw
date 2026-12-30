pub mod container;
pub mod crypto_primitives;
pub mod persistence;
pub mod stem_manifest;
pub mod verifier;

use std::collections::BTreeMap;

pub use container::{
    ARCHIVE_FORMAT_VERSION, ARCHIVE_MAGIC, ArchiveCryptoError, ArchiveEntry,
    EncryptedContainerHeader, HEADER_ENCODED_LEN, KdfProfile, MAX_KDF_ITERATIONS,
    MIN_KDF_ITERATIONS, MIN_PASSPHRASE_LEN,
};
pub use persistence::{
    EXTRA_FIELD_KEY, export_header_extra_field_json, export_manifest_extra_field_json,
    import_header_extra_field_json, import_manifest_extra_field_json,
};
pub use stem_manifest::{
    DeterministicStemManifest, STEM_MANIFEST_SCHEMA_VERSION, StemDescriptor, StemRole,
};

pub struct EncryptedArchiveEngine;

impl EncryptedArchiveEngine {
    pub fn seal_container(
        entries: &[ArchiveEntry],
        passphrase: &[u8],
        salt: [u8; 16],
        base_nonce: [u8; 12],
        kdf: KdfProfile,
        chunk_size_bytes: u32,
    ) -> Result<(EncryptedContainerHeader, Vec<u8>), ArchiveCryptoError> {
        container::seal_container(entries, passphrase, salt, base_nonce, kdf, chunk_size_bytes)
    }

    pub fn open_container(
        blob: &[u8],
        passphrase: &[u8],
    ) -> Result<(EncryptedContainerHeader, Vec<ArchiveEntry>), ArchiveCryptoError> {
        container::open_container(blob, passphrase)
    }

    pub fn inspect_header_without_key(
        blob: &[u8],
    ) -> Result<EncryptedContainerHeader, ArchiveCryptoError> {
        container::inspect_header_without_key(blob)
    }

    pub fn build_deterministic_stem_manifest(
        project_title: &str,
        client_reference_code: &str,
        delivery_timestamp_unix_s: u64,
        stems: Vec<StemDescriptor>,
        extra_metadata: BTreeMap<String, String>,
    ) -> Result<DeterministicStemManifest, ArchiveCryptoError> {
        stem_manifest::build_deterministic_stem_manifest(
            project_title,
            client_reference_code,
            delivery_timestamp_unix_s,
            stems,
            extra_metadata,
        )
    }

    pub fn verify_stem_bundle(
        manifest: &DeterministicStemManifest,
        payloads: &BTreeMap<String, Vec<u8>>,
    ) -> Result<BTreeMap<String, bool>, ArchiveCryptoError> {
        verifier::verify_stem_bundle(manifest, payloads)
    }

    pub fn sha256_digest(data: &[u8]) -> [u8; 32] {
        crypto_primitives::sha256(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encrypted_archive_stem::crypto_primitives::{
        chacha20_block, chacha20_poly1305_decrypt, chacha20_poly1305_encrypt, hex_encode_lower,
        hkdf_sha256, hmac_sha256, pbkdf2_hmac_sha256,
    };

    fn test_salt() -> [u8; 16] {
        [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
            0x0f, 0x10,
        ]
    }

    fn test_nonce() -> [u8; 12] {
        [
            0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xab,
        ]
    }

    fn sample_stem(id: &str, path: &str, role: StemRole, payload: &[u8]) -> StemDescriptor {
        StemDescriptor {
            stem_id: id.to_string(),
            display_name: format!("Stem {id}"),
            role,
            relative_path: path.to_string(),
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_count: 2,
            duration_frames: 48_000,
            integrated_lufs: -14.0,
            true_peak_dbtp: -1.0,
            payload_sha256: EncryptedArchiveEngine::sha256_digest(payload),
            payload_byte_len: payload.len() as u64,
        }
    }

    #[test]
    fn sha256_fips_180_4_empty_and_abc() {
        assert_eq!(
            hex_encode_lower(&EncryptedArchiveEngine::sha256_digest(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex_encode_lower(&EncryptedArchiveEngine::sha256_digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_fips_180_4_multiblock_448bit() {
        let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(
            hex_encode_lower(&EncryptedArchiveEngine::sha256_digest(msg)),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn hmac_sha256_rfc4231_test_case_1_and_2() {
        let key1 = [0x0bu8; 20];
        let mac1 = hmac_sha256(&key1, b"Hi There");
        assert_eq!(
            hex_encode_lower(&mac1),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        let mac2 = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex_encode_lower(&mac2),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn hkdf_sha256_rfc5869_test_case_1() {
        let ikm = [0x0bu8; 22];
        let salt: [u8; 13] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c,
        ];
        let info: [u8; 10] = [0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9];
        let okm = hkdf_sha256(&salt, &ikm, &info, 42);
        assert!(okm.is_ok());
        if let Ok(bytes) = okm {
            assert_eq!(
                hex_encode_lower(&bytes),
                "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
            );
        }
    }

    #[test]
    fn pbkdf2_hmac_sha256_rfc7914_vector() {
        let dk = pbkdf2_hmac_sha256(b"password", b"salt", 2, 32);
        assert_eq!(
            hex_encode_lower(&dk),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );
    }

    #[test]
    fn chacha20_rfc8439_section_2_3_2_block() {
        let key: [u8; 32] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
            0x1c, 0x1d, 0x1e, 0x1f,
        ];
        let nonce: [u8; 12] = [
            0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x4a, 0x00, 0x00, 0x00, 0x00,
        ];
        let block = chacha20_block(&key, 1, &nonce);
        assert_eq!(&block[0..4], &[0x10, 0xf1, 0xe7, 0xe4]);
        assert_eq!(&block[60..64], &[0xa2, 0x50, 0x3c, 0x4e]);
    }

    #[test]
    fn chacha20_poly1305_rfc8439_section_2_8_2_vector() {
        let key: [u8; 32] = [
            0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d,
            0x8e, 0x8f, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x9b,
            0x9c, 0x9d, 0x9e, 0x9f,
        ];
        let nonce: [u8; 12] = [
            0x07, 0x00, 0x00, 0x00, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47,
        ];
        let aad: [u8; 12] = [
            0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
        ];
        let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let (ct, tag) = chacha20_poly1305_encrypt(&key, &nonce, &aad, plaintext);
        assert_eq!(hex_encode_lower(&tag), "1ae10b594f09e26a7e902ecbd0600691");
        let decrypted = chacha20_poly1305_decrypt(&key, &nonce, &aad, &ct, &tag);
        assert_eq!(decrypted.as_deref(), Some(&plaintext[..]));
    }

    #[test]
    fn seal_and_open_container_roundtrip_multi_chunk() {
        let big_payload: Vec<u8> = (0u32..500).map(|i| (i % 251) as u8).collect();
        let entries = vec![
            ArchiveEntry {
                logical_path: "stems/drums.wav".to_string(),
                payload: big_payload,
            },
            ArchiveEntry {
                logical_path: "project/session.udaw".to_string(),
                payload: b"{\"version\":1}".to_vec(),
            },
        ];
        let kdf = KdfProfile::Pbkdf2HmacSha256Standard { iterations: 1_000 };
        let sealed = EncryptedArchiveEngine::seal_container(
            &entries,
            b"studio-pass-2026",
            test_salt(),
            test_nonce(),
            kdf,
            128,
        );
        assert!(sealed.is_ok());
        if let Ok((hdr, blob)) = sealed {
            assert_eq!(hdr.magic, ARCHIVE_MAGIC);
            assert_eq!(hdr.entry_count, 2);
            let opened = EncryptedArchiveEngine::open_container(&blob, b"studio-pass-2026");
            assert!(opened.is_ok());
            if let Ok((open_hdr, open_entries)) = opened {
                assert_eq!(open_hdr, hdr);
                assert_eq!(open_entries.len(), 2);
                assert_eq!(open_entries[0].logical_path, "project/session.udaw");
                assert_eq!(open_entries[1].logical_path, "stems/drums.wav");
            }
        }
    }

    #[test]
    fn seal_and_open_empty_entry_and_exact_chunk_boundary() {
        let exact = vec![0x42u8; 64];
        let entries = vec![
            ArchiveEntry {
                logical_path: "empty.bin".to_string(),
                payload: Vec::new(),
            },
            ArchiveEntry {
                logical_path: "exact.bin".to_string(),
                payload: exact.clone(),
            },
        ];
        let kdf = KdfProfile::Pbkdf2HmacSha256HighSecurity { iterations: 1_000 };
        let sealed = EncryptedArchiveEngine::seal_container(
            &entries,
            b"boundary-secret",
            test_salt(),
            test_nonce(),
            kdf,
            64,
        );
        assert!(sealed.is_ok());
        if let Ok((_, blob)) = sealed {
            let opened = EncryptedArchiveEngine::open_container(&blob, b"boundary-secret");
            assert!(opened.is_ok());
            if let Ok((_, out)) = opened {
                assert!(out[0].payload.is_empty());
                assert_eq!(out[1].payload, exact);
            }
        }
    }

    #[test]
    fn seal_container_is_deterministic_across_input_order() {
        let a = ArchiveEntry {
            logical_path: "a/kick.wav".to_string(),
            payload: b"kick-data".to_vec(),
        };
        let b = ArchiveEntry {
            logical_path: "b/bass.wav".to_string(),
            payload: b"bass-data".to_vec(),
        };
        let kdf = KdfProfile::Pbkdf2HmacSha256Standard { iterations: 1_000 };
        let r1 = EncryptedArchiveEngine::seal_container(
            &[a.clone(), b.clone()],
            b"deterministic-key",
            test_salt(),
            test_nonce(),
            kdf,
            64,
        );
        let r2 = EncryptedArchiveEngine::seal_container(
            &[b, a],
            b"deterministic-key",
            test_salt(),
            test_nonce(),
            kdf,
            64,
        );
        assert_eq!(r1, r2);
    }

    #[test]
    fn inspect_header_without_key_matches_sealed_header() {
        let entries = vec![ArchiveEntry {
            logical_path: "mix.wav".to_string(),
            payload: b"audio".to_vec(),
        }];
        let kdf = KdfProfile::Pbkdf2HmacSha256Standard { iterations: 1_000 };
        let sealed = EncryptedArchiveEngine::seal_container(
            &entries,
            b"inspect-key-1",
            test_salt(),
            test_nonce(),
            kdf,
            1024,
        );
        assert!(sealed.is_ok());
        if let Ok((hdr, blob)) = sealed {
            let inspected = EncryptedArchiveEngine::inspect_header_without_key(&blob);
            assert_eq!(inspected, Ok(hdr));
        }
    }

    #[test]
    fn tamper_ciphertext_header_and_wrong_passphrase_fail() {
        let entries = vec![ArchiveEntry {
            logical_path: "secret.wav".to_string(),
            payload: b"top-secret-master-stem".to_vec(),
        }];
        let kdf = KdfProfile::Pbkdf2HmacSha256Standard { iterations: 1_000 };
        let sealed = EncryptedArchiveEngine::seal_container(
            &entries,
            b"correct-horse-key",
            test_salt(),
            test_nonce(),
            kdf,
            256,
        );
        assert!(sealed.is_ok());
        if let Ok((_, blob)) = sealed {
            assert_eq!(
                EncryptedArchiveEngine::open_container(&blob, b"correct-horse-kez"),
                Err(ArchiveCryptoError::AuthenticationTagMismatch)
            );
            let mut tampered_ct = blob.clone();
            let last = tampered_ct.len() - 1;
            tampered_ct[last] ^= 0x01;
            assert_eq!(
                EncryptedArchiveEngine::open_container(&tampered_ct, b"correct-horse-key"),
                Err(ArchiveCryptoError::AuthenticationTagMismatch)
            );
            let mut tampered_hdr = blob;
            tampered_hdr[15] ^= 0x80;
            assert_eq!(
                EncryptedArchiveEngine::open_container(&tampered_hdr, b"correct-horse-key"),
                Err(ArchiveCryptoError::AuthenticationTagMismatch)
            );
        }
    }

    #[test]
    fn path_traversal_and_duplicate_paths_rejected() {
        let kdf = KdfProfile::Pbkdf2HmacSha256Standard { iterations: 1_000 };
        for bad in [
            "../etc/passwd",
            "/abs/path.wav",
            "stems/../../bad.wav",
            "a\\..\\b",
        ] {
            let res = EncryptedArchiveEngine::seal_container(
                &[ArchiveEntry {
                    logical_path: bad.to_string(),
                    payload: b"x".to_vec(),
                }],
                b"valid-pass-123",
                test_salt(),
                test_nonce(),
                kdf,
                256,
            );
            assert!(matches!(
                res,
                Err(ArchiveCryptoError::InvalidPathTraversal(_))
            ));
        }

        let dup = EncryptedArchiveEngine::seal_container(
            &[
                ArchiveEntry {
                    logical_path: "stems/lead.wav".to_string(),
                    payload: b"1".to_vec(),
                },
                ArchiveEntry {
                    logical_path: "stems/lead.wav".to_string(),
                    payload: b"2".to_vec(),
                },
            ],
            b"valid-pass-123",
            test_salt(),
            test_nonce(),
            kdf,
            256,
        );
        assert!(matches!(
            dup,
            Err(ArchiveCryptoError::DuplicateLogicalPath(_))
        ));
    }

    #[test]
    fn invalid_magic_version_kdf_and_passphrase_rejected() {
        assert_eq!(
            EncryptedArchiveEngine::inspect_header_without_key(b"short"),
            Err(ArchiveCryptoError::TruncatedContainer)
        );
        let mut bad_magic = [0u8; HEADER_ENCODED_LEN];
        bad_magic[0..8].copy_from_slice(b"BADMAGIC");
        assert_eq!(
            EncryptedArchiveEngine::inspect_header_without_key(&bad_magic),
            Err(ArchiveCryptoError::InvalidMagic)
        );
        let mut bad_ver = [0u8; HEADER_ENCODED_LEN];
        bad_ver[0..8].copy_from_slice(&ARCHIVE_MAGIC);
        bad_ver[8..10].copy_from_slice(&99u16.to_be_bytes());
        assert_eq!(
            EncryptedArchiveEngine::inspect_header_without_key(&bad_ver),
            Err(ArchiveCryptoError::UnsupportedFormatVersion(99))
        );
        let weak = EncryptedArchiveEngine::seal_container(
            &[],
            b"short",
            test_salt(),
            test_nonce(),
            KdfProfile::Pbkdf2HmacSha256Standard { iterations: 1_000 },
            256,
        );
        assert_eq!(
            weak,
            Err(ArchiveCryptoError::WeakPassphrase {
                min_len: MIN_PASSPHRASE_LEN,
                actual_len: 5,
            })
        );
        let low_kdf = EncryptedArchiveEngine::seal_container(
            &[],
            b"long-enough-key",
            test_salt(),
            test_nonce(),
            KdfProfile::Pbkdf2HmacSha256Standard { iterations: 10 },
            256,
        );
        assert_eq!(low_kdf, Err(ArchiveCryptoError::InvalidKdfIterations(10)));
    }

    #[test]
    fn deterministic_stem_manifest_order_independent_merkle_root() {
        let s1 = sample_stem("drums", "stems/01_drums.wav", StemRole::Drums, b"drums-pcm");
        let s2 = sample_stem("vox", "stems/02_vox.wav", StemRole::LeadVocal, b"vox-pcm");
        let mut meta = BTreeMap::new();
        meta.insert("format".to_string(), "WAV-24".to_string());
        let m1 = EncryptedArchiveEngine::build_deterministic_stem_manifest(
            "Album A",
            "CLI-001",
            1_700_000_000,
            vec![s1.clone(), s2.clone()],
            meta.clone(),
        );
        let m2 = EncryptedArchiveEngine::build_deterministic_stem_manifest(
            "Album A",
            "CLI-001",
            1_700_000_000,
            vec![s2, s1],
            meta,
        );
        assert_eq!(m1, m2);
    }

    #[test]
    fn verify_stem_bundle_detects_valid_corrupted_and_missing_stems() {
        let p_drums = b"drums-pcm-data".to_vec();
        let p_bass = b"bass-pcm-data".to_vec();
        let s_drums = sample_stem("drums", "stems/drums.wav", StemRole::Drums, &p_drums);
        let s_bass = sample_stem("bass", "stems/bass.wav", StemRole::Bass, &p_bass);
        let s_fx = sample_stem("fx", "stems/fx.wav", StemRole::Custom(7), b"fx-pcm");
        let manifest = EncryptedArchiveEngine::build_deterministic_stem_manifest(
            "Film Cue",
            "REF-42",
            1_750_000_000,
            vec![s_drums, s_bass, s_fx],
            BTreeMap::new(),
        );
        assert!(manifest.is_ok());
        if let Ok(m) = manifest {
            let mut payloads = BTreeMap::new();
            payloads.insert("drums".to_string(), p_drums);
            payloads.insert("bass".to_string(), b"corrupted-data".to_vec());
            let verified = EncryptedArchiveEngine::verify_stem_bundle(&m, &payloads);
            assert!(verified.is_ok());
            if let Ok(map) = verified {
                assert_eq!(map.get("drums"), Some(&true));
                assert_eq!(map.get("bass"), Some(&false));
                assert_eq!(map.get("fx"), Some(&false));
            }
        }
    }

    #[test]
    fn verify_stem_bundle_rejects_tampered_manifest_merkle_root() {
        let p = b"lead-vox".to_vec();
        let s = sample_stem("vox", "stems/vox.wav", StemRole::LeadVocal, &p);
        let manifest = EncryptedArchiveEngine::build_deterministic_stem_manifest(
            "Track",
            "REF-99",
            1_800_000_000,
            vec![s],
            BTreeMap::new(),
        );
        assert!(manifest.is_ok());
        if let Ok(mut m) = manifest {
            m.manifest_merkle_root[0] ^= 0xff;
            let mut payloads = BTreeMap::new();
            payloads.insert("vox".to_string(), p);
            assert_eq!(
                EncryptedArchiveEngine::verify_stem_bundle(&m, &payloads),
                Err(ArchiveCryptoError::MerkleRootMismatch)
            );
        }
    }

    #[test]
    fn persistence_manifest_and_header_json_roundtrip_deterministic() {
        let p = b"mix-pcm".to_vec();
        let s = sample_stem("mix", "stems/full_mix.wav", StemRole::FullMixReference, &p);
        let mut meta = BTreeMap::new();
        meta.insert("engineer".to_string(), "Studio \"A\"".to_string());
        let manifest = EncryptedArchiveEngine::build_deterministic_stem_manifest(
            "Master Delivery",
            "DEL-2026",
            1_798_000_000,
            vec![s],
            meta,
        );
        assert!(manifest.is_ok());
        if let Ok(m) = manifest {
            let json = export_manifest_extra_field_json(&m);
            let parsed = import_manifest_extra_field_json(&json);
            assert_eq!(parsed, Ok(m));
        }

        let header = EncryptedContainerHeader {
            magic: ARCHIVE_MAGIC,
            format_version: ARCHIVE_FORMAT_VERSION,
            kdf_iterations: 100_000,
            salt: test_salt(),
            base_nonce: test_nonce(),
            chunk_size_bytes: 65_536,
            entry_count: 3,
            plaintext_merkle_root: EncryptedArchiveEngine::sha256_digest(b"root"),
        };
        let hdr_json = export_header_extra_field_json(&header);
        let hdr_parsed = import_header_extra_field_json(&hdr_json);
        assert_eq!(hdr_parsed, Ok(header));
    }
}
