use std::f64::consts::TAU;

use unbound_daw_core::autosave::fnv1a_64;
use unbound_daw_core::hot_backup_vault::{
    BackupSlotIntegrity, DEFAULT_RING_SLOT_COUNT, HotBackupVaultEngine,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::release_stress_harness::{
    CERT_ACTIVE_STUDIOS_COUNT, CERT_MIN_AUTOMATION_POINTS, CERT_TARGET_TRACK_COUNT,
    CertGateVerdict, ReleaseCertError, ReleaseSlaThresholds, StressScenarioProfile,
    StressTelemetrySample, evaluate_release_sla, generate_deterministic_stress_fixture,
    generate_deterministic_stress_fixture_with_tracks, load_report_from_project,
    save_report_to_project,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, RoundingMode, SampleRate, Tick, TimeSignature, Timebase,
};

const EXTREME_SAMPLE_RATES_HZ: [u32; 4] = [44_100, 48_000, 96_000, 192_000];
const RT_BLOCK_SIZES: [usize; 5] = [32, 64, 128, 256, 512];
const DENORMAL_FLUSH_THRESHOLD: f64 = 1e-24;
const MAX_ALLOWED_RT_OFFLINE_DIFF: f64 = 1e-6;

#[derive(Clone, Copy)]
struct ReplayTrackState {
    phase: f64,
    phase_inc: f64,
    gain: f64,
    pan_l: f64,
    pan_r: f64,
}

#[derive(Clone, Copy)]
enum SignalMode {
    Silence,
    Normal,
    FullLoadPeak,
    PoisonInjection,
}

struct DeterministicBusKernel {
    tracks: [ReplayTrackState; CERT_TARGET_TRACK_COUNT],
    active_tracks: usize,
    cursor: u64,
    mode: SignalMode,
}

impl DeterministicBusKernel {
    fn new(sample_rate_hz: u32, active_tracks: usize, seed: u64, mode: SignalMode) -> Self {
        let sr = f64::from(sample_rate_hz.max(1));
        let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut tracks = [ReplayTrackState {
            phase: 0.0,
            phase_inc: 0.0,
            gain: 0.0,
            pan_l: 0.0,
            pan_r: 0.0,
        }; CERT_TARGET_TRACK_COUNT];

        for (idx, track) in tracks.iter_mut().enumerate() {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let rnd = z ^ (z >> 31);
            let freq = 55.0 + ((idx as f64) * 37.0) % 4_000.0;
            let pan_norm = ((idx as f64) / ((CERT_TARGET_TRACK_COUNT - 1) as f64)) * 2.0 - 1.0;
            let angle = (pan_norm + 1.0) * 0.25 * std::f64::consts::PI;
            let base_gain = match mode {
                SignalMode::Silence => 0.0,
                SignalMode::Normal => 0.02 + ((rnd & 0xFF) as f64) * (0.04 / 255.0),
                SignalMode::FullLoadPeak => 1.5,
                SignalMode::PoisonInjection => 1.0,
            };
            *track = ReplayTrackState {
                phase: ((rnd >> 16) & 0xFFFF) as f64 / 65_535.0,
                phase_inc: freq / sr,
                gain: base_gain,
                pan_l: angle.cos(),
                pan_r: angle.sin(),
            };
        }

        Self {
            tracks,
            active_tracks: active_tracks.min(CERT_TARGET_TRACK_COUNT),
            cursor: 0,
            mode,
        }
    }

    fn sanitize_f64(value: f64) -> f64 {
        if !value.is_finite() || value.abs() < DENORMAL_FLUSH_THRESHOLD {
            0.0
        } else {
            value
        }
    }

    fn soft_limit(sample: f64) -> f32 {
        let clean = Self::sanitize_f64(sample);
        if clean == 0.0 {
            return 0.0;
        }
        let limited = clean.tanh().clamp(-1.0, 1.0);
        limited as f32
    }

    fn process_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len());
        for frame_idx in 0..frames {
            let mut sum_l = 0.0_f64;
            let mut sum_r = 0.0_f64;

            for track_idx in 0..self.active_tracks {
                let track = &mut self.tracks[track_idx];
                let raw = match self.mode {
                    SignalMode::Silence => 0.0,
                    SignalMode::Normal | SignalMode::FullLoadPeak => (track.phase * TAU).sin(),
                    SignalMode::PoisonInjection => match (self.cursor + track_idx as u64) % 5 {
                        0 => f64::NAN,
                        1 => f64::INFINITY,
                        2 => f64::NEG_INFINITY,
                        3 => 1e-320_f64,
                        _ => (track.phase * TAU).sin(),
                    },
                };
                track.phase += track.phase_inc;
                if track.phase >= 1.0 {
                    track.phase -= track.phase.floor();
                }
                let env = match self.mode {
                    SignalMode::Silence => 0.0,
                    SignalMode::FullLoadPeak => 1.0,
                    SignalMode::Normal | SignalMode::PoisonInjection => {
                        0.5 + 0.5 * ((self.cursor as f64) * 0.002 + (track_idx as f64) * 0.1).sin()
                    }
                };
                let sample = Self::sanitize_f64(raw) * track.gain * env;
                sum_l += Self::sanitize_f64(sample * track.pan_l);
                sum_r += Self::sanitize_f64(sample * track.pan_r);
            }

            out_l[frame_idx] = Self::soft_limit(sum_l);
            out_r[frame_idx] = Self::soft_limit(sum_r);
            self.cursor = self.cursor.wrapping_add(1);
        }
    }
}

fn quantized_checksum(left: &[f32], right: &[f32]) -> u64 {
    let mut bytes = Vec::with_capacity((left.len() + right.len()) * 8);
    for sample in left.iter().chain(right.iter()) {
        let q = (f64::from(*sample) * 100_000.0).round() as i64;
        bytes.extend_from_slice(&q.to_le_bytes());
    }
    fnv1a_64(&bytes)
}

fn healthy_sample(profile: StressScenarioProfile, checksum: u64) -> StressTelemetrySample {
    StressTelemetrySample {
        profile,
        track_count: CERT_TARGET_TRACK_COUNT as u16,
        automation_points_total: CERT_MIN_AUTOMATION_POINTS as u32,
        active_studios_count: CERT_ACTIVE_STUDIOS_COUNT as u16,
        rt_cpu_percent_p99: 38.0,
        peak_rss_mib: 512,
        ui_fps_p01: 75.0,
        peak_frame_primitives: 1900,
        rt_offline_max_abs_diff: 1.0e-7,
        recovery_rto_ms: 420,
        xrun_count: 0,
        nan_inf_count: 0,
        golden_checksum_u64: checksum,
    }
}

fn make_empty_project() -> Result<Project, String> {
    let name = NonEmptyString::new("cert-empty-project").map_err(|e| e.to_string())?;
    let bpm = BpmMilli::new(120_000).map_err(|e| e.to_string())?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
    Ok(Project::new(name, Timebase::new(bpm, sig)))
}

#[test]
fn extreme_sample_rates_timebase_and_128track_determinism() -> Result<(), String> {
    assert!(SampleRate::new(0).is_err());

    let bpm = BpmMilli::new(120_000).map_err(|e| e.to_string())?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
    let timebase = Timebase::new(bpm, sig);
    let total_frames = 1024usize;

    for sr_hz in EXTREME_SAMPLE_RATES_HZ {
        let sr = SampleRate::new(sr_hz).map_err(|e| e.to_string())?;
        assert_eq!(sr.get(), sr_hz);

        let tick = Tick::new(960);
        let sample = timebase
            .tick_to_sample(tick, sr, RoundingMode::Nearest)
            .map_err(|e| e.to_string())?;
        let back = timebase
            .sample_to_tick(sample, sr, RoundingMode::Nearest)
            .map_err(|e| e.to_string())?;
        assert!(back.get().abs_diff(tick.get()) <= 2);

        let mut fixture = generate_deterministic_stress_fixture(
            StressScenarioProfile::Commercial128TrackFullStudio,
            0x2026_0987,
        )
        .map_err(|e| e.to_string())?;
        fixture.sample_rate_hz = sr_hz;
        assert_eq!(fixture.track_count(), CERT_TARGET_TRACK_COUNT);
        assert!(fixture.counted_automation_points() as usize >= CERT_MIN_AUTOMATION_POINTS);
        assert_eq!(fixture.active_studios_count(), CERT_ACTIVE_STUDIOS_COUNT);

        let mut offline_l = vec![0.0_f32; total_frames];
        let mut offline_r = vec![0.0_f32; total_frames];
        let mut offline_kernel = DeterministicBusKernel::new(
            sr_hz,
            CERT_TARGET_TRACK_COUNT,
            0x2026_0987,
            SignalMode::Normal,
        );
        offline_kernel.process_block(&mut offline_l, &mut offline_r);
        let offline_checksum = quantized_checksum(&offline_l, &offline_r);
        assert_ne!(offline_checksum, 0);

        for sample_val in offline_l.iter().chain(offline_r.iter()) {
            assert!(sample_val.is_finite());
            assert!(sample_val.abs() <= 1.0);
        }

        for block_size in RT_BLOCK_SIZES {
            let mut rt_l = vec![0.0_f32; total_frames];
            let mut rt_r = vec![0.0_f32; total_frames];
            let mut rt_kernel = DeterministicBusKernel::new(
                sr_hz,
                CERT_TARGET_TRACK_COUNT,
                0x2026_0987,
                SignalMode::Normal,
            );
            let mut pos = 0usize;
            while pos < total_frames {
                let end = (pos + block_size).min(total_frames);
                rt_kernel.process_block(&mut rt_l[pos..end], &mut rt_r[pos..end]);
                pos = end;
            }
            let rt_checksum = quantized_checksum(&rt_l, &rt_r);
            assert_eq!(rt_checksum, offline_checksum);

            let mut max_abs_diff = 0.0_f64;
            for idx in 0..total_frames {
                let dl = (f64::from(rt_l[idx]) - f64::from(offline_l[idx])).abs();
                let dr = (f64::from(rt_r[idx]) - f64::from(offline_r[idx])).abs();
                max_abs_diff = max_abs_diff.max(dl).max(dr);
            }
            assert!(max_abs_diff <= MAX_ALLOWED_RT_OFFLINE_DIFF);
        }
    }

    Ok(())
}

#[test]
fn empty_project_boundaries_are_deterministic_and_zero_panic() -> Result<(), String> {
    let project = make_empty_project()?;
    let loaded = load_report_from_project(&project).map_err(|e| e.to_string())?;
    assert_eq!(loaded, None);

    let err = generate_deterministic_stress_fixture_with_tracks(
        StressScenarioProfile::Commercial128TrackFullStudio,
        42,
        0,
    );
    assert!(matches!(
        err,
        Err(ReleaseCertError::InvalidTrackCount { track_count: 0, .. })
    ));

    let report = evaluate_release_sla(&ReleaseSlaThresholds::commercial_default(), &[]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(!report.failed_reasons_zh.is_empty());

    let mut out_l = vec![1.0_f32; 256];
    let mut out_r = vec![-1.0_f32; 256];
    let mut kernel = DeterministicBusKernel::new(48_000, 0, 7, SignalMode::Normal);
    kernel.process_block(&mut out_l, &mut out_r);
    for value in out_l.iter().chain(out_r.iter()) {
        assert_eq!(*value, 0.0_f32);
    }

    Ok(())
}

#[test]
fn silence_all_zero_output_and_zero_checksum_gate_block() -> Result<(), String> {
    let frames = 512usize;
    for sr_hz in EXTREME_SAMPLE_RATES_HZ {
        let mut out_l = vec![0.25_f32; frames];
        let mut out_r = vec![-0.25_f32; frames];
        let mut kernel = DeterministicBusKernel::new(
            sr_hz,
            CERT_TARGET_TRACK_COUNT,
            0xABCD_EF01,
            SignalMode::Silence,
        );
        kernel.process_block(&mut out_l, &mut out_r);

        let mut peak = 0.0_f32;
        for value in out_l.iter().chain(out_r.iter()) {
            assert!(value.is_finite());
            assert_eq!(*value, 0.0_f32);
            assert!(!value.is_sign_negative());
            peak = peak.max(value.abs());
        }
        assert_eq!(peak, 0.0_f32);
    }

    let sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio, 0);
    let report = evaluate_release_sla(&ReleaseSlaThresholds::commercial_default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(!report.failed_reasons_zh.is_empty());

    Ok(())
}

#[test]
fn full_load_128track_peak_limiting_stays_bounded_and_certifies() -> Result<(), String> {
    let frames = 1024usize;
    for sr_hz in EXTREME_SAMPLE_RATES_HZ {
        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];
        let mut kernel = DeterministicBusKernel::new(
            sr_hz,
            CERT_TARGET_TRACK_COUNT,
            0xCAFE_BABE,
            SignalMode::FullLoadPeak,
        );
        kernel.process_block(&mut out_l, &mut out_r);

        let mut peak = 0.0_f32;
        for value in out_l.iter().chain(out_r.iter()) {
            assert!(value.is_finite());
            assert!(value.abs() <= 1.0_f32);
            peak = peak.max(value.abs());
        }
        assert!(peak > 0.9_f32 && peak <= 1.0_f32);

        let checksum_a = quantized_checksum(&out_l, &out_r);
        let mut rt_l = vec![0.0_f32; frames];
        let mut rt_r = vec![0.0_f32; frames];
        let mut rt_kernel = DeterministicBusKernel::new(
            sr_hz,
            CERT_TARGET_TRACK_COUNT,
            0xCAFE_BABE,
            SignalMode::FullLoadPeak,
        );
        for chunk in (0..frames).step_by(128) {
            rt_kernel.process_block(&mut rt_l[chunk..chunk + 128], &mut rt_r[chunk..chunk + 128]);
        }
        assert_eq!(quantized_checksum(&rt_l, &rt_r), checksum_a);
    }

    let samples: Vec<StressTelemetrySample> = StressScenarioProfile::ALL
        .iter()
        .enumerate()
        .map(|(i, profile)| healthy_sample(*profile, 0x1000_0001 + i as u64))
        .collect();
    let report = evaluate_release_sla(&ReleaseSlaThresholds::commercial_default(), &samples);
    assert_eq!(report.verdict, CertGateVerdict::CertifiedPass);
    assert!(report.failed_reasons_zh.is_empty());
    assert!(report.verify_fingerprint());

    let mut project = make_empty_project()?;
    save_report_to_project(&mut project, &report).map_err(|e| e.to_string())?;
    let loaded = load_report_from_project(&project).map_err(|e| e.to_string())?;
    assert_eq!(loaded, Some(report));

    Ok(())
}

#[test]
fn nan_inf_and_denormal_injection_are_sanitized_and_blocked() -> Result<(), String> {
    let frames = 512usize;
    for sr_hz in EXTREME_SAMPLE_RATES_HZ {
        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];
        let mut kernel = DeterministicBusKernel::new(
            sr_hz,
            CERT_TARGET_TRACK_COUNT,
            0xBAD0_F00D,
            SignalMode::PoisonInjection,
        );
        kernel.process_block(&mut out_l, &mut out_r);
        for value in out_l.iter().chain(out_r.iter()) {
            assert!(value.is_finite());
            assert!(value.abs() <= 1.0_f32);
            assert!(*value == 0.0_f32 || value.abs() >= DENORMAL_FLUSH_THRESHOLD as f32);
        }
    }

    let thresholds = ReleaseSlaThresholds::commercial_default();
    let non_finite_f32 = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for bad in non_finite_f32 {
        let mut cpu_sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio, 1);
        cpu_sample.rt_cpu_percent_p99 = bad;
        assert_eq!(
            evaluate_release_sla(&thresholds, &[cpu_sample]).verdict,
            CertGateVerdict::FailedBlocking
        );

        let mut fps_sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio, 2);
        fps_sample.ui_fps_p01 = bad;
        assert_eq!(
            evaluate_release_sla(&thresholds, &[fps_sample]).verdict,
            CertGateVerdict::FailedBlocking
        );

        let mut bad_threshold = thresholds.clone();
        bad_threshold.max_rt_cpu_percent = bad;
        assert!(bad_threshold.validate().is_err());
        assert_eq!(
            evaluate_release_sla(
                &bad_threshold,
                &[healthy_sample(
                    StressScenarioProfile::Commercial128TrackFullStudio,
                    3
                )]
            )
            .verdict,
            CertGateVerdict::FailedBlocking
        );
    }

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut diff_sample =
            healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio, 4);
        diff_sample.rt_offline_max_abs_diff = bad;
        assert_eq!(
            evaluate_release_sla(&thresholds, &[diff_sample]).verdict,
            CertGateVerdict::FailedBlocking
        );
    }

    let mut nan_count_sample =
        healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio, 5);
    nan_count_sample.nan_inf_count = 1;
    assert_eq!(
        evaluate_release_sla(&thresholds, &[nan_count_sample]).verdict,
        CertGateVerdict::FailedBlocking
    );

    Ok(())
}

#[test]
fn hot_backup_vault_empty_payload_and_clean_recovery_are_deterministic() -> Result<(), String> {
    let mut vault =
        HotBackupVaultEngine::new(DEFAULT_RING_SLOT_COUNT, 64 * 1024).map_err(|e| e.to_string())?;
    assert!(
        vault
            .record_snapshot_bytes(1, 1_000, &[], "空快照")
            .is_err()
    );

    let payload = b"cert-128track-baseline-snapshot";
    let meta = vault
        .record_snapshot_bytes(1, 2_000, payload, "基线热备份")
        .map_err(|e| e.to_string())?;
    assert_eq!(meta.integrity, BackupSlotIntegrity::VerifiedIntact);

    vault
        .append_wal_tx(1, b"tx-delta-1")
        .map_err(|e| e.to_string())?;
    let plan = vault.inspect_and_plan_recovery();
    assert!(plan.unclean_shutdown_detected);
    assert_eq!(plan.latest_healthy_slot, Some(meta.slot_index));

    let restored = vault
        .execute_atomic_restore(meta.slot_index)
        .map_err(|e| e.to_string())?;
    assert_eq!(restored.base_payload, payload);

    Ok(())
}
