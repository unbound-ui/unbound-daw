use super::additive::AdditiveHarmonicTemplate;
use super::error::FmAdditiveModelError;
use super::mseg::MsegChannelSpec;
use super::operator::{FmOperatorSpec, FmRoutingMatrix};
use super::{
    FM_ADDITIVE_SCHEMA_VERSION, FM_OPERATOR_COUNT, MSEG_CHANNEL_COUNT, sanitize_finite_clamp,
};

pub const FM_POLYPHONY_MIN: u8 = 1;
pub const FM_POLYPHONY_MAX: u8 = 32;
pub const FM_MASTER_GAIN_DB_MIN: f32 = -60.0;
pub const FM_MASTER_GAIN_DB_MAX: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OversampleFactor {
    X1,
    X2,
    X4,
}

impl OversampleFactor {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::X1 => 0,
            Self::X2 => 1,
            Self::X4 => 2,
        }
    }

    pub const fn multiplier(self) -> u8 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FmAdditivePatch {
    pub schema_version: u32,
    pub patch_id: String,
    pub patch_name: String,
    pub category: String,
    pub oversample: OversampleFactor,
    pub polyphony_limit: u8,
    pub master_gain_db: f32,
    pub operators: [FmOperatorSpec; FM_OPERATOR_COUNT],
    pub matrix: FmRoutingMatrix,
    pub additive: AdditiveHarmonicTemplate,
    pub mseg_channels: [MsegChannelSpec; MSEG_CHANNEL_COUNT],
    pub morph_position: f32,
}

impl Default for FmAdditivePatch {
    fn default() -> Self {
        let mut operators = [FmOperatorSpec::disabled_default(); FM_OPERATOR_COUNT];
        operators[0] = FmOperatorSpec::default();
        let mseg_channels = std::array::from_fn(MsegChannelSpec::default_for_channel);
        Self {
            schema_version: FM_ADDITIVE_SCHEMA_VERSION,
            patch_id: String::from("init_fm_additive"),
            patch_name: String::from("默认通零调频音色"),
            category: String::from("初始化"),
            oversample: OversampleFactor::X2,
            polyphony_limit: 16,
            master_gain_db: -3.0,
            operators,
            matrix: FmRoutingMatrix::default(),
            additive: AdditiveHarmonicTemplate::default(),
            mseg_channels,
            morph_position: 0.0,
        }
    }
}

impl FmAdditivePatch {
    pub fn sanitize(&mut self) {
        self.schema_version = FM_ADDITIVE_SCHEMA_VERSION;
        self.polyphony_limit = self
            .polyphony_limit
            .clamp(FM_POLYPHONY_MIN, FM_POLYPHONY_MAX);
        self.master_gain_db = sanitize_finite_clamp(
            self.master_gain_db,
            FM_MASTER_GAIN_DB_MIN,
            FM_MASTER_GAIN_DB_MAX,
            0.0,
        );
        self.morph_position = sanitize_finite_clamp(self.morph_position, 0.0, 1.0, 0.0);
        for op in &mut self.operators {
            op.sanitize();
        }
        self.matrix.sanitize();
        self.additive.sanitize();
        for ch in &mut self.mseg_channels {
            ch.sanitize();
        }
    }

    pub fn validate(&self) -> Result<(), FmAdditiveModelError> {
        if self.schema_version != FM_ADDITIVE_SCHEMA_VERSION {
            return Err(FmAdditiveModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: FM_ADDITIVE_SCHEMA_VERSION,
            });
        }
        if !(FM_POLYPHONY_MIN..=FM_POLYPHONY_MAX).contains(&self.polyphony_limit) {
            return Err(FmAdditiveModelError::InvalidPolyphonyLimit {
                found: self.polyphony_limit,
                min: FM_POLYPHONY_MIN,
                max: FM_POLYPHONY_MAX,
            });
        }
        if !self.master_gain_db.is_finite() {
            return Err(FmAdditiveModelError::NonFiniteParameter {
                field: "patch.master_gain_db",
            });
        }
        if !self.morph_position.is_finite() {
            return Err(FmAdditiveModelError::NonFiniteParameter {
                field: "patch.morph_position",
            });
        }
        for op in &self.operators {
            op.validate()?;
        }
        self.matrix.validate()?;
        self.additive.validate()?;
        for (idx, ch) in self.mseg_channels.iter().enumerate() {
            ch.validate(idx)?;
        }
        Ok(())
    }
}
