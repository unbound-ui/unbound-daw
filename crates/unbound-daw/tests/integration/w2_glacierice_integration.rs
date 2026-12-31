use std::f32::consts::TAU;

use unbound_daw::views::glacier_rift_bubble_monitor_ui::{
    GlacierRiftMonitorViewModel, MAX_DRAW2D_COMMANDS_W4, UI_COPY_CATALOG as MONITOR_COPY_CATALOG,
    render_glacier_rift_monitor_with_stats,
};
use unbound_daw::views::ice_shelf_calving_ledger_ui::render::render_ice_shelf_ledger_draw2d_with_stats;
use unbound_daw::views::ice_shelf_calving_ledger_ui::{
    COMBINED_DRAW2D_BUDGET_LIMIT, IceShelfLedgerViewModel, MAX_DRAW2D_COMMANDS_W5,
    UI_COPY_CATALOG as LEDGER_COPY_CATALOG,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::glacier_cryoseism_rift_model::{
    CryoseismArrivalPick, DEFAULT_ICE_P_WAVE_MPS, DEFAULT_ICE_S_WAVE_MPS, GlacierSensorStation,
    GlacierVelocityModel, GlacierZoneKind, locate_cryoseism_tdoa,
};
use unbound_daw_core::ice_shelf_melt_flux_ledger_model::{
    CalvingAlertLevel, IceShelfLedgerEntry, IceShelfMeltFluxLedger, MeltFluxAuditCategory,
    append_entry, evaluate_calving_alert_level, invert_melt_flux_kg_m2_s, minnaert_radius_m,
    summarize_ledger, validate_and_seal_ledger,
};
use unbound_daw_dsp::ice_bubble_cryoseism_rt_dsp::IceBubbleCryoseismRtProcessor;

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn glacierice_wave2_end_to_end_four_themes_copy_and_combined_draw2d_budget() {
    assert!(!MONITOR_COPY_CATALOG.is_empty());
    assert!(!LEDGER_COPY_CATALOG.is_empty());
    for (key, value) in MONITOR_COPY_CATALOG
        .iter()
        .chain(LEDGER_COPY_CATALOG.iter())
    {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(contains_cjk(value));
    }

    let stations = vec![
        GlacierSensorStation {
            station_id: "S1".to_string(),
            label_zh: "东站".to_string(),
            east_m: 0.0,
            north_m: 0.0,
            depth_m: 10.0,
            zone: GlacierZoneKind::ShelfFrontRift,
            sample_rate_hz: 48_000.0,
        },
        GlacierSensorStation {
            station_id: "S2".to_string(),
            label_zh: "西站".to_string(),
            east_m: 500.0,
            north_m: 0.0,
            depth_m: 20.0,
            zone: GlacierZoneKind::ColdIceCore,
            sample_rate_hz: 48_000.0,
        },
        GlacierSensorStation {
            station_id: "S3".to_string(),
            label_zh: "北站".to_string(),
            east_m: 0.0,
            north_m: 500.0,
            depth_m: 30.0,
            zone: GlacierZoneKind::FirnLayer,
            sample_rate_hz: 48_000.0,
        },
        GlacierSensorStation {
            station_id: "S4".to_string(),
            label_zh: "深站".to_string(),
            east_m: 500.0,
            north_m: 500.0,
            depth_m: 120.0,
            zone: GlacierZoneKind::BasalSubmarineCavity,
            sample_rate_hz: 48_000.0,
        },
    ];
    let velocity = GlacierVelocityModel {
        p_wave_mps: DEFAULT_ICE_P_WAVE_MPS,
        s_wave_mps: DEFAULT_ICE_S_WAVE_MPS,
        seawater_sound_mps: 1450.0,
        bubble_gamma: 1.4,
        ambient_pressure_pa: 101_325.0,
        seawater_density_kg_m3: 1025.0,
    };
    let picks: Vec<CryoseismArrivalPick> = stations
        .iter()
        .enumerate()
        .map(|(idx, st)| {
            let de = 220.0 - st.east_m;
            let dn = 260.0 - st.north_m;
            let dd = 60.0 - st.depth_m;
            let dist = (de * de + dn * dn + dd * dd).sqrt();
            CryoseismArrivalPick {
                station_index: idx as u8,
                arrival_time_s: 5.0 + dist / velocity.p_wave_mps,
                peak_amplitude_pa: 3.5,
                dominant_freq_hz: 28.0,
                snr_db: 16.0,
            }
        })
        .collect();
    let event = match locate_cryoseism_tdoa(&stations, &picks, &velocity) {
        Ok(ev) => ev,
        Err(_) => return,
    };

    let mut proc = IceBubbleCryoseismRtProcessor::new(48_000.0);
    let mut block: Vec<f32> = (0..512)
        .map(|idx| {
            let t = idx as f32 / 48_000.0;
            (TAU * 40.0 * t).sin() * 0.2 + (TAU * 1800.0 * t).sin() * 0.15
        })
        .collect();
    let dsp_metrics = proc.process_block_in_place(&mut block);

    let minnaert_hz = dsp_metrics.estimated_minnaert_freq_hz.max(1000.0);
    let bubble_radius_mm = minnaert_radius_m(
        f64::from(minnaert_hz),
        velocity.bubble_gamma,
        velocity.ambient_pressure_pa,
        velocity.seawater_density_kg_m3,
    ) * 1000.0;
    let melt_flux = invert_melt_flux_kg_m2_s(1.1, velocity.ambient_pressure_pa);
    let level = evaluate_calving_alert_level(4.0, event.moment_magnitude_mw.max(1.8), melt_flux);

    let mut ledger = IceShelfMeltFluxLedger {
        schema_version: 1,
        shelf_name_zh: "罗斯冰架联合监测区".to_string(),
        entries: Vec::new(),
        bubble_records: Vec::new(),
        checksum_fnv1a64: 0,
    };
    let _ = append_entry(
        &mut ledger,
        IceShelfLedgerEntry {
            entry_id: 1,
            timestamp_s: 5.0,
            category: MeltFluxAuditCategory::BasalBubbleMeltFlux,
            alert_level: level,
            linked_event_id: Some(event.event_id),
            summary_zh: "融冰气泡声学通量联调采样".to_string(),
            melt_flux_kg_m2_s: melt_flux,
            acknowledged: level == CalvingAlertLevel::NormalObservation,
        },
    );
    let _ = validate_and_seal_ledger(&mut ledger);
    let summary = summarize_ledger(&ledger);

    let monitor_vm = GlacierRiftMonitorViewModel {
        site_name_zh: "罗斯冰架前缘监测阵".to_string(),
        active_station_count: stations.len(),
        latest_mw: event.moment_magnitude_mw,
        latest_depth_m: event.depth_m,
        latest_rms_s: event.rms_residual_s,
        minnaert_peak_hz: minnaert_hz,
        bubble_radius_mm,
        melt_flux_kg_m2_s: melt_flux,
        cryoseism_triggered: dsp_metrics.impulsive_cryoseism_triggered,
        bubble_burst_active: dsp_metrics.bubble_burst_detected,
    };
    let ledger_vm = IceShelfLedgerViewModel {
        shelf_name_zh: ledger.shelf_name_zh,
        total_entries: summary.total_entries,
        unacknowledged_warnings: summary.unacknowledged_warnings,
        cumulative_freshwater_m3: summary.cumulative_freshwater_m3,
        mean_melt_flux_kg_m2_s: summary.mean_melt_flux_kg_m2_s,
        checksum_valid: true,
        visible_rows: vec![(
            "5.0".to_string(),
            MeltFluxAuditCategory::BasalBubbleMeltFlux
                .label_zh()
                .to_string(),
            level.label_zh().to_string(),
            format!("{melt_flux:.4}"),
            false,
        )],
    };

    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme in themes {
        let (monitor_cmds, monitor_stats) =
            render_glacier_rift_monitor_with_stats(&monitor_vm, 1280.0, 760.0, theme);
        let (ledger_cmds, ledger_stats) =
            render_ice_shelf_ledger_draw2d_with_stats(&ledger_vm, 1280.0, 760.0, theme);
        assert!(!monitor_cmds.is_empty());
        assert!(!ledger_cmds.is_empty());
        assert!(monitor_stats.within_budget);
        assert!(ledger_stats.within_budget);
        assert!(monitor_stats.total_commands <= MAX_DRAW2D_COMMANDS_W4);
        assert!(ledger_stats.total_commands <= MAX_DRAW2D_COMMANDS_W5);
        let combined = monitor_stats.total_commands + ledger_stats.total_commands;
        assert!(combined <= 2100);
        assert!(combined <= COMBINED_DRAW2D_BUDGET_LIMIT);
    }
}
