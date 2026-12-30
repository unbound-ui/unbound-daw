use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DeliveryPlatform {
    Spotify,
    AppleMusic,
    YouTube,
    EbuR128Broadcast,
    ClubCd,
}

impl DeliveryPlatform {
    pub const fn display_name_zh_cn(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify 流媒体",
            Self::AppleMusic => "Apple Music 声学均衡",
            Self::YouTube => "YouTube 响度归一化",
            Self::EbuR128Broadcast => "EBU R128 广播电视",
            Self::ClubCd => "舞池与实体 CD 母带",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LossyCodecKind {
    AacLc256,
    Opus128,
    Mp3320,
    LosslessPcm,
}

impl LossyCodecKind {
    pub const fn display_name_zh_cn(self) -> &'static str {
        match self {
            Self::AacLc256 => "AAC-LC 256k",
            Self::Opus128 => "Opus 128k",
            Self::Mp3320 => "MP3 320k",
            Self::LosslessPcm => "无损 PCM",
        }
    }

    pub const fn cutoff_hz(self) -> Option<f64> {
        match self {
            Self::Mp3320 => Some(19_500.0),
            Self::AacLc256 => Some(18_500.0),
            Self::Opus128 => Some(18_000.0),
            Self::LosslessPcm => None,
        }
    }

    pub const fn quantization_noise_scale(self) -> f64 {
        match self {
            Self::Opus128 => 0.055,
            Self::AacLc256 => 0.036,
            Self::Mp3320 => 0.028,
            Self::LosslessPcm => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CodecClipRiskLevel {
    Safe,
    HeadroomTight,
    CodecClipRisk,
}

impl CodecClipRiskLevel {
    pub const fn display_name_zh_cn(self) -> &'static str {
        match self {
            Self::Safe => "安全",
            Self::HeadroomTight => "余量偏紧",
            Self::CodecClipRisk => "编解码削波风险",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlatformTargetSpec {
    pub platform: DeliveryPlatform,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub turn_down_only: bool,
    pub tolerance_lu: f64,
    pub default_codec: LossyCodecKind,
}

pub const fn all_delivery_platforms() -> [DeliveryPlatform; 5] {
    [
        DeliveryPlatform::Spotify,
        DeliveryPlatform::AppleMusic,
        DeliveryPlatform::YouTube,
        DeliveryPlatform::EbuR128Broadcast,
        DeliveryPlatform::ClubCd,
    ]
}

pub const fn platform_target_spec(platform: DeliveryPlatform) -> PlatformTargetSpec {
    match platform {
        DeliveryPlatform::Spotify => PlatformTargetSpec {
            platform,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            turn_down_only: false,
            tolerance_lu: 1.0,
            default_codec: LossyCodecKind::AacLc256,
        },
        DeliveryPlatform::AppleMusic => PlatformTargetSpec {
            platform,
            target_lufs: -16.0,
            true_peak_ceiling_dbtp: -1.0,
            turn_down_only: false,
            tolerance_lu: 1.0,
            default_codec: LossyCodecKind::AacLc256,
        },
        DeliveryPlatform::YouTube => PlatformTargetSpec {
            platform,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            turn_down_only: true,
            tolerance_lu: 1.0,
            default_codec: LossyCodecKind::Opus128,
        },
        DeliveryPlatform::EbuR128Broadcast => PlatformTargetSpec {
            platform,
            target_lufs: -23.0,
            true_peak_ceiling_dbtp: -1.0,
            turn_down_only: false,
            tolerance_lu: 0.5,
            default_codec: LossyCodecKind::LosslessPcm,
        },
        DeliveryPlatform::ClubCd => PlatformTargetSpec {
            platform,
            target_lufs: -9.0,
            true_peak_ceiling_dbtp: -0.3,
            turn_down_only: false,
            tolerance_lu: 1.5,
            default_codec: LossyCodecKind::Mp3320,
        },
    }
}

pub fn compute_platform_normalization_gain_db(
    platform: DeliveryPlatform,
    measured_lufs: f64,
    true_peak_dbtp: Option<f64>,
) -> f64 {
    if !measured_lufs.is_finite() || measured_lufs <= -70.0 {
        return 0.0;
    }
    let spec = platform_target_spec(platform);
    if platform == DeliveryPlatform::ClubCd {
        return 0.0;
    }
    let raw_delta = (spec.target_lufs - measured_lufs).clamp(-24.0, 24.0);
    if spec.turn_down_only {
        return raw_delta.min(0.0);
    }
    if raw_delta > 0.0
        && matches!(
            platform,
            DeliveryPlatform::Spotify | DeliveryPlatform::AppleMusic
        )
        && let Some(tp) = true_peak_dbtp
        && tp.is_finite()
    {
        let headroom = (spec.true_peak_ceiling_dbtp - tp).max(0.0);
        return raw_delta.min(headroom);
    }
    raw_delta
}
