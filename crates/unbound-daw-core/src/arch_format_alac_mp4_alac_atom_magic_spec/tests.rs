use super::*;

#[test]
fn roundtrip_atom_and_config_bytes() {
    let cookie = match AlacMagicCookie::default_pcm_config(48000, 24, 2) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构造默认 Cookie 失败: {err}");
            return;
        }
    };

    let config_bytes = cookie.to_config_bytes();
    assert_eq!(config_bytes.len(), 24);
    let parsed_cfg = AlacMagicCookie::parse_from_config(&config_bytes);
    assert_eq!(parsed_cfg, Ok(cookie.clone()));

    let atom_bytes = cookie.to_atom_bytes();
    assert_eq!(atom_bytes.len(), 36);
    let parsed_atom = AlacMagicCookie::parse_from_atom(&atom_bytes);
    assert_eq!(parsed_atom, Ok(cookie.clone()));

    let parsed_full = AlacMagicCookie::parse_from_full_box_payload(&atom_bytes[8..]);
    assert_eq!(parsed_full, Ok(cookie));
}

#[test]
fn rejects_invalid_bit_depth_frame_length_and_channels() {
    assert_eq!(
        AlacMagicCookie::default_pcm_config(44100, 12, 2),
        Err(AlacValidationError::InvalidBitDepth { bit_depth: 12 })
    );
    assert_eq!(
        AlacMagicCookie::default_pcm_config(44100, 24, 0),
        Err(AlacValidationError::InvalidChannelCount { channels: 0 })
    );
    assert_eq!(
        AlacMagicCookie::default_pcm_config(44100, 24, 9),
        Err(AlacValidationError::InvalidChannelCount { channels: 9 })
    );
    assert_eq!(
        AlacMagicCookie::default_pcm_config(4000, 16, 2),
        Err(AlacValidationError::InvalidSampleRate { sample_rate: 4000 })
    );

    let bad_frame = AlacMagicCookie {
        frame_length: 0,
        compatible_version: 0,
        bit_depth: 16,
        pb: 40,
        mb: 10,
        kb: 14,
        num_channels: 2,
        max_run: 255,
        max_frame_bytes: 0,
        avg_bit_rate: 0,
        sample_rate: 44100,
    };
    assert_eq!(
        bad_frame.validate(),
        Err(AlacValidationError::InvalidFrameLength { frame_length: 0 })
    );
}

#[test]
fn channel_layout_mapping_and_mismatch_detection() {
    for ch in 1u8..=8u8 {
        let layout = match AlacChannelLayout::default_for_channels(ch) {
            Ok(l) => l,
            Err(err) => {
                assert!(false, "获取默认布局失败: {err}");
                return;
            }
        };
        assert_eq!(layout.channel_count(), ch);
        assert_eq!(layout.channel_labels().len(), ch as usize);
        assert_eq!(AlacChannelLayout::from_tag(layout.tag()), Ok(layout));
        assert_eq!(layout.validate_for_channels(ch), Ok(()));
    }

    let stereo = AlacChannelLayout::Stereo;
    assert_eq!(
        stereo.validate_for_channels(6),
        Err(AlacValidationError::ChannelLayoutMismatch {
            cookie_channels: 6,
            layout_channels: 2,
            tag: 0x0065_0002,
        })
    );
    assert_eq!(
        AlacChannelLayout::from_tag(0x1234_5678),
        Err(AlacValidationError::UnsupportedChannelLayoutTag { tag: 0x1234_5678 })
    );
}

#[test]
fn audit_stsd_atoms_reports_metrics_and_warnings() {
    let cookie = match AlacMagicCookie::default_pcm_config(96000, 24, 6) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构造多声道 Cookie 失败: {err}");
            return;
        }
    };
    let atom = cookie.to_atom_bytes();
    let atoms = [(AlacAtomKind::Alac, &atom[..])];

    let report = match audit_alac_stsd_atoms(&atoms, None) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "审计报告失败: {err}");
            return;
        }
    };
    assert_eq!(report.layout, AlacChannelLayout::Mpeg5_1D);
    assert!(report.is_standard_frame_length);
    assert!(report.is_default_tuning);
    assert_eq!(report.pcm_frame_bytes, 4096 * 6 * 3);
    assert_eq!(report.uncompressed_bps, 96000 * 24 * 6);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(
        report.summary.get("channel_labels").map(String::as_str),
        Some("C,L,R,Ls,Rs,LFE")
    );

    let duplicate_atoms = [
        (AlacAtomKind::Alac, &atom[..]),
        (AlacAtomKind::Alac, &atom[..]),
    ];
    assert_eq!(
        audit_alac_stsd_atoms(&duplicate_atoms, Some(0x007C_0006)),
        Err(AlacValidationError::DuplicateAtom { atom: "alac" })
    );
}

#[test]
fn atom_header_and_policy_checks() {
    let cookie = match AlacMagicCookie::default_pcm_config(48000, 20, 2) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构造 20 位 Cookie 失败: {err}");
            return;
        }
    };
    assert_eq!(cookie.pcm_frame_byte_count(), Ok(4096 * 2 * 3));

    let mut bad_fourcc = cookie.to_atom_bytes();
    bad_fourcc[4..8].copy_from_slice(b"flac");
    assert_eq!(
        AlacMagicCookie::parse_from_atom(&bad_fourcc),
        Err(AlacValidationError::InvalidFourCc { found: *b"flac" })
    );

    let mut bad_flags = cookie.to_atom_bytes();
    bad_flags[11] = 1;
    assert_eq!(
        AlacMagicCookie::parse_from_atom(&bad_flags),
        Err(AlacValidationError::NonZeroVersionFlags {
            version: 0,
            flags: 1,
        })
    );

    let policy = AlacCompatibilityPolicy::standard_studio();
    assert!(matches!(
        policy.check_cookie(&cookie),
        Err(AlacValidationError::PolicyRejected { .. })
    ));

    let studio_ok = match AlacMagicCookie::default_pcm_config(48000, 24, 2) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构造 24 位 Cookie 失败: {err}");
            return;
        }
    };
    assert_eq!(policy.check_cookie(&studio_ok), Ok(()));
    assert_eq!(AlacAtomKind::from_fourcc(*b"stsd"), Ok(AlacAtomKind::Stsd));
    assert_eq!(AlacAtomKind::Chan.label(), "chan");
}
