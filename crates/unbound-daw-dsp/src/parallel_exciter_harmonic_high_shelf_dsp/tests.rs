use super::*;
use core::f64::consts::TAU;

fn fill_sine(buf: &mut [f32], sample_rate_hz: f32, freq_hz: f32, amplitude: f32) {
    let fs = sample_rate_hz as f64;
    let f = freq_hz as f64;
    let amp = amplitude as f64;
    let mut i = 0_usize;
    while i < buf.len() {
        let phase = TAU * f * (i as f64) / fs;
        buf[i] = (amp * sin_f64(phase)) as f32;
        i += 1;
    }
}

fn measure_bin_magnitude(samples: &[f32], sample_rate_hz: f32, target_hz: f32) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let fs = sample_rate_hz as f64;
    let f = target_hz as f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let mut i = 0_usize;
    while i < n {
        let angle = TAU * f * (i as f64) / fs;
        let x = samples[i] as f64;
        re += x * cos_f64(angle);
        im -= x * sin_f64(angle);
        i += 1;
    }
    (2.0 / (n as f64)) * sqrt_f64(re * re + im * im)
}

fn mean_value(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    let mut i = 0_usize;
    while i < samples.len() {
        sum += samples[i] as f64;
        i += 1;
    }
    sum / (samples.len() as f64)
}

#[test]
fn test_config_validation_rejects_invalid_ranges() {
    let base = ParallelExciterConfig::default();

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 8_000.0;
    assert_eq!(
        ParallelExciterDsp::new(bad_sr).err(),
        Some(ParallelExciterError::InvalidSampleRate),
        "过低采样率应当被拒绝"
    );

    let mut bad_hpf_low = base;
    bad_hpf_low.sidechain_hpf_hz = 1_500.0;
    assert_eq!(
        ParallelExciterDsp::new(bad_hpf_low).err(),
        Some(ParallelExciterError::InvalidSidechainHpf),
        "低于 2000 赫兹的高通提取频率应当被拒绝"
    );

    let mut bad_hpf_high = base;
    bad_hpf_high.sidechain_hpf_hz = 13_000.0;
    assert_eq!(
        ParallelExciterDsp::new(bad_hpf_high).err(),
        Some(ParallelExciterError::InvalidSidechainHpf),
        "高于 12000 赫兹的高通提取频率应当被拒绝"
    );

    let mut bad_even = base;
    bad_even.even_harmonic_drive = 1.2;
    assert_eq!(
        ParallelExciterDsp::new(bad_even).err(),
        Some(ParallelExciterError::InvalidEvenDrive),
        "超范围偶次谐波激励量应当被拒绝"
    );

    let mut bad_odd = base;
    bad_odd.odd_harmonic_drive = -0.1;
    assert_eq!(
        ParallelExciterDsp::new(bad_odd).err(),
        Some(ParallelExciterError::InvalidOddDrive),
        "负值奇次谐波激励量应当被拒绝"
    );

    let mut bad_shelf_gain = base;
    bad_shelf_gain.air_shelf_gain_db = 15.0;
    assert_eq!(
        ParallelExciterDsp::new(bad_shelf_gain).err(),
        Some(ParallelExciterError::InvalidAirShelfGain),
        "超范围高频空气感搁架增益应当被拒绝"
    );

    let mut bad_aa = base;
    bad_aa.sidechain_hpf_hz = 9_000.0;
    bad_aa.anti_alias_lpf_hz = 8_500.0;
    assert_eq!(
        ParallelExciterDsp::new(bad_aa).err(),
        Some(ParallelExciterError::InvalidAntiAliasLpf),
        "低于提取高通频率的防混叠低通护栏应当被拒绝"
    );

    let mut bad_mix = base;
    bad_mix.dry_wet_mix = f32::NAN;
    assert_eq!(
        ParallelExciterDsp::new(bad_mix).err(),
        Some(ParallelExciterError::InvalidDryWetMix),
        "非有限干湿混合比应当被拒绝"
    );

    let mut bad_phase = base;
    bad_phase.phase_align_hz = 1_000.0;
    assert_eq!(
        ParallelExciterDsp::new(bad_phase).err(),
        Some(ParallelExciterError::InvalidPhaseAlignFreq),
        "超范围相位对齐频率应当被拒绝"
    );

    assert!(
        !ParallelExciterError::InvalidSampleRate.message().is_empty(),
        "错误诊断信息不能为空"
    );
}

#[test]
fn test_zero_mix_and_bypass_are_bit_exact_passthrough() {
    let mut input = [0.0_f32; 512];
    fill_sine(&mut input, 48_000.0, 4_500.0, 0.75);

    let zero_mix_cfg = ParallelExciterConfig {
        even_harmonic_drive: 1.0,
        odd_harmonic_drive: 1.0,
        dry_wet_mix: 0.0,
        bypass: false,
        ..ParallelExciterConfig::default()
    };

    let Ok(mut dsp_zero) = ParallelExciterDsp::new(zero_mix_cfg) else {
        assert!(false, "零干湿比配置初始化失败");
        return;
    };

    let mut out_zero = [0.0_f32; 512];
    let Ok(tel_zero) = dsp_zero.process_block(&input, &mut out_zero) else {
        assert!(false, "零干湿比块处理失败");
        return;
    };

    let mut i = 0_usize;
    while i < input.len() {
        assert_eq!(out_zero[i], input[i], "零干湿比下输出必须与输入完全一致");
        i += 1;
    }
    assert_eq!(tel_zero.harmonic_rms, 0.0, "零干湿比下谐波均方根必须为零");
    assert_eq!(
        tel_zero.harmonic_energy_ratio, 0.0,
        "零干湿比下谐波能量占比必须为零"
    );
    assert!(!tel_zero.anti_alias_active, "零干湿比下防混叠支路不应激活");

    let bypass_cfg = ParallelExciterConfig {
        even_harmonic_drive: 0.9,
        odd_harmonic_drive: 0.9,
        dry_wet_mix: 0.8,
        bypass: true,
        ..ParallelExciterConfig::default()
    };

    let Ok(mut dsp_bypass) = ParallelExciterDsp::new(bypass_cfg) else {
        assert!(false, "旁路配置初始化失败");
        return;
    };

    let mut out_bypass = [0.0_f32; 512];
    let Ok(tel_bypass) = dsp_bypass.process_block(&input, &mut out_bypass) else {
        assert!(false, "旁路块处理失败");
        return;
    };

    let mut j = 0_usize;
    while j < input.len() {
        assert_eq!(out_bypass[j], input[j], "旁路模式下输出必须与输入完全一致");
        j += 1;
    }
    assert_eq!(
        tel_bypass.harmonic_energy_ratio, 0.0,
        "旁路模式下谐波能量占比必须为零"
    );
}

#[test]
fn test_low_frequency_signal_has_zero_harmonic_pollution() {
    let sample_rate = 48_000.0_f32;
    let mut input = [0.0_f32; 2048];
    let mut output = [0.0_f32; 2048];
    fill_sine(&mut input, sample_rate, 120.0, 0.8);

    let cfg = ParallelExciterConfig {
        sample_rate_hz: sample_rate,
        sidechain_hpf_hz: 4_000.0,
        even_harmonic_drive: 1.0,
        odd_harmonic_drive: 1.0,
        air_shelf_gain_db: 6.0,
        dry_wet_mix: 1.0,
        phase_align_enabled: true,
        phase_align_hz: 4_000.0,
        ..ParallelExciterConfig::default()
    };

    let Ok(mut dsp) = ParallelExciterDsp::new(cfg) else {
        assert!(false, "低频零污染测试初始化失败");
        return;
    };

    let Ok(tel) = dsp.process_block(&input, &mut output) else {
        assert!(false, "低频信号块处理失败");
        return;
    };

    let tail = &output[448..];
    let h2 = measure_bin_magnitude(tail, sample_rate, 240.0);
    let h3 = measure_bin_magnitude(tail, sample_rate, 360.0);

    assert!(h2 < 1.0e-5, "低频信号不应被偶次谐波污染");
    assert!(h3 < 1.0e-5, "低频信号不应被奇次谐波污染");
    assert!(
        tel.harmonic_energy_ratio < 1.0e-6,
        "低频信号谐波能量占比应接近零"
    );
}

#[test]
fn test_high_frequency_even_harmonic_synthesis_targets_second_harmonic() {
    let sample_rate = 48_000.0_f32;
    let mut input = [0.0_f32; 2048];
    let mut output = [0.0_f32; 2048];
    fill_sine(&mut input, sample_rate, 4_000.0, 0.7);

    let cfg = ParallelExciterConfig {
        sample_rate_hz: sample_rate,
        sidechain_hpf_hz: 2_500.0,
        even_harmonic_drive: 0.9,
        odd_harmonic_drive: 0.0,
        air_shelf_hz: 8_000.0,
        air_shelf_gain_db: 0.0,
        anti_alias_lpf_hz: 19_000.0,
        dry_wet_mix: 0.8,
        phase_align_enabled: true,
        phase_align_hz: 2_500.0,
        bypass: false,
    };

    let Ok(mut dsp) = ParallelExciterDsp::new(cfg) else {
        assert!(false, "偶次谐波合成配置初始化失败");
        return;
    };

    let Ok(tel) = dsp.process_block(&input, &mut output) else {
        assert!(false, "偶次谐波块处理失败");
        return;
    };

    let tail = &output[512..];
    let h2 = measure_bin_magnitude(tail, sample_rate, 8_000.0);
    let h3 = measure_bin_magnitude(tail, sample_rate, 12_000.0);

    assert!(h2 > 0.08, "高频偶次激励应显著生成二次谐波");
    assert!(h2 > h3 * 10.0, "纯偶次激励下二次谐波应显著高于三次谐波");
    assert!(
        tel.harmonic_energy_ratio > 0.01,
        "偶次谐波激励应产生可观的谐波能量占比"
    );
    assert!(tel.anti_alias_active, "激活激励时防混叠支路应处于活跃状态");
}

#[test]
fn test_high_frequency_odd_harmonic_synthesis_targets_third_harmonic() {
    let sample_rate = 48_000.0_f32;
    let mut input = [0.0_f32; 2048];
    let mut output = [0.0_f32; 2048];
    fill_sine(&mut input, sample_rate, 4_000.0, 0.8);

    let cfg = ParallelExciterConfig {
        sample_rate_hz: sample_rate,
        sidechain_hpf_hz: 2_500.0,
        even_harmonic_drive: 0.0,
        odd_harmonic_drive: 0.95,
        air_shelf_hz: 10_000.0,
        air_shelf_gain_db: 0.0,
        anti_alias_lpf_hz: 20_000.0,
        dry_wet_mix: 0.85,
        phase_align_enabled: true,
        phase_align_hz: 2_500.0,
        bypass: false,
    };

    let Ok(mut dsp) = ParallelExciterDsp::new(cfg) else {
        assert!(false, "奇次谐波合成配置初始化失败");
        return;
    };

    let Ok(tel) = dsp.process_block(&input, &mut output) else {
        assert!(false, "奇次谐波块处理失败");
        return;
    };

    let tail = &output[512..];
    let h2 = measure_bin_magnitude(tail, sample_rate, 8_000.0);
    let h3 = measure_bin_magnitude(tail, sample_rate, 12_000.0);

    assert!(h3 > 0.03, "高频奇次激励应显著生成三次谐波");
    assert!(h2 < 1.0e-4, "纯奇次激励下不应产生显著偶次谐波");
    assert!(
        tel.harmonic_energy_ratio > 0.005,
        "奇次谐波激励应产生有效谐波能量占比"
    );
}

#[test]
fn test_dc_blocker_removes_even_harmonic_dc_offset() {
    let sample_rate = 48_000.0_f32;
    let mut input = [0.0_f32; 2048];
    let mut output = [0.0_f32; 2048];
    fill_sine(&mut input, sample_rate, 5_000.0, 0.85);

    let cfg = ParallelExciterConfig {
        sample_rate_hz: sample_rate,
        sidechain_hpf_hz: 2_500.0,
        even_harmonic_drive: 1.0,
        odd_harmonic_drive: 0.0,
        air_shelf_hz: 10_000.0,
        air_shelf_gain_db: 0.0,
        anti_alias_lpf_hz: 19_000.0,
        dry_wet_mix: 1.0,
        phase_align_enabled: false,
        phase_align_hz: 2_500.0,
        bypass: false,
    };

    let Ok(mut dsp) = ParallelExciterDsp::new(cfg) else {
        assert!(false, "直流消除测试配置初始化失败");
        return;
    };

    let mut last_tel = BlockHarmonicTelemetry::default();
    let mut block = 0_usize;
    while block < 6 {
        let Ok(tel) = dsp.process_block(&input, &mut output) else {
            assert!(false, "直流消除多块处理失败");
            return;
        };
        last_tel = tel;
        block += 1;
    }

    let dc_out = mean_value(&output);
    let abs_dc_out = if dc_out < 0.0 { -dc_out } else { dc_out };
    let abs_dc_tel = if last_tel.dc_offset_after_blocker < 0.0 {
        -last_tel.dc_offset_after_blocker
    } else {
        last_tel.dc_offset_after_blocker
    };

    assert!(
        abs_dc_out < 1.0e-3,
        "直流阻断器应消除偶次谐波引入的直流偏置"
    );
    assert!(abs_dc_tel < 1.0e-3, "遥测直流偏置指标应收敛至接近零");
}

#[test]
fn test_air_shelf_and_anti_alias_guardrail_shape_harmonics() {
    let sample_rate = 48_000.0_f32;
    let mut input = [0.0_f32; 2048];
    fill_sine(&mut input, sample_rate, 5_000.0, 0.75);

    let cfg_boost = ParallelExciterConfig {
        sample_rate_hz: sample_rate,
        sidechain_hpf_hz: 2_500.0,
        even_harmonic_drive: 0.9,
        odd_harmonic_drive: 0.0,
        air_shelf_hz: 8_000.0,
        air_shelf_gain_db: 9.0,
        anti_alias_lpf_hz: 20_000.0,
        dry_wet_mix: 0.8,
        phase_align_enabled: false,
        phase_align_hz: 2_500.0,
        bypass: false,
    };

    let cfg_cut = ParallelExciterConfig {
        air_shelf_gain_db: -6.0,
        ..cfg_boost
    };

    let Ok(mut dsp_boost) = ParallelExciterDsp::new(cfg_boost) else {
        assert!(false, "空气感增益配置初始化失败");
        return;
    };
    let Ok(mut dsp_cut) = ParallelExciterDsp::new(cfg_cut) else {
        assert!(false, "空气感衰减配置初始化失败");
        return;
    };

    let mut out_boost = [0.0_f32; 2048];
    let mut out_cut = [0.0_f32; 2048];
    assert!(
        dsp_boost.process_block(&input, &mut out_boost).is_ok(),
        "空气感增益块处理失败"
    );
    assert!(
        dsp_cut.process_block(&input, &mut out_cut).is_ok(),
        "空气感衰减块处理失败"
    );

    let h2_boost = measure_bin_magnitude(&out_boost[512..], sample_rate, 10_000.0);
    let h2_cut = measure_bin_magnitude(&out_cut[512..], sample_rate, 10_000.0);
    assert!(
        h2_boost > h2_cut * 2.5,
        "高频空气感搁架正向增益应明显提升高位谐波幅值"
    );

    let cfg_wide = ParallelExciterConfig {
        sample_rate_hz: sample_rate,
        sidechain_hpf_hz: 2_500.0,
        even_harmonic_drive: 0.0,
        odd_harmonic_drive: 0.95,
        air_shelf_hz: 10_000.0,
        air_shelf_gain_db: 0.0,
        anti_alias_lpf_hz: 20_000.0,
        dry_wet_mix: 0.9,
        phase_align_enabled: false,
        phase_align_hz: 2_500.0,
        bypass: false,
    };
    let cfg_guard = ParallelExciterConfig {
        anti_alias_lpf_hz: 10_000.0,
        ..cfg_wide
    };

    let Ok(mut dsp_wide) = ParallelExciterDsp::new(cfg_wide) else {
        assert!(false, "宽带防混叠配置初始化失败");
        return;
    };
    let Ok(mut dsp_guard) = ParallelExciterDsp::new(cfg_guard) else {
        assert!(false, "严格防混叠配置初始化失败");
        return;
    };

    let mut out_wide = [0.0_f32; 2048];
    let mut out_guard = [0.0_f32; 2048];
    assert!(
        dsp_wide.process_block(&input, &mut out_wide).is_ok(),
        "宽带防混叠块处理失败"
    );
    assert!(
        dsp_guard.process_block(&input, &mut out_guard).is_ok(),
        "严格防混叠块处理失败"
    );

    let h3_wide = measure_bin_magnitude(&out_wide[512..], sample_rate, 15_000.0);
    let h3_guard = measure_bin_magnitude(&out_guard[512..], sample_rate, 15_000.0);
    assert!(
        h3_guard < h3_wide * 0.4,
        "防混叠高切低通护栏应显著衰减高于截止频率的谐波"
    );
}

#[test]
fn test_phase_align_unity_magnitude_and_stereo_determinism() {
    let sample_rate = 48_000.0_f32;
    let mut left_in = [0.0_f32; 1024];
    let mut right_in = [0.0_f32; 1024];
    fill_sine(&mut left_in, sample_rate, 4_000.0, 0.6);
    fill_sine(&mut right_in, sample_rate, 6_000.0, 0.5);

    let cfg_align_only = ParallelExciterConfig {
        sample_rate_hz: sample_rate,
        sidechain_hpf_hz: 4_000.0,
        even_harmonic_drive: 0.0,
        odd_harmonic_drive: 0.0,
        dry_wet_mix: 0.5,
        phase_align_enabled: true,
        phase_align_hz: 4_000.0,
        ..ParallelExciterConfig::default()
    };

    let Ok(mut dsp_align) = ParallelExciterDsp::new(cfg_align_only) else {
        assert!(false, "相位对齐配置初始化失败");
        return;
    };

    let mut aligned_out = [0.0_f32; 1024];
    let Ok(tel_align) = dsp_align.process_block(&left_in, &mut aligned_out) else {
        assert!(false, "相位对齐块处理失败");
        return;
    };

    let rms_diff = if tel_align.output_rms > tel_align.dry_rms {
        tel_align.output_rms - tel_align.dry_rms
    } else {
        tel_align.dry_rms - tel_align.output_rms
    };
    assert!(rms_diff < 1.0e-2, "全通相位对齐补偿应保持干声幅度单位增益");

    let stereo_cfg = ParallelExciterConfig::default();
    let Ok(mut stereo) = ParallelExciterStereo::new(stereo_cfg) else {
        assert!(false, "立体声激励器初始化失败");
        return;
    };

    let mut l_out_1 = [0.0_f32; 1024];
    let mut r_out_1 = [0.0_f32; 1024];
    let Ok((tl1, tr1)) =
        stereo.process_stereo_block(&left_in, &right_in, &mut l_out_1, &mut r_out_1)
    else {
        assert!(false, "第一次立体声块处理失败");
        return;
    };

    stereo.reset();

    let mut l_out_2 = [0.0_f32; 1024];
    let mut r_out_2 = [0.0_f32; 1024];
    let Ok((tl2, tr2)) =
        stereo.process_stereo_block(&left_in, &right_in, &mut l_out_2, &mut r_out_2)
    else {
        assert!(false, "重置后立体声块处理失败");
        return;
    };

    assert_eq!(tl1, tl2, "重置后左声道遥测结果必须完全确定一致");
    assert_eq!(tr1, tr2, "重置后右声道遥测结果必须完全确定一致");

    let mut bad_out = [0.0_f32; 512];
    assert_eq!(
        stereo
            .process_stereo_block(&left_in, &right_in, &mut bad_out, &mut r_out_2)
            .err(),
        Some(ParallelExciterError::BufferLengthMismatch),
        "立体声缓冲区长度不匹配时应当返回错误"
    );
}
