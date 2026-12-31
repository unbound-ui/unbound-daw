use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_config() -> RenderConfig {
    RenderConfig {
        sample_rate_hz: 48_000,
        block_frames: 128,
        channels: 2,
        total_frames: 96,
        prng_seed: 42,
        render_mode: RenderMode::OfflineDeterministic,
        tolerance_tier: ToleranceTier::BitExact,
        platform: PlatformProfile::LinuxX86_64,
    }
}

#[test]
fn canonical_digest_normalizes_negative_zero() {
    let cfg = sample_config();
    let pos = vec![0.0_f32; 96];
    let neg = vec![-0.0_f32; 96];
    let d1 = compute_planar_buffer_digest(&[&pos, &pos], &cfg);
    let d2 = compute_planar_buffer_digest(&[&neg, &neg], &cfg);
    assert_eq!(d1, d2);
    assert!(d1.is_ok());
}

#[test]
fn canonical_digest_hex_roundtrip_and_rejection() {
    let raw = "0123456789abcdef";
    let parsed = CanonicalDigest::from_hex(raw);
    assert!(parsed.is_ok());
    if let Ok(digest) = parsed {
        assert_eq!(digest.to_hex(), raw);
    }
    assert!(CanonicalDigest::from_hex("0123456789ABCDEF").is_err());
    assert!(CanonicalDigest::from_hex("abcd").is_err());
}

#[test]
fn digest_rejects_non_finite_samples() {
    let cfg = sample_config();
    let mut left = vec![0.1_f32; 96];
    let right = vec![0.1_f32; 96];
    left[17] = f32::NAN;
    let res = compute_planar_buffer_digest(&[&left, &right], &cfg);
    assert!(matches!(
        res,
        Err(GoldenHashSpecError::NonFiniteSample {
            channel: 0,
            frame: 17
        })
    ));
}

#[test]
fn digest_rejects_invalid_config() {
    let mut cfg = sample_config();
    cfg.sample_rate_hz = 22_050;
    let ch = vec![0.0_f32; 96];
    assert!(matches!(
        compute_planar_buffer_digest(&[&ch, &ch], &cfg),
        Err(GoldenHashSpecError::UnsupportedSampleRate {
            sample_rate_hz: 22_050
        })
    ));

    let mut cfg2 = sample_config();
    cfg2.block_frames = 100;
    assert!(matches!(
        validate_render_config(&cfg2),
        Err(GoldenHashSpecError::UnsupportedBlockSize { block_frames: 100 })
    ));

    let mut cfg3 = sample_config();
    cfg3.channels = 0;
    assert!(matches!(
        validate_render_config(&cfg3),
        Err(GoldenHashSpecError::UnsupportedChannelCount { channels: 0 })
    ));
}

#[test]
fn compare_buffer_bit_exact_and_cross_arch_tolerance() {
    let cfg = sample_config();
    let sine_res = synthesize_reference_sine(48_000, 96, 1000.0, 0.5);
    assert!(sine_res.is_ok());
    let Ok(ref_ch) = sine_res else {
        return;
    };
    let digest_res = compute_planar_buffer_digest(&[&ref_ch, &ref_ch], &cfg);
    assert!(digest_res.is_ok());
    let Ok(digest) = digest_res else {
        return;
    };
    let stats_res = compute_signal_stats(&[&ref_ch, &ref_ch]);
    assert!(stats_res.is_ok());
    let Ok(stats) = stats_res else {
        return;
    };

    let entry = GoldenHashEntry {
        entry_id: "test_eq".to_owned(),
        plugin_id: "unbound.eq".to_owned(),
        plugin_version: "1.0.0".to_owned(),
        category: PluginCategory::Eq,
        preset_name: "flat".to_owned(),
        config: cfg,
        expected_digest: digest,
        expected_peak_abs: stats.peak_abs,
        expected_rms_dbfs: stats.rms_dbfs,
    };

    let ok_cmp = compare_buffer_against_reference(&entry, &[&ref_ch, &ref_ch], &[&ref_ch, &ref_ch]);
    assert!(ok_cmp.is_ok());
    if let Ok(cmp) = ok_cmp {
        assert!(cmp.passed);
        assert!(cmp.hash_matched);
        assert_eq!(cmp.max_abs_diff, 0.0);
    }

    let mut slightly_shifted = ref_ch.clone();
    slightly_shifted[3] += 5e-7_f32;
    let strict_cmp = compare_buffer_against_reference(
        &entry,
        &[&ref_ch, &ref_ch],
        &[&slightly_shifted, &ref_ch],
    );
    assert!(strict_cmp.is_ok());
    if let Ok(cmp) = strict_cmp {
        assert!(!cmp.passed);
        assert!(!cmp.hash_matched);
    }

    let mut relaxed_entry = entry;
    relaxed_entry.config.tolerance_tier = ToleranceTier::CrossArchUlps;
    let relaxed_digest = compute_planar_buffer_digest(&[&ref_ch, &ref_ch], &relaxed_entry.config);
    assert!(relaxed_digest.is_ok());
    if let Ok(rd) = relaxed_digest {
        relaxed_entry.expected_digest = rd;
    }
    let relaxed_cmp = compare_buffer_against_reference(
        &relaxed_entry,
        &[&ref_ch, &ref_ch],
        &[&slightly_shifted, &ref_ch],
    );
    assert!(relaxed_cmp.is_ok());
    if let Ok(cmp) = relaxed_cmp {
        assert!(cmp.passed);
    }
}

#[test]
fn manifest_serialize_deserialize_roundtrip() {
    let manifest_res = default_core_daw_manifest();
    assert!(manifest_res.is_ok());
    let Ok(manifest) = manifest_res else {
        return;
    };
    let text_res = serialize_manifest(&manifest);
    assert!(text_res.is_ok());
    let Ok(text) = text_res else {
        return;
    };
    let decoded_res = deserialize_manifest(&text);
    assert!(decoded_res.is_ok());
    let Ok(decoded) = decoded_res else {
        return;
    };
    assert_eq!(decoded.schema_version, manifest.schema_version);
    assert_eq!(decoded.suite_name, manifest.suite_name);
    assert_eq!(decoded.entries.len(), manifest.entries.len());
    for (left, right) in decoded.entries.iter().zip(manifest.entries.iter()) {
        assert_eq!(left.entry_id, right.entry_id);
        assert_eq!(left.expected_digest, right.expected_digest);
        assert_eq!(left.config, right.config);
    }
}

#[test]
fn suite_audit_reports_pass_and_missing_entry() {
    let manifest_res = default_core_daw_manifest();
    assert!(manifest_res.is_ok());
    let Ok(manifest) = manifest_res else {
        return;
    };
    let mut actuals = BTreeMap::new();
    for entry in &manifest.entries {
        actuals.insert(
            entry.entry_id.clone(),
            (
                entry.expected_digest,
                SignalAcousticStats {
                    peak_abs: entry.expected_peak_abs,
                    rms_linear: 0.353_553,
                    rms_dbfs: entry.expected_rms_dbfs,
                    dc_offset: 0.0,
                    clip_samples: 0,
                    nan_inf_count: 0,
                    total_samples: entry.config.total_frames * u64::from(entry.config.channels),
                },
            ),
        );
    }
    let report_res = audit_suite_digests(&manifest, &actuals);
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert_eq!(report.total_entries, 2);
        assert_eq!(report.passed_entries, 2);
        assert_eq!(report.failed_entries, 0);
    }

    actuals.remove("eq_parametric_48k_128");
    assert!(matches!(
        audit_suite_digests(&manifest, &actuals),
        Err(GoldenHashSpecError::EntryNotFound { .. })
    ));
}

#[test]
fn red_line_static_hygiene_scan() {
    let target_dir = match option_env!("CARGO_MANIFEST_DIR") {
        Some(base) => Path::new(base)
            .join("src")
            .join("daw_render_golden_hash_spec"),
        None => match Path::new(file!()).parent() {
            Some(parent) => parent.to_path_buf(),
            None => Path::new(".").to_path_buf(),
        },
    };

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let banned_pc = ["pub ", "const"].concat();
    let banned_mem = ["un", "safe"].concat();
    let banned_map = ["Hash", "Map"].concat();
    let banned_set = ["Hash", "Set"].concat();
    let banned_uw = ["un", "wrap"].concat();
    let banned_ex = ["ex", "pect("].concat();
    let banned_pn = ["pan", "ic!"].concat();
    let banned_td = ["to", "do!"].concat();
    let banned_ui = ["un", "implemented!"].concat();
    let banned_kw = ["g", "en"].concat();

    for file_name in ["mod.rs", "tests.rs"] {
        let full_path = target_dir.join(file_name);
        if !full_path.exists() {
            continue;
        }
        let read_res = fs::read_to_string(&full_path);
        assert!(read_res.is_ok());
        let Ok(content) = read_res else {
            return;
        };
        assert!(!content.contains(&slash_slash));
        assert!(!content.contains(&slash_star));
        assert!(!content.contains(&banned_pc));
        assert!(!content.contains(&banned_mem));
        assert!(!content.contains(&banned_map));
        assert!(!content.contains(&banned_set));
        assert!(!content.contains(&banned_uw));
        assert!(!content.contains(&banned_ex));
        assert!(!content.contains(&banned_pn));
        assert!(!content.contains(&banned_td));
        assert!(!content.contains(&banned_ui));
        assert!(!content.contains(&banned_kw));
    }
}
