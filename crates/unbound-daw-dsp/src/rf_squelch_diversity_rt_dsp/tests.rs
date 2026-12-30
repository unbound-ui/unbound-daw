use assert_no_alloc::assert_no_alloc;

use super::{
    DiversitySelection, MAX_RT_BLOCK_FRAMES, PILOT_TONE_FREQ_HZ, RfDspError, RfFrameControl,
    RfSquelchDiversityConfig, RfSquelchDiversityProcessor,
};

fn default_config() -> RfSquelchDiversityConfig {
    RfSquelchDiversityConfig {
        sample_rate_hz: 48_000.0,
        squelch_open_dbm: -80.0,
        squelch_close_dbm: -88.0,
        attack_ms: 1.0,
        release_ms: 5.0,
        diversity_crossfade_ms: 2.0,
        despike_slew_limit: 0.4,
        require_pilot_tone: true,
    }
}

fn make_processor(
    config: RfSquelchDiversityConfig,
) -> Result<RfSquelchDiversityProcessor, RfDspError> {
    RfSquelchDiversityProcessor::new(config)
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut bad_sr = default_config();
    bad_sr.sample_rate_hz = 22_050.0;
    assert_eq!(
        make_processor(bad_sr).err(),
        Some(RfDspError::InvalidSampleRate)
    );

    let mut bad_hyst = default_config();
    bad_hyst.squelch_open_dbm = -90.0;
    bad_hyst.squelch_close_dbm = -80.0;
    assert_eq!(
        make_processor(bad_hyst).err(),
        Some(RfDspError::InvalidSquelchHysteresis)
    );

    let mut bad_tc = default_config();
    bad_tc.attack_ms = 0.0;
    assert_eq!(
        make_processor(bad_tc).err(),
        Some(RfDspError::InvalidTimeConstant)
    );

    let mut bad_slew = default_config();
    bad_slew.despike_slew_limit = f32::NAN;
    assert_eq!(
        make_processor(bad_slew).err(),
        Some(RfDspError::InvalidTimeConstant)
    );

    assert!((PILOT_TONE_FREQ_HZ - 32_768.0).abs() < f32::EPSILON);
}

#[test]
fn buffer_length_validation_enforces_rt_cap() -> Result<(), RfDspError> {
    let mut proc = make_processor(default_config())?;
    let a = [0.1_f32; 16];
    let b = [0.1_f32; 8];
    let bk = [0.0_f32; 16];
    let mut out = [0.0_f32; 16];
    let ctrl = RfFrameControl {
        rssi_a_dbm: -65.0,
        rssi_b_dbm: -70.0,
        pilot_locked_a: true,
        pilot_locked_b: true,
        force_backup_bus: false,
    };
    assert_eq!(
        proc.process_block_rt(&a, &b, &bk, ctrl, &mut out).err(),
        Some(RfDspError::BufferLengthMismatch)
    );

    let oversized = vec![0.0_f32; MAX_RT_BLOCK_FRAMES + 1];
    let mut oversized_out = vec![0.0_f32; MAX_RT_BLOCK_FRAMES + 1];
    assert_eq!(
        proc.process_block_rt(&oversized, &oversized, &oversized, ctrl, &mut oversized_out)
            .err(),
        Some(RfDspError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn rt_process_block_zero_heap_alloc() -> Result<(), RfDspError> {
    let mut proc = make_processor(default_config())?;
    let a = [0.25_f32; 512];
    let b = [-0.25_f32; 512];
    let bk = [0.05_f32; 512];
    let mut out = [0.0_f32; 512];
    let ctrl = RfFrameControl {
        rssi_a_dbm: -68.0,
        rssi_b_dbm: -74.0,
        pilot_locked_a: true,
        pilot_locked_b: true,
        force_backup_bus: false,
    };

    let final_snap = assert_no_alloc(|| {
        let mut last = proc.meter_snapshot();
        let mut block = 0;
        while block < 1000 {
            if let Ok(snap) = proc.process_block_rt(&a, &b, &bk, ctrl, &mut out) {
                last = snap;
            }
            block += 1;
        }
        last
    });

    assert!(final_snap.squelch_gain > 0.99);
    assert!(!final_snap.dropout_muted);
    Ok(())
}

#[test]
fn rt_vs_offline_numerical_parity() -> Result<(), RfDspError> {
    let total_frames = MAX_RT_BLOCK_FRAMES * 2 + 373;
    let mut a = vec![0.0_f32; total_frames];
    let mut b = vec![0.0_f32; total_frames];
    let mut bk = vec![0.0_f32; total_frames];
    let mut idx = 0;
    while idx < total_frames {
        let phase = (idx as f32) * 0.04;
        a[idx] = phase.sin() * 0.5;
        b[idx] = (phase * 0.5).cos() * 0.4;
        bk[idx] = 0.0;
        idx += 1;
    }

    let ctrl = RfFrameControl {
        rssi_a_dbm: -72.0,
        rssi_b_dbm: -64.0,
        pilot_locked_a: true,
        pilot_locked_b: true,
        force_backup_bus: false,
    };

    let mut proc_rt = make_processor(default_config())?;
    let mut out_rt = vec![0.0_f32; total_frames];
    let mut offset = 0;
    while offset < total_frames {
        let end = (offset + 512).min(total_frames);
        let _ = proc_rt.process_block_rt(
            &a[offset..end],
            &b[offset..end],
            &bk[offset..end],
            ctrl,
            &mut out_rt[offset..end],
        )?;
        offset = end;
    }

    let mut proc_offline = make_processor(default_config())?;
    let mut out_offline = vec![0.0_f32; total_frames];
    let _ = proc_offline.process_offline_buffer(&a, &b, &bk, ctrl, &mut out_offline)?;

    let mut max_err: f32 = 0.0;
    let mut i = 0;
    while i < total_frames {
        let err = (out_rt[i] - out_offline[i]).abs();
        if err > max_err {
            max_err = err;
        }
        i += 1;
    }
    assert!(max_err <= 1e-6);
    Ok(())
}

#[test]
fn squelch_hysteresis_diversity_crossfade_and_despike() -> Result<(), RfDspError> {
    let mut cfg = default_config();
    cfg.despike_slew_limit = 0.2;
    let mut proc = make_processor(cfg)?;

    let a_const = [0.5_f32; 1024];
    let b_const = [-0.5_f32; 1024];
    let bk_const = [0.1_f32; 1024];
    let mut out = [0.0_f32; 1024];

    let ctrl_closed = RfFrameControl {
        rssi_a_dbm: -84.0,
        rssi_b_dbm: -85.0,
        pilot_locked_a: true,
        pilot_locked_b: true,
        force_backup_bus: false,
    };
    let snap_closed =
        proc.process_block_rt(&a_const, &b_const, &bk_const, ctrl_closed, &mut out)?;
    assert!(snap_closed.dropout_muted);
    assert!(snap_closed.squelch_gain <= 1e-6);

    let ctrl_open_a = RfFrameControl {
        rssi_a_dbm: -70.0,
        rssi_b_dbm: -78.0,
        pilot_locked_a: true,
        pilot_locked_b: true,
        force_backup_bus: false,
    };
    let snap_open = proc.process_block_rt(&a_const, &b_const, &bk_const, ctrl_open_a, &mut out)?;
    assert!(!snap_open.dropout_muted);
    assert!(snap_open.squelch_gain > 0.99);
    assert_eq!(snap_open.active_selection, DiversitySelection::BranchA);

    let snap_hold = proc.process_block_rt(&a_const, &b_const, &bk_const, ctrl_closed, &mut out)?;
    assert!(!snap_hold.dropout_muted);

    let ctrl_switch_b = RfFrameControl {
        rssi_a_dbm: -76.0,
        rssi_b_dbm: -62.0,
        pilot_locked_a: true,
        pilot_locked_b: true,
        force_backup_bus: false,
    };
    let mut prev = out[1023];
    let mut b_buf = b_const;
    b_buf[32] = 0.95;
    b_buf[64] = f32::NAN;
    b_buf[65] = f32::INFINITY;
    b_buf[66] = f32::NEG_INFINITY;
    b_buf[67] = f32::MIN_POSITIVE * 0.5;
    let snap_b = proc.process_block_rt(&a_const, &b_buf, &bk_const, ctrl_switch_b, &mut out)?;
    assert!(snap_b.despike_clamped_samples > 0);
    assert_eq!(snap_b.active_selection, DiversitySelection::BranchB);

    let mut i = 0;
    while i < out.len() {
        let s = out[i];
        assert!(s.is_finite());
        assert!((s - prev).abs() <= cfg.despike_slew_limit + 1e-5);
        prev = s;
        i += 1;
    }

    let ctrl_backup = RfFrameControl {
        rssi_a_dbm: -110.0,
        rssi_b_dbm: -110.0,
        pilot_locked_a: false,
        pilot_locked_b: false,
        force_backup_bus: true,
    };
    let snap_bk = proc.process_block_rt(&a_const, &b_const, &bk_const, ctrl_backup, &mut out)?;
    assert_eq!(snap_bk.active_selection, DiversitySelection::FailSafeBackup);
    assert!(!snap_bk.dropout_muted);
    assert!((out[1023] - 0.1).abs() < 0.01);

    let ctrl_drop = RfFrameControl {
        rssi_a_dbm: -70.0,
        rssi_b_dbm: -70.0,
        pilot_locked_a: false,
        pilot_locked_b: false,
        force_backup_bus: false,
    };
    let mut block = 0;
    let mut snap_drop = proc.meter_snapshot();
    while block < 3 {
        snap_drop = proc.process_block_rt(&a_const, &b_const, &bk_const, ctrl_drop, &mut out)?;
        block += 1;
    }
    assert!(snap_drop.dropout_muted);
    assert!(snap_drop.squelch_gain < 0.01);

    proc.reset();
    let reset_snap = proc.meter_snapshot();
    assert!(reset_snap.dropout_muted);
    assert_eq!(reset_snap.squelch_gain, 0.0);
    assert_eq!(reset_snap.branch_b_mix, 0.0);
    assert_eq!(reset_snap.backup_mix, 0.0);
    Ok(())
}
