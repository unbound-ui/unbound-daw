#[path = "../src/granular_cloud_planner/mod.rs"]
mod granular_cloud_planner;

use std::collections::BTreeMap;
use std::error::Error;

use granular_cloud_planner::{
    CloudPlannerConfig, DENORMAL_THRESHOLD, GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION,
    GRANULAR_CLOUD_PLANNER_STORAGE_KEY, GrainWindowShape, GranularCloudPlan,
    GranularCloudPlannerError, MAX_DENSITY_HZ, MAX_GRAIN_DURATION_MS, MAX_PITCH_JITTER_SEMITONES,
    MAX_PLANNED_GRAINS, MAX_SAMPLE_RATE_HZ, MIN_GRAIN_DURATION_MS, MIN_SAMPLE_RATE_HZ,
    PlannedGrainEvent, canonical_f32, clamp_finite_f32, semitones_to_playback_rate,
};

struct RefSplitMix64 {
    state: u64,
}

impl RefSplitMix64 {
    fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit_f32(&mut self) -> f32 {
        let upper = (self.next_u64() >> 40) as u32;
        (upper as f32) * (1.0 / 16_777_216.0)
    }

    fn next_bipolar_f32(&mut self) -> f32 {
        canonical_f32(self.next_unit_f32() * 2.0 - 1.0)
    }
}

struct RefFnv1a64 {
    hash: u64,
}

impl RefFnv1a64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn new() -> Self {
        Self {
            hash: Self::OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.hash ^= byte as u64;
            self.hash = self.hash.wrapping_mul(Self::PRIME);
        }
    }

    fn write_bool(&mut self, value: bool) {
        self.write_bytes(&[u8::from(value)]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_f32(&mut self, value: f32) {
        self.write_bytes(&canonical_f32(value).to_bits().to_le_bytes());
    }

    fn write_str(&mut self, value: &str) {
        self.write_u32(value.len() as u32);
        self.write_bytes(value.as_bytes());
    }

    fn finish(self) -> u64 {
        self.hash
    }
}

fn ref_digest_fnv1a64(plan: &GranularCloudPlan) -> u64 {
    let mut h = RefFnv1a64::new();
    h.write_u32(plan.schema_version);
    h.write_u32(plan.sample_rate_hz);
    h.write_u64(plan.window_frames);
    h.write_u64(plan.config.seed);
    h.write_f32(plan.config.density_hz);
    h.write_f32(plan.config.grain_duration_ms);
    h.write_f32(plan.config.position_norm);
    h.write_f32(plan.config.position_spray);
    h.write_f32(plan.config.pitch_jitter_semitones);
    h.write_f32(plan.config.pan_spray);
    h.write_str(plan.config.window_shape.as_str());
    h.write_bool(plan.config.frozen);
    h.write_bool(plan.truncated_by_limit);
    h.write_u64(plan.events.len() as u64);
    for event in &plan.events {
        h.write_u32(event.index);
        h.write_u64(event.start_sample);
        h.write_u32(event.duration_samples);
        h.write_f32(event.read_position_norm);
        h.write_f32(event.playback_rate);
        h.write_f32(event.pan);
        h.write_f32(event.gain);
        h.write_str(event.window_shape.as_str());
    }
    h.finish()
}

fn must_plan(
    sample_rate_hz: u32,
    window_frames: u64,
    config: CloudPlannerConfig,
) -> Result<GranularCloudPlan, String> {
    GranularCloudPlan::plan_window(sample_rate_hz, window_frames, config)
        .map_err(|err| err.to_string())
}

#[test]
fn splitmix64_seed_matches_reference_sequence_and_reproduces_plans() -> Result<(), String> {
    let config = CloudPlannerConfig {
        seed: 0x1234_5678_9ABC_DEF0,
        density_hz: 16.0,
        grain_duration_ms: 80.0,
        position_norm: 0.5,
        position_spray: 0.3,
        pitch_jitter_semitones: 6.0,
        pan_spray: 0.75,
        window_shape: GrainWindowShape::Hann,
        frozen: false,
    };
    let sample_rate_hz = 48_000_u32;
    let window_frames = 48_000_u64;
    let plan_a = must_plan(sample_rate_hz, window_frames, config)?;
    let plan_b = must_plan(sample_rate_hz, window_frames, config)?;
    assert_eq!(plan_a, plan_b);
    assert_eq!(
        plan_a.deterministic_digest_fnv1a64(),
        plan_b.deterministic_digest_fnv1a64()
    );
    assert_eq!(plan_a.events.len(), 16);

    let mut rng = RefSplitMix64::new(config.seed);
    let spacing = sample_rate_hz as f64 / config.density_hz as f64;
    for (idx, event) in plan_a.events.iter().enumerate() {
        let base_start = idx as f64 * spacing;
        let jitter = rng.next_bipolar_f32() * 0.15;
        let expected_start = (base_start + jitter as f64 * spacing)
            .round()
            .clamp(0.0, (window_frames - 1) as f64) as u64;
        let pos_delta = rng.next_bipolar_f32() * config.position_spray;
        let expected_pos = clamp_finite_f32(
            config.position_norm + pos_delta,
            config.position_norm,
            0.0,
            1.0,
        );
        let pitch_delta = rng.next_bipolar_f32() * config.pitch_jitter_semitones;
        let expected_rate = semitones_to_playback_rate(pitch_delta);
        let expected_pan =
            clamp_finite_f32(rng.next_bipolar_f32() * config.pan_spray, 0.0, -1.0, 1.0);

        assert_eq!(event.index as usize, idx);
        assert_eq!(event.start_sample, expected_start);
        assert_eq!(event.read_position_norm.to_bits(), expected_pos.to_bits());
        assert_eq!(event.playback_rate.to_bits(), expected_rate.to_bits());
        assert_eq!(event.pan.to_bits(), expected_pan.to_bits());
    }
    Ok(())
}

#[test]
fn splitmix64_zero_seed_and_distinct_seeds_behave_deterministically() -> Result<(), String> {
    let base = CloudPlannerConfig {
        seed: 0,
        density_hz: 20.0,
        grain_duration_ms: 100.0,
        position_norm: 0.4,
        position_spray: 0.35,
        pitch_jitter_semitones: 4.0,
        pan_spray: 0.9,
        window_shape: GrainWindowShape::Tukey,
        frozen: false,
    };
    let zero_a = must_plan(48_000, 48_000, base)?;
    let zero_b = must_plan(48_000, 48_000, base)?;
    assert_eq!(zero_a, zero_b);

    let mut rng = RefSplitMix64::new(0);
    let expected_first_jitter = rng.next_bipolar_f32() * 0.15;
    let spacing = 48_000.0_f64 / 20.0_f64;
    let expected_first_start = (expected_first_jitter as f64 * spacing)
        .round()
        .clamp(0.0, 47_999.0) as u64;
    assert_eq!(zero_a.events[0].start_sample, expected_first_start);

    let seeds = [0_u64, 1, 42, 0x51A7_C0DE_2026_0001, u64::MAX];
    let mut digests = Vec::new();
    let mut event_vectors = Vec::new();
    for seed in seeds {
        let mut cfg = base;
        cfg.seed = seed;
        let plan = must_plan(48_000, 48_000, cfg)?;
        let digest = plan.deterministic_digest_hex();
        assert!(!digests.contains(&digest));
        assert!(!event_vectors.contains(&plan.events));
        digests.push(digest);
        event_vectors.push(plan.events);
    }
    Ok(())
}

#[test]
fn max_planned_grains_1024_boundary_and_overflow_enforcement() -> Result<(), String> {
    let config = CloudPlannerConfig {
        seed: 777,
        density_hz: 128.0,
        grain_duration_ms: 25.0,
        position_norm: 0.5,
        position_spray: 0.15,
        pitch_jitter_semitones: 3.0,
        pan_spray: 0.6,
        window_shape: GrainWindowShape::Gaussian,
        frozen: false,
    };

    let exact_limit = must_plan(48_000, 48_000 * 8, config)?;
    assert_eq!(exact_limit.events.len(), MAX_PLANNED_GRAINS);
    assert!(!exact_limit.truncated_by_limit);
    exact_limit.validate().map_err(|err| err.to_string())?;

    let one_grain_past = must_plan(48_000, 48_000 * 8 + 376, config)?;
    assert_eq!(one_grain_past.events.len(), MAX_PLANNED_GRAINS);
    assert!(one_grain_past.truncated_by_limit);
    one_grain_past.validate().map_err(|err| err.to_string())?;

    let heavy_overflow = must_plan(
        48_000,
        48_000 * 20,
        CloudPlannerConfig {
            density_hz: MAX_DENSITY_HZ,
            ..config
        },
    )?;
    assert_eq!(heavy_overflow.events.len(), MAX_PLANNED_GRAINS);
    assert!(heavy_overflow.truncated_by_limit);
    for (idx, event) in heavy_overflow.events.iter().enumerate() {
        assert_eq!(event.index as usize, idx);
        event
            .validate(heavy_overflow.window_frames)
            .map_err(|err| err.to_string())?;
    }

    let mut oversized = exact_limit.clone();
    oversized.events.push(PlannedGrainEvent {
        index: MAX_PLANNED_GRAINS as u32,
        start_sample: 0,
        duration_samples: 480,
        read_position_norm: 0.5,
        playback_rate: 1.0,
        pan: 0.0,
        gain: 0.5,
        window_shape: GrainWindowShape::Gaussian,
    });
    assert!(matches!(
        oversized.validate(),
        Err(GranularCloudPlannerError::TooManyGrains {
            count: 1025,
            max: 1024
        })
    ));

    let raw_exact = exact_limit.to_json().map_err(|err| err.to_string())?;
    let extra_event_json = "{\"duration_samples\":480,\"gain\":0.5,\"index\":1024,\"pan\":0,\"playback_rate\":1,\"read_position_norm\":0.5,\"start_sample\":0,\"window_shape\":\"gaussian\"}";
    let marker = "],\"sample_rate_hz\"";
    let injected = raw_exact.replacen(marker, &format!(",{extra_event_json}{marker}"), 1);
    assert!(matches!(
        GranularCloudPlan::from_json(&injected),
        Err(GranularCloudPlannerError::TooManyGrains {
            count: 1025,
            max: 1024
        })
    ));

    let empty = must_plan(
        48_000,
        48_000,
        CloudPlannerConfig {
            density_hz: 0.0,
            ..config
        },
    )?;
    assert!(empty.events.is_empty());
    assert!(!empty.truncated_by_limit);
    empty.validate().map_err(|err| err.to_string())?;
    Ok(())
}

#[test]
fn frozen_mode_locks_start_timing_and_read_position_while_keeping_bounds() -> Result<(), String> {
    let frozen_cfg = CloudPlannerConfig {
        seed: 2026,
        density_hz: 12.0,
        grain_duration_ms: 60.0,
        position_norm: 0.63,
        position_spray: 0.45,
        pitch_jitter_semitones: 0.0,
        pan_spray: 0.0,
        window_shape: GrainWindowShape::Hamming,
        frozen: true,
    };
    let unfrozen_cfg = CloudPlannerConfig {
        frozen: false,
        ..frozen_cfg
    };

    let frozen_plan = must_plan(48_000, 48_000, frozen_cfg)?;
    let unfrozen_plan = must_plan(48_000, 48_000, unfrozen_cfg)?;
    assert_eq!(frozen_plan.events.len(), 12);
    assert_eq!(unfrozen_plan.events.len(), 12);

    let spacing = 48_000.0_f64 / 12.0_f64;
    let mut saw_divergence = false;
    for (idx, (f_ev, u_ev)) in frozen_plan
        .events
        .iter()
        .zip(unfrozen_plan.events.iter())
        .enumerate()
    {
        let expected_start = (idx as f64 * spacing).round() as u64;
        assert_eq!(f_ev.start_sample, expected_start);
        assert_eq!(f_ev.read_position_norm.to_bits(), 0.63_f32.to_bits());
        assert_eq!(f_ev.playback_rate.to_bits(), 1.0_f32.to_bits());
        assert_eq!(f_ev.pan.to_bits(), 0.0_f32.to_bits());
        if f_ev.start_sample != u_ev.start_sample
            || f_ev.read_position_norm != u_ev.read_position_norm
        {
            saw_divergence = true;
        }
    }
    assert!(saw_divergence);

    let other_seed_frozen = must_plan(
        48_000,
        48_000,
        CloudPlannerConfig {
            seed: 9999,
            ..frozen_cfg
        },
    )?;
    assert_eq!(frozen_plan.events, other_seed_frozen.events);
    assert_ne!(
        frozen_plan.deterministic_digest_fnv1a64(),
        other_seed_frozen.deterministic_digest_fnv1a64()
    );

    let modulated_frozen = must_plan(
        48_000,
        48_000,
        CloudPlannerConfig {
            pitch_jitter_semitones: 5.0,
            pan_spray: 0.85,
            ..frozen_cfg
        },
    )?;
    let min_rate = semitones_to_playback_rate(-5.0);
    let max_rate = semitones_to_playback_rate(5.0);
    for (idx, ev) in modulated_frozen.events.iter().enumerate() {
        assert_eq!(ev.start_sample, (idx as f64 * spacing).round() as u64);
        assert_eq!(ev.read_position_norm.to_bits(), 0.63_f32.to_bits());
        assert!(ev.playback_rate >= min_rate - 1.0e-6 && ev.playback_rate <= max_rate + 1.0e-6);
        assert!((-0.85..=0.85).contains(&ev.pan));
    }
    Ok(())
}

#[test]
fn fnv1a_digest_matches_reference_and_is_sensitive_to_every_field() -> Result<(), String> {
    let base_cfg = CloudPlannerConfig {
        seed: 55,
        density_hz: 8.0,
        grain_duration_ms: 90.0,
        position_norm: 0.5,
        position_spray: 0.2,
        pitch_jitter_semitones: 2.0,
        pan_spray: 0.5,
        window_shape: GrainWindowShape::Triangle,
        frozen: false,
    };
    let plan = must_plan(48_000, 48_000, base_cfg)?;
    let expected = ref_digest_fnv1a64(&plan);
    assert_eq!(plan.deterministic_digest_fnv1a64(), expected);
    let hex = plan.deterministic_digest_hex();
    assert_eq!(hex.len(), 16);
    assert_eq!(hex, format!("{expected:016x}"));
    assert!(
        hex.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );

    let variants = [
        must_plan(44_100, 48_000, base_cfg)?,
        must_plan(48_000, 48_001, base_cfg)?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                seed: 56,
                ..base_cfg
            },
        )?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                density_hz: 9.0,
                ..base_cfg
            },
        )?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                grain_duration_ms: 91.0,
                ..base_cfg
            },
        )?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                position_norm: 0.51,
                ..base_cfg
            },
        )?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                position_spray: 0.21,
                ..base_cfg
            },
        )?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                pitch_jitter_semitones: 2.5,
                ..base_cfg
            },
        )?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                pan_spray: 0.51,
                ..base_cfg
            },
        )?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                window_shape: GrainWindowShape::Hann,
                ..base_cfg
            },
        )?,
        must_plan(
            48_000,
            48_000,
            CloudPlannerConfig {
                frozen: true,
                ..base_cfg
            },
        )?,
    ];
    for variant in &variants {
        assert_ne!(
            variant.deterministic_digest_fnv1a64(),
            plan.deterministic_digest_fnv1a64()
        );
    }

    let mut flipped_truncated = plan.clone();
    flipped_truncated.truncated_by_limit = true;
    assert_ne!(
        flipped_truncated.deterministic_digest_fnv1a64(),
        plan.deterministic_digest_fnv1a64()
    );

    let mut mutated_event = plan.clone();
    mutated_event.events[0].gain *= 0.99;
    assert_ne!(
        mutated_event.deterministic_digest_fnv1a64(),
        plan.deterministic_digest_fnv1a64()
    );

    let mut neg_zero = plan.clone();
    neg_zero.config.position_spray = -0.0;
    let mut pos_zero = plan.clone();
    pos_zero.config.position_spray = 0.0;
    let mut denormal = plan.clone();
    denormal.config.position_spray = DENORMAL_THRESHOLD * 0.1;
    assert_eq!(
        neg_zero.deterministic_digest_fnv1a64(),
        pos_zero.deterministic_digest_fnv1a64()
    );
    assert_eq!(
        denormal.deterministic_digest_fnv1a64(),
        pos_zero.deterministic_digest_fnv1a64()
    );
    Ok(())
}

#[test]
fn canonical_json_roundtrip_key_order_and_extra_fields_persistence() -> Result<(), String> {
    for shape in GrainWindowShape::all() {
        let cfg = CloudPlannerConfig {
            seed: 0xABCD_EF01_2345_6789,
            density_hz: 15.0,
            grain_duration_ms: 110.0,
            position_norm: 0.37,
            position_spray: 0.22,
            pitch_jitter_semitones: 4.5,
            pan_spray: 0.7,
            window_shape: shape,
            frozen: matches!(shape, GrainWindowShape::Tukey),
        };
        let plan = must_plan(48_000, 48_000, cfg)?;
        let json_first = plan.to_json().map_err(|err| err.to_string())?;
        assert!(!json_first.contains('\n'));
        assert!(!json_first.contains(' '));
        assert!(json_first.starts_with("{\"config\":{\"density_hz\":"));
        assert!(json_first.contains("\"events\":[{\"duration_samples\":"));

        let decoded = GranularCloudPlan::from_json(&json_first).map_err(|err| err.to_string())?;
        assert_eq!(decoded, plan);
        assert_eq!(
            decoded.deterministic_digest_hex(),
            plan.deterministic_digest_hex()
        );
        let json_second = decoded.to_json().map_err(|err| err.to_string())?;
        assert_eq!(json_first, json_second);
    }

    let truncated = must_plan(
        48_000,
        48_000 * 10,
        CloudPlannerConfig {
            density_hz: 200.0,
            grain_duration_ms: 15.0,
            ..CloudPlannerConfig::default()
        },
    )?;
    assert!(truncated.truncated_by_limit);
    let truncated_json = truncated.to_json().map_err(|err| err.to_string())?;
    let truncated_decoded =
        GranularCloudPlan::from_json(&truncated_json).map_err(|err| err.to_string())?;
    assert_eq!(truncated_decoded, truncated);
    assert_eq!(
        truncated_decoded.to_json().map_err(|err| err.to_string())?,
        truncated_json
    );

    let reordered_json = format!(
        " {{ \"window_frames\": 48000, \"truncated_by_limit\": false, \"schema_version\": {GRANULAR_CLOUD_PLANNER_SCHEMA_VERSION}, \"sample_rate_hz\": 48000, \"events\": [], \"config\": {{ \"window_shape\": \"hann\", \"seed\": 1, \"position_spray\": 0.0, \"position_norm\": 0.5, \"pitch_jitter_semitones\": 0.0, \"pan_spray\": 0.0, \"grain_duration_ms\": 80.0, \"frozen\": false, \"density_hz\": 0.0 }} }} "
    );
    let reordered = GranularCloudPlan::from_json(&reordered_json).map_err(|err| err.to_string())?;
    let canonical = reordered.to_json().map_err(|err| err.to_string())?;
    assert_eq!(
        canonical,
        "{\"config\":{\"density_hz\":0,\"frozen\":false,\"grain_duration_ms\":80,\"pan_spray\":0,\"pitch_jitter_semitones\":0,\"position_norm\":0.5,\"position_spray\":0,\"seed\":1,\"window_shape\":\"hann\"},\"events\":[],\"sample_rate_hz\":48000,\"schema_version\":1,\"truncated_by_limit\":false,\"window_frames\":48000}"
    );

    let mut extra = BTreeMap::new();
    assert_eq!(
        GranularCloudPlan::load_from_extra_fields(&extra).map_err(|err| err.to_string())?,
        None
    );
    extra.insert("project_note".to_owned(), "keep-me".to_owned());
    truncated
        .store_into_extra_fields(&mut extra)
        .map_err(|err| err.to_string())?;
    assert_eq!(extra.get("project_note"), Some(&"keep-me".to_owned()));
    assert_eq!(
        extra.get(GRANULAR_CLOUD_PLANNER_STORAGE_KEY),
        Some(&truncated_json)
    );
    let loaded =
        GranularCloudPlan::load_from_extra_fields(&extra).map_err(|err| err.to_string())?;
    assert_eq!(loaded, Some(truncated));
    Ok(())
}

#[test]
fn json_decoder_rejects_strict_schema_and_syntax_violations() -> Result<(), String> {
    let base = must_plan(
        48_000,
        48_000,
        CloudPlannerConfig {
            density_hz: 2.0,
            ..CloudPlannerConfig::default()
        },
    )?;
    let raw = base.to_json().map_err(|err| err.to_string())?;

    let dup_key = raw.replacen(
        "\"window_frames\":48000",
        "\"window_frames\":48000,\"window_frames\":48000",
        1,
    );
    assert!(GranularCloudPlan::from_json(&dup_key).is_err());

    let extra_key = raw.replacen(
        "\"window_frames\":48000",
        "\"window_frames\":48000,\"unexpected\":true",
        1,
    );
    assert!(GranularCloudPlan::from_json(&extra_key).is_err());

    let bad_shape = raw.replacen(
        "\"window_shape\":\"hann\"",
        "\"window_shape\":\"kaiser\"",
        1,
    );
    assert!(matches!(
        GranularCloudPlan::from_json(&bad_shape),
        Err(GranularCloudPlannerError::UnknownWindowShape { .. })
    ));

    let bad_version = raw.replacen("\"schema_version\":1", "\"schema_version\":2", 1);
    assert!(matches!(
        GranularCloudPlan::from_json(&bad_version),
        Err(GranularCloudPlannerError::UnsupportedSchemaVersion {
            found: 2,
            expected: 1
        })
    ));

    let bad_index = raw.replacen("\"index\":1", "\"index\":3", 1);
    assert!(matches!(
        GranularCloudPlan::from_json(&bad_index),
        Err(GranularCloudPlannerError::InvalidGrainEvent { index: 1, .. })
    ));

    let trailing = format!("{raw} 0");
    assert!(GranularCloudPlan::from_json(&trailing).is_err());
    assert!(GranularCloudPlan::from_json("").is_err());
    assert!(GranularCloudPlan::from_json("{\"a\":NaN}").is_err());
    assert!(GranularCloudPlan::from_json("null").is_err());
    Ok(())
}

#[test]
fn parameter_bounds_window_shapes_and_chinese_error_contract() {
    assert_eq!(semitones_to_playback_rate(0.0), 1.0);
    assert!((semitones_to_playback_rate(12.0) - 2.0).abs() <= 1.0e-5);
    assert!((semitones_to_playback_rate(-12.0) - 0.5).abs() <= 1.0e-5);
    assert_eq!(
        semitones_to_playback_rate(999.0),
        semitones_to_playback_rate(MAX_PITCH_JITTER_SEMITONES)
    );
    assert_eq!(
        semitones_to_playback_rate(-999.0),
        semitones_to_playback_rate(-MAX_PITCH_JITTER_SEMITONES)
    );

    assert!(
        GranularCloudPlan::plan_window(MIN_SAMPLE_RATE_HZ - 1, 1024, CloudPlannerConfig::default())
            .is_err()
    );
    assert!(
        GranularCloudPlan::plan_window(MAX_SAMPLE_RATE_HZ + 1, 1024, CloudPlannerConfig::default())
            .is_err()
    );
    assert!(
        GranularCloudPlan::plan_window(MIN_SAMPLE_RATE_HZ, 1024, CloudPlannerConfig::default())
            .is_ok()
    );
    assert!(
        GranularCloudPlan::plan_window(MAX_SAMPLE_RATE_HZ, 1024, CloudPlannerConfig::default())
            .is_ok()
    );
    assert!(
        GranularCloudPlan::plan_window(
            48_000,
            1024,
            CloudPlannerConfig {
                grain_duration_ms: MIN_GRAIN_DURATION_MS - 0.1,
                ..CloudPlannerConfig::default()
            }
        )
        .is_err()
    );
    assert!(
        GranularCloudPlan::plan_window(
            48_000,
            1024,
            CloudPlannerConfig {
                grain_duration_ms: MAX_GRAIN_DURATION_MS + 0.1,
                ..CloudPlannerConfig::default()
            }
        )
        .is_err()
    );

    for shape in GrainWindowShape::all() {
        assert_eq!(shape.evaluate(-1.0), shape.evaluate(0.0));
        assert_eq!(shape.evaluate(2.0), shape.evaluate(1.0));
        assert_eq!(shape.evaluate(f32::NAN), shape.evaluate(0.0));
        assert!((shape.evaluate(0.25) - shape.evaluate(0.75)).abs() <= 1.0e-5);
        assert!(shape.evaluate(0.5) >= shape.evaluate(0.1));
    }

    let err = GranularCloudPlannerError::TooManyGrains {
        count: 1025,
        max: MAX_PLANNED_GRAINS,
    };
    let msg = err.to_string();
    assert!(msg.contains("1025"));
    assert!(msg.contains("1024"));
    assert!(msg.chars().any(|c| !c.is_ascii()));
    let as_err: &dyn Error = &err;
    assert_eq!(as_err.to_string(), msg);
}
