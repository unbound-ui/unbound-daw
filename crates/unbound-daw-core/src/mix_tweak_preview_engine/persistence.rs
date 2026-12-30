use std::collections::{BTreeMap, BTreeSet};

use super::error::TweakRollbackError;
use super::model::{
    AuditionSlot, MIX_TWEAK_ROLLBACK_SCHEMA_VERSION, MixRollbackSnapshot, ParamAddress,
    ParamPatchEntry, RollbackHistoryState, TweakPatchDraft,
};

pub fn encode_rollback_state_json(
    state: &RollbackHistoryState,
) -> Result<String, TweakRollbackError> {
    let mut out = String::new();
    out.push('{');
    push_key(&mut out, "schema_version");
    out.push_str(&state.schema_version.to_string());
    out.push(',');
    push_key(&mut out, "next_sequence_no");
    out.push_str(&state.next_sequence_no.to_string());
    out.push(',');
    push_key(&mut out, "active_slot");
    push_str(&mut out, state.active_slot.as_str());
    out.push(',');
    push_key(&mut out, "loudness_match_enabled");
    push_bool(&mut out, state.loudness_match_enabled);
    out.push(',');
    push_key(&mut out, "max_snapshots");
    out.push_str(&state.max_snapshots.to_string());
    out.push(',');
    push_key(&mut out, "snapshots");
    out.push('[');
    for (i, snap) in state.snapshots.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        encode_snapshot(&mut out, snap)?;
    }
    out.push(']');
    out.push(',');
    push_key(&mut out, "active_draft");
    match &state.active_draft {
        Some(draft) => encode_draft(&mut out, draft)?,
        None => out.push_str("null"),
    }
    out.push('}');
    Ok(out)
}

fn encode_snapshot(out: &mut String, snap: &MixRollbackSnapshot) -> Result<(), TweakRollbackError> {
    out.push('{');
    push_key(out, "snapshot_id");
    push_str(out, &snap.snapshot_id);
    out.push(',');
    push_key(out, "sequence_no");
    out.push_str(&snap.sequence_no.to_string());
    out.push(',');
    push_key(out, "label");
    push_str(out, &snap.label);
    out.push(',');
    push_key(out, "restored_from_id");
    push_opt_str(out, snap.restored_from_id.as_deref());
    out.push(',');
    push_key(out, "captured_params");
    out.push('{');
    for (i, (k, &v)) in snap.captured_params.iter().enumerate() {
        if !v.is_finite() {
            return Err(TweakRollbackError::NonFiniteValue { key: k.clone() });
        }
        if i > 0 {
            out.push(',');
        }
        push_str(out, k);
        out.push(':');
        push_f32(out, v);
    }
    out.push('}');
    out.push(',');
    push_key(out, "applied_patch_entries");
    out.push_str(&snap.applied_patch_entries.to_string());
    out.push(',');
    push_key(out, "created_epoch_ms");
    out.push_str(&snap.created_epoch_ms.to_string());
    out.push('}');
    Ok(())
}

fn encode_draft(out: &mut String, draft: &TweakPatchDraft) -> Result<(), TweakRollbackError> {
    if !draft.loudness_trim_db.is_finite() {
        return Err(TweakRollbackError::NonFiniteValue {
            key: "响度补偿增益".to_string(),
        });
    }
    out.push('{');
    push_key(out, "draft_id");
    push_str(out, &draft.draft_id);
    out.push(',');
    push_key(out, "label");
    push_str(out, &draft.label);
    out.push(',');
    push_key(out, "entries");
    out.push('[');
    for (i, entry) in draft.entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        encode_entry(out, entry)?;
    }
    out.push(']');
    out.push(',');
    push_key(out, "selected_indices");
    out.push('[');
    for (i, idx) in draft.selected_indices.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&idx.to_string());
    }
    out.push(']');
    out.push(',');
    push_key(out, "loudness_match_enabled");
    push_bool(out, draft.loudness_match_enabled);
    out.push(',');
    push_key(out, "loudness_trim_db");
    push_f32(out, draft.loudness_trim_db);
    out.push(',');
    push_key(out, "active_slot");
    push_str(out, draft.active_slot.as_str());
    out.push('}');
    Ok(())
}

fn encode_entry(out: &mut String, entry: &ParamPatchEntry) -> Result<(), TweakRollbackError> {
    for (field, val) in [
        ("before_value", entry.before_value),
        ("after_value", entry.after_value),
        ("min_value", entry.min_value),
        ("max_value", entry.max_value),
    ] {
        if !val.is_finite() {
            return Err(TweakRollbackError::NonFiniteValue {
                key: field.to_string(),
            });
        }
    }
    out.push('{');
    push_key(out, "address");
    out.push('{');
    push_key(out, "track_id");
    push_str(out, &entry.address.track_id);
    out.push(',');
    push_key(out, "processor_slot");
    push_str(out, &entry.address.processor_slot);
    out.push(',');
    push_key(out, "param_id");
    push_str(out, &entry.address.param_id);
    out.push('}');
    out.push(',');
    push_key(out, "before_value");
    push_f32(out, entry.before_value);
    out.push(',');
    push_key(out, "after_value");
    push_f32(out, entry.after_value);
    out.push(',');
    push_key(out, "min_value");
    push_f32(out, entry.min_value);
    out.push(',');
    push_key(out, "max_value");
    push_f32(out, entry.max_value);
    out.push(',');
    push_key(out, "source_finding_id");
    push_opt_str(out, entry.source_finding_id.as_deref());
    out.push(',');
    push_key(out, "dependency_group");
    push_opt_str(out, entry.dependency_group.as_deref());
    out.push('}');
    Ok(())
}

fn push_key(out: &mut String, key: &str) {
    push_str(out, key);
    out.push(':');
}

fn push_bool(out: &mut String, val: bool) {
    if val {
        out.push_str("true");
    } else {
        out.push_str("false");
    }
}

fn push_f32(out: &mut String, val: f32) {
    let normalized = if val == 0.0 { 0.0 } else { val };
    out.push_str(&format!("{normalized}"));
}

fn push_opt_str(out: &mut String, val: Option<&str>) {
    match val {
        Some(s) => push_str(out, s),
        None => out.push_str("null"),
    }
}

fn push_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn decode_rollback_state_json(raw: &str) -> Result<RollbackHistoryState, TweakRollbackError> {
    let mut parser = JsonParser::new(raw);
    let state = parser.parse_state()?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(TweakRollbackError::CodecError(
            "JSON 末尾存在多余内容".to_string(),
        ));
    }
    if state.schema_version != MIX_TWEAK_ROLLBACK_SCHEMA_VERSION {
        return Err(TweakRollbackError::SchemaMismatch {
            expected: MIX_TWEAK_ROLLBACK_SCHEMA_VERSION,
            found: state.schema_version,
        });
    }
    Ok(state)
}

struct JsonParser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_ascii_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn expect_char(&mut self, expected: char) -> Result<(), TweakRollbackError> {
        self.skip_ws();
        match self.next_char() {
            Some(ch) if ch == expected => Ok(()),
            _ => Err(TweakRollbackError::CodecError(format!(
                "期望字符 '{expected}'"
            ))),
        }
    }

    fn parse_string(&mut self) -> Result<String, TweakRollbackError> {
        self.skip_ws();
        if self.next_char() != Some('"') {
            return Err(TweakRollbackError::CodecError(
                "期望字符串起始引号".to_string(),
            ));
        }
        let mut out = String::new();
        while let Some(ch) = self.next_char() {
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let esc = self.next_char().ok_or_else(|| {
                        TweakRollbackError::CodecError("字符串转义序列意外中断".to_string())
                    })?;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let code = self.parse_hex4()?;
                            let decoded = char::from_u32(code).ok_or_else(|| {
                                TweakRollbackError::CodecError("非法 Unicode 转义码位".to_string())
                            })?;
                            out.push(decoded);
                        }
                        _ => {
                            return Err(TweakRollbackError::CodecError(
                                "不支持的转义字符".to_string(),
                            ));
                        }
                    }
                }
                c => out.push(c),
            }
        }
        Err(TweakRollbackError::CodecError(
            "字符串缺少结束引号".to_string(),
        ))
    }

    fn parse_hex4(&mut self) -> Result<u32, TweakRollbackError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let ch = self.next_char().ok_or_else(|| {
                TweakRollbackError::CodecError("Unicode 转义长度不足".to_string())
            })?;
            let digit = ch.to_digit(16).ok_or_else(|| {
                TweakRollbackError::CodecError("Unicode 转义包含非法十六进制字符".to_string())
            })?;
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_opt_string(&mut self) -> Result<Option<String>, TweakRollbackError> {
        self.skip_ws();
        if self.input[self.pos..].starts_with("null") {
            self.pos += 4;
            return Ok(None);
        }
        self.parse_string().map(Some)
    }

    fn parse_bool(&mut self) -> Result<bool, TweakRollbackError> {
        self.skip_ws();
        if self.input[self.pos..].starts_with("true") {
            self.pos += 4;
            Ok(true)
        } else if self.input[self.pos..].starts_with("false") {
            self.pos += 5;
            Ok(false)
        } else {
            Err(TweakRollbackError::CodecError("期望布尔值".to_string()))
        }
    }

    fn parse_number_token(&mut self) -> Result<&'a str, TweakRollbackError> {
        self.skip_ws();
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.' | 'e' | 'E') {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(TweakRollbackError::CodecError("期望数值".to_string()));
        }
        Ok(&self.input[start..self.pos])
    }

    fn parse_u32(&mut self) -> Result<u32, TweakRollbackError> {
        let token = self.parse_number_token()?;
        token
            .parse::<u32>()
            .map_err(|_| TweakRollbackError::CodecError(format!("非法 u32 数值：{token}")))
    }

    fn parse_u64(&mut self) -> Result<u64, TweakRollbackError> {
        let token = self.parse_number_token()?;
        token
            .parse::<u64>()
            .map_err(|_| TweakRollbackError::CodecError(format!("非法 u64 数值：{token}")))
    }

    fn parse_usize(&mut self) -> Result<usize, TweakRollbackError> {
        let token = self.parse_number_token()?;
        token
            .parse::<usize>()
            .map_err(|_| TweakRollbackError::CodecError(format!("非法 usize 数值：{token}")))
    }

    fn parse_f32(&mut self, key: &str) -> Result<f32, TweakRollbackError> {
        let token = self.parse_number_token()?;
        let val = token
            .parse::<f32>()
            .map_err(|_| TweakRollbackError::CodecError(format!("非法 f32 数值：{token}")))?;
        if !val.is_finite() {
            return Err(TweakRollbackError::NonFiniteValue {
                key: key.to_string(),
            });
        }
        Ok(val)
    }

    fn parse_slot(&mut self) -> Result<AuditionSlot, TweakRollbackError> {
        let raw = self.parse_string()?;
        AuditionSlot::from_code(&raw)
            .ok_or_else(|| TweakRollbackError::CodecError(format!("未知试听槽位：{raw}")))
    }

    fn parse_param_map(&mut self) -> Result<BTreeMap<String, f32>, TweakRollbackError> {
        self.expect_char('{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            let key = self.parse_string()?;
            self.expect_char(':')?;
            let val = self.parse_f32(&key)?;
            map.insert(key, val);
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some('}') => return Ok(map),
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "参数映射缺少逗号或结束花括号".to_string(),
                    ));
                }
            }
        }
    }

    fn parse_usize_set(&mut self) -> Result<BTreeSet<usize>, TweakRollbackError> {
        self.expect_char('[')?;
        let mut set = BTreeSet::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(set);
        }
        loop {
            let idx = self.parse_usize()?;
            set.insert(idx);
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some(']') => return Ok(set),
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "索引集合缺少逗号或结束方括号".to_string(),
                    ));
                }
            }
        }
    }

    fn parse_address(&mut self) -> Result<ParamAddress, TweakRollbackError> {
        self.expect_char('{')?;
        let mut track_id = None;
        let mut processor_slot = None;
        let mut param_id = None;
        self.skip_ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Err(TweakRollbackError::CodecError(
                "参数地址对象为空".to_string(),
            ));
        }
        loop {
            let key = self.parse_string()?;
            self.expect_char(':')?;
            match key.as_str() {
                "track_id" => track_id = Some(self.parse_string()?),
                "processor_slot" => processor_slot = Some(self.parse_string()?),
                "param_id" => param_id = Some(self.parse_string()?),
                _ => {
                    return Err(TweakRollbackError::CodecError(format!(
                        "参数地址存在未知字段：{key}"
                    )));
                }
            }
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some('}') => break,
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "参数地址缺少逗号或结束花括号".to_string(),
                    ));
                }
            }
        }
        Ok(ParamAddress {
            track_id: track_id
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 track_id".to_string()))?,
            processor_slot: processor_slot.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 processor_slot".to_string())
            })?,
            param_id: param_id
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 param_id".to_string()))?,
        })
    }

    fn parse_entry(&mut self) -> Result<ParamPatchEntry, TweakRollbackError> {
        self.expect_char('{')?;
        let mut address = None;
        let mut before_value = None;
        let mut after_value = None;
        let mut min_value = None;
        let mut max_value = None;
        let mut source_finding_id = None;
        let mut dependency_group = None;
        loop {
            let key = self.parse_string()?;
            self.expect_char(':')?;
            match key.as_str() {
                "address" => address = Some(self.parse_address()?),
                "before_value" => before_value = Some(self.parse_f32("before_value")?),
                "after_value" => after_value = Some(self.parse_f32("after_value")?),
                "min_value" => min_value = Some(self.parse_f32("min_value")?),
                "max_value" => max_value = Some(self.parse_f32("max_value")?),
                "source_finding_id" => source_finding_id = self.parse_opt_string()?,
                "dependency_group" => dependency_group = self.parse_opt_string()?,
                _ => {
                    return Err(TweakRollbackError::CodecError(format!(
                        "补丁条目存在未知字段：{key}"
                    )));
                }
            }
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some('}') => break,
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "补丁条目缺少逗号或结束花括号".to_string(),
                    ));
                }
            }
        }
        Ok(ParamPatchEntry {
            address: address
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 address".to_string()))?,
            before_value: before_value.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 before_value".to_string())
            })?,
            after_value: after_value.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 after_value".to_string())
            })?,
            min_value: min_value
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 min_value".to_string()))?,
            max_value: max_value
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 max_value".to_string()))?,
            source_finding_id,
            dependency_group,
        })
    }

    fn parse_entries(&mut self) -> Result<Vec<ParamPatchEntry>, TweakRollbackError> {
        self.expect_char('[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_entry()?);
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some(']') => return Ok(items),
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "补丁条目数组缺少逗号或结束方括号".to_string(),
                    ));
                }
            }
        }
    }

    fn parse_draft(&mut self) -> Result<Option<TweakPatchDraft>, TweakRollbackError> {
        self.skip_ws();
        if self.input[self.pos..].starts_with("null") {
            self.pos += 4;
            return Ok(None);
        }
        self.expect_char('{')?;
        let mut draft_id = None;
        let mut label = None;
        let mut entries = None;
        let mut selected_indices = None;
        let mut loudness_match_enabled = None;
        let mut loudness_trim_db = None;
        let mut active_slot = None;
        loop {
            let key = self.parse_string()?;
            self.expect_char(':')?;
            match key.as_str() {
                "draft_id" => draft_id = Some(self.parse_string()?),
                "label" => label = Some(self.parse_string()?),
                "entries" => entries = Some(self.parse_entries()?),
                "selected_indices" => selected_indices = Some(self.parse_usize_set()?),
                "loudness_match_enabled" => loudness_match_enabled = Some(self.parse_bool()?),
                "loudness_trim_db" => {
                    loudness_trim_db = Some(self.parse_f32("loudness_trim_db")?);
                }
                "active_slot" => active_slot = Some(self.parse_slot()?),
                _ => {
                    return Err(TweakRollbackError::CodecError(format!(
                        "草稿对象存在未知字段：{key}"
                    )));
                }
            }
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some('}') => break,
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "草稿对象缺少逗号或结束花括号".to_string(),
                    ));
                }
            }
        }
        Ok(Some(TweakPatchDraft {
            draft_id: draft_id
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 draft_id".to_string()))?,
            label: label
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 label".to_string()))?,
            entries: entries
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 entries".to_string()))?,
            selected_indices: selected_indices.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 selected_indices".to_string())
            })?,
            loudness_match_enabled: loudness_match_enabled.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 loudness_match_enabled".to_string())
            })?,
            loudness_trim_db: loudness_trim_db.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 loudness_trim_db".to_string())
            })?,
            active_slot: active_slot.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 active_slot".to_string())
            })?,
        }))
    }

    fn parse_snapshot(&mut self) -> Result<MixRollbackSnapshot, TweakRollbackError> {
        self.expect_char('{')?;
        let mut snapshot_id = None;
        let mut sequence_no = None;
        let mut label = None;
        let mut restored_from_id = None;
        let mut captured_params = None;
        let mut applied_patch_entries = None;
        let mut created_epoch_ms = None;
        loop {
            let key = self.parse_string()?;
            self.expect_char(':')?;
            match key.as_str() {
                "snapshot_id" => snapshot_id = Some(self.parse_string()?),
                "sequence_no" => sequence_no = Some(self.parse_u64()?),
                "label" => label = Some(self.parse_string()?),
                "restored_from_id" => restored_from_id = self.parse_opt_string()?,
                "captured_params" => captured_params = Some(self.parse_param_map()?),
                "applied_patch_entries" => applied_patch_entries = Some(self.parse_usize()?),
                "created_epoch_ms" => created_epoch_ms = Some(self.parse_u64()?),
                _ => {
                    return Err(TweakRollbackError::CodecError(format!(
                        "快照对象存在未知字段：{key}"
                    )));
                }
            }
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some('}') => break,
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "快照对象缺少逗号或结束花括号".to_string(),
                    ));
                }
            }
        }
        Ok(MixRollbackSnapshot {
            snapshot_id: snapshot_id.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 snapshot_id".to_string())
            })?,
            sequence_no: sequence_no.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 sequence_no".to_string())
            })?,
            label: label
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 label".to_string()))?,
            restored_from_id,
            captured_params: captured_params.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 captured_params".to_string())
            })?,
            applied_patch_entries: applied_patch_entries.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 applied_patch_entries".to_string())
            })?,
            created_epoch_ms: created_epoch_ms.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 created_epoch_ms".to_string())
            })?,
        })
    }

    fn parse_snapshots(&mut self) -> Result<Vec<MixRollbackSnapshot>, TweakRollbackError> {
        self.expect_char('[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_snapshot()?);
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some(']') => return Ok(items),
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "快照数组缺少逗号或结束方括号".to_string(),
                    ));
                }
            }
        }
    }

    fn parse_state(&mut self) -> Result<RollbackHistoryState, TweakRollbackError> {
        self.expect_char('{')?;
        let mut schema_version = None;
        let mut next_sequence_no = None;
        let mut active_slot = None;
        let mut loudness_match_enabled = None;
        let mut max_snapshots = None;
        let mut snapshots = None;
        let mut active_draft = None;
        loop {
            let key = self.parse_string()?;
            self.expect_char(':')?;
            match key.as_str() {
                "schema_version" => schema_version = Some(self.parse_u32()?),
                "next_sequence_no" => next_sequence_no = Some(self.parse_u64()?),
                "active_slot" => active_slot = Some(self.parse_slot()?),
                "loudness_match_enabled" => loudness_match_enabled = Some(self.parse_bool()?),
                "max_snapshots" => max_snapshots = Some(self.parse_usize()?),
                "snapshots" => snapshots = Some(self.parse_snapshots()?),
                "active_draft" => active_draft = Some(self.parse_draft()?),
                _ => {
                    return Err(TweakRollbackError::CodecError(format!(
                        "历史状态存在未知字段：{key}"
                    )));
                }
            }
            self.skip_ws();
            match self.next_char() {
                Some(',') => continue,
                Some('}') => break,
                _ => {
                    return Err(TweakRollbackError::CodecError(
                        "历史状态缺少逗号或结束花括号".to_string(),
                    ));
                }
            }
        }
        Ok(RollbackHistoryState {
            schema_version: schema_version.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 schema_version".to_string())
            })?,
            next_sequence_no: next_sequence_no.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 next_sequence_no".to_string())
            })?,
            active_slot: active_slot.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 active_slot".to_string())
            })?,
            loudness_match_enabled: loudness_match_enabled.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 loudness_match_enabled".to_string())
            })?,
            max_snapshots: max_snapshots.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 max_snapshots".to_string())
            })?,
            snapshots: snapshots
                .ok_or_else(|| TweakRollbackError::CodecError("缺少字段 snapshots".to_string()))?,
            active_draft: active_draft.ok_or_else(|| {
                TweakRollbackError::CodecError("缺少字段 active_draft".to_string())
            })?,
        })
    }
}
