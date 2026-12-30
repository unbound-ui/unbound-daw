use std::collections::BTreeMap;

use super::types::{InterchangeError, SecurityLimits};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct XmlElement {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub children: Vec<XmlElement>,
    pub text: String,
}

impl XmlElement {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attributes.get(key).map(String::as_str)
    }

    pub fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.children.iter().filter(move |child| child.name == name)
    }
}

pub(crate) fn parse_xml(
    input: &str,
    limits: &SecurityLimits,
) -> Result<XmlElement, InterchangeError> {
    limits.validate()?;
    if input.len() > limits.max_entry_bytes {
        return Err(InterchangeError::EntryTooLarge {
            entry: "project.xml".to_owned(),
            actual: input.len(),
            limit: limits.max_entry_bytes,
        });
    }
    reject_forbidden_declarations(input)?;

    let mut parser = XmlParser::new(input, limits);
    parser.skip_bom();
    parser.skip_misc()?;
    let root = parser.parse_element(1)?;
    parser.skip_misc()?;
    if !parser.is_eof() {
        return Err(parser.malformed("根节点之后存在多余内容"));
    }
    Ok(root)
}

fn reject_forbidden_declarations(input: &str) -> Result<(), InterchangeError> {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i + 2 < bytes.len() {
        if bytes[i] == b'<' && bytes[i + 1] == b'!' {
            if bytes[i..].starts_with(b"<!--") {
                if let Some(end_rel) = find_subslice(&bytes[i + 4..], b"-->") {
                    i += 4 + end_rel + 3;
                    continue;
                }
                return Err(InterchangeError::XmlMalformed {
                    position: i,
                    reason: "未闭合的 XML 注释".to_owned(),
                });
            }
            if bytes[i..].starts_with(b"<![CDATA[") {
                if let Some(end_rel) = find_subslice(&bytes[i + 9..], b"]]>") {
                    i += 9 + end_rel + 3;
                    continue;
                }
                return Err(InterchangeError::XmlMalformed {
                    position: i,
                    reason: "未闭合的 CDATA 段".to_owned(),
                });
            }
            let rest = &bytes[i + 2..];
            if starts_with_ignore_ascii_case(rest, b"ENTITY")
                || starts_with_ignore_ascii_case(rest, b"DOCTYPE")
            {
                return Err(InterchangeError::XmlEntityForbidden);
            }
        }
        i += 1;
    }
    Ok(())
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn starts_with_ignore_ascii_case(slice: &[u8], prefix: &[u8]) -> bool {
    slice.len() >= prefix.len() && slice[..prefix.len()].eq_ignore_ascii_case(prefix)
}

struct XmlParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    limits: &'a SecurityLimits,
    node_count: usize,
}

impl<'a> XmlParser<'a> {
    fn new(src: &'a str, limits: &'a SecurityLimits) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            limits,
            node_count: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_bom(&mut self) {
        if self.rest().starts_with('\u{FEFF}') {
            self.pos += '\u{FEFF}'.len_utf8();
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek_byte() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn skip_misc(&mut self) -> Result<(), InterchangeError> {
        loop {
            self.skip_whitespace();
            if self.rest().starts_with("<?") {
                self.pos += 2;
                let Some(end_rel) = self.rest().find("?>") else {
                    return Err(self.malformed("未闭合的处理指令"));
                };
                self.pos += end_rel + 2;
            } else if self.rest().starts_with("<!--") {
                self.pos += 4;
                let Some(end_rel) = self.rest().find("-->") else {
                    return Err(self.malformed("未闭合的 XML 注释"));
                };
                self.pos += end_rel + 3;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn parse_element(&mut self, depth: usize) -> Result<XmlElement, InterchangeError> {
        if depth > self.limits.max_xml_depth {
            return Err(InterchangeError::XmlDepthLimitExceeded {
                depth,
                limit: self.limits.max_xml_depth,
            });
        }
        self.node_count =
            self.node_count
                .checked_add(1)
                .ok_or(InterchangeError::XmlNodeLimitExceeded {
                    limit: self.limits.max_xml_nodes,
                })?;
        if self.node_count > self.limits.max_xml_nodes {
            return Err(InterchangeError::XmlNodeLimitExceeded {
                limit: self.limits.max_xml_nodes,
            });
        }

        if self.peek_byte() != Some(b'<') {
            return Err(self.malformed("期望元素起始符 '<'"));
        }
        self.pos += 1;

        if matches!(self.peek_byte(), Some(b'!' | b'?' | b'/')) {
            return Err(self.malformed("意外的标记起始序列"));
        }

        let name = self.parse_name()?;
        let mut attributes = BTreeMap::new();

        loop {
            self.skip_whitespace();
            if self.rest().starts_with("/>") {
                self.pos += 2;
                return Ok(XmlElement {
                    name,
                    attributes,
                    children: Vec::new(),
                    text: String::new(),
                });
            }
            if self.peek_byte() == Some(b'>') {
                self.pos += 1;
                break;
            }
            if self.is_eof() {
                return Err(self.malformed("标签未闭合"));
            }

            if attributes.len() >= self.limits.max_xml_attributes_per_element {
                return Err(InterchangeError::XmlAttributeLimitExceeded {
                    element: name,
                    limit: self.limits.max_xml_attributes_per_element,
                });
            }

            let attr_name = self.parse_name()?;
            self.skip_whitespace();
            if self.peek_byte() != Some(b'=') {
                return Err(self.malformed("属性名后缺少 '='"));
            }
            self.pos += 1;
            self.skip_whitespace();
            let attr_val = self.parse_attr_value()?;
            attributes.insert(attr_name, attr_val);
        }

        let mut children = Vec::new();
        let mut text = String::new();

        loop {
            if self.is_eof() {
                return Err(self.malformed("缺少结束标签"));
            }
            if self.rest().starts_with("</") {
                self.pos += 2;
                let close_name = self.parse_name()?;
                self.skip_whitespace();
                if self.peek_byte() != Some(b'>') {
                    return Err(self.malformed("结束标签缺少 '>'"));
                }
                self.pos += 1;
                if close_name != name {
                    return Err(self.malformed(&format!(
                        "结束标签 </{close_name}> 与起始标签 <{name}> 不匹配"
                    )));
                }
                break;
            }
            if self.rest().starts_with("<!--") {
                self.pos += 4;
                let Some(end_rel) = self.rest().find("-->") else {
                    return Err(self.malformed("未闭合的 XML 注释"));
                };
                self.pos += end_rel + 3;
                continue;
            }
            if self.rest().starts_with("<![CDATA[") {
                self.pos += 9;
                let Some(end_rel) = self.rest().find("]]>") else {
                    return Err(self.malformed("未闭合的 CDATA 段"));
                };
                text.push_str(&self.rest()[..end_rel]);
                self.pos += end_rel + 3;
                continue;
            }
            if self.rest().starts_with("<?") {
                self.pos += 2;
                let Some(end_rel) = self.rest().find("?>") else {
                    return Err(self.malformed("未闭合的处理指令"));
                };
                self.pos += end_rel + 2;
                continue;
            }
            if self.peek_byte() == Some(b'<') {
                let child = self.parse_element(depth + 1)?;
                children.push(child);
                continue;
            }

            let start = self.pos;
            while let Some(b) = self.peek_byte() {
                if b == b'<' {
                    break;
                }
                self.pos += 1;
            }
            let chunk = &self.src[start..self.pos];
            let unescaped = unescape_xml_text(chunk, start)?;
            text.push_str(&unescaped);
        }

        Ok(XmlElement {
            name,
            attributes,
            children,
            text,
        })
    }

    fn parse_name(&mut self) -> Result<String, InterchangeError> {
        let start = self.pos;
        while let Some(b) = self.peek_byte() {
            let valid = if self.pos == start {
                b.is_ascii_alphabetic() || b == b'_' || b == b':'
            } else {
                b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
            };
            if valid {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(self.malformed("无效的 XML 标识符"));
        }
        Ok(self.src[start..self.pos].to_owned())
    }

    fn parse_attr_value(&mut self) -> Result<String, InterchangeError> {
        let Some(quote) = self.peek_byte() else {
            return Err(self.malformed("属性值缺少引号"));
        };
        if quote != b'"' && quote != b'\'' {
            return Err(self.malformed("属性值必须使用引号包裹"));
        }
        self.pos += 1;
        let start = self.pos;
        while let Some(b) = self.peek_byte() {
            if b == quote {
                let raw = &self.src[start..self.pos];
                self.pos += 1;
                return unescape_xml_text(raw, start);
            }
            self.pos += 1;
        }
        Err(self.malformed("属性值引号未闭合"))
    }

    fn malformed(&self, reason: &str) -> InterchangeError {
        InterchangeError::XmlMalformed {
            position: self.pos,
            reason: reason.to_owned(),
        }
    }
}

fn unescape_xml_text(input: &str, base_offset: usize) -> Result<String, InterchangeError> {
    if !input.contains('&') {
        return Ok(input.to_owned());
    }
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    while let Some(amp_rel) = input[cursor..].find('&') {
        let amp_idx = cursor + amp_rel;
        out.push_str(&input[cursor..amp_idx]);
        let after_amp = amp_idx + 1;
        let Some(semi_rel) = input[after_amp..].find(';') else {
            return Err(InterchangeError::XmlMalformed {
                position: base_offset + amp_idx,
                reason: "未闭合的字符实体引用".to_owned(),
            });
        };
        let entity = &input[after_amp..after_amp + semi_rel];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let hex = &entity[2..];
                let code =
                    u32::from_str_radix(hex, 16).map_err(|_| InterchangeError::XmlMalformed {
                        position: base_offset + amp_idx,
                        reason: format!("非法的十六进制字符实体 &#{entity};"),
                    })?;
                let ch = char::from_u32(code).ok_or_else(|| InterchangeError::XmlMalformed {
                    position: base_offset + amp_idx,
                    reason: format!("无效的 Unicode 码点 {code:#x}"),
                })?;
                out.push(ch);
            }
            _ if entity.starts_with('#') => {
                let dec = &entity[1..];
                let code = dec
                    .parse::<u32>()
                    .map_err(|_| InterchangeError::XmlMalformed {
                        position: base_offset + amp_idx,
                        reason: format!("非法的十进制字符实体 &{entity};"),
                    })?;
                let ch = char::from_u32(code).ok_or_else(|| InterchangeError::XmlMalformed {
                    position: base_offset + amp_idx,
                    reason: format!("无效的 Unicode 码点 {code}"),
                })?;
                out.push(ch);
            }
            _ => {
                return Err(InterchangeError::XmlEntityForbidden);
            }
        }
        cursor = after_amp + semi_rel + 1;
    }
    out.push_str(&input[cursor..]);
    Ok(out)
}

pub(crate) struct XmlWriter {
    buf: String,
    indent: usize,
}

impl XmlWriter {
    pub fn new() -> Self {
        let mut buf = String::with_capacity(4096);
        buf.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
        Self { buf, indent: 0 }
    }

    pub fn open_tag(&mut self, name: &str, attrs: &[(&str, String)]) {
        self.push_indent();
        self.buf.push('<');
        self.buf.push_str(name);
        self.push_attrs(attrs);
        self.buf.push_str(">\n");
        self.indent += 1;
    }

    pub fn empty_tag(&mut self, name: &str, attrs: &[(&str, String)]) {
        self.push_indent();
        self.buf.push('<');
        self.buf.push_str(name);
        self.push_attrs(attrs);
        self.buf.push_str("/>\n");
    }

    pub fn text_tag(&mut self, name: &str, attrs: &[(&str, String)], text: &str) {
        self.push_indent();
        self.buf.push('<');
        self.buf.push_str(name);
        self.push_attrs(attrs);
        self.buf.push('>');
        push_escaped(&mut self.buf, text);
        self.buf.push_str("</");
        self.buf.push_str(name);
        self.buf.push_str(">\n");
    }

    pub fn close_tag(&mut self, name: &str) {
        self.indent = self.indent.saturating_sub(1);
        self.push_indent();
        self.buf.push_str("</");
        self.buf.push_str(name);
        self.buf.push_str(">\n");
    }

    pub fn finish(self) -> String {
        self.buf
    }

    fn push_indent(&mut self) {
        for _ in 0..self.indent {
            self.buf.push_str("  ");
        }
    }

    fn push_attrs(&mut self, attrs: &[(&str, String)]) {
        for (key, value) in attrs {
            self.buf.push(' ');
            self.buf.push_str(key);
            self.buf.push_str("=\"");
            push_escaped(&mut self.buf, value);
            self.buf.push('"');
        }
    }
}

fn push_escaped(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
}
