use std::collections::{BTreeMap, BTreeSet};

use super::error::LiveSetlistError;

pub const LIVE_SETLIST_SCHEMA_VERSION: u16 = 1;
pub const LIVE_SETLIST_EXT_KEY: &str = "live_setlist_engine_v1";
pub const MAX_BPM_MILLIES: u32 = 400_000;
pub const MIN_BPM_MILLIES: u32 = 20_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SongTransitionMode {
    Immediate,
    BarQuantized,
    EndOfSection,
    EndOfSong,
    ManualArmOnly,
}

impl SongTransitionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Immediate => "immediate",
            Self::BarQuantized => "bar_quantized",
            Self::EndOfSection => "end_of_section",
            Self::EndOfSong => "end_of_song",
            Self::ManualArmOnly => "manual_arm_only",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "immediate" => Some(Self::Immediate),
            "bar_quantized" => Some(Self::BarQuantized),
            "end_of_section" => Some(Self::EndOfSection),
            "end_of_song" => Some(Self::EndOfSong),
            "manual_arm_only" => Some(Self::ManualArmOnly),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Immediate => "立即切换",
            Self::BarQuantized => "小节边界切换",
            Self::EndOfSection => "段落结束切换",
            Self::EndOfSong => "曲目结束切换",
            Self::ManualArmOnly => "仅手动确认切换",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreloadSlotState {
    Empty,
    Preloading { progress_permille: u16 },
    Ready,
    Active,
    Cooldown,
    Failed { code: u16 },
}

impl PreloadSlotState {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Empty => "未加载",
            Self::Preloading { .. } => "预加载中",
            Self::Ready => "已就绪",
            Self::Active => "演出中",
            Self::Cooldown => "冷却回收",
            Self::Failed { .. } => "加载失败",
        }
    }

    pub fn validate(self) -> Result<(), LiveSetlistError> {
        if let Self::Preloading { progress_permille } = self
            && progress_permille > 1000
        {
            return Err(LiveSetlistError::InvalidPreloadProgress { progress_permille });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetlistSectionCue {
    pub cue_id: String,
    pub label: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub loop_enabled: bool,
    pub jump_allowed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetlistSongEntry {
    pub song_id: String,
    pub title: String,
    pub bpm_millies: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub key_signature: String,
    pub transition_mode: SongTransitionMode,
    pub crossfade_ms: u32,
    pub preload_lead_ms: u32,
    pub target_latency_us: u32,
    pub cues: Vec<SetlistSectionCue>,
    pub notes: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiveSetlistDocument {
    pub schema_version: u16,
    pub setlist_id: String,
    pub display_name: String,
    pub show_locked: bool,
    pub songs: Vec<SetlistSongEntry>,
    pub active_index: Option<usize>,
    pub armed_index: Option<usize>,
    pub extra_metadata: BTreeMap<String, String>,
}

impl LiveSetlistDocument {
    pub fn validate(&self) -> Result<(), LiveSetlistError> {
        if self.schema_version != LIVE_SETLIST_SCHEMA_VERSION {
            return Err(LiveSetlistError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: LIVE_SETLIST_SCHEMA_VERSION,
            });
        }
        if self.setlist_id.trim().is_empty() {
            return Err(LiveSetlistError::EmptyIdentifier {
                field: "setlist_id",
            });
        }
        let mut seen_songs = BTreeSet::new();
        for song in &self.songs {
            validate_song_entry(song)?;
            if !seen_songs.insert(song.song_id.as_str()) {
                return Err(LiveSetlistError::DuplicateSongId {
                    song_id: song.song_id.clone(),
                });
            }
        }
        if let Some(index) = self.active_index
            && index >= self.songs.len()
        {
            return Err(LiveSetlistError::IndexOutOfBounds {
                index,
                len: self.songs.len(),
            });
        }
        if let Some(index) = self.armed_index
            && index >= self.songs.len()
        {
            return Err(LiveSetlistError::IndexOutOfBounds {
                index,
                len: self.songs.len(),
            });
        }
        Ok(())
    }
}

pub fn validate_song_entry(song: &SetlistSongEntry) -> Result<(), LiveSetlistError> {
    if song.song_id.trim().is_empty() {
        return Err(LiveSetlistError::EmptyIdentifier { field: "song_id" });
    }
    if !(MIN_BPM_MILLIES..=MAX_BPM_MILLIES).contains(&song.bpm_millies) {
        return Err(LiveSetlistError::InvalidBpm {
            song_id: song.song_id.clone(),
            bpm_millies: song.bpm_millies,
        });
    }
    if song.time_sig_num == 0 || song.time_sig_den == 0 || !song.time_sig_den.is_power_of_two() {
        return Err(LiveSetlistError::InvalidTimeSignature {
            song_id: song.song_id.clone(),
            numerator: song.time_sig_num,
            denominator: song.time_sig_den,
        });
    }
    let mut seen_cues = BTreeSet::new();
    for cue in &song.cues {
        if cue.cue_id.trim().is_empty() {
            return Err(LiveSetlistError::EmptyIdentifier { field: "cue_id" });
        }
        if cue.end_tick <= cue.start_tick {
            return Err(LiveSetlistError::InvalidCueRange {
                song_id: song.song_id.clone(),
                cue_id: cue.cue_id.clone(),
                start_tick: cue.start_tick,
                end_tick: cue.end_tick,
            });
        }
        if !seen_cues.insert(cue.cue_id.as_str()) {
            return Err(LiveSetlistError::DuplicateCueId {
                song_id: song.song_id.clone(),
                cue_id: cue.cue_id.clone(),
            });
        }
    }
    Ok(())
}
