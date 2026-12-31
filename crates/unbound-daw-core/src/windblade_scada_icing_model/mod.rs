mod ledger;

#[cfg(test)]
mod tests;

pub const WINDBLADE_SCADA_ICING_EXTRA_FIELD_KEY: &str = "windblade_scada_icing_model_v1";
pub const WINDBLADE_SCADA_SCHEMA_VERSION: u32 = 1;
pub const ICE_THROW_MODERATE_WIND_THRESHOLD_MS: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IcingSeverity {
    Clear,
    LightRime,
    ModerateGlaze,
    SevereShutdown,
}

impl IcingSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clear => "正常无结冰",
            Self::LightRime => "轻度雾凇",
            Self::ModerateGlaze => "中度雨凇",
            Self::SevereShutdown => "重度结冰停机",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErosionStage {
    Nominal,
    EarlyPitting,
    ModerateDelamination,
    CriticalRepair,
}

impl ErosionStage {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "前缘完好",
            Self::EarlyPitting => "早期点蚀",
            Self::ModerateDelamination => "中度分层",
            Self::CriticalRepair => "危急待修",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScadaIcingError {
    InvalidPowerReading,
    InvalidWindSpeed,
    InvalidAmbientTemp,
    IceThrowZoneViolation,
    ChecksumMismatch { expected: u64, actual: u64 },
}

impl ScadaIcingError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidPowerReading => "有功功率或基准功率曲线读数无效",
            Self::InvalidWindSpeed => "轮毂风速必须为有限非负值",
            Self::InvalidAmbientTemp => "环境温度超出气象传感器有效量程",
            Self::IceThrowZoneViolation => "处于高危冰抛窗口，禁止解除安全停机门控",
            Self::ChecksumMismatch { .. } => "结冰与侵蚀台账 FNV-1a 校验和校验失败",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScadaSample {
    pub timestamp_epoch_s: u64,
    pub wind_speed_ms: f64,
    pub rotor_rpm: f64,
    pub pitch_angle_deg: f64,
    pub active_power_kw: f64,
    pub reference_power_kw: f64,
    pub ambient_temp_c: f64,
    pub relative_humidity_pct: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IcingDiagnosisEntry {
    pub entry_id: u64,
    pub timestamp_epoch_s: u64,
    pub power_deficit_ratio: f64,
    pub acoustic_icing_index: f64,
    pub acoustic_erosion_index: f64,
    pub icing_severity: IcingSeverity,
    pub erosion_stage: ErosionStage,
    pub ice_throw_gate_locked: bool,
}

pub use ledger::WindbladeScadaLedger;

pub fn fnv1a_64_ledger(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn evaluate_icing_entry(
    entry_id: u64,
    sample: &ScadaSample,
    acoustic_icing_index: f64,
    acoustic_erosion_index: f64,
) -> Result<IcingDiagnosisEntry, ScadaIcingError> {
    if !sample.reference_power_kw.is_finite()
        || sample.reference_power_kw < 0.0
        || !sample.active_power_kw.is_finite()
    {
        return Err(ScadaIcingError::InvalidPowerReading);
    }
    if !sample.wind_speed_ms.is_finite() || sample.wind_speed_ms < 0.0 {
        return Err(ScadaIcingError::InvalidWindSpeed);
    }
    if !sample.ambient_temp_c.is_finite()
        || sample.ambient_temp_c < -60.0
        || sample.ambient_temp_c > 65.0
    {
        return Err(ScadaIcingError::InvalidAmbientTemp);
    }
    let deficit = if sample.reference_power_kw > 1.0 {
        ((sample.reference_power_kw - sample.active_power_kw) / sample.reference_power_kw)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    let icing_severity = if sample.ambient_temp_c <= 2.0
        && (deficit >= 0.35 || acoustic_icing_index >= 0.78)
    {
        IcingSeverity::SevereShutdown
    } else if sample.ambient_temp_c <= 2.5 && (deficit >= 0.18 || acoustic_icing_index >= 0.55) {
        IcingSeverity::ModerateGlaze
    } else if sample.ambient_temp_c <= 3.5 && (deficit >= 0.08 || acoustic_icing_index >= 0.35) {
        IcingSeverity::LightRime
    } else {
        IcingSeverity::Clear
    };
    let erosion_stage = if acoustic_erosion_index >= 0.75 {
        ErosionStage::CriticalRepair
    } else if acoustic_erosion_index >= 0.50 {
        ErosionStage::ModerateDelamination
    } else if acoustic_erosion_index >= 0.25 {
        ErosionStage::EarlyPitting
    } else {
        ErosionStage::Nominal
    };
    let ice_throw_gate_locked = matches!(icing_severity, IcingSeverity::SevereShutdown)
        || (matches!(icing_severity, IcingSeverity::ModerateGlaze)
            && sample.wind_speed_ms >= ICE_THROW_MODERATE_WIND_THRESHOLD_MS);
    Ok(IcingDiagnosisEntry {
        entry_id,
        timestamp_epoch_s: sample.timestamp_epoch_s,
        power_deficit_ratio: deficit,
        acoustic_icing_index: acoustic_icing_index.clamp(0.0, 1.0),
        acoustic_erosion_index: acoustic_erosion_index.clamp(0.0, 1.0),
        icing_severity,
        erosion_stage,
        ice_throw_gate_locked,
    })
}
