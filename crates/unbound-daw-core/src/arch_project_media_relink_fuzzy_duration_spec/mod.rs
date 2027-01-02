use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveformFingerprint {
    pub bins: Vec<u16>,
    pub zero_crossing_rate_permille: u16,
    pub crest_factor_permille: u16,
    pub fnv64_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingMediaRef {
    pub media_id: String,
    pub target_file_name: String,
    pub original_path: String,
    pub duration_samples: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub target_file_size_bytes: Option<u64>,
    pub waveform_fingerprint: Option<WaveformFingerprint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateMediaFile {
    pub candidate_id: String,
    pub file_name: String,
    pub resolved_path: String,
    pub duration_samples: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub file_size_bytes: u64,
    pub waveform_fingerprint: Option<WaveformFingerprint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelinkConfidenceBand {
    Exact,
    High,
    Medium,
    Low,
    Rejected,
}

impl RelinkConfidenceBand {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Exact => "精确匹配",
            Self::High => "高置信度",
            Self::Medium => "中等置信度",
            Self::Low => "低置信度",
            Self::Rejected => "已拒绝",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchDimension {
    Duration,
    Waveform,
    FileName,
    ChannelLayout,
    SampleRate,
    FileSize,
}

impl MatchDimension {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Duration => "时长",
            Self::Waveform => "波形指纹",
            Self::FileName => "文件名",
            Self::ChannelLayout => "声道布局",
            Self::SampleRate => "采样率",
            Self::FileSize => "文件大小",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkScoreWeights {
    pub duration_weight: u32,
    pub waveform_weight: u32,
    pub filename_weight: u32,
    pub format_weight: u32,
}

impl Default for RelinkScoreWeights {
    fn default() -> Self {
        Self {
            duration_weight: 350,
            waveform_weight: 400,
            filename_weight: 150,
            format_weight: 100,
        }
    }
}

impl RelinkScoreWeights {
    pub fn total(&self) -> u32 {
        self.duration_weight
            .saturating_add(self.waveform_weight)
            .saturating_add(self.filename_weight)
            .saturating_add(self.format_weight)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkRuleConfig {
    pub max_duration_tolerance_ms: u64,
    pub max_duration_ratio_permille: u32,
    pub min_waveform_similarity_permille: u32,
    pub min_total_score_permille: u32,
    pub exact_confidence_threshold_permille: u32,
    pub high_confidence_threshold_permille: u32,
    pub medium_confidence_threshold_permille: u32,
    pub tie_margin_permille: u32,
    pub allow_sample_rate_mismatch: bool,
    pub allow_channel_mismatch: bool,
    pub max_candidates_per_missing: usize,
    pub weights: RelinkScoreWeights,
}

impl Default for RelinkRuleConfig {
    fn default() -> Self {
        Self {
            max_duration_tolerance_ms: 250,
            max_duration_ratio_permille: 50,
            min_waveform_similarity_permille: 700,
            min_total_score_permille: 600,
            exact_confidence_threshold_permille: 970,
            high_confidence_threshold_permille: 850,
            medium_confidence_threshold_permille: 700,
            tie_margin_permille: 20,
            allow_sample_rate_mismatch: true,
            allow_channel_mismatch: false,
            max_candidates_per_missing: 5,
            weights: RelinkScoreWeights::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkDiagnostic {
    pub code: String,
    pub dimension: MatchDimension,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateMatchScore {
    pub candidate_id: String,
    pub resolved_path: String,
    pub duration_delta_ms: u64,
    pub duration_score_permille: u32,
    pub waveform_score_permille: Option<u32>,
    pub filename_score_permille: u32,
    pub format_score_permille: u32,
    pub total_score_permille: u32,
    pub confidence: RelinkConfidenceBand,
    pub diagnostics: Vec<RelinkDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingMediaResolution {
    pub media_id: String,
    pub candidates: Vec<CandidateMatchScore>,
    pub auto_relink_candidate_id: Option<String>,
    pub requires_manual_review: bool,
    pub ambiguous_tie: bool,
    pub summary_message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchRelinkPlan {
    pub resolutions: BTreeMap<String, MissingMediaResolution>,
    pub auto_relink_count: usize,
    pub manual_review_count: usize,
    pub unmatched_count: usize,
    pub used_candidate_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelinkSpecError {
    InvalidConfig(String),
    InvalidMediaRef(String),
    InvalidCandidate(String),
    InvalidFingerprint(String),
}

impl fmt::Display for RelinkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "重链接配置无效：{}", msg),
            Self::InvalidMediaRef(msg) => write!(f, "丢失素材引用无效：{}", msg),
            Self::InvalidCandidate(msg) => write!(f, "候选文件无效：{}", msg),
            Self::InvalidFingerprint(msg) => write!(f, "波形指纹无效：{}", msg),
        }
    }
}

impl std::error::Error for RelinkSpecError {}

fn to_u64_or(val: u128, fallback: u64) -> u64 {
    match u64::try_from(val) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn to_u32_or(val: u128, fallback: u32) -> u32 {
    match u32::try_from(val) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn u64_to_u32_or(val: u64, fallback: u32) -> u32 {
    match u32::try_from(val) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn usize_to_u32_or(val: usize, fallback: u32) -> u32 {
    match u32::try_from(val) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn u64_to_u16_or(val: u64, fallback: u16) -> u16 {
    match u16::try_from(val) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

pub fn compute_fingerprint_digest(bins: &[u16], zcr_permille: u16, crest_permille: u16) -> u64 {
    let mut hash: u64 = 14695981039346656037;
    let prime: u64 = 1099511628211;
    for byte in zcr_permille.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(prime);
    }
    for byte in crest_permille.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(prime);
    }
    for bin in bins {
        for byte in bin.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    }
    hash
}

pub fn build_waveform_fingerprint(
    bins: Vec<u16>,
    zero_crossing_rate_permille: u16,
    crest_factor_permille: u16,
) -> Result<WaveformFingerprint, RelinkSpecError> {
    if bins.is_empty() {
        return Err(RelinkSpecError::InvalidFingerprint(
            "波形指纹能量分箱不能为空".to_string(),
        ));
    }
    if zero_crossing_rate_permille > 1000 {
        return Err(RelinkSpecError::InvalidFingerprint(
            "过零率千分比必须位于 0 到 1000 之间".to_string(),
        ));
    }
    let fnv64_digest =
        compute_fingerprint_digest(&bins, zero_crossing_rate_permille, crest_factor_permille);
    Ok(WaveformFingerprint {
        bins,
        zero_crossing_rate_permille,
        crest_factor_permille,
        fnv64_digest,
    })
}

pub fn validate_fingerprint(fp: &WaveformFingerprint) -> Result<(), RelinkSpecError> {
    if fp.bins.is_empty() {
        return Err(RelinkSpecError::InvalidFingerprint(
            "波形指纹能量分箱不能为空".to_string(),
        ));
    }
    if fp.zero_crossing_rate_permille > 1000 {
        return Err(RelinkSpecError::InvalidFingerprint(
            "过零率千分比必须位于 0 到 1000 之间".to_string(),
        ));
    }
    let ref_digest = compute_fingerprint_digest(
        &fp.bins,
        fp.zero_crossing_rate_permille,
        fp.crest_factor_permille,
    );
    if fp.fnv64_digest != ref_digest {
        return Err(RelinkSpecError::InvalidFingerprint(
            "波形指纹摘要与分箱内容不一致".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_config(config: &RelinkRuleConfig) -> Result<(), RelinkSpecError> {
    if config.max_duration_ratio_permille > 1000 {
        return Err(RelinkSpecError::InvalidConfig(
            "时长相对容差千分比不能超过 1000".to_string(),
        ));
    }
    if config.min_waveform_similarity_permille > 1000 {
        return Err(RelinkSpecError::InvalidConfig(
            "最低波形相似度千分比不能超过 1000".to_string(),
        ));
    }
    if config.min_total_score_permille > 1000 {
        return Err(RelinkSpecError::InvalidConfig(
            "最低总分阈值千分比不能超过 1000".to_string(),
        ));
    }
    if config.exact_confidence_threshold_permille > 1000
        || config.high_confidence_threshold_permille > 1000
        || config.medium_confidence_threshold_permille > 1000
    {
        return Err(RelinkSpecError::InvalidConfig(
            "置信度分层阈值不能超过 1000".to_string(),
        ));
    }
    if config.exact_confidence_threshold_permille < config.high_confidence_threshold_permille
        || config.high_confidence_threshold_permille < config.medium_confidence_threshold_permille
    {
        return Err(RelinkSpecError::InvalidConfig(
            "置信度分层阈值必须满足 精确 >= 高 >= 中".to_string(),
        ));
    }
    if config.max_candidates_per_missing == 0 {
        return Err(RelinkSpecError::InvalidConfig(
            "每个丢失素材的最大候选数必须大于 0".to_string(),
        ));
    }
    if config.weights.total() != 1000 {
        return Err(RelinkSpecError::InvalidConfig(format!(
            "评分权重之和必须等于 1000，当前为 {}",
            config.weights.total()
        )));
    }
    Ok(())
}

pub fn validate_missing_ref(item: &MissingMediaRef) -> Result<(), RelinkSpecError> {
    if item.media_id.trim().is_empty() {
        return Err(RelinkSpecError::InvalidMediaRef(
            "素材编号不能为空".to_string(),
        ));
    }
    if item.target_file_name.trim().is_empty() {
        return Err(RelinkSpecError::InvalidMediaRef(
            "期望文件名不能为空".to_string(),
        ));
    }
    if item.sample_rate_hz == 0 {
        return Err(RelinkSpecError::InvalidMediaRef(
            "采样率必须大于 0".to_string(),
        ));
    }
    if item.channel_count == 0 {
        return Err(RelinkSpecError::InvalidMediaRef(
            "声道数必须大于 0".to_string(),
        ));
    }
    if let Some(fp) = &item.waveform_fingerprint {
        validate_fingerprint(fp)?;
    }
    Ok(())
}

pub fn validate_candidate(candidate: &CandidateMediaFile) -> Result<(), RelinkSpecError> {
    if candidate.candidate_id.trim().is_empty() {
        return Err(RelinkSpecError::InvalidCandidate(
            "候选文件编号不能为空".to_string(),
        ));
    }
    if candidate.file_name.trim().is_empty() {
        return Err(RelinkSpecError::InvalidCandidate(
            "候选文件名不能为空".to_string(),
        ));
    }
    if candidate.resolved_path.trim().is_empty() {
        return Err(RelinkSpecError::InvalidCandidate(
            "候选文件路径不能为空".to_string(),
        ));
    }
    if candidate.sample_rate_hz == 0 {
        return Err(RelinkSpecError::InvalidCandidate(
            "候选文件采样率必须大于 0".to_string(),
        ));
    }
    if candidate.channel_count == 0 {
        return Err(RelinkSpecError::InvalidCandidate(
            "候选文件声道数必须大于 0".to_string(),
        ));
    }
    if let Some(fp) = &candidate.waveform_fingerprint {
        validate_fingerprint(fp)?;
    }
    Ok(())
}

pub fn duration_ms(samples: u64, sample_rate_hz: u32) -> Result<u64, RelinkSpecError> {
    if sample_rate_hz == 0 {
        return Err(RelinkSpecError::InvalidMediaRef(
            "计算时长时采样率不能为 0".to_string(),
        ));
    }
    let numerator = u128::from(samples).saturating_mul(1000);
    let denom = u128::from(sample_rate_hz);
    let ms = numerator / denom;
    u64::try_from(ms)
        .map_err(|_| RelinkSpecError::InvalidMediaRef("时长毫秒数超出 u64 表示范围".to_string()))
}

pub fn compute_duration_score(
    missing: &MissingMediaRef,
    candidate: &CandidateMediaFile,
    config: &RelinkRuleConfig,
) -> Result<(u64, u32), RelinkSpecError> {
    let target_ms = duration_ms(missing.duration_samples, missing.sample_rate_hz)?;
    let actual_ms = duration_ms(candidate.duration_samples, candidate.sample_rate_hz)?;
    let delta_ms = target_ms.abs_diff(actual_ms);
    if delta_ms == 0 {
        return Ok((0, 1000));
    }
    let ratio_limit = (u128::from(target_ms)
        .saturating_mul(u128::from(config.max_duration_ratio_permille)))
        / 1000;
    let ratio_limit_ms = to_u64_or(ratio_limit, u64::MAX);
    let allowed_ms = config.max_duration_tolerance_ms.max(ratio_limit_ms);
    if allowed_ms == 0 || delta_ms > allowed_ms {
        return Ok((delta_ms, 0));
    }
    let penalty = (u128::from(delta_ms).saturating_mul(1000)) / u128::from(allowed_ms);
    let score = 1000u32.saturating_sub(to_u32_or(penalty, 1000));
    Ok((delta_ms, score))
}

fn resample_bins(bins: &[u16], target_len: usize) -> Vec<u16> {
    if target_len == 0 || bins.is_empty() {
        return Vec::new();
    }
    if bins.len() == target_len {
        return bins.to_vec();
    }
    let src_len = bins.len();
    let mut out = Vec::with_capacity(target_len);
    for idx in 0..target_len {
        let start = idx.saturating_mul(src_len) / target_len;
        let raw_end = (idx.saturating_add(1)).saturating_mul(src_len) / target_len;
        let end = raw_end.max(start.saturating_add(1)).min(src_len);
        let mut sum: u64 = 0;
        let mut count: u64 = 0;
        for sample in &bins[start..end] {
            sum = sum.saturating_add(u64::from(*sample));
            count = count.saturating_add(1);
        }
        let avg = if count == 0 { 0 } else { sum / count };
        out.push(u64_to_u16_or(avg, u16::MAX));
    }
    out
}

pub fn compute_waveform_similarity(
    ref_fp: &WaveformFingerprint,
    actual: &WaveformFingerprint,
) -> Result<u32, RelinkSpecError> {
    validate_fingerprint(ref_fp)?;
    validate_fingerprint(actual)?;
    if ref_fp.fnv64_digest == actual.fnv64_digest
        && ref_fp.bins == actual.bins
        && ref_fp.zero_crossing_rate_permille == actual.zero_crossing_rate_permille
        && ref_fp.crest_factor_permille == actual.crest_factor_permille
    {
        return Ok(1000);
    }
    let target_len = ref_fp.bins.len().min(actual.bins.len());
    let left = resample_bins(&ref_fp.bins, target_len);
    let right = resample_bins(&actual.bins, target_len);
    let mut abs_diff_sum: u128 = 0;
    let mut max_sum: u128 = 0;
    for (a, b) in left.iter().zip(right.iter()) {
        abs_diff_sum = abs_diff_sum.saturating_add(u128::from(a.abs_diff(*b)));
        max_sum = max_sum.saturating_add(u128::from((*a).max(*b)));
    }
    let bin_similarity = if max_sum == 0 {
        1000u32
    } else {
        let diff_permille = abs_diff_sum.saturating_mul(1000) / max_sum;
        1000u32.saturating_sub(to_u32_or(diff_permille, 1000))
    };
    let zcr_diff = ref_fp
        .zero_crossing_rate_permille
        .abs_diff(actual.zero_crossing_rate_permille);
    let zcr_similarity = 1000u32.saturating_sub(u32::from(zcr_diff));
    let crest_max = ref_fp
        .crest_factor_permille
        .max(actual.crest_factor_permille);
    let crest_similarity = if crest_max == 0 {
        1000u32
    } else {
        let diff = ref_fp
            .crest_factor_permille
            .abs_diff(actual.crest_factor_permille);
        let penalty = u32::from(diff).saturating_mul(1000) / u32::from(crest_max);
        1000u32.saturating_sub(penalty)
    };
    let weighted = u64::from(bin_similarity)
        .saturating_mul(700)
        .saturating_add(u64::from(zcr_similarity).saturating_mul(150))
        .saturating_add(u64::from(crest_similarity).saturating_mul(150))
        / 1000;
    Ok(u64_to_u32_or(weighted, 0).min(1000))
}

fn split_stem_and_ext(file_name: &str) -> (String, String) {
    let lower = file_name.trim().to_ascii_lowercase();
    match lower.rfind('.') {
        Some(pos) if pos > 0 => (lower[..pos].to_string(), lower[pos + 1..].to_string()),
        _ => (lower, String::new()),
    }
}

fn edit_distance(a: &[char], b: &[char]) -> usize {
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            let del = prev[j + 1] + 1;
            let ins = curr[j] + 1;
            let sub = prev[j] + cost;
            curr[j + 1] = del.min(ins).min(sub);
        }
        prev.copy_from_slice(&curr);
    }
    prev[b.len()]
}

pub fn compute_filename_similarity(target_name: &str, actual_name: &str) -> u32 {
    let (exp_stem, exp_ext) = split_stem_and_ext(target_name);
    let (act_stem, act_ext) = split_stem_and_ext(actual_name);
    if exp_stem == act_stem && exp_ext == act_ext {
        return 1000;
    }
    let exp_chars: Vec<char> = exp_stem.chars().collect();
    let act_chars: Vec<char> = act_stem.chars().collect();
    let max_len = exp_chars.len().max(act_chars.len());
    let stem_score = if max_len == 0 {
        1000u32
    } else {
        let dist = edit_distance(&exp_chars, &act_chars);
        let penalty = (dist.saturating_mul(1000)) / max_len;
        1000u32.saturating_sub(usize_to_u32_or(penalty, 1000))
    };
    let ext_bonus = if !exp_ext.is_empty() && exp_ext == act_ext {
        1000u32
    } else if exp_ext.is_empty() && act_ext.is_empty() {
        1000u32
    } else {
        0u32
    };
    let blended = (u64::from(stem_score).saturating_mul(850)
        + u64::from(ext_bonus).saturating_mul(150))
        / 1000;
    u64_to_u32_or(blended, 0).min(1000)
}

pub fn compute_format_score(
    missing: &MissingMediaRef,
    candidate: &CandidateMediaFile,
    config: &RelinkRuleConfig,
) -> (u32, Vec<RelinkDiagnostic>, bool) {
    let mut diagnostics = Vec::new();
    let mut score: u32 = 1000;
    let mut hard_rejected = false;

    if missing.channel_count != candidate.channel_count {
        if config.allow_channel_mismatch {
            score = score.saturating_sub(300);
            diagnostics.push(RelinkDiagnostic {
                code: "CHANNEL_MISMATCH_WARN".to_string(),
                dimension: MatchDimension::ChannelLayout,
                message: format!(
                    "声道数不一致：期望 {} 声道，候选为 {} 声道",
                    missing.channel_count, candidate.channel_count
                ),
            });
        } else {
            hard_rejected = true;
            score = 0;
            diagnostics.push(RelinkDiagnostic {
                code: "CHANNEL_MISMATCH_REJECT".to_string(),
                dimension: MatchDimension::ChannelLayout,
                message: format!(
                    "策略禁止声道数不一致：期望 {} 声道，候选为 {} 声道",
                    missing.channel_count, candidate.channel_count
                ),
            });
        }
    }

    if missing.sample_rate_hz != candidate.sample_rate_hz {
        if config.allow_sample_rate_mismatch {
            score = score.saturating_sub(150);
            diagnostics.push(RelinkDiagnostic {
                code: "SAMPLE_RATE_MISMATCH_WARN".to_string(),
                dimension: MatchDimension::SampleRate,
                message: format!(
                    "采样率不一致：期望 {} Hz，候选为 {} Hz",
                    missing.sample_rate_hz, candidate.sample_rate_hz
                ),
            });
        } else {
            hard_rejected = true;
            score = 0;
            diagnostics.push(RelinkDiagnostic {
                code: "SAMPLE_RATE_MISMATCH_REJECT".to_string(),
                dimension: MatchDimension::SampleRate,
                message: format!(
                    "策略禁止采样率不一致：期望 {} Hz，候选为 {} Hz",
                    missing.sample_rate_hz, candidate.sample_rate_hz
                ),
            });
        }
    }

    if let Some(target_size) = missing.target_file_size_bytes {
        if target_size > 0 && target_size != candidate.file_size_bytes {
            let diff = target_size.abs_diff(candidate.file_size_bytes);
            let ratio_permille = u128::from(diff).saturating_mul(1000) / u128::from(target_size);
            if ratio_permille > 200 {
                score = score.saturating_sub(150);
                diagnostics.push(RelinkDiagnostic {
                    code: "FILE_SIZE_DRIFT".to_string(),
                    dimension: MatchDimension::FileSize,
                    message: format!(
                        "文件大小偏差较大：期望 {} 字节，候选为 {} 字节",
                        target_size, candidate.file_size_bytes
                    ),
                });
            }
        }
    }

    (score, diagnostics, hard_rejected)
}

fn classify_confidence(score: u32, config: &RelinkRuleConfig) -> RelinkConfidenceBand {
    if score >= config.exact_confidence_threshold_permille {
        RelinkConfidenceBand::Exact
    } else if score >= config.high_confidence_threshold_permille {
        RelinkConfidenceBand::High
    } else if score >= config.medium_confidence_threshold_permille {
        RelinkConfidenceBand::Medium
    } else if score >= config.min_total_score_permille {
        RelinkConfidenceBand::Low
    } else {
        RelinkConfidenceBand::Rejected
    }
}

pub fn score_candidate(
    missing: &MissingMediaRef,
    candidate: &CandidateMediaFile,
    config: &RelinkRuleConfig,
) -> Result<Option<CandidateMatchScore>, RelinkSpecError> {
    validate_config(config)?;
    validate_missing_ref(missing)?;
    validate_candidate(candidate)?;

    let (duration_delta_ms, duration_score_permille) =
        compute_duration_score(missing, candidate, config)?;
    let (format_score_permille, mut diagnostics, hard_rejected) =
        compute_format_score(missing, candidate, config);

    if hard_rejected || duration_score_permille == 0 {
        return Ok(None);
    }

    if duration_delta_ms > 0 {
        diagnostics.push(RelinkDiagnostic {
            code: "DURATION_FUZZY_DELTA".to_string(),
            dimension: MatchDimension::Duration,
            message: format!("存在模糊时长偏差：{} 毫秒", duration_delta_ms),
        });
    }

    let waveform_score_permille = match (
        &missing.waveform_fingerprint,
        &candidate.waveform_fingerprint,
    ) {
        (Some(exp_fp), Some(act_fp)) => {
            let sim = compute_waveform_similarity(exp_fp, act_fp)?;
            if sim < config.min_waveform_similarity_permille {
                return Ok(None);
            }
            diagnostics.push(RelinkDiagnostic {
                code: "WAVEFORM_MATCHED".to_string(),
                dimension: MatchDimension::Waveform,
                message: format!("波形指纹相似度：{}/1000", sim),
            });
            Some(sim)
        }
        _ => None,
    };

    let filename_score_permille =
        compute_filename_similarity(&missing.target_file_name, &candidate.file_name);
    if filename_score_permille < 1000 {
        diagnostics.push(RelinkDiagnostic {
            code: "FILENAME_PARTIAL".to_string(),
            dimension: MatchDimension::FileName,
            message: format!("文件名相似度：{}/1000", filename_score_permille),
        });
    }

    let total_score_permille = match waveform_score_permille {
        Some(wf_score) => {
            let sum = u64::from(duration_score_permille)
                .saturating_mul(u64::from(config.weights.duration_weight))
                .saturating_add(
                    u64::from(wf_score).saturating_mul(u64::from(config.weights.waveform_weight)),
                )
                .saturating_add(
                    u64::from(filename_score_permille)
                        .saturating_mul(u64::from(config.weights.filename_weight)),
                )
                .saturating_add(
                    u64::from(format_score_permille)
                        .saturating_mul(u64::from(config.weights.format_weight)),
                );
            u64_to_u32_or(sum / 1000, 0).min(1000)
        }
        None => {
            let denom = u64::from(
                config
                    .weights
                    .duration_weight
                    .saturating_add(config.weights.filename_weight)
                    .saturating_add(config.weights.format_weight),
            );
            if denom == 0 {
                0
            } else {
                let sum = u64::from(duration_score_permille)
                    .saturating_mul(u64::from(config.weights.duration_weight))
                    .saturating_add(
                        u64::from(filename_score_permille)
                            .saturating_mul(u64::from(config.weights.filename_weight)),
                    )
                    .saturating_add(
                        u64::from(format_score_permille)
                            .saturating_mul(u64::from(config.weights.format_weight)),
                    );
                u64_to_u32_or(sum / denom, 0).min(1000)
            }
        }
    };

    if total_score_permille < config.min_total_score_permille {
        return Ok(None);
    }

    let confidence = classify_confidence(total_score_permille, config);
    Ok(Some(CandidateMatchScore {
        candidate_id: candidate.candidate_id.clone(),
        resolved_path: candidate.resolved_path.clone(),
        duration_delta_ms,
        duration_score_permille,
        waveform_score_permille,
        filename_score_permille,
        format_score_permille,
        total_score_permille,
        confidence,
        diagnostics,
    }))
}

pub fn resolve_missing_media(
    missing: &MissingMediaRef,
    candidates: &[CandidateMediaFile],
    config: &RelinkRuleConfig,
) -> Result<MissingMediaResolution, RelinkSpecError> {
    validate_config(config)?;
    validate_missing_ref(missing)?;

    let mut scored = Vec::new();
    for candidate in candidates {
        if let Some(match_score) = score_candidate(missing, candidate, config)? {
            scored.push(match_score);
        }
    }

    scored.sort_by(|a, b| {
        b.total_score_permille
            .cmp(&a.total_score_permille)
            .then_with(|| a.duration_delta_ms.cmp(&b.duration_delta_ms))
            .then_with(|| a.candidate_id.cmp(&b.candidate_id))
    });
    scored.truncate(config.max_candidates_per_missing);

    if scored.is_empty() {
        return Ok(MissingMediaResolution {
            media_id: missing.media_id.clone(),
            candidates: scored,
            auto_relink_candidate_id: None,
            requires_manual_review: true,
            ambiguous_tie: false,
            summary_message: format!("未找到满足条件的候选文件：{}", missing.target_file_name),
        });
    }

    let best = &scored[0];
    let ambiguous_tie = if scored.len() >= 2 {
        best.total_score_permille
            .saturating_sub(scored[1].total_score_permille)
            <= config.tie_margin_permille
    } else {
        false
    };

    let auto_relink_eligible = matches!(
        best.confidence,
        RelinkConfidenceBand::Exact | RelinkConfidenceBand::High
    ) && !ambiguous_tie;

    let (auto_relink_candidate_id, requires_manual_review, summary_message) =
        if auto_relink_eligible {
            (
                Some(best.candidate_id.clone()),
                false,
                format!(
                    "已自动推荐候选 {}（{}，总分 {}/1000）",
                    best.candidate_id,
                    best.confidence.label_zh(),
                    best.total_score_permille
                ),
            )
        } else if ambiguous_tie {
            (
                None,
                true,
                format!(
                    "存在高分接近候选，需人工确认（最高分 {}/1000）",
                    best.total_score_permille
                ),
            )
        } else {
            (
                None,
                true,
                format!(
                    "候选置信度不足，需人工确认（最高 {}，总分 {}/1000）",
                    best.confidence.label_zh(),
                    best.total_score_permille
                ),
            )
        };

    Ok(MissingMediaResolution {
        media_id: missing.media_id.clone(),
        candidates: scored,
        auto_relink_candidate_id,
        requires_manual_review,
        ambiguous_tie,
        summary_message,
    })
}

pub fn plan_batch_relink(
    missing_items: &[MissingMediaRef],
    candidates: &[CandidateMediaFile],
    config: &RelinkRuleConfig,
) -> Result<BatchRelinkPlan, RelinkSpecError> {
    validate_config(config)?;
    let mut resolutions = BTreeMap::new();
    let mut used_candidate_ids = BTreeSet::new();
    let mut auto_relink_count = 0usize;
    let mut manual_review_count = 0usize;
    let mut unmatched_count = 0usize;

    let mut ordered_refs: Vec<&MissingMediaRef> = missing_items.iter().collect();
    ordered_refs.sort_by(|a, b| a.media_id.cmp(&b.media_id));

    for missing in ordered_refs {
        let mut resolution = resolve_missing_media(missing, candidates, config)?;
        if let Some(chosen_id) = resolution.auto_relink_candidate_id.clone() {
            if used_candidate_ids.contains(&chosen_id) {
                resolution.auto_relink_candidate_id = None;
                resolution.requires_manual_review = true;
                resolution.ambiguous_tie = true;
                resolution.summary_message =
                    format!("候选 {} 已被其他素材自动占用，需人工确认", chosen_id);
            } else {
                used_candidate_ids.insert(chosen_id);
            }
        }

        if resolution.auto_relink_candidate_id.is_some() {
            auto_relink_count = auto_relink_count.saturating_add(1);
        } else if resolution.candidates.is_empty() {
            unmatched_count = unmatched_count.saturating_add(1);
            manual_review_count = manual_review_count.saturating_add(1);
        } else {
            manual_review_count = manual_review_count.saturating_add(1);
        }

        resolutions.insert(missing.media_id.clone(), resolution);
    }

    Ok(BatchRelinkPlan {
        resolutions,
        auto_relink_count,
        manual_review_count,
        unmatched_count,
        used_candidate_ids,
    })
}

pub fn format_resolution_report(plan: &BatchRelinkPlan) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "批量重链接计划：自动推荐 {} 项，人工确认 {} 项，无匹配 {} 项",
        plan.auto_relink_count, plan.manual_review_count, plan.unmatched_count
    ));
    for (media_id, res) in &plan.resolutions {
        lines.push(format!("- [{}] {}", media_id, res.summary_message));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
