use super::INTERACTIVE_COURSE_EXT_KEY;
use super::evaluator::MAX_BPS;
use super::model::{CourseError, CourseProgressState};

const CODEC_VERSION: &str = "1";

fn escape_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(input: &str) -> Result<String, CourseError> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => {
                return Err(CourseError::CodecFormat {
                    detail: format!("不支持的转义字符：\\{other}"),
                });
            }
            None => {
                return Err(CourseError::CodecFormat {
                    detail: "字符串末尾存在悬空转义符".to_string(),
                });
            }
        }
    }
    Ok(out)
}

pub fn encode_course_progress(state: &CourseProgressState) -> String {
    let mut out = String::new();
    out.push_str(INTERACTIVE_COURSE_EXT_KEY);
    out.push('\t');
    out.push_str(CODEC_VERSION);
    out.push('\n');

    match &state.active_course_id {
        Some(course_id) => {
            out.push_str("ACTIVE\t");
            out.push_str(&escape_field(course_id));
            out.push('\n');
        }
        None => {
            out.push_str("ACTIVE_NONE\n");
        }
    }

    for (course_id, step_ids) in &state.completed_steps {
        let encoded_course = escape_field(course_id);
        for step_id in step_ids {
            out.push_str("DONE\t");
            out.push_str(&encoded_course);
            out.push('\t');
            out.push_str(&escape_field(step_id));
            out.push('\n');
        }
    }

    for (course_id, score_bps) in &state.best_scores_bps {
        out.push_str("SCORE\t");
        out.push_str(&escape_field(course_id));
        out.push('\t');
        out.push_str(&score_bps.to_string());
        out.push('\n');
    }

    for (course_id, count) in &state.hints_used {
        out.push_str("HINT\t");
        out.push_str(&escape_field(course_id));
        out.push('\t');
        out.push_str(&count.to_string());
        out.push('\n');
    }

    out
}

pub fn decode_course_progress(raw: &str) -> Result<CourseProgressState, CourseError> {
    if raw.is_empty() {
        return Err(CourseError::CodecFormat {
            detail: "输入内容为空".to_string(),
        });
    }

    let mut lines = raw.split('\n');
    let header = lines.next().ok_or_else(|| CourseError::CodecFormat {
        detail: "缺少协议头".to_string(),
    })?;
    let expected_header = format!("{INTERACTIVE_COURSE_EXT_KEY}\t{CODEC_VERSION}");
    if header != expected_header {
        return Err(CourseError::CodecFormat {
            detail: "协议头或版本号不匹配".to_string(),
        });
    }

    let mut state = CourseProgressState::default();
    let mut saw_active_line = false;

    for (index, line) in lines.enumerate() {
        if line.is_empty() {
            continue;
        }
        let line_no = index.saturating_add(2);
        let parts: Vec<&str> = line.split('\t').collect();
        match parts.first().copied() {
            Some("ACTIVE_NONE") => {
                if parts.len() != 1 || saw_active_line {
                    return Err(CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行当前课程标记重复或格式无效"),
                    });
                }
                saw_active_line = true;
                state.active_course_id = None;
            }
            Some("ACTIVE") => {
                if parts.len() != 2 || saw_active_line {
                    return Err(CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行当前课程记录重复或字段数量错误"),
                    });
                }
                saw_active_line = true;
                state.active_course_id = Some(unescape_field(parts[1])?);
            }
            Some("DONE") => {
                if parts.len() != 3 {
                    return Err(CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行已完成步骤字段数量错误"),
                    });
                }
                let course_id = unescape_field(parts[1])?;
                let step_id = unescape_field(parts[2])?;
                state
                    .completed_steps
                    .entry(course_id)
                    .or_default()
                    .insert(step_id);
            }
            Some("SCORE") => {
                if parts.len() != 3 {
                    return Err(CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行最佳得分字段数量错误"),
                    });
                }
                let course_id = unescape_field(parts[1])?;
                let score_bps = parts[2]
                    .parse::<u16>()
                    .map_err(|_| CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行得分数值解析失败"),
                    })?;
                if score_bps > MAX_BPS {
                    return Err(CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行得分超出基点上限：{score_bps}"),
                    });
                }
                if state.best_scores_bps.insert(course_id, score_bps).is_some() {
                    return Err(CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行存在重复得分记录"),
                    });
                }
            }
            Some("HINT") => {
                if parts.len() != 3 {
                    return Err(CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行提示次数记录字段数量错误"),
                    });
                }
                let course_id = unescape_field(parts[1])?;
                let count = parts[2]
                    .parse::<u16>()
                    .map_err(|_| CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行提示次数解析失败"),
                    })?;
                if state.hints_used.insert(course_id, count).is_some() {
                    return Err(CourseError::CodecFormat {
                        detail: format!("第 {line_no} 行存在重复提示次数记录"),
                    });
                }
            }
            Some(tag) => {
                return Err(CourseError::CodecFormat {
                    detail: format!("第 {line_no} 行包含未知记录类型：{tag}"),
                });
            }
            None => {
                return Err(CourseError::CodecFormat {
                    detail: format!("第 {line_no} 行记录为空"),
                });
            }
        }
    }

    if !saw_active_line {
        return Err(CourseError::CodecFormat {
            detail: "缺少当前课程状态记录".to_string(),
        });
    }

    Ok(state)
}
