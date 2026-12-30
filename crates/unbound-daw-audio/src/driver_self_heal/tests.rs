use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::driver_self_heal::{
    AudioDriverCandidate, DriverHealTier, DriverSelfHealPlanner, MAX_HEAL_DECISION_BUDGET_US,
    PreferredDriverProfile, RtDriverEvent, RtHealTransitionState,
};

#[test]
fn startup_heal_covers_all_four_tiers_within_5ms() {
    let profile = PreferredDriverProfile {
        preferred_device_id: Some("usb-pro-dac".to_string()),
        sample_rate_hz: 96_000,
        buffer_frames: 128,
    };

    let tier1_candidates = vec![AudioDriverCandidate {
        device_id: "usb-pro-dac".to_string(),
        display_name: "USB Pro DAC".to_string(),
        is_default: true,
        supported_sample_rates: vec![44_100, 48_000, 96_000],
        supported_buffer_sizes: vec![128, 256, 512],
        exclusive_conflict: false,
        available: true,
    }];
    let p1 = DriverSelfHealPlanner::plan_startup_heal(&profile, &tier1_candidates);
    assert_eq!(p1.selected_tier, DriverHealTier::Tier1PreferredHardware);
    assert!(!p1.using_null_clock);
    assert!(p1.decision_elapsed_us < MAX_HEAL_DECISION_BUDGET_US);

    let tier2_candidates = vec![AudioDriverCandidate {
        device_id: "usb-pro-dac".to_string(),
        display_name: "USB Pro DAC".to_string(),
        is_default: false,
        supported_sample_rates: vec![44_100, 48_000],
        supported_buffer_sizes: vec![256, 512],
        exclusive_conflict: true,
        available: true,
    }];
    let p2 = DriverSelfHealPlanner::plan_startup_heal(&profile, &tier2_candidates);
    assert_eq!(
        p2.selected_tier,
        DriverHealTier::Tier2RelaxedSampleRateBuffer
    );
    assert_eq!(p2.sample_rate_hz, 48_000);
    assert_eq!(p2.buffer_frames, 512);
    assert!(p2.decision_elapsed_us < MAX_HEAL_DECISION_BUDGET_US);

    let tier3_candidates = vec![
        AudioDriverCandidate {
            device_id: "usb-pro-dac".to_string(),
            display_name: "USB Pro DAC".to_string(),
            is_default: false,
            supported_sample_rates: vec![48_000],
            supported_buffer_sizes: vec![256],
            exclusive_conflict: false,
            available: false,
        },
        AudioDriverCandidate {
            device_id: "sys-default".to_string(),
            display_name: "系统默认扬声器".to_string(),
            is_default: true,
            supported_sample_rates: vec![44_100, 48_000],
            supported_buffer_sizes: vec![512],
            exclusive_conflict: false,
            available: true,
        },
    ];
    let p3 = DriverSelfHealPlanner::plan_startup_heal(&profile, &tier3_candidates);
    assert_eq!(p3.selected_tier, DriverHealTier::Tier3SystemDefaultDevice);
    assert_eq!(p3.active_device_id.as_deref(), Some("sys-default"));
    assert!(p3.decision_elapsed_us < MAX_HEAL_DECISION_BUDGET_US);

    let p4 = DriverSelfHealPlanner::plan_startup_heal(&profile, &[]);
    assert_eq!(p4.selected_tier, DriverHealTier::Tier4SafeNullClock);
    assert!(p4.using_null_clock);
    assert!(p4.active_device_id.is_none());
    assert!(p4.decision_elapsed_us < MAX_HEAL_DECISION_BUDGET_US);
}

#[test]
fn rt_hotplug_50_cycles_zero_alloc_zero_panic() {
    let mut state = RtHealTransitionState::default();
    assert_no_alloc(|| {
        for cycle in 0..55_u32 {
            let t1 = DriverSelfHealPlanner::step_rt_self_heal(
                &mut state,
                RtDriverEvent::ExclusiveBlocked,
            );
            assert_eq!(t1, DriverHealTier::Tier2RelaxedSampleRateBuffer);

            let t2 =
                DriverSelfHealPlanner::step_rt_self_heal(&mut state, RtDriverEvent::DeviceRemoved);
            assert_eq!(t2, DriverHealTier::Tier3SystemDefaultDevice);

            let t3 =
                DriverSelfHealPlanner::step_rt_self_heal(&mut state, RtDriverEvent::DeviceRemoved);
            assert_eq!(t3, DriverHealTier::Tier4SafeNullClock);
            assert!(state.null_clock_active);

            let t4 = DriverSelfHealPlanner::step_rt_self_heal(
                &mut state,
                if cycle % 2 == 0 {
                    RtDriverEvent::DefaultDeviceReady {
                        sample_rate_hz: 48_000,
                        buffer_frames: 512,
                    }
                } else {
                    RtDriverEvent::PreferredDeviceRestored {
                        sample_rate_hz: 48_000,
                        buffer_frames: 256,
                    }
                },
            );
            assert!(!state.null_clock_active);
            if t4 != DriverHealTier::Tier1PreferredHardware {
                let _ = DriverSelfHealPlanner::step_rt_self_heal(
                    &mut state,
                    RtDriverEvent::PreferredDeviceRestored {
                        sample_rate_hz: 48_000,
                        buffer_frames: 256,
                    },
                );
            }
            let _ =
                DriverSelfHealPlanner::step_rt_self_heal(&mut state, RtDriverEvent::StreamHealthy);
        }
    });
    assert!(state.hotplug_count >= 150);
    assert_eq!(state.fault_streak, 0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/driver_self_heal");
    let entries = fs::read_dir(&dir).unwrap();
    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).unwrap();
        assert!(!content.contains(concat!("/", "/")), "comment in {name}");
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token {forbidden} in {name}"
                );
            }
        }
        checked.insert(name);
    }
    assert!(checked.len() >= 4);
}
