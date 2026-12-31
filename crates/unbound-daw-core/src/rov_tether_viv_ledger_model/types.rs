pub const ROV_TETHER_VIV_LEDGER_KEY: &str = "rov_tether_viv_ledger_model_v1";
pub const MAX_VIV_MODES: usize = 6;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum VivLockInState {
    Quiescent,
    Transition,
    CrossFlowLockIn,
    InLineLockIn,
    CriticalFatigue,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TetherSegmentSpec {
    pub segment_id: u16,
    pub outer_diameter_m: f64,
    pub strouhal_number: f64,
    pub natural_freq_hz: f64,
    pub sn_slope_m: f64,
    pub sn_intercept_a: f64,
    pub design_fatigue_limit: f64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VivLedgerEntry {
    pub entry_id: u64,
    pub timestamp_ms: u64,
    pub segment_id: u16,
    pub current_speed_m_s: f64,
    pub shedding_freq_hz: f64,
    pub reduced_velocity: f64,
    pub rms_strain_micro: f64,
    pub cycle_count: u64,
    pub incremental_damage: f64,
    pub cumulative_damage: f64,
    pub lock_in_state: VivLockInState,
    pub prev_chain_hash: u64,
    pub entry_hash: u64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RovTetherVivLedgerModel {
    pub schema_version: u16,
    pub tether_tag: String,
    pub segments: Vec<TetherSegmentSpec>,
    pub entries: Vec<VivLedgerEntry>,
    pub checksum_fnv1a64: u64,
}
