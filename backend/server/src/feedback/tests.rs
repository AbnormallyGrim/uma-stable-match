use super::*;

#[test]
fn keeps_an_ordinary_message() {
    assert_eq!(
        clean_message("  The search is slow.\nThanks!  "),
        "The search is slow.\nThanks!"
    );
}

#[test]
fn backticks_cannot_close_the_code_block() {
    let cleaned = clean_message("```\n**bold** [link](https://example.com)\n```");
    assert!(!cleaned.contains('`'));
    assert_eq!(cleaned.matches('ˋ').count(), 6);
}

#[test]
fn drops_control_and_invisible_characters() {
    let raw = "a\u{0007}b\u{200B}c\u{202E}d\u{2066}e\u{FEFF}f\u{E0041}g\u{00AD}h";
    assert_eq!(clean_message(raw), "abcdefgh");
}

#[test]
fn keeps_tabs_and_emoji() {
    assert_eq!(
        clean_message("a\tb 👨\u{200D}👩\u{200D}👧"),
        "a\tb 👨\u{200D}👩\u{200D}👧"
    );
}

#[test]
fn normalizes_line_endings_and_shrinks_blank_runs() {
    assert_eq!(
        clean_message("one\r\n\r\n\r\n\rtwo   \r three"),
        "one\n\ntwo\n three"
    );
}

#[test]
fn a_message_of_only_invisible_characters_is_empty() {
    assert_eq!(clean_message("\u{200B}\u{202E} \n\n\t"), "");
}

#[test]
fn accepts_plain_page_paths_only() {
    assert_eq!(clean_page("/club/123"), Some("/club/123"));
    assert_eq!(clean_page("/"), Some("/"));
    assert_eq!(clean_page("club"), None);
    assert_eq!(clean_page("/search?trainer_id=1"), None);
    assert_eq!(clean_page("/a`b"), None);
    assert_eq!(clean_page(&format!("/{}", "a".repeat(PAGE_MAX))), None);
}

#[test]
fn renders_a_header_and_a_code_block() {
    let content = render(Category::Bug, None, "It broke.", Some("/club/1"), None);
    assert_eq!(
        content,
        "**🐞 Bug** · page `/club/1` · anonymous\n```text\nIt broke.\n```"
    );
}

#[test]
fn names_a_signed_in_sender_without_backticks() {
    let content = render(
        Category::Idea,
        None,
        "x",
        None,
        Some((42, Some("Made`Up\u{202E}Name"))),
    );
    assert!(content.starts_with("**💡 Idea** · from `MadeUpName` (`42`)\n"));
    let content = render(Category::Feedback, None, "x", None, Some((42, None)));
    assert!(content.starts_with("**💬 Feedback** · from `42`\n"));
}

#[test]
fn the_longest_message_fits_in_discord() {
    let message = "ˋ".repeat(MESSAGE_MAX);
    let name = "n".repeat(200);
    let page = format!("/{}", "p".repeat(PAGE_MAX - 1));
    let content = render(
        Category::Feedback,
        rating_label(1),
        &message,
        Some(&page),
        Some((u64::MAX, Some(&name))),
    );
    assert!(content.chars().count() <= 2000);
}

#[test]
fn accepts_only_discord_webhook_urls() {
    assert!(WebhookUrl::parse("https://discord.com/api/webhooks/123/made-up_TOKEN").is_some());
    assert!(WebhookUrl::parse("https://discordapp.com/api/webhooks/123/abc").is_some());
    assert!(WebhookUrl::parse("http://discord.com/api/webhooks/123/abc").is_none());
    assert!(WebhookUrl::parse("https://discord.com.example.com/api/webhooks/1/a").is_none());
    assert!(WebhookUrl::parse("https://discord.com/api/webhooks/").is_none());
    assert!(WebhookUrl::parse("https://discord.com/api/webhooks/1/a?x=1").is_none());
    assert!(WebhookUrl::parse("https://discord.com/api/webhooks/1/../../x").is_none());
}

#[test]
fn hides_the_webhook_url_in_debug_output() {
    let url = WebhookUrl::parse("https://discord.com/api/webhooks/1/made-up").unwrap();
    assert!(!format!("{url:?}").contains("made-up"));
}

#[test]
fn shows_a_rating_in_the_header() {
    let content = render(Category::Feedback, rating_label(1), "Too slow.", None, None);
    assert_eq!(
        content,
        "**💬 Feedback** · 😠 Very dissatisfied · anonymous\n```text\nToo slow.\n```"
    );
}

#[test]
fn a_rating_alone_has_no_code_block() {
    let content = render(Category::Feedback, rating_label(5), "", None, None);
    assert_eq!(content, "**💬 Feedback** · 😄 Very satisfied · anonymous");
}

#[test]
fn rates_from_one_to_five() {
    assert!(rating_label(0).is_none());
    assert!((1..=5).all(|r| rating_label(r).is_some()));
    assert!(rating_label(6).is_none());
}
