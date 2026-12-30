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
        // 与免费源共用同一套提取（审计 18·20）：超集语义——除 `error.message` 外
        // 也认 `error` 字符串与非 JSON 文本首行（部分网关返回纯文本错误体）。
        assert_eq!(
            crate::free::error_reason(br#"{"error":{"message":"Insufficient Balance"}}"#),
            Some("Insufficient Balance".to_owned())
        );
        assert_eq!(
            crate::free::error_reason(br#"{"error":"bare string"}"#),
            Some("bare string".to_owned())
        );
        assert_eq!(
            crate::free::error_reason(b"plain text error"),
            Some("plain text error".to_owned())
        );
        assert_eq!(crate::free::error_reason(br#"{"error":{"code":429}}"#), None);
        assert_eq!(
            crate::free::error_reason(b"{not json"),
            Some("{not json".to_owned())
        );
        assert_eq!(crate::free::error_reason(b"\xff\xfe\xfd"), None);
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
    fn single_buffer_many_lines_do_not_overcount_total_read() {
        // 审计 36·18:同一 BufReader 缓冲里多行逐行 fill_buf 时,旧实现每行都重复
        // 累加整个剩余缓冲,约 60KB 的真实响应会被误判超过 16MB 上限。
        let cancel = CancelToken::new();
        let mut body = String::new();
        for _ in 0..800 {
            body.push_str(&format!(": {}\n", "x".repeat(70)));
        }
        body.push_str("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n");
        body.push_str("data: [DONE]\n");
        assert!(body.len() < 64 * 1024);
        let reader = std::io::BufReader::with_capacity(64 * 1024, std::io::Cursor::new(body));
        let out = read_sse_stream(reader, &cancel, &mut |_| {}).unwrap();
        assert_eq!(out, "ok");
    }

    #[test]
    fn large_sse_response_across_buffers_below_limit_is_accepted() {
        let cancel = CancelToken::new();
        let mut body = String::new();
        let line = format!(": {}\n", "x".repeat(60_000));
        for _ in 0..240 {
            body.push_str(&line);
        }
        body.push_str("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n");
        body.push_str("data: [DONE]\n");
        assert!(body.len() <= MAX_SSE_READ_BYTES);
        let reader = std::io::BufReader::new(std::io::Cursor::new(body));
        let out = read_sse_stream(reader, &cancel, &mut |_| {}).unwrap();
        assert_eq!(out, "ok");
    }

    #[test]
    fn sse_response_over_total_byte_limit_is_rejected() {
        let cancel = CancelToken::new();
        let mut body = String::new();
        let line = format!(": {}\n", "x".repeat(60_000));
        for _ in 0..300 {
            body.push_str(&line);
        }
        assert!(body.len() > MAX_SSE_READ_BYTES);
        let reader = std::io::BufReader::new(std::io::Cursor::new(body));
        let result = read_sse_stream(reader, &cancel, &mut |_| {});
        assert!(matches!(result, Err(ProviderError::Protocol(_))));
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

/// 模拟「发完最后帧后既不发 `[DONE]` 也不关流」的网关：数据读尽后再读返回
/// `WouldBlock`（不 EOF）。修复前这里会一直读到超时（审计 18·5）。
struct NeverClosing<'a> {
    data: std::io::Cursor<&'a str>,
}

impl std::io::Read for NeverClosing<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.data.read(buf) {
            Ok(0) => Err(std::io::Error::new(
                std::io::ErrorKind::WouldBlock,
                "gateway keeps the chunked stream open",
            )),
            ok => ok,
        }
    }
}

impl std::io::BufRead for NeverClosing<'_> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        unreachable!("read_sse_stream 走 BufReader，fill_buf 在包装层");
    }
    fn consume(&mut self, _: usize) {}
}

#[test]
fn finish_reason_closes_the_stream_without_eof() {
    let cancel = CancelToken::new();
    let body = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"完整译文\"}}]}\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n",
    );
    let reader = std::io::BufReader::new(NeverClosing {
        data: std::io::Cursor::new(body),
    });
    // 修复前：见 finish_reason 不收尾，继续 fill_buf 撞上 WouldBlock → Err(Http)，
    // 已生成的整段译文被丢弃；修复后：见即收尾，译文照常返回。
    let out = read_sse_stream(reader, &cancel, &mut |_| {}).expect("finish_reason must finalize");
    assert_eq!(out, "完整译文");
}

/// 逐字节投喂（强制 UTF-8 多字节字符跨 `fill_buf` 边界切开）：行聚合后转 UTF-8，
/// 译文必须完整；流在 data 行中间 EOF 时必须报协议错误而不是静默丢字节（审计 18·14）。
#[test]
fn multibyte_chunks_split_across_read_boundaries_survive() {
    let cancel = CancelToken::new();
    let body = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"你好，世界 🚀\"}}]}\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n",
    );
    let reader = std::io::BufReader::with_capacity(1, OneByteAtATime { data: body.as_bytes() });
    let out = read_sse_stream(reader, &cancel, &mut |_| {}).unwrap();
    assert_eq!(out, "你好，世界 🚀");
}

/// 流在 data 行中间 EOF：整行是残缺 JSON，必须报协议错误（不能把残行静默当完整）。
#[test]
fn eof_mid_data_line_is_a_protocol_error() {
    let cancel = CancelToken::new();
    let body = "data: {\"choices\":[{\"delta\":{\"conten";
    let reader = std::io::BufReader::new(std::io::Cursor::new(body));
    let result = read_sse_stream(reader, &cancel, &mut |_| {});
    assert!(matches!(result, Err(ProviderError::Protocol(_))));
}

struct OneByteAtATime<'a> {
    data: &'a [u8],
}

impl std::io::Read for OneByteAtATime<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.data.is_empty() {
            return Ok(0);
        }
        buf[0] = self.data[0];
        self.data = &self.data[1..];
        Ok(1)
    }
}

    #[test]
    fn finish_reason_values_other_than_stop_are_protocol_errors() {
        // 审计 45·8：length/content_filter 截断/过滤不得当成功写入缓存。
        let cancel = CancelToken::new();
        for reason in ["length", "content_filter"] {
            let body = format!(
                "data: {{\"choices\":[{{\"delta\":{{\"content\":\"半截\"}},\"finish_reason\":\"{reason}\"}}]}}\n"
            );
            let error = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {})
                .expect_err("truncated stream must fail");
            assert!(
                matches!(error, ProviderError::Protocol(_)),
                "{reason}: {error:?}"
            );
        }
        // 空串 finish_reason 不算结束，后续 chunk 仍被收集，直到 stop。
        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"你\"},\"finish_reason\":\"\"}]}\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"好\"},\"finish_reason\":\"stop\"}]}\n",
        );
        let out = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {}).unwrap();
        assert_eq!(out, "你好");
    }

    #[test]
    fn long_error_messages_are_truncated() {
        // 审计 45 附录：异常端点的超长 error.message / JSON error_reason 截断到 200 字符。
        let long = "x".repeat(5000);
        let line = format!(r#"data: {{"error":{{"message":"{long}"}}}}"#);
        let error = parse_sse_data(&line).expect_err("error event");
        match &error {
            ProviderError::Protocol(detail) => {
                assert!(detail.chars().count() <= 201, "truncated: {}", detail.len());
            }
            other => panic!("unexpected error: {other:?}"),
        }
        let reason = crate::free::error_reason(
            format!(r#"{{"error":{{"message":"{long}"}}}}"#).as_bytes(),
        )
        .expect("reason");
        assert!(reason.chars().count() <= 201, "reason truncated");
    }

    #[test]
    fn local_endpoint_handles_case_and_userinfo() {
        // 审计 45 附录：scheme 大小写不敏感；先剥 userinfo 防 `localhost@evil` 误判。
        assert!(is_local_endpoint("HTTP://LOCALHOST:11434/v1"));
        assert!(is_local_endpoint("http://user:pass@localhost:11434/v1"));
        assert!(!is_local_endpoint("http://localhost:80@evil.com/v1"));
        assert!(!is_local_endpoint("https://example.com/v1"));
        assert!(is_local_endpoint("http://[::1]:8080/v1"));
    }
