pub mod plan;
pub mod renderer;

pub use plan::{
    CompiledCompPlan, CompiledCompRegion, CompiledCompSeam, CompingRenderError, TakeAudioSource,
    compile_comp_plan,
};
pub use renderer::{CompingAudioRenderer, CompingBounceOutput, equal_power_crossfade_gains};
