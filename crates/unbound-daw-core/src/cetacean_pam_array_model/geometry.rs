use super::types::{CetaceanPamModelError, MitigationZoneGeometry, ZoneOccupancy};

pub fn classify_zone_occupancy(
    geometry: &MitigationZoneGeometry,
    target_x_meters: f64,
    target_y_meters: f64,
) -> Result<ZoneOccupancy, CetaceanPamModelError> {
    if !geometry.exclusion_radius_meters.is_finite()
        || !geometry.monitoring_radius_meters.is_finite()
        || geometry.exclusion_radius_meters <= 0.0
        || geometry.monitoring_radius_meters < geometry.exclusion_radius_meters
    {
        return Err(CetaceanPamModelError::InvalidZoneRadii);
    }
    let dx = target_x_meters - geometry.source_x_meters;
    let dy = target_y_meters - geometry.source_y_meters;
    let distance = (dx * dx + dy * dy).sqrt();
    if distance <= geometry.exclusion_radius_meters {
        Ok(ZoneOccupancy::InsideExclusion)
    } else if distance <= geometry.monitoring_radius_meters {
        Ok(ZoneOccupancy::InsideMonitoring)
    } else {
        Ok(ZoneOccupancy::OutsideMonitoring)
    }
}
