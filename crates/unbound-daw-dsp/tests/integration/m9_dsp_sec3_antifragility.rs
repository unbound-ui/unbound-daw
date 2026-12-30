use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use unbound_daw_core::id::AudioAssetId;
use unbound_daw_dsp::delivery_export::{
    DeliveryAudioFormat, decode_flac_stereo, decode_mp3_stereo, decode_ogg_vorbis_stereo,
    encode_flac_stereo_f32, encode_mp3_stereo, encode_ogg_vorbis_stereo, encode_wav_stereo_bytes,
    verify_flac_bytes, verify_mp3_bytes, verify_ogg_vorbis_bytes,
};
use unbound_daw_dsp::{
    AudioClipLoadError, DeterministicRng, ReferenceWavImportConfig, RenderSeed, WavImportError,
    decode_audio_asset_wav, decode_audio_asset_wav_bytes, import_reference_wav, read_wav_stereo,
};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

fn unique_temp_dir(tag: &str) -> PathBuf {
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_sec3_{tag}_{pid}_{seq}"));
    let _ = fs::create_dir_all(&dir);
    dir
}

fn build_forged_wav_header(
    audio_format: u16,
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    declared_data_bytes: u32,
) -> Vec<u8> {
    let block_align = channels.saturating_mul(bits_per_sample / 8).max(1);
    let byte_rate = sample_rate.saturating_mul(u32::from(block_align));
    let riff_size = declared_data_bytes.saturating_add(36);
    let mut out = Vec::with_capacity(44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&audio_format.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&declared_data_bytes.to_le_bytes());
    out
}

fn build_float32_stereo_wav_bytes(sample_rate: u32, left: &[f32], right: &[f32]) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let data_bytes = (frames * 8) as u32;
    let mut out = build_forged_wav_header(3, 2, sample_rate, 32, data_bytes);
    for (&l, &r) in left.iter().zip(right.iter()) {
        out.extend_from_slice(&l.to_le_bytes());
        out.extend_from_slice(&r.to_le_bytes());
    }
    out
}

#[test]
fn forged_4gb_wav_header_rejected_fast_without_oom() {
    let dir = unique_temp_dir("forged_4gb");
    let pcm_path = dir.join("forged_pcm16_4gb.wav");
    let float_path = dir.join("forged_f32_4gb.wav");
    let bad_sr_path = dir.join("forged_bad_sr.wav");

    let pcm_bytes = build_forged_wav_header(1, 2, 48_000, 16, 0xFFFF_FFF8);
    let float_bytes = build_forged_wav_header(3, 2, 48_000, 32, 0xFFFF_FFF8);
    let bad_sr_bytes = build_forged_wav_header(1, 2, 1_000_000, 16, 16);

    assert_eq!(pcm_bytes.len(), 44);
    assert!(fs::write(&pcm_path, &pcm_bytes).is_ok());
    assert!(fs::write(&float_path, &float_bytes).is_ok());
    assert!(fs::write(&bad_sr_path, &bad_sr_bytes).is_ok());

    let warmup = read_wav_stereo(&pcm_path);
    assert!(warmup.is_err());

    let t0 = Instant::now();
    let res_pcm = read_wav_stereo(&pcm_path);
    let elapsed_pcm = t0.elapsed();
    assert!(res_pcm.is_err());
    assert!(
        elapsed_pcm < Duration::from_millis(5),
        "forged 4 GiB WAV took {:?}",
        elapsed_pcm
    );

    let t1 = Instant::now();
    let res_float = read_wav_stereo(&float_path);
    let elapsed_float = t1.elapsed();
    assert!(res_float.is_err());
    assert!(
        elapsed_float < Duration::from_millis(5),
        "forged 4 GiB float WAV took {:?}",
        elapsed_float
    );

    assert!(read_wav_stereo(&bad_sr_path).is_err());
    assert!(decode_audio_asset_wav(AudioAssetId::new(1), &pcm_path).is_err());
    assert!(import_reference_wav(&pcm_path, &ReferenceWavImportConfig::default()).is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn non_regular_file_and_oversized_file_rejected() {
    let dir = unique_temp_dir("non_regular");

    assert!(read_wav_stereo(&dir).is_err());
    assert!(decode_audio_asset_wav(AudioAssetId::new(2), &dir).is_err());
    assert!(import_reference_wav(&dir, &ReferenceWavImportConfig::default()).is_err());

    let oversized_path = dir.join("oversized.wav");
    let mut payload = build_forged_wav_header(1, 2, 48_000, 16, 400);
    payload.resize(512, 0);
    assert!(fs::write(&oversized_path, &payload).is_ok());

    let cfg = ReferenceWavImportConfig {
        max_bytes: 256,
        ..ReferenceWavImportConfig::default()
    };
    let err = import_reference_wav(&oversized_path, &cfg);
    assert!(matches!(err, Err(WavImportError::FileTooLarge { .. })));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn deterministic_fuzz_forged_wav_headers_2000_samples() {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x5EC3_0001));
    let dir = unique_temp_dir("fuzz_wav");
    let file_path = dir.join("case.wav");

    let formats = [1_u16, 3_u16, 0_u16, 6_u16, 0xFFFE_u16];
    let channels_pool = [0_u16, 1, 2, 4, 8, 16, u16::MAX];
    let sample_rates = [
        0_u32,
        100,
        7_999,
        8_000,
        44_100,
        48_000,
        192_000,
        192_001,
        u32::MAX,
    ];
    let bits_pool = [0_u16, 8, 16, 24, 32, 64];
    let data_lens = [
        0_u32,
        1,
        7,
        64,
        0x1000_0000,
        0x7FFF_FFFF,
        0xFFFF_FFF8,
        u32::MAX,
    ];

    for i in 0..2_048_usize {
        let mode = i % 4;
        let bytes = match mode {
            0 => {
                let fmt = formats[(rng.next_u64() as usize) % formats.len()];
                let ch = channels_pool[(rng.next_u64() as usize) % channels_pool.len()];
                let sr = sample_rates[(rng.next_u64() as usize) % sample_rates.len()];
                let bps = bits_pool[(rng.next_u64() as usize) % bits_pool.len()];
                let dlen = data_lens[(rng.next_u64() as usize) % data_lens.len()];
                build_forged_wav_header(fmt, ch, sr, bps, dlen)
            }
            1 => {
                let mut h = build_forged_wav_header(1, 2, 48_000, 16, 0xFFFF_FFE0);
                let extra = (rng.next_u64() as usize) % 64;
                for _ in 0..extra {
                    h.push((rng.next_u64() & 0xFF) as u8);
                }
                let cut = (rng.next_u64() as usize) % (h.len() + 1);
                h.truncate(cut);
                h
            }
            2 => {
                let mut h = build_forged_wav_header(3, 2, 48_000, 32, 0x8000_0000);
                let flips = 1 + ((rng.next_u64() as usize) % 6);
                for _ in 0..flips {
                    let idx = (rng.next_u64() as usize) % h.len();
                    h[idx] ^= (1_u8) << ((rng.next_u64() & 7) as u8);
                }
                h
            }
            _ => {
                let len = (rng.next_u64() as usize) % 128;
                let mut raw = Vec::with_capacity(len);
                for _ in 0..len {
                    raw.push((rng.next_u64() & 0xFF) as u8);
                }
                raw
            }
        };

        let _ = decode_audio_asset_wav_bytes(AudioAssetId::new((i + 10) as u64), &bytes);

        if i < 64 {
            assert!(fs::write(&file_path, &bytes).is_ok());
            let _ = read_wav_stereo(&file_path);
        }
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn deterministic_fuzz_float32_wav_nan_inf_2000_samples() {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x5EC3_0002));
    let dir = unique_temp_dir("fuzz_nan_inf");
    let file_path = dir.join("non_finite.wav");

    let bad_values = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::from_bits(0x7FC0_0001),
        f32::from_bits(0x7F80_0001),
        f32::from_bits(0xFFC0_1234),
    ];

    for i in 0..2_048_usize {
        let frames = 4 + ((rng.next_u64() as usize) % 28);
        let mut left = vec![0.125_f32; frames];
        let mut right = vec![-0.125_f32; frames];
        let target_frame = (rng.next_u64() as usize) % frames;
        let bad = bad_values[(rng.next_u64() as usize) % bad_values.len()];
        if (rng.next_u64() & 1) == 0 {
            left[target_frame] = bad;
        } else {
            right[target_frame] = bad;
        }

        let wav = build_float32_stereo_wav_bytes(48_000, &left, &right);
        let res = decode_audio_asset_wav_bytes(AudioAssetId::new((i + 10_000) as u64), &wav);
        assert!(matches!(
            res,
            Err(AudioClipLoadError::NonFiniteSample { .. })
        ));

        if i < 64 {
            assert!(fs::write(&file_path, &wav).is_ok());
            assert!(read_wav_stereo(&file_path).is_err());
            let cfg = ReferenceWavImportConfig {
                min_duration_secs: 0.0001,
                ..ReferenceWavImportConfig::default()
            };
            assert!(import_reference_wav(&file_path, &cfg).is_err());
        }
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn deterministic_fuzz_flac_truncated_and_corrupted_2000_samples() {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x5EC3_0003));
    let left: Vec<f32> = (0..256).map(|i| ((i as f32) * 0.05).sin() * 0.5).collect();
    let right: Vec<f32> = (0..256).map(|i| ((i as f32) * 0.07).cos() * 0.5).collect();
    let valid_16 = encode_flac_stereo_f32(&left, &right, 48_000, 16)
        .unwrap_or_else(|e| panic!("valid 16-bit flac encode failed: {e}"));
    let valid_24 = encode_flac_stereo_f32(&left, &right, 48_000, 24)
        .unwrap_or_else(|e| panic!("valid 24-bit flac encode failed: {e}"));

    assert!(decode_flac_stereo(&valid_16).is_ok());
    assert!(verify_flac_bytes(&valid_24).is_ok());

    let mut forged_huge = valid_16.clone();
    if let Some(packed_slice) = forged_huge.get_mut(18..26) {
        let mut packed = u64::from_be_bytes([
            packed_slice[0],
            packed_slice[1],
            packed_slice[2],
            packed_slice[3],
            packed_slice[4],
            packed_slice[5],
            packed_slice[6],
            packed_slice[7],
        ]);
        packed = (packed & !0x0F_FFFF_FFFF) | 0x0F_FFFF_FFFF;
        packed_slice.copy_from_slice(&packed.to_be_bytes());
    }
    assert!(decode_flac_stereo(&forged_huge).is_err());

    for i in 0..2_048_usize {
        let base = if (i & 1) == 0 { &valid_16 } else { &valid_24 };
        let mutated = match i % 4 {
            0 => {
                let cut = (rng.next_u64() as usize) % base.len();
                base[..cut].to_vec()
            }
            1 => {
                let mut buf = base.clone();
                let flips = 1 + ((rng.next_u64() as usize) % 8);
                for _ in 0..flips {
                    let idx = (rng.next_u64() as usize) % buf.len();
                    buf[idx] ^= (rng.next_u64() & 0xFF) as u8;
                }
                buf
            }
            2 => {
                let mut buf = base[..base.len().min(64)].to_vec();
                let idx = (rng.next_u64() as usize) % buf.len();
                buf[idx] = 0xFF;
                buf
            }
            _ => {
                let len = (rng.next_u64() as usize) % 160;
                let mut raw = Vec::with_capacity(len);
                for _ in 0..len {
                    raw.push((rng.next_u64() & 0xFF) as u8);
                }
                raw
            }
        };
        let _ = decode_flac_stereo(&mutated);
        let _ = verify_flac_bytes(&mutated);
    }
}

#[test]
fn deterministic_fuzz_mp3_truncated_and_corrupted_2000_samples() {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x5EC3_0004));
    let left: Vec<f32> = (0..256).map(|i| ((i as f32) * 0.04).sin() * 0.6).collect();
    let right: Vec<f32> = (0..256).map(|i| ((i as f32) * 0.06).cos() * 0.6).collect();
    let valid_mp3 = encode_mp3_stereo(&left, &right, 48_000, 320)
        .unwrap_or_else(|e| panic!("valid mp3 encode failed: {e}"));

    assert!(decode_mp3_stereo(&valid_mp3).is_ok());
    assert!(verify_mp3_bytes(&valid_mp3).is_ok());

    for i in 0..2_048_usize {
        let mutated = match i % 4 {
            0 => {
                let cut = (rng.next_u64() as usize) % valid_mp3.len();
                valid_mp3[..cut].to_vec()
            }
            1 => {
                let mut buf = valid_mp3.clone();
                let flips = 1 + ((rng.next_u64() as usize) % 8);
                for _ in 0..flips {
                    let idx = (rng.next_u64() as usize) % buf.len();
                    buf[idx] ^= (rng.next_u64() & 0xFF) as u8;
                }
                buf
            }
            2 => {
                let mut buf = valid_mp3.clone();
                if let Some(cnt) = buf.get_mut(12..14) {
                    cnt.copy_from_slice(&u16::MAX.to_le_bytes());
                }
                let cut = 4 + ((rng.next_u64() as usize) % buf.len().saturating_sub(4).max(1));
                buf.truncate(cut);
                buf
            }
            _ => {
                let len = (rng.next_u64() as usize) % 160;
                let mut raw = Vec::with_capacity(len);
                for _ in 0..len {
                    raw.push((rng.next_u64() & 0xFF) as u8);
                }
                raw
            }
        };
        let _ = decode_mp3_stereo(&mutated);
        let _ = verify_mp3_bytes(&mutated);
    }
}

#[test]
fn deterministic_fuzz_vorbis_truncated_and_corrupted_2000_samples() {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x5EC3_0005));
    let left: Vec<f32> = (0..256).map(|i| ((i as f32) * 0.03).sin() * 0.5).collect();
    let right: Vec<f32> = (0..256).map(|i| ((i as f32) * 0.05).cos() * 0.5).collect();
    let valid_ogg = encode_ogg_vorbis_stereo(&left, &right, 48_000)
        .unwrap_or_else(|e| panic!("valid vorbis encode failed: {e}"));

    assert!(decode_ogg_vorbis_stereo(&valid_ogg).is_ok());
    assert!(verify_ogg_vorbis_bytes(&valid_ogg).is_ok());

    for i in 0..2_048_usize {
        let mutated = match i % 4 {
            0 => {
                let cut = (rng.next_u64() as usize) % valid_ogg.len();
                valid_ogg[..cut].to_vec()
            }
            1 => {
                let mut buf = valid_ogg.clone();
                let flips = 1 + ((rng.next_u64() as usize) % 8);
                for _ in 0..flips {
                    let idx = (rng.next_u64() as usize) % buf.len();
                    buf[idx] ^= (rng.next_u64() & 0xFF) as u8;
                }
                buf
            }
            2 => {
                let mut buf = valid_ogg[..valid_ogg.len().min(96)].to_vec();
                if let Some(seg) = buf.get_mut(26) {
                    *seg = 255;
                }
                buf
            }
            _ => {
                let len = (rng.next_u64() as usize) % 160;
                let mut raw = Vec::with_capacity(len);
                for _ in 0..len {
                    raw.push((rng.next_u64() & 0xFF) as u8);
                }
                raw
            }
        };
        let _ = decode_ogg_vorbis_stereo(&mutated);
        let _ = verify_ogg_vorbis_bytes(&mutated);
    }
}

#[test]
fn stem_exporter_rejects_flac_format_in_wav_encoder_without_panic() {
    let sr = unbound_daw_core::timebase::SampleRate::new(48_000)
        .unwrap_or_else(|e| panic!("sample rate failed: {e}"));
    let left = [0.0_f32; 16];
    let right = [0.0_f32; 16];
    assert!(encode_wav_stereo_bytes(&left, &right, sr, DeliveryAudioFormat::Flac16).is_err());
    assert!(encode_wav_stereo_bytes(&left, &right, sr, DeliveryAudioFormat::Flac24).is_err());
    assert!(encode_wav_stereo_bytes(&left, &right, sr, DeliveryAudioFormat::WavPcm16).is_ok());
    assert!(encode_wav_stereo_bytes(&left, &right, sr, DeliveryAudioFormat::WavPcm24).is_ok());
    assert!(encode_wav_stereo_bytes(&left, &right, sr, DeliveryAudioFormat::WavFloat32).is_ok());
}

#[test]
fn scoped_production_files_are_panic_and_unsafe_free() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let files = [
        "src/offline.rs",
        "src/audio_clip.rs",
        "src/wav_import.rs",
        "src/delivery_export/flac_codec.rs",
        "src/delivery_export/mp3_codec.rs",
        "src/delivery_export/vorbis_codec.rs",
        "src/delivery_export/stem_exporter.rs",
    ];
    let forbidden = [
        ".unwrap(",
        ".expect(",
        "unreachable!(",
        "panic!(",
        "unsafe ",
        "unsafe{",
        "extern ",
    ];

    for rel in files {
        let full = manifest_dir.join(rel);
        let src = fs::read_to_string(&full)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", full.display()));
        for token in forbidden {
            assert!(
                !src.contains(token),
                "forbidden token `{token}` found in {rel}"
            );
        }
    }
}
