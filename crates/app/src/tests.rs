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
        timestamp_unix: 0,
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
    assert_eq!(cfg.tab_layout.label(), "Top bar + horizontal tabs");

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

#[test]
fn fx_theme_css_color_and_manifest_parsing() {
    use crate::fx_theme::{parse_css_color, FxTheme};
    assert_eq!(parse_css_color("rgb(26, 21, 37)"), Some([26, 21, 37, 255]));
    assert_eq!(parse_css_color("rgba(22, 8, 33, 0.5)"), Some([22, 8, 33, 128]));
    assert_eq!(parse_css_color("#1a1525"), Some([0x1a, 0x15, 0x25, 255]));
    assert_eq!(parse_css_color("#fff"), Some([255, 255, 255, 255]));

    let sample = r#"{
        "name": "test",
        "theme": {
            "colors": {
                "frame": "rgb(22, 8, 33)",
                "toolbar": "rgb(26, 21, 37)",
                "toolbar_field": "rgb(49, 41, 64)"
            }
        }
    }"#;
    let theme = FxTheme::parse_manifest_json(sample).unwrap();
    assert_eq!(theme.name, "test");
    assert!(theme.is_dark());
    assert_eq!(theme.frame, Some([22, 8, 33, 255]));
    assert_eq!(theme.toolbar_field, Some([49, 41, 64, 255]));
}

#[test]
fn url_display_and_internal_tab_icons() {
    use crate::ui::icons::IconKind;
    use crate::ui::sidebar::internal_tab_icon;
    use crate::ui::url_bar::format_display_url;

    assert_eq!(format_display_url("https://www.google.com/webhp?hl=en"), "www.google.com");
    assert_eq!(format_display_url("https://github.com/org/repo"), "github.com");
    assert_eq!(format_display_url("browser://settings"), "browser://settings");

    assert_eq!(internal_tab_icon(""), IconKind::Plus);
    assert_eq!(internal_tab_icon("browser://settings"), IconKind::Gear);
    assert_eq!(internal_tab_icon("browser://bookmarks"), IconKind::Star);
    assert_eq!(internal_tab_icon("browser://history"), IconKind::Clock);
    assert_eq!(internal_tab_icon("browser://downloads"), IconKind::Download);
}

#[test]
fn webstore_id_and_crx_zip_offset_parsing() {
    use crate::config::{extract_webstore_extension_id, parse_crx_zip_offset};

    let sample_id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
    assert_eq!(
        extract_webstore_extension_id(sample_id).as_deref(),
        Some(sample_id)
    );
    assert_eq!(
        extract_webstore_extension_id(&format!(
            "https://chromewebstore.google.com/detail/ublock-origin-lite/{sample_id}?hl=en"
        ))
        .as_deref(),
        Some(sample_id)
    );
    assert_eq!(
        extract_webstore_extension_id(&format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&x=id%3D{sample_id}%26uc"
        ))
        .as_deref(),
        Some(sample_id)
    );
    assert!(extract_webstore_extension_id("https://example.com/not-an-ext").is_none());

    // Synthetic CRX3 header: "Cr24" + version 3 + header_len 4 + 4 bytes + "PK\x03\x04"
    let mut crx3 = Vec::new();
    crx3.extend_from_slice(b"Cr24");
    crx3.extend_from_slice(&3u32.to_le_bytes());
    crx3.extend_from_slice(&4u32.to_le_bytes());
    crx3.extend_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd]);
    crx3.extend_from_slice(b"PK\x03\x04rest");
    assert_eq!(parse_crx_zip_offset(&crx3), Ok(16));

    // Synthetic CRX2 header: "Cr24" + version 2 + pub_len 2 + sig_len 3 + 5 bytes + "PK\x03\x04"
    let mut crx2 = Vec::new();
    crx2.extend_from_slice(b"Cr24");
    crx2.extend_from_slice(&2u32.to_le_bytes());
    crx2.extend_from_slice(&2u32.to_le_bytes());
    crx2.extend_from_slice(&3u32.to_le_bytes());
    crx2.extend_from_slice(&[1, 2, 3, 4, 5]);
    crx2.extend_from_slice(b"PK\x03\x04rest");
    assert_eq!(parse_crx_zip_offset(&crx2), Ok(21));

    assert!(parse_crx_zip_offset(b"NOT_A_CRX_FILE_AT_ALL").is_err());
}

#[test]
fn base64_and_download_percent_math() {
    use crate::storage::{DownloadEntry, DownloadState};
    assert_eq!(crate::encode_base64(b"hello"), "aGVsbG8=");
    assert_eq!(crate::encode_base64(b"ab"), "YWI=");
    assert_eq!(crate::encode_base64(b""), "");

    let dl = DownloadEntry {
        id: 1,
        filename: "file.iso".to_owned(),
        url: "https://example.com/file.iso".to_owned(),
        path: std::path::PathBuf::from("/tmp/file.iso"),
        received_bytes: 50,
        total_bytes: 200,
        speed_bps: 1024,
        is_paused: false,
        state: DownloadState::InProgress,
        timestamp_unix: 0,
    };
    assert!((dl.percent() - 25.0).abs() < 0.01);

    let unknown = DownloadEntry {
        total_bytes: 0,
        ..dl
    };
    assert_eq!(unknown.percent(), 0.0);
}

#[test]
fn window_controls_styles_positions_and_persistence() {
    use crate::config::{UiConfig, WindowControlsPosition, WindowControlsStyle};

    let styles = [
        WindowControlsStyle::Standard,
        WindowControlsStyle::TrafficLights,
        WindowControlsStyle::CloseOnly,
        WindowControlsStyle::None,
    ];
    let positions = [WindowControlsPosition::Left, WindowControlsPosition::Right];

    assert_eq!(WindowControlsStyle::None.reserved_width(), 0.0);
    assert!(WindowControlsStyle::CloseOnly.reserved_width() > 0.0);
    assert!(WindowControlsStyle::TrafficLights.reserved_width() > WindowControlsStyle::CloseOnly.reserved_width());
    assert!(WindowControlsStyle::Standard.reserved_width() >= WindowControlsStyle::TrafficLights.reserved_width());

    for &pos in &positions {
        for &style in &styles {
            let mut cfg = UiConfig::default();
            cfg.window_controls_position = pos;
            cfg.window_controls_style = style;
            let json = serde_json::to_string(&cfg).expect("serialize UiConfig");
            let back: UiConfig = serde_json::from_str(&json).expect("deserialize UiConfig");
            assert_eq!(back.window_controls_position, pos);
            assert_eq!(back.window_controls_style, style);
            assert!(!pos.label().is_empty());
            assert!(!style.label().is_empty());
        }
    }
}
