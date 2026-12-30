use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::error::ScalaExchangeError;
use super::kbm::ScalaKbmDoc;

pub const MIN_SCL_DEGREES: usize = 1;
pub const MAX_SCL_DEGREES: usize = 128;
pub const DEFAULT_MIDDLE_MIDI_KEY: u8 = 60;
pub const DEFAULT_REFERENCE_MIDI_KEY: u8 = 69;
pub const DEFAULT_REFERENCE_FREQ_HZ: f64 = 440.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ScalaPitchValue {
    Cents(f64),
    Ratio { numerator: u64, denominator: u64 },
}

impl ScalaPitchValue {
    pub fn to_cents(&self) -> Result<f64, ScalaExchangeError> {
        match *self {
            Self::Cents(cents) => {
                if !cents.is_finite() || cents < 0.0 {
                    return Err(ScalaExchangeError::InvalidScale {
                        message: format!("音分值必须为有限非负数，实际为 {cents}"),
                    });
                }
                Ok(cents)
            }
            Self::Ratio {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(ScalaExchangeError::InvalidScale {
                        message: format!(
                            "有理数比值分子分母必须大于 0，实际为 {numerator}/{denominator}"
                        ),
                    });
                }
                if numerator < denominator {
                    return Err(ScalaExchangeError::InvalidScale {
                        message: format!(
                            "有理数比值不能小于 1/1，实际为 {numerator}/{denominator}"
                        ),
                    });
                }
                let ratio = (numerator as f64) / (denominator as f64);
                let cents = 1200.0 * ratio.log2();
                if !cents.is_finite() || cents < 0.0 {
                    return Err(ScalaExchangeError::InvalidScale {
                        message: format!("有理数比值 {numerator}/{denominator} 换算音分无效"),
                    });
                }
                Ok(cents)
            }
        }
    }

    pub fn to_ratio(&self) -> Result<f64, ScalaExchangeError> {
        match *self {
            Self::Cents(_) => {
                let cents = self.to_cents()?;
                Ok(2.0_f64.powf(cents / 1200.0))
            }
            Self::Ratio {
                numerator,
                denominator,
            } => {
                let _ = self.to_cents()?;
                Ok((numerator as f64) / (denominator as f64))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScalaScaleDoc {
    pub description: String,
    pub degrees: Vec<ScalaPitchValue>,
}

impl ScalaScaleDoc {
    pub fn validate(&self) -> Result<Vec<f64>, ScalaExchangeError> {
        if self.description.contains('\n') || self.description.contains('\r') {
            return Err(ScalaExchangeError::InvalidScale {
                message: "音阶描述不能包含换行符".to_string(),
            });
        }
        if self.description.trim_start().starts_with('!') {
            return Err(ScalaExchangeError::InvalidScale {
                message: "音阶描述不能以 '!' 开头".to_string(),
            });
        }
        let count = self.degrees.len();
        if !(MIN_SCL_DEGREES..=MAX_SCL_DEGREES).contains(&count) {
            return Err(ScalaExchangeError::InvalidScale {
                message: format!(
                    "音阶度数必须在 {MIN_SCL_DEGREES}..={MAX_SCL_DEGREES} 范围内，实际为 {count}"
                ),
            });
        }
        let mut degree_cents = Vec::with_capacity(count + 1);
        degree_cents.push(0.0);
        for degree in &self.degrees {
            degree_cents.push(degree.to_cents()?);
        }
        let period_cents = degree_cents[count];
        if !period_cents.is_finite() || period_cents <= 0.0 {
            return Err(ScalaExchangeError::InvalidScale {
                message: format!("音阶周期音分必须大于 0，实际为 {period_cents}"),
            });
        }
        Ok(degree_cents)
    }
}

fn parse_pitch_token(token: &str, line: usize) -> Result<ScalaPitchValue, ScalaExchangeError> {
    let has_dot = token.contains('.');
    let has_slash = token.contains('/');
    if has_dot && has_slash {
        return Err(ScalaExchangeError::SclParse {
            line,
            message: format!("音高字段不能同时包含小数点与斜杠：{token}"),
        });
    }
    if has_dot {
        let cents = token
            .parse::<f64>()
            .map_err(|_| ScalaExchangeError::SclParse {
                line,
                message: format!("无法解析音分数值：{token}"),
            })?;
        if !cents.is_finite() || cents < 0.0 {
            return Err(ScalaExchangeError::SclParse {
                line,
                message: format!("音分数值必须为有限非负数：{token}"),
            });
        }
        return Ok(ScalaPitchValue::Cents(cents));
    }
    if has_slash {
        let mut parts = token.split('/');
        let num_str = parts.next().ok_or_else(|| ScalaExchangeError::SclParse {
            line,
            message: format!("缺少有理数分子：{token}"),
        })?;
        let den_str = parts.next().ok_or_else(|| ScalaExchangeError::SclParse {
            line,
            message: format!("缺少有理数分母：{token}"),
        })?;
        if parts.next().is_some() {
            return Err(ScalaExchangeError::SclParse {
                line,
                message: format!("有理数包含多余斜杠：{token}"),
            });
        }
        let numerator = num_str
            .parse::<u64>()
            .map_err(|_| ScalaExchangeError::SclParse {
                line,
                message: format!("无法解析有理数分子：{token}"),
            })?;
        let denominator = den_str
            .parse::<u64>()
            .map_err(|_| ScalaExchangeError::SclParse {
                line,
                message: format!("无法解析有理数分母：{token}"),
            })?;
        if numerator == 0 || denominator == 0 {
            return Err(ScalaExchangeError::SclParse {
                line,
                message: format!("有理数分子与分母不能为 0：{token}"),
            });
        }
        if numerator < denominator {
            return Err(ScalaExchangeError::SclParse {
                line,
                message: format!("有理数比值不能小于 1/1：{token}"),
            });
        }
        return Ok(ScalaPitchValue::Ratio {
            numerator,
            denominator,
        });
    }
    let numerator = token
        .parse::<u64>()
        .map_err(|_| ScalaExchangeError::SclParse {
            line,
            message: format!("无法解析整数音高比值：{token}"),
        })?;
    if numerator == 0 {
        return Err(ScalaExchangeError::SclParse {
            line,
            message: format!("整数音高比值必须大于 0：{token}"),
        });
    }
    Ok(ScalaPitchValue::Ratio {
        numerator,
        denominator: 1,
    })
}

pub fn parse_scl(input: &str) -> Result<ScalaScaleDoc, ScalaExchangeError> {
    let stripped = input.strip_prefix('\u{FEFF}').unwrap_or(input);
    let mut non_comment_lines = stripped
        .lines()
        .enumerate()
        .filter(|(_, raw)| !raw.trim_start().starts_with('!'))
        .map(|(idx, raw)| (idx + 1, raw));

    let (_, desc_line) = non_comment_lines
        .next()
        .ok_or_else(|| ScalaExchangeError::SclParse {
            line: 1,
            message: "文件为空或缺少音阶描述行".to_string(),
        })?;
    let description = desc_line.trim().to_string();

    let (count_line_no, count_raw) =
        non_comment_lines
            .next()
            .ok_or_else(|| ScalaExchangeError::SclParse {
                line: 2,
                message: "缺少音阶度数声明行".to_string(),
            })?;
    let degree_count =
        count_raw
            .trim()
            .parse::<usize>()
            .map_err(|_| ScalaExchangeError::SclParse {
                line: count_line_no,
                message: format!("无效的音阶度数：{}", count_raw.trim()),
            })?;
    if !(MIN_SCL_DEGREES..=MAX_SCL_DEGREES).contains(&degree_count) {
        return Err(ScalaExchangeError::SclParse {
            line: count_line_no,
            message: format!(
                "音阶度数超出允许范围 {MIN_SCL_DEGREES}..={MAX_SCL_DEGREES}：{degree_count}"
            ),
        });
    }

    let mut degrees = Vec::with_capacity(degree_count);
    let mut last_line_no = count_line_no;
    for expected_idx in 0..degree_count {
        let (line_no, raw_line) =
            non_comment_lines
                .next()
                .ok_or_else(|| ScalaExchangeError::SclParse {
                    line: last_line_no,
                    message: format!(
                        "缺少音阶度数定义：声明 {degree_count} 个，仅读取到 {expected_idx} 个"
                    ),
                })?;
        last_line_no = line_no;
        let token =
            raw_line
                .split_whitespace()
                .next()
                .ok_or_else(|| ScalaExchangeError::SclParse {
                    line: line_no,
                    message: "音高定义行为空".to_string(),
                })?;
        degrees.push(parse_pitch_token(token, line_no)?);
    }

    for (line_no, raw_line) in non_comment_lines {
        if !raw_line.trim().is_empty() {
            return Err(ScalaExchangeError::SclParse {
                line: line_no,
                message: format!("存在超出声明度数 {degree_count} 的多余数据行"),
            });
        }
    }

    let doc = ScalaScaleDoc {
        description,
        degrees,
    };
    let _ = doc.validate()?;
    Ok(doc)
}

pub fn format_scl(doc: &ScalaScaleDoc) -> Result<String, ScalaExchangeError> {
    let _ = doc.validate()?;
    let mut output = String::new();
    output.push_str(doc.description.trim());
    output.push('\n');
    let _ = writeln!(output, "{}", doc.degrees.len());
    for pitch in &doc.degrees {
        match pitch {
            ScalaPitchValue::Cents(cents) => {
                let _ = writeln!(output, "{cents:.9}");
            }
            ScalaPitchValue::Ratio {
                numerator,
                denominator,
            } => {
                let _ = writeln!(output, "{numerator}/{denominator}");
            }
        }
    }
    Ok(output)
}

fn cents_from_middle_for_key(
    midi_key: u8,
    degree_cents: &[f64],
    scale_len: usize,
    middle_midi_key: u8,
    formal_octave_degree: usize,
    key_mapping: Option<&[Option<usize>]>,
) -> Result<Option<f64>, ScalaExchangeError> {
    let formal_octave_cents = degree_cents[formal_octave_degree];
    let delta = i32::from(midi_key) - i32::from(middle_midi_key);

    if let Some(mapping) = key_mapping {
        let map_len = mapping.len() as i32;
        let quotient = delta.div_euclid(map_len);
        let remainder = delta.rem_euclid(map_len) as usize;
        let Some(degree_idx) = mapping[remainder] else {
            return Ok(None);
        };
        if degree_idx > scale_len {
            return Err(ScalaExchangeError::InvalidKbm {
                message: format!("键盘映射音级索引 {degree_idx} 超出音阶度数 {scale_len}"),
            });
        }
        return Ok(Some(
            f64::from(quotient) * formal_octave_cents + degree_cents[degree_idx],
        ));
    }

    let period_steps = formal_octave_degree as i32;
    let quotient = delta.div_euclid(period_steps);
    let remainder = delta.rem_euclid(period_steps) as usize;
    Ok(Some(
        f64::from(quotient) * formal_octave_cents + degree_cents[remainder],
    ))
}

pub fn evaluate_scala_table_hz(
    scl: &ScalaScaleDoc,
    kbm: Option<&ScalaKbmDoc>,
) -> Result<[Option<f64>; 128], ScalaExchangeError> {
    let degree_cents = scl.validate()?;
    let scale_len = scl.degrees.len();

    let (
        first_midi_key,
        last_midi_key,
        middle_midi_key,
        reference_midi_key,
        reference_freq_hz,
        formal_octave_degree,
        key_mapping,
    ) = if let Some(kbm_doc) = kbm {
        kbm_doc.validate()?;
        let formal_octave = if kbm_doc.formal_octave_degree == 0 {
            scale_len
        } else {
            kbm_doc.formal_octave_degree
        };
        if formal_octave > scale_len {
            return Err(ScalaExchangeError::InvalidKbm {
                message: format!("形式八度音级 {formal_octave} 超出音阶度数 {scale_len}"),
            });
        }
        let mapping_slice = if kbm_doc.map_size == 0 {
            None
        } else {
            Some(kbm_doc.key_mapping.as_slice())
        };
        (
            kbm_doc.first_midi_key,
            kbm_doc.last_midi_key,
            kbm_doc.middle_midi_key,
            kbm_doc.reference_midi_key,
            kbm_doc.reference_freq_hz,
            formal_octave,
            mapping_slice,
        )
    } else {
        (
            0,
            127,
            DEFAULT_MIDDLE_MIDI_KEY,
            DEFAULT_REFERENCE_MIDI_KEY,
            DEFAULT_REFERENCE_FREQ_HZ,
            scale_len,
            None,
        )
    };

    let ref_cents = cents_from_middle_for_key(
        reference_midi_key,
        &degree_cents,
        scale_len,
        middle_midi_key,
        formal_octave_degree,
        key_mapping,
    )?
    .ok_or_else(|| ScalaExchangeError::InvalidKbm {
        message: format!("参考 MIDI 键 {reference_midi_key} 被标记为未映射 (x)"),
    })?;

    let mut table = [None; 128];
    for midi_key in first_midi_key..=last_midi_key {
        let Some(key_cents) = cents_from_middle_for_key(
            midi_key,
            &degree_cents,
            scale_len,
            middle_midi_key,
            formal_octave_degree,
            key_mapping,
        )?
        else {
            continue;
        };
        let freq_hz = reference_freq_hz * 2.0_f64.powf((key_cents - ref_cents) / 1200.0);
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(ScalaExchangeError::InvalidFrequency {
                freq_hz,
                message: format!("MIDI 键 {midi_key} 计算得到非法频率"),
            });
        }
        table[usize::from(midi_key)] = Some(freq_hz);
    }

    Ok(table)
}
