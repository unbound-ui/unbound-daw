pub mod codec;
pub mod model;

#[cfg(test)]
mod tests;

pub const PEAK_LOD_LEVELS: usize = 5;
pub const PEAK_LOD_BUCKET_SIZES: [u32; PEAK_LOD_LEVELS] = [64, 256, 1024, 4096, 16384];
pub const UDPEAK_MAGIC: [u8; 4] = *b"UDPK";
pub const UDPEAK_VERSION_V1: u16 = 1;
pub const DEFAULT_MAX_UDPEAK_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_BUCKETS_PER_LEVEL: usize = 4_194_304;

pub use codec::{crc32_ieee, decode_udpeak_v1, encode_udpeak_v1};
pub use model::{
    PeakContentFingerprint, PeakLodBucket, PeakLodLevel, PeakPyramid, PeakPyramidError,
    PeakQueryStats, query_peak_columns_into, select_lod_level,
};
