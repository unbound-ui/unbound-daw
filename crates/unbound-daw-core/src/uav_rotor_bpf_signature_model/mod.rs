mod acoustics;
mod codec;
mod types;

#[cfg(test)]
mod tests;

pub use acoustics::{
    compute_bpf_harmonic_signature, solve_doa_azimuth_deg, speed_of_sound_air_m_s,
};
pub use codec::fnv1a_64;
pub use types::{
    AcousticSensorArrayNode, ArrayTopologyKind, BpfHarmonicSignature, DoaAzimuthEstimate,
    MAX_ARRAY_NODES, MAX_BPF_HARMONICS, MAX_UAV_PROFILES, RotorAirframeClass,
    UAV_SIGNATURE_EXTRA_KEY, UAV_SIGNATURE_SCHEMA_VERSION, UavRotorBpfSignatureModel,
    UavRotorProfile, UavSignatureModelError,
};
