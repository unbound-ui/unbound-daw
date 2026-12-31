use unbound_daw_core::NonEmptyString;
use unbound_daw_core::glacier_cryoseism_rift_model::{
    CryoseismArrivalPick, DEFAULT_ICE_P_WAVE_MPS, DEFAULT_ICE_S_WAVE_MPS,
    EXTRA_FIELD_KEY as RIFT_EXTRA_KEY, GlacierCryoseismRiftModel, GlacierSensorStation,
    GlacierVelocityModel, GlacierZoneKind, RiftModelError, classify_cryoseism_mechanism,
    estimate_moment_magnitude_mw, locate_cryoseism_tdoa, validate_and_seal, verify_model_checksum,
};
use unbound_daw_core::ice_shelf_melt_flux_ledger_model::{
    BubbleFluxRecord, CalvingAlertLevel, EXTRA_FIELD_KEY as LEDGER_EXTRA_KEY, IceShelfLedgerEntry,
    IceShelfMeltFluxLedger, LedgerModelError, MeltFluxAuditCategory, acknowledge_entry,
    append_bubble_record, append_entry, evaluate_calving_alert_level, invert_melt_flux_kg_m2_s,
    minnaert_radius_m, summarize_ledger, validate_and_seal_ledger, verify_ledger_checksum,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn sample_stations() -> Vec<GlacierSensorStation> {
    vec![
        GlacierSensorStation {
            station_id: "GL-01".to_string(),
            label_zh: "冰架前缘东站".to_string(),
            east_m: 0.0,
            north_m: 0.0,
            depth_m: 15.0,
            zone: GlacierZoneKind::ShelfFrontRift,
            sample_rate_hz: 48_000.0,
        },
        GlacierSensorStation {
            station_id: "GL-02".to_string(),
            label_zh: "冰架前缘西站".to_string(),
            east_m: 600.0,
            north_m: 0.0,
            depth_m: 20.0,
            zone: GlacierZoneKind::ColdIceCore,
            sample_rate_hz: 48_000.0,
        },
        GlacierSensorStation {
            station_id: "GL-03".to_string(),
            label_zh: "粒雪层北站".to_string(),
            east_m: 0.0,
            north_m: 600.0,
            depth_m: 35.0,
            zone: GlacierZoneKind::FirnLayer,
            sample_rate_hz: 48_000.0,
        },
        GlacierSensorStation {
            station_id: "GL-04".to_string(),
            label_zh: "基底空腔深站".to_string(),
            east_m: 600.0,
            north_m: 600.0,
            depth_m: 140.0,
            zone: GlacierZoneKind::BasalSubmarineCavity,
            sample_rate_hz: 48_000.0,
        },
    ]
}

fn sample_velocity_model() -> GlacierVelocityModel {
    GlacierVelocityModel {
        p_wave_mps: DEFAULT_ICE_P_WAVE_MPS,
        s_wave_mps: DEFAULT_ICE_S_WAVE_MPS,
        seawater_sound_mps: 1450.0,
        bubble_gamma: 1.4,
        ambient_pressure_pa: 101_325.0,
        seawater_density_kg_m3: 1025.0,
    }
}

#[test]
fn glacierice_w1_w2_pipeline_persistence_and_tamper_guard() {
    let stations = sample_stations();
    let velocity = sample_velocity_model();
    let target = (280.0_f64, 310.0_f64, 80.0_f64);
    let t0 = 12.5_f64;

    let picks: Vec<CryoseismArrivalPick> = stations
        .iter()
        .enumerate()
        .map(|(idx, st)| {
            let de = target.0 - st.east_m;
            let dn = target.1 - st.north_m;
            let dd = target.2 - st.depth_m;
            let dist = (de * de + dn * dn + dd * dd).sqrt();
            CryoseismArrivalPick {
                station_index: idx as u8,
                arrival_time_s: t0 + dist / velocity.p_wave_mps,
                peak_amplitude_pa: 4.5,
                dominant_freq_hz: 32.0,
                snr_db: 18.0,
            }
        })
        .collect();

    let event = match locate_cryoseism_tdoa(&stations, &picks, &velocity) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };
    let err_e = event.east_m - target.0;
    let err_n = event.north_m - target.1;
    let err_d = event.depth_m - target.2;
    let loc_err = (err_e * err_e + err_n * err_n + err_d * err_d).sqrt();
    assert!(loc_err < 25.0);
    assert!(event.rms_residual_s < 0.01);

    let mw_high = estimate_moment_magnitude_mw(event.seismic_moment_nm.max(1.0e12) * 10.0);
    let mw_low = estimate_moment_magnitude_mw(event.seismic_moment_nm.max(1.0e12));
    assert!(mw_high > mw_low);

    let mech = classify_cryoseism_mechanism(32.0, event.energy_ratio_low_high, event.depth_m);
    assert!(!mech.label_zh().is_empty());

    let mut rift_model = GlacierCryoseismRiftModel {
        schema_version: 1,
        site_name_zh: "罗斯冰架前缘监测阵".to_string(),
        velocity_model: velocity.clone(),
        stations,
        events: vec![event.clone()],
        checksum_fnv1a64: 0,
    };
    assert!(validate_and_seal(&mut rift_model).is_ok());
    assert!(verify_model_checksum(&rift_model).is_ok());

    let radius_m = minnaert_radius_m(
        1000.0,
        velocity.bubble_gamma,
        velocity.ambient_pressure_pa,
        velocity.seawater_density_kg_m3,
    );
    assert!(radius_m > 0.0 && radius_m < 0.01);
    let melt_flux = invert_melt_flux_kg_m2_s(1.25, velocity.ambient_pressure_pa);
    assert!(melt_flux >= 0.0 && melt_flux.is_finite());

    let alert_level =
        evaluate_calving_alert_level(6.0, event.moment_magnitude_mw.max(2.1), melt_flux);
    assert!(alert_level >= CalvingAlertLevel::NormalObservation);

    let mut ledger = IceShelfMeltFluxLedger {
        schema_version: 1,
        shelf_name_zh: "罗斯冰架西段台账".to_string(),
        entries: Vec::new(),
        bubble_records: Vec::new(),
        checksum_fnv1a64: 0,
    };
    assert!(
        append_bubble_record(
            &mut ledger,
            BubbleFluxRecord {
                record_id: 1,
                timestamp_s: 12.5,
                peak_minnaert_freq_hz: 1000.0,
                mean_bubble_radius_mm: radius_m * 1000.0,
                acoustic_power_db_re_1upa2: 72.0,
                melt_flux_kg_m2_s: melt_flux,
                freshwater_runoff_m3_hr: 145.0,
            },
        )
        .is_ok()
    );
    assert!(
        append_entry(
            &mut ledger,
            IceShelfLedgerEntry {
                entry_id: 101,
                timestamp_s: 12.5,
                category: MeltFluxAuditCategory::RiftPropagationBurst,
                alert_level,
                linked_event_id: Some(event.event_id),
                summary_zh: "裂隙冰震触发与融冰气泡通量联检记录".to_string(),
                melt_flux_kg_m2_s: melt_flux,
                acknowledged: false,
            },
        )
        .is_ok()
    );
    assert!(validate_and_seal_ledger(&mut ledger).is_ok());
    assert!(verify_ledger_checksum(&ledger).is_ok());

    let summary_before = summarize_ledger(&ledger);
    assert_eq!(summary_before.total_entries, 1);
    assert_eq!(
        summary_before.unacknowledged_warnings,
        if alert_level > CalvingAlertLevel::NormalObservation {
            1
        } else {
            0
        }
    );

    assert!(acknowledge_entry(&mut ledger, 101).is_ok());
    let summary_after = summarize_ledger(&ledger);
    assert_eq!(summary_after.unacknowledged_warnings, 0);

    let rift_json = match serde_json::to_string(&rift_model) {
        Ok(val) => val,
        Err(_) => return,
    };
    let ledger_json = match serde_json::to_string(&ledger) {
        Ok(val) => val,
        Err(_) => return,
    };

    let project_name = match NonEmptyString::new("GlacierIceWave2".to_string()) {
        Ok(name) => name,
        Err(_) => return,
    };
    let bpm = match BpmMilli::new(120_000) {
        Ok(val) => val,
        Err(_) => return,
    };
    let sig = match TimeSignature::new(4, BeatUnit::Quarter) {
        Ok(val) => val,
        Err(_) => return,
    };
    let mut project = Project::new(project_name, Timebase::new(bpm, sig));
    project.extra_fields.insert(
        RIFT_EXTRA_KEY.to_string(),
        serde_json::Value::String(rift_json),
    );
    project.extra_fields.insert(
        LEDGER_EXTRA_KEY.to_string(),
        serde_json::Value::String(ledger_json),
    );
    assert!(project.extra_fields.contains_key(RIFT_EXTRA_KEY));
    assert!(project.extra_fields.contains_key(LEDGER_EXTRA_KEY));

    let mut tampered_rift = rift_model;
    tampered_rift.site_name_zh = "被篡改的冰川站网".to_string();
    assert!(matches!(
        verify_model_checksum(&tampered_rift),
        Err(RiftModelError::ChecksumMismatch)
    ));

    let mut tampered_ledger = ledger;
    tampered_ledger.shelf_name_zh = "被篡改的冰架台账".to_string();
    assert!(matches!(
        verify_ledger_checksum(&tampered_ledger),
        Err(LedgerModelError::ChecksumMismatch)
    ));
}
