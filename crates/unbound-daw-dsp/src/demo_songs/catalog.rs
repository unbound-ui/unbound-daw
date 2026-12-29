use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::PPQ;

use crate::DspError;

use super::{cinematic_ambient, electronic_house, funk_pop, lofi_hiphop, synthwave};

pub const DEMO_SONG_BARS: u64 = 16;
pub const DEMO_SONG_TOTAL_TICKS: u64 = PPQ * 4 * DEMO_SONG_BARS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemoSongId {
    ElectronicHouse,
    LofiHipHop,
    Synthwave,
    CinematicAmbient,
    FunkPop,
}

impl DemoSongId {
    pub const ALL: [Self; 5] = [
        Self::ElectronicHouse,
        Self::LofiHipHop,
        Self::Synthwave,
        Self::CinematicAmbient,
        Self::FunkPop,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ElectronicHouse => "electronic_house",
            Self::LofiHipHop => "lofi_hiphop",
            Self::Synthwave => "synthwave",
            Self::CinematicAmbient => "cinematic_ambient",
            Self::FunkPop => "funk_pop",
        }
    }

    pub fn from_id_str(id: &str) -> Option<Self> {
        match id {
            "electronic_house" => Some(Self::ElectronicHouse),
            "lofi_hiphop" => Some(Self::LofiHipHop),
            "synthwave" => Some(Self::Synthwave),
            "cinematic_ambient" => Some(Self::CinematicAmbient),
            "funk_pop" => Some(Self::FunkPop),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemoSongGenre {
    ElectronicHouse,
    LofiHipHop,
    Synthwave,
    CinematicAmbient,
    FunkPop,
}

impl DemoSongGenre {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ElectronicHouse => "electronic_house",
            Self::LofiHipHop => "lofi_hiphop",
            Self::Synthwave => "synthwave",
            Self::CinematicAmbient => "cinematic_ambient",
            Self::FunkPop => "funk_pop",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::ElectronicHouse => "电子浩室",
            Self::LofiHipHop => "低保真嘻哈",
            Self::Synthwave => "合成波",
            Self::CinematicAmbient => "电影氛围",
            Self::FunkPop => "放克流行",
        }
    }

    pub const fn display_name_en(self) -> &'static str {
        match self {
            Self::ElectronicHouse => "Electronic House",
            Self::LofiHipHop => "Lo-Fi Hip-Hop",
            Self::Synthwave => "Synthwave",
            Self::CinematicAmbient => "Cinematic Ambient",
            Self::FunkPop => "Funk / Pop",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoSongMetadata {
    pub id: DemoSongId,
    pub title_zh: &'static str,
    pub title_en: &'static str,
    pub genre: DemoSongGenre,
    pub bpm: u16,
    pub bpm_milli: u32,
    pub time_signature_num: u8,
    pub time_signature_den: u8,
    pub musical_key: &'static str,
    pub bars: u64,
    pub total_ticks: u64,
    pub track_count: usize,
    pub bus_count: usize,
    pub automation_lane_count: usize,
    pub sections: &'static [&'static str],
    pub tags: &'static [&'static str],
    pub summary_zh: &'static str,
    pub summary_en: &'static str,
}

const DEMO_SONG_CATALOG_ITEMS: [DemoSongMetadata; 5] = [
    DemoSongMetadata {
        id: DemoSongId::ElectronicHouse,
        title_zh: "霓虹脉冲",
        title_en: "Neon Pulse",
        genre: DemoSongGenre::ElectronicHouse,
        bpm: 124,
        bpm_milli: 124_000,
        time_signature_num: 4,
        time_signature_den: 4,
        musical_key: "A Minor",
        bars: DEMO_SONG_BARS,
        total_ticks: DEMO_SONG_TOTAL_TICKS,
        track_count: 10,
        bus_count: 4,
        automation_lane_count: 4,
        sections: &["Intro", "Build-Up", "Drop", "Breakdown", "Drop"],
        tags: &["house", "electronic", "club", "four-on-the-floor", "synth"],
        summary_zh: "124 BPM 商业级浩室示范工程，包含四拍底鼓、分层打击乐、双贝斯、浩室钢琴、滤波扫频与电音母带链。",
        summary_en: "124 BPM club-ready house arrangement with four-on-the-floor drums, dual bass layers, house piano chords, riser sweeps, and electronic mastering.",
    },
    DemoSongMetadata {
        id: DemoSongId::LofiHipHop,
        title_zh: "雨夜咖啡馆",
        title_en: "Rainy Cafe",
        genre: DemoSongGenre::LofiHipHop,
        bpm: 82,
        bpm_milli: 82_000,
        time_signature_num: 4,
        time_signature_den: 4,
        musical_key: "F Major 7",
        bars: DEMO_SONG_BARS,
        total_ticks: DEMO_SONG_TOTAL_TICKS,
        track_count: 9,
        bus_count: 3,
        automation_lane_count: 4,
        sections: &["Intro", "Verse A", "Chill Hook", "Bridge", "Outro"],
        tags: &["lofi", "hiphop", "chill", "jazz-chords", "warm"],
        summary_zh: "82 BPM 温暖低保真嘻哈工程，融合摇摆微时序鼓组、爵士七九和弦电钢、木管点缀与磁带质感母带链。",
        summary_en: "82 BPM dusty lo-fi hip-hop beat featuring swung percussion, warm seventh and ninth keys, mellow sub bass, and tape-flavored mastering.",
    },
    DemoSongMetadata {
        id: DemoSongId::Synthwave,
        title_zh: "午夜公路 1984",
        title_en: "Midnight Highway 1984",
        genre: DemoSongGenre::Synthwave,
        bpm: 110,
        bpm_milli: 110_000,
        time_signature_num: 4,
        time_signature_den: 4,
        musical_key: "C Minor",
        bars: DEMO_SONG_BARS,
        total_ticks: DEMO_SONG_TOTAL_TICKS,
        track_count: 10,
        bus_count: 4,
        automation_lane_count: 4,
        sections: &[
            "Intro",
            "Drive Verse",
            "Neon Chorus",
            "Arp Break",
            "Final Chorus",
        ],
        tags: &["synthwave", "retro", "80s", "arpeggio", "analog"],
        summary_zh: "110 BPM 复古合成波示范工程，配备八分音符驱动琶音贝斯、宽广模拟铺底、锯齿波主音与立体声延迟返送。",
        summary_en: "110 BPM retro synthwave showcase with driving eighth-note bass arps, wide analog pads, nostalgic saw lead, and stereo delay returns.",
    },
    DemoSongMetadata {
        id: DemoSongId::CinematicAmbient,
        title_zh: "极光穹顶",
        title_en: "Aurora Vault",
        genre: DemoSongGenre::CinematicAmbient,
        bpm: 76,
        bpm_milli: 76_000,
        time_signature_num: 4,
        time_signature_den: 4,
        musical_key: "D Dorian",
        bars: DEMO_SONG_BARS,
        total_ticks: DEMO_SONG_TOTAL_TICKS,
        track_count: 9,
        bus_count: 3,
        automation_lane_count: 4,
        sections: &["Prelude", "Swell", "Theme", "Climax", "Resolve"],
        tags: &[
            "cinematic",
            "ambient",
            "soundtrack",
            "orchestral",
            "spatial",
        ],
        summary_zh: "76 BPM 电影氛围配乐工程，结合深沉低频持续音、物理建模吹管与拨弦独奏、长周期滤波展开与大厅混响。",
        summary_en: "76 BPM cinematic ambient score pairing deep sub drones, physical-modeling wind and pluck solos, long filter swells, and cathedral reverb.",
    },
    DemoSongMetadata {
        id: DemoSongId::FunkPop,
        title_zh: "都市律动",
        title_en: "City Groove",
        genre: DemoSongGenre::FunkPop,
        bpm: 116,
        bpm_milli: 116_000,
        time_signature_num: 4,
        time_signature_den: 4,
        musical_key: "E Minor",
        bars: DEMO_SONG_BARS,
        total_ticks: DEMO_SONG_TOTAL_TICKS,
        track_count: 10,
        bus_count: 4,
        automation_lane_count: 4,
        sections: &[
            "Intro",
            "Groove Verse",
            "Pre-Chorus",
            "Funk Chorus",
            "Outro",
        ],
        tags: &["funk", "pop", "groove", "clavinet", "modern"],
        summary_zh: "116 BPM 现代放克流行工程，包含紧致律动鼓组、切分弹跳贝斯、电翼琴和弦、吉他感拨弦与现代流行母带链。",
        summary_en: "116 BPM upbeat funk-pop production with tight pocket drums, syncopated bass, clavinet chords, bright lead hooks, and modern pop mastering.",
    },
];

#[derive(Debug, Clone, Copy, Default)]
pub struct DemoSongCatalog;

impl DemoSongCatalog {
    pub const fn builtin() -> Self {
        Self
    }

    pub const fn all(&self) -> &'static [DemoSongMetadata] {
        &DEMO_SONG_CATALOG_ITEMS
    }

    pub fn get(&self, id: DemoSongId) -> &'static DemoSongMetadata {
        match id {
            DemoSongId::ElectronicHouse => &DEMO_SONG_CATALOG_ITEMS[0],
            DemoSongId::LofiHipHop => &DEMO_SONG_CATALOG_ITEMS[1],
            DemoSongId::Synthwave => &DEMO_SONG_CATALOG_ITEMS[2],
            DemoSongId::CinematicAmbient => &DEMO_SONG_CATALOG_ITEMS[3],
            DemoSongId::FunkPop => &DEMO_SONG_CATALOG_ITEMS[4],
        }
    }

    pub fn find_by_id_str(&self, id: &str) -> Option<&'static DemoSongMetadata> {
        DemoSongId::from_id_str(id).map(|song_id| self.get(song_id))
    }

    pub fn filter_by_genre(&self, genre: DemoSongGenre) -> Vec<&'static DemoSongMetadata> {
        DEMO_SONG_CATALOG_ITEMS
            .iter()
            .filter(|meta| meta.genre == genre)
            .collect()
    }

    pub fn filter_by_tag(&self, tag: &str) -> Vec<&'static DemoSongMetadata> {
        let needle = tag.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return DEMO_SONG_CATALOG_ITEMS.iter().collect();
        }
        DEMO_SONG_CATALOG_ITEMS
            .iter()
            .filter(|meta| {
                meta.tags
                    .iter()
                    .any(|candidate| candidate.eq_ignore_ascii_case(&needle))
            })
            .collect()
    }

    pub fn build_project(&self, id: DemoSongId) -> Result<Arc<Project>, DspError> {
        build_demo_song(id)
    }
}

pub const fn demo_song_catalog() -> DemoSongCatalog {
    DemoSongCatalog::builtin()
}

pub fn build_demo_song(id: DemoSongId) -> Result<Arc<Project>, DspError> {
    match id {
        DemoSongId::ElectronicHouse => electronic_house::build_electronic_house_project(),
        DemoSongId::LofiHipHop => lofi_hiphop::build_lofi_hiphop_project(),
        DemoSongId::Synthwave => synthwave::build_synthwave_project(),
        DemoSongId::CinematicAmbient => cinematic_ambient::build_cinematic_ambient_project(),
        DemoSongId::FunkPop => funk_pop::build_funk_pop_project(),
    }
}
