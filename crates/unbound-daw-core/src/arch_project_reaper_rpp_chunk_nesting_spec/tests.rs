use super::{
    Base64StateKind, QuoteNormalizationMode, RppChunkSpecError, RppParseLimits, RppPluginFormat,
    RppQuoteStyle, audit_document_boundaries, collect_chunks_by_tag, encode_base64_lines,
    escape_rpp_string, format_rpp_token, parse_rpp_document, render_canonical_rpp,
    tokenize_rpp_line, unescape_rpp_string, validate_and_decode_base64_lines,
};

#[test]
fn parse_nested_reaper_project_with_plugin_state() {
    let payload = encode_base64_lines(b"unbound-daw-vst3-state-payload-v1", 16).join("\n      ");
    let sample = format!(
        "\u{feff}<REAPER_PROJECT 0.1 \"7.15/linux\"\n  TEMPO 128 4 4\n  <TRACK {{AAA-111}}\n    NAME \"Lead Synth \\\"Warm\\\"\"\n    <FXCHAIN\n      <VST3 \"VST3: Surge XT\" \"surge-xt.vst3\" 0 \"\"\n      {payload}\n      >\n    >\n  >\n>\n"
    );
    let doc = parse_rpp_document(&sample, &RppParseLimits::default());
    assert!(doc.is_ok());
    let Ok(doc) = doc else {
        return;
    };
    assert_eq!(doc.total_chunks, 4);
    assert_eq!(doc.max_depth_seen, 3);
    assert_eq!(doc.plugin_state_count, 1);
    assert!(doc.referenced_plugin_formats.contains("VST3"));
    let vst3_chunks = collect_chunks_by_tag(&doc.root, "VST3");
    assert_eq!(vst3_chunks.len(), 1);
    let state = vst3_chunks[0].plugin_state.as_ref();
    assert!(state.is_some());
    if let Some(state) = state {
        assert_eq!(state.kind, Base64StateKind::Vst3State);
        assert_eq!(state.plugin_format, RppPluginFormat::Vst3);
        assert_eq!(
            state.decoded_len,
            b"unbound-daw-vst3-state-payload-v1".len()
        );
    }
    let audit = audit_document_boundaries(&doc);
    assert_eq!(audit.total_decoded_state_bytes, 33);
    assert_eq!(audit.fingerprint_fnv1a, doc.fingerprint_fnv1a);
}

#[test]
fn tokenize_and_normalize_quotes_and_escapes() {
    let line = "NAME \"Kick \\\"Sub\\\"\" 'Bass Line' `Mix \"A\" 'B'` plain_token";
    let tokens = tokenize_rpp_line(line, 1);
    assert!(tokens.is_ok());
    let Ok(tokens) = tokens else {
        return;
    };
    assert_eq!(tokens.len(), 5);
    assert_eq!(tokens[1].value, "Kick \"Sub\"");
    assert_eq!(tokens[1].quote_style, RppQuoteStyle::DoubleQuoted);
    assert_eq!(tokens[2].value, "Bass Line");
    assert_eq!(tokens[2].quote_style, RppQuoteStyle::SingleQuoted);
    assert_eq!(tokens[3].value, "Mix \"A\" 'B'");
    assert_eq!(tokens[3].quote_style, RppQuoteStyle::BacktickQuoted);
    assert_eq!(tokens[4].value, "plain_token");
    assert_eq!(tokens[4].quote_style, RppQuoteStyle::Unquoted);

    assert_eq!(
        format_rpp_token("plain", QuoteNormalizationMode::PreserveMinimal),
        "plain"
    );
    assert_eq!(
        format_rpp_token("plain", QuoteNormalizationMode::AlwaysDoubleQuote),
        "\"plain\""
    );
    assert_eq!(
        format_rpp_token("Mix \"A\" 'B'", QuoteNormalizationMode::ReaperCompatible),
        "`Mix \"A\" 'B'`"
    );
    assert_eq!(
        format_rpp_token("Say \"Hi\"", QuoteNormalizationMode::ReaperCompatible),
        "'Say \"Hi\"'"
    );

    let escaped = escape_rpp_string("a\\b\nc\"d", '"');
    let unescaped = unescape_rpp_string(&escaped, 2);
    assert_eq!(unescaped, Ok(String::from("a\\b\nc\"d")));
}

#[test]
fn roundtrip_canonical_render_preserves_fingerprint() {
    let payload = encode_base64_lines(b"clap-binary-state-0123456789", 20).join("\n      ");
    let source = format!(
        "<REAPER_PROJECT 0.1 \"7.0\"\n  <TRACK\n    NAME 'Guitar \"Main\"'\n    <FXCHAIN\n      <CLAP \"CLAP: Tape\" \"tape.clap\"\n      {payload}\n      >\n    >\n  >\n>\n"
    );
    let limits = RppParseLimits::default();
    let Ok(first) = parse_rpp_document(&source, &limits) else {
        assert!(false);
        return;
    };
    let rendered = render_canonical_rpp(&first, QuoteNormalizationMode::ReaperCompatible, 24);
    let Ok(second) = parse_rpp_document(&rendered, &limits) else {
        assert!(false);
        return;
    };
    assert_eq!(first.fingerprint_fnv1a, second.fingerprint_fnv1a);
    assert_eq!(first.total_chunks, second.total_chunks);
    assert_eq!(first.plugin_state_count, second.plugin_state_count);
}

#[test]
fn reject_invalid_nesting_and_tag_boundaries() {
    let limits = RppParseLimits::default();
    assert_eq!(
        parse_rpp_document("   \n\t", &limits),
        Err(RppChunkSpecError::EmptyInput)
    );
    assert_eq!(
        parse_rpp_document(">\n", &limits),
        Err(RppChunkSpecError::UnexpectedClosingBrace { line: 1 })
    );
    assert_eq!(
        parse_rpp_document("<TRACK\n  NAME foo\n", &limits),
        Err(RppChunkSpecError::UnclosedChunk {
            tag: String::from("TRACK"),
            open_line: 1,
        })
    );
    assert_eq!(
        parse_rpp_document("<bad_tag\n>\n", &limits),
        Err(RppChunkSpecError::InvalidChunkTag {
            line: 1,
            tag: String::from("bad_tag"),
        })
    );

    let shallow = RppParseLimits {
        max_nesting_depth: 1,
        ..RppParseLimits::default()
    };
    assert_eq!(
        parse_rpp_document("<REAPER_PROJECT\n  <TRACK\n  >\n>\n", &shallow),
        Err(RppChunkSpecError::NestingTooDeep {
            line: 2,
            actual: 2,
            limit: 1,
        })
    );
}

#[test]
fn reject_invalid_quotes_and_escapes() {
    assert_eq!(
        tokenize_rpp_line("NAME \"unterminated", 3),
        Err(RppChunkSpecError::UnterminatedQuote {
            line: 3,
            quote: '"',
        })
    );
    assert_eq!(
        tokenize_rpp_line("NAME \"bad\\q\"", 4),
        Err(RppChunkSpecError::InvalidEscapeSequence {
            line: 4,
            sequence: String::from("\\q"),
        })
    );
    assert_eq!(
        unescape_rpp_string("trailing\\", 5),
        Err(RppChunkSpecError::InvalidEscapeSequence {
            line: 5,
            sequence: String::from("\\"),
        })
    );
}

#[test]
fn validate_base64_state_boundaries() {
    let limits = RppParseLimits::default();
    let bad_char = vec![(10, String::from("QUJD$==="))];
    assert_eq!(
        validate_and_decode_base64_lines("VST3", 9, &bad_char, &limits),
        Err(RppChunkSpecError::InvalidBase64Character { line: 10, ch: '$' })
    );

    let bad_pad = vec![(11, String::from("QU=D"))];
    assert_eq!(
        validate_and_decode_base64_lines("VST3", 9, &bad_pad, &limits),
        Err(RppChunkSpecError::InvalidBase64Padding { line: 11 })
    );

    let bad_len = vec![(12, String::from("QUJ"))];
    assert_eq!(
        validate_and_decode_base64_lines("VST3", 9, &bad_len, &limits),
        Err(RppChunkSpecError::InvalidBase64Length {
            line: 12,
            length: 3,
        })
    );

    let tiny_limit = RppParseLimits {
        max_base64_decoded_bytes: 2,
        ..RppParseLimits::default()
    };
    let valid_three = vec![(13, String::from("QUJD"))];
    assert_eq!(
        validate_and_decode_base64_lines("VST", 9, &valid_three, &tiny_limit),
        Err(RppChunkSpecError::Base64BlockTooLarge {
            tag: String::from("VST"),
            actual: 3,
            limit: 2,
        })
    );

    let line_limit = RppParseLimits {
        max_base64_line_chars: 4,
        ..RppParseLimits::default()
    };
    let long_line = vec![(14, String::from("QUJDQUJD"))];
    assert_eq!(
        validate_and_decode_base64_lines("VST", 9, &long_line, &line_limit),
        Err(RppChunkSpecError::Base64LineTooLong {
            line: 14,
            actual: 8,
            limit: 4,
        })
    );
}

#[test]
fn error_messages_are_chinese_and_empty_plugin_enforced() {
    let strict = RppParseLimits {
        require_plugin_state_payload: true,
        ..RppParseLimits::default()
    };
    let res = parse_rpp_document("<VST \"ReaEQ\" \"reaeq.so\"\n>\n", &strict);
    assert_eq!(
        res,
        Err(RppChunkSpecError::EmptyPluginStateBlock {
            tag: String::from("VST"),
            open_line: 1,
        })
    );
    if let Err(err) = res {
        assert!(err.to_string().contains("缺少 Base64 状态载荷"));
    }
    let bad_limits = RppParseLimits {
        max_nesting_depth: 0,
        ..RppParseLimits::default()
    };
    assert!(bad_limits.validate().is_err());
    assert_eq!(
        parse_rpp_document("<VST\n>\n", &RppParseLimits::default()),
        Err(RppChunkSpecError::MalformedPluginHeader {
            tag: String::from("VST"),
            open_line: 1,
        })
    );
}
