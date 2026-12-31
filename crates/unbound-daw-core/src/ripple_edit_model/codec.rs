use serde::{Deserialize, Serialize};

use super::error::RippleEditError;
use super::types::{RIPPLE_MODEL_SCHEMA_KEY, RippleModelState};

#[derive(Debug, Serialize)]
struct RippleModelEnvelope<'a> {
    schema: &'a str,
    state: &'a RippleModelState,
}

#[derive(Debug, Deserialize)]
struct OwnedRippleModelEnvelope {
    schema: String,
    state: RippleModelState,
}

impl RippleModelState {
    pub fn to_json_value(&self) -> Result<serde_json::Value, RippleEditError> {
        let envelope = RippleModelEnvelope {
            schema: RIPPLE_MODEL_SCHEMA_KEY,
            state: self,
        };
        serde_json::to_value(&envelope).map_err(|err| RippleEditError::Codec(err.to_string()))
    }

    pub fn from_json_value(value: &serde_json::Value) -> Result<Self, RippleEditError> {
        let envelope: OwnedRippleModelEnvelope = serde_json::from_value(value.clone())
            .map_err(|err| RippleEditError::Codec(err.to_string()))?;
        if envelope.schema != RIPPLE_MODEL_SCHEMA_KEY {
            return Err(RippleEditError::Codec(format!(
                "架构键不匹配: 期望 {}, 实际 {}",
                RIPPLE_MODEL_SCHEMA_KEY, envelope.schema
            )));
        }
        Ok(envelope.state)
    }
}
