use super::*;

#[test]
fn rgba8_packed_round_trip_and_luminance() {
    let color = Rgba8::new(64, 128, 192, 255);
    let packed = color.to_packed_u32();
    let unpacked = Rgba8::from_packed_u32(packed);
    assert_eq!(color, unpacked);

    let norm = color.to_normalized_f32();
    assert!((norm[3] - 1.0).abs() < 1e-6);
    assert!(Rgba8::rgb(255, 255, 255).luminance_bt709() > 0.99);
    assert!(Rgba8::rgb(0, 0, 0).luminance_bt709() < 1e-6);
}

#[test]
fn palette_presets_build_and_have_stable_checksum() {
    let presets = [
        PalettePreset::Magma,
        PalettePreset::Viridis,
        PalettePreset::Inferno,
        PalettePreset::Plasma,
        PalettePreset::Grayscale,
        PalettePreset::DawAmber,
    ];
    for preset in presets {
        let lut_a = match PaletteLut::from_preset(preset) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "预设构建失败: {err}");
                return;
            }
        };
        let lut_b = match PaletteLut::from_preset(preset) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "预设二次构建失败: {err}");
                return;
            }
        };
        assert_eq!(lut_a.preset(), preset);
        assert_eq!(lut_a.lut_size(), 256);
        assert_eq!(lut_a.entries().len(), 256);
        assert_eq!(lut_a.checksum_fnv1a(), lut_b.checksum_fnv1a());
        assert!(!preset.label_zh().is_empty());
    }
}

#[test]
fn grayscale_lut_is_monotonically_brightening() {
    let lut = match PaletteLut::from_preset_with_options(PalettePreset::Grayscale, 16, 1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "灰度色表构建失败: {err}");
            return;
        }
    };
    let entries = lut.entries();
    assert_eq!(entries[0], Rgba8::rgb(0, 0, 0));
    assert_eq!(entries[15], Rgba8::rgb(255, 255, 255));
    for pair in entries.windows(2) {
        assert!(pair[1].luminance_bt709() >= pair[0].luminance_bt709());
    }
}

#[test]
fn custom_stops_validation_rejects_bad_inputs() {
    let single = [ColorStop::new(0.0, Rgba8::rgb(0, 0, 0))];
    assert!(matches!(
        PaletteLut::from_custom_stops(&single, 16, 1.0),
        Err(WaterfallLutError::InsufficientColorStops { count: 1 })
    ));

    let unsorted = [
        ColorStop::new(0.6, Rgba8::rgb(0, 0, 0)),
        ColorStop::new(0.4, Rgba8::rgb(255, 255, 255)),
    ];
    assert!(matches!(
        PaletteLut::from_custom_stops(&unsorted, 16, 1.0),
        Err(WaterfallLutError::UnsortedColorStops { .. })
    ));

    let out_of_range = [
        ColorStop::new(-0.1, Rgba8::rgb(0, 0, 0)),
        ColorStop::new(1.0, Rgba8::rgb(255, 255, 255)),
    ];
    assert!(matches!(
        PaletteLut::from_custom_stops(&out_of_range, 16, 1.0),
        Err(WaterfallLutError::InvalidStopPosition { index: 0, .. })
    ));

    assert!(matches!(
        PaletteLut::from_preset_with_options(PalettePreset::Magma, 1, 1.0),
        Err(WaterfallLutError::InvalidLutSize { size: 1 })
    ));

    assert!(matches!(
        PaletteLut::from_preset_with_options(PalettePreset::Magma, 16, 0.0),
        Err(WaterfallLutError::InvalidGamma { .. })
    ));
}

#[test]
fn log_bin_table_mapping_monotonic_and_inverse_lookup() {
    let config = FftLogBinConfig::standard_daw(48_000.0, 4096, 64);
    let table = match LogBinTable::build(config) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "对数分箱表构建失败: {err}");
            return;
        }
    };
    let mappings = table.mappings();
    assert_eq!(mappings.len(), 64);
    for pair in mappings.windows(2) {
        assert!(pair[1].freq_center_hz > pair[0].freq_center_hz);
        assert!(pair[1].freq_low_hz >= pair[0].freq_low_hz);
    }

    let bin_20 = table.freq_to_display_bin(20.0);
    let bin_1k = table.freq_to_display_bin(1_000.0);
    let bin_20k = table.freq_to_display_bin(20_000.0);
    assert!(matches!(bin_20, Ok(0)));
    assert!(matches!(bin_20k, Ok(63)));
    if let (Ok(b_low), Ok(b_mid), Ok(b_high)) = (bin_20, bin_1k, bin_20k) {
        assert!(b_low < b_mid && b_mid < b_high);
    }

    assert!(matches!(
        table.freq_to_display_bin(5.0),
        Err(WaterfallLutError::FrequencyOutOfRange { .. })
    ));
}

#[test]
fn fft_config_validation_rejects_invalid_params() {
    let mut bad_rate = FftLogBinConfig::standard_daw(1_000.0, 1024, 32);
    bad_rate.max_freq_hz = 400.0;
    assert!(matches!(
        LogBinTable::build(bad_rate),
        Err(WaterfallLutError::InvalidSampleRate { .. })
    ));

    let bad_fft = FftLogBinConfig::standard_daw(48_000.0, 1000, 32);
    assert!(matches!(
        LogBinTable::build(bad_fft),
        Err(WaterfallLutError::InvalidFftSize { fft_size: 1000 })
    ));

    let mut bad_db = FftLogBinConfig::standard_daw(48_000.0, 1024, 32);
    bad_db.db_floor = 0.0;
    bad_db.db_ceiling = -12.0;
    assert!(matches!(
        LogBinTable::build(bad_db),
        Err(WaterfallLutError::InvalidDbRange { .. })
    ));

    let mut bad_tilt = FftLogBinConfig::standard_daw(48_000.0, 1024, 32);
    bad_tilt.tilt_db_per_octave = 24.0;
    assert!(matches!(
        LogBinTable::build(bad_tilt),
        Err(WaterfallLutError::InvalidTilt { .. })
    ));
}

#[test]
fn projection_detects_peak_tone_and_band_summary() {
    let mut config = FftLogBinConfig::standard_daw(48_000.0, 1024, 48);
    config.aggregation = BinAggregationMode::MaxPeak;
    let table = match LogBinTable::build(config.clone()) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "分箱表构建失败: {err}");
            return;
        }
    };
    let lut = match PaletteLut::from_preset(PalettePreset::Magma) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "色表构建失败: {err}");
            return;
        }
    };

    let mut spectrum = vec![0.0_f64; config.spectrum_len()];
    let tone_bin = (1_000.0_f64 / config.bin_resolution_hz()).round() as usize;
    spectrum[tone_bin] = 1.0;

    let row = match table.project_to_row(7, &spectrum, &lut, -40.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "投影行数据失败: {err}");
            return;
        }
    };

    assert_eq!(row.frame_index, 7);
    assert_eq!(row.db_bins.len(), 48);
    assert_eq!(row.color_indices.len(), 48);
    assert_eq!(row.rgba_row.len(), 48);
    assert!(row.peak_db > -1.0);
    assert!(row.peak_freq_hz > 800.0 && row.peak_freq_hz < 1_250.0);
    assert!(row.active_bin_count >= 1);

    let report = match table.summarize_bands(&row.db_bins, -40.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "频段汇总失败: {err}");
            return;
        }
    };
    assert!(report.active_bands.contains(&FrequencyBandId::Mid));
    assert_eq!(FrequencyBandId::Mid.label_zh(), "中频");
}

#[test]
fn aggregation_modes_rms_and_average_behave_as_expected() {
    let mut cfg_max = FftLogBinConfig::standard_daw(48_000.0, 2048, 8);
    cfg_max.aggregation = BinAggregationMode::MaxPeak;
    let mut cfg_rms = cfg_max.clone();
    cfg_rms.aggregation = BinAggregationMode::RmsEnergy;
    let mut cfg_avg = cfg_max.clone();
    cfg_avg.aggregation = BinAggregationMode::LinearAverage;

    let mut spectrum = vec![0.0_f64; cfg_max.spectrum_len()];
    spectrum[500] = 0.8;

    let t_max = match LogBinTable::build(cfg_max) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let t_rms = match LogBinTable::build(cfg_rms) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let t_avg = match LogBinTable::build(cfg_avg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    if let (Ok(m), Ok(r), Ok(a)) = (
        t_max.project_to_normalized(&spectrum),
        t_rms.project_to_normalized(&spectrum),
        t_avg.project_to_normalized(&spectrum),
    ) {
        assert!(m[7] >= r[7]);
        assert!(r[7] >= a[7]);
    } else {
        assert!(false, "聚合投影失败");
    }
}

#[test]
fn ring_buffer_overwrites_oldest_and_tracks_histogram() {
    let config = FftLogBinConfig::standard_daw(48_000.0, 1024, 16);
    let table = match LogBinTable::build(config.clone()) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let lut = match PaletteLut::from_preset(PalettePreset::Viridis) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut ring = match WaterfallRingSpec::new(2, 16) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    for frame in 0..3_u64 {
        let mut spectrum = vec![0.0_f64; config.spectrum_len()];
        spectrum[10 + frame as usize] = 0.5;
        let row = match table.project_to_row(frame, &spectrum, &lut, -60.0) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        assert!(ring.push_row(row).is_ok());
    }

    assert_eq!(ring.len(), 2);
    assert_eq!(ring.total_pushed(), 3);
    let oldest = ring.rows_oldest_first();
    assert_eq!(oldest[0].frame_index, 1);
    assert_eq!(oldest[1].frame_index, 2);

    let newest = ring.rows_newest_first();
    assert_eq!(newest[0].frame_index, 2);
    assert_eq!(newest[1].frame_index, 1);

    let hist = ring.color_index_histogram();
    let total_entries: u64 = hist.values().sum();
    assert_eq!(total_entries, 32);

    ring.clear();
    assert!(ring.is_empty());
}

#[test]
fn normalized_sampling_and_error_messages_are_chinese() {
    let lut = match PaletteLut::from_preset(PalettePreset::DawAmber) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(lut.sample_normalized(0.0).is_ok());
    assert!(lut.sample_normalized(1.0).is_ok());
    assert!(lut.sample_normalized_clamped(1.5).is_ok());
    assert!(lut.sample_normalized_clamped(-0.5).is_ok());

    if let Err(err) = lut.sample_normalized(1.2) {
        assert!(err.to_string().contains("归一化幅值超出范围"));
    } else {
        assert!(false, "应当拒绝越界归一化幅值");
    }

    if let Err(err) = lut.sample_index(999) {
        assert!(err.to_string().contains("色表索引越界"));
    } else {
        assert!(false, "应当拒绝越界色表索引");
    }

    assert_eq!(amplitude_to_db(0.0, -96.0), -96.0);
    assert!((amplitude_to_db(1.0, -96.0) - 0.0).abs() < 1e-9);
    assert_eq!(normalize_db(-48.0, -96.0, 0.0), Ok(0.5));
}
