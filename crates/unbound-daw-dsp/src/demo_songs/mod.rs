pub mod catalog;
pub mod cinematic_ambient;
pub mod electronic_house;
pub mod funk_pop;
pub mod helpers;
pub mod lofi_hiphop;
pub mod synthwave;

pub use catalog::{
    DEMO_SONG_BARS, DEMO_SONG_TOTAL_TICKS, DemoSongCatalog, DemoSongGenre, DemoSongId,
    DemoSongMetadata, build_demo_song, demo_song_catalog,
};
