use crate::artnet_sacn_patch_model::types::{
    ARTNET_SACN_SCHEMA_VERSION, LightingPatchError, LightingPatchTable,
};

impl LightingPatchTable {
    pub fn to_deterministic_json(&self) -> String {
        match serde_json::to_string(self) {
            Ok(encoded) => encoded,
            Err(_) => String::from("{}"),
        }
    }

    pub fn from_deterministic_json(input: &str) -> Result<Self, LightingPatchError> {
        let table: Self = serde_json::from_str(input)
            .map_err(|err| LightingPatchError::InvalidJson(format!("JSON 解析失败: {err}")))?;
        if table.schema_version != ARTNET_SACN_SCHEMA_VERSION {
            return Err(LightingPatchError::UnsupportedSchemaVersion(
                table.schema_version,
            ));
        }
        table.validate()?;
        Ok(table)
    }
}
