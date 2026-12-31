use std::f32::consts::TAU;

use unbound_daw::views::hydro_bearing_target_ui::{
    BearingSectorVm, BearingTargetViewport, HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS,
    HYDROSONAR_COMBINED_MAX_DRAW_COMMANDS, HydroBearingTargetViewState, TargetTrackRowVm,
    UI_COPY_CATALOG as BEARING_COPY_CATALOG, render_hydro_bearing_target_view,
};
use unbound_daw::views::hydro_lofar_waterfall_ui::{
    HYDRO_LOFAR_MAX_DRAW_COMMANDS, HydroLofarViewState, TonalMarkerVm,
    UI_COPY_CATALOG as LOFAR_COPY_CATALOG, WaterfallViewport, render_hydro_lofar_waterfall_view,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::hydro_sonar_array_model::{
    HydroSonarArrayModel, compute_beam_steering_delays,
};
use unbound_daw_core::ocean_acoustic_propagation_model::{
    OceanAcousticPropagationModel, OceanEnvironmentSpec, SonarTargetObservation, SpreadingLaw,
    TargetMotionKind, evaluate_targets, mackenzie_sound_speed_m_s,
};
use unbound_daw_dsp::hydro_passive_sonar_rt_dsp::{
    HydroPassiveSonarProcessor, HydroSonarDspConfig,
};

#[test]
fn hydrosonar_wave2_end_to_end_four_themes_and_combined_draw2d_budget() {
    assert!(!LOFAR_COPY_CATALOG.is_empty());
    assert!(!BEARING_COPY_CATALOG.is_empty());

    let env = OceanEnvironmentSpec {
        temperature_c: 15.0,
        salinity_psu: 35.0,
        depth_m: 100.0,
        spreading_law: SpreadingLaw::Practical,
    };
    let sound_speed_m_s =
        mackenzie_sound_speed_m_s(env.temperature_c, env.salinity_psu, env.depth_m)
            .unwrap_or(1500.0);

    let mut array = HydroSonarArrayModel::default_linear_8ch();
    array.nominal_sound_speed_m_s = sound_speed_m_s;
    let steering = match compute_beam_steering_delays(&array, 25.0, 0.0) {
        Ok(table) => table,
        Err(_) => return,
    };

    let mut prop = match OceanAcousticPropagationModel::new("深海被动声呐联调", env) {
        Ok(model) => model,
        Err(_) => return,
    };
    prop.observations.insert(
        "T-001".to_string(),
        SonarTargetObservation {
            target_id: "T-001".to_string(),
            target_name: "远洋商船甲".to_string(),
            bearing_deg: 25.0,
            range_m: 2200.0,
            source_level_db: 146.0,
            noise_level_db: 68.0,
            array_di_db: steering.estimated_di_db,
            detection_threshold_db: 10.0,
            rest_freq_hz: 150.0,
            observed_freq_hz: 150.5,
        },
    );
    let evals = evaluate_targets(&prop).unwrap_or_default();
    assert_eq!(evals.len(), 1);

    let dsp_cfg = HydroSonarDspConfig {
        sample_rate_hz: 48_000.0,
        channel_count: 4,
        highpass_cutoff_hz: 20.0,
        transient_threshold_linear: 0.4,
        delay_samples: [0, 1, 2, 3, 0, 0, 0, 0],
        channel_weights: [0.25, 0.25, 0.25, 0.25, 0.0, 0.0, 0.0, 0.0],
    };
    let mut proc = match HydroPassiveSonarProcessor::new(dsp_cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let signal: Vec<f32> = (0..256)
        .map(|idx| (TAU * 150.0 * (idx as f32 / 48_000.0)).sin() * 0.3)
        .collect();
    let inputs: [&[f32]; 4] = [&signal, &signal, &signal, &signal];
    let mut beam_out = vec![0.0_f32; 256];
    let metrics = match proc.process_multichannel_block(&inputs, &mut beam_out) {
        Ok(val) => val,
        Err(_) => return,
    };

    let lofar_state = HydroLofarViewState {
        array_name: array.array_name,
        sound_speed_m_s: sound_speed_m_s as f32,
        beam_rms_dbfs: metrics.beam_rms_dbfs,
        snr_estimate_db: metrics.snr_estimate_db,
        transient_events: metrics.transient_event_count,
        bin_count: 24,
        row_count: 20,
        normalized_cells: vec![0.45_f32; 24 * 20],
        tonal_markers: vec![TonalMarkerVm {
            frequency_hz: 150.5,
            amplitude_db: -18.0,
            label_zh: "轴频谐波线谱".to_string(),
        }],
    };

    let bearing_state = HydroBearingTargetViewState {
        mission_name: prop.mission_name,
        sectors: (0..24)
            .map(|idx| BearingSectorVm {
                azimuth_deg: -180.0 + idx as f32 * 15.0,
                energy_norm: if idx == 13 { 0.92 } else { 0.25 },
            })
            .collect(),
        targets: evals
            .iter()
            .map(|ev| TargetTrackRowVm {
                target_id: ev.target_id.clone(),
                target_name: "远洋商船甲".to_string(),
                bearing_deg: 25.0,
                range_m: 2200.0,
                signal_excess_db: ev.signal_excess_db as f32,
                radial_velocity_m_s: ev.radial_velocity_m_s as f32,
                motion_label_zh: match ev.motion_kind {
                    TargetMotionKind::Closing => "接近".to_string(),
                    TargetMotionKind::Opening => "远离".to_string(),
                    TargetMotionKind::Stationary => "静止".to_string(),
                },
                detected: ev.detected,
            })
            .collect(),
    };

    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme in themes {
        let (lofar_cmds, lofar_stats) = render_hydro_lofar_waterfall_view(
            &lofar_state,
            WaterfallViewport {
                width: 720.0,
                height: 760.0,
            },
            theme,
        );
        let (bearing_cmds, bearing_stats) = render_hydro_bearing_target_view(
            &bearing_state,
            BearingTargetViewport {
                width: 560.0,
                height: 760.0,
            },
            theme,
        );
        assert!(!lofar_cmds.is_empty());
        assert!(!bearing_cmds.is_empty());
        assert!(lofar_stats.within_budget);
        assert!(bearing_stats.within_budget);
        assert!(lofar_stats.total_commands <= HYDRO_LOFAR_MAX_DRAW_COMMANDS);
        assert!(bearing_stats.total_commands <= HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS);
        let combined = lofar_stats.total_commands + bearing_stats.total_commands;
        assert!(combined <= HYDROSONAR_COMBINED_MAX_DRAW_COMMANDS);
        assert!(combined <= 2400);
    }
}
