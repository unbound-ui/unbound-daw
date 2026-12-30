use crate::analog_calibration_planner::{
    AnalogCalibrationPlan, AnalogCalibrationPlanner, CalibrationConsoleTopology,
    CalibrationEqStandard, CalibrationProfile, CalibrationSnapshot, CalibrationSnapshotDiff,
    CalibrationTapeFormula, CalibrationTapeSpeed, CrosstalkConfig, DEFAULT_ADJACENT_CROSSTALK_DB,
    HarmonicSweepConfig, MAX_ADJACENT_CROSSTALK_DB, MIN_ADJACENT_CROSSTALK_DB, TrackLevelStats,
    TrackSlotSpec, VuReferenceLevel, build_calibration_snapshot, diff_snapshots,
};
use crate::model::Project;
use crate::tape_console_model::{
    ConsoleTopology, TapeConsoleModelError, TapeConsoleStudioState, TapeEqStandard, TapeFormula,
    TapeSpeedIps, load_tape_console_from_project, save_tape_console_to_project,
};

pub const DEFAULT_CALIBRATION_SAMPLE_RATE_HZ: u32 = 48_000;

#[must_use]
pub fn formula_to_calibration(formula: TapeFormula) -> CalibrationTapeFormula {
    match formula {
        TapeFormula::Formula456 => CalibrationTapeFormula::Formula456,
        TapeFormula::Formula900 => CalibrationTapeFormula::Formula900,
        TapeFormula::FormulaGp9 => CalibrationTapeFormula::FormulaGp9,
        TapeFormula::Formula250 => CalibrationTapeFormula::Formula250,
    }
}

#[must_use]
pub fn speed_to_calibration(speed: TapeSpeedIps) -> CalibrationTapeSpeed {
    match speed {
        TapeSpeedIps::Ips7_5 => CalibrationTapeSpeed::Ips7_5,
        TapeSpeedIps::Ips15 => CalibrationTapeSpeed::Ips15,
        TapeSpeedIps::Ips30 => CalibrationTapeSpeed::Ips30,
    }
}

#[must_use]
pub fn topology_to_calibration(topology: ConsoleTopology) -> CalibrationConsoleTopology {
    match topology {
        ConsoleTopology::BritishVca => CalibrationConsoleTopology::BritishVca,
        ConsoleTopology::AmericanDiscrete => CalibrationConsoleTopology::AmericanDiscrete,
        ConsoleTopology::TubeBus => CalibrationConsoleTopology::TubeBus,
    }
}

#[must_use]
pub fn eq_standard_to_calibration(eq_standard: TapeEqStandard) -> CalibrationEqStandard {
    match eq_standard {
        TapeEqStandard::Nab => CalibrationEqStandard::Nab,
        TapeEqStandard::Ccir => CalibrationEqStandard::Ccir,
        TapeEqStandard::Aes => CalibrationEqStandard::Aes,
    }
}

#[must_use]
pub fn build_calibration_profile_from_state(
    state: &TapeConsoleStudioState,
    vu_reference: VuReferenceLevel,
    sample_rate_hz: u32,
) -> CalibrationProfile {
    let clean = state.sanitized();
    let crosstalk_amount = f64::from(clean.crosstalk_amount.clamp(0.0, 1.0));
    let adjacent_crosstalk_db = if crosstalk_amount <= 1e-4 {
        MIN_ADJACENT_CROSSTALK_DB
    } else {
        MIN_ADJACENT_CROSSTALK_DB
            + (MAX_ADJACENT_CROSSTALK_DB - MIN_ADJACENT_CROSSTALK_DB) * crosstalk_amount
    };

    let crosstalk = CrosstalkConfig {
        enabled: !clean.bypass && crosstalk_amount > 1e-4,
        adjacent_crosstalk_db: if adjacent_crosstalk_db.is_finite() {
            adjacent_crosstalk_db
        } else {
            DEFAULT_ADJACENT_CROSSTALK_DB
        },
        ..CrosstalkConfig::default()
    };

    let sweep = HarmonicSweepConfig {
        formula: formula_to_calibration(clean.tape_formula),
        speed: speed_to_calibration(clean.tape_speed),
        topology: topology_to_calibration(clean.console_topology),
        eq_standard: eq_standard_to_calibration(clean.bias_calibration.calibration_eq_curve),
        drive_db: f64::from(clean.drive_db),
        bias_trim_db: f64::from(clean.bias_calibration.bias_trim_db),
        head_gap_um: f64::from(clean.bias_calibration.head_gap_um),
        reference_dbfs: vu_reference.reference_dbfs(),
        sample_rate_hz: sample_rate_hz.max(8_000),
    };

    CalibrationProfile {
        vu_reference,
        crosstalk,
        sweep,
    }
    .sanitized()
}

fn find_track_group_id(state: &TapeConsoleStudioState, track_index: u32) -> Option<u8> {
    for (idx, group) in state.groups.iter().enumerate() {
        if group.enabled && group.member_tracks.contains(&track_index) {
            return u8::try_from(idx).ok();
        }
    }
    None
}

#[must_use]
pub fn derive_track_slots_from_project(
    project: &Project,
    state: &TapeConsoleStudioState,
) -> Vec<TrackSlotSpec> {
    let mut slots = Vec::with_capacity(project.tracks.len().max(2));
    if project.tracks.is_empty() {
        let g0 = find_track_group_id(state, 1);
        let g1 = find_track_group_id(state, 2);
        slots.push(TrackSlotSpec::stereo_left(1, 0, g0, 1));
        slots.push(TrackSlotSpec::stereo_right(2, 1, g1, 1));
        return slots;
    }

    for (slot_index, _track_id) in project.tracks.keys().enumerate() {
        let track_num = u32::try_from(slot_index.saturating_add(1)).unwrap_or(u32::MAX);
        let group_bus_id = find_track_group_id(state, track_num);
        slots.push(TrackSlotSpec::mono(track_num, slot_index, group_bus_id));
    }
    slots
}

#[must_use]
pub fn derive_default_track_levels(
    project: &Project,
    state: &TapeConsoleStudioState,
    vu_reference: VuReferenceLevel,
) -> Vec<TrackLevelStats> {
    let ref_dbfs = vu_reference.reference_dbfs();
    if project.tracks.is_empty() {
        let mut left = TrackLevelStats::new_nominal(1, "主母线 L", ref_dbfs, ref_dbfs + 6.0);
        left.group_bus_id = find_track_group_id(state, 1);
        let mut right = TrackLevelStats::new_nominal(2, "主母线 R", ref_dbfs, ref_dbfs + 6.0);
        right.group_bus_id = find_track_group_id(state, 2);
        return vec![left, right];
    }

    let mut stats = Vec::with_capacity(project.tracks.len());
    for (idx, track) in project.tracks.values().enumerate() {
        let track_num = u32::try_from(idx.saturating_add(1)).unwrap_or(u32::MAX);
        let mut item =
            TrackLevelStats::new_nominal(track_num, track.name.as_str(), ref_dbfs, ref_dbfs + 6.0);
        item.group_bus_id = find_track_group_id(state, track_num);
        if let Some(group_idx) = item.group_bus_id.map(usize::from)
            && let Some(group) = state.groups.get(group_idx)
        {
            item.drive_offset_db = f64::from(group.drive_trim_db);
        }
        stats.push(item);
    }
    stats
}

#[must_use]
pub fn plan_tape_console_calibration(
    project: &Project,
    state: &TapeConsoleStudioState,
    track_levels: Option<&[TrackLevelStats]>,
    vu_reference: VuReferenceLevel,
    sample_rate_hz: u32,
) -> AnalogCalibrationPlan {
    let profile = build_calibration_profile_from_state(state, vu_reference, sample_rate_hz);
    let slots = derive_track_slots_from_project(project, state);
    let planner = AnalogCalibrationPlanner::new();
    match track_levels {
        Some(levels) if !levels.is_empty() => planner.build_plan(&profile, levels, &slots),
        _ => {
            let defaults = derive_default_track_levels(project, state, vu_reference);
            planner.build_plan(&profile, &defaults, &slots)
        }
    }
}

pub fn apply_calibration_gain_staging(
    state: &mut TapeConsoleStudioState,
    plan: &AnalogCalibrationPlan,
) {
    let bus_trim = plan.gain_staging.recommended_bus_trim_db as f32;
    if bus_trim.is_finite() {
        state.output_trim_db = bus_trim;
    }
    state.sanitize_in_place();
}

#[must_use]
pub fn capture_studio_calibration_snapshot(
    label: &str,
    plan: &AnalogCalibrationPlan,
) -> CalibrationSnapshot {
    build_calibration_snapshot(label, plan)
}

#[must_use]
pub fn compare_studio_calibration_snapshots(
    baseline: &CalibrationSnapshot,
    candidate: &CalibrationSnapshot,
) -> CalibrationSnapshotDiff {
    diff_snapshots(baseline, candidate)
}

pub fn save_and_verify_tape_console_project(
    project: &mut Project,
    state: &TapeConsoleStudioState,
) -> Result<u64, TapeConsoleModelError> {
    let clean = state.sanitized();
    save_tape_console_to_project(project, &clean)?;
    let reloaded = load_tape_console_from_project(project)?
        .ok_or(TapeConsoleModelError::MissingSchemaVersion)?;
    let expected = clean.compute_deterministic_digest();
    let actual = reloaded.compute_deterministic_digest();
    if expected != actual {
        return Err(TapeConsoleModelError::Serialization {
            message: format!("digest mismatch after roundtrip: {expected:#x} != {actual:#x}"),
        });
    }
    Ok(actual)
}

pub fn load_or_default_tape_console_project(
    project: &Project,
) -> Result<TapeConsoleStudioState, TapeConsoleModelError> {
    Ok(load_tape_console_from_project(project)?.unwrap_or_default())
}
