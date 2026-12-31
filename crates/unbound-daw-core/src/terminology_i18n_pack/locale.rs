use crate::terminology_i18n_pack::I18nError;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub enum LocaleTag {
    #[default]
    ZhCn,
    ZhTw,
    EnUs,
    JaJp,
    DeDe,
}

impl LocaleTag {
    pub const ALL: [Self; 5] = [Self::ZhCn, Self::ZhTw, Self::EnUs, Self::JaJp, Self::DeDe];

    pub const fn as_bcp47(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::ZhTw => "zh-TW",
            Self::EnUs => "en-US",
            Self::JaJp => "ja-JP",
            Self::DeDe => "de-DE",
        }
    }

    pub fn parse_bcp47(raw: &str) -> Result<Self, I18nError> {
        match raw.trim() {
            "zh-CN" | "zh_CN" | "zh-cn" => Ok(Self::ZhCn),
            "zh-TW" | "zh_TW" | "zh-tw" => Ok(Self::ZhTw),
            "en-US" | "en_US" | "en-us" => Ok(Self::EnUs),
            "ja-JP" | "ja_JP" | "ja-jp" => Ok(Self::JaJp),
            "de-DE" | "de_DE" | "de-de" => Ok(Self::DeDe),
            other => Err(I18nError::InvalidLocaleTag(other.to_owned())),
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::ZhCn => "简体中文",
            Self::ZhTw => "繁體中文",
            Self::EnUs => "英语（美国）",
            Self::JaJp => "日语",
            Self::DeDe => "德语",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum TermDomain {
    Transport,
    Mixer,
    Automation,
    Midi,
    Synthesis,
    SpatialAudio,
    Mastering,
    Education,
}

impl TermDomain {
    pub const ALL: [Self; 8] = [
        Self::Transport,
        Self::Mixer,
        Self::Automation,
        Self::Midi,
        Self::Synthesis,
        Self::SpatialAudio,
        Self::Mastering,
        Self::Education,
    ];

    pub const fn as_code(self) -> &'static str {
        match self {
            Self::Transport => "transport",
            Self::Mixer => "mixer",
            Self::Automation => "automation",
            Self::Midi => "midi",
            Self::Synthesis => "synthesis",
            Self::SpatialAudio => "spatial_audio",
            Self::Mastering => "mastering",
            Self::Education => "education",
        }
    }

    pub fn parse_code(raw: &str) -> Result<Self, I18nError> {
        match raw.trim() {
            "transport" => Ok(Self::Transport),
            "mixer" => Ok(Self::Mixer),
            "automation" => Ok(Self::Automation),
            "midi" => Ok(Self::Midi),
            "synthesis" => Ok(Self::Synthesis),
            "spatial_audio" => Ok(Self::SpatialAudio),
            "mastering" => Ok(Self::Mastering),
            "education" => Ok(Self::Education),
            other => Err(I18nError::InvalidDomainCode(other.to_owned())),
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Transport => "走带控制",
            Self::Mixer => "调音台",
            Self::Automation => "自动化",
            Self::Midi => "MIDI 编曲",
            Self::Synthesis => "合成器",
            Self::SpatialAudio => "空间音频",
            Self::Mastering => "母带处理",
            Self::Education => "教学互动",
        }
    }
}

pub fn fallback_chain_for(locale: LocaleTag) -> Vec<LocaleTag> {
    match locale {
        LocaleTag::ZhCn => vec![LocaleTag::ZhCn, LocaleTag::EnUs],
        LocaleTag::ZhTw => vec![LocaleTag::ZhTw, LocaleTag::ZhCn, LocaleTag::EnUs],
        LocaleTag::EnUs => vec![LocaleTag::EnUs, LocaleTag::ZhCn],
        LocaleTag::JaJp => vec![LocaleTag::JaJp, LocaleTag::EnUs, LocaleTag::ZhCn],
        LocaleTag::DeDe => vec![LocaleTag::DeDe, LocaleTag::EnUs, LocaleTag::ZhCn],
    }
}
