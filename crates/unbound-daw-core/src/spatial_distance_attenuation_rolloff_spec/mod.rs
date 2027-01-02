use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RolloffModel {
    InverseDistance,
    LinearDistance,
    ExponentialDistance,
}

impl RolloffModel {
    pub fn label(&self) -> &'static str {
        match self {
            Self::InverseDistance => "逆距离滚降",
            Self::LinearDistance => "线性滚降",
            Self::ExponentialDistance => "指数滚降",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AirAbsorptionSpec {
    pub coeff_db_per_meter_low: f64,
    pub coeff_db_per_meter_mid: f64,
    pub coeff_db_per_meter_high: f64,
    pub humidity_percent: f64,
    pub temperature_celsius: f64,
}

impl Default for AirAbsorptionSpec {
    fn default() -> Self {
        Self {
            coeff_db_per_meter_low: 0.002,
            coeff_db_per_meter_mid: 0.01,
            coeff_db_per_meter_high: 0.08,
            humidity_percent: 50.0,
            temperature_celsius: 20.0,
        }
    }
}

impl AirAbsorptionSpec {
    pub fn validate(&self) -> Result<(), String> {
        let coeffs = [
            ("低频", self.coeff_db_per_meter_low),
            ("中频", self.coeff_db_per_meter_mid),
            ("高频", self.coeff_db_per_meter_high),
        ];
        for (name, value) in coeffs {
            if !value.is_finite() {
                return Err(format!("空气{name}吸收系数必须为有限数值"));
            }
            if value < 0.0 {
                return Err(format!("空气{name}吸收系数不能为负数"));
            }
            if value > 2.0 {
                return Err(format!("空气{name}吸收系数超出上限 2.0 dB/m"));
            }
        }
        if self.coeff_db_per_meter_mid < self.coeff_db_per_meter_low {
            return Err(String::from("空气中频吸收系数不能低于低频吸收系数"));
        }
        if self.coeff_db_per_meter_high < self.coeff_db_per_meter_mid {
            return Err(String::from("空气高频吸收系数不能低于中频吸收系数"));
        }
        if !self.humidity_percent.is_finite()
            || self.humidity_percent < 0.0
            || self.humidity_percent > 100.0
        {
            return Err(String::from("相对湿度必须在 0.0 到 100.0 之间"));
        }
        if !self.temperature_celsius.is_finite()
            || self.temperature_celsius < -40.0
            || self.temperature_celsius > 60.0
        {
            return Err(String::from("环境温度必须在 -40.0 到 60.0 摄氏度之间"));
        }
        Ok(())
    }

    pub fn attenuation_db(&self, distance_m: f64) -> Result<(f64, f64, f64), String> {
        self.validate()?;
        if !distance_m.is_finite() || distance_m < 0.0 {
            return Err(String::from("计算空气吸收的距离必须为非负有限数值"));
        }
        Ok((
            self.coeff_db_per_meter_low * distance_m,
            self.coeff_db_per_meter_mid * distance_m,
            self.coeff_db_per_meter_high * distance_m,
        ))
    }

    pub fn gain_factors(&self, distance_m: f64) -> Result<(f64, f64, f64), String> {
        let (low_db, mid_db, high_db) = self.attenuation_db(distance_m)?;
        let low = 10.0_f64.powf(-low_db / 20.0).clamp(0.0, 1.0);
        let mid = 10.0_f64.powf(-mid_db / 20.0).clamp(0.0, 1.0);
        let high = 10.0_f64.powf(-high_db / 20.0).clamp(0.0, 1.0);
        Ok((low, mid, high))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistanceAttenuationSpec {
    pub model: RolloffModel,
    pub reference_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub clamp_at_ref_distance: bool,
    pub clamp_at_max_distance: bool,
    pub min_gain_floor: f64,
    pub air_absorption: AirAbsorptionSpec,
}

impl Default for DistanceAttenuationSpec {
    fn default() -> Self {
        Self {
            model: RolloffModel::InverseDistance,
            reference_distance_m: 1.0,
            max_distance_m: 100.0,
            rolloff_factor: 1.0,
            clamp_at_ref_distance: true,
            clamp_at_max_distance: true,
            min_gain_floor: 0.0,
            air_absorption: AirAbsorptionSpec::default(),
        }
    }
}

impl DistanceAttenuationSpec {
    pub fn validate(&self) -> Result<(), String> {
        if !self.reference_distance_m.is_finite() || self.reference_distance_m <= 0.0 {
            return Err(String::from("参考距离必须为大于零的有限数值"));
        }
        if !self.max_distance_m.is_finite() || self.max_distance_m <= self.reference_distance_m {
            return Err(String::from("最大距离必须为有限数值且大于参考距离"));
        }
        if !self.rolloff_factor.is_finite() || self.rolloff_factor < 0.0 {
            return Err(String::from("滚降系数必须为非负有限数值"));
        }
        if self.rolloff_factor > 10.0 {
            return Err(String::from("滚降系数超出上限 10.0"));
        }
        if self.model == RolloffModel::LinearDistance && self.rolloff_factor > 1.0 {
            return Err(String::from("线性滚降模型的滚降系数不能大于 1.0"));
        }
        if !self.min_gain_floor.is_finite()
            || self.min_gain_floor < 0.0
            || self.min_gain_floor > 1.0
        {
            return Err(String::from("最小增益下限必须在 0.0 到 1.0 之间"));
        }
        self.air_absorption.validate()
    }

    pub fn effective_distance(&self, raw_distance_m: f64) -> Result<f64, String> {
        self.validate()?;
        if !raw_distance_m.is_finite() || raw_distance_m < 0.0 {
            return Err(String::from("声源距离必须为非负有限数值"));
        }
        let mut d = raw_distance_m;
        if self.clamp_at_ref_distance && d < self.reference_distance_m {
            d = self.reference_distance_m;
        }
        if self.clamp_at_max_distance && d > self.max_distance_m {
            d = self.max_distance_m;
        }
        Ok(d)
    }

    pub fn evaluate_gain(&self, raw_distance_m: f64) -> Result<f64, String> {
        let d = self.effective_distance(raw_distance_m)?;
        let ref_d = self.reference_distance_m;
        let max_d = self.max_distance_m;
        let rolloff = self.rolloff_factor;

        let raw_gain = match self.model {
            RolloffModel::InverseDistance => {
                if d <= ref_d {
                    1.0
                } else {
                    let denom = ref_d + rolloff * (d - ref_d);
                    if denom <= 0.0 { 1.0 } else { ref_d / denom }
                }
            }
            RolloffModel::LinearDistance => {
                if d <= ref_d {
                    1.0
                } else {
                    let span = max_d - ref_d;
                    let ratio = ((d - ref_d) / span).clamp(0.0, 1.0);
                    1.0 - rolloff * ratio
                }
            }
            RolloffModel::ExponentialDistance => {
                if d <= ref_d {
                    1.0
                } else {
                    (d / ref_d).powf(-rolloff)
                }
            }
        };

        if !raw_gain.is_finite() {
            return Err(String::from("计算得到的距离衰减增益不是有限数值"));
        }

        Ok(raw_gain.clamp(self.min_gain_floor, 1.0))
    }

    pub fn evaluate_gain_db(&self, raw_distance_m: f64) -> Result<f64, String> {
        let gain = self.evaluate_gain(raw_distance_m)?;
        if gain <= 1.0e-6 {
            Ok(-120.0)
        } else {
            Ok(20.0 * gain.log10())
        }
    }

    pub fn evaluate_band_gains(&self, raw_distance_m: f64) -> Result<(f64, f64, f64), String> {
        let d = self.effective_distance(raw_distance_m)?;
        let dist_gain = self.evaluate_gain(raw_distance_m)?;
        let (air_low, air_mid, air_high) = self.air_absorption.gain_factors(d)?;
        Ok((
            (dist_gain * air_low).clamp(0.0, 1.0),
            (dist_gain * air_mid).clamp(0.0, 1.0),
            (dist_gain * air_high).clamp(0.0, 1.0),
        ))
    }
}

#[derive(Debug, Clone, Default)]
pub struct SpatialAttenuationRegistry {
    specs: BTreeMap<String, DistanceAttenuationSpec>,
    ids: BTreeSet<String>,
}

impl SpatialAttenuationRegistry {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
            ids: BTreeSet::new(),
        }
    }

    pub fn register(&mut self, id: String, spec: DistanceAttenuationSpec) -> Result<(), String> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(String::from("衰减配置标识不能为空"));
        }
        if self.ids.contains(trimmed) {
            return Err(format!("衰减配置标识已存在：{trimmed}"));
        }
        spec.validate()?;
        let key = trimmed.to_string();
        self.ids.insert(key.clone());
        self.specs.insert(key, spec);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&DistanceAttenuationSpec> {
        self.specs.get(id.trim())
    }

    pub fn remove(&mut self, id: &str) -> Option<DistanceAttenuationSpec> {
        let key = id.trim();
        self.ids.remove(key);
        self.specs.remove(key)
    }

    pub fn ids(&self) -> BTreeSet<String> {
        self.ids.clone()
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn evaluate_source_gain(&self, id: &str, raw_distance_m: f64) -> Result<f64, String> {
        let key = id.trim();
        let spec = self
            .specs
            .get(key)
            .ok_or_else(|| format!("未找到衰减配置标识：{key}"))?;
        spec.evaluate_gain(raw_distance_m)
    }

    pub fn evaluate_batch_gains(&self, id: &str, distances: &[f64]) -> Result<Vec<f64>, String> {
        let key = id.trim();
        let spec = self
            .specs
            .get(key)
            .ok_or_else(|| format!("未找到衰减配置标识：{key}"))?;
        let mut results = Vec::with_capacity(distances.len());
        for &d in distances {
            results.push(spec.evaluate_gain(d)?);
        }
        Ok(results)
    }

    pub fn summary_by_model(&self) -> BTreeMap<&'static str, usize> {
        let mut counts = BTreeMap::new();
        for spec in self.specs.values() {
            let entry = counts.entry(spec.model.label()).or_insert(0);
            *entry += 1;
        }
        counts
    }
}

#[cfg(test)]
mod tests;
