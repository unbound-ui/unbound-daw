use super::{VinylConfig, VinylError, VinylNoisePreset, VinylSpeed, VinylWowFlutterCrackleDustDsp};
use core::f32::consts::PI;

#[test]
fn rejects_invalid_sample_rate() {
    let cfg = VinylConfig::default();
    assert_eq!(
        VinylWowFlutterCrackleDustDsp::new(0.0, cfg).err(),
        Some(VinylError::InvalidSampleRate)
    );
    assert_eq!(
        VinylWowFlutterCrackleDustDsp::new(4000.0, cfg).err(),
        Some(VinylError::InvalidSampleRate)
    );
    assert_eq!(
        VinylWowFlutterCrackleDustDsp::new(500_000.0, cfg).err(),
        Some(VinylError::InvalidSampleRate)
    );
    assert_eq!(
        VinylWowFlutterCrackleDustDsp::new(f32::NAN, cfg).err(),
        Some(VinylError::InvalidSampleRate)
    );
}

#[test]
fn rejects_out_of_range_parameters() {
    let mut cfg = VinylConfig::default();
    cfg.wow_depth_pct = 5.0;
    assert!(VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg).is_err());

    let mut cfg2 = VinylConfig::default();
    cfg2.dust_rate_per_sec = -1.0;
    assert!(VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg2).is_err());

    let mut cfg3 = VinylConfig::default();
    cfg3.dry_wet = 1.5;
    assert!(VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg3).is_err());

    let mut cfg4 = VinylConfig::default();
    cfg4.crackle_density = f32::INFINITY;
    assert!(VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg4).is_err());
}

#[test]
fn deterministic_output_with_same_seed() {
    let cfg = VinylNoisePreset::VintageCrate.to_config(0x1234_5678_9abc_def0);
    let Ok(mut a) = VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg) else {
        panic_free_fail("引擎 A 初始化失败");
        return;
    };
    let Ok(mut b) = VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg) else {
        panic_free_fail("引擎 B 初始化失败");
        return;
    };
    for i in 0..2048 {
        let s = ((i as f32) * 0.05).sin() * 0.5;
        let oa = a.process_sample_stereo(s, -s);
        let ob = b.process_sample_stereo(s, -s);
        assert!((oa.0 - ob.0).abs() < 1.0e-7);
        assert!((oa.1 - ob.1).abs() < 1.0e-7);
    }
    assert_eq!(
        a.compute_config_fingerprint(),
        b.compute_config_fingerprint()
    );
}

#[test]
fn reset_restores_exact_initial_state() {
    let cfg = VinylNoisePreset::HeavyStatic.to_config(42);
    let Ok(mut dsp) = VinylWowFlutterCrackleDustDsp::new(44_100.0, cfg) else {
        panic_free_fail("引擎初始化失败");
        return;
    };
    let mut first = [0.0f32; 256];
    let mut second = [0.0f32; 256];
    for slot in &mut first {
        *slot = dsp.process_sample_stereo(0.25, 0.25).0;
    }
    dsp.reset();
    for slot in &mut second {
        *slot = dsp.process_sample_stereo(0.25, 0.25).0;
    }
    for i in 0..first.len() {
        assert!((first[i] - second[i]).abs() < 1.0e-7);
    }
}

#[test]
fn stereo_buffer_length_mismatch_returns_chinese_error() {
    let cfg = VinylConfig::default();
    let Ok(mut dsp) = VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg) else {
        panic_free_fail("引擎初始化失败");
        return;
    };
    let mut l = [0.0f32; 16];
    let mut r = [0.0f32; 8];
    let res = dsp.process_stereo_in_place(&mut l, &mut r);
    assert_eq!(res, Err(VinylError::BufferLengthMismatch));
    assert_eq!(
        VinylError::BufferLengthMismatch.as_str(),
        "左右声道缓冲区长度必须一致"
    );
}

#[test]
fn heavy_static_generates_dust_and_crackle_energy() {
    let Ok(mut dsp) =
        VinylWowFlutterCrackleDustDsp::with_preset(48_000.0, VinylNoisePreset::HeavyStatic, 999)
    else {
        panic_free_fail("重度静电预设初始化失败");
        return;
    };
    let mut energy = 0.0f32;
    for _ in 0..96_000 {
        let (nl, nr) = dsp.process_noise_only_stereo();
        assert!(nl.is_finite());
        assert!(nr.is_finite());
        energy += nl * nl + nr * nr;
    }
    let tel = dsp.telemetry();
    assert!(energy > 0.05);
    assert!(tel.dust_events_total > 5);
    assert!(tel.crackle_energy_rms > 0.0);
    assert!(tel.rumble_energy_rms > 0.0);
}

#[test]
fn dry_mix_passes_input_without_noise() {
    let mut cfg = VinylNoisePreset::HeavyStatic.to_config(77);
    cfg.dry_wet = 0.0;
    let Ok(mut dsp) = VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg) else {
        panic_free_fail("干声测试引擎初始化失败");
        return;
    };
    for i in 0..512 {
        let x = ((i as f32) * 2.0 * PI * 440.0 / 48_000.0).sin() * 0.6;
        let (ol, or) = dsp.process_sample_stereo(x, -x);
        assert!((ol - x).abs() < 1.0e-6);
        assert!((or + x).abs() < 1.0e-6);
    }
}

#[test]
fn speed_enum_rates_and_labels_are_valid() {
    assert!((VinylSpeed::Rpm33.rotation_hz() - 0.555_555_6).abs() < 1.0e-5);
    assert!((VinylSpeed::Rpm45.rotation_hz() - 0.75).abs() < 1.0e-5);
    assert!((VinylSpeed::Rpm78.rotation_hz() - 1.3).abs() < 1.0e-5);
    assert!(VinylSpeed::Rpm33.label_zh().contains("33"));
    assert!(VinylSpeed::Rpm45.label_zh().contains("45"));
    assert!(VinylSpeed::Rpm78.label_zh().contains("78"));
}

#[test]
fn wow_and_flutter_produce_nonzero_delay_modulation() {
    let mut cfg = VinylConfig::default();
    cfg.wow_depth_pct = 0.6;
    cfg.flutter_depth_pct = 0.3;
    let Ok(mut dsp) = VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg) else {
        panic_free_fail("抖晃测试引擎初始化失败");
        return;
    };
    let mut min_d = f32::MAX;
    let mut max_d = f32::MIN;
    for i in 0..48_000 {
        let s = ((i as f32) * 0.02).sin();
        let _ = dsp.process_sample_stereo(s, s);
        let d = dsp.telemetry().total_delay_samples;
        if d < min_d {
            min_d = d;
        }
        if d > max_d {
            max_d = d;
        }
    }
    assert!(max_d - min_d > 5.0);
}

#[test]
fn sanitizes_nan_and_inf_inputs() {
    let cfg = VinylConfig::default();
    let Ok(mut dsp) = VinylWowFlutterCrackleDustDsp::new(48_000.0, cfg) else {
        panic_free_fail("异常输入测试引擎初始化失败");
        return;
    };
    let (ol, or) = dsp.process_sample_stereo(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    let mut mono = [f32::NEG_INFINITY, f32::NAN, 0.5, -0.5];
    dsp.process_mono_in_place(&mut mono);
    for v in mono {
        assert!(v.is_finite());
    }
}

#[test]
fn supports_high_sample_rate_192khz() {
    let cfg = VinylNoisePreset::LightWear.to_config(2027);
    let Ok(mut dsp) = VinylWowFlutterCrackleDustDsp::new(192_000.0, cfg) else {
        panic_free_fail("高采样率初始化失败");
        return;
    };
    for i in 0..2048 {
        let x = ((i as f32) * 0.01).sin() * 0.4;
        let (ol, or) = dsp.process_sample_stereo(x, x);
        assert!(ol.is_finite());
        assert!(or.is_finite());
    }
}

fn panic_free_fail(_msg: &str) {
    assert!(false);
}
