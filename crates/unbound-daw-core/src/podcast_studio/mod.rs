pub mod chapters;
pub mod edit_list;
pub mod error;
pub mod id3_chap;
pub mod manifest;
pub mod persistence;
pub mod standards;
pub mod types;

pub use chapters::{remap_chapters_with_edit_list, validate_chapters};
pub use edit_list::build_edit_list_from_cuts;
pub use error::PodcastStudioError;
pub use id3_chap::{decode_id3v2_chap_ctoc_frames, encode_id3v2_chap_ctoc_frames};
pub use manifest::{generate_podcasting20_chapters_json, generate_rss_episode_xml};
pub use standards::{
    PodcastLoudnessComplianceReport, PodcastLoudnessSpec, evaluate_loudness_compliance,
    standard_loudness_spec,
};
pub use types::{
    CoverAssetRef, DialogueCutSegment, EpisodeChapterMarker, MAX_CROSSFADE_MS, MAX_DUGAN_WEIGHT,
    MAX_PODCAST_CHAPTERS, MAX_PODCAST_SPEAKERS, MAX_SILENCE_THRESHOLD_DBFS,
    MAX_SPEAKER_TARGET_LUFS, MIN_DUGAN_WEIGHT, MIN_SILENCE_THRESHOLD_DBFS, MIN_SPEAKER_TARGET_LUFS,
    NonDestructiveEditList, PODCAST_STUDIO_EXTENSION_KEY, PODCASTING20_CHAPTERS_VERSION,
    PodcastDeliveryStandard, PodcastStudioDocument, SilenceCutWindow, SilenceTrimRule, SpeakerRole,
    SpeakerRoleTrack,
};
