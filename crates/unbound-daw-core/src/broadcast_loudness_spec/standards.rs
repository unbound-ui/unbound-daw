use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const BUILTIN_STANDARD_COUNT: usize = 9;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum LoudnessStandardId {
    #[default]
    EbuR128,
    AtscA85,
    AribTrB32,
    Spotify,
    AppleMusic,
    YouTube,
    Netflix,
    Douyin,
    Bilibili,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LoudnessStandardCategory {
    Broadcast,
    StreamingMusic,
    StreamingVideo,
    ShortVideo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LoudnessUnit {
    Lufs,
    Lkfs,
}

impl LoudnessUnit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lufs => "LUFS",
            Self::Lkfs => "LKFS",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NormalizationMode {
    Bidirectional,
    AttenuateOnly,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoudnessTargetProfile {
    pub standard: LoudnessStandardId,
    pub code: String,
    pub display_name: String,
    pub display_name_zh: String,
    pub category: LoudnessStandardCategory,
    pub unit: LoudnessUnit,
    pub target_lufs: f64,
    pub loudness_tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub recommended_lra_min_lu: f64,
    pub recommended_lra_max_lu: f64,
    pub recommended_plr_min_lu: f64,
    pub dialogue_gated: bool,
    pub normalization_mode: NormalizationMode,
}

impl LoudnessStandardId {
    pub const ALL: [Self; BUILTIN_STANDARD_COUNT] = [
        Self::EbuR128,
        Self::AtscA85,
        Self::AribTrB32,
        Self::Spotify,
        Self::AppleMusic,
        Self::YouTube,
        Self::Netflix,
        Self::Douyin,
        Self::Bilibili,
    ];

    pub const fn all() -> &'static [Self; BUILTIN_STANDARD_COUNT] {
        &Self::ALL
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::EbuR128 => "ebu_r128",
            Self::AtscA85 => "atsc_a85",
            Self::AribTrB32 => "arib_tr_b32",
            Self::Spotify => "spotify",
            Self::AppleMusic => "apple_music",
            Self::YouTube => "youtube",
            Self::Netflix => "netflix",
            Self::Douyin => "douyin",
            Self::Bilibili => "bilibili",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::EbuR128 => "EBU R128",
            Self::AtscA85 => "ATSC A/85",
            Self::AribTrB32 => "ARIB TR-B32",
            Self::Spotify => "Spotify",
            Self::AppleMusic => "Apple Music",
            Self::YouTube => "YouTube",
            Self::Netflix => "Netflix",
            Self::Douyin => "Douyin",
            Self::Bilibili => "Bilibili",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::EbuR128 => "欧洲广电 EBU R128",
            Self::AtscA85 => "北美广电 ATSC A/85",
            Self::AribTrB32 => "日本广电 ARIB TR-B32",
            Self::Spotify => "Spotify 音乐流媒体",
            Self::AppleMusic => "Apple Music 音量平衡",
            Self::YouTube => "YouTube 视频平台",
            Self::Netflix => "Netflix 对白门控流媒体",
            Self::Douyin => "抖音短视频",
            Self::Bilibili => "哔哩哔哩视频",
        }
    }

    pub const fn category(self) -> LoudnessStandardCategory {
        match self {
            Self::EbuR128 | Self::AtscA85 | Self::AribTrB32 => LoudnessStandardCategory::Broadcast,
            Self::Spotify | Self::AppleMusic => LoudnessStandardCategory::StreamingMusic,
            Self::YouTube | Self::Netflix | Self::Bilibili => {
                LoudnessStandardCategory::StreamingVideo
            }
            Self::Douyin => LoudnessStandardCategory::ShortVideo,
        }
    }

    pub const fn is_strict_delivery_target(self) -> bool {
        matches!(
            self,
            Self::EbuR128 | Self::AtscA85 | Self::AribTrB32 | Self::Netflix
        )
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "ebu_r128" | "ebur128" | "ebu-r128" => Some(Self::EbuR128),
            "atsc_a85" | "atsca85" | "atsc-a85" => Some(Self::AtscA85),
            "arib_tr_b32" | "aribtrb32" | "arib-tr-b32" => Some(Self::AribTrB32),
            "spotify" => Some(Self::Spotify),
            "apple_music" | "applemusic" | "apple-music" => Some(Self::AppleMusic),
            "youtube" => Some(Self::YouTube),
            "netflix" => Some(Self::Netflix),
            "douyin" => Some(Self::Douyin),
            "bilibili" => Some(Self::Bilibili),
            _ => None,
        }
    }

    pub fn profile(self) -> LoudnessTargetProfile {
        match self {
            Self::EbuR128 => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lufs,
                target_lufs: -23.0,
                loudness_tolerance_lu: 0.5,
                max_true_peak_dbtp: -1.0,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 18.0,
                recommended_plr_min_lu: 10.0,
                dialogue_gated: false,
                normalization_mode: NormalizationMode::Bidirectional,
            },
            Self::AtscA85 => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lkfs,
                target_lufs: -24.0,
                loudness_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 20.0,
                recommended_plr_min_lu: 10.0,
                dialogue_gated: false,
                normalization_mode: NormalizationMode::Bidirectional,
            },
            Self::AribTrB32 => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lkfs,
                target_lufs: -24.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 18.0,
                recommended_plr_min_lu: 10.0,
                dialogue_gated: false,
                normalization_mode: NormalizationMode::Bidirectional,
            },
            Self::Spotify => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lufs,
                target_lufs: -14.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 14.0,
                recommended_plr_min_lu: 8.0,
                dialogue_gated: false,
                normalization_mode: NormalizationMode::Bidirectional,
            },
            Self::AppleMusic => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lufs,
                target_lufs: -16.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_lra_min_lu: 5.0,
                recommended_lra_max_lu: 16.0,
                recommended_plr_min_lu: 9.0,
                dialogue_gated: false,
                normalization_mode: NormalizationMode::Bidirectional,
            },
            Self::YouTube => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lufs,
                target_lufs: -14.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 16.0,
                recommended_plr_min_lu: 8.0,
                dialogue_gated: false,
                normalization_mode: NormalizationMode::AttenuateOnly,
            },
            Self::Netflix => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lkfs,
                target_lufs: -27.0,
                loudness_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 18.0,
                recommended_plr_min_lu: 12.0,
                dialogue_gated: true,
                normalization_mode: NormalizationMode::Bidirectional,
            },
            Self::Douyin => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lufs,
                target_lufs: -14.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_lra_min_lu: 3.0,
                recommended_lra_max_lu: 12.0,
                recommended_plr_min_lu: 7.0,
                dialogue_gated: false,
                normalization_mode: NormalizationMode::AttenuateOnly,
            },
            Self::Bilibili => LoudnessTargetProfile {
                standard: self,
                code: self.code().to_owned(),
                display_name: self.display_name().to_owned(),
                display_name_zh: self.display_name_zh().to_owned(),
                category: self.category(),
                unit: LoudnessUnit::Lufs,
                target_lufs: -16.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 16.0,
                recommended_plr_min_lu: 8.0,
                dialogue_gated: false,
                normalization_mode: NormalizationMode::AttenuateOnly,
            },
        }
    }
}

pub struct LoudnessStandardRegistry;

impl LoudnessStandardRegistry {
    pub fn all_profiles() -> Vec<LoudnessTargetProfile> {
        LoudnessStandardId::all()
            .iter()
            .copied()
            .map(LoudnessStandardId::profile)
            .collect()
    }

    pub fn profile(standard: LoudnessStandardId) -> LoudnessTargetProfile {
        standard.profile()
    }

    pub fn profiles_map() -> BTreeMap<LoudnessStandardId, LoudnessTargetProfile> {
        let mut map = BTreeMap::new();
        for standard in LoudnessStandardId::all() {
            map.insert(*standard, standard.profile());
        }
        map
    }
}
