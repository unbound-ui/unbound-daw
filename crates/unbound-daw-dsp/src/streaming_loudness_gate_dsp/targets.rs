pub const ALL_STREAMING_PLATFORM_TARGETS: [StreamingPlatformTarget; 8] = [
    StreamingPlatformTarget::SpotifyStandard,
    StreamingPlatformTarget::SpotifyLoud,
    StreamingPlatformTarget::AppleMusicSoundCheck,
    StreamingPlatformTarget::YouTubeMusic,
    StreamingPlatformTarget::TidalHifi,
    StreamingPlatformTarget::AmazonMusic,
    StreamingPlatformTarget::EbuR128Broadcast,
    StreamingPlatformTarget::AtscA85Broadcast,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum StreamingPlatformTarget {
    SpotifyStandard,
    SpotifyLoud,
    AppleMusicSoundCheck,
    YouTubeMusic,
    TidalHifi,
    AmazonMusic,
    EbuR128Broadcast,
    AtscA85Broadcast,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformLoudnessSpec {
    pub target: StreamingPlatformTarget,
    pub target_lufs: f32,
    pub max_true_peak_dbtp: f32,
    pub max_lra_lu: f32,
    pub penalize_over_loudness: bool,
    pub boost_under_loudness: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformNormalizationOutcome {
    pub target: StreamingPlatformTarget,
    pub gain_adjustment_db: f32,
    pub projected_lufs: f32,
    pub projected_true_peak_dbtp: f32,
    pub passes_true_peak: bool,
    pub passes_lra: bool,
    pub dynamic_penalty_applied: bool,
}

pub fn platform_spec(target: StreamingPlatformTarget) -> PlatformLoudnessSpec {
    match target {
        StreamingPlatformTarget::SpotifyStandard => PlatformLoudnessSpec {
            target,
            target_lufs: -14.0,
            max_true_peak_dbtp: -1.0,
            max_lra_lu: 14.0,
            penalize_over_loudness: true,
            boost_under_loudness: true,
        },
        StreamingPlatformTarget::SpotifyLoud => PlatformLoudnessSpec {
            target,
            target_lufs: -11.0,
            max_true_peak_dbtp: -2.0,
            max_lra_lu: 12.0,
            penalize_over_loudness: true,
            boost_under_loudness: true,
        },
        StreamingPlatformTarget::AppleMusicSoundCheck => PlatformLoudnessSpec {
            target,
            target_lufs: -16.0,
            max_true_peak_dbtp: -1.0,
            max_lra_lu: 16.0,
            penalize_over_loudness: true,
            boost_under_loudness: false,
        },
        StreamingPlatformTarget::YouTubeMusic => PlatformLoudnessSpec {
            target,
            target_lufs: -14.0,
            max_true_peak_dbtp: -1.0,
            max_lra_lu: 15.0,
            penalize_over_loudness: true,
            boost_under_loudness: false,
        },
        StreamingPlatformTarget::TidalHifi => PlatformLoudnessSpec {
            target,
            target_lufs: -14.0,
            max_true_peak_dbtp: -1.0,
            max_lra_lu: 16.0,
            penalize_over_loudness: true,
            boost_under_loudness: false,
        },
        StreamingPlatformTarget::AmazonMusic => PlatformLoudnessSpec {
            target,
            target_lufs: -14.0,
            max_true_peak_dbtp: -2.0,
            max_lra_lu: 15.0,
            penalize_over_loudness: true,
            boost_under_loudness: false,
        },
        StreamingPlatformTarget::EbuR128Broadcast => PlatformLoudnessSpec {
            target,
            target_lufs: -23.0,
            max_true_peak_dbtp: -1.0,
            max_lra_lu: 20.0,
            penalize_over_loudness: true,
            boost_under_loudness: true,
        },
        StreamingPlatformTarget::AtscA85Broadcast => PlatformLoudnessSpec {
            target,
            target_lufs: -24.0,
            max_true_peak_dbtp: -2.0,
            max_lra_lu: 18.0,
            penalize_over_loudness: true,
            boost_under_loudness: true,
        },
    }
}

pub fn platform_label_zh(target: StreamingPlatformTarget) -> &'static str {
    match target {
        StreamingPlatformTarget::SpotifyStandard => "Spotify 标准模式",
        StreamingPlatformTarget::SpotifyLoud => "Spotify 高响度模式",
        StreamingPlatformTarget::AppleMusicSoundCheck => "Apple Music 音量平衡",
        StreamingPlatformTarget::YouTubeMusic => "YouTube Music",
        StreamingPlatformTarget::TidalHifi => "Tidal HiFi",
        StreamingPlatformTarget::AmazonMusic => "Amazon Music",
        StreamingPlatformTarget::EbuR128Broadcast => "EBU R128 广播标准",
        StreamingPlatformTarget::AtscA85Broadcast => "ATSC A/85 广播标准",
    }
}

pub fn evaluate_platform_outcome(
    spec: PlatformLoudnessSpec,
    integrated_lufs: f32,
    true_peak_dbtp: f32,
    lra_lu: f32,
) -> PlatformNormalizationOutcome {
    let raw_gain_db = if integrated_lufs.is_finite() {
        spec.target_lufs - integrated_lufs
    } else {
        0.0
    };
    let gain_adjustment_db = if raw_gain_db < 0.0 {
        if spec.penalize_over_loudness {
            raw_gain_db
        } else {
            0.0
        }
    } else if raw_gain_db > 0.0 {
        if spec.boost_under_loudness {
            let max_headroom = spec.max_true_peak_dbtp - true_peak_dbtp;
            if max_headroom.is_finite() && max_headroom < raw_gain_db {
                max_headroom.max(0.0)
            } else {
                raw_gain_db
            }
        } else {
            0.0
        }
    } else {
        0.0
    };
    let projected_lufs = if integrated_lufs.is_finite() {
        integrated_lufs + gain_adjustment_db
    } else {
        integrated_lufs
    };
    let projected_true_peak_dbtp = if true_peak_dbtp.is_finite() {
        true_peak_dbtp + gain_adjustment_db
    } else {
        true_peak_dbtp
    };
    let dynamic_penalty_applied = gain_adjustment_db < -0.05;
    let passes_true_peak = projected_true_peak_dbtp <= spec.max_true_peak_dbtp + 0.05;
    let passes_lra = lra_lu <= spec.max_lra_lu + 0.05;
    PlatformNormalizationOutcome {
        target: spec.target,
        gain_adjustment_db,
        projected_lufs,
        projected_true_peak_dbtp,
        passes_true_peak,
        passes_lra,
        dynamic_penalty_applied,
    }
}
