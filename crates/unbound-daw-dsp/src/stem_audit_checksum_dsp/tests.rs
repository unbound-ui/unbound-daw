use std::f32::consts::TAU;

use crate::crc32c::{ChunkCrc32c, crc32c_bytes, crc32c_f32_le};
use crate::digest::{
    StreamingDigest256, constant_time_eq_bytes, digest256_bytes, digest256_f32_le,
};
use crate::preflight::{
    DEFAULT_DENORMAL_THRESHOLD, IntegrityVerdict, StemPreflightConfig, analyze_interleaved_chunk,
    analyze_interleaved_chunk_rt, verify_chunk_checksum, verify_f32_stem_frame,
};
use crate::rt_audit::{
    RtAuditSnapshot, RtFrameChecksumAudit, audit_realtime_block_in_place,
    audit_realtime_block_with_checksum,
};

#[test]
fn crc32c_matches_standard_vectors() {
    assert_eq!(crc32c_bytes(b""), 0x0000_0000);
    assert_eq!(crc32c_bytes(b"123456789"), 0xE306_9283);
}

#[test]
fn crc32c_streaming_is_chunk_size_invariant() {
    let payload: Vec<u8> = (0..257u32).map(|v| (v * 31 + 7) as u8).collect();
    let expected = crc32c_bytes(&payload);
    for chunk_size in [1usize, 3, 7, 16, 64, 127] {
        let mut hasher = ChunkCrc32c::new();
        for chunk in payload.chunks(chunk_size) {
            hasher.update(chunk);
        }
        assert_eq!(hasher.finalize(), expected);
    }
}

#[test]
fn sha256_matches_nist_vectors() {
    let mut empty = StreamingDigest256::new();
    empty.update(b"");
    assert_eq!(
        empty.finalize_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    let mut abc = StreamingDigest256::new();
    abc.update(b"abc");
    assert_eq!(
        abc.finalize_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let mut block448 = StreamingDigest256::new();
    block448.update(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq");
    assert_eq!(
        block448.finalize_hex(),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );

    let mut block896 = StreamingDigest256::new();
    block896.update(
        b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
    );
    assert_eq!(
        block896.finalize_hex(),
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
    );
}

#[test]
fn sha256_streaming_is_chunk_size_invariant() {
    let payload: Vec<u8> = (0..513u32)
        .map(|v| (v.wrapping_mul(17) ^ 0x5A) as u8)
        .collect();
    let expected = digest256_bytes(&payload);
    for chunk_size in [1usize, 7, 13, 64, 65, 199] {
        let mut hasher = StreamingDigest256::new();
        for chunk in payload.chunks(chunk_size) {
            hasher.update(chunk);
        }
        assert_eq!(hasher.finalize_bytes(), expected);
    }
}

#[test]
fn verify_chunk_checksum_accepts_valid_and_rejects_tampered() {
    let payload = b"unbound-daw-dry-stem-frame-0001";
    let crc = crc32c_bytes(payload);
    let mut digest = StreamingDigest256::new();
    digest.update(payload);
    let hex = digest.finalize_hex();
    let upper = hex.to_ascii_uppercase();

    assert!(verify_chunk_checksum(payload, crc, &hex));
    assert!(verify_chunk_checksum(payload, crc, &upper));
    assert!(!verify_chunk_checksum(payload, crc ^ 1, &hex));
    assert!(!verify_chunk_checksum(
        b"unbound-daw-dry-stem-frame-0002",
        crc,
        &hex
    ));
    assert!(!verify_chunk_checksum(payload, crc, &hex[..62]));
    assert!(!verify_chunk_checksum(payload, crc, &"z".repeat(64)));
}

#[test]
fn verify_f32_stem_frame_detects_single_ulp_flip() {
    let mut frame = [0.25f32, -0.5, 0.125, 0.0, -0.0, 0.75];
    let crc = crc32c_f32_le(&frame);
    let digest = digest256_f32_le(&frame);
    assert!(verify_f32_stem_frame(&frame, crc, &digest));

    let flipped_bits = frame[2].to_bits() ^ 1;
    frame[2] = f32::from_bits(flipped_bits);
    assert!(!verify_f32_stem_frame(&frame, crc, &digest));
}

#[test]
fn preflight_passes_clean_stereo_sine_stem() {
    let frames = 480usize;
    let mut samples = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let v = 0.5 * (TAU * 440.0 * (i as f32) / 48_000.0).sin();
        samples.push(v);
        samples.push(-v);
    }

    let report = analyze_interleaved_chunk(&samples, 2, StemPreflightConfig::default());
    assert_eq!(report.frame_count, frames);
    assert_eq!(report.channel_count, 2);
    assert_eq!(report.nan_sample_count, 0);
    assert_eq!(report.inf_sample_count, 0);
    assert_eq!(report.denormal_sample_count, 0);
    assert!(report.sample_peak_linear <= 0.5001);
    assert!(report.sample_peak_dbfs < -5.9);
    assert!(report.rms_dbfs < -8.9 && report.rms_dbfs > -9.2);
    assert!(report.dc_offset.abs() < 1.0e-4);
    assert_eq!(report.computed_digest_hex.len(), 64);
    assert_eq!(report.verdict, IntegrityVerdict::Pass);
}

#[test]
fn preflight_counts_nan_inf_and_denormal_precisely() {
    let samples = [
        0.1f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-35f32,
        -1.0e-38f32,
        0.0f32,
        f32::NAN,
    ];

    let report = analyze_interleaved_chunk(&samples, 2, StemPreflightConfig::default());
    assert_eq!(report.nan_sample_count, 2);
    assert_eq!(report.inf_sample_count, 2);
    assert_eq!(report.denormal_sample_count, 2);
    assert_eq!(report.verdict, IntegrityVerdict::Reject);

    let mut warn_cfg = StemPreflightConfig::default();
    warn_cfg.reject_on_nan_or_inf = false;
    let warn_report = analyze_interleaved_chunk(&samples, 2, warn_cfg);
    assert_eq!(warn_report.verdict, IntegrityVerdict::Warning);
}

#[test]
fn preflight_rejects_or_warns_on_peak_exceed() {
    let samples = [1.0f32, -1.0, 0.5, -0.5];
    let reject_report = analyze_interleaved_chunk(&samples, 2, StemPreflightConfig::default());
    assert_eq!(reject_report.verdict, IntegrityVerdict::Reject);

    let mut warn_cfg = StemPreflightConfig::default();
    warn_cfg.reject_on_true_peak_exceed = false;
    let warn_report = analyze_interleaved_chunk(&samples, 2, warn_cfg);
    assert_eq!(warn_report.verdict, IntegrityVerdict::Warning);
}

#[test]
fn preflight_handles_empty_and_zero_channels_safely() {
    let empty_report = analyze_interleaved_chunk(&[], 2, StemPreflightConfig::default());
    assert_eq!(empty_report.frame_count, 0);
    assert_eq!(empty_report.sample_peak_linear, 0.0);
    assert_eq!(empty_report.sample_peak_dbfs, -120.0);
    assert_eq!(empty_report.rms_dbfs, -120.0);
    assert_eq!(empty_report.verdict, IntegrityVerdict::Pass);

    let zero_ch = analyze_interleaved_chunk(&[0.1f32, -0.1], 0, StemPreflightConfig::default());
    assert_eq!(zero_ch.frame_count, 0);
    assert_eq!(zero_ch.channel_count, 0);
    assert_eq!(zero_ch.verdict, IntegrityVerdict::Pass);
}

#[test]
fn preflight_rt_summary_matches_report_checksum_and_digest() {
    let samples = [0.25f32, -0.25, 0.125, -0.125, 0.0625, -0.0625];
    let cfg = StemPreflightConfig::default();
    let rt = analyze_interleaved_chunk_rt(&samples, 2, cfg);
    let report = analyze_interleaved_chunk(&samples, 2, cfg);

    assert_eq!(rt.frame_count, report.frame_count);
    assert_eq!(rt.computed_crc32c, report.computed_crc32c);
    assert_eq!(rt.computed_digest_bytes, digest256_f32_le(&samples));
    assert_eq!(rt.verdict, report.verdict);
}

#[test]
fn rt_audit_stress_1024_blocks_zero_alloc_violations() {
    let mut snapshot = RtAuditSnapshot::default();
    let mut block = [0.25f32; 64];
    for idx in 0..1024usize {
        if idx % 256 == 0 {
            block[0] = 1.0e-34;
        } else {
            block[0] = 0.25;
        }
        audit_realtime_block_in_place(&block, DEFAULT_DENORMAL_THRESHOLD, &mut snapshot);
    }

    assert_eq!(snapshot.processed_blocks, 1024);
    assert_eq!(snapshot.peak_block_frames, 64);
    assert_eq!(snapshot.nan_events, 0);
    assert_eq!(snapshot.inf_events, 0);
    assert_eq!(snapshot.denormal_events, 4);
    assert_eq!(snapshot.alloc_violation_count, 0);
}

#[test]
fn rt_audit_with_checksum_matches_oneshot_f32_crc32c() {
    let samples: Vec<f32> = (0..192u32).map(|i| ((i as f32) - 96.0) / 128.0).collect();
    let mut audit = RtFrameChecksumAudit::new();
    for chunk in samples.chunks(32) {
        audit_realtime_block_with_checksum(chunk, DEFAULT_DENORMAL_THRESHOLD, &mut audit);
    }

    assert_eq!(audit.snapshot.processed_blocks, 6);
    assert_eq!(audit.snapshot.peak_block_frames, 32);
    assert_eq!(audit.snapshot.alloc_violation_count, 0);
    assert_eq!(audit.current_checksum(), crc32c_f32_le(&samples));
}

#[test]
fn preflight_detects_dc_offset_warning_and_constant_time_eq() {
    let samples = [0.2f32; 128];
    let report = analyze_interleaved_chunk(&samples, 2, StemPreflightConfig::default());
    assert!((report.dc_offset - 0.2).abs() < 1.0e-5);
    assert_eq!(report.verdict, IntegrityVerdict::Warning);

    assert!(constant_time_eq_bytes(b"abc123", b"abc123"));
    assert!(!constant_time_eq_bytes(b"abc123", b"abc124"));
    assert!(!constant_time_eq_bytes(b"abc123", b"abc12"));
}
