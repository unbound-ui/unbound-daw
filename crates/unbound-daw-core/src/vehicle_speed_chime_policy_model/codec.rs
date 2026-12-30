use super::types::{
    VEHICLE_POLICY_SCHEMA_VERSION, VehiclePolicyError, VehicleSpeedChimePolicyModel,
};

impl VehicleSpeedChimePolicyModel {
    pub fn to_extra_field_json(&self) -> Result<serde_json::Value, VehiclePolicyError> {
        self.validate()?;
        serde_json::to_value(self)
            .map_err(|err| VehiclePolicyError::SerializationFailed(err.to_string()))
    }

    pub fn from_extra_field_json(value: &serde_json::Value) -> Result<Self, VehiclePolicyError> {
        let model: Self = serde_json::from_value(value.clone())
            .map_err(|err| VehiclePolicyError::DeserializationFailed(err.to_string()))?;
        if model.schema_version != VEHICLE_POLICY_SCHEMA_VERSION {
            return Err(VehiclePolicyError::DeserializationFailed(format!(
                "不支持的策略版本号：{}（仅支持 {}）",
                model.schema_version, VEHICLE_POLICY_SCHEMA_VERSION
            )));
        }
        model.validate()?;
        Ok(model)
    }
}
