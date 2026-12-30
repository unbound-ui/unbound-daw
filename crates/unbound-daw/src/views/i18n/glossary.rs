use crate::views::i18n::keys::MessageKey;
use crate::views::i18n::locale::Locale;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlossaryCategory {
    Transport,
    Track,
    Mixer,
    Mastering,
    Hardware,
    Appearance,
}

impl GlossaryCategory {
    pub const ALL: &'static [Self] = &[
        Self::Transport,
        Self::Track,
        Self::Mixer,
        Self::Mastering,
        Self::Hardware,
        Self::Appearance,
    ];

    pub const fn label_key(self) -> MessageKey {
        match self {
            Self::Transport => MessageKey::I18nCategoryTransport,
            Self::Track => MessageKey::I18nCategoryTrack,
            Self::Mixer => MessageKey::I18nCategoryMixer,
            Self::Mastering => MessageKey::I18nCategoryMastering,
            Self::Hardware => MessageKey::I18nCategoryHardware,
            Self::Appearance => MessageKey::I18nCategoryAppearance,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlossaryEntry {
    pub id: &'static str,
    pub category: GlossaryCategory,
    pub zh_cn: &'static str,
    pub en_us: &'static str,
    pub unit_or_standard: &'static str,
}

impl GlossaryEntry {
    pub const fn term_for(self, locale: Locale) -> &'static str {
        match locale {
            Locale::ZhCn => self.zh_cn,
            Locale::EnUs => self.en_us,
        }
    }

    pub const fn counterpart_for(self, locale: Locale) -> &'static str {
        match locale {
            Locale::ZhCn => self.en_us,
            Locale::EnUs => self.zh_cn,
        }
    }
}

pub const AUDIO_GLOSSARY: &[GlossaryEntry] = &[
    GlossaryEntry {
        id: "tempo_bpm",
        category: GlossaryCategory::Transport,
        zh_cn: "速度 (BPM)",
        en_us: "Tempo (BPM)",
        unit_or_standard: "120 BPM · 4/4",
    },
    GlossaryEntry {
        id: "time_signature",
        category: GlossaryCategory::Transport,
        zh_cn: "拍号",
        en_us: "Time Signature",
        unit_or_standard: "4/4",
    },
    GlossaryEntry {
        id: "metronome",
        category: GlossaryCategory::Transport,
        zh_cn: "节拍器",
        en_us: "Metronome",
        unit_or_standard: "预备拍 / Count-In",
    },
    GlossaryEntry {
        id: "quantize",
        category: GlossaryCategory::Transport,
        zh_cn: "量化",
        en_us: "Quantize",
        unit_or_standard: "1/16",
    },
    GlossaryEntry {
        id: "track",
        category: GlossaryCategory::Track,
        zh_cn: "轨道",
        en_us: "Track",
        unit_or_standard: "统一称谓",
    },
    GlossaryEntry {
        id: "audio_track",
        category: GlossaryCategory::Track,
        zh_cn: "音频轨道",
        en_us: "Audio Track",
        unit_or_standard: "PCM",
    },
    GlossaryEntry {
        id: "instrument_track",
        category: GlossaryCategory::Track,
        zh_cn: "乐器轨道",
        en_us: "Instrument Track",
        unit_or_standard: "MIDI",
    },
    GlossaryEntry {
        id: "bus_track",
        category: GlossaryCategory::Track,
        zh_cn: "总线轨道",
        en_us: "Bus Track",
        unit_or_standard: "Stereo Bus",
    },
    GlossaryEntry {
        id: "freeze_track",
        category: GlossaryCategory::Track,
        zh_cn: "冻结轨道",
        en_us: "Freeze Track",
        unit_or_standard: "WAV 32-bit Float",
    },
    GlossaryEntry {
        id: "clip",
        category: GlossaryCategory::Track,
        zh_cn: "片段",
        en_us: "Clip",
        unit_or_standard: "Timeline / Session",
    },
    GlossaryEntry {
        id: "gain",
        category: GlossaryCategory::Mixer,
        zh_cn: "增益",
        en_us: "Gain",
        unit_or_standard: "dB",
    },
    GlossaryEntry {
        id: "pan",
        category: GlossaryCategory::Mixer,
        zh_cn: "声像",
        en_us: "Pan",
        unit_or_standard: "L / C / R",
    },
    GlossaryEntry {
        id: "sidechain",
        category: GlossaryCategory::Mixer,
        zh_cn: "侧链",
        en_us: "Sidechain",
        unit_or_standard: "Key Input",
    },
    GlossaryEntry {
        id: "dry_wet",
        category: GlossaryCategory::Mixer,
        zh_cn: "干湿比",
        en_us: "Dry/Wet",
        unit_or_standard: "0% - 100%",
    },
    GlossaryEntry {
        id: "send_return",
        category: GlossaryCategory::Mixer,
        zh_cn: "发送 / 返回",
        en_us: "Send / Return",
        unit_or_standard: "Aux",
    },
    GlossaryEntry {
        id: "vca_group",
        category: GlossaryCategory::Mixer,
        zh_cn: "压控编组",
        en_us: "VCA Group",
        unit_or_standard: "dB Offset",
    },
    GlossaryEntry {
        id: "integrated_loudness",
        category: GlossaryCategory::Mastering,
        zh_cn: "综合响度",
        en_us: "Integrated Loudness",
        unit_or_standard: "-14.0 LUFS",
    },
    GlossaryEntry {
        id: "true_peak_ceiling",
        category: GlossaryCategory::Mastering,
        zh_cn: "真峰值上限",
        en_us: "True Peak Ceiling",
        unit_or_standard: "-1.0 dBTP",
    },
    GlossaryEntry {
        id: "dynamic_range",
        category: GlossaryCategory::Mastering,
        zh_cn: "动态范围",
        en_us: "Dynamic Range",
        unit_or_standard: "LU",
    },
    GlossaryEntry {
        id: "wav_24bit",
        category: GlossaryCategory::Mastering,
        zh_cn: "WAV 24-bit",
        en_us: "WAV 24-bit",
        unit_or_standard: "48.0 kHz",
    },
    GlossaryEntry {
        id: "flac_24bit",
        category: GlossaryCategory::Mastering,
        zh_cn: "FLAC 24-bit",
        en_us: "FLAC 24-bit",
        unit_or_standard: "Lossless",
    },
    GlossaryEntry {
        id: "sample_rate",
        category: GlossaryCategory::Hardware,
        zh_cn: "采样率",
        en_us: "Sample Rate",
        unit_or_standard: "48.0 kHz",
    },
    GlossaryEntry {
        id: "round_trip_latency",
        category: GlossaryCategory::Hardware,
        zh_cn: "往返延迟",
        en_us: "Round-Trip Latency",
        unit_or_standard: "10.7 ms",
    },
    GlossaryEntry {
        id: "calibration_tone",
        category: GlossaryCategory::Hardware,
        zh_cn: "校准测试音",
        en_us: "Calibration Test Tone",
        unit_or_standard: "440 Hz · -12.0 dB",
    },
    GlossaryEntry {
        id: "theme_dark",
        category: GlossaryCategory::Appearance,
        zh_cn: "深色",
        en_us: "Dark",
        unit_or_standard: "Theme",
    },
    GlossaryEntry {
        id: "theme_light",
        category: GlossaryCategory::Appearance,
        zh_cn: "浅色",
        en_us: "Light",
        unit_or_standard: "Theme",
    },
    GlossaryEntry {
        id: "theme_high_contrast",
        category: GlossaryCategory::Appearance,
        zh_cn: "高对比度",
        en_us: "High Contrast",
        unit_or_standard: "7:1",
    },
    GlossaryEntry {
        id: "theme_warm_analog",
        category: GlossaryCategory::Appearance,
        zh_cn: "暖色模拟",
        en_us: "Warm Analog",
        unit_or_standard: "Theme",
    },
];

pub fn glossary_for_category(category: Option<GlossaryCategory>) -> Vec<GlossaryEntry> {
    match category {
        Some(target) => AUDIO_GLOSSARY
            .iter()
            .copied()
            .filter(|entry| entry.category == target)
            .collect(),
        None => AUDIO_GLOSSARY.to_vec(),
    }
}

pub fn search_glossary(query: &str) -> Vec<GlossaryEntry> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return AUDIO_GLOSSARY.to_vec();
    }
    AUDIO_GLOSSARY
        .iter()
        .copied()
        .filter(|entry| {
            entry.id.to_ascii_lowercase().contains(&needle)
                || entry.zh_cn.to_ascii_lowercase().contains(&needle)
                || entry.en_us.to_ascii_lowercase().contains(&needle)
                || entry
                    .unit_or_standard
                    .to_ascii_lowercase()
                    .contains(&needle)
        })
        .collect()
}
