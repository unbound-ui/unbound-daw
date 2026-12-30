pub mod params;
pub mod processor;

pub use params::{
    IntercomBlockControl, IntercomBusMeterSnapshot, IntercomDspError, IntercomMixMinusConfig,
    MAX_INTERCOM_RT_BUSES, MAX_INTERCOM_RT_FRAMES,
};
pub use processor::IntercomMixMinusProcessor;

#[cfg(test)]
mod tests;
