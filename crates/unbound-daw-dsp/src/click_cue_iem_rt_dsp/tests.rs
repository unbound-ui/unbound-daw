use assert_no_alloc::assert_no_alloc;

use super::{ClickCueIemRtEngine, ClickVoicePreset, RtClickEvent};

const SAMPLE_RATE: f32 = 48_000.0;

fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = buf.iter().map(|s| s * s).sum();
    (sum_sq / buf.len() as f32).sqrt()
}

fn peak_dbfs(buf: &[f32]) -> f32 {
    let peak = buf.iter().fold(0.0_f32, |acc, s| acc.max(s.abs()));
    if peak > 1e-6 {
        20.0 * peak.log10()
    } else {
        -120.0
    }
}

#[test]
fn click_presets_produce_finite_audible_output() {
    let presets = [
        ClickVoicePreset::PrecisionDigital,
        ClickVoicePreset::MapleWoodblock,
        ClickVoicePreset::HiHatTight,
        ClickVoicePreset::CowbellLive,
    ];
    for preset in presets {
        let mut engine = ClickCueIemRtEngine::new(SAMPLE_RATE, -1.0);
        let events = [
            RtClickEvent {
                sample_offset: 0,
                accent_gain: 1.0,
                is_downbeat: true,
                preset,
            },
            RtClickEvent {
                sample_offset: 256,
                accent_gain: 0.7,
                is_downbeat: false,
                preset,
            },
        ];
        let mut out_l = [0.0_f32; 512];
        let mut out_r = [0.0_f32; 512];
        engine.process_click_block(&events, &mut out_l, &mut out_r);
        assert!(out_l.iter().all(|s| s.is_finite()));
        assert!(out_r.iter().all(|s| s.is_finite()));
        assert!(rms(&out_l) > 0.05);
        assert_eq!(out_l, out_r);
    }
}

#[test]
fn brickwall_limiter_clamps_plus_12_dbfs_transient() {
    let ceiling_dbfs = -1.0_f32;
    let mut engine = ClickCueIemRtEngine::new(SAMPLE_RATE, ceiling_dbfs);
    let burst_lin = 10.0_f32.powf(12.0 / 20.0);
    let click_in = [0.0_f32; 512];
    let cue_in = [0.0_f32; 512];
    let mut backing_l = [0.0_f32; 512];
    let mut backing_r = [0.0_f32; 512];
    for i in 64..192 {
        let wave = (i as f32 * 0.25).sin();
        backing_l[i] = wave * burst_lin;
        backing_r[i] = -wave * burst_lin;
    }
    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];

    let telemetry = engine.process_iem_bus(
        &click_in,
        &cue_in,
        &backing_l,
        &backing_r,
        0.0,
        1.0,
        false,
        &mut out_l,
        &mut out_r,
    );

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    assert!(peak_dbfs(&out_l) <= ceiling_dbfs + 0.05);
    assert!(peak_dbfs(&out_r) <= ceiling_dbfs + 0.05);
    assert!(telemetry.peak_l_dbfs <= ceiling_dbfs + 0.05);
    assert!(telemetry.peak_r_dbfs <= ceiling_dbfs + 0.05);
    assert!(telemetry.limiter_gr_db > 10.0);

    engine.set_hearing_ceiling_dbfs(-6.0);
    let mut out_l2 = [0.0_f32; 512];
    let mut out_r2 = [0.0_f32; 512];
    let telemetry2 = engine.process_iem_bus(
        &click_in,
        &cue_in,
        &backing_l,
        &backing_r,
        0.0,
        1.0,
        false,
        &mut out_l2,
        &mut out_r2,
    );
    assert!(telemetry2.peak_l_dbfs <= -6.0 + 0.05);
    assert!(telemetry2.peak_r_dbfs <= -6.0 + 0.05);
}

#[test]
fn cue_ducking_attenuates_and_recovers_smoothly() {
    let mut engine = ClickCueIemRtEngine::new(SAMPLE_RATE, -1.0);
    let block = 1_024_usize;
    let click_in = vec![0.0_f32; block];
    let silent_cue = vec![0.0_f32; block];
    let active_cue = vec![0.2_f32; block];
    let backing_l = vec![0.25_f32; block];
    let backing_r = vec![0.25_f32; block];
    let mut out_l = vec![0.0_f32; block];
    let mut out_r = vec![0.0_f32; block];

    let baseline = engine.process_iem_bus(
        &click_in,
        &silent_cue,
        &backing_l,
        &backing_r,
        12.0,
        1.0,
        true,
        &mut out_l,
        &mut out_r,
    );
    let baseline_rms = rms(&out_r);
    assert!(!baseline.cue_duck_active);

    let mut duck_telemetry = baseline;
    for _ in 0..4 {
        duck_telemetry = engine.process_iem_bus(
            &click_in,
            &active_cue,
            &backing_l,
            &backing_r,
            12.0,
            1.0,
            true,
            &mut out_l,
            &mut out_r,
        );
    }
    let ducked_rms = rms(&out_r);
    assert!(duck_telemetry.cue_duck_active);
    assert!(ducked_rms < baseline_rms * 0.45);

    for _ in 0..48 {
        duck_telemetry = engine.process_iem_bus(
            &click_in,
            &silent_cue,
            &backing_l,
            &backing_r,
            12.0,
            1.0,
            true,
            &mut out_l,
            &mut out_r,
        );
    }
    let recovered_rms = rms(&out_r);
    assert!(!duck_telemetry.cue_duck_active);
    assert!(recovered_rms > baseline_rms * 0.90);
}

#[test]
fn split_mono_routes_click_left_and_backing_right() {
    let mut engine = ClickCueIemRtEngine::new(SAMPLE_RATE, -1.0);
    let click_in = [0.35_f32; 128];
    let cue_in = [0.0_f32; 128];
    let backing_l = [0.4_f32; 128];
    let backing_r = [0.2_f32; 128];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    let _ = engine.process_iem_bus(
        &click_in,
        &cue_in,
        &backing_l,
        &backing_r,
        0.0,
        1.0,
        true,
        &mut out_l,
        &mut out_r,
    );

    assert!(out_l.iter().all(|s| (*s - 0.35).abs() < 1e-4));
    assert!(out_r.iter().all(|s| (*s - 0.30).abs() < 1e-4));
}

#[test]
fn nan_inf_inputs_never_propagate_and_sustained_warning_triggers() {
    let mut engine = ClickCueIemRtEngine::new(SAMPLE_RATE, -1.0);
    let click_in = [f32::NAN; 256];
    let cue_in = [f32::INFINITY; 256];
    let backing_l = [f32::NEG_INFINITY; 256];
    let backing_r = [0.0_f32; 256];
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];

    let tel_bad = engine.process_iem_bus(
        &click_in,
        &cue_in,
        &backing_l,
        &backing_r,
        f32::NAN,
        f32::INFINITY,
        false,
        &mut out_l,
        &mut out_r,
    );
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    assert!(tel_bad.peak_l_dbfs.is_finite());
    assert!(tel_bad.peak_r_dbfs.is_finite());

    let hot_l = [0.8_f32; 2_048];
    let hot_r = [0.8_f32; 2_048];
    let zero = [0.0_f32; 2_048];
    let mut hot_out_l = [0.0_f32; 2_048];
    let mut hot_out_r = [0.0_f32; 2_048];
    let mut warned = false;
    for _ in 0..24 {
        let tel = engine.process_iem_bus(
            &zero,
            &zero,
            &hot_l,
            &hot_r,
            0.0,
            1.0,
            false,
            &mut hot_out_l,
            &mut hot_out_r,
        );
        if tel.sustained_warning {
            warned = true;
        }
    }
    assert!(warned);

    engine.reset();
    let quiet = engine.process_iem_bus(
        &zero[..64],
        &zero[..64],
        &zero[..64],
        &zero[..64],
        0.0,
        1.0,
        false,
        &mut hot_out_l[..64],
        &mut hot_out_r[..64],
    );
    assert!(!quiet.sustained_warning);
    assert!(!quiet.cue_duck_active);
}

#[test]
fn rt_hot_path_zero_alloc_under_assert_no_alloc() {
    let mut engine = ClickCueIemRtEngine::new(SAMPLE_RATE, -1.0);
    let events = [
        RtClickEvent {
            sample_offset: 0,
            accent_gain: 1.0,
            is_downbeat: true,
            preset: ClickVoicePreset::PrecisionDigital,
        },
        RtClickEvent {
            sample_offset: 64,
            accent_gain: 0.75,
            is_downbeat: false,
            preset: ClickVoicePreset::MapleWoodblock,
        },
        RtClickEvent {
            sample_offset: 128,
            accent_gain: 0.65,
            is_downbeat: false,
            preset: ClickVoicePreset::HiHatTight,
        },
        RtClickEvent {
            sample_offset: 192,
            accent_gain: 0.85,
            is_downbeat: true,
            preset: ClickVoicePreset::CowbellLive,
        },
    ];
    let mut click_l = [0.0_f32; 256];
    let mut click_r = [0.0_f32; 256];
    let cue_in = [0.1_f32; 256];
    let back_l = [0.4_f32; 256];
    let back_r = [0.4_f32; 256];
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];

    let telemetry = assert_no_alloc(|| {
        engine.process_click_block(&events, &mut click_l, &mut click_r);
        engine.process_iem_bus(
            &click_l,
            &cue_in,
            &back_l,
            &back_r,
            9.0,
            1.2,
            false,
            &mut out_l,
            &mut out_r,
        )
    });

    assert!(telemetry.peak_l_dbfs.is_finite());
    assert!(telemetry.peak_r_dbfs.is_finite());
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}
