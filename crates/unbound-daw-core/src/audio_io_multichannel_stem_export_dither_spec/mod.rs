use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

use StemExportDitherError as E;

macro_rules! bail {
    ($cond:expr, $err:expr) => {
        if $cond {
            return Err($err);
        }
    };
}

const SPEC_SCHEMA_VERSION: u32 = 1;
const MAX_FILENAME_LEN: usize = 180;
const MAX_CHANNELS: u16 = 64;
const PCM24_MAX: i32 = 8_388_607;
const PCM24_MIN: i32 = -8_388_608;
const RESERVED_WIN: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];
const OS4_PHASES: [[f64; 4]; 4] = [
    [0.0, 1.0, 0.0, 0.0],
    [-0.070_312_5, 0.867_187_5, 0.226_562_5, -0.023_437_5],
    [-0.062_5, 0.562_5, 0.562_5, -0.062_5],
    [-0.023_437_5, 0.226_562_5, 0.867_187_5, -0.070_312_5],
];

pub fn spec_schema_version() -> u32 {
    SPEC_SCHEMA_VERSION
}

pub fn max_filename_length() -> usize {
    MAX_FILENAME_LEN
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemExportDitherError {
    EmptyTemplate,
    UnclosedTemplateToken(usize),
    UnknownTemplateToken(String),
    InvalidExportPath(String),
    FilenameCollision(String, String, String),
    InvalidSampleRate(u32),
    InvalidChannelLayout(u16),
    ChannelCountMismatch(usize, usize),
    FrameCountMismatch(usize, usize, usize),
    InvalidDitherConfiguration(String),
    InvalidLoudnessParameter(String),
    InvalidGainLimit(String),
    EmptyAudioBuffer,
    SilentProgramMaterial,
    DuplicateJobId(String),
    JobNotFound(String),
    InvalidStateTransition(String, String, String),
    CheckpointValidationFailed(String, String),
    ManifestFingerprintMismatch(u64, u64),
    ManifestIntegrityMismatch(u64, u64),
}

impl fmt::Display for StemExportDitherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTemplate => f.write_str("分轨命名模板不能为空"),
            Self::UnclosedTemplateToken(p) => write!(f, "模板位置 {p} 存在未闭合占位符"),
            Self::UnknownTemplateToken(t) => write!(f, "模板不支持占位符：{t}"),
            Self::InvalidExportPath(m) => write!(f, "导出路径非法：{m}"),
            Self::FilenameCollision(n, o, i) => write!(f, "文件名冲突：{n}（{o}->{i}）"),
            Self::InvalidSampleRate(sr) => write!(f, "采样率 {sr} Hz 超出支持范围"),
            Self::InvalidChannelLayout(c) => write!(f, "声道数 {c} 非法"),
            Self::ChannelCountMismatch(e, a) => write!(f, "声道数不匹配：{e}!={a}"),
            Self::FrameCountMismatch(c, e, a) => write!(f, "声道 {c} 帧数不一致：{e}!={a}"),
            Self::InvalidDitherConfiguration(m) => write!(f, "抖动与位深配置非法：{m}"),
            Self::InvalidLoudnessParameter(m) => write!(f, "响度参数非法：{m}"),
            Self::InvalidGainLimit(m) => write!(f, "增益限幅非法：{m}"),
            Self::EmptyAudioBuffer => f.write_str("输入音频缓冲为空"),
            Self::SilentProgramMaterial => f.write_str("输入音频低于绝对门限，无法测量响度"),
            Self::DuplicateJobId(id) => write!(f, "任务清单存在重复编号：{id}"),
            Self::JobNotFound(id) => write!(f, "任务清单未找到编号：{id}"),
            Self::InvalidStateTransition(id, a, b) => write!(f, "任务 {id} 禁止从 {a} 迁移至 {b}"),
            Self::CheckpointValidationFailed(id, m) => write!(f, "任务 {id} 检查点校验失败：{m}"),
            Self::ManifestFingerprintMismatch(a, b) => write!(f, "配置指纹不一致：{a:x}!={b:x}"),
            Self::ManifestIntegrityMismatch(a, b) => write!(f, "清单摘要不匹配：{a:x}!={b:x}"),
        }
    }
}

impl std::error::Error for StemExportDitherError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
    Surround71,
    Atmos714,
    Custom(u16),
}

impl ChannelLayout {
    pub fn validate(self) -> Result<(), E> {
        let c = self.channel_count();
        bail!(!(1..=MAX_CHANNELS).contains(&c), E::InvalidChannelLayout(c));
        Ok(())
    }

    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::Custom(n) => n,
        }
    }

    pub fn short_tag(self) -> String {
        match self {
            Self::Mono => "1.0".into(),
            Self::Stereo => "2.0".into(),
            Self::Surround51 => "5.1".into(),
            Self::Surround71 => "7.1".into(),
            Self::Atmos714 => "7.1.4".into(),
            Self::Custom(n) => format!("{n}ch"),
        }
    }

    pub fn channel_labels(self) -> Vec<String> {
        let slice: &[&str] = match self {
            Self::Mono => &["M"],
            Self::Stereo => &["L", "R"],
            Self::Surround51 => &["L", "R", "C", "LFE", "Ls", "Rs"],
            Self::Surround71 => &["L", "R", "C", "LFE", "Lss", "Rss", "Lrs", "Rrs"],
            Self::Atmos714 => &[
                "L", "R", "C", "LFE", "Lss", "Rss", "Lrs", "Rrs", "Ltf", "Rtf", "Ltr", "Rtr",
            ],
            Self::Custom(n) => return (1..=n).map(|i| format!("CH{i:02}")).collect(),
        };
        slice.iter().map(|&s| s.into()).collect()
    }

    pub fn loudness_channel_weights(self) -> Vec<f64> {
        let sw = 1.412_537_544_622_754_4;
        match self {
            Self::Mono => vec![1.0],
            Self::Stereo => vec![1.0, 1.0],
            Self::Surround51 => vec![1.0, 1.0, 1.0, 0.0, sw, sw],
            Self::Surround71 => vec![1.0, 1.0, 1.0, 0.0, sw, sw, sw, sw],
            Self::Atmos714 => vec![1.0, 1.0, 1.0, 0.0, sw, sw, sw, sw, 1.0, 1.0, 1.0, 1.0],
            Self::Custom(n) => vec![1.0; usize::from(n)],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormat {
    Pcm16,
    Pcm24,
    Pcm32Int,
    Float32,
    Float64,
}

impl SampleFormat {
    pub fn bit_depth(self) -> u16 {
        match self {
            Self::Pcm16 => 16,
            Self::Pcm24 => 24,
            Self::Pcm32Int | Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn bytes_per_sample(self) -> usize {
        usize::from(self.bit_depth() / 8)
    }

    pub fn is_floating_point(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Pcm16 => "16bit",
            Self::Pcm24 => "24bit",
            Self::Pcm32Int => "32int",
            Self::Float32 => "32f",
            Self::Float64 => "64f",
        }
    }

    pub fn quantization_step(self) -> Option<f64> {
        (!self.is_floating_point()).then(|| 2.0_f64.powi(1 - i32::from(self.bit_depth())))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExportContainer {
    Wav,
    Rf64,
    Flac,
    Aiff,
}

impl ExportContainer {
    pub fn file_extension(self) -> &'static str {
        match self {
            Self::Wav | Self::Rf64 => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
        }
    }

    pub fn supports_sample_format(self, fmt: SampleFormat) -> bool {
        match self {
            Self::Wav | Self::Rf64 => true,
            Self::Flac => matches!(fmt, SampleFormat::Pcm16 | SampleFormat::Pcm24),
            Self::Aiff => fmt != SampleFormat::Float64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollisionPolicy {
    Reject,
    AppendNumericSuffix,
    AppendChannelTagThenNumeric,
    AppendShortHash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubfolderGrouping {
    Flat,
    ByGroup,
    ByChannelLayout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemNamingConfig {
    pub template: String,
    pub container: ExportContainer,
    pub collision_policy: CollisionPolicy,
    pub subfolder_grouping: SubfolderGrouping,
    pub lowercase_names: bool,
    pub replace_spaces_with_underscore: bool,
    pub max_filename_len: usize,
}

impl StemNamingConfig {
    pub fn default_config() -> Self {
        Self {
            template: "{index2}_{project}_{stem}_{layout}_{sr}_{bit}".into(),
            container: ExportContainer::Wav,
            collision_policy: CollisionPolicy::AppendNumericSuffix,
            subfolder_grouping: SubfolderGrouping::Flat,
            lowercase_names: false,
            replace_spaces_with_underscore: true,
            max_filename_len: MAX_FILENAME_LEN,
        }
    }

    pub fn validate(&self) -> Result<(), E> {
        bail!(self.template.trim().is_empty(), E::EmptyTemplate);
        bail!(
            !(16..=MAX_FILENAME_LEN).contains(&self.max_filename_len),
            E::InvalidExportPath("文件名长度上限非法".into())
        );
        const V: [&str; 12] = [
            "project", "stem", "index", "index2", "index3", "layout", "sr", "bit", "lufs", "group",
            "take", "date",
        ];
        for tok in parse_template_tokens(&self.template)? {
            bail!(!V.contains(&tok.as_str()), E::UnknownTemplateToken(tok));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemNamingContext {
    pub stem_id: String,
    pub project_name: String,
    pub stem_name: String,
    pub group_name: String,
    pub index_one_based: usize,
    pub layout: ChannelLayout,
    pub sample_rate_hz: u32,
    pub sample_format: SampleFormat,
    pub target_lufs_tenths: Option<i32>,
    pub take_label: String,
    pub date_stamp: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStemPath {
    pub stem_id: String,
    pub relative_dir: String,
    pub file_stem: String,
    pub extension: String,
    pub relative_path: String,
    pub collision_resolved: bool,
    pub resolution_note: String,
}

pub fn parse_template_tokens(template: &str) -> Result<Vec<String>, E> {
    let (b, mut tokens, mut i) = (template.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        if b[i] != b'{' {
            i += 1;
            continue;
        }
        let Some(rel) = b[i + 1..].iter().position(|&c| c == b'}') else {
            return Err(E::UnclosedTemplateToken(i));
        };
        let tok = &template[i + 1..i + 1 + rel];
        if tok.is_empty() {
            return Err(E::UnknownTemplateToken("{}".into()));
        }
        tokens.push(tok.into());
        i += rel + 2;
    }
    Ok(tokens)
}

pub fn sanitize_filename_component(raw: &str, replace_spaces: bool, lowercase: bool) -> String {
    let (mut out, mut sep) = (String::with_capacity(raw.len()), false);
    for ch in raw.chars() {
        let bad = matches!(
            ch,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        ) || ch.is_control();
        let c = if bad || (ch.is_whitespace() && replace_spaces) {
            '_'
        } else if lowercase {
            ch.to_ascii_lowercase()
        } else {
            ch
        };
        if c == '_' && sep {
            continue;
        }
        sep = c == '_';
        out.push(c);
    }
    let t = out.trim_matches(|c: char| matches!(c, ' ' | '.' | '_'));
    let cand = if t.is_empty() { "untitled" } else { t };
    if RESERVED_WIN.contains(&cand.to_ascii_uppercase().as_str()) {
        format!("{cand}_stem")
    } else {
        cand.into()
    }
}

fn render_template(cfg: &StemNamingConfig, ctx: &StemNamingContext) -> String {
    let san = |s: &str| {
        sanitize_filename_component(s, cfg.replace_spaces_with_underscore, cfg.lowercase_names)
    };
    let (mut out, b, mut i) = (String::new(), cfg.template.as_bytes(), 0);
    while i < b.len() {
        if b[i] == b'{' {
            let Some(rel) = b[i + 1..].iter().position(|&c| c == b'}') else {
                break;
            };
            let rep = match &cfg.template[i + 1..i + 1 + rel] {
                "project" => san(&ctx.project_name),
                "stem" => san(&ctx.stem_name),
                "group" => san(&ctx.group_name),
                "take" => san(&ctx.take_label),
                "date" => san(&ctx.date_stamp),
                "index" => ctx.index_one_based.to_string(),
                "index2" => format!("{:02}", ctx.index_one_based),
                "index3" => format!("{:03}", ctx.index_one_based),
                "layout" => ctx.layout.short_tag(),
                "sr" if ctx.sample_rate_hz % 1_000 == 0 => {
                    format!("{}k", ctx.sample_rate_hz / 1_000)
                }
                "sr" => format!("{}hz", ctx.sample_rate_hz),
                "bit" => ctx.sample_format.short_tag().into(),
                "lufs" => match ctx.target_lufs_tenths {
                    None => "unnorm".into(),
                    Some(t) => {
                        let a = t.unsigned_abs();
                        format!("{}{}p{}lufs", if t < 0 { "m" } else { "p" }, a / 10, a % 10)
                    }
                },
                _ => String::new(),
            };
            out.push_str(&rep);
            i += rel + 2;
        } else if let Some(c) = cfg.template[i..].chars().next() {
            out.push(c);
            i += c.len_utf8();
        } else {
            break;
        }
    }
    san(&out)
}

fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.into();
    }
    let end = input
        .char_indices()
        .take_while(|&(i, c)| i + c.len_utf8() <= max_bytes)
        .last()
        .map_or(0, |(i, c)| i + c.len_utf8());
    let t = input[..end].trim_end_matches(['_', '.']);
    if t.is_empty() {
        "stem".into()
    } else {
        t.into()
    }
}

pub fn resolve_stem_export_paths(
    cfg: &StemNamingConfig,
    stems: &[StemNamingContext],
) -> Result<Vec<ResolvedStemPath>, E> {
    use CollisionPolicy as C;
    use SubfolderGrouping as G;
    cfg.validate()?;
    let ext = cfg.container.file_extension();
    let san = |s: &str| {
        sanitize_filename_component(s, cfg.replace_spaces_with_underscore, cfg.lowercase_names)
    };
    let (mut occ, mut out) = (
        BTreeMap::<String, String>::new(),
        Vec::with_capacity(stems.len()),
    );
    for ctx in stems {
        ctx.layout.validate()?;
        if !cfg.container.supports_sample_format(ctx.sample_format) {
            return Err(E::InvalidDitherConfiguration(format!(
                "封装 .{ext} 不支持目标采样格式"
            )));
        }
        let dir = match cfg.subfolder_grouping {
            G::Flat => String::new(),
            G::ByGroup => san(&ctx.group_name),
            G::ByChannelLayout => san(&ctx.layout.short_tag()),
        };
        let lim = cfg.max_filename_len.saturating_sub(ext.len() + 1);
        let base = truncate_utf8(&render_template(cfg, ctx), lim);
        let tag = san(&ctx.layout.short_tag());
        let seed = format!(
            "{}:{}:{}:{tag}",
            ctx.stem_id, ctx.index_one_based, ctx.group_name
        );
        let hex = format!("{:06x}", fnv1a_64(seed.as_bytes()) & 0x00ff_ffff);
        let mut owner = String::new();
        for seq in 0usize.. {
            let sfx = match (seq, cfg.collision_policy) {
                (0, _) => String::new(),
                (_, C::Reject) => {
                    let p = if dir.is_empty() {
                        format!("{base}.{ext}")
                    } else {
                        format!("{dir}/{base}.{ext}")
                    };
                    return Err(E::FilenameCollision(p, owner, ctx.stem_id.clone()));
                }
                (s, C::AppendNumericSuffix) => format!("_{:02}", s + 1),
                (1, C::AppendChannelTagThenNumeric) => format!("_{tag}"),
                (s, C::AppendChannelTagThenNumeric) => format!("_{tag}_{s:02}"),
                (1, C::AppendShortHash) => format!("_{hex}"),
                (s, C::AppendShortHash) => format!("_{hex}_{:02}", s - 1),
            };
            let cand = format!(
                "{}{sfx}",
                truncate_utf8(&base, lim.saturating_sub(sfx.len()))
            );
            let rel = if dir.is_empty() {
                format!("{cand}.{ext}")
            } else {
                format!("{dir}/{cand}.{ext}")
            };
            let key = rel.to_ascii_lowercase();
            if let Some(ex) = occ.get(&key) {
                if seq == 0 {
                    owner = ex.clone();
                }
                continue;
            }
            occ.insert(key, ctx.stem_id.clone());
            out.push(ResolvedStemPath {
                stem_id: ctx.stem_id.clone(),
                relative_dir: dir,
                file_stem: cand,
                extension: ext.into(),
                relative_path: rel,
                collision_resolved: seq > 0,
                resolution_note: if seq == 0 {
                    "无冲突".into()
                } else {
                    format!("与 {owner} 重名，追加 {sfx}")
                },
            });
            break;
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherMode {
    None,
    Rpdf,
    Tpdf,
    HighPassTpdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoiseShapingProfile {
    Flat,
    FirstOrder,
    SecondOrder,
    FWeighted,
    ModifiedEWeighted,
}

impl NoiseShapingProfile {
    pub fn feedback_coefficients(self) -> &'static [f64] {
        match self {
            Self::Flat => &[],
            Self::FirstOrder => &[0.85],
            Self::SecondOrder => &[1.35, -0.50],
            Self::FWeighted => &[1.623, -0.982, 0.109],
            Self::ModifiedEWeighted => &[1.537, -0.837, 0.056, -0.132, 0.058],
        }
    }

    pub fn is_psychoacoustic(self) -> bool {
        matches!(self, Self::FWeighted | Self::ModifiedEWeighted)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherSelectionRequest {
    pub source_format: SampleFormat,
    pub target_format: SampleFormat,
    pub sample_rate_hz: u32,
    pub requested_mode: Option<DitherMode>,
    pub requested_shaping: Option<NoiseShapingProfile>,
    pub auto_gate_silence: bool,
    pub master_seed: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherPlan {
    pub effective_mode: DitherMode,
    pub effective_shaping: NoiseShapingProfile,
    pub dither_applied: bool,
    pub auto_gate_silence: bool,
    pub master_seed: u64,
    pub quantization_step: Option<f64>,
    pub rationale: String,
}

pub fn select_dither_plan(req: &DitherSelectionRequest) -> Result<DitherPlan, E> {
    validate_sr(req.sample_rate_hz)?;
    let tf = req.target_format;
    let reduce =
        req.source_format.is_floating_point() || req.source_format.bit_depth() > tf.bit_depth();
    let (mut m, mut s) = (DitherMode::None, NoiseShapingProfile::Flat);
    let r: String = if tf.is_floating_point() {
        let bad = matches!(req.requested_mode, Some(x) if x != DitherMode::None);
        bail!(
            bad,
            E::InvalidDitherConfiguration("浮点格式禁止施加抖动".into())
        );
        "浮点格式无抖动直通".into()
    } else if !reduce && req.requested_mode.is_none() {
        "无需降位深抖动".into()
    } else {
        let p16 = tf == SampleFormat::Pcm16;
        m = req.requested_mode.map_or(
            if p16 {
                DitherMode::HighPassTpdf
            } else {
                DitherMode::Tpdf
            },
            |v| v,
        );
        s = match req.requested_shaping {
            Some(v) => v,
            None if p16 && req.sample_rate_hz <= 48_000 => NoiseShapingProfile::ModifiedEWeighted,
            None if p16 => NoiseShapingProfile::FirstOrder,
            None => NoiseShapingProfile::Flat,
        };
        let bad = m == DitherMode::None && s != NoiseShapingProfile::Flat;
        bail!(
            bad,
            E::InvalidDitherConfiguration("未启用抖动时禁止开启噪声整形".into())
        );
        if req.sample_rate_hz >= 88_200 && s.is_psychoacoustic() {
            s = NoiseShapingProfile::FirstOrder;
            "高采样率场景已降阶为一阶反馈".into()
        } else {
            format!("配置 {:?} 抖动与 {:?} 噪声整形", m, s)
        }
    };
    Ok(DitherPlan {
        effective_mode: m,
        effective_shaping: s,
        dither_applied: m != DitherMode::None,
        auto_gate_silence: req.auto_gate_silence,
        master_seed: req.master_seed,
        quantization_step: tf.quantization_step(),
        rationale: r,
    })
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuantizationStats {
    pub processed_samples: u64,
    pub clipped_samples: u64,
    pub sanitized_non_finite_samples: u64,
    pub silence_gated_samples: u64,
    pub quantization_error_sq_sum: f64,
}

impl QuantizationStats {
    pub fn quantization_error_rms(&self) -> f64 {
        if self.processed_samples == 0 {
            0.0
        } else {
            (self.quantization_error_sq_sum / (self.processed_samples as f64)).sqrt()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EncodedAudioBlock {
    Pcm16(Vec<Vec<i16>>),
    Pcm24LeBytes(Vec<Vec<u8>>),
    Pcm32Int(Vec<Vec<i32>>),
    Float32(Vec<Vec<f32>>),
    Float64(Vec<Vec<f64>>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizedBlockResult {
    pub encoded: EncodedAudioBlock,
    pub stats: QuantizationStats,
    pub block_checksum: u64,
}

struct ChState {
    rng: u64,
    prev_u: f64,
    hist: [f64; 5],
}

impl ChState {
    fn next_u(&mut self) -> f64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.rng ^ (self.rng >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (((z ^ (z >> 31)) >> 11) as f64) * (1.0 / ((1u64 << 53) as f64)) * 2.0 - 1.0
    }
}

pub struct DitherQuantizer {
    target_format: SampleFormat,
    plan: DitherPlan,
    channels: Vec<ChState>,
}

impl DitherQuantizer {
    pub fn new(target_format: SampleFormat, ch_count: usize, plan: DitherPlan) -> Result<Self, E> {
        bail!(
            !(1..=usize::from(MAX_CHANNELS)).contains(&ch_count),
            E::InvalidChannelLayout(ch_count as u16)
        );
        let k = 0x9e37_79b9_7f4a_7c15_u64;
        let channels = (0..ch_count)
            .map(|i| {
                let s = plan.master_seed.wrapping_add((i as u64).wrapping_mul(k))
                    ^ 0xbf58_476d_1ce4_e5b9;
                ChState {
                    rng: if s == 0 { k } else { s },
                    prev_u: 0.0,
                    hist: [0.0; 5],
                }
            })
            .collect();
        Ok(Self {
            target_format,
            plan,
            channels,
        })
    }

    fn q_fixed(
        &mut self,
        ch: usize,
        raw: f64,
        gain: f64,
        bits: u16,
        st: &mut QuantizationStats,
    ) -> i64 {
        let sample = sanitize_sample(raw, gain, st);
        st.processed_samples += 1;
        let c = &mut self.channels[ch];
        if self.plan.auto_gate_silence && sample.abs() < 1e-12 {
            st.silence_gated_samples += 1;
            (c.prev_u, c.hist) = (0.0, [0.0; 5]);
            return 0;
        }
        let (sc, lo, hi) = match bits {
            16 => (32_768.0, -32_768_i64, 32_767_i64),
            24 => (8_388_608.0, i64::from(PCM24_MIN), i64::from(PCM24_MAX)),
            _ => (2_147_483_648.0, i64::from(i32::MIN), i64::from(i32::MAX)),
        };
        let d = match self.plan.effective_mode {
            DitherMode::None => 0.0,
            DitherMode::Rpdf => c.next_u() * 0.5,
            DitherMode::Tpdf => (c.next_u() + c.next_u()) * 0.5,
            DitherMode::HighPassTpdf => {
                let u = c.next_u() * 0.5;
                let hp = u - c.prev_u;
                c.prev_u = u;
                hp
            }
        };
        let coeffs = self.plan.effective_shaping.feedback_coefficients();
        let shaped = sample
            + coeffs
                .iter()
                .enumerate()
                .map(|(i, k)| k * c.hist[i])
                .sum::<f64>();
        let scaled = ((shaped + d / sc) * sc).round();
        let clamped = scaled.clamp(lo as f64, hi as f64) as i64;
        if scaled < lo as f64 || scaled > hi as f64 {
            st.clipped_samples += 1;
        }
        let recon = (clamped as f64) / sc;
        if !coeffs.is_empty() {
            c.hist.rotate_right(1);
            c.hist[0] = shaped - recon;
        }
        st.quantization_error_sq_sum += (recon - sample).powi(2);
        clamped
    }

    pub fn process_block(
        &mut self,
        input: &[&[f64]],
        gain: f64,
    ) -> Result<QuantizedBlockResult, E> {
        let frames = validate_channels(input, self.channels.len())?;
        if !gain.is_finite() || gain < 0.0 {
            return Err(E::InvalidGainLimit("线性增益必须为非负有限数值".into()));
        }
        let (mut st, mut cs, n) = (
            QuantizationStats::default(),
            0xcbf2_9ce4_8422_2325_u64,
            input.len(),
        );
        macro_rules! enc {
            ($cap:expr, |$c:ident, $r:ident| $f:expr) => {{
                let mut out = vec![Vec::with_capacity($cap); n];
                for ($c, src) in input.iter().enumerate() {
                    for &$r in *src {
                        let x = $f;
                        cs = fnv1a_64_update(cs, &x.to_le_bytes());
                        out[$c].push(x);
                    }
                }
                out
            }};
        }
        let encoded = match self.target_format {
            SampleFormat::Pcm16 => EncodedAudioBlock::Pcm16(enc!(frames, |c, r| self
                .q_fixed(c, r, gain, 16, &mut st)
                as i16)),
            SampleFormat::Pcm32Int => EncodedAudioBlock::Pcm32Int(enc!(frames, |c, r| self
                .q_fixed(c, r, gain, 32, &mut st)
                as i32)),
            SampleFormat::Pcm24 => {
                let mut out = vec![Vec::with_capacity(frames * 3); n];
                for (c, src) in input.iter().enumerate() {
                    for &r in *src {
                        let b = encode_i24_le(self.q_fixed(c, r, gain, 24, &mut st) as i32);
                        cs = fnv1a_64_update(cs, &b);
                        out[c].extend_from_slice(&b);
                    }
                }
                EncodedAudioBlock::Pcm24LeBytes(out)
            }
            SampleFormat::Float32 => EncodedAudioBlock::Float32(enc!(frames, |_c, r| {
                let s = sanitize_sample(r, gain, &mut st);
                let x = s as f32;
                st.quantization_error_sq_sum += (f64::from(x) - s).powi(2);
                st.processed_samples += 1;
                x
            })),
            SampleFormat::Float64 => EncodedAudioBlock::Float64(enc!(frames, |_c, r| {
                st.processed_samples += 1;
                sanitize_sample(r, gain, &mut st)
            })),
        };
        Ok(QuantizedBlockResult {
            encoded,
            stats: st,
            block_checksum: cs,
        })
    }
}

fn sanitize_sample(raw: f64, gain: f64, st: &mut QuantizationStats) -> f64 {
    let s = raw * gain;
    if raw.is_finite() && s.is_finite() {
        return s;
    }
    st.sanitized_non_finite_samples += 1;
    0.0
}

pub fn encode_i24_le(sample: i32) -> [u8; 3] {
    let b = sample.clamp(PCM24_MIN, PCM24_MAX).to_le_bytes();
    [b[0], b[1], b[2]]
}

pub fn decode_i24_le(bytes: [u8; 3]) -> i32 {
    let sign = if (bytes[2] & 0x80) != 0 { 0xff } else { 0x00 };
    i32::from_le_bytes([bytes[0], bytes[1], bytes[2], sign])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoudnessStandard {
    EbuR128,
    AtscA85,
    StreamingStandard,
    AppleMusic,
    BroadcastCnGy262,
    Custom {
        target_lufs: f64,
        true_peak_ceiling_dbtp: f64,
    },
}

impl LoudnessStandard {
    pub fn target_lufs(self) -> f64 {
        match self {
            Self::EbuR128 => -23.0,
            Self::AtscA85 | Self::BroadcastCnGy262 => -24.0,
            Self::StreamingStandard => -14.0,
            Self::AppleMusic => -16.0,
            Self::Custom { target_lufs, .. } => target_lufs,
        }
    }

    pub fn true_peak_ceiling_dbtp(self) -> f64 {
        match self {
            Self::EbuR128 | Self::StreamingStandard | Self::AppleMusic => -1.0,
            Self::AtscA85 | Self::BroadcastCnGy262 => -2.0,
            Self::Custom {
                true_peak_ceiling_dbtp,
                ..
            } => true_peak_ceiling_dbtp,
        }
    }

    pub fn validate(self) -> Result<(), E> {
        let (l, tp) = (self.target_lufs(), self.true_peak_ceiling_dbtp());
        bail!(
            !l.is_finite() || !(-70.0..=-5.0).contains(&l),
            E::InvalidLoudnessParameter("目标响度须在 -70..=-5 LUFS".into())
        );
        bail!(
            !tp.is_finite() || !(-12.0..=0.0).contains(&tp),
            E::InvalidLoudnessParameter("真峰值天花板须在 -12..=0 dBTP".into())
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NormalizationMode {
    Off,
    SamplePeakOnly,
    TruePeakOnly,
    IntegratedLufsWithTruePeakCeiling,
    BatchRelativeGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeakProtectionAction {
    None,
    GainBackedOff,
    SoftLimiterRequired,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizationPolicy {
    pub mode: NormalizationMode,
    pub standard: LoudnessStandard,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub allow_gain_backoff_for_true_peak: bool,
}

impl NormalizationPolicy {
    pub fn validate(&self) -> Result<(), E> {
        self.standard.validate()?;
        bail!(
            !self.max_boost_db.is_finite() || !(0.0..=36.0).contains(&self.max_boost_db),
            E::InvalidGainLimit("最大增益提升须在 0..=36 dB".into())
        );
        bail!(
            !self.max_cut_db.is_finite() || !(0.0..=60.0).contains(&self.max_cut_db),
            E::InvalidGainLimit("最大增益衰减须在 0..=60 dB".into())
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessAnalysis {
    pub integrated_lufs: f64,
    pub momentary_max_lufs: f64,
    pub sample_peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub gated_block_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizationGainDecision {
    pub raw_requested_gain_db: f64,
    pub applied_gain_db: f64,
    pub applied_linear_gain: f64,
    pub predicted_integrated_lufs: f64,
    pub predicted_true_peak_dbtp: f64,
    pub peak_protection: PeakProtectionAction,
    pub required_limiter_reduction_db: f64,
    pub note: String,
}

struct Biquad([f64; 5], f64, f64);

impl Biquad {
    fn k_pair(sr: u32) -> (Self, Self) {
        let f = f64::from(sr);
        let k = (PI * 1_681.974_450_955_533 / f).tan();
        let vh = 10.0_f64.powf(3.999_843_853_973_347 / 20.0);
        let (vb, k2, kq) = (
            vh.powf(0.499_666_774_154_541_6),
            k * k,
            k / 0.707_175_236_955_419_6,
        );
        let kh = (PI * 38.135_470_876_024_44 / f).tan();
        let (h2, hq) = (kh * kh, kh / 0.500_327_037_323_877_3);
        let s = [
            vh + vb * kq + k2,
            2.0 * (k2 - vh),
            vh - vb * kq + k2,
            2.0 * (k2 - 1.0),
            1.0 - kq + k2,
        ];
        let h = [1.0, -2.0, 1.0, 2.0 * (h2 - 1.0), 1.0 - hq + h2];
        (
            Self(s.map(|v| v / (1.0 + kq + k2)), 0.0, 0.0),
            Self(h.map(|v| v / (1.0 + hq + h2)), 0.0, 0.0),
        )
    }

    fn step(&mut self, x: f64) -> f64 {
        let y = self.0[0] * x + self.1;
        self.1 = self.0[1] * x - self.0[3] * y + self.2;
        self.2 = self.0[2] * x - self.0[4] * y;
        y
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1e-12 {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}

pub fn analyze_multichannel_loudness(
    channels: &[&[f64]],
    layout: ChannelLayout,
    sr: u32,
) -> Result<LoudnessAnalysis, E> {
    layout.validate()?;
    validate_sr(sr)?;
    let frames = validate_channels(channels, usize::from(layout.channel_count()))?;
    let weights = layout.loudness_channel_weights();
    let (mut flt, mut sp, mut tp) = (Vec::with_capacity(channels.len()), 0.0_f64, 0.0_f64);
    for ch in channels {
        let (mut shelf, mut hp) = Biquad::k_pair(sr);
        let mut kc = Vec::with_capacity(frames);
        for (i, &raw) in ch.iter().enumerate() {
            let s = if raw.is_finite() { raw } else { 0.0 };
            sp = sp.max(s.abs());
            tp = tp.max(s.abs());
            for ph in OS4_PHASES {
                let acc: f64 = ph
                    .iter()
                    .enumerate()
                    .filter_map(|(t, &c)| {
                        (i + t)
                            .checked_sub(1)
                            .and_then(|p| ch.get(p))
                            .filter(|v| v.is_finite())
                            .map(|&v| v * c)
                    })
                    .sum();
                tp = tp.max(acc.abs());
            }
            kc.push(hp.step(shelf.step(s)));
        }
        flt.push(kc);
    }
    let blen = ((f64::from(sr) * 0.4).round() as usize).clamp(1, frames);
    let hop = ((f64::from(sr) * 0.1).round() as usize).max(1);
    let (mut blocks, mut start) = (Vec::new(), 0usize);
    while start + blen <= frames {
        let p: f64 = flt
            .iter()
            .zip(&weights)
            .map(|(f, &w)| {
                w * f[start..start + blen].iter().map(|v| v * v).sum::<f64>() / (blen as f64)
            })
            .sum();
        let l = if p > 1e-12 {
            -0.691 + 10.0 * p.log10()
        } else {
            -120.0
        };
        if l > -70.0 {
            blocks.push((p, l));
        }
        if frames == blen {
            break;
        }
        start += hop;
    }
    bail!(blocks.is_empty(), E::SilentProgramMaterial);
    let abs_mean = blocks.iter().map(|&(p, _)| p).sum::<f64>() / (blocks.len() as f64);
    let rel_th = -0.691 + 10.0 * abs_mean.log10() - 10.0;
    let (mut rs, mut rc, mut mm) = (0.0, 0usize, f64::NEG_INFINITY);
    for &(p, l) in &blocks {
        mm = mm.max(l);
        if l > rel_th {
            rs += p;
            rc += 1;
        }
    }
    let fp = if rc > 0 { rs / (rc as f64) } else { abs_mean };
    Ok(LoudnessAnalysis {
        integrated_lufs: -0.691 + 10.0 * fp.log10(),
        momentary_max_lufs: mm,
        sample_peak_dbfs: linear_to_db(sp),
        true_peak_dbtp: linear_to_db(tp),
        gated_block_count: rc.max(1),
    })
}

fn decide_gain(
    a: &LoudnessAnalysis,
    raw: f64,
    applied: f64,
    backoff: bool,
    over: f64,
    tag: &str,
) -> NormalizationGainDecision {
    use PeakProtectionAction as P;
    let (prot, gr, note) = match (backoff, over > 0.0) {
        (true, _) => (P::GainBackedOff, 0.0, format!("{tag}回退 {over:.2} dB")),
        (false, true) => (
            P::SoftLimiterRequired,
            over,
            format!("{tag}限幅 {over:.2} dB"),
        ),
        _ => (P::None, 0.0, format!("{tag}增益 {applied:+.2} dB")),
    };
    NormalizationGainDecision {
        raw_requested_gain_db: raw,
        applied_gain_db: applied,
        applied_linear_gain: db_to_linear(applied),
        predicted_integrated_lufs: a.integrated_lufs + applied,
        predicted_true_peak_dbtp: a.true_peak_dbtp + applied - gr,
        peak_protection: prot,
        required_limiter_reduction_db: gr,
        note,
    }
}

pub fn compute_normalization_gain(
    a: &LoudnessAnalysis,
    p: &NormalizationPolicy,
) -> Result<NormalizationGainDecision, E> {
    use NormalizationMode as M;
    p.validate()?;
    if p.mode == M::Off {
        return Ok(decide_gain(a, 0.0, 0.0, false, 0.0, "关闭归一化"));
    }
    let ceil = p.standard.true_peak_ceiling_dbtp();
    let raw = match p.mode {
        M::SamplePeakOnly => ceil - a.sample_peak_dbfs,
        M::TruePeakOnly => ceil - a.true_peak_dbtp,
        _ => p.standard.target_lufs() - a.integrated_lufs,
    };
    let cl = raw.clamp(-p.max_cut_db, p.max_boost_db);
    let over = (a.true_peak_dbtp + cl - ceil).max(0.0);
    let bo = over > 0.0 && p.allow_gain_backoff_for_true_peak;
    let ap = if bo {
        (cl - over).clamp(-p.max_cut_db, p.max_boost_db)
    } else {
        cl
    };
    Ok(decide_gain(a, raw, ap, bo, over, ""))
}

pub fn compute_batch_relative_gains(
    analyses: &BTreeMap<String, LoudnessAnalysis>,
    ref_id: Option<&str>,
    p: &NormalizationPolicy,
) -> Result<BTreeMap<String, NormalizationGainDecision>, E> {
    p.validate()?;
    bail!(analyses.is_empty(), E::EmptyAudioBuffer);
    let anchor = match ref_id {
        Some(id) => {
            analyses
                .get(id)
                .ok_or_else(|| E::JobNotFound(id.into()))?
                .integrated_lufs
        }
        None => analyses
            .values()
            .fold(f64::NEG_INFINITY, |m, a| m.max(a.integrated_lufs)),
    };
    let ceil = p.standard.true_peak_ceiling_dbtp();
    let raw = p.standard.target_lufs() - anchor;
    let cl = raw.clamp(-p.max_cut_db, p.max_boost_db);
    let worst = analyses.values().fold(0.0_f64, |m, a| {
        m.max((a.true_peak_dbtp + cl - ceil).max(0.0))
    });
    let bo = worst > 0.0 && p.allow_gain_backoff_for_true_peak;
    let sh = if bo {
        (cl - worst).clamp(-p.max_cut_db, p.max_boost_db)
    } else {
        cl
    };
    Ok(analyses
        .iter()
        .map(|(id, a)| {
            let over = if bo {
                worst
            } else {
                (a.true_peak_dbtp + sh - ceil).max(0.0)
            };
            (id.clone(), decide_gain(a, raw, sh, bo, over, "共享"))
        })
        .collect())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobState {
    Pending,
    Analyzing,
    Rendering,
    Verifying,
    Paused,
    Completed,
    Failed {
        error_code: String,
        message: String,
        retryable: bool,
    },
    Skipped {
        reason: String,
    },
    Cancelled,
}

impl JobState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Pending => "待处理",
            Self::Analyzing => "响度分析中",
            Self::Rendering => "离线渲染中",
            Self::Verifying => "校验中",
            Self::Paused => "已暂停",
            Self::Completed => "已完成",
            Self::Failed { .. } => "已失败",
            Self::Skipped { .. } => "已跳过",
            Self::Cancelled => "已取消",
        }
    }

    pub fn can_transition_to(&self, next: &Self) -> bool {
        use JobState as J;
        matches!(
            (self, next),
            (
                J::Pending,
                J::Analyzing | J::Rendering | J::Skipped { .. } | J::Cancelled
            ) | (
                J::Analyzing,
                J::Rendering | J::Paused | J::Failed { .. } | J::Cancelled
            ) | (
                J::Rendering,
                J::Verifying | J::Paused | J::Failed { .. } | J::Cancelled
            ) | (J::Verifying, J::Completed | J::Failed { .. } | J::Cancelled)
                | (J::Paused, J::Analyzing | J::Rendering | J::Cancelled)
                | (
                    J::Failed {
                        retryable: true,
                        ..
                    },
                    J::Pending | J::Analyzing | J::Rendering
                )
                | (J::Failed { .. }, J::Cancelled)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportCheckpoint {
    pub completed_frames: u64,
    pub total_frames: u64,
    pub last_chunk_index: u32,
    pub rolling_checksum: u64,
    pub dither_rng_states: Vec<u64>,
    pub temp_output_path: String,
    pub updated_epoch_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemExportJob {
    pub job_id: String,
    pub stem_name: String,
    pub relative_output_path: String,
    pub layout: ChannelLayout,
    pub sample_rate_hz: u32,
    pub sample_format: SampleFormat,
    pub total_frames: u64,
    pub state: JobState,
    pub attempt_count: u32,
    pub max_retries: u32,
    pub applied_gain_db: Option<f64>,
    pub checkpoint: Option<ExportCheckpoint>,
    pub final_checksum: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeAction {
    SkipCompleted,
    ResumeFromCheckpoint {
        resume_frame: u64,
        next_chunk_index: u32,
    },
    StartOrRestartFromZero,
    BlockedPermanentFailure(String),
    SkipTerminal(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumePlan {
    pub manifest_id: String,
    pub actions: BTreeMap<String, ResumeAction>,
    pub resumable_count: usize,
    pub restart_count: usize,
    pub completed_count: usize,
    pub blocked_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchProgressSummary {
    pub total_jobs: usize,
    pub completed_jobs: usize,
    pub active_jobs: usize,
    pub failed_jobs: usize,
    pub pending_jobs: usize,
    pub total_frames: u64,
    pub completed_frames: u64,
    pub completion_ratio: f64,
    pub estimated_remaining_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportManifest {
    pub schema_version: u32,
    pub manifest_id: String,
    pub project_name: String,
    pub export_root: String,
    pub config_fingerprint: u64,
    pub created_epoch_ms: u64,
    pub updated_epoch_ms: u64,
    pub execution_order: Vec<String>,
    pub jobs: BTreeMap<String, StemExportJob>,
}

impl ExportManifest {
    pub fn new(
        manifest_id: String,
        project_name: String,
        export_root: String,
        config_fingerprint: u64,
        created_epoch_ms: u64,
    ) -> Result<Self, E> {
        bail!(
            manifest_id.trim().is_empty()
                || export_root.trim().is_empty()
                || export_root.contains(".."),
            E::InvalidExportPath("清单编号或导出根目录非法".into())
        );
        Ok(Self {
            schema_version: SPEC_SCHEMA_VERSION,
            manifest_id,
            project_name,
            export_root,
            config_fingerprint,
            created_epoch_ms,
            updated_epoch_ms: created_epoch_ms,
            execution_order: Vec::new(),
            jobs: BTreeMap::new(),
        })
    }

    pub fn add_job(&mut self, job: StemExportJob, epoch_ms: u64) -> Result<(), E> {
        job.layout.validate()?;
        validate_sr(job.sample_rate_hz)?;
        bail!(
            job.job_id.trim().is_empty() || job.max_retries > 10,
            E::InvalidExportPath("任务编号或重试上限非法".into())
        );
        bail!(
            self.jobs.contains_key(&job.job_id),
            E::DuplicateJobId(job.job_id)
        );
        self.execution_order.push(job.job_id.clone());
        self.jobs.insert(job.job_id.clone(), job);
        self.updated_epoch_ms = epoch_ms;
        Ok(())
    }

    pub fn transition_job(&mut self, job_id: &str, next: JobState, epoch_ms: u64) -> Result<(), E> {
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| E::JobNotFound(job_id.into()))?;
        bail!(
            !job.state.can_transition_to(&next),
            E::InvalidStateTransition(
                job_id.into(),
                job.state.label_zh().into(),
                next.label_zh().into()
            )
        );
        if matches!(next, JobState::Analyzing | JobState::Rendering)
            && matches!(job.state, JobState::Pending | JobState::Failed { .. })
        {
            job.attempt_count = job.attempt_count.saturating_add(1);
        }
        job.state = next;
        self.updated_epoch_ms = epoch_ms;
        Ok(())
    }

    pub fn record_checkpoint(&mut self, job_id: &str, cp: ExportCheckpoint) -> Result<(), E> {
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| E::JobNotFound(job_id.into()))?;
        if !matches!(job.state, JobState::Rendering | JobState::Paused) {
            return Err(E::InvalidStateTransition(
                job_id.into(),
                job.state.label_zh().into(),
                "写入检查点".into(),
            ));
        }
        let bad = cp.total_frames == 0
            || cp.completed_frames > cp.total_frames
            || cp.total_frames != job.total_frames
            || cp.dither_rng_states.len() != usize::from(job.layout.channel_count())
            || cp.temp_output_path.trim().is_empty();
        let msg = if bad {
            Some("检查点参数非法")
        } else if job
            .checkpoint
            .as_ref()
            .is_some_and(|p| cp.completed_frames < p.completed_frames)
        {
            Some("检查点帧进度发生倒退")
        } else {
            None
        };
        if let Some(m) = msg {
            return Err(E::CheckpointValidationFailed(job_id.into(), m.into()));
        }
        self.updated_epoch_ms = cp.updated_epoch_ms;
        job.checkpoint = Some(cp);
        Ok(())
    }

    pub fn mark_completed(&mut self, job_id: &str, checksum: u64, epoch_ms: u64) -> Result<(), E> {
        self.transition_job(job_id, JobState::Completed, epoch_ms)?;
        if let Some(job) = self.jobs.get_mut(job_id) {
            job.final_checksum = Some(checksum);
            if let Some(cp) = &mut job.checkpoint {
                cp.completed_frames = job.total_frames;
                cp.rolling_checksum = checksum;
                cp.updated_epoch_ms = epoch_ms;
            }
        }
        Ok(())
    }

    pub fn plan_resume(&self, fp: u64, temp_files: &BTreeSet<String>) -> Result<ResumePlan, E> {
        use JobState as J;
        use ResumeAction as R;
        if self.config_fingerprint != fp {
            return Err(E::ManifestFingerprintMismatch(self.config_fingerprint, fp));
        }
        let (mut actions, mut c) = (BTreeMap::new(), [0usize; 4]);
        for j in self
            .execution_order
            .iter()
            .filter_map(|id| self.jobs.get(id))
        {
            let cp = j.checkpoint.as_ref().filter(|x| {
                x.completed_frames > 0
                    && x.completed_frames < j.total_frames
                    && temp_files.contains(&x.temp_output_path)
            });
            let ok = matches!(j.state, J::Rendering | J::Paused | J::Verifying)
                || matches!(j.state, J::Failed { retryable: true, .. } if j.attempt_count < j.max_retries);
            let act = match &j.state {
                J::Completed => R::SkipCompleted,
                J::Skipped { .. } | J::Cancelled => R::SkipTerminal(j.state.label_zh().into()),
                _ if ok => match cp {
                    Some(x) => R::ResumeFromCheckpoint {
                        resume_frame: x.completed_frames,
                        next_chunk_index: x.last_chunk_index + 1,
                    },
                    None => R::StartOrRestartFromZero,
                },
                J::Failed {
                    retryable, message, ..
                } => {
                    let p = if !*retryable {
                        "不可重试"
                    } else {
                        "超过重试上限"
                    };
                    R::BlockedPermanentFailure(format!("{p}：{message}"))
                }
                _ => R::StartOrRestartFromZero,
            };
            match &act {
                R::ResumeFromCheckpoint { .. } => c[0] += 1,
                R::StartOrRestartFromZero => c[1] += 1,
                R::SkipCompleted => c[2] += 1,
                R::BlockedPermanentFailure(_) => c[3] += 1,
                R::SkipTerminal(_) => {}
            }
            actions.insert(j.job_id.clone(), act);
        }
        Ok(ResumePlan {
            manifest_id: self.manifest_id.clone(),
            actions,
            resumable_count: c[0],
            restart_count: c[1],
            completed_count: c[2],
            blocked_count: c[3],
        })
    }

    pub fn progress_summary(&self) -> BatchProgressSummary {
        use JobState as J;
        let (mut c, mut tf, mut cf, mut rb) = ([0usize; 4], 0u64, 0u64, 0u64);
        for j in self.jobs.values() {
            tf = tf.saturating_add(j.total_frames);
            let cp = j
                .checkpoint
                .as_ref()
                .map_or(0, |x| x.completed_frames.min(j.total_frames));
            let (b, done) = match &j.state {
                J::Completed => (Some(0), j.total_frames),
                J::Analyzing | J::Rendering | J::Verifying => (Some(1), cp),
                J::Failed { .. } => (Some(2), cp),
                J::Paused => (Some(3), cp),
                J::Pending => (Some(3), 0),
                J::Skipped { .. } | J::Cancelled => (None, j.total_frames),
            };
            if let Some(i) = b {
                c[i] += 1;
            }
            cf = cf.saturating_add(done);
            let bpf =
                u64::from(j.layout.channel_count()) * (j.sample_format.bytes_per_sample() as u64);
            rb = rb.saturating_add(j.total_frames.saturating_sub(done).saturating_mul(bpf));
        }
        BatchProgressSummary {
            total_jobs: self.jobs.len(),
            completed_jobs: c[0],
            active_jobs: c[1],
            failed_jobs: c[2],
            pending_jobs: c[3],
            total_frames: tf,
            completed_frames: cf,
            completion_ratio: if tf == 0 {
                1.0
            } else {
                (cf as f64) / (tf as f64)
            },
            estimated_remaining_bytes: rb,
        }
    }

    pub fn manifest_digest(&self) -> u64 {
        fnv1a_64(format!("{self:?}").as_bytes())
    }

    pub fn verify_integrity(&self, expected: u64) -> Result<(), E> {
        let actual = self.manifest_digest();
        bail!(
            actual != expected,
            E::ManifestIntegrityMismatch(expected, actual)
        );
        Ok(())
    }
}

pub fn compute_config_fingerprint(
    naming: &StemNamingConfig,
    target_format: SampleFormat,
    sample_rate_hz: u32,
    dither_mode: DitherMode,
    shaping: NoiseShapingProfile,
    policy: &NormalizationPolicy,
) -> u64 {
    fnv1a_64(format!("{SPEC_SCHEMA_VERSION}|{naming:?}|{target_format:?}|{sample_rate_hz}|{dither_mode:?}|{shaping:?}|{policy:?}").as_bytes())
}

fn validate_sr(sr: u32) -> Result<(), E> {
    bail!(!(8_000..=384_000).contains(&sr), E::InvalidSampleRate(sr));
    Ok(())
}

fn validate_channels(channels: &[&[f64]], expected: usize) -> Result<usize, E> {
    bail!(
        channels.len() != expected,
        E::ChannelCountMismatch(expected, channels.len())
    );
    let frames = match channels.first() {
        Some(f) if !f.is_empty() => f.len(),
        _ => return Err(E::EmptyAudioBuffer),
    };
    for (i, ch) in channels.iter().enumerate() {
        bail!(
            ch.len() != frames,
            E::FrameCountMismatch(i, frames, ch.len())
        );
    }
    Ok(frames)
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    fnv1a_64_update(0xcbf2_9ce4_8422_2325, bytes)
}

pub fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests;
