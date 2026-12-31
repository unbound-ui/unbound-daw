pub mod codec;
pub mod focal_law;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::fnv1a_64;
pub use focal_law::{compute_sectorial_focal_laws, snell_refracted_angle_deg};
pub use types::{
    FocalLawBeam, MAX_PAUT_ELEMENTS, MAX_SECTORIAL_BEAMS, MaterialAcousticSpec,
    PautProbeModelError, PhasedArrayProbeSpec, ProbeArrayGeometry, SectorialScanPlan,
    ULTRASONIC_PAUT_EXTRA_KEY, ULTRASONIC_PAUT_SCHEMA_VERSION, UltrasonicPautProbeModel,
    WavePropagationMode, WedgeAcousticSpec,
};
