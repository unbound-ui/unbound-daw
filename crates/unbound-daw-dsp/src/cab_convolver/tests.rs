use std::f64::consts::TAU;
use std::io::Cursor;

use assert_no_alloc::assert_no_alloc;
use hound::{SampleFormat, WavSpec, WavWriter};

use crate::DeterministicRng;
use crate::RenderSeed;

use super::{
    CAB_BLOCK_SIZE, CAB_FFT_SIZE, CAB_PREVIEW_POINTS, CabConvolverError, CabModel, CabRadix2Fft,
    Complex, DualMicSpec, HOT_SWAP_CROSSFADE_SAMPLES, MAX_PARTITIONS, MAX_WAV_IR_BYTES, MicModel,
    MicPlacementSpec, PartitionedCabConvolver, PartitionedIrSpectrum,
    StereoPartitionedCabConvolver, WavIrLoadConfig, load_user_wav_ir_bytes,
    synthesize_dual_mic_cab_ir,
};

fn naive_time_domain_convolve(signal: &[f64], ir: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0f64; signal.len()];
    for (n, dst) in out.iter_mut().enumerate() {
        let max_k = n.min(ir.len().saturating_sub(1));
        let mut acc = 0.0f64;
        for k in 0..=max_k {
            acc += signal[n - k] * ir[k];
        }
        *dst = acc;
    }
    out
}

fn spectral_centroid_hz(ir: &[f64], sample_rate_hz: u32) -> f64 {
    let fft_size = ir.len().next_power_of_two().max(2048);
    let fft = match CabRadix2Fft::new(fft_size) {
        Ok(f) => f,
        Err(e) => panic!("fft init failed: {e}"),
    };
    let mut scratch = vec![Complex::ZERO; fft_size];
    let mut bins = vec![Complex::ZERO; fft.spectrum_bins()];
    fft.real_forward_into(ir, &mut scratch, &mut bins);

    let bin_hz = f64::from(sample_rate_hz) / (fft_size as f64);
    let mut num = 0.0f64;
    let mut den = 0.0f64;
    for (k, bin) in bins.iter().enumerate() {
        let power = bin.norm_sq();
        num += (k as f64) * bin_hz * power;
        den += power;
    }
    if den > 1e-18 { num / den } else { 0.0 }
}

fn band_energy_ratio(ir: &[f64], sample_rate_hz: u32, low_hz: f64, high_hz: f64) -> f64 {
    let fft_size = ir.len().next_power_of_two().max(2048);
    let fft = match CabRadix2Fft::new(fft_size) {
        Ok(f) => f,
        Err(e) => panic!("fft init failed: {e}"),
    };
    let mut scratch = vec![Complex::ZERO; fft_size];
    let mut bins = vec![Complex::ZERO; fft.spectrum_bins()];
    fft.real_forward_into(ir, &mut scratch, &mut bins);

    let bin_hz = f64::from(sample_rate_hz) / (fft_size as f64);
    let mut band = 0.0f64;
    let mut total = 0.0f64;
    for (k, bin) in bins.iter().enumerate() {
        let f = (k as f64) * bin_hz;
        let power = bin.norm_sq();
        total += power;
        if f >= low_hz && f <= high_hz {
            band += power;
        }
    }
    if total > 1e-18 { band / total } else { 0.0 }
}

fn encode_wav_i16(channels: u16, sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    {
        let mut writer = match WavWriter::new(&mut cursor, spec) {
            Ok(w) => w,
            Err(e) => panic!("wav writer init failed: {e}"),
        };
        for &s in samples {
            if let Err(e) = writer.write_sample(s) {
                panic!("wav write failed: {e}");
            }
        }
        if let Err(e) = writer.finalize() {
            panic!("wav finalize failed: {e}");
        }
    }
    cursor.into_inner()
}

fn encode_wav_i24(channels: u16, sample_rate: u32, samples: &[i32]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 24,
        sample_format: SampleFormat::Int,
    };
    {
        let mut writer = match WavWriter::new(&mut cursor, spec) {
            Ok(w) => w,
            Err(e) => panic!("wav writer init failed: {e}"),
        };
        for &s in samples {
            if let Err(e) = writer.write_sample(s) {
                panic!("wav write failed: {e}");
            }
        }
        if let Err(e) = writer.finalize() {
            panic!("wav finalize failed: {e}");
        }
    }
    cursor.into_inner()
}

fn encode_wav_i32(channels: u16, sample_rate: u32, samples: &[i32]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 32,
        sample_format: SampleFormat::Int,
    };
    {
        let mut writer = match WavWriter::new(&mut cursor, spec) {
            Ok(w) => w,
            Err(e) => panic!("wav writer init failed: {e}"),
        };
        for &s in samples {
            if let Err(e) = writer.write_sample(s) {
                panic!("wav write failed: {e}");
            }
        }
        if let Err(e) = writer.finalize() {
            panic!("wav finalize failed: {e}");
        }
    }
    cursor.into_inner()
}

fn encode_wav_f32(channels: u16, sample_rate: u32, samples: &[f32]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    {
        let mut writer = match WavWriter::new(&mut cursor, spec) {
            Ok(w) => w,
            Err(e) => panic!("wav writer init failed: {e}"),
        };
        for &s in samples {
            if let Err(e) = writer.write_sample(s) {
                panic!("wav write failed: {e}");
            }
        }
        if let Err(e) = writer.finalize() {
            panic!("wav finalize failed: {e}");
        }
    }
    cursor.into_inner()
}

#[test]
fn fft_256_roundtrip_and_zero_alloc() {
    let fft = CabRadix2Fft::new(CAB_FFT_SIZE).expect("valid fft size");
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(45701));
    let mut original = [Complex::ZERO; CAB_FFT_SIZE];
    for slot in &mut original {
        *slot = Complex::new(rng.next_f64_bipolar(), rng.next_f64_bipolar());
    }
    let mut buf = original;

    assert_no_alloc(|| {
        fft.forward_in_place(&mut buf);
        fft.inverse_in_place(&mut buf);
    });

    let mut max_err = 0.0f64;
    for (a, b) in original.iter().zip(buf.iter()) {
        max_err = max_err.max((a.re - b.re).abs()).max((a.im - b.im).abs());
    }
    assert!(
        max_err <= 1e-12,
        "expected fft roundtrip error <= 1e-12, got {max_err}"
    );
}

#[test]
fn partitioned_convolution_matches_naive_time_domain_within_1e_6() {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(45702));
    let ir_len = 500usize;
    let mut ir = Vec::with_capacity(ir_len);
    for n in 0..ir_len {
        let decay = (-(n as f64) / 90.0).exp();
        ir.push(rng.next_f64_bipolar() * decay);
    }

    let total_samples = CAB_BLOCK_SIZE * 16;
    let mut signal = Vec::with_capacity(total_samples);
    for n in 0..total_samples {
        let s = 0.5 * (TAU * 330.0 * (n as f64) / 48_000.0).sin() + 0.3 * rng.next_f64_bipolar();
        signal.push(s);
    }

    let reference = naive_time_domain_convolve(&signal, &ir);

    let mut convolver = PartitionedCabConvolver::new(MAX_PARTITIONS).expect("init convolver");
    convolver
        .load_mono_ir_immediate(&ir, 48_000)
        .expect("load ir");

    let mut actual = vec![0.0f64; total_samples];
    convolver
        .process_block(&signal, &mut actual)
        .expect("process block");

    let mut max_err_f64 = 0.0f64;
    for (r, a) in reference.iter().zip(actual.iter()) {
        max_err_f64 = max_err_f64.max((r - a).abs());
    }
    assert!(
        max_err_f64 <= 1e-6,
        "expected f64 UPOLS vs naive error <= 1e-6, got {max_err_f64}"
    );

    convolver.reset();
    let signal_f32: Vec<f32> = signal.iter().map(|&v| v as f32).collect();
    let mut actual_f32 = vec![0.0f32; total_samples];
    convolver
        .process_block_f32(&signal_f32, &mut actual_f32)
        .expect("process block f32");

    let mut max_err_f32 = 0.0f64;
    for (r, &a) in reference.iter().zip(actual_f32.iter()) {
        max_err_f32 = max_err_f32.max((r - f64::from(a)).abs());
    }
    assert!(
        max_err_f32 <= 1e-5,
        "expected f32 UPOLS vs naive error <= 1e-5, got {max_err_f32}"
    );
}

#[test]
fn zero_latency_impulse_peak_at_index_zero() {
    let mut convolver = PartitionedCabConvolver::new(MAX_PARTITIONS).expect("init convolver");
    assert_eq!(convolver.latency_samples(), 0);

    let mut delta_ir = vec![0.0f64; 300];
    delta_ir[0] = 1.0;
    delta_ir[150] = 0.25;
    convolver
        .load_mono_ir_immediate(&delta_ir, 48_000)
        .expect("load delta ir");

    let mut impulse_in = [0.0f64; CAB_BLOCK_SIZE];
    impulse_in[0] = 1.0;
    let mut out_block_0 = [0.0f64; CAB_BLOCK_SIZE];
    let mut out_block_1 = [0.0f64; CAB_BLOCK_SIZE];
    let zero_block = [0.0f64; CAB_BLOCK_SIZE];

    convolver.process_block_128(&impulse_in, &mut out_block_0);
    convolver.process_block_128(&zero_block, &mut out_block_1);

    let peak_idx = out_block_0
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
        .map(|(idx, _)| idx)
        .unwrap_or(usize::MAX);

    assert_eq!(peak_idx, 0, "impulse peak must be at sample index 0");
    assert!((out_block_0[0] - 1.0).abs() <= 1e-12);
    assert!((out_block_1[150 - CAB_BLOCK_SIZE] - 0.25).abs() <= 1e-12);
}

#[test]
fn rt_convolution_and_hot_swap_zero_alloc_and_click_free() {
    let spec_a = DualMicSpec {
        cab: CabModel::OpenBack1x12,
        mic_a: MicPlacementSpec::new(MicModel::Dynamic57, 0.2, 5.0, 0.0),
        mic_b: MicPlacementSpec::new(MicModel::Ribbon121, 0.5, 10.0, 10.0),
        mic_b_invert_phase: false,
        mic_b_delay_ms: 0.2,
        blend: 0.35,
    };
    let spec_b = DualMicSpec {
        cab: CabModel::Vintage4x12,
        mic_a: MicPlacementSpec::new(MicModel::Condenser414, 0.3, 8.0, 15.0),
        mic_b: MicPlacementSpec::new(MicModel::Dynamic57, 0.1, 4.0, 5.0),
        mic_b_invert_phase: false,
        mic_b_delay_ms: 0.4,
        blend: 0.5,
    };

    let ir_a = synthesize_dual_mic_cab_ir(&spec_a, 48_000).expect("synth ir a");
    let ir_b = synthesize_dual_mic_cab_ir(&spec_b, 48_000).expect("synth ir b");

    let spec_a_bins = PartitionedIrSpectrum::from_mono_ir(&ir_a.ir_samples, 48_000, MAX_PARTITIONS)
        .expect("spectrum a");
    let spec_b_bins = PartitionedIrSpectrum::from_mono_ir(&ir_b.ir_samples, 48_000, MAX_PARTITIONS)
        .expect("spectrum b");

    let mut convolver = PartitionedCabConvolver::new(MAX_PARTITIONS).expect("init convolver");
    convolver
        .load_ir_immediate(&spec_a_bins)
        .expect("load immediate");

    let blocks = 32usize;
    let total_samples = blocks * CAB_BLOCK_SIZE;
    let mut input = vec![0.0f64; total_samples];
    for (n, slot) in input.iter_mut().enumerate() {
        *slot = (TAU * 110.0 * (n as f64) / 48_000.0).sin();
    }
    let mut output = vec![0.0f64; total_samples];

    let swap_block = 16usize;
    assert_no_alloc(|| {
        for b in 0..blocks {
            if b == swap_block {
                let _ = convolver.stage_ir_hot_swap(&spec_b_bins);
            }
            let start = b * CAB_BLOCK_SIZE;
            let end = start + CAB_BLOCK_SIZE;
            let _ = convolver.process_block(&input[start..end], &mut output[start..end]);
        }
    });

    assert!(!convolver.has_pending_swap());

    let window_start = swap_block * CAB_BLOCK_SIZE - 4;
    let window_end = swap_block * CAB_BLOCK_SIZE + HOT_SWAP_CROSSFADE_SAMPLES + 8;
    let mut max_jump = 0.0f64;
    for i in (window_start + 1)..window_end {
        let diff = (output[i] - output[i - 1]).abs();
        if diff > max_jump {
            max_jump = diff;
        }
    }
    assert!(
        max_jump <= 0.02,
        "expected click-free hot-swap max adjacent jump <= 0.02, got {max_jump}"
    );
}

#[test]
fn procedural_dual_mic_cabs_and_placements_produce_distinct_spectra() {
    let cabs = [
        CabModel::OpenBack1x12,
        CabModel::ClosedBack2x12,
        CabModel::Vintage4x12,
        CabModel::Bass8x10,
    ];
    let mics = [
        MicModel::Dynamic57,
        MicModel::Condenser414,
        MicModel::Ribbon121,
        MicModel::BassDynamic52,
    ];

    for cab in cabs {
        for mic in mics {
            let spec = DualMicSpec {
                cab,
                mic_a: MicPlacementSpec::new(mic, 0.25, 6.0, 10.0),
                mic_b: MicPlacementSpec::new(MicModel::Ribbon121, 0.6, 12.0, 20.0),
                mic_b_invert_phase: false,
                mic_b_delay_ms: 0.5,
                blend: 0.3,
            };
            let result = synthesize_dual_mic_cab_ir(&spec, 48_000).expect("synth cab/mic");
            assert_eq!(result.freq_response_64.len(), CAB_PREVIEW_POINTS);
            assert!(result.ir_samples.iter().all(|v| v.is_finite()));
            assert!(
                result
                    .freq_response_64
                    .iter()
                    .all(|p| p.magnitude_db.is_finite())
            );
        }
    }

    let open_1x12 = synthesize_dual_mic_cab_ir(
        &DualMicSpec {
            cab: CabModel::OpenBack1x12,
            mic_a: MicPlacementSpec::new(MicModel::Condenser414, 0.2, 10.0, 0.0),
            mic_b: MicPlacementSpec::new(MicModel::Condenser414, 0.2, 10.0, 0.0),
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.0,
        },
        48_000,
    )
    .expect("open 1x12");

    let bass_8x10 = synthesize_dual_mic_cab_ir(
        &DualMicSpec {
            cab: CabModel::Bass8x10,
            mic_a: MicPlacementSpec::new(MicModel::Condenser414, 0.2, 10.0, 0.0),
            mic_b: MicPlacementSpec::new(MicModel::Condenser414, 0.2, 10.0, 0.0),
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.0,
        },
        48_000,
    )
    .expect("bass 8x10");

    assert!(
        spectral_centroid_hz(&bass_8x10.ir_samples, 48_000)
            < spectral_centroid_hz(&open_1x12.ir_samples, 48_000),
        "Bass8x10 must have a lower spectral centroid than OpenBack1x12"
    );

    let center_axis = synthesize_dual_mic_cab_ir(
        &DualMicSpec {
            cab: CabModel::Vintage4x12,
            mic_a: MicPlacementSpec::new(MicModel::Dynamic57, 0.0, 5.0, 0.0),
            mic_b: MicPlacementSpec::new(MicModel::Dynamic57, 0.0, 5.0, 0.0),
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.0,
        },
        48_000,
    )
    .expect("center axis");

    let edge_axis = synthesize_dual_mic_cab_ir(
        &DualMicSpec {
            cab: CabModel::Vintage4x12,
            mic_a: MicPlacementSpec::new(MicModel::Dynamic57, 1.0, 5.0, 0.0),
            mic_b: MicPlacementSpec::new(MicModel::Dynamic57, 1.0, 5.0, 0.0),
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.0,
        },
        48_000,
    )
    .expect("edge axis");

    assert!(
        spectral_centroid_hz(&edge_axis.ir_samples, 48_000)
            < spectral_centroid_hz(&center_axis.ir_samples, 48_000),
        "cone edge placement must be darker than dust cap center"
    );

    let close_mic = synthesize_dual_mic_cab_ir(
        &DualMicSpec {
            cab: CabModel::ClosedBack2x12,
            mic_a: MicPlacementSpec::new(MicModel::Ribbon121, 0.2, 2.0, 0.0),
            mic_b: MicPlacementSpec::new(MicModel::Ribbon121, 0.2, 2.0, 0.0),
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.0,
        },
        48_000,
    )
    .expect("close mic");

    let far_mic = synthesize_dual_mic_cab_ir(
        &DualMicSpec {
            cab: CabModel::ClosedBack2x12,
            mic_a: MicPlacementSpec::new(MicModel::Ribbon121, 0.2, 40.0, 0.0),
            mic_b: MicPlacementSpec::new(MicModel::Ribbon121, 0.2, 40.0, 0.0),
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.0,
        },
        48_000,
    )
    .expect("far mic");

    assert!(
        band_energy_ratio(&close_mic.ir_samples, 48_000, 40.0, 220.0)
            > band_energy_ratio(&far_mic.ir_samples, 48_000, 40.0, 220.0),
        "closer mic placement must exhibit stronger proximity low-frequency ratio"
    );

    let on_axis_angle = synthesize_dual_mic_cab_ir(
        &DualMicSpec {
            cab: CabModel::Vintage4x12,
            mic_a: MicPlacementSpec::new(MicModel::Condenser414, 0.2, 8.0, 0.0),
            mic_b: MicPlacementSpec::new(MicModel::Condenser414, 0.2, 8.0, 0.0),
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.0,
        },
        48_000,
    )
    .expect("on axis");

    let off_axis_angle = synthesize_dual_mic_cab_ir(
        &DualMicSpec {
            cab: CabModel::Vintage4x12,
            mic_a: MicPlacementSpec::new(MicModel::Condenser414, 0.2, 8.0, 45.0),
            mic_b: MicPlacementSpec::new(MicModel::Condenser414, 0.2, 8.0, 45.0),
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.0,
        },
        48_000,
    )
    .expect("off axis");

    assert!(
        band_energy_ratio(&off_axis_angle.ir_samples, 48_000, 3_500.0, 12_000.0)
            < band_energy_ratio(&on_axis_angle.ir_samples, 48_000, 3_500.0, 12_000.0),
        "off-axis angle must attenuate high frequencies"
    );

    let invalid_spec = DualMicSpec {
        cab: CabModel::OpenBack1x12,
        mic_a: MicPlacementSpec::new(MicModel::Dynamic57, f64::NAN, 5.0, 0.0),
        mic_b: MicPlacementSpec::new(MicModel::Ribbon121, 0.5, 10.0, 0.0),
        mic_b_invert_phase: false,
        mic_b_delay_ms: 0.0,
        blend: 0.5,
    };
    assert!(matches!(
        synthesize_dual_mic_cab_ir(&invalid_spec, 48_000),
        Err(CabConvolverError::InvalidParam {
            name: "axis_offset",
            ..
        })
    ));
}

#[test]
fn wav_ir_loader_supports_pcm_float_resampling_trim_and_normalization() {
    let mut cfg = WavIrLoadConfig::new(48_000);
    cfg.trim_leading_silence = true;

    let frames = 1024usize;
    let mut samples_i16 = vec![0i16; frames];
    for (n, s) in samples_i16.iter_mut().enumerate().skip(20) {
        let decay = (-((n - 20) as f64) / 120.0).exp();
        *s = (decay * 20_000.0 * (TAU * 500.0 * (n as f64) / 44_100.0).cos()) as i16;
    }
    let wav_16 = encode_wav_i16(1, 44_100, &samples_i16);
    let loaded_16 = load_user_wav_ir_bytes(&wav_16, &cfg).expect("load 16-bit resampled");
    assert_eq!(loaded_16.sample_rate_hz, 48_000);
    assert_eq!(loaded_16.original_sample_rate_hz, 44_100);
    assert!(loaded_16.trimmed_leading_samples > 0);
    assert!(loaded_16.right.is_none());

    let mut samples_i24 = vec![0i32; frames];
    for (n, s) in samples_i24.iter_mut().enumerate() {
        let decay = (-(n as f64) / 100.0).exp();
        *s = (decay * 4_000_000.0) as i32;
    }
    let wav_24 = encode_wav_i24(1, 48_000, &samples_i24);
    let loaded_24 = load_user_wav_ir_bytes(&wav_24, &cfg).expect("load 24-bit");
    assert_eq!(loaded_24.bits_per_sample, 24);

    let mut samples_i32 = vec![0i32; frames];
    for (n, s) in samples_i32.iter_mut().enumerate() {
        let decay = (-(n as f64) / 100.0).exp();
        *s = (decay * 1_000_000_000.0) as i32;
    }
    let wav_32 = encode_wav_i32(1, 48_000, &samples_i32);
    let loaded_32 = load_user_wav_ir_bytes(&wav_32, &cfg).expect("load 32-bit int");
    assert_eq!(loaded_32.bits_per_sample, 32);

    let mut stereo_f32 = Vec::with_capacity(frames * 2);
    for n in 0..frames {
        let decay = (-(n as f64) / 120.0).exp() as f32;
        stereo_f32.push(decay * 0.8);
        stereo_f32.push(decay * 0.5);
    }
    let wav_f32 = encode_wav_f32(2, 48_000, &stereo_f32);
    let loaded_f32 = load_user_wav_ir_bytes(&wav_f32, &cfg).expect("load stereo f32");
    assert!(loaded_f32.right.is_some());

    let energy_16 = loaded_16.left.iter().map(|&v| v * v).sum::<f64>().sqrt();
    let energy_24 = loaded_24.left.iter().map(|&v| v * v).sum::<f64>().sqrt();
    assert!(
        (energy_16 - energy_24).abs() <= 1e-6,
        "RMS energy normalization must match across IRs: {energy_16} vs {energy_24}"
    );

    let mut stereo_conv = StereoPartitionedCabConvolver::new(MAX_PARTITIONS).expect("stereo conv");
    let left_spec =
        PartitionedIrSpectrum::from_mono_ir(&loaded_f32.left, 48_000, MAX_PARTITIONS).expect("l");
    let right_spec = PartitionedIrSpectrum::from_mono_ir(
        loaded_f32.right.as_deref().expect("stereo right"),
        48_000,
        MAX_PARTITIONS,
    )
    .expect("r");
    stereo_conv
        .load_stereo_spectrum_immediate(&left_spec, &right_spec)
        .expect("load stereo");
    let in_l = [0.5f64; CAB_BLOCK_SIZE];
    let in_r = [0.25f64; CAB_BLOCK_SIZE];
    let mut out_l = [0.0f64; CAB_BLOCK_SIZE];
    let mut out_r = [0.0f64; CAB_BLOCK_SIZE];
    stereo_conv
        .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
        .expect("stereo process");
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}

#[test]
fn wav_ir_loader_rejects_malformed_oversized_silent_nan_and_out_of_range_duration() {
    let cfg = WavIrLoadConfig::new(48_000);

    let malformed = b"not a valid wav file";
    assert!(matches!(
        load_user_wav_ir_bytes(malformed, &cfg),
        Err(CabConvolverError::InvalidWav(_))
    ));

    let oversized = vec![0u8; (MAX_WAV_IR_BYTES as usize) + 1];
    assert!(matches!(
        load_user_wav_ir_bytes(&oversized, &cfg),
        Err(CabConvolverError::FileTooLarge { .. })
    ));

    let too_short = encode_wav_i16(1, 48_000, &[10_000; 10]);
    assert!(matches!(
        load_user_wav_ir_bytes(&too_short, &cfg),
        Err(CabConvolverError::DurationTooShort { .. })
    ));

    let too_long = encode_wav_i16(1, 48_000, &[10_000; 25_000]);
    assert!(matches!(
        load_user_wav_ir_bytes(&too_long, &cfg),
        Err(CabConvolverError::DurationTooLong { .. })
    ));

    let silent = encode_wav_f32(1, 48_000, &[1e-7f32; 512]);
    assert!(matches!(
        load_user_wav_ir_bytes(&silent, &cfg),
        Err(CabConvolverError::SilentIr { .. })
    ));

    let mut nan_samples = vec![0.1f32; 512];
    nan_samples[128] = f32::NAN;
    let nan_wav = encode_wav_f32(1, 48_000, &nan_samples);
    assert!(matches!(
        load_user_wav_ir_bytes(&nan_wav, &cfg),
        Err(CabConvolverError::NonFiniteSample { index: 128 })
    ));
}

#[test]
fn dual_mic_phase_invert_and_delay_and_max_partitions_512ms() {
    let base_spec = DualMicSpec {
        cab: CabModel::Vintage4x12,
        mic_a: MicPlacementSpec::new(MicModel::Dynamic57, 0.2, 6.0, 0.0),
        mic_b: MicPlacementSpec::new(MicModel::Ribbon121, 0.4, 8.0, 10.0),
        mic_b_invert_phase: false,
        mic_b_delay_ms: 0.0,
        blend: 0.5,
    };
    let inverted_spec = DualMicSpec {
        mic_b_invert_phase: true,
        ..base_spec
    };
    let delayed_spec = DualMicSpec {
        mic_b_delay_ms: 1.5,
        ..base_spec
    };

    let ir_base = synthesize_dual_mic_cab_ir(&base_spec, 48_000).expect("base");
    let ir_inv = synthesize_dual_mic_cab_ir(&inverted_spec, 48_000).expect("inv");
    let ir_del = synthesize_dual_mic_cab_ir(&delayed_spec, 48_000).expect("del");

    let diff_inv: f64 = ir_base
        .ir_samples
        .iter()
        .zip(ir_inv.ir_samples.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    let diff_del: f64 = ir_base
        .ir_samples
        .iter()
        .zip(ir_del.ir_samples.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);

    assert!(diff_inv > 1e-3, "phase inversion must alter composite IR");
    assert!(diff_del > 1e-3, "mic B delay must alter composite IR");

    let full_ir = vec![0.001f64; MAX_PARTITIONS * CAB_BLOCK_SIZE];
    let spectrum = PartitionedIrSpectrum::from_mono_ir(&full_ir, 48_000, MAX_PARTITIONS)
        .expect("max partitions spectrum");
    assert_eq!(spectrum.active_partitions(), MAX_PARTITIONS);

    let mut convolver = PartitionedCabConvolver::new(MAX_PARTITIONS).expect("max convolver");
    convolver
        .load_ir_immediate(&spectrum)
        .expect("load max partitions");
    let input = [0.5f64; CAB_BLOCK_SIZE];
    let mut output = [0.0f64; CAB_BLOCK_SIZE];
    assert_no_alloc(|| {
        convolver.process_block_128(&input, &mut output);
    });
    assert!(output.iter().all(|v| v.is_finite()));
}
