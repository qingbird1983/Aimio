use super::*;

fn svg_url(width: u32, height: u32) -> String {
    format!(
        "data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%22{width}%22%20height%3D%22{height}%22%3E%3Crect%20width%3D%22{width}%22%20height%3D%22{height}%22%20fill%3D%22red%22%2F%3E%3C%2Fsvg%3E"
    )
}

fn stored_of(content: Option<Rc<ImageContent>>) -> f32 {
    content.expect("content").stored_width()
}

fn request<'a>(url: &'a str, max_px: u32) -> ImageRequest<'a> {
    ImageRequest {
        url,
        max_px,
        base_path: None,
    }
}

#[test]
fn trim_below_reclaims_least_recently_used_remote_first() {
    let content = || {
        Rc::new(ImageContent::Bitmap(
            crate::media::image::RasterImage::from_rgba(
                10,
                1,
                std::sync::Arc::<[u8]>::from(vec![255u8; 40]),
            )
            .expect("raster"),
        ))
    };
    let mut cache = ImageCache::default();
    for url in ["a", "b", "c"] {
        cache.remote.insert(url.to_owned(), content());
        cache.touch_remote(url);
    }
    // 最近又访问了 a（当前页）；回收 40 字节时最久未用的 b 先出。
    cache.touch_remote("a");
    cache.trim_below(80);
    assert!(cache.remote.contains_key("a"), "recent page image kept");
    assert!(cache.remote.contains_key("c"));
    assert!(!cache.remote.contains_key("b"), "farthest image reclaimed");
}

#[test]
fn clear_remote_resets_the_remote_session_state() {
    // 审计 35·7:切文档 clear_remote 只清注入表时,Failed 终态跨文档滞留,
    // 同 URL 本会话永不再重试。状态机一并清后新文档重新走完整加载流程。
    let mut cache = ImageCache::default();
    cache
        .remote_service
        .mark_failed("https://example.com/a.png");
    assert!(cache.remote_service.is_failed("https://example.com/a.png"));
    cache.clear_remote();
    assert!(
        !cache.remote_service.contains("https://example.com/a.png"),
        "session state (incl. Failed) resets so the url can be retried"
    );
}

#[test]
fn deferred_local_decode_waits_for_background_outcome() {
    let mut cache = ImageCache::default();
    cache.set_deferred(true);
    let codec = crate::media::image::decode::tests::NoCodec;
    let url = svg_url(40, 20);
    assert!(
        cache.load_image(&request(&url, 40), &codec).is_none(),
        "deferred mode never decodes on the calling frame"
    );
    assert!(!cache.local_settled(&url, 40));
    let outcome = decode_local_outcome(&url, 40, None, &codec);
    assert!(cache.insert_local_outcome(&url, 40, outcome));
    assert!(cache.local_settled(&url, 40));
    let content = cache
        .load_image(&request(&url, 40), &codec)
        .expect("background outcome is served from cache");
    assert_eq!(stored_of(Some(content)), 40.0);
}

/// 审计 33·3：上一代复用判定必须比较**存储位图宽**。逻辑宽 200 的 SVG 先按
/// 50px 解码，拉宽到 150px 请求时不得复用 50px 旧位图（逻辑宽恒 ≥ 请求宽，
/// 旧判定 `content.size()` 会永远误判「已满足」）。
#[test]
fn width_reset_redecodes_when_previous_bitmap_is_smaller_than_new_request() {
    let mut cache = ImageCache::default();
    // 全局 SVG 光栅缓存按内容哈希共享：本用例要验证第一解码宽度，
    // 加唯一注释避开其它测试用同字节 SVG 预热的更大位图。
    let url = svg_url(200, 100).replace("%3C%2Fsvg%3E", "%3C!--width-reset--%3E%3C%2Fsvg%3E");
    let codec = crate::media::image::decode::tests::NoCodec;

    let first = cache.load_image(&request(&url, 50), &codec);
    assert_eq!(stored_of(first), 50.0, "decodes at the requested width");
    cache.reset_for_width();
    assert_eq!(cache.previous_len(), 1, "first decode moved to previous");

    let second = cache.load_image(&request(&url, 150), &codec);
    assert_eq!(
        stored_of(second),
        150.0,
        "smaller previous bitmap must not satisfy a wider request"
    );

    // 反向（拉窄）：大位图满足小请求，直接复用不重解码。
    cache.reset_for_width();
    let third = cache.load_image(&request(&url, 100), &codec);
    assert_eq!(
        stored_of(third),
        150.0,
        "wider bitmap is reused for a narrower request"
    );
}

/// 审计 33·4：解码失败的错误进负缓存，`image_error` 不再重复读盘解码。
#[test]
fn image_error_is_served_from_the_negative_cache() {
    let mut cache = ImageCache::default();
    let codec = crate::media::image::decode::tests::NoCodec;
    let url = "data:image/png;base64,notValidBase64!";

    assert!(
        cache.load_image(&request(url, 16), &codec).is_none(),
        "broken data url fails to load"
    );
    let first = cache.image_error(&request(url, 16), &codec);
    assert!(first.is_some(), "failure reason is reported");
    // 文件不存在/内容变化都无法再影响已负缓存的错误：这里换一个必然成功
    // 解码的同键场景不可构造（键含 max_px），改为直接验证负缓存命中路径
    // ——errors 里有条目时即使 codec 全部失败也返回同一错误。
    let second = cache.image_error(&request(url, 16), &codec);
    let text = |error: Option<ImageError>| match error {
        Some(ImageError::Decode(text)) | Some(ImageError::SvgUnsupported(text)) => text,
        None => String::new(),
    };
    assert_eq!(
        text(first),
        text(second),
        "same cached failure reason on repeat"
    );
}

/// 审计 33·2：注入条目按存储位图宽判可用；升级覆盖返回 true；清空后回到
/// 未就绪（让调用方登记 media_request 走下载/升级链路）。
#[test]
fn injected_remote_images_cover_upgrades_and_clear() {
    let mut cache = ImageCache::default();
    let codec = crate::media::image::decode::tests::NoCodec;
    let url = "https://example.com/pic.svg";

    let small = Rc::new(
        decode::decode_data_url_scaled(&svg_url(200, 100), Some(ScaleTo::Width(50)), &codec)
            .unwrap(),
    );
    let large = Rc::new(
        decode::decode_data_url_scaled(&svg_url(200, 100), Some(ScaleTo::Width(150)), &codec)
            .unwrap(),
    );

    assert!(cache.set_remote_image(url.to_owned(), small.clone()));
    assert!(
        cache.load_image(&request(url, 30), &codec).is_some(),
        "small request is covered by the injected bitmap"
    );
    assert!(
        cache.load_image(&request(url, 150), &codec).is_none(),
        "wider request is not covered: upgrade path must be triggered"
    );
    assert!(
        !cache.set_remote_image(url.to_owned(), small),
        "same-size re-injection is not an upgrade"
    );
    assert!(
        cache.set_remote_image(url.to_owned(), large.clone()),
        "larger injection counts as an upgrade"
    );
    assert!(
        cache.load_image(&request(url, 150), &codec).is_some(),
        "upgraded injection satisfies the wider request"
    );

    cache.clear_remote();
    assert!(
        cache.load_image(&request(url, 30), &codec).is_none(),
        "cleared injections fall back to the session (empty) service"
    );
}

#[test]
fn uppercase_schemes_follow_origin_classification() {
    // 审计 45 附录：大写 HTTPS/DATA 与协议相对 `//` 必须与 classify_origin 同口径，
    // 不能再掉进本地分支缓存 None。
    let codec = crate::media::image::decode::tests::NoCodec;
    let mut cache = ImageCache::default();
    let content = Rc::new(ImageContent::Bitmap(
        crate::media::image::RasterImage::from_rgba(
            10,
            1,
            std::sync::Arc::<[u8]>::from(vec![255u8; 40]),
        )
        .unwrap(),
    ));
    assert!(cache.set_remote_image("HTTPS://example.com/a.png".to_owned(), content));
    assert!(
        cache
            .load_image(&request("HTTPS://example.com/a.png", 100), &codec)
            .is_some(),
        "uppercase HTTPS hits remote injection"
    );

    let data = svg_url(20, 10).replacen("data:", "DATA:", 1);
    assert!(
        cache.load_image(&request(&data, 20), &codec).is_some(),
        "uppercase DATA: decodes as data url"
    );

    assert!(
        cache
            .load_image(&request("//cdn.example/a.png", 100), &codec)
            .is_none(),
        "protocol-relative url is remote, not local"
    );
    assert!(!cache.local_settled("//cdn.example/a.png", 100));
    assert!(!cache.local_settled("HTTPS://example.com/a.png", 100));
    assert!(
        crate::typeset::image::resolve_image(std::path::Path::new("/base"), "HTTPS://x/a.png")
            .is_none()
    );
    assert!(
        crate::typeset::image::resolve_image(
            std::path::Path::new("/base"),
            "DATA:image/png;base64,AA"
        )
        .is_none()
    );
}

#[test]
fn gif_stored_width_tracks_scaled_frame_not_logical_canvas() {
    // 审计 45·20：2000×1000 GIF 按 400px 解码后帧宽 400，covers(1200) 必须为 false
    // 才能触发变宽升级（此前 stored_width 返回逻辑画布 2000 恒真）。
    let frame = crate::media::image::RasterImage::from_parts(
        std::sync::Arc::<[u8]>::from(vec![0u8; 400 * 200 * 4]),
        400,
        200,
        2000,
        1000,
    )
    .expect("frame");
    let gif = ImageContent::Gif(Rc::new(crate::media::image::GifAnimation {
        width: 2000,
        height: 1000,
        frames: vec![crate::media::image::GifFrame {
            pixels: frame,
            delay_ms: 100,
        }],
        total_bytes: 400 * 200 * 4,
    }));
    assert_eq!(gif.stored_width(), 400.0);
    assert_eq!(gif.size(), (2000.0, 1000.0));
    assert!(!gif.covers(1200), "scaled 400px frames cannot cover 1200px");
    assert!(gif.covers(400));

    // 远程注入对比按存储宽升级：400px → 1200px 算升级。
    let mut cache = ImageCache::default();
    assert!(cache.set_remote_image("https://example.com/a.gif".to_owned(), Rc::new(gif)));
    let larger = ImageContent::Gif(Rc::new(crate::media::image::GifAnimation {
        width: 2000,
        height: 1000,
        frames: vec![crate::media::image::GifFrame {
            pixels: crate::media::image::RasterImage::from_parts(
                std::sync::Arc::<[u8]>::from(vec![0u8; 1200 * 600 * 4]),
                1200,
                600,
                2000,
                1000,
            )
            .expect("frame"),
            delay_ms: 100,
        }],
        total_bytes: 1200 * 600 * 4,
    }));
    assert!(
        cache.set_remote_image("https://example.com/a.gif".to_owned(), Rc::new(larger)),
        "larger GIF frame counts as upgrade"
    );
}
