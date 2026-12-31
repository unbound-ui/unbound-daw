use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const WELD_FLAW_ACCEPTANCE_EXTRA_KEY: &str = "weld_flaw_acceptance_model_v1";
pub const WELD_FLAW_SCHEMA_VERSION: u32 = 1;
pub const MAX_DAC_CURVE_POINTS: usize = 16;
pub const MAX_FLAW_INDICATIONS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AcceptanceCodeStandard {
    Iso19285Level2,
    Iso19285Level3,
    AsmeSecVArt4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FlawIndicationKind {
    PlanarCrack,
    LackOfFusion,
    IncompletePenetration,
    SlagInclusion,
    PorosityCluster,
    GeometricEcho,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AcceptanceVerdict {
    Acceptable,
    RecordableOnly,
    RejectedRepairRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InspectorReviewStatus {
    PendingReview,
    ConfirmedAccept,
    ConfirmedReject,
    ReinspectRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DacReferencePoint {
    pub sound_path_mm: f64,
    pub reference_amplitude_percent: f64,
    pub tcg_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeldFlawIndication {
    pub indication_id: u64,
    pub weld_seam_id: String,
    pub scan_position_mm: f64,
    pub sound_path_mm: f64,
    pub depth_mm: f64,
    pub length_mm: f64,
    pub measured_amplitude_percent: f64,
    pub beam_angle_deg: f64,
    pub kind: FlawIndicationKind,
    pub review_status: InspectorReviewStatus,
    pub inspector_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlawEvaluationOutcome {
    pub indication_id: u64,
    pub dac_reference_percent: f64,
    pub relative_db_to_dac: f64,
    pub max_allowable_length_mm: f64,
    pub verdict: AcceptanceVerdict,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeldFlawAcceptanceModel {
    pub schema_version: u32,
    pub work_order_code: String,
    pub standard: AcceptanceCodeStandard,
    pub weld_thickness_mm: f64,
    pub dac_curve: Vec<DacReferencePoint>,
    pub indications: BTreeMap<u64, WeldFlawIndication>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WeldAcceptanceError {
    #[error("距离波幅曲线参考点数量非法或声程未严格单调递增")]
    InvalidDacCurve,
    #[error("焊缝壁厚或缺陷几何尺寸必须为正有限数值")]
    InvalidWeldMetric,
    #[error("缺陷记录数量超出上限（最多 256 条）")]
    IndicationCapacityExceeded,
    #[error("未找到指定编号的焊缝缺陷记录：{0}")]
    IndicationNotFound(u64),
    #[error("验收台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("验收台账编解码失败：{0}")]
    CodecFailed(String),
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl WeldFlawAcceptanceModel {
    pub fn validate(&self) -> Result<(), WeldAcceptanceError> {
        if !self.weld_thickness_mm.is_finite() || self.weld_thickness_mm <= 0.0 {
            return Err(WeldAcceptanceError::InvalidWeldMetric);
        }
        crate::weld_flaw_acceptance_model::dac_eval::validate_dac_curve(&self.dac_curve)?;
        if self.indications.len() > MAX_FLAW_INDICATIONS {
            return Err(WeldAcceptanceError::IndicationCapacityExceeded);
        }
        for indication in self.indications.values() {
            validate_indication_metrics(indication)?;
        }
        Ok(())
    }

    pub fn insert_indication(
        &mut self,
        indication: WeldFlawIndication,
    ) -> Result<(), WeldAcceptanceError> {
        validate_indication_metrics(&indication)?;
        if !self.indications.contains_key(&indication.indication_id)
            && self.indications.len() >= MAX_FLAW_INDICATIONS
        {
            return Err(WeldAcceptanceError::IndicationCapacityExceeded);
        }
        self.indications
            .insert(indication.indication_id, indication);
        Ok(())
    }

    pub fn get_indication(
        &self,
        indication_id: u64,
    ) -> Result<&WeldFlawIndication, WeldAcceptanceError> {
        self.indications
            .get(&indication_id)
            .ok_or(WeldAcceptanceError::IndicationNotFound(indication_id))
    }

    pub fn update_review_status(
        &mut self,
        indication_id: u64,
        review_status: InspectorReviewStatus,
        inspector_note_zh: String,
    ) -> Result<(), WeldAcceptanceError> {
        let entry = self
            .indications
            .get_mut(&indication_id)
            .ok_or(WeldAcceptanceError::IndicationNotFound(indication_id))?;
        entry.review_status = review_status;
        entry.inspector_note_zh = inspector_note_zh;
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, WeldAcceptanceError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| WeldAcceptanceError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), WeldAcceptanceError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(WeldAcceptanceError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, WeldAcceptanceError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| WeldAcceptanceError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, WeldAcceptanceError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| WeldAcceptanceError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}

pub(crate) fn validate_indication_metrics(
    indication: &WeldFlawIndication,
) -> Result<(), WeldAcceptanceError> {
    if !indication.scan_position_mm.is_finite()
        || indication.scan_position_mm < 0.0
        || !indication.sound_path_mm.is_finite()
        || indication.sound_path_mm <= 0.0
        || !indication.depth_mm.is_finite()
        || indication.depth_mm < 0.0
        || !indication.length_mm.is_finite()
        || indication.length_mm <= 0.0
        || !indication.measured_amplitude_percent.is_finite()
        || indication.measured_amplitude_percent <= 0.0
        || !indication.beam_angle_deg.is_finite()
        || !(0.0..90.0).contains(&indication.beam_angle_deg)
    {
        return Err(WeldAcceptanceError::InvalidWeldMetric);
    }
    Ok(())
}
