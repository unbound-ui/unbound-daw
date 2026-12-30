pub fn escape_xml_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && c != '\n' && c != '\r' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

pub fn escape_xml_attr(input: &str) -> String {
    escape_xml_text(input)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SvgValidationReport {
    pub element_count: usize,
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub view_box: (f32, f32, f32, f32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvgValidationError {
    pub reason: String,
}

impl std::fmt::Display for SvgValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for SvgValidationError {}

fn is_valid_entity_prefix(s: &str) -> bool {
    let Some(semi) = s.find(';') else {
        return false;
    };
    let entity = &s[..semi];
    if matches!(entity, "amp" | "lt" | "gt" | "quot" | "apos") {
        return true;
    }
    if let Some(hex) = entity.strip_prefix("#x") {
        return !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    if let Some(dec) = entity.strip_prefix('#') {
        return !dec.is_empty() && dec.chars().all(|c| c.is_ascii_digit());
    }
    false
}

fn check_unescaped_ampersands(text: &str) -> Result<(), SvgValidationError> {
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'&' && !is_valid_entity_prefix(&text[i + 1..]) {
            return Err(SvgValidationError {
                reason: "unescaped ampersand detected".to_string(),
            });
        }
    }
    Ok(())
}

fn parse_view_box(val: &str) -> Option<(f32, f32, f32, f32)> {
    let parts: Vec<f32> = val
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    if parts.len() == 4 {
        Some((parts[0], parts[1], parts[2], parts[3]))
    } else {
        None
    }
}

fn update_bounds(min_v: &mut f32, max_v: &mut f32, val: f32) {
    if val.is_finite() {
        if val < *min_v {
            *min_v = val;
        }
        if val > *max_v {
            *max_v = val;
        }
    }
}

pub fn validate_well_formed_svg(svg: &str) -> Result<SvgValidationReport, SvgValidationError> {
    if svg.contains("@font-face") {
        return Err(SvgValidationError {
            reason: "forbidden @font-face reference".to_string(),
        });
    }
    let trimmed = svg.trim();
    if !trimmed.starts_with("<svg") {
        return Err(SvgValidationError {
            reason: "root element must be <svg>".to_string(),
        });
    }
    let mut stack: Vec<String> = Vec::new();
    let mut pos = 0usize;
    let mut element_count = 0usize;
    let mut has_xmlns = false;
    let mut view_box: Option<(f32, f32, f32, f32)> = None;
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut seen_root = false;

    while pos < trimmed.len() {
        let rest = &trimmed[pos..];
        let Some(lt_rel) = rest.find('<') else {
            check_unescaped_ampersands(rest)?;
            break;
        };
        check_unescaped_ampersands(&rest[..lt_rel])?;
        let tag_start = pos + lt_rel + 1;
        let Some(gt_rel) = trimmed[tag_start..].find('>') else {
            return Err(SvgValidationError {
                reason: "unclosed tag bracket".to_string(),
            });
        };
        let raw_tag = &trimmed[tag_start..tag_start + gt_rel];
        pos = tag_start + gt_rel + 1;

        if raw_tag.starts_with("!--") {
            if !raw_tag.ends_with("--") {
                return Err(SvgValidationError {
                    reason: "unclosed xml comment".to_string(),
                });
            }
            continue;
        }
        if let Some(closing) = raw_tag.strip_prefix('/') {
            let name = closing.trim();
            let Some(open) = stack.pop() else {
                return Err(SvgValidationError {
                    reason: format!("unexpected closing tag </{name}>"),
                });
            };
            if open != name {
                return Err(SvgValidationError {
                    reason: format!("mismatched closing tag </{name}> for <{open}>"),
                });
            }
            continue;
        }

        let (inner, self_closing) = match raw_tag.strip_suffix('/') {
            Some(s) => (s.trim(), true),
            None => (raw_tag.trim(), false),
        };
        let name_end = inner
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(inner.len());
        let tag_name = &inner[..name_end];
        if tag_name.is_empty() {
            return Err(SvgValidationError {
                reason: "empty tag name".to_string(),
            });
        }
        if tag_name == "image" {
            return Err(SvgValidationError {
                reason: "forbidden <image> element".to_string(),
            });
        }

        element_count += 1;
        let mut attr_str = inner[name_end..].trim();
        let is_root = !seen_root && tag_name == "svg";
        if is_root {
            seen_root = true;
        }

        let mut elem_x: Option<f32> = None;
        let mut elem_y: Option<f32> = None;
        let mut elem_w: Option<f32> = None;
        let mut elem_h: Option<f32> = None;

        while !attr_str.is_empty() {
            let Some(eq) = attr_str.find('=') else {
                return Err(SvgValidationError {
                    reason: format!("malformed attribute in <{tag_name}>"),
                });
            };
            let attr_name = attr_str[..eq].trim();
            if attr_name.is_empty() {
                return Err(SvgValidationError {
                    reason: format!("empty attribute name in <{tag_name}>"),
                });
            }
            let after_eq = attr_str[eq + 1..].trim_start();
            let Some(quote) = after_eq.chars().next().filter(|&c| c == '"' || c == '\'') else {
                return Err(SvgValidationError {
                    reason: format!("unquoted attribute {attr_name} in <{tag_name}>"),
                });
            };
            let val_start = &after_eq[1..];
            let Some(close_q) = val_start.find(quote) else {
                return Err(SvgValidationError {
                    reason: format!("unclosed attribute quote for {attr_name} in <{tag_name}>"),
                });
            };
            let attr_val = &val_start[..close_q];
            check_unescaped_ampersands(attr_val)?;

            if (attr_name == "href" || attr_name == "xlink:href")
                && (attr_val.starts_with("http://") || attr_val.starts_with("https://"))
            {
                return Err(SvgValidationError {
                    reason: "forbidden external href reference".to_string(),
                });
            }
            if is_root && attr_name == "xmlns" && attr_val == "http://www.w3.org/2000/svg" {
                has_xmlns = true;
            }
            if is_root && attr_name == "viewBox" {
                view_box = parse_view_box(attr_val);
            }
            if !is_root {
                match attr_name {
                    "x" => {
                        if let Ok(v) = attr_val.parse::<f32>() {
                            elem_x = Some(v);
                            update_bounds(&mut min_x, &mut max_x, v);
                        }
                    }
                    "y" => {
                        if let Ok(v) = attr_val.parse::<f32>() {
                            elem_y = Some(v);
                            update_bounds(&mut min_y, &mut max_y, v);
                        }
                    }
                    "x1" | "x2" | "cx" => {
                        if let Ok(v) = attr_val.parse::<f32>() {
                            update_bounds(&mut min_x, &mut max_x, v);
                        }
                    }
                    "y1" | "y2" | "cy" => {
                        if let Ok(v) = attr_val.parse::<f32>() {
                            update_bounds(&mut min_y, &mut max_y, v);
                        }
                    }
                    "width" => {
                        if let Ok(v) = attr_val.parse::<f32>() {
                            elem_w = Some(v);
                        }
                    }
                    "height" => {
                        if let Ok(v) = attr_val.parse::<f32>() {
                            elem_h = Some(v);
                        }
                    }
                    _ => {}
                }
            }
            attr_str = val_start[close_q + 1..].trim_start();
        }

        if let (Some(x), Some(w)) = (elem_x, elem_w) {
            update_bounds(&mut min_x, &mut max_x, x + w);
        }
        if let (Some(y), Some(h)) = (elem_y, elem_h) {
            update_bounds(&mut min_y, &mut max_y, y + h);
        }

        if !self_closing {
            stack.push(tag_name.to_string());
        }
    }

    if !stack.is_empty() {
        return Err(SvgValidationError {
            reason: format!("unclosed elements: {}", stack.join(", ")),
        });
    }
    if !has_xmlns {
        return Err(SvgValidationError {
            reason: "missing SVG 1.1 xmlns declaration".to_string(),
        });
    }
    let Some(vb) = view_box else {
        return Err(SvgValidationError {
            reason: "missing or invalid viewBox attribute".to_string(),
        });
    };
    if !min_x.is_finite() {
        min_x = vb.0;
        max_x = vb.0;
        min_y = vb.1;
        max_y = vb.1;
    }

    Ok(SvgValidationReport {
        element_count,
        min_x,
        max_x,
        min_y,
        max_y,
        view_box: vb,
    })
}
