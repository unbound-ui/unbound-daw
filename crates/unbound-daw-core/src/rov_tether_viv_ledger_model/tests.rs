use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    FNV1A_64_OFFSET_BASIS, MAX_VIV_MODES, ROV_TETHER_VIV_LEDGER_KEY, RovTetherVivLedgerModel,
    TetherSegmentSpec, VivLedgerEntry, VivLockInState, append_ledger_entry, classify_viv_lock_in,
    compute_miner_increment, compute_reduced_velocity, compute_strouhal_shedding_hz, fnv1a_64,
    load_from_extra_fields, save_to_extra_fields, verify_ledger_chain,
};

fn sample_segment() -> TetherSegmentSpec {
    TetherSegmentSpec {
        segment_id: 1,
        outer_diameter_m: 0.04,
        strouhal_number: 0.2,
        natural_freq_hz: 2.5,
        sn_slope_m: 3.0,
        sn_intercept_a: 1.0e11,
        design_fatigue_limit: 1.0,
    }
}

fn sample_model() -> RovTetherVivLedgerModel {
    RovTetherVivLedgerModel {
        schema_version: 1,
        tether_tag: "深海系缆-主脐带-01".to_string(),
        segments: vec![sample_segment()],
        entries: Vec::new(),
        checksum_fnv1a64: 0,
    }
}

fn make_entry(
    entry_id: u64,
    timestamp_ms: u64,
    current_speed_m_s: f64,
    shedding_freq_hz: f64,
    reduced_velocity: f64,
    incremental_damage: f64,
    cumulative_damage: f64,
    lock_in_state: VivLockInState,
) -> VivLedgerEntry {
    VivLedgerEntry {
        entry_id,
        timestamp_ms,
        segment_id: 1,
        current_speed_m_s,
        shedding_freq_hz,
        reduced_velocity,
        rms_strain_micro: 120.0,
        cycle_count: 1000,
        incremental_damage,
        cumulative_damage,
        lock_in_state,
        prev_chain_hash: 0,
        entry_hash: 0,
    }
}

#[test]
fn fnv1a_64_matches_standard_vectors() {
    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    assert_eq!(MAX_VIV_MODES, 6);
    assert_eq!(ROV_TETHER_VIV_LEDGER_KEY, "rov_tether_viv_ledger_model_v1");
}

#[test]
fn strouhal_shedding_frequency_accuracy_and_guards() -> Result<(), String> {
    let freq = compute_strouhal_shedding_hz(0.2, 1.2, 0.04)?;
    assert!((freq - 6.0).abs() < 1e-6);

    let zero_speed = compute_strouhal_shedding_hz(0.2, 0.0, 0.04)?;
    assert!((zero_speed - 0.0).abs() < 1e-12);

    assert!(compute_strouhal_shedding_hz(0.0, 1.0, 0.04).is_err());
    assert!(compute_strouhal_shedding_hz(0.2, -0.1, 0.04).is_err());
    assert!(compute_strouhal_shedding_hz(0.2, 1.0, 0.0).is_err());
    assert!(compute_strouhal_shedding_hz(f64::NAN, 1.0, 0.04).is_err());
    Ok(())
}

#[test]
fn reduced_velocity_and_lock_in_classification() -> Result<(), String> {
    let vr_lock = compute_reduced_velocity(0.6, 2.5, 0.04)?;
    assert!((vr_lock - 6.0).abs() < 1e-6);
    assert_eq!(
        classify_viv_lock_in(vr_lock, 0.1, 1.0),
        VivLockInState::CrossFlowLockIn
    );
    assert_eq!(
        classify_viv_lock_in(4.0, 0.1, 1.0),
        VivLockInState::CrossFlowLockIn
    );
    assert_eq!(
        classify_viv_lock_in(8.0, 0.1, 1.0),
        VivLockInState::CrossFlowLockIn
    );
    assert_eq!(
        classify_viv_lock_in(2.0, 0.1, 1.0),
        VivLockInState::InLineLockIn
    );
    assert_eq!(
        classify_viv_lock_in(3.6, 0.1, 1.0),
        VivLockInState::Transition
    );
    assert_eq!(
        classify_viv_lock_in(9.0, 0.1, 1.0),
        VivLockInState::Transition
    );
    assert_eq!(
        classify_viv_lock_in(0.8, 0.1, 1.0),
        VivLockInState::Quiescent
    );
    assert_eq!(
        classify_viv_lock_in(12.0, 0.1, 1.0),
        VivLockInState::Quiescent
    );
    assert_eq!(
        classify_viv_lock_in(6.0, 1.0, 1.0),
        VivLockInState::CriticalFatigue
    );

    assert!(compute_reduced_velocity(0.5, 0.0, 0.04).is_err());
    assert!(compute_reduced_velocity(-0.5, 2.5, 0.04).is_err());
    assert!(compute_reduced_velocity(0.5, 2.5, -0.04).is_err());
    Ok(())
}

#[test]
fn miner_damage_monotonic_and_critical_trigger() -> Result<(), String> {
    let seg = sample_segment();
    let d1 = compute_miner_increment(1000, 100.0, seg.sn_slope_m, seg.sn_intercept_a)?;
    let d2 = compute_miner_increment(2000, 100.0, seg.sn_slope_m, seg.sn_intercept_a)?;
    assert!((d1 - 0.01).abs() < 1e-12);
    assert!(d2 > d1);

    let d_zero = compute_miner_increment(0, 100.0, seg.sn_slope_m, seg.sn_intercept_a)?;
    assert_eq!(d_zero, 0.0);

    let mut cumulative = 0.0;
    let mut states = Vec::new();
    for _ in 0..100 {
        cumulative += d1;
        states.push(classify_viv_lock_in(
            5.5,
            cumulative,
            seg.design_fatigue_limit,
        ));
    }
    assert_eq!(states.first(), Some(&VivLockInState::CrossFlowLockIn));
    assert_eq!(states.last(), Some(&VivLockInState::CriticalFatigue));

    assert!(compute_miner_increment(10, -5.0, 3.0, 1.0e11).is_err());
    assert!(compute_miner_increment(10, 50.0, 0.0, 1.0e11).is_err());
    assert!(compute_miner_increment(10, 50.0, 3.0, 0.0).is_err());
    Ok(())
}

#[test]
fn ledger_chain_tamper_detection() -> Result<(), String> {
    let mut model = sample_model();
    let h1 = append_ledger_entry(
        &mut model,
        make_entry(
            1,
            1000,
            0.6,
            3.0,
            6.0,
            0.05,
            0.05,
            VivLockInState::CrossFlowLockIn,
        ),
    )?;
    let h2 = append_ledger_entry(
        &mut model,
        make_entry(
            2,
            2000,
            0.7,
            3.5,
            7.0,
            0.10,
            0.15,
            VivLockInState::CrossFlowLockIn,
        ),
    )?;
    assert_ne!(h1, h2);
    assert_eq!(model.entries[0].prev_chain_hash, FNV1A_64_OFFSET_BASIS);
    assert_eq!(model.entries[1].prev_chain_hash, h1);
    verify_ledger_chain(&model)?;

    let mut tampered_speed = model.clone();
    tampered_speed.entries[0].current_speed_m_s += 0.001;
    assert!(verify_ledger_chain(&tampered_speed).is_err());

    let mut tampered_prev = model.clone();
    tampered_prev.entries[1].prev_chain_hash ^= 1;
    assert!(verify_ledger_chain(&tampered_prev).is_err());

    let mut tampered_hash = model.clone();
    tampered_hash.entries[1].entry_hash ^= 1;
    assert!(verify_ledger_chain(&tampered_hash).is_err());

    let mut tampered_sum = model.clone();
    tampered_sum.checksum_fnv1a64 ^= 1;
    assert!(verify_ledger_chain(&tampered_sum).is_err());

    let mut regress = model.clone();
    assert!(
        append_ledger_entry(
            &mut regress,
            make_entry(
                3,
                3000,
                0.4,
                2.0,
                4.0,
                0.01,
                0.10,
                VivLockInState::Transition
            ),
        )
        .is_err()
    );
    assert!(
        append_ledger_entry(
            &mut regress,
            make_entry(
                2,
                3000,
                0.4,
                2.0,
                4.0,
                0.01,
                0.20,
                VivLockInState::Transition
            ),
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn extra_fields_round_trip_and_corruption_guard() -> Result<(), String> {
    let mut model = sample_model();
    append_ledger_entry(
        &mut model,
        make_entry(
            1,
            10_000,
            0.55,
            2.75,
            5.5,
            0.12,
            0.12,
            VivLockInState::CrossFlowLockIn,
        ),
    )?;
    append_ledger_entry(
        &mut model,
        make_entry(
            2,
            20_000,
            0.65,
            3.25,
            6.5,
            0.88,
            1.00,
            VivLockInState::CriticalFatigue,
        ),
    )?;

    let mut extra_fields = BTreeMap::new();
    save_to_extra_fields(&mut extra_fields, &model)?;
    assert!(extra_fields.contains_key(ROV_TETHER_VIV_LEDGER_KEY));

    let loaded = load_from_extra_fields(&extra_fields)?;
    assert_eq!(loaded, model);

    let empty = BTreeMap::new();
    assert!(load_from_extra_fields(&empty).is_err());

    let mut bad = model.clone();
    bad.entries[0].rms_strain_micro = 999.0;
    assert!(save_to_extra_fields(&mut BTreeMap::new(), &bad).is_err());
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rov_tether_viv_ledger_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let double_slash = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tm = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = ["un", "wrap("].concat();
    let kw_ex = ["ex", "pect("].concat();
    let kw_p = ["pa", "nic!"].concat();
    let kw_td = ["to", "do!"].concat();
    let kw_ui = ["unimple", "mented!"].concat();
    let kw_ur = ["unreach", "able!"].concat();
    let kw_rg = ["Draw2dColor", "::Rgba"].concat();
    let kw_g = ["g", "en"].concat();

    let forbidden = [
        double_slash,
        block_open,
        block_close,
        kw_u,
        kw_e,
        kw_tm,
        kw_hm,
        kw_hs,
        kw_uw,
        kw_ex,
        kw_p,
        kw_td,
        kw_ui,
        kw_ur,
        kw_rg,
    ];

    let mut checked = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in &forbidden {
            if content.contains(token.as_str()) {
                return Err(format!("文件 {} 包含禁用片段：{token}", path.display()));
            }
        }
        for word in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            if word == kw_g {
                return Err(format!("文件 {} 包含 Rust 2024 保留字", path.display()));
            }
        }
        checked += 1;
    }
    assert!(checked >= 5, "检查的源文件数量不足");
    Ok(())
}
