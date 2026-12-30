use std::f64::consts::PI;

use assert_no_alloc::assert_no_alloc;

use crate::{BLOCK_FRAMES, RenderSeed};

use super::{
    CodecClipRiskLevel, ComplianceDspError, DeliveryPlatform, EdgeClickPosition, LossyCodecKind,
    OversampledTruePeakDetector, PlatformComplianceStatus, PlatformNormSimulator,
    all_delivery_platforms, compute_platform_normalization_gain_db, dbtp_to_linear,
    linear_peak_to_dbtp, measure_bs1770_4, platform_target_spec, predict_lossy_codec_clipping,
    scan_master_compliance,
};

fn make_stereo_sine(
    sample_rate_hz: u32,
    freq_hz: f64,
    amp_l: f64,
    amp_r: f64,
    duration_secs: f64,
) -> (Vec<f64>, Vec<f64>) {
    let frames = (f64::from(sample_rate_hz) * duration_secs).round() as usize;
    let sr = f64::from(sample_rate_hz);
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for n in 0..frames {
        let phase = 2.0 * PI * freq_hz * (n as f64) / sr;
        let s = phase.sin();
        left.push(amp_l * s);
        right.push(amp_r * s);
    }
    (left, right)
}

#[test]
fn bs1770_loudness_accuracy_across_standard_sample_rates() -> Result<(), ComplianceDspError> {
    for sr in [44_100_u32, 48_000, 88_200, 96_000] {
        let (l0, r0) = make_stereo_sine(sr, 1_000.0, 1.0, 1.0, 2.0);
        let m0 = measure_bs1770_4(&l0, &r0, sr)?;
        assert!(
            m0.integrated_lufs.abs() <= 0.1,
            "sr={sr} stereo 1kHz 0dBFS expected 0.0 LUFS, got {}",
            m0.integrated_lufs
        );

        let amp_minus18 = dbtp_to_linear(-18.0);
        let (l18, r18) = make_stereo_sine(sr, 1_000.0, amp_minus18, amp_minus18, 2.0);
        let m18 = measure_bs1770_4(&l18, &r18, sr)?;
        assert!(
            (m18.integrated_lufs - (-18.0)).abs() <= 0.1,
            "sr={sr} stereo 1kHz -18dBFS expected -18.0 LUFS, got {}",
            m18.integrated_lufs
        );

        let (lm, rm) = make_stereo_sine(sr, 1_000.0, 1.0, 0.0, 2.0);
        let mm = measure_bs1770_4(&lm, &rm, sr)?;
        assert!(
            (mm.integrated_lufs - (-3.0103)).abs() <= 0.1,
            "sr={sr} mono 1kHz 0dBFS expected -3.01 LUFS, got {}",
            mm.integrated_lufs
        );

        let (l100, r100) = make_stereo_sine(sr, 100.0, 1.0, 1.0, 2.0);
        let m100 = measure_bs1770_4(&l100, &r100, sr)?;
        assert!(
            (m100.integrated_lufs - (-1.869)).abs() <= 0.1,
            "sr={sr} stereo 100Hz 0dBFS expected ~-1.869 LUFS, got {}",
            m100.integrated_lufs
        );
    }
    Ok(())
}

#[test]
fn bs1770_dual_gating_ignores_minus75_lufs_silence_and_measures_lra()
-> Result<(), ComplianceDspError> {
    let sr = 48_000_u32;
    let quiet_amp = dbtp_to_linear(-75.0);
    let active_amp = dbtp_to_linear(-14.0);
    let (mut left, mut right) = make_stereo_sine(sr, 1_000.0, quiet_amp, quiet_amp, 4.0);
    let (act_l, act_r) = make_stereo_sine(sr, 1_000.0, active_amp, active_amp, 12.0);
    left.extend_from_slice(&act_l);
    right.extend_from_slice(&act_r);

    let m = measure_bs1770_4(&left, &right, sr)?;
    assert!(
        (m.integrated_lufs - (-14.0)).abs() <= 0.1,
        "dual gate failed: expected -14.0 LUFS, got {}",
        m.integrated_lufs
    );

    let low_dyn_amp = dbtp_to_linear(-22.0);
    let high_dyn_amp = dbtp_to_linear(-12.0);
    let (mut dyn_l, mut dyn_r) = make_stereo_sine(sr, 1_000.0, low_dyn_amp, low_dyn_amp, 5.0);
    let (hi_l, hi_r) = make_stereo_sine(sr, 1_000.0, high_dyn_amp, high_dyn_amp, 5.0);
    dyn_l.extend_from_slice(&hi_l);
    dyn_r.extend_from_slice(&hi_r);

    let dyn_m = measure_bs1770_4(&dyn_l, &dyn_r, sr)?;
    assert!(
        dyn_m.lra_lu >= 5.0 && dyn_m.lra_lu <= 11.0,
        "expected LRA around 8..10 LU, got {}",
        dyn_m.lra_lu
    );
    assert!(dyn_m.plr_db > 0.0);
    Ok(())
}

#[test]
fn true_peak_4x_intersample_quarter_nyquist_45_deg_accuracy() {
    for sr in [44_100_u32, 48_000] {
        let frames = (sr as usize) / 2;
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        for n in 0..frames {
            let phase = (PI * 0.5) * (n as f64) + PI * 0.25;
            let sample = 2.0_f64.sqrt() * phase.sin();
            left.push(sample);
            right.push(sample);
        }
        let measured_dbtp = OversampledTruePeakDetector::measure_slice_dbtp(&left, &right);
        let expected_dbtp = 20.0 * 2.0_f64.sqrt().log10();
        assert!(
            (measured_dbtp - expected_dbtp).abs() <= 0.1,
            "sr={sr} expected +{expected_dbtp:.3} dBTP, got {measured_dbtp:.3} dBTP"
        );
    }

    let mut det = OversampledTruePeakDetector::new();
    let nan_peak = det.process_frame(f64::NAN, f64::INFINITY);
    assert!(nan_peak.is_finite() && nan_peak == 0.0);
    assert_eq!(linear_peak_to_dbtp(0.0), super::SILENCE_FLOOR_DBTP);
}

#[test]
fn five_platform_specs_and_youtube_turn_down_only() {
    let platforms = all_delivery_platforms();
    assert_eq!(platforms.len(), 5);

    let sp = platform_target_spec(DeliveryPlatform::Spotify);
    assert_eq!(sp.target_lufs, -14.0);
    assert_eq!(sp.true_peak_ceiling_dbtp, -1.0);
    assert!(!sp.turn_down_only);

    let am = platform_target_spec(DeliveryPlatform::AppleMusic);
    assert_eq!(am.target_lufs, -16.0);
    assert_eq!(am.true_peak_ceiling_dbtp, -1.0);
    assert_eq!(am.default_codec, LossyCodecKind::AacLc256);

    let yt = platform_target_spec(DeliveryPlatform::YouTube);
    assert_eq!(yt.target_lufs, -14.0);
    assert_eq!(yt.true_peak_ceiling_dbtp, -1.0);
    assert!(yt.turn_down_only);
    assert_eq!(yt.default_codec, LossyCodecKind::Opus128);

    let ebu = platform_target_spec(DeliveryPlatform::EbuR128Broadcast);
    assert_eq!(ebu.target_lufs, -23.0);
    assert_eq!(ebu.true_peak_ceiling_dbtp, -1.0);
    assert_eq!(ebu.tolerance_lu, 0.5);

    let cd = platform_target_spec(DeliveryPlatform::ClubCd);
    assert_eq!(cd.target_lufs, -9.0);
    assert_eq!(cd.true_peak_ceiling_dbtp, -0.3);

    let yt_quiet_gain =
        compute_platform_normalization_gain_db(DeliveryPlatform::YouTube, -20.0, Some(-4.0));
    assert_eq!(yt_quiet_gain, 0.0);

    let yt_loud_gain =
        compute_platform_normalization_gain_db(DeliveryPlatform::YouTube, -10.0, Some(-1.0));
    assert!((yt_loud_gain - (-4.0)).abs() <= 1e-9);

    let sp_headroom_cap =
        compute_platform_normalization_gain_db(DeliveryPlatform::Spotify, -18.0, Some(-2.0));
    assert!((sp_headroom_cap - 1.0).abs() <= 1e-9);

    for p in platforms {
        assert!(!p.display_name_zh_cn().is_empty());
    }
}

#[test]
fn lossy_codec_clipping_predictor_flags_near_zero_dbtp_hf_signal() -> Result<(), ComplianceDspError>
{
    let sr = 48_000_u32;
    let frames = sr as usize;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let sr_f = f64::from(sr);
    for n in 0..frames {
        let t = (n as f64) / sr_f;
        let raw = 0.72 * (2.0 * PI * 14_500.0 * t).sin() + 0.34 * (2.0 * PI * 18_200.0 * t).sin();
        let clipped = raw.clamp(-0.985, 0.985);
        left.push(clipped);
        right.push(clipped);
    }

    let seed = RenderSeed::new(0x5370_0003);
    let pred_a = predict_lossy_codec_clipping(&left, &right, sr, DeliveryPlatform::ClubCd, seed)?;
    let pred_b = predict_lossy_codec_clipping(&left, &right, sr, DeliveryPlatform::ClubCd, seed)?;
    assert_eq!(pred_a, pred_b);
    assert_eq!(pred_a.risk_level, CodecClipRiskLevel::CodecClipRisk);
    assert!(pred_a.recommended_extra_headroom_db > 0.0);
    assert!(pred_a.predicted_codec_tp_dbtp >= pred_a.post_norm_true_peak_dbtp);
    Ok(())
}

#[test]
fn qc_scanner_detects_tp_violation_dc_offset_and_phase_inversion_within_16_samples()
-> Result<(), ComplianceDspError> {
    let sr = 48_000_u32;
    let total_frames = (sr as usize) * 3;
    let sr_f = f64::from(sr);
    let base_amp = dbtp_to_linear(-16.0);
    let dc_inject = 0.02_f64;

    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    let inv_start = (sr as usize) * 2;
    let inv_end = (sr as usize) * 5 / 2;
    let fade_len = 480_usize;

    for n in 0..total_frames {
        let fade_in = if n < fade_len {
            (n as f64) / (fade_len as f64)
        } else {
            1.0
        };
        let fade_out = if n + fade_len >= total_frames {
            ((total_frames - 1 - n) as f64) / (fade_len as f64)
        } else {
            1.0
        };
        let env = fade_in.min(fade_out);
        let s = base_amp * env * (2.0 * PI * 440.0 * (n as f64) / sr_f).sin();
        let l = s + dc_inject;
        let r = if n >= inv_start && n < inv_end {
            -s + dc_inject
        } else {
            s + dc_inject
        };
        left.push(l);
        right.push(r);
    }

    let tp_inject_frame = (sr as usize) * 3 / 2;
    left[tp_inject_frame] = 0.99;
    right[tp_inject_frame] = 0.99;

    let report = scan_master_compliance(&left, &right, sr, RenderSeed::new(42))?;

    assert_eq!(report.platform_results.len(), 5);
    assert!(report.dc_offset_alert);
    assert!((report.dc_offset_l - dc_inject).abs() < 0.002);
    assert!((report.dc_offset_r - dc_inject).abs() < 0.002);

    let tp_hit = report
        .true_peak_violations
        .iter()
        .min_by_key(|ev| ev.sample_frame.abs_diff(tp_inject_frame as u64));
    assert!(tp_hit.is_some(), "expected injected true peak violation");
    if let Some(ev) = tp_hit {
        let tp_err = ev.sample_frame.abs_diff(tp_inject_frame as u64);
        assert!(
            tp_err <= 16,
            "true peak timestamp error {tp_err} > 16 samples (got {}, expected {})",
            ev.sample_frame,
            tp_inject_frame
        );
    }

    assert!(
        !report.phase_inversion_regions.is_empty(),
        "expected injected phase inversion region [2.0s, 2.5s]"
    );
    let reg = report.phase_inversion_regions[0];
    let start_err = reg.start_frame.abs_diff(inv_start as u64);
    let end_err = reg.end_frame.abs_diff(inv_end as u64);
    assert!(
        start_err <= 16 && end_err <= 16,
        "phase inversion boundary error start={start_err}, end={end_err} > 16 (got {}..{}, expected {}..{})",
        reg.start_frame,
        reg.end_frame,
        inv_start,
        inv_end
    );
    assert!(reg.min_correlation < -0.5);
    assert!(reg.mono_cancellation_db < -6.0);
    assert!(report.edge_click_warnings.is_empty());

    let mut click_l = vec![0.4_f64; 4800];
    let mut click_r = vec![0.4_f64; 4800];
    click_l[0] = 0.4;
    click_r[4799] = -0.4;
    let click_rep = scan_master_compliance(&click_l, &click_r, sr, RenderSeed::new(7))?;
    assert!(
        click_rep
            .edge_click_warnings
            .iter()
            .any(|w| w.position == EdgeClickPosition::Start)
    );
    assert!(
        click_rep
            .edge_click_warnings
            .iter()
            .any(|w| w.position == EdgeClickPosition::End)
    );
    assert!(
        click_rep
            .platform_results
            .values()
            .any(|e| e.status == PlatformComplianceStatus::Fail
                || e.status == PlatformComplianceStatus::Warn)
    );
    Ok(())
}

#[test]
fn rt_platform_norm_simulator_zero_alloc_and_offline_determinism() {
    let sr = 48_000_u32;
    let total_blocks = 512_usize;
    let total_frames = total_blocks * BLOCK_FRAMES;
    let (src_l, src_r) = make_stereo_sine(sr, 1_000.0, 0.5, 0.5, (total_frames as f64) / 48_000.0);

    let mut rt_sim = PlatformNormSimulator::new(sr);
    let mut off_sim = PlatformNormSimulator::new(sr);
    rt_sim.set_platform(Some(DeliveryPlatform::Spotify), -10.0, true);
    off_sim.set_platform(Some(DeliveryPlatform::Spotify), -10.0, true);

    let mut rt_l = src_l.clone();
    let mut rt_r = src_r.clone();
    let mut off_l = src_l.clone();
    let mut off_r = src_r.clone();

    off_sim.process_offline(&mut off_l, &mut off_r);

    let mut scratch_l = [0.0_f64; BLOCK_FRAMES];
    let mut scratch_r = [0.0_f64; BLOCK_FRAMES];
    let platforms = all_delivery_platforms();

    assert_no_alloc(|| {
        for block in 0..total_blocks {
            let start = block * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            rt_sim.process_block(&mut rt_l[start..end], &mut rt_r[start..end]);
            let _snap = rt_sim.live_snapshot();
        }

        let mut switch_sim = PlatformNormSimulator::new(sr);
        for (idx, &platform) in platforms.iter().enumerate() {
            switch_sim.set_platform(Some(platform), -11.5, idx % 2 == 0);
            scratch_l.fill(0.25);
            scratch_r.fill(-0.25);
            switch_sim.process_block(&mut scratch_l, &mut scratch_r);
            let _snap = switch_sim.live_snapshot();
        }
        switch_sim.set_platform(None, -11.5, false);
        switch_sim.process_block(&mut scratch_l, &mut scratch_r);
    });

    let mut max_diff = 0.0_f64;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        let dl = (rt_l[i] - off_l[i]).abs();
        let dr = (rt_r[i] - off_r[i]).abs();
        max_diff = max_diff.max(dl).max(dr);
    }
    assert!(
        max_diff <= 1e-6,
        "RT vs offline max error {max_diff} exceeds 1e-6"
    );

    let snap_rt = rt_sim.live_snapshot();
    let snap_off = off_sim.live_snapshot();
    assert_eq!(snap_rt.active_platform, Some(DeliveryPlatform::Spotify));
    assert!(snap_rt.codec_preview_enabled);
    assert!((snap_rt.integrated_lufs - snap_off.integrated_lufs).abs() <= 1e-6);
    assert!((snap_rt.true_peak_dbtp - snap_off.true_peak_dbtp).abs() <= 1e-6);
}

#[test]
fn input_validation_rejects_invalid_buffers() {
    let empty: [f64; 0] = [];
    assert_eq!(
        measure_bs1770_4(&empty, &empty, 48_000),
        Err(ComplianceDspError::EmptyAudio)
    );
    assert_eq!(
        measure_bs1770_4(&[0.1, 0.2], &[0.1], 48_000),
        Err(ComplianceDspError::ChannelLengthMismatch { left: 2, right: 1 })
    );
    assert_eq!(
        measure_bs1770_4(&[0.1], &[0.1], 1_000),
        Err(ComplianceDspError::UnsupportedSampleRate(1_000))
    );
}
