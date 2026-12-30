use std::f64::consts::PI;

use super::types::{DiscFormat, DiscGeometrySpec, DiscSpeedRpm, VinylLayoutError};

pub(crate) fn rpm_value(speed: DiscSpeedRpm) -> f64 {
    match speed {
        DiscSpeedRpm::Rpm33OneThird => 100.0 / 3.0,
        DiscSpeedRpm::Rpm45 => 45.0,
    }
}

impl DiscGeometrySpec {
    pub fn preset(format: DiscFormat, speed: DiscSpeedRpm) -> Self {
        match (format, speed) {
            (DiscFormat::Inch12, DiscSpeedRpm::Rpm33OneThird) => Self {
                format,
                speed,
                outer_groove_radius_mm: 146.05,
                inner_groove_radius_mm: 60.325,
                lead_in_margin_mm: 3.0,
                lead_out_margin_mm: 2.5,
                min_land_um: 25.0,
                nominal_groove_width_um: 50.0,
            },
            (DiscFormat::Inch12, DiscSpeedRpm::Rpm45) => Self {
                format,
                speed,
                outer_groove_radius_mm: 146.05,
                inner_groove_radius_mm: 60.325,
                lead_in_margin_mm: 3.0,
                lead_out_margin_mm: 2.5,
                min_land_um: 28.0,
                nominal_groove_width_um: 55.0,
            },
            (DiscFormat::Inch10, DiscSpeedRpm::Rpm33OneThird) => Self {
                format,
                speed,
                outer_groove_radius_mm: 120.65,
                inner_groove_radius_mm: 57.15,
                lead_in_margin_mm: 2.5,
                lead_out_margin_mm: 2.5,
                min_land_um: 25.0,
                nominal_groove_width_um: 50.0,
            },
            (DiscFormat::Inch10, DiscSpeedRpm::Rpm45) => Self {
                format,
                speed,
                outer_groove_radius_mm: 120.65,
                inner_groove_radius_mm: 57.15,
                lead_in_margin_mm: 2.5,
                lead_out_margin_mm: 2.5,
                min_land_um: 28.0,
                nominal_groove_width_um: 55.0,
            },
            (DiscFormat::Inch7, DiscSpeedRpm::Rpm33OneThird) => Self {
                format,
                speed,
                outer_groove_radius_mm: 83.82,
                inner_groove_radius_mm: 53.975,
                lead_in_margin_mm: 2.0,
                lead_out_margin_mm: 2.0,
                min_land_um: 25.0,
                nominal_groove_width_um: 50.0,
            },
            (DiscFormat::Inch7, DiscSpeedRpm::Rpm45) => Self {
                format,
                speed,
                outer_groove_radius_mm: 83.82,
                inner_groove_radius_mm: 53.975,
                lead_in_margin_mm: 2.0,
                lead_out_margin_mm: 2.0,
                min_land_um: 26.0,
                nominal_groove_width_um: 52.0,
            },
        }
    }

    pub fn validate(&self) -> Result<(), VinylLayoutError> {
        if !self.outer_groove_radius_mm.is_finite()
            || !self.inner_groove_radius_mm.is_finite()
            || !self.lead_in_margin_mm.is_finite()
            || !self.lead_out_margin_mm.is_finite()
            || !self.min_land_um.is_finite()
            || !self.nominal_groove_width_um.is_finite()
        {
            return Err(VinylLayoutError::InvalidGeometry("盘面几何参数必须为有限数值"));
        }
        if self.outer_groove_radius_mm <= 0.0 || self.inner_groove_radius_mm <= 0.0 {
            return Err(VinylLayoutError::InvalidGeometry("内外圈沟槽半径必须大于零"));
        }
        if self.outer_groove_radius_mm <= self.inner_groove_radius_mm {
            return Err(VinylLayoutError::InvalidGeometry("外圈半径必须大于内圈半径"));
        }
        if self.lead_in_margin_mm < 0.0 || self.lead_out_margin_mm < 0.0 {
            return Err(VinylLayoutError::InvalidGeometry("引导槽与退刀槽余量不能为负"));
        }
        if self.usable_radial_span_mm() <= 0.0 {
            return Err(VinylLayoutError::InvalidGeometry("有效刻录径向跨度必须大于零"));
        }
        if self.min_land_um <= 0.0 || self.nominal_groove_width_um <= 0.0 {
            return Err(VinylLayoutError::InvalidGeometry("最小槽壁间距与标称槽宽必须大于零"));
        }
        Ok(())
    }

    pub fn usable_radial_span_mm(&self) -> f64 {
        let usable_outer = self.outer_groove_radius_mm - self.lead_in_margin_mm;
        let usable_inner = self.inner_groove_radius_mm + self.lead_out_margin_mm;
        (usable_outer - usable_inner).max(0.0)
    }

    pub fn angular_velocity_rad_per_sec(&self) -> f64 {
        2.0 * PI * rpm_value(self.speed) / 60.0
    }

    pub fn recommended_max_duration_sec(&self) -> f64 {
        match (self.format, self.speed) {
            (DiscFormat::Inch12, DiscSpeedRpm::Rpm33OneThird) => 1320.0,
            (DiscFormat::Inch12, DiscSpeedRpm::Rpm45) => 960.0,
            (DiscFormat::Inch10, DiscSpeedRpm::Rpm33OneThird) => 900.0,
            (DiscFormat::Inch10, DiscSpeedRpm::Rpm45) => 660.0,
            (DiscFormat::Inch7, DiscSpeedRpm::Rpm33OneThird) => 420.0,
            (DiscFormat::Inch7, DiscSpeedRpm::Rpm45) => 300.0,
        }
    }
}
