pub mod error;
pub mod persistence;
pub mod presets;
pub mod randomizer;
pub mod types;
pub mod variation_matrix;

#[cfg(test)]
mod tests;

pub use error::FoleyModelError;
pub use persistence::{load_foley_studio, save_foley_studio};
pub use presets::builtin_foley_presets;
pub use randomizer::{derive_param_seed, derive_variation_seed, splitmix64};
pub use types::{
    FOLEY_LAYER_COUNT, FOLEY_STUDIO_EXTENSION_KEY, FOLEY_STUDIO_SCHEMA_VERSION, FoleyFadeCurve,
    FoleyLayerRandomizeSpec, FoleyLayerRole, FoleyLayerSpec, FoleyStudioDocument,
    MAX_FOLEY_VARIATIONS, MAX_POOL_ASSETS_PER_LAYER, ParamJitterRange, RandomDistributionKind,
    ResolvedFoleyVariation, ResolvedLayerInstance,
};
pub use variation_matrix::{layer_role_order, variation_distance};
