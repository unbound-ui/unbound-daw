use super::{
    RppChunkKind, RppLineEnding, RppQuoteStyle, RppSpecConfig, RppSpecError, choose_quote_style,
    classify_chunk_kind, encode_base64_lines, escape_rpp_token, format_indent, is_valid_chunk_tag,
    parse_rpp_line_tokens, render_chunk_close, render_chunk_open, unescape_rpp_token,
    validate_and_decode_base64_chunk, validate_plugin_state_block, validate_rpp_hierarchy,
};

#[test]
fn test_config_validation_and_indent() {
    let cfg = RppSpecConfig::default();
    assert_eq!(cfg.line_ending, RppLineEnding::Lf);
    assert_eq!(format_indent(0, &cfg), Ok(String::new()));
    assert_eq!(format_indent(2, &cfg), Ok("    ".to_string()));

    let bad_indent = RppSpecConfig {
        indent_spaces: 0,
        ..RppSpecConfig::default()
    };
    assert!(matches!(
        bad_indent.validate(),
        Err(RppSpecError::InvalidIndentWidth { width: 0 })
    ));

    let bad_wrap = RppSpecConfig {
        base64_wrap_len: 75,
        ..RppSpecConfig::default()
    };
    assert!(matches!(
        bad_wrap.validate(),
        Err(RppSpecError::InvalidBase64WrapWidth { wrap_len: 75, .. })
    ));
}

#[test]
fn test_chunk_tag_classification_and_validity() {
    assert!(is_valid_chunk_tag("REAPER_PROJECT"));
    assert!(is_valid_chunk_tag("VST3"));
    assert!(is_valid_chunk_tag("VOLENV2"));
    assert!(!is_valid_chunk_tag(""));
    assert!(!is_valid_chunk_tag("track"));
    assert!(!is_valid_chunk_tag("TRACK$1"));

    assert_eq!(classify_chunk_kind("REAPER_PROJECT"), RppChunkKind::Project);
    assert_eq!(classify_chunk_kind("TRACK"), RppChunkKind::Track);
    assert_eq!(classify_chunk_kind("ITEM"), RppChunkKind::Item);
    assert_eq!(classify_chunk_kind("SOURCE"), RppChunkKind::Source);
    assert_eq!(classify_chunk_kind("FXCHAIN"), RppChunkKind::FxChain);
    assert_eq!(classify_chunk_kind("VST3"), RppChunkKind::PluginState);
    assert_eq!(classify_chunk_kind("VOLENV2"), RppChunkKind::Envelope);
    assert_eq!(classify_chunk_kind("CUSTOM_BLOCK"), RppChunkKind::Other);
}

#[test]
fn test_quote_style_escape_and_unescape_roundtrip() {
    let cfg = RppSpecConfig::default();
    assert_eq!(choose_quote_style("plain_name"), RppQuoteStyle::Unquoted);
    assert_eq!(
        choose_quote_style("hello world"),
        RppQuoteStyle::DoubleQuoted
    );
    assert_eq!(
        choose_quote_style("say \"hi\""),
        RppQuoteStyle::SingleQuoted
    );
    assert_eq!(
        choose_quote_style("both \"double\" and 'single'"),
        RppQuoteStyle::BacktickQuoted
    );

    let samples = [
        "simple",
        "track with spaces",
        "quote \"inside\"",
        "mixed \"d\" and 's'",
        "all \"d\" 's' `b` \\ slash",
    ];
    for sample in samples {
        let escaped = escape_rpp_token(sample, 1, &cfg);
        assert!(escaped.is_ok());
        if let Ok(tok) = escaped {
            let unescaped = unescape_rpp_token(&tok.value, 1);
            assert!(unescaped.is_ok());
            if let Ok(back) = unescaped {
                assert_eq!(back.value, sample);
            }
        }
    }
}

#[test]
fn test_token_errors_are_simplified_chinese() {
    let cfg = RppSpecConfig {
        max_token_len: 5,
        ..RppSpecConfig::default()
    };
    let err_len = escape_rpp_token("abcdef", 3, &cfg);
    assert!(matches!(
        err_len,
        Err(RppSpecError::TokenTooLong {
            line: 3,
            len: 6,
            max_len: 5
        })
    ));
    if let Err(err) = err_len {
        assert!(err.to_string().contains("超过上限"));
    }

    let err_unterminated = unescape_rpp_token("\"hello", 7);
    assert!(matches!(
        err_unterminated,
        Err(RppSpecError::UnterminatedQuote {
            line: 7,
            quote: '"'
        })
    ));
    if let Err(err) = err_unterminated {
        assert!(err.to_string().contains("未闭合"));
    }

    let err_ctrl = parse_rpp_line_tokens("NAME bad\x07val", 2, &RppSpecConfig::default());
    assert!(matches!(
        err_ctrl,
        Err(RppSpecError::ControlCharInToken { line: 2, code: 7 })
    ));
}

#[test]
fn test_base64_encode_decode_and_validation() {
    let cfg = RppSpecConfig::default();
    let payload = b"REAPER-PLUGIN-STATE-CHUNK-BYTES-1234567890";
    let lines = encode_base64_lines(payload, &cfg);
    assert!(lines.is_ok());
    if let Ok(encoded_lines) = lines {
        let refs: Vec<&str> = encoded_lines.iter().map(String::as_str).collect();
        let decoded = validate_and_decode_base64_chunk(&refs, &cfg);
        assert!(decoded.is_ok());
        if let Ok((bytes, report)) = decoded {
            assert_eq!(bytes, payload);
            assert_eq!(report.decoded_len, payload.len());
            assert!(report.padded || payload.len().is_multiple_of(3));
        }
    }

    let bad_len = validate_and_decode_base64_chunk(&["ABC"], &cfg);
    assert!(matches!(
        bad_len,
        Err(RppSpecError::InvalidBase64Length { len: 3 })
    ));

    let bad_char = validate_and_decode_base64_chunk(&["AB$D"], &cfg);
    assert!(matches!(
        bad_char,
        Err(RppSpecError::InvalidBase64Char { index: 2, ch: '$' })
    ));

    let bad_pad = validate_and_decode_base64_chunk(&["AB==AAAA"], &cfg);
    assert!(matches!(
        bad_pad,
        Err(RppSpecError::InvalidBase64Padding { index: 2 })
    ));

    let plugin_report = validate_plugin_state_block("VST3", &["AAECAw=="], &cfg);
    assert!(plugin_report.is_ok());
    if let Ok(rep) = plugin_report {
        assert_eq!(rep.decoded_len, 4);
        assert!(rep.padded);
    }
}

#[test]
fn test_hierarchy_validation_and_render_helpers() {
    let cfg = RppSpecConfig::default();
    let open = render_chunk_open("TRACK", &["{GUID-1}"], 1, &cfg);
    let close = render_chunk_close(1, &cfg);
    assert_eq!(open, Ok("  <TRACK {GUID-1}".to_string()));
    assert_eq!(close, Ok("  >".to_string()));

    let doc = [
        "<REAPER_PROJECT 0.1 \"7.0\"",
        "  <TRACK {GUID-1}",
        "    NAME \"Lead Vocal\"",
        "    <FXCHAIN",
        "      <VST3 \"VST3: EQ\" eq.vst3 0 \"\"",
        "        U1RBVEUtREFUQQ==",
        "      >",
        "    >",
        "  >",
        ">",
    ]
    .join("\n");

    let report = validate_rpp_hierarchy(&doc, &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.total_chunks, 4);
        assert_eq!(rep.max_depth_reached, 4);
        assert_eq!(rep.chunk_counts.get("TRACK"), Some(&1));
        assert!(rep.plugin_state_tags.contains("VST3"));
    }

    let bad_indent = "<TRACK\n NAME \"Odd\"\n>";
    assert!(matches!(
        validate_rpp_hierarchy(bad_indent, &cfg),
        Err(RppSpecError::InvalidIndentAlignment {
            line: 2,
            spaces: 1,
            unit: 2
        })
    ));

    let unclosed = "<REAPER_PROJECT 0.1\n  <TRACK\n";
    assert!(matches!(
        validate_rpp_hierarchy(unclosed, &cfg),
        Err(RppSpecError::UnclosedChunk { .. })
    ));

    let extra_close = ">";
    assert!(matches!(
        validate_rpp_hierarchy(extra_close, &cfg),
        Err(RppSpecError::UnexpectedClosingBracket { line: 1 })
    ));
}
