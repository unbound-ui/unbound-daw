use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use hound::WavReader;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::sha256_hex;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::delivery_export::{
    DEFAULT_TRUE_PEAK_CEILING_DBTP, DeliveryAudioFormat, DeliveryExportMode, DeliveryExportSpec,
    FLAC_DEFAULT_BLOCK_SIZE, FLAC_STREAM_MARKER, LoudnessNormalizationTarget, atomic_write_bytes,
    decode_flac_stereo, encode_flac_stereo_f32, encode_flac_stereo_pcm, normalize_stereo_loudness,
    render_delivery_export, verify_flac_bytes,
};
use unbound_daw_dsp::telemetry::analyze_stereo_slices_detailed;
use unbound_daw_dsp::{DspNodeRegistry, RenderSeed, build_demo_project};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_test_dir(label: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_delivery_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn generate_sine_stereo(
    frames: usize,
    sample_rate_hz: u32,
    freq_l: f32,
    freq_r: f32,
    amp: f32,
) -> (Vec<f32>, Vec<f32>) {
    let sr = sample_rate_hz as f32;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / sr;
        left.push((TAU * freq_l * t).sin() * amp);
        right.push((TAU * freq_r * t).sin() * amp);
    }
    (left, right)
}

#[test]
fn flac_roundtrip_16bit_and_24bit_lossless_and_crc_checks() {
    let total_frames = FLAC_DEFAULT_BLOCK_SIZE + 513;
    let mut left_16 = Vec::with_capacity(total_frames);
    let mut right_16 = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        if i < FLAC_DEFAULT_BLOCK_SIZE {
            let v = (((i as i32 * 97) % 65_000) - 32_500) as i16;
            left_16.push(i32::from(v));
            right_16.push(i32::from(v.saturating_neg()));
        } else {
            left_16.push(1234);
            right_16.push(-5678);
        }
    }

    let bytes_16 = encode_flac_stereo_pcm(&left_16, &right_16, 48_000, 16).expect("encode 16-bit");
    assert_eq!(&bytes_16[..4], &FLAC_STREAM_MARKER);
    let decoded_16 = decode_flac_stereo(&bytes_16).expect("decode 16-bit");
    assert_eq!(decoded_16.stream_info.sample_rate, 48_000);
    assert_eq!(decoded_16.stream_info.channels, 2);
    assert_eq!(decoded_16.stream_info.bits_per_sample, 16);
    assert_eq!(decoded_16.stream_info.total_samples, total_frames as u64);
    assert_eq!(decoded_16.left_i32, left_16);
    assert_eq!(decoded_16.right_i32, right_16);

    let mut bad_crc16 = bytes_16.clone();
    let last_idx = bad_crc16.len() - 1;
    bad_crc16[last_idx] ^= 0x01;
    assert!(verify_flac_bytes(&bad_crc16).is_err());

    let mut bad_crc8 = bytes_16;
    bad_crc8[42 + 6] ^= 0x01;
    assert!(verify_flac_bytes(&bad_crc8).is_err());

    let mut left_24 = Vec::with_capacity(1024);
    let mut right_24 = Vec::with_capacity(1024);
    for i in 0..1024 {
        let val = (i * 16_383) - 8_000_000;
        left_24.push(val.clamp(-8_388_608, 8_388_607));
        right_24.push((-val).clamp(-8_388_608, 8_388_607));
    }
    let bytes_24 = encode_flac_stereo_pcm(&left_24, &right_24, 44_100, 24).expect("encode 24-bit");
    let decoded_24 = decode_flac_stereo(&bytes_24).expect("decode 24-bit");
    assert_eq!(decoded_24.stream_info.bits_per_sample, 24);
    assert_eq!(decoded_24.left_i32, left_24);
    assert_eq!(decoded_24.right_i32, right_24);

    let (fl, fr) = generate_sine_stereo(2048, 48_000, 440.0, 660.0, 0.5);
    let flac_f32 = encode_flac_stereo_f32(&fl, &fr, 48_000, 24).expect("encode f32 flac");
    let info = verify_flac_bytes(&flac_f32).expect("verify f32 flac");
    assert_eq!(info.total_samples, 2048);
}

#[test]
fn loudness_normalization_hits_target_and_respects_true_peak_ceiling() {
    let sr = SampleRate::new(48_000).expect("valid sample rate");
    let (mut left, right) = generate_sine_stereo(48_000 * 2, 48_000, 440.0, 440.0, 0.08);
    for s in &mut left {
        *s += 0.05;
    }

    let target_lufs = -14.0;
    let ceiling_dbtp = -1.0;
    let result = normalize_stereo_loudness(
        &left,
        &right,
        sr,
        LoudnessNormalizationTarget::StreamingMinus14,
        ceiling_dbtp,
    );

    assert!(result.pre_lufs < target_lufs - 3.0);
    assert!(
        (result.post_lufs - target_lufs).abs() < 1.0,
        "post_lufs={} target={}",
        result.post_lufs,
        target_lufs
    );
    assert!(
        result.post_true_peak_dbtp <= ceiling_dbtp + 1e-3,
        "post_tp={} ceiling={}",
        result.post_true_peak_dbtp,
        ceiling_dbtp
    );
    assert_eq!(result.nan_inf_count, 0);
    assert_eq!(result.clip_sample_count, 0);
    assert!(result.dc_offset_l.abs() < 1e-5);
    assert!(result.dc_offset_r.abs() < 1e-5);

    let (loud_l, loud_r) = generate_sine_stereo(48_000 * 2, 48_000, 1000.0, 1000.0, 1.35);
    let limited = normalize_stereo_loudness(
        &loud_l,
        &loud_r,
        sr,
        LoudnessNormalizationTarget::ReleaseMinus9,
        -1.0,
    );
    assert!(limited.post_true_peak_dbtp <= -1.0 + 1e-3);
    assert_eq!(limited.clip_sample_count, 0);
    assert_eq!(limited.nan_inf_count, 0);
}

#[test]
fn stem_batch_export_wav_flac_and_manifest_are_complete_and_non_silent() {
    let dir = unique_test_dir("stems");
    let project = build_demo_project().expect("demo project");
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();
    let sr = SampleRate::new(48_000).expect("sample rate");

    let spec = DeliveryExportSpec {
        mode: DeliveryExportMode::AllTracksAndMaster,
        format: DeliveryAudioFormat::Flac24,
        sample_rate: sr,
        start: SampleFrame::new(0),
        end: SampleFrame::new(48_000 * 2),
        seed: RenderSeed::new(42),
        loudness_target: LoudnessNormalizationTarget::StreamingMinus14,
        true_peak_ceiling_dbtp: DEFAULT_TRUE_PEAK_CEILING_DBTP,
        output_dir: dir.clone(),
        file_prefix: "release_v1".to_string(),
        write_manifest: true,
    };

    let report = render_delivery_export(&project, &spec, &registry, &assets).expect("export flac");
    assert!(report.all_passed);
    assert_eq!(report.files.len(), project.tracks.len() + 1);

    let manifest_path = report.manifest_path.clone().expect("manifest path");
    assert!(manifest_path.exists());
    let manifest_text = fs::read_to_string(&manifest_path).expect("read manifest");
    assert!(manifest_text.contains("\"project_name\""));
    assert!(manifest_text.contains("\"sha256_hex\""));
    assert!(manifest_text.contains("\"all_passed\": true"));

    for entry in &report.files {
        let path = dir.join(&entry.file_name);
        assert!(path.exists(), "missing exported file {}", path.display());
        let bytes = fs::read(&path).expect("read exported file");
        assert_eq!(bytes.len() as u64, entry.byte_size);
        assert_eq!(sha256_hex(&bytes), entry.sha256_hex);
        assert!(entry.passed);
        assert_eq!(entry.nan_inf_count, 0);
        assert_eq!(entry.clip_sample_count, 0);
        assert!(entry.post_true_peak_dbtp <= DEFAULT_TRUE_PEAK_CEILING_DBTP + 1e-3);

        let decoded = decode_flac_stereo(&bytes).expect("decode exported flac");
        assert_eq!(decoded.stream_info.sample_rate, 48_000);
        assert_eq!(decoded.stream_info.bits_per_sample, 24);
        let acoustic = analyze_stereo_slices_detailed(&decoded.left_f32, &decoded.right_f32, sr);
        assert!(
            acoustic.core.peak_abs > 1e-4,
            "exported file {} appears silent",
            entry.file_name
        );
    }

    let wav_spec = DeliveryExportSpec {
        mode: DeliveryExportMode::MasterMix,
        format: DeliveryAudioFormat::WavPcm24,
        file_prefix: "master_check".to_string(),
        ..spec
    };
    let wav_report =
        render_delivery_export(&project, &wav_spec, &registry, &assets).expect("export wav");
    assert_eq!(wav_report.files.len(), 1);
    let wav_path = dir.join(&wav_report.files[0].file_name);
    let reader = WavReader::open(&wav_path).expect("open exported wav");
    assert_eq!(reader.spec().channels, 2);
    assert_eq!(reader.spec().sample_rate, 48_000);
    assert_eq!(reader.spec().bits_per_sample, 24);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn invalid_delivery_export_specs_fail_fast_and_atomic_write_leaves_no_tmp() {
    let dir = unique_test_dir("failfast");
    let project = build_demo_project().expect("demo project");
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();
    let sr = SampleRate::new(48_000).expect("sample rate");

    let base = DeliveryExportSpec {
        mode: DeliveryExportMode::MasterMix,
        format: DeliveryAudioFormat::WavFloat32,
        sample_rate: sr,
        start: SampleFrame::new(0),
        end: SampleFrame::new(4800),
        seed: RenderSeed::new(7),
        loudness_target: LoudnessNormalizationTarget::Bypass,
        true_peak_ceiling_dbtp: -1.0,
        output_dir: dir.clone(),
        file_prefix: "ok".to_string(),
        write_manifest: false,
    };

    let bad_range = DeliveryExportSpec {
        start: SampleFrame::new(100),
        end: SampleFrame::new(100),
        ..base.clone()
    };
    assert!(bad_range.validate().is_err());

    let bad_ceiling = DeliveryExportSpec {
        true_peak_ceiling_dbtp: 0.5,
        ..base.clone()
    };
    assert!(bad_ceiling.validate().is_err());

    let nan_lufs = DeliveryExportSpec {
        loudness_target: LoudnessNormalizationTarget::CustomLufs(f64::NAN),
        ..base.clone()
    };
    assert!(nan_lufs.validate().is_err());

    let empty_stems = DeliveryExportSpec {
        mode: DeliveryExportMode::SelectedStems(Vec::new()),
        ..base.clone()
    };
    assert!(empty_stems.validate().is_err());

    let bad_prefix = DeliveryExportSpec {
        file_prefix: "bad/prefix".to_string(),
        ..base.clone()
    };
    assert!(bad_prefix.validate().is_err());

    let unknown_track = DeliveryExportSpec {
        mode: DeliveryExportMode::SelectedStems(vec![TrackId::new(999_999)]),
        ..base
    };
    assert!(render_delivery_export(&project, &unknown_track, &registry, &assets).is_err());

    let target = dir.join("atomic_payload.bin");
    atomic_write_bytes(&target, b"first-version").expect("first write");
    atomic_write_bytes(&target, b"second-version").expect("second write");
    assert_eq!(fs::read(&target).expect("read target"), b"second-version");

    let leftovers: Vec<_> = fs::read_dir(&dir)
        .expect("read dir")
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
        .collect();
    assert!(leftovers.is_empty());

    let _ = fs::remove_dir_all(&dir);
}
