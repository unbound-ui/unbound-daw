use std::collections::{BTreeMap, BTreeSet};

pub const BIOACOUSTIC_CATALOG_SCHEMA_VERSION: u32 = 1;
pub const BIOACOUSTIC_CATALOG_EXTRA_FIELD_KEY: &str = "bioacoustic.species_catalog.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaxonClass {
    Bird,
    Amphibian,
    Mammal,
    Insect,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConservationStatus {
    LeastConcern,
    NearThreatened,
    Vulnerable,
    Endangered,
    CriticallyEndangered,
    DataDeficient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VerificationState {
    PendingReview,
    Confirmed,
    Rejected,
    Uncertain,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeciesVocalSignature {
    pub species_id: String,
    pub scientific_name: String,
    pub common_name_zh: String,
    pub taxon_class: TaxonClass,
    pub conservation_status: ConservationStatus,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub peak_freq_hz: f32,
    pub min_duration_ms: u32,
    pub max_duration_ms: u32,
    pub min_snr_db: f32,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitoringSiteProfile {
    pub site_id: String,
    pub site_name_zh: String,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub elevation_m: f32,
    pub habitat_zh: String,
    pub mic_sensitivity_dbfs_per_pa: f32,
    pub sample_rate_hz: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeciesCallRecord {
    pub record_id: u64,
    pub site_id: String,
    pub species_id: String,
    pub start_timestamp_ms: u64,
    pub duration_ms: u32,
    pub peak_freq_hz: f32,
    pub snr_db: f32,
    pub confidence: f32,
    pub state: VerificationState,
    pub reviewer_note_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BioacousticCatalogError {
    pub code: &'static str,
    pub message_zh: String,
}

impl BioacousticCatalogError {
    pub(crate) fn new(code: &'static str, message_zh: impl Into<String>) -> Self {
        Self {
            code,
            message_zh: message_zh.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BioacousticSpeciesCatalog {
    pub schema_version: u32,
    pub species: BTreeMap<String, SpeciesVocalSignature>,
    pub sites: BTreeMap<String, MonitoringSiteProfile>,
    pub records: BTreeMap<u64, SpeciesCallRecord>,
    pub checksum_fnv1a64: u64,
}

impl BioacousticSpeciesCatalog {
    pub fn new() -> Self {
        Self {
            schema_version: BIOACOUSTIC_CATALOG_SCHEMA_VERSION,
            species: BTreeMap::new(),
            sites: BTreeMap::new(),
            records: BTreeMap::new(),
            checksum_fnv1a64: 0,
        }
    }
}
