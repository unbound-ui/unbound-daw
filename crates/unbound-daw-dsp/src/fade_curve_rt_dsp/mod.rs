pub mod crossfade;
pub mod curve;
pub mod processor;

#[cfg(test)]
mod tests;

pub use crossfade::{CrossfadeParams, compute_equal_power_deviation_db, eval_crossfade_pair};
pub use curve::{FadeCurveKind, FadeCurveSpec, FadeDspError, FadeEvaluator};
pub use processor::{render_crossfade_into, render_crossfade_stereo_into};
