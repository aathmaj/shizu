use std::time::{SystemTime, UNIX_EPOCH};

use adblock_engine::AdblockEngine;

#[test]
fn blocks_known_trackers_and_allows_normal_requests() {
    let engine = AdblockEngine::with_default_rules();

    let ad = engine.should_block(
        "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
        "https://news.example/article",
        "script",
    );
    assert!(ad.blocked);

    let tracker = engine.should_block(
        "https://www.google-analytics.com/analytics.js",
        "https://news.example/article",
        "script",
    );
    assert!(tracker.blocked);

    let normal = engine.should_block(
        "https://news.example/assets/app.js",
        "https://news.example/article",
        "script",
    );
    assert!(!normal.blocked);
}

#[test]
fn per_site_allowlist_bypasses_and_restores_blocking() {
    let engine = AdblockEngine::with_default_rules();
    let ad_url = "https://ad.doubleclick.net/ddm/ad.js";
    let page_url = "https://Example.COM/post";

    assert!(engine.should_block(ad_url, page_url, "script").blocked);

    assert!(engine.toggle_allowlist("example.com"));
    assert!(engine.is_allowlisted("EXAMPLE.COM"));
    assert!(!engine.should_block(ad_url, page_url, "script").blocked);

    assert!(!engine.toggle_allowlist("example.com"));
    assert!(!engine.is_allowlisted("example.com"));
    assert!(engine.should_block(ad_url, page_url, "script").blocked);
}

#[test]
fn flatbuffers_disk_cache_round_trip_preserves_blocking() {
    let engine = AdblockEngine::with_default_rules();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let cache_path = std::env::temp_dir().join(format!("browser-adblock-test-{nonce}.fb"));

    engine.save_cache_to_path(&cache_path).unwrap();
    let reloaded = AdblockEngine::load_cache_from_path(&cache_path)
        .unwrap()
        .expect("cache deserialization should succeed");
    let _ = std::fs::remove_file(&cache_path);

    assert!(
        reloaded
            .should_block(
                "https://ads.example.com/banner.png",
                "https://site.org/",
                "image"
            )
            .blocked
    );
    assert!(
        !reloaded
            .should_block("https://site.org/logo.png", "https://site.org/", "image")
            .blocked
    );
}

#[test]
fn cosmetic_resources_return_hidden_selectors_for_matching_site() {
    let engine = AdblockEngine::with_default_rules();

    let selectors = engine.hidden_css_selectors("https://example.com/home");
    assert!(selectors.contains(".ad-banner"));

    let res = engine.url_cosmetic_resources("https://example.com/home");
    assert!(res.hide_selectors.contains(".ad-banner"));

    // Allowlisting the site disables cosmetic hiding too.
    engine.set_allowlisted("example.com", true);
    assert!(engine
        .hidden_css_selectors("https://example.com/home")
        .is_empty());
}
