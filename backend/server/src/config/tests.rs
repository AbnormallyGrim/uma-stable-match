use super::*;
use std::collections::HashMap;
use std::time::Duration;

fn lookup(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let vars: HashMap<String, String> = vars
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |name| vars.get(name).cloned()
}

#[test]
fn defaults() {
    let config = Config::from_lookup(lookup(&[])).unwrap();
    assert_eq!(config.bind_addr, "127.0.0.1:8080".parse().unwrap());
    assert_eq!(config.scan, ScanConfig::default());
    assert_eq!(config.scan_interval, None);
    assert_eq!(config.detail_cache, None);
    assert_eq!(config.detail_cache_mb, DEFAULT_DETAIL_CACHE_MB);
    assert_eq!(config.matching, MatchSettings::default());
    assert_eq!(config.trainer_cache, Duration::from_secs(10 * 60));
    assert_eq!(config.rate_limit_per_minute, 30);
    assert_eq!(config.trainer_lookups_per_minute, 10);
    assert_eq!(config.discord_requests_per_minute, 30);
    assert_eq!(config.discord_sign_ins_per_hour, 10);
    assert!(!config.trust_forwarded_for);
    assert!(!config.features.japanese);
    assert_eq!(config.features.web_analytics, None);
    assert!(config.excluded_trainers.is_empty());
}

#[test]
fn reads_all_settings() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", " test-key "),
        ("UMAMOE_BASE_URL", "http://localhost:9000"),
        ("HOST", "0.0.0.0"),
        ("PORT", "9090"),
        ("TRAINER_CACHE_MINUTES", "15"),
    ]))
    .unwrap();
    assert_eq!(config.bind_addr, "0.0.0.0:9090".parse().unwrap());
    assert_eq!(config.trainer_cache, Duration::from_secs(15 * 60));
}

#[test]
fn reads_umamoe_settings() {
    let config = UmaMoeConfig::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", " test-key "),
        ("UMAMOE_BASE_URL", "http://localhost:9000"),
    ]))
    .unwrap();
    assert_eq!(config.api_key, ApiKey::new("test-key"));
    assert_eq!(config.base_url.as_deref(), Some("http://localhost:9000"));
    assert_eq!(config.client_config().base_url, "http://localhost:9000");

    let config = UmaMoeConfig::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("UMAMOE_BASE_URL", ""),
    ]))
    .unwrap();
    assert_eq!(config.base_url, None);
}

#[test]
fn missing_or_blank_key_fails() {
    assert_eq!(
        UmaMoeConfig::from_lookup(lookup(&[])).unwrap_err(),
        ConfigError::MissingApiKey
    );
    assert_eq!(
        UmaMoeConfig::from_lookup(lookup(&[("UMAMOE_API_KEY", "  ")])).unwrap_err(),
        ConfigError::MissingApiKey
    );
}

#[test]
fn server_settings_need_no_api_key() {
    assert!(Config::from_lookup(lookup(&[])).is_ok());
}

#[test]
fn ipv6_host() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("HOST", "::"),
        ("PORT", "8080"),
    ]))
    .unwrap();
    assert_eq!(config.bind_addr, "[::]:8080".parse().unwrap());
}

#[test]
fn invalid_host_fails() {
    for value in ["localhost", "not-an-address", "127.0.0.1:8080"] {
        let error = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key"), ("HOST", value)]))
            .unwrap_err();
        assert_eq!(error, ConfigError::InvalidHost(value.into()));
    }
}

#[test]
fn invalid_port_fails() {
    for value in ["0", "65536", "-1", "http"] {
        let error = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key"), ("PORT", value)]))
            .unwrap_err();
        assert_eq!(error, ConfigError::InvalidPort(value.into()));
    }
}

#[test]
fn invalid_trainer_cache_fails() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("TRAINER_CACHE_MINUTES", "0"),
    ]))
    .unwrap_err();
    assert!(matches!(
        error,
        ConfigError::InvalidNumber {
            name: "TRAINER_CACHE_MINUTES",
            ..
        }
    ));
}

#[test]
fn blank_optional_settings_use_defaults() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("UMAMOE_BASE_URL", ""),
        ("HOST", " "),
        ("PORT", ""),
    ]))
    .unwrap();
    assert_eq!(
        config.bind_addr,
        SocketAddr::new(DEFAULT_HOST, DEFAULT_PORT)
    );
}

#[test]
fn debug_and_errors_hide_the_key() {
    let config = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert!(!format!("{config:?}").contains("test-key"));

    let error = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key"), ("PORT", "bad")]))
        .unwrap_err();
    assert!(!error.to_string().contains("test-key"));
}

#[test]
fn reads_scan_settings() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SCAN_RANK_FROM", "10"),
        ("SCAN_RANK_TO", "500"),
        ("SCAN_MAX_DETAILS", "25"),
    ]))
    .unwrap();
    assert_eq!(config.scan.rank_from, 10);
    assert_eq!(config.scan.rank_to, 500);
    assert_eq!(config.scan.max_details, 25);
    assert_eq!(config.scan.page_size, ScanConfig::default().page_size);
}

#[test]
fn invalid_scan_numbers_fail() {
    for value in ["0", "-5", "abc", "1.5"] {
        let error = Config::from_lookup(lookup(&[
            ("UMAMOE_API_KEY", "test-key"),
            ("SCAN_MAX_DETAILS", value),
        ]))
        .unwrap_err();
        assert_eq!(
            error,
            ConfigError::InvalidNumber {
                name: "SCAN_MAX_DETAILS",
                value: value.into()
            }
        );
    }
}

#[test]
fn inverted_rank_window_fails() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SCAN_RANK_FROM", "600"),
        ("SCAN_RANK_TO", "500"),
    ]))
    .unwrap_err();
    assert_eq!(error, ConfigError::InvalidRankWindow { from: 600, to: 500 });
}

#[test]
fn reads_scan_interval() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SCAN_INTERVAL_MINUTES", "15"),
    ]))
    .unwrap();
    assert_eq!(config.scan_interval, Some(Duration::from_secs(15 * 60)));

    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SCAN_INTERVAL_MINUTES", "0"),
    ]))
    .unwrap_err();
    assert!(matches!(
        error,
        ConfigError::InvalidNumber {
            name: "SCAN_INTERVAL_MINUTES",
            ..
        }
    ));
}

#[test]
fn reads_rate_limit_settings() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("RATE_LIMIT_PER_MINUTE", "60"),
        ("TRAINER_LOOKUPS_PER_MINUTE", "5"),
        ("DISCORD_REQUESTS_PER_MINUTE", "20"),
        ("DISCORD_SIGN_INS_PER_HOUR", "4"),
        ("TRUST_FORWARDED_FOR", "true"),
    ]))
    .unwrap();
    assert_eq!(config.rate_limit_per_minute, 60);
    assert_eq!(config.trainer_lookups_per_minute, 5);
    assert_eq!(config.discord_requests_per_minute, 20);
    assert_eq!(config.discord_sign_ins_per_hour, 4);
    assert!(config.trust_forwarded_for);
}

#[test]
fn invalid_rate_limit_settings_fail() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("RATE_LIMIT_PER_MINUTE", "0"),
    ]))
    .unwrap_err();
    assert!(matches!(
        error,
        ConfigError::InvalidNumber {
            name: "RATE_LIMIT_PER_MINUTE",
            ..
        }
    ));

    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("DISCORD_SIGN_INS_PER_HOUR", "0"),
    ]))
    .unwrap_err();
    assert!(matches!(
        error,
        ConfigError::InvalidNumber {
            name: "DISCORD_SIGN_INS_PER_HOUR",
            ..
        }
    ));

    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("TRUST_FORWARDED_FOR", "yes"),
    ]))
    .unwrap_err();
    assert_eq!(
        error,
        ConfigError::InvalidBool {
            name: "TRUST_FORWARDED_FOR",
            value: "yes".into()
        }
    );
}

#[test]
fn reads_a_valid_frontend_dir() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("index.html"), "<!doctype html>").unwrap();
    let path = dir.path().to_str().unwrap().to_owned();
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("FRONTEND_DIR", &path),
    ]))
    .unwrap();
    assert_eq!(config.frontend_dir.as_deref(), Some(dir.path()));
}

#[test]
fn frontend_dir_is_optional() {
    let config = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert_eq!(config.frontend_dir, None);
}

#[test]
fn rejects_a_frontend_dir_without_index_html() {
    let empty = tempfile::tempdir().unwrap();
    for value in [
        empty.path().to_str().unwrap().to_owned(),
        empty.path().join("missing").to_str().unwrap().to_owned(),
    ] {
        let error = Config::from_lookup(lookup(&[
            ("UMAMOE_API_KEY", "test-key"),
            ("FRONTEND_DIR", &value),
        ]))
        .unwrap_err();
        assert_eq!(error, ConfigError::InvalidFrontendDir(value));
    }
}

#[test]
fn reads_a_website() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("index.html"), "<!doctype html>").unwrap();
    let path = dir.path().to_str().unwrap().to_owned();
    let config = Config::from_lookup(lookup(&[
        ("SITE_HOST", " Example.TEST "),
        ("SITE_DIR", &path),
    ]))
    .unwrap();
    let website = config.website.unwrap();
    assert_eq!(website.host, "example.test");
    assert_eq!(website.dir, dir.path());

    let config = Config::from_lookup(lookup(&[])).unwrap();
    assert_eq!(config.website, None);
}

#[test]
fn website_needs_both_settings() {
    for vars in [[("SITE_HOST", "example.test")], [("SITE_DIR", "site")]] {
        let error = Config::from_lookup(lookup(&vars)).unwrap_err();
        assert_eq!(error, ConfigError::IncompleteWebsite);
    }
}

#[test]
fn rejects_a_site_host_that_isnt_a_host_name() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("index.html"), "<!doctype html>").unwrap();
    let path = dir.path().to_str().unwrap().to_owned();
    for host in [
        "https://example.test",
        "example.test:443",
        "example.test/",
        "example..test",
        ".example.test",
    ] {
        let error =
            Config::from_lookup(lookup(&[("SITE_HOST", host), ("SITE_DIR", &path)])).unwrap_err();
        assert_eq!(error, ConfigError::InvalidSiteHost(host.into()));
    }
}

#[test]
fn rejects_a_site_dir_without_index_html() {
    let empty = tempfile::tempdir().unwrap();
    let value = empty.path().to_str().unwrap().to_owned();
    let error = Config::from_lookup(lookup(&[
        ("SITE_HOST", "example.test"),
        ("SITE_DIR", &value),
    ]))
    .unwrap_err();
    assert_eq!(error, ConfigError::InvalidSiteDir(value));
}

#[test]
fn detail_cache_is_unset_by_default_whatever_the_scan_interval() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SCAN_INTERVAL_MINUTES", "45"),
    ]))
    .unwrap();
    assert_eq!(config.detail_cache, None);
}

#[test]
fn reads_detail_cache() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SCAN_INTERVAL_MINUTES", "45"),
        ("DETAIL_CACHE_MINUTES", "90"),
    ]))
    .unwrap();
    assert_eq!(config.detail_cache, Some(Duration::from_secs(90 * 60)));
}

#[test]
fn reads_detail_cache_size() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("DETAIL_CACHE_MB", "384"),
    ]))
    .unwrap();
    assert_eq!(config.detail_cache_mb, 384);
}

#[test]
fn invalid_detail_cache_size_fails() {
    for value in ["0", "-5", "abc"] {
        let error = Config::from_lookup(lookup(&[
            ("UMAMOE_API_KEY", "test-key"),
            ("DETAIL_CACHE_MB", value),
        ]))
        .unwrap_err();
        assert_eq!(
            error,
            ConfigError::InvalidNumber {
                name: "DETAIL_CACHE_MB",
                value: value.into()
            }
        );
    }
}

#[test]
fn invalid_detail_cache_fails() {
    for value in ["0", "-5", "abc"] {
        let error = Config::from_lookup(lookup(&[
            ("UMAMOE_API_KEY", "test-key"),
            ("DETAIL_CACHE_MINUTES", value),
        ]))
        .unwrap_err();
        assert_eq!(
            error,
            ConfigError::InvalidNumber {
                name: "DETAIL_CACHE_MINUTES",
                value: value.into()
            }
        );
    }
}

#[test]
fn reads_match_settings() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SHORTLIST_SIZE", "40"),
    ]))
    .unwrap();
    assert_eq!(config.matching.shortlist_size, 40);
}

#[test]
fn invalid_match_settings_fail() {
    for name in ["SHORTLIST_SIZE"] {
        for value in ["0", "-1", "lots"] {
            let error =
                Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key"), (name, value)]))
                    .unwrap_err();
            assert_eq!(
                error,
                ConfigError::InvalidNumber {
                    name,
                    value: value.into()
                }
            );
        }
    }
}

#[test]
fn redis_url_is_optional() {
    let config = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert_eq!(config.redis_url, None);
}

#[test]
fn reads_redis_url() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("REDIS_URL", "redis://127.0.0.1:6379"),
        ("REDIS_KEY_SECRET", "made-up-secret-made-up-secret-0001"),
    ]))
    .unwrap();
    assert_eq!(config.redis_url.unwrap().expose(), "redis://127.0.0.1:6379");
    assert!(config.redis_key_secret.is_some());
}

#[test]
fn invalid_redis_url_fails_without_echoing_it() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        (
            "REDIS_URL",
            "http://user:made-up-password@cache.example.com",
        ),
    ]))
    .unwrap_err();
    assert_eq!(error, ConfigError::InvalidRedisUrl);
    assert!(!error.to_string().contains("made-up-password"));
}

#[test]
fn config_debug_hides_the_redis_url() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        (
            "REDIS_URL",
            "redis://user:made-up-password@cache.example.com:6379",
        ),
        ("REDIS_KEY_SECRET", "made-up-secret-made-up-secret-0001"),
    ]))
    .unwrap();
    let debug = format!("{config:?}");
    assert!(!debug.contains("made-up-password"));
    assert!(!debug.contains("made-up-secret"));
}

#[test]
fn redis_needs_a_key_secret() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("REDIS_URL", "redis://127.0.0.1:6379"),
    ]))
    .unwrap_err();
    assert_eq!(error, ConfigError::MissingRedisKeySecret);
}

#[test]
fn short_key_secrets_fail_without_echoing_them() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("REDIS_URL", "redis://127.0.0.1:6379"),
        ("REDIS_KEY_SECRET", "too-short-made-up"),
    ]))
    .unwrap_err();
    assert_eq!(error, ConfigError::InvalidRedisKeySecret);
    assert!(!error.to_string().contains("too-short"));
}

#[test]
fn key_secret_is_read_without_redis() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("REDIS_KEY_SECRET", "made-up-secret-made-up-secret-0001"),
    ]))
    .unwrap();
    assert!(config.redis_url.is_none() && config.redis_key_secret.is_some());
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("REDIS_KEY_SECRET", "short"),
    ]))
    .unwrap_err();
    assert_eq!(error, ConfigError::InvalidRedisKeySecret);
}

#[test]
fn metrics_are_off_unless_an_address_is_set() {
    let config = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert_eq!(config.metrics_addr, None);

    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("METRICS_ADDR", "127.0.0.1:9464"),
    ]))
    .unwrap();
    assert_eq!(config.metrics_addr, Some("127.0.0.1:9464".parse().unwrap()));
}

#[test]
fn metrics_address_needs_an_ip_and_port() {
    for value in ["localhost:9464", "127.0.0.1", "127.0.0.1:0", "9464"] {
        let error = Config::from_lookup(lookup(&[
            ("UMAMOE_API_KEY", "test-key"),
            ("METRICS_ADDR", value),
        ]))
        .unwrap_err();
        assert_eq!(error, ConfigError::InvalidMetricsAddr(value.into()));
    }
}

#[test]
fn reads_the_lower_range() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SCAN_RANK_TO", "500"),
        ("SCAN_LOWER_RANK_TO", "2000"),
    ]))
    .unwrap();
    assert_eq!(config.scan.lower_to, Some(2000));
    assert_eq!(config.scan.last_rank(), 2000);

    let config = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert_eq!(config.scan.lower_to, None);
}

#[test]
fn a_lower_range_above_the_window_fails() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("SCAN_RANK_TO", "500"),
        ("SCAN_LOWER_RANK_TO", "500"),
    ]))
    .unwrap_err();
    assert_eq!(
        error,
        ConfigError::InvalidLowerRange {
            lower: 500,
            to: 500
        }
    );
}

#[test]
fn the_human_check_is_off_unless_both_keys_are_set() {
    let base = ("UMAMOE_API_KEY", "test-key");
    let config = Config::from_lookup(lookup(&[base])).unwrap();
    assert!(config.human.is_none());
    assert!(!config.human_check().is_enabled());

    let config = Config::from_lookup(lookup(&[
        base,
        ("TURNSTILE_SITE_KEY", "made-up-site-key"),
        ("TURNSTILE_SECRET_KEY", "made-up-secret"),
        ("TOKEN_SIGNING_KEY", &"k".repeat(32)),
    ]))
    .unwrap();
    assert!(config.human_check().is_enabled());
    assert!(!format!("{config:?}").contains("made-up-secret"));
}

#[test]
fn rejects_a_partial_or_short_human_check() {
    let base = ("UMAMOE_API_KEY", "test-key");
    for vars in [
        vec![base, ("TURNSTILE_SECRET_KEY", "made-up-secret")],
        vec![base, ("TURNSTILE_SITE_KEY", "made-up-site-key")],
        vec![base, ("TOKEN_SIGNING_KEY", &"k".repeat(32))],
    ] {
        assert_eq!(
            Config::from_lookup(lookup(&vars)).unwrap_err(),
            ConfigError::IncompleteHumanCheck
        );
    }
    assert_eq!(
        Config::from_lookup(lookup(&[
            base,
            ("TURNSTILE_SITE_KEY", "made-up-site-key"),
            ("TURNSTILE_SECRET_KEY", "made-up-secret"),
            ("TOKEN_SIGNING_KEY", "too-short"),
        ]))
        .unwrap_err(),
        ConfigError::InvalidTokenSigningKey
    );
}

/// Discord settings with made-up values, plus Redis, the signing key and the site's address. The key is the Ed25519 base point.
fn discord_vars() -> Vec<(&'static str, &'static str)> {
    vec![
        ("REDIS_URL", "redis://127.0.0.1:6379"),
        ("REDIS_KEY_SECRET", "made-up-redis-key-secret-of-32-chars"),
        ("DISCORD_APP_ID", "1000"),
        (
            "DISCORD_PUBLIC_KEY",
            "5866666666666666666666666666666666666666666666666666666666666666",
        ),
        ("DISCORD_BOT_TOKEN", "made-up-bot-token"),
        ("DISCORD_CLIENT_SECRET", "made-up-client-secret"),
        ("TOKEN_SIGNING_KEY", "made-up-signing-key-of-32-chars!"),
        ("PUBLIC_URL", "https://example.test"),
    ]
}

#[test]
fn discord_is_off_unless_configured() {
    let config = Config::from_lookup(lookup(&[])).unwrap();
    assert!(config.discord.is_none());
}

#[test]
fn reads_discord_settings_without_showing_secrets() {
    let config = Config::from_lookup(lookup(&discord_vars())).unwrap();
    let discord = config.discord.as_ref().unwrap();
    assert_eq!(discord.app_id.get(), 1000);
    let debug = format!("{config:?}");
    assert!(!debug.contains("made-up-bot-token"));
    assert!(!debug.contains("made-up-client-secret"));
    assert!(!debug.contains("made-up-signing-key"));
    // The signing key alone doesn't turn the human check on.
    assert!(config.human.is_none());
}

fn dev_guild_vars(public_url: &'static str) -> Vec<(&'static str, &'static str)> {
    let mut vars: Vec<_> = discord_vars()
        .into_iter()
        .filter(|(name, _)| *name != "PUBLIC_URL")
        .collect();
    vars.push(("PUBLIC_URL", public_url));
    vars.push(("DISCORD_DEV_GUILD", "2000"));
    vars
}

#[test]
fn the_dev_server_is_off_unless_set() {
    let config = Config::from_lookup(lookup(&discord_vars())).unwrap();
    assert_eq!(config.discord_dev_guild, None);
}

#[test]
fn reads_the_dev_server_on_a_local_address() {
    for url in [
        "http://localhost",
        "http://localhost:5173",
        "http://127.0.0.1:8080",
    ] {
        let config = Config::from_lookup(lookup(&dev_guild_vars(url))).unwrap();
        assert_eq!(config.discord_dev_guild, Some(2000), "{url}");
    }
}

#[test]
fn refuses_the_dev_server_on_a_real_site() {
    for url in [
        "https://example.test",
        "http://localhost.example.test",
        "http://127.0.0.1.example.test",
    ] {
        assert_eq!(
            Config::from_lookup(lookup(&dev_guild_vars(url))).unwrap_err(),
            ConfigError::DiscordDevGuildNeedsLocal,
            "{url}"
        );
    }
    // Nor without Discord.
    assert_eq!(
        Config::from_lookup(lookup(&[("DISCORD_DEV_GUILD", "2000")])).unwrap_err(),
        ConfigError::DiscordDevGuildNeedsLocal
    );
}

#[test]
fn rejects_a_dev_server_that_isnt_an_id() {
    let mut vars = dev_guild_vars("http://localhost");
    vars.retain(|(name, _)| *name != "DISCORD_DEV_GUILD");
    for value in ["abc", "0", "-1"] {
        let mut vars = vars.clone();
        vars.push(("DISCORD_DEV_GUILD", value));
        assert_eq!(
            Config::from_lookup(lookup(&vars)).unwrap_err(),
            ConfigError::InvalidDiscordDevGuild(value.into())
        );
    }
}

#[test]
fn rejects_partial_discord_settings() {
    for missing in [
        "DISCORD_APP_ID",
        "DISCORD_PUBLIC_KEY",
        "DISCORD_BOT_TOKEN",
        "DISCORD_CLIENT_SECRET",
    ] {
        let vars: Vec<_> = discord_vars()
            .into_iter()
            .filter(|(name, _)| *name != missing)
            .collect();
        assert_eq!(
            Config::from_lookup(lookup(&vars)).unwrap_err(),
            ConfigError::IncompleteDiscord,
            "without {missing}"
        );
    }
}

#[test]
fn rejects_invalid_discord_ids_and_keys() {
    let with = |name: &'static str, value: &'static str| {
        let mut vars = discord_vars();
        vars.retain(|(n, _)| *n != name);
        vars.push((name, value));
        Config::from_lookup(lookup(&vars)).unwrap_err()
    };
    assert_eq!(
        with("DISCORD_APP_ID", "abc"),
        ConfigError::InvalidDiscordAppId("abc".into())
    );
    assert_eq!(
        with("DISCORD_PUBLIC_KEY", "abcd"),
        ConfigError::InvalidDiscordPublicKey("abcd".into())
    );
}

#[test]
fn discord_needs_redis() {
    let vars: Vec<_> = discord_vars()
        .into_iter()
        .filter(|(name, _)| !name.starts_with("REDIS_"))
        .collect();
    assert_eq!(
        Config::from_lookup(lookup(&vars)).unwrap_err(),
        ConfigError::DiscordNeedsRedis
    );
}

#[test]
fn discord_runs_on_the_data_service_alone() {
    let without_redis = |extra: &[(&'static str, &'static str)]| {
        let mut vars: Vec<_> = discord_vars()
            .into_iter()
            .filter(|(name, _)| *name != "REDIS_URL")
            .collect();
        vars.extend_from_slice(&[
            ("DATA_SERVICE_URL", "http://127.0.0.1:50051"),
            ("DATA_SERVICE_TOKEN", "made-up-token-made-up-token-0001"),
        ]);
        vars.extend_from_slice(extra);
        Config::from_lookup(lookup(&vars))
    };
    let config = without_redis(&[("TABLES", "clubs,discord,scans")]).unwrap();
    assert!(config.discord.is_some() && config.redis_url.is_none());
    assert_eq!(
        without_redis(&[("TABLES", "clubs")]).unwrap_err(),
        ConfigError::DiscordNeedsRedis
    );
}

#[test]
fn reads_the_japanese_flag() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("ENABLE_JAPANESE", "true"),
    ]))
    .unwrap();
    assert!(config.features.japanese);
}

#[test]
fn reads_the_deck_planner_flag() {
    let off = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert!(!off.features.deck_planner);
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("ENABLE_DECK_PLANNER", "true"),
    ]))
    .unwrap();
    assert!(config.features.deck_planner);
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("ENABLE_DECK_PLANNER", "yes"),
    ]))
    .unwrap_err();
    assert_eq!(
        error,
        ConfigError::InvalidBool {
            name: "ENABLE_DECK_PLANNER",
            value: "yes".into()
        }
    );
}

#[test]
fn reads_the_web_analytics_token() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("WEB_ANALYTICS_TOKEN", " madeuptoken123 "),
    ]))
    .unwrap();
    assert_eq!(
        config.features.web_analytics.as_deref(),
        Some("madeuptoken123")
    );
}

#[test]
fn invalid_web_analytics_token_fails() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("WEB_ANALYTICS_TOKEN", "made-up\"token"),
    ]))
    .unwrap_err();
    assert_eq!(error, ConfigError::InvalidWebAnalyticsToken);
}

#[test]
fn invalid_japanese_flag_fails() {
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("ENABLE_JAPANESE", "1"),
    ]))
    .unwrap_err();
    assert_eq!(
        error,
        ConfigError::InvalidBool {
            name: "ENABLE_JAPANESE",
            value: "1".into()
        }
    );
}

#[test]
fn reads_excluded_trainer_ids() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        (
            "METRICS_EXCLUDED_TRAINER_IDS",
            " 111111111111, 222222222222 ,,111111111111 ",
        ),
    ]))
    .unwrap();
    assert_eq!(config.excluded_trainers.len(), 2);
    assert!(config.excluded_trainers.contains(111111111111));
    assert!(config.excluded_trainers.contains(222222222222));
    assert!(!config.excluded_trainers.contains(333333333333));
}

#[test]
fn excluded_trainer_ids_stay_out_of_debug_output_and_errors() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("METRICS_EXCLUDED_TRAINER_IDS", "111111111111"),
    ]))
    .unwrap();
    assert!(!format!("{config:?}").contains("111111111111"));

    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("METRICS_EXCLUDED_TRAINER_IDS", "111111111111,me"),
    ]))
    .unwrap_err();
    assert_eq!(error, ConfigError::InvalidExcludedTrainers);
    assert!(!error.to_string().contains("111111111111"));
}

#[test]
fn discord_needs_a_signing_key_and_a_public_url() {
    let without = |name: &str| {
        let vars: Vec<_> = discord_vars()
            .into_iter()
            .filter(|(n, _)| *n != name)
            .collect();
        Config::from_lookup(lookup(&vars)).unwrap_err()
    };
    assert_eq!(
        without("TOKEN_SIGNING_KEY"),
        ConfigError::DiscordNeedsSigningKey
    );
    assert_eq!(without("PUBLIC_URL"), ConfigError::MissingPublicUrl);
}

#[test]
fn rejects_a_short_signing_key_or_a_bad_public_url_for_discord() {
    let with = |name: &'static str, value: &'static str| {
        let mut vars = discord_vars();
        vars.retain(|(n, _)| *n != name);
        vars.push((name, value));
        Config::from_lookup(lookup(&vars)).unwrap_err()
    };
    assert_eq!(
        with("TOKEN_SIGNING_KEY", "too-short"),
        ConfigError::InvalidTokenSigningKey
    );
    assert_eq!(
        with("PUBLIC_URL", "example.test/app"),
        ConfigError::InvalidPublicUrl("example.test/app".into())
    );
}

#[test]
fn discord_and_the_human_check_can_share_the_signing_key() {
    let mut vars = discord_vars();
    vars.push(("TURNSTILE_SITE_KEY", "made-up-site-key"));
    vars.push(("TURNSTILE_SECRET_KEY", "made-up-secret"));
    let config = Config::from_lookup(lookup(&vars)).unwrap();
    assert!(config.human.is_some() && config.discord.is_some());
}

#[test]
fn the_data_service_is_off_by_default() {
    let config = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert_eq!(config.data_service, None);
}

#[test]
fn reads_the_data_service_without_showing_its_token() {
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("DATA_SERVICE_URL", "http://127.0.0.1:50051"),
        ("DATA_SERVICE_TOKEN", "made-up-token-made-up-token-0001"),
    ]))
    .unwrap();
    assert!(config.data_service.is_some());
    assert!(!format!("{config:?}").contains("made-up-token"));
}

#[test]
fn the_data_service_needs_both_settings() {
    for vars in [
        &[("DATA_SERVICE_URL", "http://127.0.0.1:50051")][..],
        &[("DATA_SERVICE_TOKEN", "made-up-token-made-up-token-0001")][..],
        &[
            ("DATA_SERVICE_URL", "http://127.0.0.1:50051"),
            ("DATA_SERVICE_TOKEN", "too-short-made-up"),
        ][..],
    ] {
        let mut all = vec![("UMAMOE_API_KEY", "test-key")];
        all.extend_from_slice(vars);
        let error = Config::from_lookup(lookup(&all)).unwrap_err();
        assert_eq!(error, ConfigError::IncompleteDataService);
        assert!(!error.to_string().contains("too-short"));
    }
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("DATA_SERVICE_URL", "127.0.0.1:50051"),
        ("DATA_SERVICE_TOKEN", "made-up-token-made-up-token-0001"),
    ]))
    .unwrap_err();
    assert!(matches!(error, ConfigError::InvalidDataServiceUrl(_)));
}

#[test]
fn club_tables_need_the_data_service() {
    let with_service = |tables: &'static str| {
        Config::from_lookup(lookup(&[
            ("UMAMOE_API_KEY", "test-key"),
            ("DATA_SERVICE_URL", "http://127.0.0.1:50051"),
            ("DATA_SERVICE_TOKEN", "made-up-token-made-up-token-0001"),
            ("TABLES", tables),
        ]))
    };
    assert!(with_service("clubs").unwrap().club_tables);
    assert!(with_service(" clubs ,").unwrap().club_tables);
    assert!(
        !Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")]))
            .unwrap()
            .club_tables
    );
    let both = with_service("clubs,discord").unwrap();
    assert!(both.club_tables && both.discord_tables);
    assert!(!with_service("clubs").unwrap().discord_tables);
    let all = with_service("clubs,discord,scans").unwrap();
    assert!(all.club_tables && all.discord_tables && all.scan_tables);
    assert!(!with_service("clubs").unwrap().scan_tables);
    assert!(matches!(
        with_service("clubs,sessions").unwrap_err(),
        ConfigError::InvalidTables(_)
    ));
    let error = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        ("TABLES", "clubs"),
    ]))
    .unwrap_err();
    assert!(matches!(error, ConfigError::InvalidTables(_)));
}

fn with_human_check(vars: &[(&'static str, &'static str)]) -> Result<Config, ConfigError> {
    let mut all = vec![
        ("UMAMOE_API_KEY", "test-key"),
        ("TURNSTILE_SITE_KEY", "made-up-site-key"),
        ("TURNSTILE_SECRET_KEY", "made-up-secret"),
        ("TOKEN_SIGNING_KEY", "kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"),
    ];
    all.extend_from_slice(vars);
    Config::from_lookup(lookup(&all))
}

#[test]
fn reads_per_category_feedback_webhooks() {
    let config = with_human_check(&[
        (
            "DISCORD_FEEDBACK_WEBHOOK_URL",
            "https://discord.com/api/webhooks/1/made-up",
        ),
        (
            "DISCORD_BUGS_WEBHOOK_URL",
            "https://discord.com/api/webhooks/2/made-up",
        ),
    ])
    .unwrap();
    let webhooks = config.feedback_webhooks.unwrap();
    assert_eq!(
        webhooks.bug,
        WebhookUrl::parse("https://discord.com/api/webhooks/2/made-up")
    );
    assert_eq!(webhooks.idea, None);
    assert!(config.features.feedback);
}

#[test]
fn rejects_a_bad_or_lone_per_category_feedback_webhook() {
    assert_eq!(
        with_human_check(&[
            (
                "DISCORD_FEEDBACK_WEBHOOK_URL",
                "https://discord.com/api/webhooks/1/made-up"
            ),
            ("DISCORD_IDEAS_WEBHOOK_URL", "https://example.test/hook"),
        ])
        .unwrap_err(),
        ConfigError::InvalidFeedbackWebhook("DISCORD_IDEAS_WEBHOOK_URL")
    );
    assert_eq!(
        with_human_check(&[(
            "DISCORD_BUGS_WEBHOOK_URL",
            "https://discord.com/api/webhooks/3/made-up"
        )])
        .unwrap_err(),
        ConfigError::FeedbackOverrideWithoutWebhook("DISCORD_BUGS_WEBHOOK_URL")
    );
}

const TEST_PUBLISH_TOKEN: &str = "test-publish-token-of-at-least-32-chars";
const TEST_DATA_URL: (&str, &str) = ("DATA_SERVICE_URL", "http://127.0.0.1:50051");
const TEST_DATA_TOKEN: (&str, &str) = ("DATA_SERVICE_TOKEN", "made-up-token-made-up-token-0003");

#[test]
fn reads_publishing() {
    let off = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert_eq!(off.private_addr, None);
    assert_eq!(off.deck_planner_publish_token, None);
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        TEST_DATA_URL,
        TEST_DATA_TOKEN,
        ("PRIVATE_ADDR", "[::]:9465"),
        ("DECK_PLANNER_PUBLISH_TOKEN", TEST_PUBLISH_TOKEN),
    ]))
    .unwrap();
    assert_eq!(config.private_addr, Some("[::]:9465".parse().unwrap()));
    assert!(config.deck_planner_publish_token.is_some());
}

#[test]
fn publishing_needs_a_data_service_a_private_address_and_a_long_token() {
    let token = ("DECK_PLANNER_PUBLISH_TOKEN", TEST_PUBLISH_TOKEN);
    let addr = ("PRIVATE_ADDR", "[::]:9465");
    let cases: [(Vec<(&str, &str)>, ConfigError); 5] = [
        (vec![addr, token], ConfigError::PublishNeedsDataService),
        (
            vec![TEST_DATA_URL, TEST_DATA_TOKEN, token],
            ConfigError::IncompletePublish,
        ),
        (
            vec![TEST_DATA_URL, TEST_DATA_TOKEN, addr],
            ConfigError::IncompletePublish,
        ),
        (
            vec![
                TEST_DATA_URL,
                TEST_DATA_TOKEN,
                ("PRIVATE_ADDR", "nowhere"),
                token,
            ],
            ConfigError::InvalidPrivateAddr("nowhere".into()),
        ),
        (
            vec![
                TEST_DATA_URL,
                TEST_DATA_TOKEN,
                addr,
                ("DECK_PLANNER_PUBLISH_TOKEN", "too-short"),
            ],
            ConfigError::InvalidPublishToken,
        ),
    ];
    for (settings, expected) in cases {
        let mut all = vec![("UMAMOE_API_KEY", "test-key")];
        all.extend(settings);
        assert_eq!(Config::from_lookup(lookup(&all)).unwrap_err(), expected);
    }
}

const TEST_DECK_URL: (&str, &str) = ("DECK_PLANNER_URL", "http://127.0.0.1:8080");
const TEST_DECK_TOKEN: (&str, &str) =
    ("DECK_PLANNER_TOKEN", "test-deck-token-of-at-least-32-chars");

#[test]
fn reads_the_deck_service() {
    let off = Config::from_lookup(lookup(&[("UMAMOE_API_KEY", "test-key")])).unwrap();
    assert_eq!(off.deck_service, None);
    let config = Config::from_lookup(lookup(&[
        ("UMAMOE_API_KEY", "test-key"),
        TEST_DECK_URL,
        TEST_DECK_TOKEN,
    ]))
    .unwrap();
    let service = config.deck_service.unwrap();
    assert_eq!(service.url, DeckServiceUrl::parse(TEST_DECK_URL.1).unwrap());
    assert!(!format!("{service:?}").contains(TEST_DECK_TOKEN.1));
}

#[test]
fn the_deck_service_needs_a_url_and_a_long_token_together() {
    let cases: [(Vec<(&str, &str)>, ConfigError); 4] = [
        (vec![TEST_DECK_URL], ConfigError::IncompleteDeckService),
        (vec![TEST_DECK_TOKEN], ConfigError::IncompleteDeckService),
        (
            vec![
                ("DECK_PLANNER_URL", "decks.example.com"),
                TEST_DECK_TOKEN,
            ],
            ConfigError::InvalidDeckServiceUrl("decks.example.com".into()),
        ),
        (
            vec![TEST_DECK_URL, ("DECK_PLANNER_TOKEN", "too-short")],
            ConfigError::InvalidDeckServiceToken,
        ),
    ];
    for (settings, expected) in cases {
        let mut all = vec![("UMAMOE_API_KEY", "test-key")];
        all.extend(settings);
        assert_eq!(Config::from_lookup(lookup(&all)).unwrap_err(), expected);
    }
}
