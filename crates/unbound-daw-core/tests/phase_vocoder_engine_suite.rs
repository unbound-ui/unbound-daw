#[path = "../src/phase_vocoder_engine/mod.rs"]
mod phase_vocoder_engine;

use core::f64::consts::PI;
use phase_vocoder_engine::{
    CommandHistory, EngineCommand, EngineState, FNV1A_OFFSET_BASIS, FrameScheduler, MAX_HOP_SIZE,
    MAX_SAMPLE_RATE_HZ, MAX_STRETCH_RATIO, MAX_WINDOW_SIZE, MIN_HOP_SIZE, MIN_SAMPLE_RATE_HZ,
    MIN_STRETCH_RATIO, MIN_WINDOW_SIZE, PhaseLockMode, PhaseVocoderConfig, PhaseVocoderEngine,
    PhaseVocoderError, Sha256Hasher, WindowConfig, WindowFunction, bytes_to_hex,
    canonicalize_f64_bits, compute_normalized_window_weights, compute_window_weights,
    find_spectral_peaks, fnv1a_64_bytes, sha256_bytes, sha256_hex, validate_analysis_hop,
    validate_cola_gain, validate_sample_rate, validate_stretch_ratio, wrap_phase,
};

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) -> Result<(), String> {
    let diff = (actual - expected).abs();
    if diff <= tol {
        Ok(())
    } else {
        Err(format!(
            "{label}: actual={actual}, expected={expected}, diff={diff}, tol={tol}"
        ))
    }
}

fn make_test_config(
    window_size: usize,
    analysis_hop: usize,
    stretch_ratio: f64,
    phase_lock_mode: PhaseLockMode,
) -> PhaseVocoderConfig {
    PhaseVocoderConfig {
        sample_rate_hz: 48_000,
        window: WindowConfig {
            window_type: WindowFunction::Hann,
            window_size,
            periodic: true,
            normalize_cola: true,
        },
        analysis_hop,
        stretch_ratio,
        phase_lock_mode,
        peak_threshold_ratio: 0.05,
    }
}

fn make_dual_peak_spectrum(
    num_bins: usize,
    frame_idx: usize,
    use_neg_zero: bool,
) -> (Vec<f64>, Vec<f64>) {
    let zero_val = if use_neg_zero { -0.0_f64 } else { 0.0_f64 };
    let mut mags = vec![zero_val; num_bins];
    let mut phases = vec![zero_val; num_bins];
    if num_bins > 22 {
        mags[7] = 0.45;
        mags[8] = 1.0;
        mags[9] = 0.4;
        mags[19] = 0.35;
        mags[20] = 0.85;
        mags[21] = 0.3;
    }
    let step = frame_idx as f64;
    for (k, phase) in phases.iter_mut().enumerate() {
        if k == 0 && use_neg_zero {
            *phase = -0.0_f64;
        } else {
            let base = (k as f64) * 0.17 + step * (0.25 + (k as f64) * 0.03);
            *phase = wrap_phase(base);
        }
    }
    (mags, phases)
}

#[test]
fn suite_window_validation_and_cola_normalization() -> Result<(), String> {
    let window_types = [
        (WindowFunction::Hann, 1u8, "汉宁窗"),
        (WindowFunction::Hamming, 2u8, "汉明窗"),
        (WindowFunction::Blackman, 3u8, "布莱克曼窗"),
    ];
    for (wt, code, label) in window_types {
        if wt.code() != code || wt.label() != label {
            return Err(format!("unexpected window metadata for {label}"));
        }
        for periodic in [true, false] {
            let cfg = WindowConfig {
                window_type: wt,
                window_size: 1_024,
                periodic,
                normalize_cola: true,
            };
            cfg.validate().map_err(|e| e.to_string())?;
            if cfg.num_bins().map_err(|e| e.to_string())? != 513 {
                return Err("unexpected num_bins for 1024".to_string());
            }
            let raw = compute_window_weights(&cfg).map_err(|e| e.to_string())?;
            if raw.len() != 1_024 || raw.iter().any(|v| !v.is_finite()) {
                return Err(format!("invalid raw window weights for {label}"));
            }
            if !periodic {
                assert_close(raw[0], raw[1_023], 1.0e-12, "symmetric endpoint equality")?;
            }
            let report = validate_cola_gain(&cfg, 256).map_err(|e| e.to_string())?;
            if !report.is_uniform || report.ripple_db > 0.5 {
                return Err(format!("expected uniform COLA for {label}, got {report:?}"));
            }
            let norm = compute_normalized_window_weights(&cfg, 256).map_err(|e| e.to_string())?;
            let mut slot_energy = vec![0.0_f64; 256];
            for (idx, w) in norm.iter().enumerate() {
                slot_energy[idx % 256] += w * w;
            }
            let mean_energy = slot_energy.iter().sum::<f64>() / 256.0;
            assert_close(mean_energy, 1.0, 1.0e-9, "normalized COLA mean energy")?;
        }
    }

    let unnormalized_cfg = WindowConfig {
        window_type: WindowFunction::Hann,
        window_size: 512,
        periodic: true,
        normalize_cola: false,
    };
    let raw_w = compute_window_weights(&unnormalized_cfg).map_err(|e| e.to_string())?;
    let maybe_norm_w =
        compute_normalized_window_weights(&unnormalized_cfg, 128).map_err(|e| e.to_string())?;
    if raw_w != maybe_norm_w {
        return Err("normalize_cola=false must preserve raw weights".to_string());
    }

    let min_ok = WindowConfig {
        window_type: WindowFunction::Hann,
        window_size: MIN_WINDOW_SIZE,
        periodic: true,
        normalize_cola: true,
    };
    let max_ok = WindowConfig {
        window_type: WindowFunction::Blackman,
        window_size: MAX_WINDOW_SIZE,
        periodic: true,
        normalize_cola: false,
    };
    min_ok.validate().map_err(|e| e.to_string())?;
    max_ok.validate().map_err(|e| e.to_string())?;

    for bad_size in [0usize, 32, 63, MAX_WINDOW_SIZE + 1, 32_768] {
        let err = WindowConfig {
            window_size: bad_size,
            ..WindowConfig::default()
        }
        .validate()
        .err();
        match err {
            Some(PhaseVocoderError::InvalidWindowSize { size }) if size == bad_size => {}
            other => {
                return Err(format!(
                    "expected InvalidWindowSize for {bad_size}, got {other:?}"
                ));
            }
        }
    }
    for non_pow2 in [65usize, 100, 300, 1_000, 4_000] {
        let err = WindowConfig {
            window_size: non_pow2,
            ..WindowConfig::default()
        }
        .validate()
        .err();
        match err {
            Some(PhaseVocoderError::WindowSizeNotPowerOfTwo { size }) if size == non_pow2 => {
                if !PhaseVocoderError::WindowSizeNotPowerOfTwo { size }
                    .to_string()
                    .contains("2 的整数次幂")
                {
                    return Err("error message must be in Chinese".to_string());
                }
            }
            other => {
                return Err(format!(
                    "expected WindowSizeNotPowerOfTwo for {non_pow2}, got {other:?}"
                ));
            }
        }
    }

    validate_analysis_hop(MIN_HOP_SIZE, 64).map_err(|e| e.to_string())?;
    validate_analysis_hop(32, 64).map_err(|e| e.to_string())?;
    validate_analysis_hop(MAX_HOP_SIZE, MAX_WINDOW_SIZE).map_err(|e| e.to_string())?;
    for (hop, win) in [
        (MIN_HOP_SIZE - 1, 1_024usize),
        (513, 1_024),
        (MAX_HOP_SIZE + 1, MAX_WINDOW_SIZE),
    ] {
        if !matches!(
            validate_analysis_hop(hop, win),
            Err(PhaseVocoderError::InvalidAnalysisHop { .. })
        ) {
            return Err(format!("expected InvalidAnalysisHop for hop={hop}, win={win}"));
        }
    }

    validate_sample_rate(MIN_SAMPLE_RATE_HZ).map_err(|e| e.to_string())?;
    validate_sample_rate(MAX_SAMPLE_RATE_HZ).map_err(|e| e.to_string())?;
    for sr in [0u32, MIN_SAMPLE_RATE_HZ - 1, MAX_SAMPLE_RATE_HZ + 1] {
        if !matches!(
            validate_sample_rate(sr),
            Err(PhaseVocoderError::InvalidSampleRate { .. })
        ) {
            return Err(format!("expected InvalidSampleRate for {sr}"));
        }
    }
    Ok(())
}

#[test]
fn suite_stretch_ratio_mapping_range_and_boundaries() -> Result<(), String> {
    let ratios = [
        MIN_STRETCH_RATIO,
        0.333_333_3,
        0.5,
        0.75,
        1.0,
        1.25,
        1.333_333_3,
        1.5,
        2.0,
        3.0,
        MAX_STRETCH_RATIO,
    ];
    for ratio in ratios {
        validate_stretch_ratio(ratio).map_err(|e| e.to_string())?;
        let cfg = make_test_config(1_024, 256, ratio, PhaseLockMode::IdentityLock);
        let mapping = cfg.hop_mapping().map_err(|e| e.to_string())?;
        assert_close(
            mapping.synthesis_hop_f64,
            256.0 * ratio,
            1.0e-12,
            "synthesis_hop_f64",
        )?;
        assert_close(mapping.overlap_percent, 75.0, 1.0e-9, "overlap_percent")?;
        assert_close(
            mapping.synthesis_hop_f64 - (mapping.synthesis_hop as f64),
            mapping.hop_residual,
            1.0e-12,
            "hop_residual",
        )?;
        assert_close(
            mapping.effective_ratio,
            (mapping.synthesis_hop as f64) / 256.0,
            1.0e-12,
            "effective_ratio",
        )?;
        let out_est = mapping.estimate_output_samples(48_000);
        if out_est != (48_000.0 * ratio).round() as usize {
            return Err(format!("estimate_output_samples mismatch for ratio={ratio}"));
        }
        let mapped = mapping.map_input_to_output_sample(10_000);
        let roundtrip = mapping.map_output_to_input_sample(mapped.round() as usize);
        assert_close(roundtrip, 10_000.0, 1.0 / ratio + 1.0e-6, "sample map roundtrip")?;
        if mapping.estimate_frame_count(1_023) != 0 {
            return Err("input shorter than window_size must yield 0 frames".to_string());
        }
        if mapping.estimate_frame_count(1_024) != 1 {
            return Err("input equal to window_size must yield 1 frame".to_string());
        }
    }

    for invalid_ratio in [
        -1.0_f64,
        0.0,
        0.249_999,
        4.000_001,
        10.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        if !matches!(
            validate_stretch_ratio(invalid_ratio),
            Err(PhaseVocoderError::InvalidStretchRatio { .. })
        ) {
            return Err(format!("expected InvalidStretchRatio for {invalid_ratio}"));
        }
    }
    Ok(())
}

#[test]
fn suite_frame_scheduler_drift_free_and_reset() -> Result<(), String> {
    let ratios = [0.333_333_3_f64, 1.333_333_3, 2.75, 3.141_592_6];
    for ratio in ratios {
        let cfg = make_test_config(1_024, 256, ratio, PhaseLockMode::IdentityLock);
        let mut scheduler = FrameScheduler::new(&cfg).map_err(|e| e.to_string())?;
        let input_samples = 1_024 + 255 * 256;
        let first_run = scheduler
            .schedule_for_input_length(input_samples)
            .map_err(|e| e.to_string())?;
        if first_run.len() != 256 || scheduler.frames_scheduled() != 256 {
            return Err(format!("expected 256 scheduled frames for ratio={ratio}"));
        }
        let mut prev_rounded = 0usize;
        for (idx, entry) in first_run.iter().enumerate() {
            if entry.frame_index != idx || entry.analysis_start_sample != idx * 256 {
                return Err("frame index or analysis start mismatch".to_string());
            }
            if entry.fractional_residual.abs() > 0.500_001 {
                return Err(format!(
                    "fractional residual out of bounds: {}",
                    entry.fractional_residual
                ));
            }
            if entry.synthesis_start_rounded < prev_rounded {
                return Err("synthesis_start_rounded must be monotonic".to_string());
            }
            if idx == 0 && entry.effective_synthesis_hop != 0 {
                return Err("first frame effective_synthesis_hop must be 0".to_string());
            }
            prev_rounded = entry.synthesis_start_rounded;
        }
        let last = &first_run[first_run.len() - 1];
        assert_close(
            last.synthesis_start_f64,
            255.0 * 256.0 * ratio,
            1.0e-5,
            "cumulative synthesis_start_f64",
        )?;

        scheduler.reset();
        if scheduler.frames_scheduled() != 0 {
            return Err("reset must zero frames_scheduled".to_string());
        }
        let second_run = scheduler
            .schedule_for_input_length(input_samples)
            .map_err(|e| e.to_string())?;
        if first_run != second_run {
            return Err("scheduler reset must reproduce identical entries".to_string());
        }

        let new_cfg = make_test_config(1_024, 256, 2.0, PhaseLockMode::IdentityLock);
        let new_map = new_cfg.hop_mapping().map_err(|e| e.to_string())?;
        scheduler.update_mapping(new_map);
        let next = scheduler.next_frame().map_err(|e| e.to_string())?;
        assert_close(
            scheduler.mapping().stretch_ratio,
            2.0,
            1.0e-12,
            "updated mapping ratio",
        )?;
        if next.frame_index != 256 {
            return Err("next frame after update_mapping must continue index".to_string());
        }
    }
    Ok(())
}

#[test]
fn suite_phase_lock_modes_and_peak_detection() -> Result<(), String> {
    if !find_spectral_peaks(&[], 0.1).is_empty()
        || !find_spectral_peaks(&[1.0, 2.0], 0.1).is_empty()
        || !find_spectral_peaks(&[0.0, 0.0, 0.0, 0.0], 0.1).is_empty()
    {
        return Err("degenerate peak inputs must yield empty peaks".to_string());
    }
    let plateau_mags = [0.0, 0.2, 1.0, 1.0, 0.3, 0.05, 0.8, 0.1];
    let peaks = find_spectral_peaks(&plateau_mags, 0.5);
    if peaks != vec![3, 6] {
        return Err(format!("unexpected plateau/dual peaks: {peaks:?}"));
    }

    for angle in [-5.0 * PI, -3.0 * PI, -PI, -0.2, 0.0, 0.2, PI, 3.0 * PI, 5.0 * PI] {
        let w = wrap_phase(angle);
        if !(-PI..=PI).contains(&w) {
            return Err(format!("wrapped phase {w} out of [-PI, PI] for {angle}"));
        }
    }
    assert_close(wrap_phase(PI), PI, 1.0e-12, "wrap_phase(+PI)")?;
    assert_close(wrap_phase(-PI), -PI, 1.0e-12, "wrap_phase(-PI)")?;

    if PhaseLockMode::Disabled.code() != 0
        || PhaseLockMode::IdentityLock.code() != 1
        || PhaseLockMode::ScaledIdentityLock.code() != 2
    {
        return Err("unexpected PhaseLockMode codes".to_string());
    }

    let ratio = 1.75_f64;
    let mut e_dis = PhaseVocoderEngine::new(make_test_config(
        64,
        16,
        ratio,
        PhaseLockMode::Disabled,
    ))
    .map_err(|e| e.to_string())?;
    let mut e_id = PhaseVocoderEngine::new(make_test_config(
        64,
        16,
        ratio,
        PhaseLockMode::IdentityLock,
    ))
    .map_err(|e| e.to_string())?;
    let mut e_scl = PhaseVocoderEngine::new(make_test_config(
        64,
        16,
        ratio,
        PhaseLockMode::ScaledIdentityLock,
    ))
    .map_err(|e| e.to_string())?;

    let num_bins = 33usize;
    let mut last_dis_hash = 0u64;
    let mut last_id_hash = 0u64;
    let mut last_scl_hash = 0u64;
    for frame_idx in 0..4 {
        let (mags, phases) = make_dual_peak_spectrum(num_bins, frame_idx, false);
        let f_dis = e_dis.process_frame(&mags, &phases).map_err(|e| e.to_string())?;
        let f_id = e_id.process_frame(&mags, &phases).map_err(|e| e.to_string())?;
        let f_scl = e_scl.process_frame(&mags, &phases).map_err(|e| e.to_string())?;

        if !f_dis.locked_peak_map.is_empty() {
            return Err("Disabled mode must not lock bins".to_string());
        }
        if f_id.peak_bins != vec![8, 20] || f_scl.peak_bins != vec![8, 20] {
            return Err(format!("unexpected peak bins: {:?}", f_id.peak_bins));
        }

        for k in 0..num_bins {
            let Some(&peak) = f_id.locked_peak_map.get(&k) else {
                return Err(format!("IdentityLock missing bin {k}"));
            };
            if k != peak {
                let expected_id = wrap_phase(
                    phases[k] + wrap_phase(f_id.synthesis_phases[peak] - phases[peak]),
                );
                assert_close(
                    f_id.synthesis_phases[k],
                    expected_id,
                    1.0e-12,
                    "IdentityLock phase relation",
                )?;
                let expected_scl = wrap_phase(
                    f_scl.synthesis_phases[peak] + wrap_phase(phases[k] - phases[peak]) * ratio,
                );
                assert_close(
                    f_scl.synthesis_phases[k],
                    expected_scl,
                    1.0e-12,
                    "ScaledIdentityLock phase relation",
                )?;
            }
        }
        last_dis_hash = f_dis.frame_fnv1a_64;
        last_id_hash = f_id.frame_fnv1a_64;
        last_scl_hash = f_scl.frame_fnv1a_64;
    }
    if last_dis_hash == last_id_hash || last_id_hash == last_scl_hash {
        return Err("distinct phase lock modes should yield distinct frame hashes".to_string());
    }

    let mut idle = PhaseVocoderEngine::idle();
    if idle.state() != EngineState::Idle || idle.state().code() != 0 {
        return Err("idle engine state mismatch".to_string());
    }
    if !matches!(
        idle.flush(),
        Err(PhaseVocoderError::InvalidStateTransition {
            from: EngineState::Idle,
            ..
        })
    ) {
        return Err("flushing idle engine must fail".to_string());
    }
    if !matches!(
        idle.process_frame(&[], &[]),
        Err(PhaseVocoderError::InvalidStateTransition {
            from: EngineState::Idle,
            ..
        })
    ) {
        return Err("processing on idle engine must fail".to_string());
    }

    let bad_len = vec![0.0_f64; num_bins - 1];
    let ok_len = vec![0.0_f64; num_bins];
    if !matches!(
        e_id.process_frame(&ok_len, &bad_len),
        Err(PhaseVocoderError::SpectrumLengthMismatch { .. })
    ) {
        return Err("phase length mismatch must be rejected".to_string());
    }
    let mut inf_mag = ok_len.clone();
    inf_mag[5] = f64::INFINITY;
    if !matches!(
        e_id.process_frame(&inf_mag, &ok_len),
        Err(PhaseVocoderError::NonFiniteValue { index: 5, .. })
    ) {
        return Err("infinite magnitude must be rejected".to_string());
    }
    Ok(())
}

#[test]
fn suite_fnv1a_sha256_determinism_and_canonical_bits() -> Result<(), String> {
    if canonicalize_f64_bits(0.0) != canonicalize_f64_bits(-0.0) {
        return Err("+0.0 and -0.0 must canonicalize to the same bits".to_string());
    }
    let nan_a = f64::from_bits(0x7ff8_0000_0000_0001);
    let nan_b = f64::from_bits(0xfff8_0000_0000_00ff);
    if canonicalize_f64_bits(nan_a) != 0x7ff8_0000_0000_0000
        || canonicalize_f64_bits(nan_b) != 0x7ff8_0000_0000_0000
    {
        return Err("all NaNs must canonicalize to quiet NaN pattern".to_string());
    }

    if fnv1a_64_bytes(b"") != FNV1A_OFFSET_BASIS {
        return Err("fnv1a empty vector mismatch".to_string());
    }
    if fnv1a_64_bytes(b"a") != 0xaf63_dc4c_8601_ec8c {
        return Err("fnv1a 'a' vector mismatch".to_string());
    }
    if fnv1a_64_bytes(b"foobar") != 0x8594_4171_f739_67e8 {
        return Err("fnv1a 'foobar' vector mismatch".to_string());
    }

    let long_input = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    let expected_long_sha =
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1";
    if sha256_hex(long_input) != expected_long_sha {
        return Err("sha256 NIST multi-block vector mismatch".to_string());
    }
    for chunk_size in [1usize, 3, 7, 16, 64] {
        let mut hasher = Sha256Hasher::new();
        for chunk in long_input.chunks(chunk_size) {
            hasher.update(chunk);
        }
        let streamed_hex = bytes_to_hex(&hasher.finalize());
        if streamed_hex != expected_long_sha
            || streamed_hex != bytes_to_hex(&sha256_bytes(long_input))
        {
            return Err(format!("streamed sha256 mismatch for chunk_size={chunk_size}"));
        }
    }

    let cfg = make_test_config(64, 16, 1.5, PhaseLockMode::ScaledIdentityLock);
    let mut e_pos = PhaseVocoderEngine::new(cfg).map_err(|e| e.to_string())?;
    let mut e_neg = PhaseVocoderEngine::new(cfg).map_err(|e| e.to_string())?;
    for frame_idx in 0..5 {
        let (m_pos, p_pos) = make_dual_peak_spectrum(33, frame_idx, false);
        let (m_neg, p_neg) = make_dual_peak_spectrum(33, frame_idx, true);
        let f_pos = e_pos.process_frame(&m_pos, &p_pos).map_err(|e| e.to_string())?;
        let f_neg = e_neg.process_frame(&m_neg, &p_neg).map_err(|e| e.to_string())?;
        if f_pos.frame_fnv1a_64 != f_neg.frame_fnv1a_64 {
            return Err("frame_fnv1a_64 must ignore signed zero difference".to_string());
        }
    }
    let c_pos = e_pos.compute_checksum();
    let c_neg = e_neg.compute_checksum();
    if c_pos != c_neg || c_pos.sha256_hex() != c_neg.sha256_hex() || c_pos.frames_processed != 5 {
        return Err("engine checksum must be bit-identical across +0.0/-0.0".to_string());
    }
    if e_pos.last_frame_fnv1a() != e_neg.last_frame_fnv1a() {
        return Err("last_frame_fnv1a mismatch".to_string());
    }

    let flushed = e_pos.flush().map_err(|e| e.to_string())?;
    if e_pos.state() != EngineState::Flushed || flushed == c_pos {
        return Err("flush must transition state and update checksum".to_string());
    }
    Ok(())
}

#[test]
fn suite_command_history_undo_redo_all_variants_and_bounds() -> Result<(), String> {
    if !matches!(
        CommandHistory::with_max_depth(0),
        Err(PhaseVocoderError::InvalidHistoryDepth { depth: 0 })
    ) {
        return Err("zero history depth must be rejected".to_string());
    }

    let base_cfg = make_test_config(128, 32, 1.0, PhaseLockMode::IdentityLock);
    let mut engine = PhaseVocoderEngine::new(base_cfg).map_err(|e| e.to_string())?;
    let mut history = CommandHistory::with_max_depth(4).map_err(|e| e.to_string())?;

    if !matches!(history.undo(&mut engine), Err(PhaseVocoderError::EmptyUndoStack)) {
        return Err("empty undo must fail".to_string());
    }
    if !matches!(history.redo(&mut engine), Err(PhaseVocoderError::EmptyRedoStack)) {
        return Err("empty redo must fail".to_string());
    }

    let c0 = engine.compute_checksum();
    let invalid_res = history.apply(&mut engine, EngineCommand::SetStretchRatio(9.9));
    if !matches!(invalid_res, Err(PhaseVocoderError::InvalidStretchRatio { .. })) {
        return Err("invalid command must return error".to_string());
    }
    if engine.compute_checksum() != c0 || history.undo_len() != 0 {
        return Err("failed command must leave engine and history untouched".to_string());
    }

    let r1 = history
        .apply(&mut engine, EngineCommand::SetStretchRatio(2.5))
        .map_err(|e| e.to_string())?;
    let c1 = engine.compute_checksum();
    let r2 = history
        .apply(
            &mut engine,
            EngineCommand::SetWindowConfig(WindowConfig {
                window_type: WindowFunction::Blackman,
                window_size: 128,
                periodic: false,
                normalize_cola: true,
            }),
        )
        .map_err(|e| e.to_string())?;
    let c2 = engine.compute_checksum();
    let r3 = history
        .apply(&mut engine, EngineCommand::SetAnalysisHop(64))
        .map_err(|e| e.to_string())?;
    let c3 = engine.compute_checksum();
    let r4 = history
        .apply(
            &mut engine,
            EngineCommand::SetPhaseLockMode(PhaseLockMode::ScaledIdentityLock),
        )
        .map_err(|e| e.to_string())?;
    let c4 = engine.compute_checksum();

    if !(r1.command_id == 1 && r2.command_id == 2 && r3.command_id == 3 && r4.command_id == 4) {
        return Err("command_id must increment monotonically".to_string());
    }
    if r1.before_fnv1a != c0.fnv1a_64 || r1.after_fnv1a != c1.fnv1a_64 {
        return Err("command checksum snapshot mismatch".to_string());
    }

    history.undo(&mut engine).map_err(|e| e.to_string())?;
    if engine.compute_checksum() != c3 || history.redo_len() != 1 {
        return Err("undo r4 checksum mismatch".to_string());
    }
    history.undo(&mut engine).map_err(|e| e.to_string())?;
    if engine.compute_checksum() != c2 {
        return Err("undo r3 checksum mismatch".to_string());
    }
    history.undo(&mut engine).map_err(|e| e.to_string())?;
    if engine.compute_checksum() != c1 {
        return Err("undo r2 checksum mismatch".to_string());
    }
    history.undo(&mut engine).map_err(|e| e.to_string())?;
    if engine.compute_checksum() != c0 || history.can_undo() {
        return Err("undo r1 must restore initial checksum".to_string());
    }

    history.redo(&mut engine).map_err(|e| e.to_string())?;
    history.redo(&mut engine).map_err(|e| e.to_string())?;
    history.redo(&mut engine).map_err(|e| e.to_string())?;
    history.redo(&mut engine).map_err(|e| e.to_string())?;
    if engine.compute_checksum() != c4 || history.can_redo() {
        return Err("redo chain must restore c4".to_string());
    }

    history.undo(&mut engine).map_err(|e| e.to_string())?;
    let alt_cfg = make_test_config(256, 64, 0.5, PhaseLockMode::Disabled);
    history
        .apply(&mut engine, EngineCommand::SetFullConfig(alt_cfg))
        .map_err(|e| e.to_string())?;
    if history.can_redo() {
        return Err("applying new command must clear redo stack".to_string());
    }
    if engine.config() != alt_cfg || engine.bins().len() != 129 {
        return Err("SetFullConfig with larger window must reinitialize bins".to_string());
    }

    let (mags, phases) = make_dual_peak_spectrum(129, 0, false);
    engine.process_frame(&mags, &phases).map_err(|e| e.to_string())?;
    if engine.frames_processed() != 1 {
        return Err("expected 1 frame processed".to_string());
    }
    history
        .apply(&mut engine, EngineCommand::ResetPhaseState)
        .map_err(|e| e.to_string())?;
    if engine.frames_processed() != 0 || engine.state() != EngineState::Configured {
        return Err("ResetPhaseState must reset frames and state".to_string());
    }
    if history.undo_len() != 4 {
        return Err(format!(
            "history depth cap must remain 4, got {}",
            history.undo_len()
        ));
    }

    history.clear();
    if history.can_undo()
        || history.can_redo()
        || history.undo_len() != 0
        || history.redo_len() != 0
    {
        return Err("clear must empty both stacks".to_string());
    }
    Ok(())
}
