use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::acoustic::DetailedAcousticReport;
use unbound_daw_core::automix::{
    AutoMixMaskingFinding, AutoMixTarget, AutoMixTrackAdjustment, SpectralBandKind,
};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{GainDb, Pan, Project};
use unbound_daw_core::patch::{FiniteF64, ParamValue};
use unbound_daw_dsp::DspNodeRegistry;

use crate::automix::masking::role_priority;
use crate::automix::space::{AutoMixParam, AutoMixParamTarget};
use crate::error::McpError;

pub fn build_automix_commands(
    base: &Project,
    space: &[AutoMixParam],
    values: &[f64],
) -> Result<Vec<Command>, McpError> {
    let mut track_gains: BTreeMap<TrackId, GainDb> = BTreeMap::new();
    let mut track_pans: BTreeMap<TrackId, Pan> = BTreeMap::new();
    let mut commands = Vec::new();

    for (param, &value) in space.iter().zip(values.iter()) {
        if (value - param.initial).abs() <= 1e-6 {
            continue;
        }
        match &param.target {
            AutoMixParamTarget::TrackGain { track_id } => {
                track_gains.insert(*track_id, GainDb::new(value)?);
            }
            AutoMixParamTarget::TrackPan { track_id } => {
                track_pans.insert(*track_id, Pan::new(value)?);
            }
            AutoMixParamTarget::TrackEqParam {
                track_id,
                node_id,
                key,
            } => {
                commands.push(Command::SetPatchNodeParam {
                    track_id: *track_id,
                    node_id: *node_id,
                    key: key.clone(),
                    value: ParamValue::Float(FiniteF64::new(value)?),
                });
            }
            AutoMixParamTarget::TrackSendGain { track_id, send_id } => {
                if let Some(track) = base.tracks.get(track_id)
                    && let Some(send) = track.sends.get(send_id)
                {
                    let mut updated = send.clone();
                    updated.gain_db = GainDb::new(value)?;
                    commands.push(Command::UpsertTrackSend {
                        track_id: *track_id,
                        send: updated,
                    });
                }
            }
            AutoMixParamTarget::BusGain { bus_id } => {
                commands.push(Command::SetBusParams {
                    bus_id: *bus_id,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(value)?),
                    pan: None,
                    output_target: None,
                });
            }
            AutoMixParamTarget::BusFxParam {
                bus_id,
                node_id,
                key,
            } => {
                commands.push(Command::SetBusFxParam {
                    bus_id: *bus_id,
                    node_id: *node_id,
                    key: key.clone(),
                    value: ParamValue::Float(FiniteF64::new(value)?),
                });
            }
            AutoMixParamTarget::MasterFxParam { node_id, key } => {
                commands.push(Command::SetMasterFxParam {
                    node_id: *node_id,
                    key: key.clone(),
                    value: ParamValue::Float(FiniteF64::new(value)?),
                });
            }
        }
    }

    let mut track_mix_cmds = Vec::new();
    let mix_track_ids: BTreeSet<TrackId> = track_gains
        .keys()
        .chain(track_pans.keys())
        .copied()
        .collect();
    for track_id in mix_track_ids {
        track_mix_cmds.push(Command::SetTrackParams {
            track_id,
            name: None,
            mute: None,
            solo: None,
            gain_db: track_gains.get(&track_id).copied(),
            pan: track_pans.get(&track_id).copied(),
        });
    }
    track_mix_cmds.extend(commands);
    Ok(track_mix_cmds)
}

pub fn build_automix_adjustments(
    space: &[AutoMixParam],
    values: &[f64],
) -> Vec<AutoMixTrackAdjustment> {
    let mut adjustments = Vec::new();
    for (param, &value) in space.iter().zip(values.iter()) {
        if (value - param.initial).abs() <= 1e-6 {
            continue;
        }
        let (Ok(before), Ok(after)) = (FiniteF64::new(param.initial), FiniteF64::new(value)) else {
            continue;
        };
        let (track_id, bus_id, send_id, node_id, reason_code) = match &param.target {
            AutoMixParamTarget::TrackGain { track_id } => {
                (Some(*track_id), None, None, None, "loudness_balance")
            }
            AutoMixParamTarget::TrackPan { track_id } => {
                (Some(*track_id), None, None, None, "stereo_separation")
            }
            AutoMixParamTarget::TrackEqParam {
                track_id,
                node_id,
                key,
            } => {
                let reason = match key.as_str() {
                    "low_gain_db" => "masking_carve_bass",
                    "mid_gain_db" | "mid_freq_hz" => "masking_carve_low_mid",
                    "high_gain_db" => "masking_carve_high",
                    _ => "spectral_balance",
                };
                (Some(*track_id), None, None, Some(*node_id), reason)
            }
            AutoMixParamTarget::TrackSendGain { track_id, send_id } => {
                (Some(*track_id), None, Some(*send_id), None, "send_balance")
            }
            AutoMixParamTarget::BusGain { bus_id } => {
                (None, Some(*bus_id), None, None, "bus_loudness_balance")
            }
            AutoMixParamTarget::BusFxParam {
                bus_id, node_id, ..
            } => (
                None,
                Some(*bus_id),
                None,
                Some(*node_id),
                "bus_dynamics_control",
            ),
            AutoMixParamTarget::MasterFxParam { node_id, .. } => {
                (None, None, None, Some(*node_id), "true_peak_ceiling")
            }
        };
        adjustments.push(AutoMixTrackAdjustment {
            scope: param.scope,
            track_id,
            bus_id,
            send_id,
            node_id,
            param_key: param.param_key.clone(),
            before: ParamValue::Float(before),
            after: ParamValue::Float(after),
            reason_code: reason_code.to_string(),
        });
    }
    adjustments
}

pub fn build_heuristic_candidate_values(
    space: &[AutoMixParam],
    baseline_report: &DetailedAcousticReport,
    baseline_findings: &[AutoMixMaskingFinding],
    target: &AutoMixTarget,
) -> Vec<f64> {
    let mut values: Vec<f64> = space.iter().map(|p| p.initial).collect();

    let delta_lufs = if baseline_report.integrated_lufs.is_finite() {
        (target.target_integrated_lufs - baseline_report.integrated_lufs).clamp(-18.0, 6.0)
    } else {
        0.0
    };
    let peak_headroom = if baseline_report.true_peak_dbtp.is_finite() {
        target.max_true_peak_dbtp - baseline_report.true_peak_dbtp
    } else {
        0.0
    };
    let gain_shift = if peak_headroom < 0.0 {
        delta_lufs.min(peak_headroom - 0.5)
    } else {
        delta_lufs
    };

    let mut eq_carves: BTreeMap<(TrackId, &'static str), f64> = BTreeMap::new();
    for finding in baseline_findings.iter().take(4) {
        let role_a = target
            .track_roles
            .get(&finding.track_a)
            .copied()
            .unwrap_or_default();
        let role_b = target
            .track_roles
            .get(&finding.track_b)
            .copied()
            .unwrap_or_default();
        let carve_track = if role_priority(role_a) < role_priority(role_b) {
            finding.track_a
        } else {
            finding.track_b
        };
        let eq_key = match finding.band {
            SpectralBandKind::SubBass | SpectralBandKind::Bass => "low_gain_db",
            SpectralBandKind::LowMid | SpectralBandKind::HighMid => "mid_gain_db",
            SpectralBandKind::Presence | SpectralBandKind::Brilliance => "high_gain_db",
        };
        eq_carves.entry((carve_track, eq_key)).or_insert(-3.0);
    }

    for (idx, param) in space.iter().enumerate() {
        match &param.target {
            AutoMixParamTarget::TrackGain { .. } => {
                values[idx] = param.quantize(param.initial + gain_shift);
            }
            AutoMixParamTarget::TrackEqParam { track_id, key, .. } => {
                if let Some(&carve_db) = eq_carves.get(&(*track_id, key.as_str())) {
                    values[idx] = param.quantize(param.initial + carve_db);
                }
            }
            AutoMixParamTarget::MasterFxParam { key, .. }
                if key.as_str() == "threshold_db" && peak_headroom < 0.0 =>
            {
                values[idx] = param.quantize(target.max_true_peak_dbtp - 0.5);
            }
            _ => {}
        }
    }

    values
}

pub fn apply_automix_candidate(
    base: &Project,
    space: &[AutoMixParam],
    values: &[f64],
    registry: &DspNodeRegistry,
) -> Result<Project, McpError> {
    let mut candidate = base.clone();
    for (param, &value) in space.iter().zip(values.iter()) {
        match &param.target {
            AutoMixParamTarget::TrackGain { track_id } => {
                if let Some(track) = candidate.tracks.get_mut(track_id) {
                    track.gain_db = GainDb::new(value)?;
                }
            }
            AutoMixParamTarget::TrackPan { track_id } => {
                if let Some(track) = candidate.tracks.get_mut(track_id) {
                    track.pan = Pan::new(value)?;
                }
            }
            AutoMixParamTarget::TrackEqParam {
                track_id,
                node_id,
                key,
            } => {
                if let Some(track) = candidate.tracks.get_mut(track_id)
                    && let Some(node) = track.patch.nodes.get_mut(node_id)
                {
                    node.params
                        .insert(key.clone(), ParamValue::Float(FiniteF64::new(value)?));
                }
            }
            AutoMixParamTarget::TrackSendGain { track_id, send_id } => {
                if let Some(track) = candidate.tracks.get_mut(track_id)
                    && let Some(send) = track.sends.get_mut(send_id)
                {
                    send.gain_db = GainDb::new(value)?;
                }
            }
            AutoMixParamTarget::BusGain { bus_id } => {
                if let Some(bus) = candidate.buses.get_mut(bus_id) {
                    bus.gain_db = GainDb::new(value)?;
                }
            }
            AutoMixParamTarget::BusFxParam {
                bus_id,
                node_id,
                key,
            } => {
                if let Some(bus) = candidate.buses.get_mut(bus_id)
                    && let Some(node) = bus.fx_chain.nodes.get_mut(node_id)
                {
                    node.params
                        .insert(key.clone(), ParamValue::Float(FiniteF64::new(value)?));
                }
            }
            AutoMixParamTarget::MasterFxParam { node_id, key } => {
                if let Some(master_fx) = &mut candidate.master_fx
                    && let Some(node) = master_fx.nodes.get_mut(node_id)
                {
                    node.params
                        .insert(key.clone(), ParamValue::Float(FiniteF64::new(value)?));
                }
            }
        }
    }
    candidate.validate(registry)?;
    Ok(candidate)
}

pub fn generate_automix_probes(
    param: &AutoMixParam,
    current_unit: f64,
    step: f64,
) -> Vec<(f64, f64)> {
    let current_val = param.from_unit(current_unit);
    let mut probes = Vec::new();
    for candidate_u in [
        (current_unit + step).clamp(0.0, 1.0),
        (current_unit - step).clamp(0.0, 1.0),
    ] {
        let val = param.from_unit(candidate_u);
        if (val - current_val).abs() > 1e-6
            && !probes
                .iter()
                .any(|(_, existing): &(f64, f64)| (existing - val).abs() <= 1e-6)
        {
            probes.push((param.to_unit(val), val));
        }
    }
    probes
}
