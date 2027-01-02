use super::*;

#[test]
fn all_default_profiles_are_valid() {
    let scales = all_supported_scales();
    assert_eq!(scales.len(), 7);
    for scale in scales {
        let profile = default_profile(scale);
        assert_eq!(profile.scale, scale);
        assert!(validate_profile(&profile).is_ok());
        assert!(compute_coefficients(&profile, 48_000).is_ok());
        assert!(!scale.as_str().is_empty());
    }
}

#[test]
fn k_system_reference_levels_match_spec() {
    assert_eq!(default_profile(MeterScale::K12).reference_dbfs, -12.0);
    assert_eq!(default_profile(MeterScale::K14).reference_dbfs, -14.0);
    assert_eq!(default_profile(MeterScale::K20).reference_dbfs, -20.0);
    assert!(MeterScale::K12.is_k_system());
    assert!(MeterScale::K14.is_k_system());
    assert!(MeterScale::K20.is_k_system());
    assert!(!MeterScale::PpmTypeI.is_k_system());
    assert!(MeterScale::PpmTypeI.is_ppm());
    assert!(MeterScale::PpmTypeIIa.is_ppm());
    assert!(MeterScale::PpmNordic.is_ppm());
    assert!(MeterScale::Vu.uses_rms_ballistics());
    assert!(MeterScale::K14.uses_rms_ballistics());
    assert!(!MeterScale::PpmTypeI.uses_rms_ballistics());
}

#[test]
fn ppm_and_vu_time_constants_follow_ordering() {
    let ppm1 = default_profile(MeterScale::PpmTypeI);
    let ppm2 = default_profile(MeterScale::PpmTypeIIa);
    let vu = default_profile(MeterScale::Vu);
    let k14 = default_profile(MeterScale::K14);

    assert!(ppm1.attack_time_ms < ppm2.attack_time_ms);
    assert!(ppm2.attack_time_ms < vu.attack_time_ms);
    assert!(vu.attack_time_ms < k14.attack_time_ms);
    assert_eq!(vu.attack_time_ms, vu.release_time_ms);
}

#[test]
fn invalid_profiles_return_chinese_errors() {
    let mut bad_rate = compute_coefficients(&default_profile(MeterScale::K14), 100);
    assert!(bad_rate.is_err());
    if let Err(err) = bad_rate {
        assert!(err.to_string().contains("采样率"));
    }

    let mut profile = default_profile(MeterScale::K14);
    profile.attack_time_ms = 0.0;
    bad_rate = compute_coefficients(&profile, 48_000);
    if let Err(err) = bad_rate {
        assert!(err.to_string().contains("起音时间"));
    }

    let mut bad_range = default_profile(MeterScale::Vu);
    bad_range.display_min_db = 5.0;
    bad_range.display_max_db = -5.0;
    let err_range = validate_profile(&bad_range);
    assert!(err_range.is_err());
    if let Err(err) = err_range {
        assert!(err.to_string().contains("显示范围"));
    }

    let mut bad_zone = default_profile(MeterScale::K12);
    bad_zone.green_zone_max_db = 4.0;
    bad_zone.amber_zone_max_db = 2.0;
    let err_zone = validate_profile(&bad_zone);
    assert!(err_zone.is_err());
    if let Err(err) = err_zone {
        assert!(err.to_string().contains("分区阈值"));
    }

    let mut bad_hold = default_profile(MeterScale::PpmTypeI);
    bad_hold.peak_hold_ms = 90_000;
    assert!(validate_profile(&bad_hold).is_err());

    let mut bad_ref = default_profile(MeterScale::K20);
    bad_ref.reference_dbfs = 1.0;
    assert!(validate_profile(&bad_ref).is_err());
}

#[test]
fn db_conversions_and_normalization_work() {
    assert_eq!(linear_to_dbfs(0.0, -60.0), -60.0);
    assert!((linear_to_dbfs(1.0, -60.0) - 0.0).abs() < 1e-9);
    assert!((dbfs_to_linear(-6.0) - 0.501_187_233_627_272_2).abs() < 1e-6);
    assert_eq!(dbfs_to_scale_db(-14.0, -14.0), 0.0);
    assert_eq!(scale_db_to_dbfs(0.0, -14.0), -14.0);

    let profile = default_profile(MeterScale::K14);
    assert_eq!(normalize_scale_db(-100.0, &profile), 0.0);
    assert_eq!(normalize_scale_db(100.0, &profile), 1.0);
    assert_eq!(classify_meter_zone(-3.0, &profile), MeterZone::Green);
    assert_eq!(classify_meter_zone(2.0, &profile), MeterZone::Amber);
    assert_eq!(classify_meter_zone(6.0, &profile), MeterZone::Red);
}

#[test]
fn release_decay_rate_is_positive_and_finite() {
    for scale in all_supported_scales() {
        let profile = default_profile(scale);
        let rate = release_decay_db_per_sec(&profile);
        assert!(rate.is_ok());
        if let Ok(value) = rate {
            assert!(value.is_finite() && value > 0.0);
        }
    }
}

#[test]
fn ppm_responds_faster_than_vu_to_transient_step() {
    let sample_rate = 48_000;
    let Ok(mut ppm) = MeterChannelState::new(default_profile(MeterScale::PpmTypeI), sample_rate)
    else {
        assert!(false);
        return;
    };
    let Ok(mut vu) = MeterChannelState::new(default_profile(MeterScale::Vu), sample_rate) else {
        assert!(false);
        return;
    };

    let burst = vec![0.5; 480];
    let Ok(ppm_snap) = ppm.process_block(&burst) else {
        assert!(false);
        return;
    };
    let Ok(vu_snap) = vu.process_block(&burst) else {
        assert!(false);
        return;
    };

    assert!(ppm_snap.level_dbfs > vu_snap.level_dbfs);
    assert!(ppm_snap.is_holding_peak);
    assert!(vu_snap.is_holding_peak);
}

#[test]
fn peak_hold_stays_latched_then_decays_after_hold_window() {
    let sample_rate = 8_000;
    let mut profile = default_profile(MeterScale::PpmTypeI);
    profile.peak_hold_ms = 100;
    profile.peak_decay_db_per_sec = 20.0;

    let Ok(mut state) = MeterChannelState::new(profile, sample_rate) else {
        assert!(false);
        return;
    };

    let Ok(hit) = state.process_sample(0.5) else {
        assert!(false);
        return;
    };
    assert!(hit.is_holding_peak);
    let peak_after_hit = hit.peak_hold_dbfs;

    let silence_during_hold = vec![0.0; 400];
    let Ok(during) = state.process_block(&silence_during_hold) else {
        assert!(false);
        return;
    };
    assert!(during.is_holding_peak);
    assert!((during.peak_hold_dbfs - peak_after_hit).abs() < 1e-6);

    let silence_after_hold = vec![0.0; 1_200];
    let Ok(after) = state.process_block(&silence_after_hold) else {
        assert!(false);
        return;
    };
    assert!(!after.is_holding_peak);
    assert!(after.peak_hold_dbfs < peak_after_hit);
}

#[test]
fn clip_latch_and_clear_work_properly() {
    let Ok(mut state) = MeterChannelState::new(default_profile(MeterScale::K12), 48_000) else {
        assert!(false);
        return;
    };

    let Ok(snap1) = state.process_sample(1.05) else {
        assert!(false);
        return;
    };
    assert!(snap1.clip_latched);
    assert_eq!(snap1.clip_count, 1);

    let Ok(snap2) = state.process_sample(0.1) else {
        assert!(false);
        return;
    };
    assert!(snap2.clip_latched);
    assert_eq!(snap2.clip_count, 1);

    state.clear_clip();
    assert!(!state.snapshot().clip_latched);
    assert_eq!(state.snapshot().clip_count, 0);

    state.reset_peak_hold();
    assert!(!state.snapshot().is_holding_peak);
    state.reset();
    assert_eq!(state.processed_samples(), 0);
}

#[test]
fn meter_channel_rejects_empty_block_and_non_finite_samples() {
    let Ok(mut state) = MeterChannelState::new(default_profile(MeterScale::K14), 48_000) else {
        assert!(false);
        return;
    };
    let empty_err = state.process_block(&[]);
    assert!(empty_err.is_err());
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("采样块"));
    }

    let nan_err = state.process_block(&[0.2, f64::NAN, 0.1]);
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("非有限"));
    }
}

#[test]
fn meter_bank_manages_channels_and_summary() {
    let mut bank = MeterBank::new();
    assert!(
        bank.register_channel("   ", default_profile(MeterScale::K14), 48_000)
            .is_err()
    );
    assert!(
        bank.register_channel("master", default_profile(MeterScale::K14), 48_000)
            .is_ok()
    );
    assert!(
        bank.register_channel("bus-vox", default_profile(MeterScale::Vu), 48_000)
            .is_ok()
    );
    assert!(
        bank.register_channel("bus-drum", default_profile(MeterScale::PpmTypeI), 48_000)
            .is_ok()
    );
    assert!(
        bank.register_channel("master", default_profile(MeterScale::K14), 48_000)
            .is_err()
    );

    let loud = vec![1.02; 256];
    let quiet = vec![0.05; 256];
    assert!(bank.process_channel_block("bus-drum", &loud).is_ok());
    assert!(bank.process_channel_block("bus-vox", &quiet).is_ok());
    assert!(bank.process_channel_block("master", &quiet).is_ok());

    let clips = bank.active_clip_channels();
    assert_eq!(clips.len(), 1);
    assert!(clips.contains("bus-drum"));

    let summary = bank.summary();
    assert_eq!(summary.total_channels, 3);
    assert_eq!(summary.clipping_channels, 1);
    assert_eq!(summary.loudest_channel_id.as_deref(), Some("bus-drum"));
    assert_eq!(summary.scale_counts.get(&MeterScale::K14), Some(&1));

    let all_snaps = bank.snapshot_all();
    assert_eq!(all_snaps.len(), 3);

    bank.clear_all_clips();
    assert!(bank.active_clip_channels().is_empty());
    bank.reset_all_peak_holds();
    assert_eq!(bank.summary().holding_peak_channels, 0);

    assert!(bank.remove_channel("bus-vox").is_ok());
    assert!(bank.remove_channel("missing").is_err());
    assert!(
        bank.set_channel_profile("master", default_profile(MeterScale::K20))
            .is_ok()
    );
    let Ok(master_snap) = bank.snapshot_channel("master") else {
        assert!(false);
        return;
    };
    assert_eq!(master_snap.scale, MeterScale::K20);
}
