use super::catalog::InstallState;
use super::error::MarketplaceError;
use super::manifest::{parse_semver, validate_identifier, validate_sha256_hex};
use super::state::MarketplaceState;

const CODEC_HEADER: &str = "template_marketplace_v1";

fn escape_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '=' => out.push_str("\\e"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(raw: &str) -> Result<String, MarketplaceError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('e') => out.push('='),
                Some(other) => {
                    return Err(MarketplaceError::CodecFormat {
                        detail: format!("包含未知转义序列：\\{other}"),
                    });
                }
                None => {
                    return Err(MarketplaceError::CodecFormat {
                        detail: "末尾存在未闭合转义符".to_string(),
                    });
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn split_pair(body: &str) -> Result<(String, String), MarketplaceError> {
    let mut escaped = false;
    let mut split_at = None;
    for (idx, ch) in body.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '=' {
            split_at = Some(idx);
            break;
        }
    }
    let Some(idx) = split_at else {
        return Err(MarketplaceError::CodecFormat {
            detail: format!("键值条目缺少分隔符：{body}"),
        });
    };
    let key = unescape_field(&body[..idx])?;
    let val = unescape_field(&body[idx + 1..])?;
    Ok((key, val))
}

#[must_use]
pub fn encode_marketplace_state(state: &MarketplaceState) -> String {
    let mut lines = Vec::new();
    lines.push(format!("header={CODEC_HEADER}"));
    lines.push(format!("rev={}", state.catalog_revision));
    for (id, version) in &state.installed_versions {
        lines.push(format!(
            "ver={}={}",
            escape_field(id),
            escape_field(version)
        ));
    }
    for id in &state.pinned_ids {
        lines.push(format!("pin={}", escape_field(id)));
    }
    for (id, install_state) in &state.install_states {
        lines.push(format!("st={}={}", escape_field(id), install_state.code()));
    }
    for (id, digest) in &state.last_verified_sha256 {
        lines.push(format!("sha={}={}", escape_field(id), escape_field(digest)));
    }
    lines.join("\n")
}

pub fn decode_marketplace_state(raw: &str) -> Result<MarketplaceState, MarketplaceError> {
    let mut lines = raw.lines();
    let Some(first_line) = lines.next() else {
        return Err(MarketplaceError::CodecFormat {
            detail: "输入载荷为空".to_string(),
        });
    };
    if first_line != format!("header={CODEC_HEADER}") {
        return Err(MarketplaceError::CodecFormat {
            detail: format!("协议头不匹配：{first_line}"),
        });
    }

    let mut state = MarketplaceState::default();
    let mut saw_rev = false;

    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some(body) = line.strip_prefix("rev=") {
            let rev = body
                .parse::<u64>()
                .map_err(|_| MarketplaceError::CodecFormat {
                    detail: format!("目录修订号非法：{body}"),
                })?;
            state.catalog_revision = rev;
            saw_rev = true;
        } else if let Some(body) = line.strip_prefix("ver=") {
            let (id, version) = split_pair(body)?;
            validate_identifier("id", &id)?;
            parse_semver("package_version", &version)?;
            state.installed_versions.insert(id, version);
        } else if let Some(body) = line.strip_prefix("pin=") {
            let id = unescape_field(body)?;
            validate_identifier("id", &id)?;
            state.pinned_ids.insert(id);
        } else if let Some(body) = line.strip_prefix("st=") {
            let (id, code) = split_pair(body)?;
            validate_identifier("id", &id)?;
            let parsed_state =
                InstallState::from_code(&code).ok_or_else(|| MarketplaceError::CodecFormat {
                    detail: format!("未知安装状态代码：{code}"),
                })?;
            state.install_states.insert(id, parsed_state);
        } else if let Some(body) = line.strip_prefix("sha=") {
            let (id, digest) = split_pair(body)?;
            validate_identifier("id", &id)?;
            validate_sha256_hex(&digest)?;
            state.last_verified_sha256.insert(id, digest);
        } else {
            return Err(MarketplaceError::CodecFormat {
                detail: format!("存在无法识别的记录行：{line}"),
            });
        }
    }

    if !saw_rev {
        return Err(MarketplaceError::CodecFormat {
            detail: "缺少必需的目录修订号字段".to_string(),
        });
    }

    Ok(state)
}
