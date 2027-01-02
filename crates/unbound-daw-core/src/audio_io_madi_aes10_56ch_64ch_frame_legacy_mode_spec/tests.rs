use super::{
    DetectionPolicy, DetectorState, FrameObservation, MadiAutoDetector, MadiChannelMode,
    MadiFrameGeometry, MadiFrameMode, MadiModeController, MadiModeKey, MadiSpecError, SwitchPolicy,
    summarize_channel_mask,
};
use std::collections::BTreeSet;

fn make_obs(seq: u64, subframes: u16, sample_rate_hz: u32, flag_96k: bool) -> FrameObservation {
    FrameObservation {
        frame_seq: seq,
        observed_subframes_per_frame: subframes,
        sync_preamble_ok: true,
        jk_sync_symbol_present: true,
        channel_status_96k_flag: flag_96k,
        sample_rate_hz,
        aux_channels_active: subframes == 64,
        crc_error_count: 0,
        varispeed_ppm: 0,
    }
}

#[test]
fn geometry_56ch_and_64ch_48k_96k_192k() {
    let legacy_48 = MadiFrameGeometry::compute(
        MadiModeKey::new(MadiChannelMode::Ch56Legacy, MadiFrameMode::Frame48k),
        48_000,
        0,
    );
    assert!(legacy_48.is_ok());
    if let Ok(g) = legacy_48 {
        assert_eq!(g.effective_audio_channels, 56);
        assert_eq!(g.slots_per_frame, 56);
        assert_eq!(g.encoded_bits_per_frame, 2250);
        assert!(g.encoded_link_bps < 125_000_000);
    }

    let ext_64_96k = MadiFrameGeometry::compute(
        MadiModeKey::new(MadiChannelMode::Ch64Extended, MadiFrameMode::Frame96kNative),
        96_000,
        0,
    );
    assert!(ext_64_96k.is_ok());
    if let Ok(g) = ext_64_96k {
        assert_eq!(g.effective_audio_channels, 32);
        assert_eq!(g.guard_frames_on_switch, 128);
    }

    let ext_64_192k = MadiFrameGeometry::compute(
        MadiModeKey::new(MadiChannelMode::Ch64Extended, MadiFrameMode::Frame192k),
        192_000,
        0,
    );
    assert!(ext_64_192k.is_ok());
    if let Ok(g) = ext_64_192k {
        assert_eq!(g.effective_audio_channels, 16);
        assert_eq!(g.guard_frames_on_switch, 256);
    }
}

#[test]
fn geometry_rejects_invalid_varispeed_and_rate_combination() {
    let bad_ext_varispeed = MadiFrameGeometry::compute(
        MadiModeKey::new(MadiChannelMode::Ch64Extended, MadiFrameMode::Frame48k),
        48_000,
        5_000,
    );
    assert!(matches!(
        bad_ext_varispeed,
        Err(MadiSpecError::InvalidVarispeedPpm { .. })
    ));

    let good_legacy_varispeed = MadiFrameGeometry::compute(
        MadiModeKey::new(MadiChannelMode::Ch56Legacy, MadiFrameMode::Frame48k),
        48_000,
        20_000,
    );
    assert!(good_legacy_varispeed.is_ok());

    let bad_combo = MadiFrameGeometry::compute(
        MadiModeKey::new(MadiChannelMode::Ch64Extended, MadiFrameMode::Frame96kNative),
        48_000,
        0,
    );
    assert!(matches!(
        bad_combo,
        Err(MadiSpecError::UnsupportedCombination { .. })
    ));
}

#[test]
fn auto_detector_locks_after_consecutive_frames() {
    let policy = DetectionPolicy {
        required_consecutive_frames: 3,
        ..DetectionPolicy::default()
    };
    let mut detector = match MadiAutoDetector::new(policy) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(detector.state(), DetectorState::Searching);

    let s1 = detector.observe(make_obs(1, 56, 48_000, false));
    assert_eq!(s1, Ok(DetectorState::Probing));
    let s2 = detector.observe(make_obs(2, 56, 48_000, false));
    assert_eq!(s2, Ok(DetectorState::Probing));
    let s3 = detector.observe(make_obs(3, 56, 48_000, false));
    assert_eq!(s3, Ok(DetectorState::Locked));

    let expected = MadiModeKey::new(MadiChannelMode::Ch56Legacy, MadiFrameMode::Frame48k);
    assert_eq!(detector.locked_mode(), Some(expected));
    assert_eq!(detector.candidate_counts().get(&expected).copied(), Some(3));
}

#[test]
fn auto_detector_fallback_and_96k_smux_selection() {
    let policy = DetectionPolicy {
        required_consecutive_frames: 2,
        allow_legacy_56_fallback: true,
        prefer_native_96k_frame: false,
        max_crc_errors_per_burst: 1,
        strict_varispeed_limit: true,
    };
    let mut detector = match MadiAutoDetector::new(policy) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let mut obs_fallback = make_obs(10, 64, 96_000, false);
    obs_fallback.aux_channels_active = false;
    obs_fallback.varispeed_ppm = 2_000;
    let inferred = detector.infer_mode(&obs_fallback);
    assert_eq!(
        inferred,
        Ok(MadiModeKey::new(
            MadiChannelMode::Ch56Legacy,
            MadiFrameMode::Frame96kLegacySmux
        ))
    );

    let mut obs_crc = make_obs(11, 56, 48_000, false);
    obs_crc.crc_error_count = 3;
    assert!(matches!(
        detector.observe(obs_crc),
        Err(MadiSpecError::CrcErrorBudgetExceeded {
            errors: 3,
            max_allowed: 1
        })
    ));
}

#[test]
fn auto_detector_holdover_and_fault_recovery() {
    let policy = DetectionPolicy {
        required_consecutive_frames: 2,
        ..DetectionPolicy::default()
    };
    let mut detector = match MadiAutoDetector::new(policy) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let _ = detector.observe(make_obs(1, 64, 96_000, true));
    let _ = detector.observe(make_obs(2, 64, 96_000, true));
    assert_eq!(detector.state(), DetectorState::Locked);

    let mut bad = make_obs(3, 64, 96_000, true);
    bad.sync_preamble_ok = false;
    assert!(matches!(
        detector.observe(bad),
        Err(MadiSpecError::MissingSyncPreamble)
    ));
    assert_eq!(detector.state(), DetectorState::Holdover);

    let mut bad2 = make_obs(4, 64, 96_000, true);
    bad2.jk_sync_symbol_present = false;
    assert!(matches!(
        detector.observe(bad2),
        Err(MadiSpecError::MissingJkSyncSymbol)
    ));
    assert_eq!(detector.state(), DetectorState::Fault);
    assert!(matches!(
        detector.observe(make_obs(5, 64, 96_000, true)),
        Err(MadiSpecError::DetectorFaulted)
    ));

    detector.reset();
    assert_eq!(detector.state(), DetectorState::Searching);
    assert_eq!(detector.locked_mode(), None);
}

#[test]
fn mode_switch_strict_rejects_and_allow_truncates_channels() {
    let mut active = BTreeSet::new();
    active.insert(1);
    active.insert(32);
    active.insert(48);
    active.insert(64);
    let init_mode = MadiModeKey::new(MadiChannelMode::Ch64Extended, MadiFrameMode::Frame48k);
    let mut controller = match MadiModeController::new(init_mode, 48_000, active) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let target_96k = MadiModeKey::new(MadiChannelMode::Ch64Extended, MadiFrameMode::Frame96kNative);

    let rejected =
        controller.plan_switch(target_96k, 96_000, 0, SwitchPolicy::StrictRejectChannelLoss);
    assert!(matches!(
        rejected,
        Err(MadiSpecError::ChannelLossRejected {
            orphaned_count: 2,
            first_channel: 48
        })
    ));

    let plan =
        match controller.plan_switch(target_96k, 96_000, 0, SwitchPolicy::AllowMuteAndTruncate) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
    assert!(plan.requires_resync);
    assert!(plan.requires_mute_ramp);
    assert_eq!(plan.kept_channels.len(), 2);
    assert_eq!(plan.orphaned_channels.len(), 2);
    assert_eq!(controller.apply_switch(&plan), Ok(()));
    assert_eq!(controller.active_mode(), target_96k);
    assert_eq!(controller.switch_count(), 1);
    assert_eq!(controller.verify_invariants(), Ok(()));
}

#[test]
fn summarize_channel_mask_and_chinese_error_messages() {
    let empty = BTreeSet::new();
    let err_empty = summarize_channel_mask(&empty);
    assert!(matches!(err_empty, Err(MadiSpecError::EmptyRoutingSet)));
    if let Err(e) = err_empty {
        assert!(e.to_string().contains("空"));
    }

    let mut set = BTreeSet::new();
    set.insert(4);
    set.insert(12);
    set.insert(28);
    assert_eq!(summarize_channel_mask(&set), Ok((4, 28, 3)));

    let invalid_slots = MadiChannelMode::from_slot_count(60);
    if let Err(e) = invalid_slots {
        let msg = e.to_string();
        assert!(msg.contains("56"));
        assert!(msg.contains("64"));
    }
}
