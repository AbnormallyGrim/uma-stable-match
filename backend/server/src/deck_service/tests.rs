use super::*;

#[test]
fn reads_http_and_https_urls_without_a_trailing_slash() {
    let url = DeckServiceUrl::parse("http://127.0.0.1:8080/").unwrap();
    assert_eq!(url.0, "http://127.0.0.1:8080");
    assert!(DeckServiceUrl::parse("https://deck.example.com").is_some());
}

#[test]
fn rejects_urls_without_a_scheme_or_host() {
    for value in [
        "deck.example.com",
        "ftp://deck.example.com",
        "http://",
        "https:///",
    ] {
        assert_eq!(DeckServiceUrl::parse(value), None, "{value}");
    }
}

#[test]
fn tokens_need_32_characters_and_stay_hidden() {
    assert!(DeckServiceToken::parse("too-short").is_none());
    let token = DeckServiceToken::parse(&"t".repeat(32)).unwrap();
    assert_eq!(format!("{token:?}"), "DeckServiceToken(<redacted>)");
}
