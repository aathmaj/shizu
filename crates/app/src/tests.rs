//! Fast offline unit & smoke test harness for `crates/app` (no display or network required).

use adblock_engine::AdblockEngine;
use core::BrowserState;

use crate::autocomplete::{
    build_local_suggestions, parse_opensearch_suggestions, SuggestionKind,
};
use crate::config::{
    load_settings_from, save_settings_to, SearchEngine, StartupBehavior, TabLayout, ThemeMode,
    UiConfig,
};
use crate::favicons::{sanitize_host, FaviconCache};
use crate::storage::{Bookmark, HistoryEntry};
use crate::{clean_initial_state, normalize_or_search_url};

#[test]
fn settings_json_round_trip_and_corrupt_fallback() {
    let tmp = std::env::temp_dir().join(format!("browser_test_settings_{}.json", std::process::id()));
    let _ = std::fs::remove_file(&tmp);

    // Missing file -> defaults
    let def = load_settings_from(&tmp);
    assert_eq!(def, UiConfig::default());

    // Round-trip modified settings
    let mut cfg = UiConfig::default();
    cfg.tab_layout = TabLayout::HorizontalTopBar;
    cfg.theme = ThemeMode::Dark;
    cfg.show_bookmarks_bar = true;
    cfg.startup_behavior = StartupBehavior::SpecificUrl;
    cfg.startup_url = "https://example.com".to_owned();
    cfg.search_engine = SearchEngine::BraveSearch;
    cfg.experimental_webgpu = false;
    cfg.set_zoom_for_host("github.com", 125);
    save_settings_to(&tmp, &cfg);

    let loaded = load_settings_from(&tmp);
    assert_eq!(loaded, cfg);
    assert_eq!(loaded.zoom_for_host("github.com"), 125);
    assert_eq!(loaded.zoom_for_host("other.org"), 100);

    // Corrupt JSON -> defaults without panic
    std::fs::write(&tmp, "{not valid json!!!").unwrap();
    assert_eq!(load_settings_from(&tmp), UiConfig::default());

    // Partial JSON migration -> missing fields use defaults
    std::fs::write(&tmp, r#"{"tab_layout": "HorizontalTopBar"}"#).unwrap();
    let migrated = load_settings_from(&tmp);
    assert_eq!(migrated.tab_layout, TabLayout::HorizontalTopBar);
    assert_eq!(migrated.lru_max_live_tabs, 6);

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn omnibox_url_normalization_local_ranking_and_ddg_parsing() {
    assert_eq!(
        normalize_or_search_url("github.com", SearchEngine::DuckDuckGo),
        "https://github.com"
    );
    assert_eq!(
        normalize_or_search_url("localhost:8080", SearchEngine::DuckDuckGo),
        "http://localhost:8080"
    );
    assert_eq!(
        normalize_or_search_url("rust browser", SearchEngine::BraveSearch),
        "https://search.brave.com/search?q=rust+browser"
    );

    let mut state = BrowserState::new("Personal");
    let ws = state.active_workspace_id();
    state.open_tab(ws, "Rust Lang", "https://www.rust-lang.org", true);

    let bookmarks = vec![Bookmark {
        title: "Rust Docs".to_owned(),
        url: "https://doc.rust-lang.org".to_owned(),
        pinned_to_bar: true,
    }];
    let history = vec![HistoryEntry {
        title: "Crates.io".to_owned(),
        url: "https://crates.io".to_owned(),
    }];

    let local = build_local_suggestions("rust", &state, &bookmarks, &history);
    assert!(local.iter().any(|s| s.kind == SuggestionKind::Bookmark));
    assert!(local.iter().any(|s| matches!(s.kind, SuggestionKind::OpenTab(_))));

    let internal = build_local_suggestions("settings", &state, &bookmarks, &history);
    assert!(internal.iter().any(|s| s.url == "browser://settings"));

    let ddg_json = r#"["rust", ["rust lang", "rustup", "rust cargo"]]"#;
    assert_eq!(
        parse_opensearch_suggestions(ddg_json),
        vec!["rust lang", "rustup", "rust cargo"]
    );
    assert!(parse_opensearch_suggestions("bad json").is_empty());
}

#[test]
fn bookmarks_and_favicon_key_sanitization() {
    let bm_json = r#"[{"title":"Example","url":"https://example.com"}]"#;
    let parsed: Vec<Bookmark> = serde_json::from_str(bm_json).unwrap();
    assert_eq!(parsed.len(), 1);
    assert!(parsed[0].pinned_to_bar);

    assert_eq!(sanitize_host("en.wikipedia.org"), "en.wikipedia.org");
    assert_eq!(sanitize_host("bad/host:8080"), "bad_host_8080");
}

#[test]
fn layout_zoom_and_headless_smoke_initialization() {
    let mut cfg = UiConfig::default();
    assert_eq!(cfg.tab_layout, TabLayout::TopbarWithVerticalTabs);
    cfg.tab_layout = TabLayout::HorizontalTopBar;
    assert_eq!(cfg.tab_layout.label(), "Horizontal top bar");

    assert!((UiConfig::percent_to_cef_zoom(100) - 0.0).abs() < 1e-6);
    assert!(UiConfig::percent_to_cef_zoom(120) > 0.9);

    let state = clean_initial_state();
    assert!(state.active_tab_id().is_some());
    assert_eq!(state.tabs().count(), 1);
    assert!(state.essentials().is_empty());

    let adblock = AdblockEngine::with_default_rules();
    assert!(adblock.is_enabled());
}

#[test]
fn permission_persistence_per_origin_round_trip() {
    let dir = std::env::temp_dir().join("browser_perm_test");
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("settings.json");

    let mut cfg = UiConfig::default();
    cfg.set_site_permission(
        "https://meet.example.com",
        "camera",
        crate::config::PermissionDecision::Allow,
    );
    cfg.set_site_permission(
        "https://ads.example.com",
        "notifications",
        crate::config::PermissionDecision::Block,
    );
    crate::config::save_settings_to(&path, &cfg);

    let loaded = crate::config::load_settings_from(&path);
    assert_eq!(
        loaded.get_site_permission("https://meet.example.com", "camera"),
        Some(crate::config::PermissionDecision::Allow)
    );
    assert_eq!(
        loaded.get_site_permission("https://ads.example.com", "notifications"),
        Some(crate::config::PermissionDecision::Block)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn download_collision_path_naming() {
    let dir = std::env::temp_dir().join("browser_dl_collision_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let first = crate::storage::unique_download_path(&dir, "archive.tar.gz");
    assert_eq!(first.file_name().unwrap(), "archive.tar.gz");
    std::fs::write(&first, b"1").unwrap();

    let second = crate::storage::unique_download_path(&dir, "archive.tar.gz");
    assert_eq!(second.file_name().unwrap(), "archive.tar (1).gz");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bookmark_favicon_host_isolation() {
    assert!(FaviconCache::is_valid_favicon_url(
        "github.com",
        "https://github.githubassets.com/favicons/favicon.svg"
    ) == false);
    assert!(FaviconCache::is_valid_favicon_url(
        "github.com",
        "https://github.com/favicon.ico"
    ));
    assert!(FaviconCache::is_valid_favicon_url(
        "youtube.com",
        "https://www.youtube.com/s/desktop/favicon.ico"
    ));
    assert!(!FaviconCache::is_valid_favicon_url(
        "github.com",
        "https://duckduckgo.com/favicon.ico"
    ));
    assert!(!FaviconCache::is_valid_favicon_url(
        "youtube.com",
        "https://duckduckgo.com/favicon.ico"
    ));
    assert_ne!(sanitize_host("github.com"), sanitize_host("duckduckgo.com"));
    assert_ne!(sanitize_host("youtube.com"), sanitize_host("duckduckgo.com"));
}
