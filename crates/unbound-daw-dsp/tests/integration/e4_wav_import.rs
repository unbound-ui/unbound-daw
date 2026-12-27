use std::f64::consts::TAU;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hound::{SampleFormat, WavSpec, WavWriter};
use unbound_daw_core::audio_to_patch::ReferenceWavSampleFormat;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    ReferenceWavImportConfig, WavImportError, import_reference_wav, resample_mono_sinc,
};

static TEST_FILE_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_wav_path(tag: &str) -> PathBuf {
    let seq = TEST_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir().join(format!("unbound_daw_e4_wav_{tag}_{pid}_{seq}.wav"))
}

#[allow(clippy::too_many_arguments)]
fn write_sine_wav(
    path: &Path,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
    sample_format: SampleFormat,
    duration_secs: f64,
    freq_hz: f64,
    amplitude: f64,
) {
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample,
        sample_format,
    };
    let mut writer = WavWriter::create(path, spec).unwrap();
    let total_frames = (duration_secs * f64::from(sample_rate)).round() as usize;
    for frame in 0..total_frames {
        let t = (frame as f64) / f64::from(sample_rate);
        let base = (TAU * freq_hz * t).sin() * amplitude;
        for ch in 0..channels {
            let scale = if ch.is_multiple_of(2) { 1.0 } else { 0.5 };
            let v = (base * scale).clamp(-1.0, 1.0);
            match (sample_format, bits_per_sample) {
                (SampleFormat::Int, 8) => {
                    writer.write_sample((v * 127.0).round() as i8).unwrap();
                }
                (SampleFormat::Int, 16) => {
                    writer.write_sample((v * 32_767.0).round() as i16).unwrap();
                }
                (SampleFormat::Int, 24) => {
                    writer
                        .write_sample((v * 8_388_607.0).round() as i32)
                        .unwrap();
                }
                (SampleFormat::Int, 32) => {
                    writer
                        .write_sample((v * 2_147_483_647.0).round() as i32)
                        .unwrap();
                }
                (SampleFormat::Float, 32) => {
                    writer.write_sample(v as f32).unwrap();
                }
                _ => panic!("unsupported test format"),
            }
        }
    }
    writer.finalize().unwrap();
}

#[test]
fn decodes_pcm8_pcm16_pcm24_pcm32_and_float32_accurately() {
    let cases = [
        (
            "pcm8",
            SampleFormat::Int,
            8u16,
            ReferenceWavSampleFormat::Pcm8,
        ),
        (
            "pcm16",
            SampleFormat::Int,
            16u16,
            ReferenceWavSampleFormat::Pcm16,
        ),
        (
            "pcm24",
            SampleFormat::Int,
            24u16,
            ReferenceWavSampleFormat::Pcm24,
        ),
        (
            "pcm32",
            SampleFormat::Int,
            32u16,
            ReferenceWavSampleFormat::Pcm32,
        ),
        (
            "f32",
            SampleFormat::Float,
            32u16,
            ReferenceWavSampleFormat::Float32,
        ),
    ];

    let config = ReferenceWavImportConfig::default();
    for (tag, fmt, bits, expected_fmt) in cases {
        let path = temp_wav_path(tag);
        write_sine_wav(&path, 48_000, 1, bits, fmt, 0.25, 440.0, 0.5);
        let imported = import_reference_wav(&path, &config).unwrap();
        let _ = fs::remove_file(&path);

        assert_eq!(imported.meta.sample_format, expected_fmt);
        assert_eq!(imported.meta.bits_per_sample, bits);
        assert_eq!(imported.meta.original_channels, 1);
        assert!(!imported.meta.downmixed_to_mono);
        assert!(!imported.meta.resampled);
        assert!(!imported.meta.truncated);
        assert_eq!(imported.meta.analysis_sample_rate_hz, 48_000);
        assert_eq!(imported.mono_samples.len(), 12_000);
        assert!((imported.meta.peak_dbfs - (-6.02)).abs() < 0.35);
        assert!(imported.meta.detailed_report.acoustic_features.is_some());
    }
}

#[test]
fn downmixes_stereo_and_multichannel_to_mono_deterministically() {
    let path = temp_wav_path("quad");
    let spec = WavSpec {
        channels: 4,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    let mut writer = WavWriter::create(&path, spec).unwrap();
    let frames = 4_800usize;
    for i in 0..frames {
        let phase = (TAU * 330.0 * (i as f64) / 48_000.0).sin() as f32;
        writer.write_sample(0.8 * phase).unwrap();
        writer.write_sample(0.4 * phase).unwrap();
        writer.write_sample(0.2 * phase).unwrap();
        writer.write_sample(0.2 * phase).unwrap();
    }
    writer.finalize().unwrap();

    let imported = import_reference_wav(&path, &ReferenceWavImportConfig::default()).unwrap();
    let _ = fs::remove_file(&path);

    assert!(imported.meta.downmixed_to_mono);
    assert_eq!(imported.meta.original_channels, 4);
    assert_eq!(imported.mono_samples.len(), frames);
    for (i, &sample) in imported.mono_samples.iter().enumerate() {
        let phase = (TAU * 330.0 * (i as f64) / 48_000.0).sin() as f32;
        let expected = 0.4 * phase;
        assert!((sample - expected).abs() < 1e-5);
    }
}

#[test]
fn resamples_44100_and_96000_to_48000_deterministically() {
    let config = ReferenceWavImportConfig {
        target_sample_rate: SampleRate::new(48_000).unwrap(),
        ..ReferenceWavImportConfig::default()
    };

    for (tag, src_rate) in [("44k1", 44_100u32), ("96k", 96_000u32)] {
        let path = temp_wav_path(tag);
        write_sine_wav(&path, src_rate, 2, 16, SampleFormat::Int, 0.25, 440.0, 0.6);

        let first = import_reference_wav(&path, &config).unwrap();
        let second = import_reference_wav(&path, &config).unwrap();
        let _ = fs::remove_file(&path);

        assert!(first.meta.resampled);
        assert!(first.meta.downmixed_to_mono);
        assert_eq!(first.meta.original_sample_rate_hz, src_rate);
        assert_eq!(first.meta.analysis_sample_rate_hz, 48_000);
        assert_eq!(first.mono_samples.len(), 12_000);

        let bits_a: Vec<u32> = first.mono_samples.iter().map(|s| s.to_bits()).collect();
        let bits_b: Vec<u32> = second.mono_samples.iter().map(|s| s.to_bits()).collect();
        assert_eq!(bits_a, bits_b);
        assert_eq!(first.meta.detailed_report, second.meta.detailed_report);
    }

    let dc = vec![0.5_f32; 4410];
    let resampled_dc = resample_mono_sinc(&dc, 44_100, 48_000);
    assert_eq!(resampled_dc.len(), 4800);
    for &sample in &resampled_dc[16..resampled_dc.len() - 16] {
        assert!((sample - 0.5).abs() < 1e-4);
    }
}

#[test]
fn rejects_oversized_short_long_silent_nan_invalid_channels_and_corrupt_wavs() {
    let short_path = temp_wav_path("short");
    write_sine_wav(
        &short_path,
        48_000,
        1,
        16,
        SampleFormat::Int,
        0.01,
        440.0,
        0.5,
    );
    let err = import_reference_wav(&short_path, &ReferenceWavImportConfig::default()).unwrap_err();
    let _ = fs::remove_file(&short_path);
    assert!(matches!(err, WavImportError::DurationTooShort { .. }));

    let long_path = temp_wav_path("long");
    write_sine_wav(
        &long_path,
        48_000,
        1,
        16,
        SampleFormat::Int,
        1.0,
        440.0,
        0.5,
    );
    let strict_cfg = ReferenceWavImportConfig {
        max_duration_secs: 0.25,
        truncate_on_duration_exceeded: false,
        ..ReferenceWavImportConfig::default()
    };
    let err = import_reference_wav(&long_path, &strict_cfg).unwrap_err();
    assert!(matches!(err, WavImportError::DurationExceeded { .. }));

    let trunc_cfg = ReferenceWavImportConfig {
        max_duration_secs: 0.25,
        truncate_on_duration_exceeded: true,
        ..ReferenceWavImportConfig::default()
    };
    let truncated = import_reference_wav(&long_path, &trunc_cfg).unwrap();
    assert!(truncated.meta.truncated);
    assert_eq!(truncated.mono_samples.len(), 12_000);

    let tiny_bytes_cfg = ReferenceWavImportConfig {
        max_bytes: 128,
        ..ReferenceWavImportConfig::default()
    };
    let size_err = import_reference_wav(&long_path, &tiny_bytes_cfg).unwrap_err();
    let _ = fs::remove_file(&long_path);
    assert!(matches!(size_err, WavImportError::FileTooLarge { .. }));

    let silent_path = temp_wav_path("silent");
    write_sine_wav(
        &silent_path,
        48_000,
        1,
        16,
        SampleFormat::Int,
        0.2,
        440.0,
        0.0,
    );
    let silent_err =
        import_reference_wav(&silent_path, &ReferenceWavImportConfig::default()).unwrap_err();
    let _ = fs::remove_file(&silent_path);
    assert!(matches!(silent_err, WavImportError::SilentAudio { .. }));

    let nan_path = temp_wav_path("nan");
    let spec = WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    let mut writer = WavWriter::create(&nan_path, spec).unwrap();
    for i in 0..4_800 {
        if i == 123 {
            writer.write_sample(f32::NAN).unwrap();
        } else {
            writer.write_sample(0.25_f32).unwrap();
        }
    }
    writer.finalize().unwrap();
    let nan_err =
        import_reference_wav(&nan_path, &ReferenceWavImportConfig::default()).unwrap_err();
    let _ = fs::remove_file(&nan_path);
    assert!(matches!(
        nan_err,
        WavImportError::NonFiniteSample {
            frame: 123,
            channel: 0
        }
    ));

    let nine_ch_path = temp_wav_path("9ch");
    write_sine_wav(
        &nine_ch_path,
        48_000,
        9,
        16,
        SampleFormat::Int,
        0.1,
        440.0,
        0.5,
    );
    let ch_err =
        import_reference_wav(&nine_ch_path, &ReferenceWavImportConfig::default()).unwrap_err();
    let _ = fs::remove_file(&nine_ch_path);
    assert!(matches!(
        ch_err,
        WavImportError::UnsupportedChannels { channels: 9, .. }
    ));

    let low_sr_path = temp_wav_path("low_sr");
    write_sine_wav(
        &low_sr_path,
        4_000,
        1,
        16,
        SampleFormat::Int,
        0.2,
        440.0,
        0.5,
    );
    let sr_err =
        import_reference_wav(&low_sr_path, &ReferenceWavImportConfig::default()).unwrap_err();
    let _ = fs::remove_file(&low_sr_path);
    assert!(matches!(
        sr_err,
        WavImportError::UnsupportedSampleRate {
            sample_rate_hz: 4_000,
            ..
        }
    ));

    let corrupt_path = temp_wav_path("corrupt");
    let mut file = File::create(&corrupt_path).unwrap();
    file.write_all(b"NOT_A_VALID_RIFF_WAV_PAYLOAD").unwrap();
    drop(file);
    let corrupt_err =
        import_reference_wav(&corrupt_path, &ReferenceWavImportConfig::default()).unwrap_err();
    let _ = fs::remove_file(&corrupt_path);
    assert!(matches!(corrupt_err, WavImportError::InvalidWav(_)));
}
