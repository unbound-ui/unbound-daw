use serde::{Deserialize, Serialize};

use crate::bus::Command;
use crate::id::{PatchNodeId, TrackId};
use crate::model::{GainDb, Pan};
use crate::patch::{FiniteF64, ParamKey, ParamValue};

use super::types::{MixDiagnosticCategory, MixDoctorError, MixSeverity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MixParameterKind {
    TrackGainDb,
    TrackPan,
    EqBandFreqHz,
    EqBandGainDb,
    EqBandQ,
    StereoWidthLow,
    CompressorThresholdDb,
    CompressorRatio,
    LimiterCeilingDbtp,
    DeHarshGainDb,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixParameterTarget {
    pub track_id: Option<TrackId>,
    pub node_id: Option<PatchNodeId>,
    pub parameter_kind: MixParameterKind,
    pub param_key: String,
    pub current_value: f64,
    pub target_value: f64,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum MixPatchOp {
    SetTrackGainDb {
        track_id: TrackId,
        value_db: f64,
    },
    SetTrackPan {
        track_id: TrackId,
        value: f64,
    },
    SetNodeFloatParam {
        track_id: TrackId,
        node_id: PatchNodeId,
        param_key: String,
        value: f64,
    },
    SetMasterParam {
        param_key: String,
        value: f64,
    },
}

impl MixPatchOp {
    pub fn to_command(&self) -> Result<Option<Command>, MixDoctorError> {
        match self {
            Self::SetTrackGainDb { track_id, value_db } => {
                let gain_db = GainDb::new(*value_db).map_err(|err| {
                    MixDoctorError::InvalidPatchParameter {
                        field: "gain_db",
                        reason: err.to_string(),
                    }
                })?;
                Ok(Some(Command::SetTrackParams {
                    track_id: *track_id,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(gain_db),
                    pan: None,
                }))
            }
            Self::SetTrackPan { track_id, value } => {
                let pan =
                    Pan::new(*value).map_err(|err| MixDoctorError::InvalidPatchParameter {
                        field: "pan",
                        reason: err.to_string(),
                    })?;
                Ok(Some(Command::SetTrackParams {
                    track_id: *track_id,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: None,
                    pan: Some(pan),
                }))
            }
            Self::SetNodeFloatParam {
                track_id,
                node_id,
                param_key,
                value,
            } => {
                let key = ParamKey::new(param_key.clone()).map_err(|err| {
                    MixDoctorError::InvalidPatchParameter {
                        field: "param_key",
                        reason: err.to_string(),
                    }
                })?;
                let finite = FiniteF64::new(*value).map_err(|err| {
                    MixDoctorError::InvalidPatchParameter {
                        field: "value",
                        reason: err.to_string(),
                    }
                })?;
                Ok(Some(Command::SetPatchNodeParam {
                    track_id: *track_id,
                    node_id: *node_id,
                    key,
                    value: ParamValue::Float(finite),
                }))
            }
            Self::SetMasterParam { value, .. } => {
                if !value.is_finite() {
                    return Err(MixDoctorError::NonFiniteMetric {
                        field: "master_param.value",
                        value: *value,
                    });
                }
                Ok(None)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReversibleMixPatch {
    pub patch_id: String,
    pub forward_ops: Vec<MixPatchOp>,
    pub reverse_ops: Vec<MixPatchOp>,
}

impl ReversibleMixPatch {
    pub fn new(
        patch_id: impl Into<String>,
        forward_ops: Vec<MixPatchOp>,
        reverse_ops: Vec<MixPatchOp>,
    ) -> Result<Self, MixDoctorError> {
        let patch_id = patch_id.into();
        if forward_ops.len() != reverse_ops.len() || forward_ops.is_empty() {
            return Err(MixDoctorError::NonReversiblePatch { patch_id });
        }
        Ok(Self {
            patch_id,
            forward_ops,
            reverse_ops,
        })
    }

    pub fn is_reversible(&self) -> bool {
        !self.forward_ops.is_empty() && self.forward_ops.len() == self.reverse_ops.len()
    }

    pub fn invert(&self) -> Self {
        let mut inverted_forward = self.reverse_ops.clone();
        inverted_forward.reverse();
        let mut inverted_reverse = self.forward_ops.clone();
        inverted_reverse.reverse();
        Self {
            patch_id: self.patch_id.clone(),
            forward_ops: inverted_forward,
            reverse_ops: inverted_reverse,
        }
    }

    pub fn to_forward_commands(&self) -> Result<Vec<Command>, MixDoctorError> {
        let mut out = Vec::with_capacity(self.forward_ops.len());
        for op in &self.forward_ops {
            if let Some(cmd) = op.to_command()? {
                out.push(cmd);
            }
        }
        Ok(out)
    }

    pub fn to_reverse_commands(&self) -> Result<Vec<Command>, MixDoctorError> {
        let mut out = Vec::with_capacity(self.reverse_ops.len());
        for op in self.reverse_ops.iter().rev() {
            if let Some(cmd) = op.to_command()? {
                out.push(cmd);
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixFixSuggestion {
    pub suggestion_id: String,
    pub category: MixDiagnosticCategory,
    pub severity: MixSeverity,
    pub priority_score: f64,
    pub affected_tracks: Vec<TrackId>,
    pub title: String,
    pub rationale: String,
    pub parameter_targets: Vec<MixParameterTarget>,
    pub patch: ReversibleMixPatch,
    pub expected_improvement: String,
}
