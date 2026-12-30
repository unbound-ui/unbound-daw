use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const REDACTED_SECRET: &str = "[已脱敏凭证]";
const REDACTED_HOME_DIR: &str = "[主目录]";
const REDACTED_USER: &str = "[用户]";
const REDACTED_MEDIA: &str = "[已脱敏媒体文件]";

const DEFAULT_SECRET_PREFIXES: &[&str] = &[
    "Bearer ",
    "bearer ",
    "github_pat_",
    "ghp_",
    "sk-",
    "AKIA",
    "token=",
    "api_key=",
    "password=",
];

const AUDIO_EXTENSIONS: &[&str] = &[
    ".udawproj",
    ".flac",
    ".aiff",
    ".opus",
    ".udaw",
    ".midi",
    ".stem",
    ".wav",
    ".mp3",
    ".aif",
    ".ogg",
    ".m4a",
    ".mid",
];

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RedactionPolicy {
    pub home_dir_tokens: Vec<String>,
    pub username_tokens: Vec<String>,
    pub secret_prefixes: Vec<String>,
    pub redact_audio_filenames: bool,
}

impl Default for RedactionPolicy {
    fn default() -> Self {
        Self::default_strict()
    }
}

impl RedactionPolicy {
    pub fn default_strict() -> Self {
        Self {
            home_dir_tokens: Vec::new(),
            username_tokens: Vec::new(),
            secret_prefixes: DEFAULT_SECRET_PREFIXES
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            redact_audio_filenames: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RedactionAuditReport {
    pub paths_scrubbed: u32,
    pub usernames_scrubbed: u32,
    pub secrets_scrubbed: u32,
    pub media_names_scrubbed: u32,
}

pub fn scrub_text(
    input: &str,
    policy: &RedactionPolicy,
    audit: &mut RedactionAuditReport,
) -> String {
    let step1 = scrub_secret_prefixes(input, &policy.secret_prefixes, audit);
    let step2 = scrub_explicit_home_dirs(&step1, &policy.home_dir_tokens, audit);
    let step3 = scrub_generic_home_dirs(&step2, audit);
    let step4 = if policy.redact_audio_filenames {
        scrub_audio_filenames(&step3, audit)
    } else {
        step3
    };
    scrub_explicit_tokens(
        &step4,
        &policy.username_tokens,
        REDACTED_USER,
        &mut audit.usernames_scrubbed,
    )
}

pub fn scrub_map(
    map: BTreeMap<String, String>,
    policy: &RedactionPolicy,
    audit: &mut RedactionAuditReport,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (k, v) in map {
        let sk = scrub_text(&k, policy, audit);
        let sv = scrub_text(&v, policy, audit);
        out.insert(sk, sv);
    }
    out
}

fn is_secret_delimiter(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            ';' | ','
                | '"'
                | '\''
                | ')'
                | ']'
                | '}'
                | '&'
                | '<'
                | '>'
                | '，'
                | '。'
                | '；'
                | '：'
                | '、'
                | '）'
                | '”'
                | '’'
        )
}

fn is_path_segment_delimiter(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '/' | '\\'
                | '"'
                | '\''
                | ')'
                | ']'
                | '}'
                | ','
                | ';'
                | '<'
                | '>'
                | ':'
                | '，'
                | '。'
                | '；'
                | '：'
                | '、'
                | '）'
                | '”'
                | '’'
        )
}

fn is_filename_delimiter(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '/' | '\\'
                | '"'
                | '\''
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | ','
                | ';'
                | ':'
                | '='
                | '<'
                | '>'
                | '，'
                | '。'
                | '；'
                | '：'
                | '、'
                | '（'
                | '）'
                | '“'
                | '”'
                | '‘'
                | '’'
        )
}

fn collect_sorted_tokens(tokens: &[String]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for tok in tokens {
        if !tok.is_empty() {
            set.insert(tok.clone());
        }
    }
    let mut sorted: Vec<String> = set.into_iter().collect();
    sorted.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    sorted
}

fn scrub_secret_prefixes(
    input: &str,
    policy_prefixes: &[String],
    audit: &mut RedactionAuditReport,
) -> String {
    let mut set = BTreeSet::new();
    for p in DEFAULT_SECRET_PREFIXES {
        set.insert((*p).to_string());
    }
    for p in policy_prefixes {
        if !p.is_empty() {
            set.insert(p.clone());
        }
    }
    let mut prefixes: Vec<String> = set.into_iter().collect();
    prefixes.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));

    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        let mut matched_len = None;
        for prefix in &prefixes {
            if rest.starts_with(prefix.as_str()) {
                let after = &rest[prefix.len()..];
                let val_len = after
                    .char_indices()
                    .find(|(_, ch)| is_secret_delimiter(*ch))
                    .map_or(after.len(), |(idx, _)| idx);
                if val_len > 0 || prefix.ends_with('=') {
                    matched_len = Some(prefix.len() + val_len);
                    break;
                }
            }
        }
        if let Some(len) = matched_len {
            out.push_str(REDACTED_SECRET);
            audit.secrets_scrubbed = audit.secrets_scrubbed.saturating_add(1);
            rest = &rest[len..];
        } else if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }
    out
}

fn scrub_explicit_home_dirs(
    input: &str,
    home_dir_tokens: &[String],
    audit: &mut RedactionAuditReport,
) -> String {
    let mut expanded = BTreeSet::new();
    for tok in home_dir_tokens {
        let trimmed = tok.trim_end_matches(['/', '\\']);
        if !trimmed.is_empty() {
            expanded.insert(trimmed.to_string());
            expanded.insert(trimmed.replace('\\', "/"));
            expanded.insert(trimmed.replace('/', "\\"));
        }
    }
    let tokens: Vec<String> = expanded.into_iter().collect();
    scrub_explicit_tokens(input, &tokens, REDACTED_HOME_DIR, &mut audit.paths_scrubbed)
}

fn scrub_explicit_tokens(
    input: &str,
    tokens: &[String],
    replacement: &str,
    counter: &mut u32,
) -> String {
    let sorted = collect_sorted_tokens(tokens);
    if sorted.is_empty() {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        let mut matched_len = None;
        for tok in &sorted {
            if rest.starts_with(tok.as_str()) {
                matched_len = Some(tok.len());
                break;
            }
        }
        if let Some(len) = matched_len {
            out.push_str(replacement);
            *counter = counter.saturating_add(1);
            rest = &rest[len..];
        } else if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }
    out
}

fn match_generic_home_prefix(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    if bytes.len() >= 10
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        let tail = &rest[3..];
        let lower_users = tail.get(..6).map(|s| s.to_ascii_lowercase());
        if (lower_users.as_deref() == Some("users\\") || lower_users.as_deref() == Some("users/"))
            && let Some(user_start) = tail.get(6..)
        {
            let seg_len = user_start
                .char_indices()
                .find(|(_, ch)| is_path_segment_delimiter(*ch))
                .map_or(user_start.len(), |(idx, _)| idx);
            if seg_len > 0 {
                return Some(3 + 6 + seg_len);
            }
        }
    }

    for marker in ["/Users/", "/home/"] {
        if let Some(user_start) = rest.strip_prefix(marker) {
            let seg_len = user_start
                .char_indices()
                .find(|(_, ch)| is_path_segment_delimiter(*ch))
                .map_or(user_start.len(), |(idx, _)| idx);
            if seg_len > 0 {
                return Some(marker.len() + seg_len);
            }
        }
    }

    None
}

fn scrub_generic_home_dirs(input: &str, audit: &mut RedactionAuditReport) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        if let Some(len) = match_generic_home_prefix(rest) {
            out.push_str(REDACTED_HOME_DIR);
            audit.paths_scrubbed = audit.paths_scrubbed.saturating_add(1);
            rest = &rest[len..];
        } else if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }
    out
}

fn is_audio_filename(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    for ext in AUDIO_EXTENSIONS {
        if let Some(stem) = lower.strip_suffix(ext)
            && !stem.is_empty()
            && stem != "."
        {
            return true;
        }
    }
    false
}

fn scrub_audio_filenames(input: &str, audit: &mut RedactionAuditReport) -> String {
    let mut out = String::with_capacity(input.len());
    let mut seg_start = 0_usize;
    for (idx, ch) in input.char_indices() {
        if is_filename_delimiter(ch) {
            let seg = &input[seg_start..idx];
            if is_audio_filename(seg) {
                out.push_str(REDACTED_MEDIA);
                audit.media_names_scrubbed = audit.media_names_scrubbed.saturating_add(1);
            } else {
                out.push_str(seg);
            }
            out.push(ch);
            seg_start = idx + ch.len_utf8();
        }
    }
    let tail = &input[seg_start..];
    if is_audio_filename(tail) {
        out.push_str(REDACTED_MEDIA);
        audit.media_names_scrubbed = audit.media_names_scrubbed.saturating_add(1);
    } else {
        out.push_str(tail);
    }
    out
}
