//! Feedback form endpoint tests.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;
use uma_stable_match_server::{
    feedback_router, AppState, Cache, ClubDetails, DetailConfig, Feedback, FeedbackLimits,
    FeedbackWebhooks, HumanCheck, MatchSettings, PaceLookup, RateLimits, SharedPool, SigningKey,
    TurnstileSecret, WebhookUrl, DEFAULT_PACE_TTL, FEEDBACK_PATH, MESSAGE_MAX,
};
use uma_stable_match_umamoe_client::{ApiKey, Client, ClientConfig};
use wiremock::matchers::{body_partial_json, method, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

const LIMITS: FeedbackLimits = FeedbackLimits {
    per_visitor_per_hour: 1,
    overall_per_hour: 3,
};

struct Setup {
    discord: MockServer,
    turnstile: MockServer,
    app: axum::Router,
}

fn webhook(name: &str) -> WebhookUrl {
    WebhookUrl::parse(&format!("https://discord.com/api/webhooks/1/{name}")).unwrap()
}

async fn setup(limits: FeedbackLimits) -> Setup {
    setup_with(limits, 200, FeedbackWebhooks::new(webhook("made-up"))).await
}

async fn setup_with(
    limits: FeedbackLimits,
    webhook_status: u16,
    webhooks: FeedbackWebhooks,
) -> Setup {
    let discord = MockServer::start().await;
    let turnstile = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path_regex("^/api/webhooks/1/"))
        .respond_with(ResponseTemplate::new(webhook_status).set_body_json(json!({ "id": "1" })))
        .mount(&discord)
        .await;
    Mock::given(method("POST"))
        .and(body_partial_json(json!({ "response": "good" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "success": true })))
        .mount(&turnstile)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "success": false })))
        .mount(&turnstile)
        .await;

    let client = Client::new(ClientConfig {
        base_url: "http://127.0.0.1:9".into(),
        ..ClientConfig::new(ApiKey::new("test-key"))
    })
    .unwrap();
    let human = HumanCheck::new(
        "made-up-site-key",
        TurnstileSecret::parse("made-up-secret").unwrap(),
        SigningKey::parse(&"k".repeat(32)).unwrap(),
    )
    .with_verify_url(turnstile.uri());
    let state = AppState {
        cache: Cache::new(),
        details: ClubDetails::new(&client, SharedPool::default(), DetailConfig::default()),
        matching: MatchSettings::default(),
        human,
        paces: PaceLookup::new(client, DEFAULT_PACE_TTL),
        limits: RateLimits::new(10_000, 10_000, true),
    };
    let feedback = Feedback::new(webhooks, limits).with_discord_origin(&discord.uri());
    Setup {
        app: feedback_router(state, feedback),
        discord,
        turnstile,
    }
}

async fn send(app: &axum::Router, visitor: &str, body: Value) -> StatusCode {
    app.clone()
        .oneshot(
            Request::post(FEEDBACK_PATH)
                .header("content-type", "application/json")
                .header("x-forwarded-for", visitor)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
}

fn valid(message: &str) -> Value {
    json!({ "category": "bug", "message": message, "page": "/club/1", "response": "good" })
}

async fn posted(discord: &MockServer) -> Vec<Value> {
    discord
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

#[tokio::test]
async fn posts_the_message_to_the_webhook() {
    let setup = setup(LIMITS).await;
    assert_eq!(
        send(&setup.app, "203.0.113.1", valid("It broke.")).await,
        StatusCode::NO_CONTENT
    );
    let posts = posted(&setup.discord).await;
    assert_eq!(posts.len(), 1);
    assert_eq!(
        posts[0]["content"],
        "**🐞 Bug** · page `/club/1` · anonymous\n```text\nIt broke.\n```"
    );
    assert_eq!(posts[0]["flags"], 4);
}

#[tokio::test]
async fn waits_for_discord_to_confirm() {
    let setup = setup(LIMITS).await;
    send(&setup.app, "203.0.113.1", valid("x")).await;
    let requests = setup.discord.received_requests().await.unwrap();
    assert_eq!(requests[0].url.path(), "/api/webhooks/1/made-up");
    assert_eq!(requests[0].url.query(), Some("wait=true"));
}

#[tokio::test]
async fn needs_a_passing_human_check() {
    let setup = setup(LIMITS).await;
    let mut missing = valid("x");
    missing.as_object_mut().unwrap().remove("response");
    assert_eq!(
        send(&setup.app, "203.0.113.1", missing).await,
        StatusCode::BAD_REQUEST
    );
    let mut failing = valid("x");
    failing["response"] = json!("bad");
    assert_eq!(
        send(&setup.app, "203.0.113.1", failing).await,
        StatusCode::FORBIDDEN
    );
    assert!(posted(&setup.discord).await.is_empty());
    // A failed check doesn't use up the visitor's message.
    assert_eq!(
        send(&setup.app, "203.0.113.1", valid("x")).await,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn turns_away_empty_and_long_messages_before_the_human_check() {
    let setup = setup(LIMITS).await;
    for message in ["", " \n\u{200B} ", &"a".repeat(MESSAGE_MAX + 1)] {
        assert_eq!(
            send(&setup.app, "203.0.113.1", valid(message)).await,
            StatusCode::BAD_REQUEST
        );
    }
    assert!(setup
        .turnstile
        .received_requests()
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        send(&setup.app, "203.0.113.1", valid(&"a".repeat(MESSAGE_MAX))).await,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn turns_away_unknown_categories() {
    let setup = setup(LIMITS).await;
    let mut body = valid("x");
    body["category"] = json!("urgent");
    assert!(send(&setup.app, "203.0.113.1", body)
        .await
        .is_client_error());
}

#[tokio::test]
async fn allows_one_message_per_visitor() {
    let setup = setup(LIMITS).await;
    assert_eq!(
        send(&setup.app, "203.0.113.1", valid("first")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        send(&setup.app, "203.0.113.1", valid("second")).await,
        StatusCode::TOO_MANY_REQUESTS
    );
    // Another address in the same IPv6 /64 is the same visitor.
    assert_eq!(
        send(&setup.app, "2001:db8::1", valid("x")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        send(&setup.app, "2001:db8::2", valid("x")).await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(posted(&setup.discord).await.len(), 2);
}

#[tokio::test]
async fn caps_messages_from_everyone_together() {
    let setup = setup(LIMITS).await;
    for visitor in ["203.0.113.1", "203.0.113.2", "203.0.113.3"] {
        assert_eq!(
            send(&setup.app, visitor, valid("x")).await,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(
        send(&setup.app, "203.0.113.4", valid("x")).await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(posted(&setup.discord).await.len(), 3);
}

#[tokio::test]
async fn a_filled_honeypot_looks_sent_but_posts_nothing() {
    let setup = setup(LIMITS).await;
    let mut body = valid("buy now");
    body["website"] = json!("https://example.com");
    assert_eq!(
        send(&setup.app, "203.0.113.1", body).await,
        StatusCode::NO_CONTENT
    );
    assert!(posted(&setup.discord).await.is_empty());
}

#[tokio::test]
async fn sanitizes_the_message_and_drops_odd_pages() {
    let setup = setup(LIMITS).await;
    let body = json!({
        "category": "idea",
        "message": "```\n@everyone\u{202E} hi\n```",
        "page": "/search?trainer_id=1",
        "response": "good",
    });
    assert_eq!(
        send(&setup.app, "203.0.113.1", body).await,
        StatusCode::NO_CONTENT
    );
    let content = posted(&setup.discord).await[0]["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        content,
        "**💡 Idea** · anonymous\n```text\nˋˋˋ\n@everyone hi\nˋˋˋ\n```"
    );
}

#[tokio::test]
async fn reports_when_discord_refuses() {
    let setup = setup_with(LIMITS, 500, FeedbackWebhooks::new(webhook("made-up"))).await;
    assert_eq!(
        send(&setup.app, "203.0.113.1", valid("x")).await,
        StatusCode::BAD_GATEWAY
    );
}

#[tokio::test]
async fn feedback_takes_a_rating_with_or_without_a_message() {
    let setup = setup(LIMITS).await;
    let body = json!({ "category": "feedback", "rating": 4, "response": "good" });
    assert_eq!(
        send(&setup.app, "203.0.113.1", body).await,
        StatusCode::NO_CONTENT
    );
    let body =
        json!({ "category": "feedback", "rating": 2, "message": "Slow.", "response": "good" });
    assert_eq!(
        send(&setup.app, "203.0.113.2", body).await,
        StatusCode::NO_CONTENT
    );
    let posts = posted(&setup.discord).await;
    assert_eq!(
        posts[0]["content"],
        "**💬 Feedback** · 🙂 Satisfied · anonymous"
    );
    assert_eq!(
        posts[1]["content"],
        "**💬 Feedback** · 🙁 Dissatisfied · anonymous\n```text\nSlow.\n```"
    );
}

#[tokio::test]
async fn turns_away_bad_ratings() {
    let setup = setup(LIMITS).await;
    for (category, rating) in [("feedback", 0), ("feedback", 6), ("bug", 3), ("idea", 5)] {
        let body =
            json!({ "category": category, "rating": rating, "message": "x", "response": "good" });
        assert!(
            send(&setup.app, "203.0.113.1", body)
                .await
                .is_client_error(),
            "{category} {rating}"
        );
    }
    let body = json!({ "category": "feedback", "message": "", "response": "good" });
    assert_eq!(
        send(&setup.app, "203.0.113.1", body).await,
        StatusCode::BAD_REQUEST
    );
    assert!(posted(&setup.discord).await.is_empty());
}

#[tokio::test]
async fn other_is_no_longer_a_category() {
    let setup = setup(LIMITS).await;
    let mut body = valid("x");
    body["category"] = json!("other");
    assert!(send(&setup.app, "203.0.113.1", body)
        .await
        .is_client_error());
}

async fn posted_paths(discord: &MockServer) -> Vec<String> {
    discord
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| request.url.path().to_owned())
        .collect()
}

fn of_category(category: &str) -> Value {
    json!({ "category": category, "message": "x", "response": "good" })
}

#[tokio::test]
async fn posts_each_category_to_its_own_webhook() {
    let webhooks = FeedbackWebhooks {
        bug: Some(webhook("bugs")),
        idea: Some(webhook("ideas")),
        ..FeedbackWebhooks::new(webhook("made-up"))
    };
    let setup = setup_with(LIMITS, 200, webhooks).await;
    for (visitor, category) in [
        ("203.0.113.1", "bug"),
        ("203.0.113.2", "idea"),
        ("203.0.113.3", "feedback"),
    ] {
        assert_eq!(
            send(&setup.app, visitor, of_category(category)).await,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(
        posted_paths(&setup.discord).await,
        [
            "/api/webhooks/1/bugs",
            "/api/webhooks/1/ideas",
            "/api/webhooks/1/made-up"
        ]
    );
}

#[tokio::test]
async fn categories_without_their_own_webhook_use_the_default() {
    let webhooks = FeedbackWebhooks {
        bug: Some(webhook("bugs")),
        ..FeedbackWebhooks::new(webhook("made-up"))
    };
    let setup = setup_with(LIMITS, 200, webhooks).await;
    for (visitor, category) in [("203.0.113.1", "idea"), ("203.0.113.2", "feedback")] {
        send(&setup.app, visitor, of_category(category)).await;
    }
    assert_eq!(
        posted_paths(&setup.discord).await,
        ["/api/webhooks/1/made-up", "/api/webhooks/1/made-up"]
    );
}
