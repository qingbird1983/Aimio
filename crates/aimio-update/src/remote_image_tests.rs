    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aimio-remote-{}-{tag}-{}",
            std::process::id(),
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// 本地 mock HTTP 服务：依次为每个连接返回 `responses` 中的响应体并关闭。
    fn serve(responses: Vec<Vec<u8>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(&response);
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/img")
    }

    fn ok_response(body: &[u8]) -> Vec<u8> {
        let mut response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        response.extend_from_slice(body);
        response
    }

    #[test]
    fn rejects_non_http_urls() {
        let root = temp_root("scheme");
        for url in [
            "file:///C:/x.png",
            "ftp://x/y.png",
            "example.com/a.png",
            "data:image/png;base64,AA",
        ] {
            assert!(matches!(
                fetch_remote_image(url, &root, None),
                Err(RemoteImageError::UnsupportedScheme)
            ));
            assert!(read_cached_remote_image(&root, url).is_none());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn downloads_once_then_serves_from_disk_cache() {
        let root = temp_root("ok");
        let url = serve(vec![ok_response(b"fake-image-bytes")]);
        // mock 在本机：走注入了放行校验的底层入口（真校验的拒绝路径由
        // validate_public_url 的单元测试覆盖，审计 16·10）。
        let allow: &dyn Fn(&str) -> Result<(), RemoteImageError> = &|_| Ok(());
        let path = fetch_with_limit(&url, &root, None, REMOTE_IMAGE_MAX_BYTES, allow).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"fake-image-bytes");
        assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("img"));
        assert!(path.parent().unwrap().ends_with(REMOTE_IMAGE_DIR));
        // 命中缓存：不再请求（服务端只有一个响应）。
        let again = fetch_with_limit(&url, &root, None, REMOTE_IMAGE_MAX_BYTES, allow).unwrap();
        assert_eq!(again, path);
        let bytes = read_cached_remote_image(&root, &url).unwrap();
        assert_eq!(bytes, b"fake-image-bytes");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_oversized_content_length_and_stream() {
        let root = temp_root("too-large");
        // 头声明超限：即使响应体很小也直接拒绝。
        let url = serve(vec![ok_response(b"0123456789")]);
        assert!(matches!(
            fetch_with_limit(&url, &root, None, 4, &|_: &str| Ok(())),
            Err(RemoteImageError::TooLarge)
        ));
        // 无 Content-Length：流式读到上限中止。
        let body = [b'x'; 32];
        let mut chunked =
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
        let mut remaining = &body[..];
        while !remaining.is_empty() {
            let take = remaining.len().min(8);
            chunked.extend_from_slice(format!("{take:x}\r\n").as_bytes());
            chunked.extend_from_slice(&remaining[..take]);
            chunked.extend_from_slice(b"\r\n");
            remaining = &remaining[take..];
        }
        chunked.extend_from_slice(b"0\r\n\r\n");
        let url = serve(vec![chunked]);
        let temp_root2 = temp_root("stream");
        assert!(matches!(
            fetch_with_limit(&url, &temp_root2, None, 16, &|_: &str| Ok(())),
            Err(RemoteImageError::TooLarge)
        ));
        // 失败不留残片、不落目标。
        let dir = temp_root2.join(REMOTE_IMAGE_DIR);
        if dir.is_dir() {
            let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
            assert!(leftovers.is_empty(), "failed download leaves no temp files");
        }
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&temp_root2);
    }

    #[test]
    fn non_2xx_returns_status_and_follows_redirect() {
        let root = temp_root("status");
        let response =
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec();
        let url = serve(vec![response]);
        let allow: &dyn Fn(&str) -> Result<(), RemoteImageError> = &|_| Ok(());
        assert!(matches!(
            fetch_with_limit(&url, &root, None, REMOTE_IMAGE_MAX_BYTES, allow),
            Err(RemoteImageError::Status(404))
        ));

        // 重定向：302 → 目标 200（两个连接）。
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");
        let redirect = format!(
            "HTTP/1.1 302 Found\r\nLocation: {base}/target\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .into_bytes();
        let target = ok_response(b"redirected");
        let server_addr = base.clone();
        let listener_thread = thread::spawn(move || {
            let responses = [redirect, target];
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(&response);
            }
        });
        let start_url = format!("{server_addr}/start");
        // 逐跳校验行为（审计 16·10）：记录型 fake validate 断言每一跳（含重定向
        // 后的绝对地址）都过校验；本机地址的真拒绝路径由 validate_public_url
        // 的单元测试直接覆盖。
        let visited = std::sync::Mutex::new(Vec::new());
        let allow = |url: &str| {
            visited.lock().unwrap().push(url.to_owned());
            Ok(())
        };
        let path =
            fetch_with_limit(&start_url, &root, None, REMOTE_IMAGE_MAX_BYTES, &allow).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"redirected");
        let visited = visited.into_inner().unwrap();
        assert_eq!(visited.len(), 2, "every hop is validated: {visited:?}");
        assert!(
            visited[1].ends_with("/target"),
            "the redirect target is re-validated: {:?}",
            visited[1]
        );
        let _ = listener_thread.join();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prune_removes_temp_expired_and_lru_over_budget() {
        let root = temp_root("prune");
        let dir = root.join(REMOTE_IMAGE_DIR);
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        let write = |name: &str, len: usize, age_secs: u64| {
            let path = dir.join(name);
            std::fs::write(&path, vec![0u8; len]).unwrap();
            let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            file.set_modified(now - Duration::from_secs(age_secs))
                .unwrap();
            path
        };
        let expired = write("expired.img", 8, 40 * 24 * 3600);
        let oldest = write("oldest.img", 6, 10);
        let newer = write("newer.img", 6, 5);
        let newest = write("newest.img", 6, 1);
        let residue = write("x.img.tmp-1-2", 7, 20 * 60);
        let fresh_temp = write("y.img.tmp-1-3", 7, 0);

        // 30 天清理 + LRU 上限 12 字节：expired 与残片先没，只剩 newest(6)+newer(6)=12；
        // oldest 超预算被淘汰。
        prune_remote_image_cache_at(&root, now, REMOTE_IMAGE_MAX_AGE, 12);
        assert!(!expired.exists());
        assert!(!residue.exists());
        assert!(
            fresh_temp.exists(),
            "fresh in-flight temp must survive prune"
        );
        assert!(!oldest.exists(), "oldest evicted first by mtime");
        assert!(newer.exists() && newest.exists());
        let total: u64 = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("img"))
            .map(|entry| entry.metadata().unwrap().len())
            .sum();
        assert!(total <= 12);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn local_and_private_addresses_are_not_public() {
        for blocked in [
            "127.0.0.1:80",
            "[::1]:80",
            "10.0.0.1:80",
            "192.168.1.1:80",
            "169.254.169.254:80",
            "100.64.0.1:80",
            "0.0.0.0:80",
        ]
        .into_iter()
        .map(|addr| addr.parse::<std::net::SocketAddr>().unwrap().ip())
        {
            assert!(!is_public_ip(blocked), "{blocked} must be blocked");
        }
        assert!(is_public_ip("93.184.216.34".parse().unwrap()));
        assert_eq!(
            url_host("HTTPS://EXAMPLE.COM/a.png"),
            Some(("EXAMPLE.COM".to_owned(), 443)),
            "scheme match is case-insensitive"
        );
        assert_eq!(
            url_host("https://example.com:8443/a.png"),
            Some(("example.com".to_owned(), 8443))
        );
        assert_eq!(
            url_host("http://[2001:db8::1]:8080/x"),
            Some(("2001:db8::1".to_owned(), 8080))
        );
        assert_eq!(
            resolve_url("https://a.example/dir/img.png", "next.png").as_deref(),
            Some("https://a.example/dir/next.png")
        );
        assert_eq!(
            resolve_url("https://a.example/dir/img.png", "/x.png").as_deref(),
            Some("https://a.example/x.png")
        );
        assert_eq!(
            resolve_url("https://a.example/dir/img.png?old=1#top", "?token=2").as_deref(),
            Some("https://a.example/dir/img.png?token=2")
        );
        assert_eq!(
            resolve_url("https://a.example/dir/img.png?old=1#top", "#bottom").as_deref(),
            Some("https://a.example/dir/img.png?old=1")
        );
    }

    /// 审计 16·10：SSRF 校验拒绝路径的直接单测——此前 `cfg!(test)` 后门让整条
    /// 校验链零测试覆盖，重构破坏（如误删逐跳复检）不会有任何测试失败。
    #[test]
    fn validate_public_url_rejects_local_and_reserved_addresses() {
        for blocked in [
            "http://localhost:8080/x.png",
            "http://api.localhost/x.png",
            "http://127.0.0.1:9/x.png",
            "http://[::1]/x.png",
            "http://10.0.0.5/x.png",
            "http://192.168.1.1/x.png",
            "http://172.16.0.9/x.png",
            "http://169.254.169.254/latest/meta-data",
            "http://0.0.0.0/x.png",
            "http://100.64.1.1/x.png",
            "http://198.18.0.1/x.png",
            "http://192.0.0.9/x.png",
            "http://192.88.99.1/x.png",
            "http://240.0.0.1/x.png",
            "http://[::127.0.0.1]/x.png",
            "http://[::ffff:0:127.0.0.1]/x.png",
            "http://[64:ff9b::192.0.2.1]/x.png",
            "http://[2002:c000:201::]/x.png",
            "ftp://example.com/x.png",
        ] {
            assert!(
                validate_public_url(blocked).is_err(),
                "{blocked} must be rejected"
            );
        }
        // 合法公网 IP 直连不误拦（纯 IP 字面量，不依赖 DNS）。
        for public in [
            "http://1.1.1.1/x.png",
            "http://93.184.216.34:443/x.png",
            "http://[2606:4700:4700::1111]/x.png",
        ] {
            assert!(
                validate_public_url(public).is_ok(),
                "{public} must stay allowed"
            );
        }
        // 非 http(s) scheme / 无法解析的 URL 形态按无效处理。
        assert!(validate_public_url("notaurl").is_err());
    }

    #[test]
    fn encode_url_percent_encodes_non_ascii_space_and_unsafe_characters() {
        assert_eq!(
            encode_url("https://img.shields.io/badge/🇺🇸_English-Current-blue"),
            "https://img.shields.io/badge/%F0%9F%87%BA%F0%9F%87%B8_English-Current-blue"
        );
        assert_eq!(
            encode_url("https://example.com/a b.png?x=1&y=%E4%B8%AD"),
            "https://example.com/a%20b.png?x=1&y=%E4%B8%AD"
        );
        assert_eq!(
            encode_url("https://example.com/a|b<c>"),
            "https://example.com/a%7Cb%3Cc%3E"
        );
        // 纯 ASCII URL 原样保留。
        for url in [
            "https://img.shields.io/github/stars/NanmiCoder/cc-haha?style=social",
            "https://www.repostars.dev/api/embed?repo=NanmiCoder%2Fcc-haha&theme=ocean",
        ] {
            assert_eq!(encode_url(url), url);
        }
    }
