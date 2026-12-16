    use super::*;

    #[test]
    fn parses_model_list() {
        let body: ModelsResponse =
            serde_json::from_str(r#"{"data":[{"id":"a"},{"id":"b"}]}"#).unwrap();
        let ids: Vec<_> = body.data.into_iter().map(|entry| entry.id).collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn parses_delta_content() {
        let line = r#"data: {"choices":[{"delta":{"content":"你好"}}]}"#;
        assert_eq!(parse_sse_data(line).unwrap(), Some("你好".to_owned()));
    }

    #[test]
    fn ignores_non_data_and_done_lines() {
        assert_eq!(parse_sse_data("event: message").unwrap(), None);
        assert_eq!(parse_sse_data("").unwrap(), None);
        assert_eq!(parse_sse_data("data:").unwrap(), None);
        assert_eq!(parse_sse_data("data: [DONE]").unwrap(), None);
    }

    #[test]
    fn chunk_without_content_yields_none() {
        let line = r#"data: {"choices":[{"delta":{}}]}"#;
        assert_eq!(parse_sse_data(line).unwrap(), None);
    }

    #[test]
    fn sse_error_event_surfaces_the_provider_message() {
        // DeepSeek 等网关鉴权失败 / 余额不足时在流里发 `{"error":{"message":...}}`
        // （无 `choices`）；文案必须是服务端原因本身，不带解析噪声（审计发现 10）。
        let error = parse_sse_data(r#"data: {"error":{"message":"Insufficient Balance"}}"#)
            .expect_err("error event must fail");
        assert!(matches!(error, ProviderError::Protocol(_)), "{error:?}");
        assert!(!error.to_string().contains("choices"), "{}", error);
        assert!(
            error.to_string().contains("Insufficient Balance"),
            "{}",
            error
        );
    }

    #[test]
    fn mid_stream_error_event_fails_with_the_reason() {
        let cancel = CancelToken::new();
        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n",
            "data: {\"error\":{\"message\":\"Insufficient Balance\"}}\n",
        );
        let error = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {})
            .expect_err("mid-stream error must fail");
        assert!(!error.to_string().contains("choices"), "{}", error);
        assert!(
            error.to_string().contains("Insufficient Balance"),
            "{}",
            error
        );
    }

    #[test]
    fn oversized_sse_translation_is_a_protocol_error() {
        // 累积译文超过 1MB 立即中断（对照 catalog 的限量读，审计发现 19d）。
        let cancel = CancelToken::new();
        let chunk = "x".repeat(1024);
        let mut body = String::new();
        for _ in 0..1200 {
            body.push_str(&format!(
                "data: {{\"choices\":[{{\"delta\":{{\"content\":\"{chunk}\"}}}}]}}\n"
            ));
        }
        let result = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {});
        assert!(matches!(result, Err(ProviderError::Protocol(_))));
    }

    #[test]
    fn status_body_error_message_is_extracted() {
        assert_eq!(
            error_reason(br#"{"error":{"message":"Insufficient Balance"}}"#),
            Some("Insufficient Balance".to_owned())
        );
        assert_eq!(error_reason(br#"{"error":{"code":429}}"#), None);
        assert_eq!(error_reason(br#"{"error":"bare string"}"#), None);
        assert_eq!(error_reason(b"{not json"), None);
        assert_eq!(error_reason(b"\xff\xfe\xfd"), None);
    }

    #[test]
    fn malformed_chunk_is_protocol_error() {
        assert!(matches!(
            parse_sse_data("data: {not json"),
            Err(ProviderError::Protocol(_))
        ));
    }

    #[test]
    fn endpoint_joins_without_double_slash() {
        let provider = OpenAiCompatible::new("https://api.example.com/v1/", "key", "model");
        assert_eq!(
            provider.endpoint(),
            "https://api.example.com/v1/chat/completions"
        );
    }

    #[test]
    fn thinking_is_omitted_unless_reasoning_is_disabled() {
        let request = |thinking| ChatRequest {
            model: "deepseek-flash",
            stream: true,
            messages: Vec::new(),
            thinking,
        };

        let disabled =
            serde_json::to_string(&request(Some(Thinking { kind: "disabled" }))).unwrap();
        assert!(
            disabled.contains(r#""thinking":{"type":"disabled"}"#),
            "{disabled}"
        );

        let default = serde_json::to_string(&request(None)).unwrap();
        assert!(!default.contains("thinking"), "{default}");
    }

    #[test]
    fn reasoning_flag_is_kept_on_the_provider() {
        let provider = OpenAiCompatible::new("https://api.deepseek.com", "key", "deepseek-flash");
        assert!(!provider.disable_reasoning);
        assert!(provider.disable_reasoning(true).disable_reasoning);
    }

    #[test]
    fn empty_sse_stream_returns_protocol_error() {
        let cancel = CancelToken::new();
        let body = "data: {\"choices\":[{\"delta\":{}}]}\n\ndata: [DONE]\n";
        let result = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {});
        assert!(matches!(result, Err(ProviderError::Protocol(_))));

        let whitespace = "data: {\"choices\":[{\"delta\":{\"content\":\"   \"}}]}\n";
        let result = read_sse_stream(std::io::Cursor::new(whitespace), &cancel, &mut |_| {});
        assert!(matches!(result, Err(ProviderError::Protocol(_))));
    }

    #[test]
    fn sse_stream_collects_chunks_and_respects_cancel() {
        let cancel = CancelToken::new();
        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"世界\"}}]}\n",
            "data: [DONE]\n",
        );
        let mut seen = Vec::new();
        let out = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |c| {
            seen.push(c.to_owned());
        })
        .unwrap();
        assert_eq!(out, "你好世界");
        assert_eq!(seen, ["你好", "世界"]);

        cancel.cancel();
        let cancelled = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {});
        assert!(matches!(cancelled, Err(ProviderError::Cancelled)));
    }

    #[test]
    fn truncated_sse_stream_is_not_accepted() {
        let cancel = CancelToken::new();
        let body = "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n";
        let result = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {});
        assert!(
            matches!(result, Err(ProviderError::Protocol(_))),
            "EOF without [DONE]/finish_reason must fail"
        );
    }

    #[test]
    fn finish_reason_accepts_stream_without_done() {
        let cancel = CancelToken::new();
        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n",
        );
        let out = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {}).unwrap();
        assert_eq!(out, "你好");
    }

    #[test]
    fn oversized_sse_line_is_rejected() {
        let cancel = CancelToken::new();
        let mut body = String::new();
        body.push_str("data: ");
        body.push_str(&"x".repeat(2 * 1024 * 1024 + 1));
        body.push('\n');
        let result = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {});
        assert!(matches!(result, Err(ProviderError::Protocol(_))));
    }

    #[test]
    fn local_endpoint_allows_empty_api_key() {
        let local = OpenAiCompatible::from_sources(
            Some("http://localhost:11434/v1"),
            Some(""),
            Some("qwen2.5"),
            false,
        );
        assert!(local.is_ok(), "local ollama should not require api_key");
    }

    #[test]
    fn local_endpoint_bypasses_proxy_while_remote_uses_it() {
        let remote = OpenAiCompatible::new("https://api.openai.com/v1", "k", "gpt")
            .with_proxy(Some("http://127.0.0.1:7890"));
        assert!(
            remote.agent.config().proxy().is_some(),
            "remote provider should route through configured proxy"
        );

        let local = OpenAiCompatible::new("http://localhost:11434/v1", "", "qwen2.5")
            .with_proxy(Some("http://127.0.0.1:7890"));
        assert!(
            local.agent.config().proxy().is_none(),
            "local ollama endpoint must bypass proxy"
        );

        let direct =
            OpenAiCompatible::new("https://api.openai.com/v1", "k", "gpt").with_proxy(None);
        assert!(
            direct.agent.config().proxy().is_none(),
            "disabling proxy must stay direct"
        );
    }

/// 审计 16·18：协议错误消息里的原始 `data:` 样本必须截断——异常端点可发一条
/// 行限内的 2MB 非法行，原文进错误串会随 failures 与顶栏文案一起放大。
#[test]
fn protocol_error_quotes_a_truncated_data_sample() {
    let long = "x".repeat(2 * 1024 * 1024);
    let error = parse_sse_data(&format!("data:{long}"))
        .expect_err("invalid json must be a protocol error");
    let ProviderError::Protocol(message) = error else {
        panic!("expected a protocol error");
    };
    assert!(
        message.chars().count() < 500,
        "error message must stay small, got {} chars",
        message.chars().count()
    );
    assert!(message.contains('…'), "truncated samples carry an ellipsis");
}
