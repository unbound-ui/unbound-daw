use super::types::{RetrofitError, ReverberationFormula};

pub fn predict_rt60_seconds(
    volume_m3: f64,
    surface_area_m2: f64,
    mean_alpha: f64,
    formula: ReverberationFormula,
) -> Result<f64, RetrofitError> {
    if !volume_m3.is_finite()
        || volume_m3 <= 0.0
        || !surface_area_m2.is_finite()
        || surface_area_m2 <= 0.0
    {
        return Err(RetrofitError::InvalidRoomParameters(
            "体积与表面积必须为正有限数".to_string(),
        ));
    }
    if !mean_alpha.is_finite() || mean_alpha <= 0.0 || mean_alpha >= 0.999 {
        return Err(RetrofitError::InvalidAbsorptionValue(
            "平均吸声系数必须位于开区间零至零点九九九".to_string(),
        ));
    }
    let rt60 = match formula {
        ReverberationFormula::Sabine => 0.161 * volume_m3 / (surface_area_m2 * mean_alpha),
        ReverberationFormula::Eyring | ReverberationFormula::ArauPuchades => {
            0.161 * volume_m3 / (-surface_area_m2 * (1.0 - mean_alpha).ln())
        }
    };
    Ok(rt60)
}

pub fn predict_arau_puchades_rt60_seconds(
    volume_m3: f64,
    axis_areas_m2: [f64; 3],
    axis_alphas: [f64; 3],
) -> Result<f64, RetrofitError> {
    if !volume_m3.is_finite() || volume_m3 <= 0.0 {
        return Err(RetrofitError::InvalidRoomParameters(
            "厅堂体积必须为正有限数".to_string(),
        ));
    }
    let mut total_area = 0.0;
    for area in axis_areas_m2 {
        if !area.is_finite() || area <= 0.0 {
            return Err(RetrofitError::InvalidRoomParameters(
                "三轴界面面积必须均为正有限数".to_string(),
            ));
        }
        total_area += area;
    }
    for alpha in axis_alphas {
        if !alpha.is_finite() || alpha <= 0.0 || alpha >= 0.999 {
            return Err(RetrofitError::InvalidAbsorptionValue(
                "三轴界面吸声系数必须位于开区间零至零点九九九".to_string(),
            ));
        }
    }
    let mut product = 1.0;
    for idx in 0..3 {
        let exponent = axis_areas_m2[idx] / total_area;
        let axis_rt60 = 0.161 * volume_m3 / (-total_area * (1.0 - axis_alphas[idx]).ln());
        product *= axis_rt60.powf(exponent);
    }
    Ok(product)
}
