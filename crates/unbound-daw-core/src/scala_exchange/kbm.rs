use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::error::ScalaExchangeError;

pub const MAX_KBM_MAP_SIZE: usize = 128;
pub const MAX_MIDI_KEY: u8 = 127;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScalaKbmDoc {
    pub map_size: usize,
    pub first_midi_key: u8,
    pub last_midi_key: u8,
    pub middle_midi_key: u8,
    pub reference_midi_key: u8,
    pub reference_freq_hz: f64,
    pub formal_octave_degree: usize,
    pub key_mapping: Vec<Option<usize>>,
}

impl ScalaKbmDoc {
    pub fn validate(&self) -> Result<(), ScalaExchangeError> {
        if self.map_size > MAX_KBM_MAP_SIZE {
            return Err(ScalaExchangeError::InvalidKbm {
                message: format!(
                    "键盘映射表长度超出上限 {MAX_KBM_MAP_SIZE}：{}",
                    self.map_size
                ),
            });
        }
        if self.first_midi_key > MAX_MIDI_KEY {
            return Err(ScalaExchangeError::InvalidMidiParameter {
                field: "first_midi_key",
                value: self.first_midi_key,
                max: MAX_MIDI_KEY,
            });
        }
        if self.last_midi_key > MAX_MIDI_KEY {
            return Err(ScalaExchangeError::InvalidMidiParameter {
                field: "last_midi_key",
                value: self.last_midi_key,
                max: MAX_MIDI_KEY,
            });
        }
        if self.first_midi_key > self.last_midi_key {
            return Err(ScalaExchangeError::InvalidKbm {
                message: format!(
                    "起始 MIDI 键 ({}) 不能大于终止 MIDI 键 ({})",
                    self.first_midi_key, self.last_midi_key
                ),
            });
        }
        if self.middle_midi_key > MAX_MIDI_KEY {
            return Err(ScalaExchangeError::InvalidMidiParameter {
                field: "middle_midi_key",
                value: self.middle_midi_key,
                max: MAX_MIDI_KEY,
            });
        }
        if self.reference_midi_key > MAX_MIDI_KEY {
            return Err(ScalaExchangeError::InvalidMidiParameter {
                field: "reference_midi_key",
                value: self.reference_midi_key,
                max: MAX_MIDI_KEY,
            });
        }
        if !self.reference_freq_hz.is_finite() || self.reference_freq_hz <= 0.0 {
            return Err(ScalaExchangeError::InvalidFrequency {
                freq_hz: self.reference_freq_hz,
                message: "参考频率必须为有限正数".to_string(),
            });
        }
        if self.key_mapping.len() != self.map_size {
            return Err(ScalaExchangeError::InvalidKbm {
                message: format!(
                    "key_mapping 长度 ({}) 与 map_size ({}) 不一致",
                    self.key_mapping.len(),
                    self.map_size
                ),
            });
        }
        Ok(())
    }
}

fn next_required_kbm_line<'a>(
    iter: &mut impl Iterator<Item = (usize, &'a str)>,
    last_line: &mut usize,
    field_name: &str,
) -> Result<(usize, &'a str), ScalaExchangeError> {
    let (line_no, raw) = iter.next().ok_or_else(|| ScalaExchangeError::KbmParse {
        line: *last_line,
        message: format!("缺少 .kbm 必需字段：{field_name}"),
    })?;
    *last_line = line_no;
    let token = raw
        .split_whitespace()
        .next()
        .ok_or_else(|| ScalaExchangeError::KbmParse {
            line: line_no,
            message: format!(".kbm 字段 {field_name} 行为空"),
        })?;
    Ok((line_no, token))
}

fn parse_kbm_u8(token: &str, line: usize, field: &str) -> Result<u8, ScalaExchangeError> {
    let val = token
        .parse::<u8>()
        .map_err(|_| ScalaExchangeError::KbmParse {
            line,
            message: format!("无法解析 {field}：{token}"),
        })?;
    if val > MAX_MIDI_KEY {
        return Err(ScalaExchangeError::KbmParse {
            line,
            message: format!("{field} 超出 MIDI 键范围 0..=127：{val}"),
        });
    }
    Ok(val)
}

pub fn parse_kbm(input: &str) -> Result<ScalaKbmDoc, ScalaExchangeError> {
    let stripped = input.strip_prefix('\u{FEFF}').unwrap_or(input);
    let mut non_comment_lines = stripped
        .lines()
        .enumerate()
        .filter(|(_, raw)| !raw.trim_start().starts_with('!'))
        .map(|(idx, raw)| (idx + 1, raw));

    let mut last_line = 1usize;

    let (line_no, map_size_tok) =
        next_required_kbm_line(&mut non_comment_lines, &mut last_line, "map_size")?;
    let map_size = map_size_tok
        .parse::<usize>()
        .map_err(|_| ScalaExchangeError::KbmParse {
            line: line_no,
            message: format!("无法解析 map_size：{map_size_tok}"),
        })?;
    if map_size > MAX_KBM_MAP_SIZE {
        return Err(ScalaExchangeError::KbmParse {
            line: line_no,
            message: format!("map_size 超出上限 {MAX_KBM_MAP_SIZE}：{map_size}"),
        });
    }

    let (line_no, first_tok) =
        next_required_kbm_line(&mut non_comment_lines, &mut last_line, "first_midi_key")?;
    let first_midi_key = parse_kbm_u8(first_tok, line_no, "first_midi_key")?;

    let (line_no, last_tok) =
        next_required_kbm_line(&mut non_comment_lines, &mut last_line, "last_midi_key")?;
    let last_midi_key = parse_kbm_u8(last_tok, line_no, "last_midi_key")?;
    if first_midi_key > last_midi_key {
        return Err(ScalaExchangeError::KbmParse {
            line: line_no,
            message: format!(
                "first_midi_key ({first_midi_key}) 大于 last_midi_key ({last_midi_key})"
            ),
        });
    }

    let (line_no, middle_tok) =
        next_required_kbm_line(&mut non_comment_lines, &mut last_line, "middle_midi_key")?;
    let middle_midi_key = parse_kbm_u8(middle_tok, line_no, "middle_midi_key")?;

    let (line_no, ref_key_tok) =
        next_required_kbm_line(&mut non_comment_lines, &mut last_line, "reference_midi_key")?;
    let reference_midi_key = parse_kbm_u8(ref_key_tok, line_no, "reference_midi_key")?;

    let (line_no, ref_freq_tok) =
        next_required_kbm_line(&mut non_comment_lines, &mut last_line, "reference_freq_hz")?;
    let reference_freq_hz =
        ref_freq_tok
            .parse::<f64>()
            .map_err(|_| ScalaExchangeError::KbmParse {
                line: line_no,
                message: format!("无法解析 reference_freq_hz：{ref_freq_tok}"),
            })?;
    if !reference_freq_hz.is_finite() || reference_freq_hz <= 0.0 {
        return Err(ScalaExchangeError::KbmParse {
            line: line_no,
            message: format!("reference_freq_hz 必须为有限正数：{ref_freq_tok}"),
        });
    }

    let (line_no, formal_oct_tok) = next_required_kbm_line(
        &mut non_comment_lines,
        &mut last_line,
        "formal_octave_degree",
    )?;
    let formal_octave_degree =
        formal_oct_tok
            .parse::<usize>()
            .map_err(|_| ScalaExchangeError::KbmParse {
                line: line_no,
                message: format!("无法解析 formal_octave_degree：{formal_oct_tok}"),
            })?;

    let mut key_mapping = Vec::with_capacity(map_size);
    for entry_idx in 0..map_size {
        let (entry_line, entry_tok) = next_required_kbm_line(
            &mut non_comment_lines,
            &mut last_line,
            &format!("key_mapping[{entry_idx}]"),
        )?;
        if entry_tok.eq_ignore_ascii_case("x") {
            key_mapping.push(None);
        } else {
            let deg = entry_tok
                .parse::<usize>()
                .map_err(|_| ScalaExchangeError::KbmParse {
                    line: entry_line,
                    message: format!("无效的键盘映射条目（应为非负整数或 'x'）：{entry_tok}"),
                })?;
            key_mapping.push(Some(deg));
        }
    }

    for (extra_line, raw) in non_comment_lines {
        if !raw.trim().is_empty() {
            return Err(ScalaExchangeError::KbmParse {
                line: extra_line,
                message: format!("存在超出 map_size ({map_size}) 的多余映射行"),
            });
        }
    }

    let doc = ScalaKbmDoc {
        map_size,
        first_midi_key,
        last_midi_key,
        middle_midi_key,
        reference_midi_key,
        reference_freq_hz,
        formal_octave_degree,
        key_mapping,
    };
    doc.validate()?;
    Ok(doc)
}

pub fn format_kbm(doc: &ScalaKbmDoc) -> Result<String, ScalaExchangeError> {
    doc.validate()?;
    let mut output = String::new();
    let _ = writeln!(output, "{}", doc.map_size);
    let _ = writeln!(output, "{}", doc.first_midi_key);
    let _ = writeln!(output, "{}", doc.last_midi_key);
    let _ = writeln!(output, "{}", doc.middle_midi_key);
    let _ = writeln!(output, "{}", doc.reference_midi_key);
    let _ = writeln!(output, "{:.9}", doc.reference_freq_hz);
    let _ = writeln!(output, "{}", doc.formal_octave_degree);
    for entry in &doc.key_mapping {
        match entry {
            Some(degree) => {
                let _ = writeln!(output, "{degree}");
            }
            None => {
                output.push_str("x\n");
            }
        }
    }
    Ok(output)
}
