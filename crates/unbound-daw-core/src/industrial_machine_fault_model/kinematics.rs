use super::types::{
    BearingGeometrySpec, FaultFrequencySet, IndustrialMachineFaultModel, MAX_MACHINE_ASSETS,
    MachineAssetSpec, MachineFaultModelError,
};

pub fn compute_fault_frequencies(
    rated_rpm: f64,
    bearing: &BearingGeometrySpec,
    gear_tooth_count: Option<u32>,
) -> Result<FaultFrequencySet, MachineFaultModelError> {
    if !rated_rpm.is_finite() || rated_rpm <= 0.0 {
        return Err(MachineFaultModelError::InvalidRpm);
    }
    if bearing.rolling_element_count < 3
        || !bearing.ball_diameter_mm.is_finite()
        || !bearing.pitch_diameter_mm.is_finite()
        || !bearing.contact_angle_deg.is_finite()
        || bearing.ball_diameter_mm <= 0.0
        || bearing.pitch_diameter_mm <= bearing.ball_diameter_mm
        || !(0.0..=89.0).contains(&bearing.contact_angle_deg)
    {
        return Err(MachineFaultModelError::InvalidBearingGeometry(
            "滚珠数量至少为 3 且节圆直径必须大于滚珠直径".to_string(),
        ));
    }
    if matches!(gear_tooth_count, Some(0)) {
        return Err(MachineFaultModelError::InvalidBearingGeometry(
            "齿轮齿数必须大于 0".to_string(),
        ));
    }
    let shaft_hz = rated_rpm / 60.0;
    let cos_phi = bearing.contact_angle_deg.to_radians().cos();
    let ratio = (bearing.ball_diameter_mm / bearing.pitch_diameter_mm) * cos_phi;
    let z = f64::from(bearing.rolling_element_count);
    let bpfo_hz = 0.5 * z * shaft_hz * (1.0 - ratio);
    let bpfi_hz = 0.5 * z * shaft_hz * (1.0 + ratio);
    let bsf_hz = 0.5
        * (bearing.pitch_diameter_mm / bearing.ball_diameter_mm)
        * shaft_hz
        * (1.0 - ratio * ratio);
    let ftf_hz = 0.5 * shaft_hz * (1.0 - ratio);
    let gmf_hz = gear_tooth_count.map(|teeth| shaft_hz * f64::from(teeth));
    Ok(FaultFrequencySet {
        shaft_hz,
        bpfo_hz,
        bpfi_hz,
        bsf_hz,
        ftf_hz,
        gmf_hz,
    })
}

pub(crate) fn validate_asset(asset: &MachineAssetSpec) -> Result<(), MachineFaultModelError> {
    if asset.asset_id.trim().is_empty() || asset.display_name.trim().is_empty() {
        return Err(MachineFaultModelError::EmptyIdentifier);
    }
    if !asset.harmonic_tolerance_pct.is_finite()
        || !(0.1..=15.0).contains(&asset.harmonic_tolerance_pct)
    {
        return Err(MachineFaultModelError::InvalidTolerancePercent);
    }
    compute_fault_frequencies(asset.rated_rpm, &asset.bearing, asset.gear_tooth_count)?;
    Ok(())
}

impl IndustrialMachineFaultModel {
    pub fn validate(&self) -> Result<(), MachineFaultModelError> {
        if self.assets.len() > MAX_MACHINE_ASSETS {
            return Err(MachineFaultModelError::AssetCapacityExceeded);
        }
        for (key, asset) in &self.assets {
            if key.trim().is_empty() {
                return Err(MachineFaultModelError::EmptyIdentifier);
            }
            validate_asset(asset)?;
        }
        Ok(())
    }
}
