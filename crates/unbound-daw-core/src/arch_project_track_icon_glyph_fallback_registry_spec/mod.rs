use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const HOST_SCHEMA_MAJOR: u16 = 2;
const HOST_SCHEMA_MINOR: u16 = 4;
const HOST_SCHEMA_PATCH: u16 = 0;
const DEFAULT_MAX_FALLBACK_DEPTH: usize = 16;
const DEFAULT_MIN_UI_CONTRAST: f64 = 3.0;
const DEFAULT_MIN_MICRO_CONTRAST: f64 = 4.5;
const DEFAULT_MIN_AAA_CONTRAST: f64 = 7.0;
const ULTIMATE_FALLBACK_GLYPH: &str = "track.fallback.generic";

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    EmptyIdentifier {
        field: String,
    },
    InvalidIdentifierChar {
        field: String,
        value: String,
    },
    PackAlreadyRegistered {
        pack_id: String,
    },
    PackNotFound {
        pack_id: String,
    },
    CannotRemoveBuiltInPack {
        pack_id: String,
    },
    IncompatiblePackVersion {
        pack_id: String,
        reason: String,
    },
    DuplicateGlyphId {
        pack_id: String,
        glyph_id: String,
    },
    GlyphNotFound {
        glyph_id: String,
    },
    InvalidGlyphBounds {
        glyph_id: String,
        reason: String,
    },
    InvalidOpticalSize {
        glyph_id: String,
        size_px: u16,
    },
    EmptyVectorPayload {
        glyph_id: String,
    },
    AliasCycleDetected {
        chain: Vec<String>,
    },
    FallbackDepthExceeded {
        max_depth: usize,
        glyph_id: String,
    },
    InvalidSignatureLength {
        expected: usize,
        actual: usize,
    },
    InvalidSignatureHex {
        value: String,
    },
    SignatureMismatch {
        pack_id: String,
        expected: String,
        actual: String,
    },
    EmptySigningKey {
        pack_id: String,
    },
    InvalidContrastThreshold {
        value: String,
    },
    ManifestValidationFailed {
        pack_id: String,
        issues: Vec<String>,
    },
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段“{field}”不能为空。")
            }
            Self::InvalidIdentifierChar { field, value } => {
                write!(f, "字段“{field}”包含非法字符：{value}。")
            }
            Self::PackAlreadyRegistered { pack_id } => {
                write!(f, "图标包“{pack_id}”已存在，不能重复注册。")
            }
            Self::PackNotFound { pack_id } => {
                write!(f, "未找到指定图标包“{pack_id}”。")
            }
            Self::CannotRemoveBuiltInPack { pack_id } => {
                write!(f, "内置图标包“{pack_id}”不允许移除。")
            }
            Self::IncompatiblePackVersion { pack_id, reason } => {
                write!(f, "图标包“{pack_id}”版本不兼容：{reason}。")
            }
            Self::DuplicateGlyphId { pack_id, glyph_id } => {
                write!(f, "图标包“{pack_id}”内存在重复字形标识“{glyph_id}”。")
            }
            Self::GlyphNotFound { glyph_id } => {
                write!(f, "未找到字形“{glyph_id}”。")
            }
            Self::InvalidGlyphBounds { glyph_id, reason } => {
                write!(f, "字形“{glyph_id}”视口边界无效：{reason}。")
            }
            Self::InvalidOpticalSize { glyph_id, size_px } => {
                write!(f, "字形“{glyph_id}”包含非法光学尺寸：{size_px}px。")
            }
            Self::EmptyVectorPayload { glyph_id } => {
                write!(f, "字形“{glyph_id}”缺少有效矢量路径数据。")
            }
            Self::AliasCycleDetected { chain } => {
                write!(f, "检测到字形别名循环引用：{}。", chain.join(" -> "))
            }
            Self::FallbackDepthExceeded {
                max_depth,
                glyph_id,
            } => {
                write!(f, "字形“{glyph_id}”回退链路超过最大深度 {max_depth}。")
            }
            Self::InvalidSignatureLength { expected, actual } => {
                write!(
                    f,
                    "清单签名长度无效：期望 {expected} 位十六进制字符，实际 {actual} 位。"
                )
            }
            Self::InvalidSignatureHex { value } => {
                write!(f, "清单签名包含非十六进制字符：{value}。")
            }
            Self::SignatureMismatch {
                pack_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "图标包“{pack_id}”清单签名校验失败：期望 {expected}，实际 {actual}。"
                )
            }
            Self::EmptySigningKey { pack_id } => {
                write!(f, "图标包“{pack_id}”签名密钥不能为空。")
            }
            Self::InvalidContrastThreshold { value } => {
                write!(
                    f,
                    "主题对比度阈值无效：{value}（必须为大于 1.0 且不大于 21.0 的有限值）。"
                )
            }
            Self::ManifestValidationFailed { pack_id, issues } => {
                write!(
                    f,
                    "图标包“{pack_id}”清单校验未通过：{}。",
                    issues.join("；")
                )
            }
        }
    }
}

impl Error for RegistryError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackId(String);

impl PackId {
    pub fn new(raw: &str) -> Result<Self, RegistryError> {
        validate_identifier("pack_id", raw)?;
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GlyphId(String);

impl GlyphId {
    pub fn new(raw: &str) -> Result<Self, RegistryError> {
        validate_identifier("glyph_id", raw)?;
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for GlyphId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThemeId(String);

impl ThemeId {
    pub fn new(raw: &str) -> Result<Self, RegistryError> {
        validate_identifier("theme_id", raw)?;
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ThemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn validate_identifier(field: &str, raw: &str) -> Result<(), RegistryError> {
    if raw.is_empty() {
        return Err(RegistryError::EmptyIdentifier {
            field: field.to_owned(),
        });
    }
    let valid = raw
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-');
    if !valid {
        return Err(RegistryError::InvalidIdentifierChar {
            field: field.to_owned(),
            value: raw.to_owned(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl PackVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn canonical(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl fmt::Display for PackVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionRange {
    pub min_inclusive: PackVersion,
    pub max_exclusive: Option<PackVersion>,
}

impl VersionRange {
    pub fn new(min_inclusive: PackVersion, max_exclusive: Option<PackVersion>) -> Self {
        Self {
            min_inclusive,
            max_exclusive,
        }
    }

    pub fn contains(&self, version: PackVersion) -> bool {
        if version < self.min_inclusive {
            return false;
        }
        if let Some(upper) = self.max_exclusive {
            return version < upper;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PackSource {
    BuiltIn,
    TeamShared,
    UserLocal,
    ThirdParty,
}

impl PackSource {
    pub fn default_priority(&self) -> i32 {
        match self {
            Self::BuiltIn => 0,
            Self::ThirdParty => 100,
            Self::TeamShared => 200,
            Self::UserLocal => 300,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::BuiltIn => "内置官方",
            Self::TeamShared => "团队共享",
            Self::UserLocal => "用户本地",
            Self::ThirdParty => "第三方扩展",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompatibilityStatus {
    Compatible,
    CompatibleWithWarning {
        warning_zh: String,
    },
    IncompatibleMajor {
        pack_major: u16,
        host_major: u16,
    },
    HostTooOld {
        required_min: PackVersion,
        host: PackVersion,
    },
    HostTooNew {
        max_exclusive: PackVersion,
        host: PackVersion,
    },
    SchemaMismatch {
        pack_schema: u16,
        host_schema: u16,
    },
}

impl CompatibilityStatus {
    pub fn is_usable(&self) -> bool {
        matches!(self, Self::Compatible | Self::CompatibleWithWarning { .. })
    }

    pub fn summary_zh(&self) -> String {
        match self {
            Self::Compatible => "完全兼容".to_owned(),
            Self::CompatibleWithWarning { warning_zh } => format!("兼容（提示：{warning_zh}）"),
            Self::IncompatibleMajor {
                pack_major,
                host_major,
            } => format!("主版本不兼容（图标包 v{pack_major}.x，宿主 v{host_major}.x）"),
            Self::HostTooOld { required_min, host } => {
                format!("宿主版本过低（需要 >= {required_min}，当前 {host}）")
            }
            Self::HostTooNew {
                max_exclusive,
                host,
            } => format!("宿主版本过高（需要 < {max_exclusive}，当前 {host}）"),
            Self::SchemaMismatch {
                pack_schema,
                host_schema,
            } => format!(
                "清单结构版本不匹配（图标包 schema {pack_schema}，宿主 schema {host_schema}）"
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentFamily {
    GenericTrack,
    GenericInstrument,
    Audio,
    Midi,
    Vocal,
    LeadVocal,
    BackingVocal,
    Rhythm,
    Drums,
    Kick,
    Snare,
    HiHat,
    Percussion,
    Bass,
    SynthBass,
    ElectricBass,
    Guitar,
    AcousticGuitar,
    ElectricGuitar,
    Keys,
    Piano,
    ElectricPiano,
    Organ,
    Synth,
    SynthPad,
    SynthLead,
    Orchestral,
    Strings,
    Violin,
    Cello,
    Brass,
    Woodwinds,
    Sampler,
    Effects,
    Bus,
    Master,
    Automation,
}

impl InstrumentFamily {
    pub fn parent(&self) -> Option<Self> {
        match self {
            Self::GenericTrack => None,
            Self::GenericInstrument => Some(Self::GenericTrack),
            Self::Audio => Some(Self::GenericTrack),
            Self::Midi => Some(Self::GenericTrack),
            Self::Vocal => Some(Self::GenericInstrument),
            Self::LeadVocal => Some(Self::Vocal),
            Self::BackingVocal => Some(Self::Vocal),
            Self::Rhythm => Some(Self::GenericInstrument),
            Self::Drums => Some(Self::Rhythm),
            Self::Kick => Some(Self::Drums),
            Self::Snare => Some(Self::Drums),
            Self::HiHat => Some(Self::Drums),
            Self::Percussion => Some(Self::Rhythm),
            Self::Bass => Some(Self::GenericInstrument),
            Self::SynthBass => Some(Self::Bass),
            Self::ElectricBass => Some(Self::Bass),
            Self::Guitar => Some(Self::GenericInstrument),
            Self::AcousticGuitar => Some(Self::Guitar),
            Self::ElectricGuitar => Some(Self::Guitar),
            Self::Keys => Some(Self::GenericInstrument),
            Self::Piano => Some(Self::Keys),
            Self::ElectricPiano => Some(Self::Keys),
            Self::Organ => Some(Self::Keys),
            Self::Synth => Some(Self::Keys),
            Self::SynthPad => Some(Self::Synth),
            Self::SynthLead => Some(Self::Synth),
            Self::Orchestral => Some(Self::GenericInstrument),
            Self::Strings => Some(Self::Orchestral),
            Self::Violin => Some(Self::Strings),
            Self::Cello => Some(Self::Strings),
            Self::Brass => Some(Self::Orchestral),
            Self::Woodwinds => Some(Self::Orchestral),
            Self::Sampler => Some(Self::GenericInstrument),
            Self::Effects => Some(Self::GenericTrack),
            Self::Bus => Some(Self::GenericTrack),
            Self::Master => Some(Self::Bus),
            Self::Automation => Some(Self::GenericTrack),
        }
    }

    pub fn canonical_glyph_key(&self) -> &'static str {
        match self {
            Self::GenericTrack => ULTIMATE_FALLBACK_GLYPH,
            Self::GenericInstrument => "track.instrument.generic",
            Self::Audio => "track.audio.wave",
            Self::Midi => "track.midi.din",
            Self::Vocal => "track.vocal.mic",
            Self::LeadVocal => "track.vocal.lead",
            Self::BackingVocal => "track.vocal.backing",
            Self::Rhythm => "track.rhythm.pulse",
            Self::Drums => "track.drums.kit",
            Self::Kick => "track.drums.kick",
            Self::Snare => "track.drums.snare",
            Self::HiHat => "track.drums.hihat",
            Self::Percussion => "track.percussion.shaker",
            Self::Bass => "track.bass.generic",
            Self::SynthBass => "track.bass.synth",
            Self::ElectricBass => "track.bass.electric",
            Self::Guitar => "track.guitar.generic",
            Self::AcousticGuitar => "track.guitar.acoustic",
            Self::ElectricGuitar => "track.guitar.electric",
            Self::Keys => "track.keys.generic",
            Self::Piano => "track.keys.piano",
            Self::ElectricPiano => "track.keys.epiano",
            Self::Organ => "track.keys.organ",
            Self::Synth => "track.synth.osc",
            Self::SynthPad => "track.synth.pad",
            Self::SynthLead => "track.synth.lead",
            Self::Orchestral => "track.orchestral.score",
            Self::Strings => "track.strings.section",
            Self::Violin => "track.strings.violin",
            Self::Cello => "track.strings.cello",
            Self::Brass => "track.brass.horn",
            Self::Woodwinds => "track.woodwinds.flute",
            Self::Sampler => "track.sampler.pads",
            Self::Effects => "track.effects.spark",
            Self::Bus => "track.bus.route",
            Self::Master => "track.master.fader",
            Self::Automation => "track.automation.curve",
        }
    }

    pub fn display_name_zh(&self) -> &'static str {
        match self {
            Self::GenericTrack => "通用轨道",
            Self::GenericInstrument => "通用乐器",
            Self::Audio => "音频轨",
            Self::Midi => "MIDI 轨",
            Self::Vocal => "人声",
            Self::LeadVocal => "主唱人声",
            Self::BackingVocal => "和声人声",
            Self::Rhythm => "节奏组",
            Self::Drums => "架子鼓",
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::Percussion => "打击乐",
            Self::Bass => "贝斯",
            Self::SynthBass => "合成贝斯",
            Self::ElectricBass => "电贝斯",
            Self::Guitar => "吉他",
            Self::AcousticGuitar => "木吉他",
            Self::ElectricGuitar => "电吉他",
            Self::Keys => "键盘",
            Self::Piano => "钢琴",
            Self::ElectricPiano => "电钢琴",
            Self::Organ => "风琴",
            Self::Synth => "合成器",
            Self::SynthPad => "合成铺底",
            Self::SynthLead => "合成主音",
            Self::Orchestral => "管弦乐",
            Self::Strings => "弦乐组",
            Self::Violin => "小提琴",
            Self::Cello => "大提琴",
            Self::Brass => "铜管组",
            Self::Woodwinds => "木管组",
            Self::Sampler => "采样器",
            Self::Effects => "效果器轨",
            Self::Bus => "总线轨",
            Self::Master => "主输出轨",
            Self::Automation => "自动化轨",
        }
    }

    pub fn fallback_chain(&self) -> Vec<InstrumentFamily> {
        let mut chain = Vec::new();
        let mut current = Some(*self);
        let mut visited = BTreeSet::new();
        while let Some(fam) = current {
            if !visited.insert(fam) {
                break;
            }
            chain.push(fam);
            current = fam.parent();
        }
        chain
    }

    pub fn all_built_in() -> Vec<InstrumentFamily> {
        vec![
            Self::GenericTrack,
            Self::GenericInstrument,
            Self::Audio,
            Self::Midi,
            Self::Vocal,
            Self::LeadVocal,
            Self::BackingVocal,
            Self::Rhythm,
            Self::Drums,
            Self::Kick,
            Self::Snare,
            Self::HiHat,
            Self::Percussion,
            Self::Bass,
            Self::SynthBass,
            Self::ElectricBass,
            Self::Guitar,
            Self::AcousticGuitar,
            Self::ElectricGuitar,
            Self::Keys,
            Self::Piano,
            Self::ElectricPiano,
            Self::Organ,
            Self::Synth,
            Self::SynthPad,
            Self::SynthLead,
            Self::Orchestral,
            Self::Strings,
            Self::Violin,
            Self::Cello,
            Self::Brass,
            Self::Woodwinds,
            Self::Sampler,
            Self::Effects,
            Self::Bus,
            Self::Master,
            Self::Automation,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphBounds {
    pub width: u16,
    pub height: u16,
    pub baseline_y: u16,
}

impl GlyphBounds {
    pub fn square(size: u16) -> Self {
        Self {
            width: size,
            height: size,
            baseline_y: size,
        }
    }

    pub fn validate(&self, glyph_id: &str) -> Result<(), RegistryError> {
        if self.width == 0 || self.height == 0 {
            return Err(RegistryError::InvalidGlyphBounds {
                glyph_id: glyph_id.to_owned(),
                reason: "宽高必须大于 0".to_owned(),
            });
        }
        if self.baseline_y > self.height {
            return Err(RegistryError::InvalidGlyphBounds {
                glyph_id: glyph_id.to_owned(),
                reason: "基线偏移超出视口高度".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlyphRole {
    TrackIcon,
    CategoryBadge,
    MixerHeader,
    InspectorAccent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconGlyphEntry {
    pub id: GlyphId,
    pub family: InstrumentFamily,
    pub display_name: String,
    pub bounds: GlyphBounds,
    pub optical_sizes_px: BTreeSet<u16>,
    pub scalable: bool,
    pub role: GlyphRole,
    pub monochrome_preferred: bool,
    pub vector_path_digest: String,
    pub tags: BTreeSet<String>,
}

impl IconGlyphEntry {
    pub fn new(
        id: GlyphId,
        family: InstrumentFamily,
        display_name: &str,
        bounds: GlyphBounds,
        optical_sizes_px: BTreeSet<u16>,
        scalable: bool,
        role: GlyphRole,
        monochrome_preferred: bool,
        vector_path: &str,
        tags: BTreeSet<String>,
    ) -> Result<Self, RegistryError> {
        bounds.validate(id.as_str())?;
        if vector_path.trim().is_empty() {
            return Err(RegistryError::EmptyVectorPayload {
                glyph_id: id.to_string(),
            });
        }
        for &size_px in &optical_sizes_px {
            if !(8..=512).contains(&size_px) {
                return Err(RegistryError::InvalidOpticalSize {
                    glyph_id: id.to_string(),
                    size_px,
                });
            }
        }
        let vector_path_digest = sha256_hex(vector_path.as_bytes());
        Ok(Self {
            id,
            family,
            display_name: display_name.to_owned(),
            bounds,
            optical_sizes_px,
            scalable,
            role,
            monochrome_preferred,
            vector_path_digest,
            tags,
        })
    }

    pub fn supports_size(&self, requested_px: u16) -> bool {
        if self.optical_sizes_px.is_empty() || self.optical_sizes_px.contains(&requested_px) {
            return true;
        }
        self.scalable
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconPackManifest {
    pub id: PackId,
    pub display_name: String,
    pub author: String,
    pub version: PackVersion,
    pub schema_version: u16,
    pub host_range: VersionRange,
    pub source: PackSource,
    pub priority: i32,
    pub enabled: bool,
    pub glyphs: BTreeMap<GlyphId, IconGlyphEntry>,
    pub aliases: BTreeMap<GlyphId, GlyphId>,
    pub key_id: String,
    pub signature_hex: String,
}

impl IconPackManifest {
    pub fn canonical_payload(&self) -> String {
        let mut out = String::new();
        out.push_str("UNBOUND_DAW_ICON_PACK_MANIFEST_V1\n");
        out.push_str(&format!("id={}\n", self.id));
        out.push_str(&format!("display_name={}\n", self.display_name));
        out.push_str(&format!("author={}\n", self.author));
        out.push_str(&format!("version={}\n", self.version.canonical()));
        out.push_str(&format!("schema_version={}\n", self.schema_version));
        out.push_str(&format!(
            "host_min={}\n",
            self.host_range.min_inclusive.canonical()
        ));
        let host_max = match self.host_range.max_exclusive {
            Some(v) => v.canonical(),
            None => "none".to_owned(),
        };
        out.push_str(&format!("host_max={host_max}\n"));
        out.push_str(&format!("source={:?}\n", self.source));
        out.push_str(&format!("priority={}\n", self.priority));
        out.push_str(&format!("key_id={}\n", self.key_id));
        out.push_str(&format!("glyph_count={}\n", self.glyphs.len()));
        for (gid, entry) in &self.glyphs {
            let sizes: Vec<String> = entry
                .optical_sizes_px
                .iter()
                .map(|s| s.to_string())
                .collect();
            let tags: Vec<&str> = entry.tags.iter().map(|t| t.as_str()).collect();
            out.push_str(&format!(
                "glyph={}|fam={:?}|name={}|w={}|h={}|base={}|scalable={}|mono={}|sizes={}|digest={}|tags={}\n",
                gid,
                entry.family,
                entry.display_name,
                entry.bounds.width,
                entry.bounds.height,
                entry.bounds.baseline_y,
                entry.scalable,
                entry.monochrome_preferred,
                sizes.join(","),
                entry.vector_path_digest,
                tags.join(","),
            ));
        }
        out.push_str(&format!("alias_count={}\n", self.aliases.len()));
        for (from, to) in &self.aliases {
            out.push_str(&format!("alias={from}->{to}\n"));
        }
        out
    }

    pub fn sign_with_key(&mut self, signing_key: &[u8]) -> Result<String, RegistryError> {
        if signing_key.is_empty() {
            return Err(RegistryError::EmptySigningKey {
                pack_id: self.id.to_string(),
            });
        }
        let payload = self.canonical_payload();
        let sig = hmac_sha256_hex(signing_key, payload.as_bytes());
        self.signature_hex = sig.clone();
        Ok(sig)
    }

    pub fn verify_signature(&self, signing_key: &[u8]) -> Result<(), RegistryError> {
        if signing_key.is_empty() {
            return Err(RegistryError::EmptySigningKey {
                pack_id: self.id.to_string(),
            });
        }
        if self.signature_hex.len() != 64 {
            return Err(RegistryError::InvalidSignatureLength {
                expected: 64,
                actual: self.signature_hex.len(),
            });
        }
        if !self.signature_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(RegistryError::InvalidSignatureHex {
                value: self.signature_hex.clone(),
            });
        }
        let expected = hmac_sha256_hex(signing_key, self.canonical_payload().as_bytes());
        let actual_lower = self.signature_hex.to_ascii_lowercase();
        if !constant_time_eq(expected.as_bytes(), actual_lower.as_bytes()) {
            return Err(RegistryError::SignatureMismatch {
                pack_id: self.id.to_string(),
                expected,
                actual: actual_lower,
            });
        }
        Ok(())
    }

    pub fn check_compatibility(
        &self,
        host_version: PackVersion,
        host_schema: u16,
    ) -> CompatibilityStatus {
        if self.schema_version != host_schema {
            return CompatibilityStatus::SchemaMismatch {
                pack_schema: self.schema_version,
                host_schema,
            };
        }
        if host_version < self.host_range.min_inclusive {
            return CompatibilityStatus::HostTooOld {
                required_min: self.host_range.min_inclusive,
                host: host_version,
            };
        }
        if let Some(upper) = self.host_range.max_exclusive {
            if host_version >= upper {
                return CompatibilityStatus::HostTooNew {
                    max_exclusive: upper,
                    host: host_version,
                };
            }
        }
        if self.host_range.min_inclusive.major != host_version.major
            && self.source != PackSource::BuiltIn
        {
            return CompatibilityStatus::IncompatibleMajor {
                pack_major: self.host_range.min_inclusive.major,
                host_major: host_version.major,
            };
        }
        if self.source != PackSource::BuiltIn && self.version.major == 0 {
            return CompatibilityStatus::CompatibleWithWarning {
                warning_zh: "图标包处于 0.x 预览阶段，后续更新可能调整字形命名".to_owned(),
            };
        }
        if self.host_range.min_inclusive.minor > host_version.minor {
            return CompatibilityStatus::CompatibleWithWarning {
                warning_zh: "部分新增光学尺寸可能需要升级宿主以获得最佳渲染".to_owned(),
            };
        }
        CompatibilityStatus::Compatible
    }

    pub fn audit_manifest(
        &self,
        host_version: PackVersion,
        host_schema: u16,
        signing_key: Option<&[u8]>,
    ) -> ManifestAuditReport {
        let mut issues = Vec::new();
        if self.display_name.trim().is_empty() {
            issues.push("图标包显示名称为空".to_owned());
        }
        if self.author.trim().is_empty() {
            issues.push("图标包作者信息为空".to_owned());
        }
        for (gid, entry) in &self.glyphs {
            if gid != &entry.id {
                issues.push(format!("键名“{gid}”与字形内部标识“{}”不一致", entry.id));
            }
            if let Err(err) = entry.bounds.validate(gid.as_str()) {
                issues.push(err.to_string());
            }
        }
        for from in self.aliases.keys() {
            if let Err(err) = self.resolve_alias_chain(from, DEFAULT_MAX_FALLBACK_DEPTH) {
                issues.push(err.to_string());
            }
        }
        let compatibility = self.check_compatibility(host_version, host_schema);
        if !compatibility.is_usable() {
            issues.push(compatibility.summary_zh());
        }
        let signature_verified = match signing_key {
            Some(key) => match self.verify_signature(key) {
                Ok(()) => true,
                Err(err) => {
                    issues.push(err.to_string());
                    false
                }
            },
            None => false,
        };
        ManifestAuditReport {
            pack_id: self.id.clone(),
            version: self.version,
            glyph_count: self.glyphs.len(),
            alias_count: self.aliases.len(),
            compatibility,
            signature_verified,
            issues,
        }
    }

    fn resolve_alias_chain(
        &self,
        start: &GlyphId,
        max_depth: usize,
    ) -> Result<GlyphId, RegistryError> {
        let mut current = start.clone();
        let mut visited = BTreeSet::new();
        let mut chain = vec![current.to_string()];
        for _ in 0..=max_depth {
            if !visited.insert(current.clone()) {
                return Err(RegistryError::AliasCycleDetected { chain });
            }
            match self.aliases.get(&current) {
                Some(next) => {
                    current = next.clone();
                    chain.push(current.to_string());
                }
                None => return Ok(current),
            }
        }
        Err(RegistryError::FallbackDepthExceeded {
            max_depth,
            glyph_id: start.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestAuditReport {
    pub pack_id: PackId,
    pub version: PackVersion,
    pub glyph_count: usize,
    pub alias_count: usize,
    pub compatibility: CompatibilityStatus,
    pub signature_verified: bool,
    pub issues: Vec<String>,
}

impl ManifestAuditReport {
    pub fn is_healthy(&self) -> bool {
        self.compatibility.is_usable() && self.issues.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackIconQuery {
    pub requested_glyph: Option<GlyphId>,
    pub family: InstrumentFamily,
    pub preferred_pack: Option<PackId>,
    pub optical_size_px: u16,
    pub require_exact_optical_size: bool,
}

impl TrackIconQuery {
    pub fn by_family(family: InstrumentFamily, optical_size_px: u16) -> Self {
        Self {
            requested_glyph: None,
            family,
            preferred_pack: None,
            optical_size_px,
            require_exact_optical_size: false,
        }
    }

    pub fn by_glyph(glyph_id: GlyphId, family: InstrumentFamily, optical_size_px: u16) -> Self {
        Self {
            requested_glyph: Some(glyph_id),
            family,
            preferred_pack: None,
            optical_size_px,
            require_exact_optical_size: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FallbackMissReason {
    PackNotFound,
    PackDisabled,
    PackIncompatible,
    GlyphMissing,
    OpticalSizeMissing,
    AliasCycle,
    DepthLimitReached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackTraceStep {
    pub pack_id: PackId,
    pub candidate_glyph: GlyphId,
    pub candidate_family: InstrumentFamily,
    pub matched: bool,
    pub miss_reason: Option<FallbackMissReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackResolution {
    pub matched_pack_id: PackId,
    pub matched_pack_version: PackVersion,
    pub matched_glyph: IconGlyphEntry,
    pub matched_family: InstrumentFamily,
    pub used_fallback: bool,
    pub used_ultimate_fallback: bool,
    pub trace: Vec<FallbackTraceStep>,
}

#[derive(Debug, Clone)]
pub struct TrackIconRegistry {
    host_version: PackVersion,
    host_schema: u16,
    max_fallback_depth: usize,
    packs: BTreeMap<PackId, IconPackManifest>,
}

impl TrackIconRegistry {
    pub fn with_built_in_defaults() -> Result<Self, RegistryError> {
        let host_version =
            PackVersion::new(HOST_SCHEMA_MAJOR, HOST_SCHEMA_MINOR, HOST_SCHEMA_PATCH);
        let built_in = build_default_builtin_pack(host_version)?;
        let mut packs = BTreeMap::new();
        packs.insert(built_in.id.clone(), built_in);
        Ok(Self {
            host_version,
            host_schema: HOST_SCHEMA_MAJOR,
            max_fallback_depth: DEFAULT_MAX_FALLBACK_DEPTH,
            packs,
        })
    }

    pub fn host_version(&self) -> PackVersion {
        self.host_version
    }

    pub fn host_schema(&self) -> u16 {
        self.host_schema
    }

    pub fn set_max_fallback_depth(&mut self, max_depth: usize) {
        self.max_fallback_depth = max_depth.max(1);
    }

    pub fn register_pack(
        &mut self,
        manifest: IconPackManifest,
    ) -> Result<CompatibilityStatus, RegistryError> {
        if self.packs.contains_key(&manifest.id) {
            return Err(RegistryError::PackAlreadyRegistered {
                pack_id: manifest.id.to_string(),
            });
        }
        let compat = manifest.check_compatibility(self.host_version, self.host_schema);
        if !compat.is_usable() {
            return Err(RegistryError::IncompatiblePackVersion {
                pack_id: manifest.id.to_string(),
                reason: compat.summary_zh(),
            });
        }
        for (gid, entry) in &manifest.glyphs {
            if gid != &entry.id {
                return Err(RegistryError::DuplicateGlyphId {
                    pack_id: manifest.id.to_string(),
                    glyph_id: gid.to_string(),
                });
            }
            entry.bounds.validate(gid.as_str())?;
        }
        self.packs.insert(manifest.id.clone(), manifest);
        Ok(compat)
    }

    pub fn set_pack_enabled(
        &mut self,
        pack_id: &PackId,
        enabled: bool,
    ) -> Result<(), RegistryError> {
        let pack = self
            .packs
            .get_mut(pack_id)
            .ok_or_else(|| RegistryError::PackNotFound {
                pack_id: pack_id.to_string(),
            })?;
        pack.enabled = enabled;
        Ok(())
    }

    pub fn unregister_pack(&mut self, pack_id: &PackId) -> Result<IconPackManifest, RegistryError> {
        let is_builtin = self
            .packs
            .get(pack_id)
            .map(|p| p.source == PackSource::BuiltIn)
            .unwrap_or(false);
        if is_builtin {
            return Err(RegistryError::CannotRemoveBuiltInPack {
                pack_id: pack_id.to_string(),
            });
        }
        self.packs
            .remove(pack_id)
            .ok_or_else(|| RegistryError::PackNotFound {
                pack_id: pack_id.to_string(),
            })
    }

    pub fn pack(&self, pack_id: &PackId) -> Option<&IconPackManifest> {
        self.packs.get(pack_id)
    }

    pub fn registered_packs_summary(&self) -> Vec<(PackId, PackVersion, PackSource, i32, bool)> {
        let mut items: Vec<_> = self
            .packs
            .values()
            .map(|p| (p.id.clone(), p.version, p.source, p.priority, p.enabled))
            .collect();
        items.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.0.cmp(&b.0)));
        items
    }

    pub fn ordered_pack_ids(&self, preferred: Option<&PackId>) -> Vec<PackId> {
        let mut ids: Vec<&IconPackManifest> = self.packs.values().collect();
        ids.sort_by(|a, b| {
            let a_pref = preferred.is_some_and(|p| p == &a.id);
            let b_pref = preferred.is_some_and(|p| p == &b.id);
            b_pref
                .cmp(&a_pref)
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| a.id.cmp(&b.id))
        });
        ids.into_iter().map(|p| p.id.clone()).collect()
    }

    pub fn resolve(&self, query: &TrackIconQuery) -> Result<FallbackResolution, RegistryError> {
        let mut trace = Vec::new();
        let pack_order = self.ordered_pack_ids(query.preferred_pack.as_ref());

        if let Some(pref) = &query.preferred_pack {
            if !self.packs.contains_key(pref) {
                trace.push(FallbackTraceStep {
                    pack_id: pref.clone(),
                    candidate_glyph: query
                        .requested_glyph
                        .clone()
                        .unwrap_or_else(|| GlyphId(query.family.canonical_glyph_key().to_owned())),
                    candidate_family: query.family,
                    matched: false,
                    miss_reason: Some(FallbackMissReason::PackNotFound),
                });
            }
        }

        let mut candidates: Vec<(GlyphId, InstrumentFamily, bool)> = Vec::new();
        if let Some(req) = &query.requested_glyph {
            candidates.push((req.clone(), query.family, false));
        }
        for (idx, fam) in query.family.fallback_chain().into_iter().enumerate() {
            let gid = GlyphId(fam.canonical_glyph_key().to_owned());
            let already_listed = candidates.iter().any(|(existing, _, _)| existing == &gid);
            if !already_listed {
                let is_fallback = query.requested_glyph.is_some() || idx > 0;
                candidates.push((gid, fam, is_fallback));
            }
        }

        let ultimate_id = GlyphId(ULTIMATE_FALLBACK_GLYPH.to_owned());
        if !candidates
            .iter()
            .any(|(existing, _, _)| existing == &ultimate_id)
        {
            candidates.push((ultimate_id.clone(), InstrumentFamily::GenericTrack, true));
        }

        for (candidate_glyph, candidate_family, is_family_fallback) in &candidates {
            for pid in &pack_order {
                let Some(pack) = self.packs.get(pid) else {
                    continue;
                };
                if !pack.enabled {
                    trace.push(FallbackTraceStep {
                        pack_id: pid.clone(),
                        candidate_glyph: candidate_glyph.clone(),
                        candidate_family: *candidate_family,
                        matched: false,
                        miss_reason: Some(FallbackMissReason::PackDisabled),
                    });
                    continue;
                }
                if !pack
                    .check_compatibility(self.host_version, self.host_schema)
                    .is_usable()
                {
                    trace.push(FallbackTraceStep {
                        pack_id: pid.clone(),
                        candidate_glyph: candidate_glyph.clone(),
                        candidate_family: *candidate_family,
                        matched: false,
                        miss_reason: Some(FallbackMissReason::PackIncompatible),
                    });
                    continue;
                }

                let resolved_id =
                    match pack.resolve_alias_chain(candidate_glyph, self.max_fallback_depth) {
                        Ok(id) => id,
                        Err(RegistryError::AliasCycleDetected { .. }) => {
                            trace.push(FallbackTraceStep {
                                pack_id: pid.clone(),
                                candidate_glyph: candidate_glyph.clone(),
                                candidate_family: *candidate_family,
                                matched: false,
                                miss_reason: Some(FallbackMissReason::AliasCycle),
                            });
                            continue;
                        }
                        Err(RegistryError::FallbackDepthExceeded { .. }) => {
                            trace.push(FallbackTraceStep {
                                pack_id: pid.clone(),
                                candidate_glyph: candidate_glyph.clone(),
                                candidate_family: *candidate_family,
                                matched: false,
                                miss_reason: Some(FallbackMissReason::DepthLimitReached),
                            });
                            continue;
                        }
                        Err(other) => return Err(other),
                    };

                if let Some(entry) = pack.glyphs.get(&resolved_id) {
                    let size_ok = if query.require_exact_optical_size {
                        entry.optical_sizes_px.contains(&query.optical_size_px)
                    } else {
                        entry.supports_size(query.optical_size_px)
                    };
                    if !size_ok {
                        trace.push(FallbackTraceStep {
                            pack_id: pid.clone(),
                            candidate_glyph: candidate_glyph.clone(),
                            candidate_family: *candidate_family,
                            matched: false,
                            miss_reason: Some(FallbackMissReason::OpticalSizeMissing),
                        });
                        continue;
                    }
                    trace.push(FallbackTraceStep {
                        pack_id: pid.clone(),
                        candidate_glyph: candidate_glyph.clone(),
                        candidate_family: *candidate_family,
                        matched: true,
                        miss_reason: None,
                    });
                    let used_ultimate_fallback =
                        entry.id == ultimate_id && query.family != InstrumentFamily::GenericTrack;
                    return Ok(FallbackResolution {
                        matched_pack_id: pid.clone(),
                        matched_pack_version: pack.version,
                        matched_glyph: entry.clone(),
                        matched_family: entry.family,
                        used_fallback: *is_family_fallback || resolved_id != *candidate_glyph,
                        used_ultimate_fallback,
                        trace,
                    });
                }

                trace.push(FallbackTraceStep {
                    pack_id: pid.clone(),
                    candidate_glyph: candidate_glyph.clone(),
                    candidate_family: *candidate_family,
                    matched: false,
                    miss_reason: Some(FallbackMissReason::GlyphMissing),
                });
            }
        }

        Err(RegistryError::GlyphNotFound {
            glyph_id: query
                .requested_glyph
                .as_ref()
                .map(|g| g.to_string())
                .unwrap_or_else(|| query.family.canonical_glyph_key().to_owned()),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn hex_upper(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn relative_luminance(&self) -> f64 {
        let r = srgb_channel_to_linear(self.r);
        let g = srgb_channel_to_linear(self.g);
        let b = srgb_channel_to_linear(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio_against(&self, other: RgbColor) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn opaque(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn composite_over(&self, background: RgbColor) -> RgbColor {
        let alpha = self.a as f64 / 255.0;
        let inv = 1.0 - alpha;
        let r = (self.r as f64 * alpha + background.r as f64 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        let g = (self.g as f64 * alpha + background.g as f64 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        let b = (self.b as f64 * alpha + background.b as f64 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        RgbColor::new(r, g, b)
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContrastGrade {
    Fail,
    AaLargeUi,
    AaNormal,
    AaaNormal,
}

impl ContrastGrade {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Fail => "不合格",
            Self::AaLargeUi => "合格（AA 图形组件 >= 3.0:1）",
            Self::AaNormal => "良好（AA 精细图标 >= 4.5:1）",
            Self::AaaNormal => "优秀（AAA 高对比 >= 7.0:1）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconContrastPolicy {
    pub min_ui_ratio: f64,
    pub min_micro_ratio: f64,
    pub min_aaa_ratio: f64,
}

impl IconContrastPolicy {
    pub fn standard_wcag() -> Self {
        Self {
            min_ui_ratio: DEFAULT_MIN_UI_CONTRAST,
            min_micro_ratio: DEFAULT_MIN_MICRO_CONTRAST,
            min_aaa_ratio: DEFAULT_MIN_AAA_CONTRAST,
        }
    }

    pub fn validate(&self) -> Result<(), RegistryError> {
        for value in [self.min_ui_ratio, self.min_micro_ratio, self.min_aaa_ratio] {
            if !value.is_finite() || value <= 1.0 || value > 21.0 {
                return Err(RegistryError::InvalidContrastThreshold {
                    value: format!("{value}"),
                });
            }
        }
        if self.min_ui_ratio > self.min_micro_ratio || self.min_micro_ratio > self.min_aaa_ratio {
            return Err(RegistryError::InvalidContrastThreshold {
                value: format!(
                    "{}/{}/{}（阈值须单调递增）",
                    self.min_ui_ratio, self.min_micro_ratio, self.min_aaa_ratio
                ),
            });
        }
        Ok(())
    }

    pub fn classify(&self, ratio: f64) -> ContrastGrade {
        if ratio >= self.min_aaa_ratio {
            ContrastGrade::AaaNormal
        } else if ratio >= self.min_micro_ratio {
            ContrastGrade::AaNormal
        } else if ratio >= self.min_ui_ratio {
            ContrastGrade::AaLargeUi
        } else {
            ContrastGrade::Fail
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeIconPalette {
    pub id: ThemeId,
    pub display_name: String,
    pub header_background: RgbColor,
    pub selected_background: RgbColor,
    pub muted_background: RgbColor,
    pub default_foreground: RgbaColor,
    pub muted_foreground: RgbaColor,
    pub family_accents: BTreeMap<InstrumentFamily, RgbaColor>,
}

impl ThemeIconPalette {
    pub fn dark_studio() -> Self {
        let mut family_accents = BTreeMap::new();
        family_accents.insert(InstrumentFamily::Vocal, RgbaColor::opaque(255, 168, 128));
        family_accents.insert(InstrumentFamily::Drums, RgbaColor::opaque(244, 198, 92));
        family_accents.insert(InstrumentFamily::Bass, RgbaColor::opaque(120, 214, 164));
        family_accents.insert(InstrumentFamily::Guitar, RgbaColor::opaque(130, 196, 255));
        family_accents.insert(InstrumentFamily::Keys, RgbaColor::opaque(198, 166, 255));
        family_accents.insert(InstrumentFamily::Synth, RgbaColor::opaque(255, 146, 206));
        family_accents.insert(InstrumentFamily::Strings, RgbaColor::opaque(152, 222, 228));
        family_accents.insert(InstrumentFamily::Effects, RgbaColor::opaque(210, 216, 226));
        family_accents.insert(InstrumentFamily::Bus, RgbaColor::opaque(176, 210, 255));
        family_accents.insert(InstrumentFamily::Master, RgbaColor::opaque(255, 224, 140));
        Self {
            id: ThemeId("theme.dark.studio".to_owned()),
            display_name: "暗色录音室".to_owned(),
            header_background: RgbColor::new(30, 32, 38),
            selected_background: RgbColor::new(46, 54, 70),
            muted_background: RgbColor::new(42, 44, 48),
            default_foreground: RgbaColor::opaque(226, 232, 240),
            muted_foreground: RgbaColor::opaque(152, 160, 174),
            family_accents,
        }
    }

    pub fn light_studio() -> Self {
        let mut family_accents = BTreeMap::new();
        family_accents.insert(InstrumentFamily::Vocal, RgbaColor::opaque(156, 52, 24));
        family_accents.insert(InstrumentFamily::Drums, RgbaColor::opaque(128, 84, 0));
        family_accents.insert(InstrumentFamily::Bass, RgbaColor::opaque(16, 102, 62));
        family_accents.insert(InstrumentFamily::Guitar, RgbaColor::opaque(22, 78, 152));
        family_accents.insert(InstrumentFamily::Keys, RgbaColor::opaque(96, 48, 156));
        family_accents.insert(InstrumentFamily::Synth, RgbaColor::opaque(148, 30, 98));
        family_accents.insert(InstrumentFamily::Strings, RgbaColor::opaque(18, 98, 112));
        family_accents.insert(InstrumentFamily::Effects, RgbaColor::opaque(68, 76, 90));
        family_accents.insert(InstrumentFamily::Bus, RgbaColor::opaque(34, 74, 138));
        family_accents.insert(InstrumentFamily::Master, RgbaColor::opaque(122, 76, 0));
        Self {
            id: ThemeId("theme.light.studio".to_owned()),
            display_name: "亮色录音室".to_owned(),
            header_background: RgbColor::new(242, 244, 248),
            selected_background: RgbColor::new(218, 228, 244),
            muted_background: RgbColor::new(226, 228, 232),
            default_foreground: RgbaColor::opaque(30, 36, 46),
            muted_foreground: RgbaColor::opaque(86, 94, 108),
            family_accents,
        }
    }

    pub fn high_contrast_dark() -> Self {
        Self {
            id: ThemeId("theme.hc.dark".to_owned()),
            display_name: "高对比暗色".to_owned(),
            header_background: RgbColor::new(8, 8, 10),
            selected_background: RgbColor::new(24, 34, 52),
            muted_background: RgbColor::new(20, 20, 22),
            default_foreground: RgbaColor::opaque(255, 255, 255),
            muted_foreground: RgbaColor::opaque(212, 218, 228),
            family_accents: BTreeMap::new(),
        }
    }

    pub fn foreground_for_family(&self, family: InstrumentFamily) -> RgbaColor {
        for fam in family.fallback_chain() {
            if let Some(color) = self.family_accents.get(&fam) {
                return *color;
            }
        }
        self.default_foreground
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastCheckResult {
    pub label: String,
    pub family: InstrumentFamily,
    pub surface_bg: RgbColor,
    pub effective_fg: RgbColor,
    pub ratio: f64,
    pub grade: ContrastGrade,
    pub meets_ui_minimum: bool,
    pub suggested_fg: Option<RgbColor>,
    pub suggested_ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeContrastReport {
    pub theme_id: ThemeId,
    pub results: Vec<ContrastCheckResult>,
    pub failed_count: usize,
    pub min_ratio: f64,
}

impl ThemeContrastReport {
    pub fn all_passed(&self) -> bool {
        self.failed_count == 0
    }
}

pub fn audit_theme_contrast(
    theme: &ThemeIconPalette,
    families: &[InstrumentFamily],
    policy: &IconContrastPolicy,
) -> Result<ThemeContrastReport, RegistryError> {
    policy.validate()?;
    let mut results = Vec::new();
    let mut failed_count = 0usize;
    let mut min_ratio = 21.0_f64;

    let surfaces = [
        ("默认轨道头", theme.header_background, false),
        ("选中轨道头", theme.selected_background, false),
        ("静音轨道头", theme.muted_background, true),
    ];

    for (surface_name, bg, is_muted) in surfaces {
        for &family in families {
            let raw_fg = if is_muted {
                theme.muted_foreground
            } else {
                theme.foreground_for_family(family)
            };
            let effective_fg = raw_fg.composite_over(bg);
            let ratio = effective_fg.contrast_ratio_against(bg);
            let grade = policy.classify(ratio);
            let meets_ui_minimum = ratio >= policy.min_ui_ratio;
            let (suggested_fg, suggested_ratio) = if meets_ui_minimum {
                (None, None)
            } else {
                let adj = suggest_accessible_foreground(effective_fg, bg, policy.min_ui_ratio);
                let adj_ratio = adj.contrast_ratio_against(bg);
                (Some(adj), Some(adj_ratio))
            };
            if !meets_ui_minimum {
                failed_count += 1;
            }
            if ratio < min_ratio {
                min_ratio = ratio;
            }
            results.push(ContrastCheckResult {
                label: format!("{surface_name} / {}", family.display_name_zh()),
                family,
                surface_bg: bg,
                effective_fg,
                ratio,
                grade,
                meets_ui_minimum,
                suggested_fg,
                suggested_ratio,
            });
        }
    }

    if results.is_empty() {
        min_ratio = 0.0;
    }

    Ok(ThemeContrastReport {
        theme_id: theme.id.clone(),
        results,
        failed_count,
        min_ratio,
    })
}

pub fn suggest_accessible_foreground(fg: RgbColor, bg: RgbColor, target_ratio: f64) -> RgbColor {
    let target = target_ratio.clamp(1.0, 21.0);
    if fg.contrast_ratio_against(bg) >= target {
        return fg;
    }
    let white = RgbColor::new(255, 255, 255);
    let black = RgbColor::new(0, 0, 0);
    let toward_white = white.contrast_ratio_against(bg) >= black.contrast_ratio_against(bg);
    let pole = if toward_white { white } else { black };

    let mut best = pole;
    for step in 1..=100u16 {
        let t = step as f64 / 100.0;
        let cand = RgbColor::new(
            blend_channel(fg.r, pole.r, t),
            blend_channel(fg.g, pole.g, t),
            blend_channel(fg.b, pole.b, t),
        );
        if cand.contrast_ratio_against(bg) >= target {
            best = cand;
            break;
        }
    }
    best
}

fn blend_channel(a: u8, b: u8, t: f64) -> u8 {
    (a as f64 + (b as f64 - a as f64) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn build_default_builtin_pack(
    host_version: PackVersion,
) -> Result<IconPackManifest, RegistryError> {
    let mut glyphs = BTreeMap::new();
    let default_sizes: BTreeSet<u16> = [16, 20, 24, 32].into_iter().collect();

    for family in InstrumentFamily::all_built_in() {
        let gid = GlyphId::new(family.canonical_glyph_key())?;
        let mut tags = BTreeSet::new();
        tags.insert("built-in".to_owned());
        tags.insert(format!("{family:?}").to_ascii_lowercase());
        let path = format!("M2,2 L14,2 L14,14 L2,14 Z {}", family.canonical_glyph_key());
        let entry = IconGlyphEntry::new(
            gid.clone(),
            family,
            family.display_name_zh(),
            GlyphBounds::square(24),
            default_sizes.clone(),
            true,
            GlyphRole::TrackIcon,
            true,
            &path,
            tags,
        )?;
        glyphs.insert(gid, entry);
    }

    let mut aliases = BTreeMap::new();
    aliases.insert(
        GlyphId::new("track.legacy.drumkit")?,
        GlyphId::new(InstrumentFamily::Drums.canonical_glyph_key())?,
    );
    aliases.insert(
        GlyphId::new("track.legacy.voice")?,
        GlyphId::new(InstrumentFamily::Vocal.canonical_glyph_key())?,
    );

    let mut manifest = IconPackManifest {
        id: PackId::new("unbound.builtin.track-icons")?,
        display_name: "Unbound DAW 内置工程轨道图标库".to_owned(),
        author: "Unbound UI".to_owned(),
        version: host_version,
        schema_version: HOST_SCHEMA_MAJOR,
        host_range: VersionRange::new(
            PackVersion::new(HOST_SCHEMA_MAJOR, 0, 0),
            Some(PackVersion::new(HOST_SCHEMA_MAJOR + 1, 0, 0)),
        ),
        source: PackSource::BuiltIn,
        priority: PackSource::BuiltIn.default_priority(),
        enabled: true,
        glyphs,
        aliases,
        key_id: "builtin-root-v1".to_owned(),
        signature_hex: String::new(),
    };
    let _ = manifest.sign_with_key(b"unbound-daw-builtin-track-icons-key-v1")?;
    Ok(manifest)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn sha256_bytes(input: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let offset = i * 4;
            *word = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn sha256_hex(input: &[u8]) -> String {
    bytes_to_hex_lower(&sha256_bytes(input))
}

pub fn hmac_sha256_hex(key: &[u8], message: &[u8]) -> String {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256_bytes(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Vec::with_capacity(64 + message.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(message);
    let inner_hash = sha256_bytes(&inner);

    let mut outer = Vec::with_capacity(96);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256_hex(&outer)
}

fn bytes_to_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests;
