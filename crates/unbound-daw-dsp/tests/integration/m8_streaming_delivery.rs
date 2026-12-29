use std::f64::consts::TAU;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_daw_core::sha256_hex;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::delivery_export::{
    APPLE_MUSIC_TARGET_LUFS, CLUB_TARGET_LUFS, DeliveryExportError, DeliveryExportMode, DitherMode,
    MP3_DEFAULT_BITRATE_KBPS, OGG_CAPTURE_PATTERN, SPOTIFY_TARGET_LUFS, StreamingDeliveryFormat,
    StreamingDeliverySpec, StreamingPlatformPreset, TruePeakLimiterConfig,
    analyze_quantization_error, apply_oversampled_lookahead_limiter, compute_loudness_metrics,
    decode_flac_stereo, decode_mp3_stereo, decode_ogg_vorbis_stereo, dequantize_pcm_to_f32,
    encode_mp3_stereo, encode_ogg_vorbis_stereo, encode_streaming_audio_bytes,
    quantize_stereo_with_dither, render_streaming_delivery_bundle, verify_flac_bytes,
    verify_mp3_bytes, verify_ogg_vorbis_bytes,
};
use unbound_daw_dsp::{DspNodeRegistry, RenderSeed, build_demo_project};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_temp_dir(label: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_m8_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn generate_stereo_sine(
    freq_l: f64,
    freq_r: f64,
    amp: f64,
    sr: u32,
    frames: usize,
) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f64 / f64::from(sr);
        left.push((amp * (TAU * freq_l * t).sin()) as f32);
        right.push((amp * (TAU * freq_r * t).sin()) as f32);
    }
    (left, right)
}

#[test]
fn pure_rust_ogg_vorbis_and_mp3_roundtrip_and_corruption_detection() {
    let sr = 48_000u32;
    let frames = 4_096usize;
    let (left, right) = generate_stereo_sine(440.0, 660.0, 0.45, sr, frames);

    let ogg_bytes = encode_ogg_vorbis_stereo(&left, &right, sr).expect("encode ogg vorbis");
    assert_eq!(&ogg_bytes[0..4], OGG_CAPTURE_PATTERN);
    let ogg_info = verify_ogg_vorbis_bytes(&ogg_bytes).expect("verify ogg vorbis");
    assert_eq!(ogg_info.channels, 2);
    assert_eq!(ogg_info.sample_rate_hz, sr);
    assert_eq!(ogg_info.total_frames, frames);

    let decoded_ogg = decode_ogg_vorbis_stereo(&ogg_bytes).expect("decode ogg vorbis");
    assert_eq!(decoded_ogg.left.len(), frames);
    let max_ogg_err = left
        .iter()
        .zip(decoded_ogg.left.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_ogg_err < 1e-3, "ogg max sample error {max_ogg_err}");

    let mut corrupted_ogg = ogg_bytes.clone();
    let mid = corrupted_ogg.len() / 2;
    corrupted_ogg[mid] ^= 0x5A;
    assert!(matches!(
        verify_ogg_vorbis_bytes(&corrupted_ogg),
        Err(DeliveryExportError::InvalidVorbisStream(_))
    ));

    let mp3_bytes =
        encode_mp3_stereo(&left, &right, sr, MP3_DEFAULT_BITRATE_KBPS).expect("encode mp3");
    assert_eq!(mp3_bytes[0], 0xFF);
    assert_eq!(mp3_bytes[1], 0xFB);
    let mp3_info = verify_mp3_bytes(&mp3_bytes).expect("verify mp3");
    assert_eq!(mp3_info.channels, 2);
    assert_eq!(mp3_info.sample_rate_hz, sr);
    assert_eq!(mp3_info.bitrate_kbps, MP3_DEFAULT_BITRATE_KBPS);
    assert_eq!(mp3_info.total_samples, frames);

    let decoded_mp3 = decode_mp3_stereo(&mp3_bytes).expect("decode mp3");
    assert_eq!(decoded_mp3.left.len(), frames);
    let max_mp3_err = left
        .iter()
        .zip(decoded_mp3.left.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_mp3_err < 0.05, "mp3 max sample error {max_mp3_err}");

    let mut corrupted_mp3 = mp3_bytes.clone();
    corrupted_mp3[0] = 0x00;
    assert!(matches!(
        verify_mp3_bytes(&corrupted_mp3),
        Err(DeliveryExportError::InvalidMp3Stream(_))
    ));
}

#[test]
fn oversampled_lookahead_true_peak_limiter_enforces_ceiling_without_clipping() {
    let sr = SampleRate::new(48_000).expect("valid sample rate");
    let frames = 24_000usize;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f64 / 48_000.0;
        let base = 0.96 * (TAU * 11_025.0 * t + 0.785).sin();
        let burst = if (6_000..7_000).contains(&i) {
            1.45 * (TAU * 2_000.0 * t).sin()
        } else {
            0.0
        };
        left.push((base + burst) as f32);
        right.push((base - burst) as f32);
    }

    let ceiling = -1.0;
    let res = apply_oversampled_lookahead_limiter(
        &left,
        &right,
        sr,
        TruePeakLimiterConfig::for_ceiling(ceiling),
    );
    assert!(res.pre_true_peak_dbtp > ceiling);
    assert!(
        res.post_true_peak_dbtp <= ceiling + 0.01,
        "post true peak {} exceeded ceiling {}",
        res.post_true_peak_dbtp,
        ceiling
    );
    assert!(res.max_gain_reduction_db > 0.5);
    assert_eq!(res.nan_inf_count, 0);
    assert_eq!(res.clip_sample_count, 0);
}

#[test]
fn tpdf_dithering_and_noise_shaping_reduce_correlation_and_shift_error_high() {
    let frames = 16_384usize;
    let (left, right) = generate_stereo_sine(997.0, 997.0, 0.00018, 48_000, frames);

    let (off_l, _) = quantize_stereo_with_dither(&left, &right, 16, DitherMode::Off, 42);
    let (tpdf_l, _) = quantize_stereo_with_dither(&left, &right, 16, DitherMode::Tpdf, 42);
    let (shaped_l, _) =
        quantize_stereo_with_dither(&left, &right, 16, DitherMode::TpdfNoiseShaped, 42);

    let off_f = dequantize_pcm_to_f32(&off_l, 16);
    let tpdf_f = dequantize_pcm_to_f32(&tpdf_l, 16);
    let shaped_f = dequantize_pcm_to_f32(&shaped_l, 16);

    let stats_off = analyze_quantization_error(&left, &off_f);
    let stats_tpdf = analyze_quantization_error(&left, &tpdf_f);
    let stats_shaped = analyze_quantization_error(&left, &shaped_f);

    assert!(
        stats_tpdf.signal_error_correlation.abs() < stats_off.signal_error_correlation.abs(),
        "tpdf corr {} should be smaller than un-dithered corr {}",
        stats_tpdf.signal_error_correlation,
        stats_off.signal_error_correlation
    );
    assert!(
        stats_shaped.high_freq_error_ratio > stats_tpdf.high_freq_error_ratio,
        "noise-shaped high-freq ratio {} should exceed flat tpdf {}",
        stats_shaped.high_freq_error_ratio,
        stats_tpdf.high_freq_error_ratio
    );
}

#[test]
fn streaming_delivery_presets_export_full_stem_bundle_and_certificates() {
    let project = build_demo_project().expect("build demo project");
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();
    let sr = SampleRate::new(48_000).expect("valid sr");

    let cases = [
        (
            "spotify_flac24",
            StreamingPlatformPreset::Spotify,
            StreamingDeliveryFormat::Flac24,
            DitherMode::Tpdf,
            SPOTIFY_TARGET_LUFS,
        ),
        (
            "apple_ogg",
            StreamingPlatformPreset::AppleMusic,
            StreamingDeliveryFormat::OggVorbis,
            DitherMode::Off,
            APPLE_MUSIC_TARGET_LUFS,
        ),
        (
            "club_mp3",
            StreamingPlatformPreset::Club,
            StreamingDeliveryFormat::Mp3,
            DitherMode::Off,
            CLUB_TARGET_LUFS,
        ),
    ];

    for (label, preset, format, dither_mode, expected_lufs) in cases {
        let dir = unique_temp_dir(label);
        let spec = StreamingDeliverySpec {
            mode: DeliveryExportMode::AllTracksAndMaster,
            format,
            preset,
            dither_mode,
            enable_true_peak_limiter: true,
            sample_rate: sr,
            start: SampleFrame::new(0),
            end: SampleFrame::new(48_000),
            seed: RenderSeed::new(2026),
            output_dir: dir.clone(),
            file_prefix: label.to_string(),
            write_certificates: true,
        };

        let result = render_streaming_delivery_bundle(&project, &spec, &registry, &assets)
            .expect("export bundle");
        assert!(result.certificate.all_passed);
        assert!((result.certificate.target_lufs - expected_lufs).abs() < 1e-6);
        assert_eq!(result.certificate.platform_badges.len(), 3);
        assert_eq!(result.certificate.files.len(), 1 + project.tracks.len());

        let json_path = result
            .json_certificate_path
            .as_ref()
            .expect("json certificate path");
        let md_path = result
            .markdown_certificate_path
            .as_ref()
            .expect("markdown certificate path");
        assert!(json_path.exists());
        assert!(md_path.exists());

        let json_text = fs::read_to_string(json_path).expect("read json cert");
        assert!(json_text.contains("\"master_metrics\""));
        assert!(json_text.contains("\"platform_badges\""));
        let md_text = fs::read_to_string(md_path).expect("read md cert");
        assert!(md_text.contains("商业母带与流媒体响度合规证书"));

        for entry in &result.certificate.files {
            let path = dir.join(&entry.file_name);
            let bytes = fs::read(&path).expect("read exported audio file");
            assert_eq!(sha256_hex(&bytes), entry.sha256_hex);
            assert!(entry.post_true_peak_dbtp <= preset.true_peak_ceiling_dbtp() + 0.05);
            match format {
                StreamingDeliveryFormat::Flac24 => {
                    let info = verify_flac_bytes(&bytes).expect("verify flac");
                    assert_eq!(info.bits_per_sample, 24);
                    let decoded = decode_flac_stereo(&bytes).expect("decode flac");
                    assert_eq!(decoded.left_f32.len(), 48_000);
                }
                StreamingDeliveryFormat::OggVorbis => {
                    let info = verify_ogg_vorbis_bytes(&bytes).expect("verify ogg");
                    assert_eq!(info.total_frames, 48_000);
                }
                StreamingDeliveryFormat::Mp3 => {
                    let info = verify_mp3_bytes(&bytes).expect("verify mp3");
                    assert_eq!(info.total_samples, 48_000);
                }
                _ => {}
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn streaming_bundle_validation_and_format_matrix_cover_all_formats() {
    let sr = SampleRate::new(48_000).expect("valid sr");
    let (left, right) = generate_stereo_sine(330.0, 550.0, 0.35, 48_000, 2_048);

    for fmt in StreamingDeliveryFormat::ALL {
        let bytes = encode_streaming_audio_bytes(&left, &right, sr, fmt, DitherMode::Tpdf, 7)
            .expect("encode format");
        assert!(!bytes.is_empty(), "empty bytes for {fmt:?}");
        match fmt {
            StreamingDeliveryFormat::WavPcm16
            | StreamingDeliveryFormat::WavPcm24
            | StreamingDeliveryFormat::WavFloat32 => {
                assert_eq!(&bytes[0..4], b"RIFF");
                assert_eq!(&bytes[8..12], b"WAVE");
                let mut reader =
                    hound::WavReader::new(std::io::Cursor::new(&bytes)).expect("decode wav bytes");
                let spec = reader.spec();
                assert_eq!(spec.channels, 2);
                assert_eq!(spec.sample_rate, sr.get());
                assert_eq!(spec.bits_per_sample, fmt.bits_per_sample());
                if fmt == StreamingDeliveryFormat::WavFloat32 {
                    let samples: Vec<f32> = reader
                        .samples::<f32>()
                        .map(|s| s.expect("f32 sample"))
                        .collect();
                    assert_eq!(samples.len(), 2_048 * 2);
                    assert!(samples.iter().any(|&s| s.abs() > 0.05));
                } else {
                    let samples: Vec<i32> = reader
                        .samples::<i32>()
                        .map(|s| s.expect("int sample"))
                        .collect();
                    assert_eq!(samples.len(), 2_048 * 2);
                    assert!(samples.iter().any(|&s| s != 0));
                }
            }
            StreamingDeliveryFormat::Flac16 | StreamingDeliveryFormat::Flac24 => {
                let info = verify_flac_bytes(&bytes).expect("verify flac");
                assert_eq!(info.channels, 2);
                assert_eq!(info.sample_rate, sr.get());
                assert_eq!(u16::from(info.bits_per_sample), fmt.bits_per_sample());
                let decoded = decode_flac_stereo(&bytes).expect("decode flac");
                assert_eq!(decoded.left_f32.len(), 2_048);
                assert!(decoded.left_f32.iter().any(|&s| s.abs() > 0.05));
            }
            StreamingDeliveryFormat::OggVorbis => {
                let info = verify_ogg_vorbis_bytes(&bytes).expect("verify ogg");
                assert_eq!(info.channels, 2);
                assert_eq!(info.sample_rate_hz, sr.get());
                assert_eq!(info.total_frames, 2_048);
            }
            StreamingDeliveryFormat::Mp3 => {
                let info = verify_mp3_bytes(&bytes).expect("verify mp3");
                assert_eq!(info.channels, 2);
                assert_eq!(info.sample_rate_hz, sr.get());
                assert_eq!(info.total_samples, 2_048);
            }
        }
    }

    let metrics = compute_loudness_metrics(&left, &right, sr);
    assert!(metrics.integrated_lufs.is_finite());
    assert!(metrics.short_term_max_lufs.is_finite());
    assert!(metrics.loudness_range_lu >= 0.0);

    let project = build_demo_project().expect("build demo project");
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();
    let dir = unique_temp_dir("rollback_invalid");
    let invalid_spec = StreamingDeliverySpec {
        mode: DeliveryExportMode::SelectedStems(Vec::new()),
        format: StreamingDeliveryFormat::WavPcm24,
        preset: StreamingPlatformPreset::Spotify,
        dither_mode: DitherMode::Tpdf,
        enable_true_peak_limiter: true,
        sample_rate: sr,
        start: SampleFrame::new(0),
        end: SampleFrame::new(4_096),
        seed: RenderSeed::new(1),
        output_dir: dir.clone(),
        file_prefix: "invalid_test".to_string(),
        write_certificates: true,
    };
    let err = render_streaming_delivery_bundle(&project, &invalid_spec, &registry, &assets)
        .expect_err("empty stem selection must fail");
    assert!(matches!(err, DeliveryExportError::EmptyStemSelection));
    let remaining = fs::read_dir(&dir).expect("read dir").count();
    assert_eq!(remaining, 0, "failed export must leave zero residual files");
    let _ = fs::remove_dir_all(&dir);
}
