pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{DRAW2D_PRIMITIVE_BUDGET, Draw2dPrimitive, build_iem_personal_mixer_primitives};
pub use state::{
    IemBusSnapshot, IemChannelKind, IemChannelStripState, IemPersonalMixerViewState,
    IemProtectionHudState,
};
