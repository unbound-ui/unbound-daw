pub mod error;
pub mod model;
pub mod persistence;
pub mod scheduler;

pub use error::LiveSetlistError;
pub use model::{
    LIVE_SETLIST_EXT_KEY, LIVE_SETLIST_SCHEMA_VERSION, LiveSetlistDocument, PreloadSlotState,
    SetlistSectionCue, SetlistSongEntry, SongTransitionMode,
};
pub use persistence::{decode_document, encode_document};
pub use scheduler::{LiveSetlistEngine, SetlistTransitionEvent};

#[cfg(test)]
mod tests;
