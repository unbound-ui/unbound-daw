use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ROOM_RETROFIT_SCHEMA_KEY: &str = "room_acoustic_retrofit_model_v1";
pub const ROOM_RETROFIT_SCHEMA_VERSION: u32 = 1;
pub const RETROFIT_OCTAVE_COUNT: usize = 6;
pub const RETROFIT_OCTAVE_FREQS_HZ: [f64; RETROFIT_OCTAVE_COUNT] =
    [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AcousticStandardTemplate {
    Iso3382SymphonyHall,
    GbT50356Theater,
    AnsiS1260Classroom,
    Bb93SchoolHall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReverberationFormula {
    Sabine,
    Eyring,
    ArauPuchades,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RetrofitComplianceGrade {
    Pass,
    Marginal,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticMaterialSpec {
    pub material_id: String,
    pub display_name_zh: String,
    pub alpha_6band: [f64; RETROFIT_OCTAVE_COUNT],
    pub unit_cost_cny_per_m2: f64,
    pub surface_density_kg_m2: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceTreatmentPatch {
    pub patch_id: u32,
    pub surface_label_zh: String,
    pub material_id: String,
    pub area_m2: f64,
    pub replaced_alpha_6band: [f64; RETROFIT_OCTAVE_COUNT],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StandardTargetEnvelope {
    pub template: AcousticStandardTemplate,
    pub rt60_min_s: [f64; RETROFIT_OCTAVE_COUNT],
    pub rt60_max_s: [f64; RETROFIT_OCTAVE_COUNT],
    pub min_sti: f64,
    pub c80_min_db: f64,
    pub c80_max_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetrofitSimulationReport {
    pub formula: ReverberationFormula,
    pub baseline_rt60_s: [f64; RETROFIT_OCTAVE_COUNT],
    pub projected_rt60_s: [f64; RETROFIT_OCTAVE_COUNT],
    pub projected_sti: f64,
    pub total_added_area_m2: f64,
    pub total_budget_cny: f64,
    pub band_grades: [RetrofitComplianceGrade; RETROFIT_OCTAVE_COUNT],
    pub overall_grade: RetrofitComplianceGrade,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomAcousticRetrofitModel {
    pub schema_version: u32,
    pub project_label: String,
    pub volume_m3: f64,
    pub total_surface_area_m2: f64,
    pub baseline_alpha_mean: [f64; RETROFIT_OCTAVE_COUNT],
    pub baseline_sti: f64,
    pub template: AcousticStandardTemplate,
    pub formula: ReverberationFormula,
    pub catalog: BTreeMap<String, AcousticMaterialSpec>,
    pub patches: BTreeMap<u32, SurfaceTreatmentPatch>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetrofitError {
    InvalidRoomParameters(String),
    InvalidAbsorptionValue(String),
    MaterialNotFound(String),
    PatchAreaExceedsSurface { requested_m2: u64, surface_m2: u64 },
    ChecksumMismatch { expected: u64, actual: u64 },
    CodecFailed(String),
}

impl std::fmt::Display for RetrofitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRoomParameters(msg) => write!(f, "改造房间基础参数无效：{}", msg),
            Self::InvalidAbsorptionValue(msg) => write!(f, "材料吸声系数越界或非有限：{}", msg),
            Self::MaterialNotFound(id) => write!(f, "材料库中未找到编号为 {} 的声学材料", id),
            Self::PatchAreaExceedsSurface {
                requested_m2,
                surface_m2,
            } => write!(
                f,
                "改造铺设总面积 {} 平方米超过厅堂总表面积 {} 平方米",
                requested_m2, surface_m2
            ),
            Self::ChecksumMismatch { expected, actual } => write!(
                f,
                "声学改造模型校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                expected, actual
            ),
            Self::CodecFailed(msg) => write!(f, "声学改造模型编解码失败：{}", msg),
        }
    }
}

impl std::error::Error for RetrofitError {}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[derive(Serialize)]
struct ChecksumPayload<'a> {
    schema_version: u32,
    project_label: &'a str,
    volume_m3: f64,
    total_surface_area_m2: f64,
    baseline_alpha_mean: &'a [f64; RETROFIT_OCTAVE_COUNT],
    baseline_sti: f64,
    template: AcousticStandardTemplate,
    formula: ReverberationFormula,
    catalog: &'a BTreeMap<String, AcousticMaterialSpec>,
    patches: &'a BTreeMap<u32, SurfaceTreatmentPatch>,
}

impl RoomAcousticRetrofitModel {
    pub fn compute_digest(&self) -> Result<u64, RetrofitError> {
        let payload = ChecksumPayload {
            schema_version: self.schema_version,
            project_label: &self.project_label,
            volume_m3: self.volume_m3,
            total_surface_area_m2: self.total_surface_area_m2,
            baseline_alpha_mean: &self.baseline_alpha_mean,
            baseline_sti: self.baseline_sti,
            template: self.template,
            formula: self.formula,
            catalog: &self.catalog,
            patches: &self.patches,
        };
        let raw = serde_json::to_vec(&payload)
            .map_err(|err| RetrofitError::CodecFailed(err.to_string()))?;
        Ok(fnv1a_64(&raw))
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, RetrofitError> {
        let digest = self.compute_digest()?;
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), RetrofitError> {
        let actual = self.compute_digest()?;
        if actual != self.checksum_fnv1a_64 {
            return Err(RetrofitError::ChecksumMismatch {
                expected: self.checksum_fnv1a_64,
                actual,
            });
        }
        Ok(())
    }

    pub fn register_material(&mut self, spec: AcousticMaterialSpec) -> Result<(), RetrofitError> {
        if spec.material_id.trim().is_empty() {
            return Err(RetrofitError::InvalidRoomParameters(
                "声学材料编号不能为空".to_string(),
            ));
        }
        if spec.display_name_zh.trim().is_empty() {
            return Err(RetrofitError::InvalidRoomParameters(
                "声学材料中文名称不能为空".to_string(),
            ));
        }
        if !spec.unit_cost_cny_per_m2.is_finite() || spec.unit_cost_cny_per_m2 < 0.0 {
            return Err(RetrofitError::InvalidRoomParameters(
                "材料单价必须为非负有限数".to_string(),
            ));
        }
        if !spec.surface_density_kg_m2.is_finite() || spec.surface_density_kg_m2 < 0.0 {
            return Err(RetrofitError::InvalidRoomParameters(
                "材料面密度必须为非负有限数".to_string(),
            ));
        }
        for alpha in spec.alpha_6band {
            if !alpha.is_finite() || !(0.0..=0.999).contains(&alpha) {
                return Err(RetrofitError::InvalidAbsorptionValue(
                    "材料倍频程吸声系数必须位于闭区间零至零点九九九".to_string(),
                ));
            }
        }
        self.catalog.insert(spec.material_id.clone(), spec);
        let _ = self.recompute_checksum()?;
        Ok(())
    }

    pub fn upsert_patch(&mut self, patch: SurfaceTreatmentPatch) -> Result<(), RetrofitError> {
        if !self.catalog.contains_key(&patch.material_id) {
            return Err(RetrofitError::MaterialNotFound(patch.material_id));
        }
        if !patch.area_m2.is_finite() || patch.area_m2 <= 0.0 {
            return Err(RetrofitError::InvalidRoomParameters(
                "改造铺设面积必须为正有限数".to_string(),
            ));
        }
        for alpha in patch.replaced_alpha_6band {
            if !alpha.is_finite() || !(0.0..=0.999).contains(&alpha) {
                return Err(RetrofitError::InvalidAbsorptionValue(
                    "被替换基底吸声系数必须位于闭区间零至零点九九九".to_string(),
                ));
            }
        }
        self.patches.insert(patch.patch_id, patch);
        let _ = self.recompute_checksum()?;
        Ok(())
    }

    pub fn export_extra_field_json(&self) -> Result<String, RetrofitError> {
        serde_json::to_string(self).map_err(|err| RetrofitError::CodecFailed(err.to_string()))
    }

    pub fn import_extra_field_json(payload: &str) -> Result<Self, RetrofitError> {
        let parsed: Self = serde_json::from_str(payload)
            .map_err(|err| RetrofitError::CodecFailed(err.to_string()))?;
        if parsed.schema_version != ROOM_RETROFIT_SCHEMA_VERSION {
            return Err(RetrofitError::CodecFailed(format!(
                "不支持的声学改造模型版本：{}",
                parsed.schema_version
            )));
        }
        parsed.verify_checksum()?;
        Ok(parsed)
    }
}
