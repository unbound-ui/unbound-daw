pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::ForensicWatermarkHudView;
pub use state::{
    Draw2dRect, FORENSIC_HUD_MAX_PRIMITIVES, FORENSIC_SCORE_HISTORY_LEN, ForensicIntegrityTier,
    ForensicWatermarkHudState, LOCK_CONFIDENCE_THRESHOLD,
};
