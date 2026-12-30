mod codec;
mod kinematics;
mod matcher;
mod types;

#[cfg(test)]
mod tests;

pub use codec::fnv1a_64;
pub use kinematics::compute_fault_frequencies;
pub use types::{
    BearingFaultKind, BearingGeometrySpec, DetectedSpectralPeak, FaultFrequencySet, FaultPeakMatch,
    INDUSTRIAL_FAULT_MODEL_EXTRA_KEY, INDUSTRIAL_FAULT_SCHEMA_VERSION, IndustrialMachineFaultModel,
    MAX_MACHINE_ASSETS, MAX_SPECTRUM_PEAKS, MachineAssetSpec, MachineClass, MachineFaultModelError,
};
