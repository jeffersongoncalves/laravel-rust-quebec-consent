use laravel::auth::{Authenticatable, RememberToken};
use laravel::config::Env;
use laravel::model::{self, model};
use laravel::testing::prelude::*;
use laravel_rust_privacy::ConsentRecord;
use laravel_rust_quebec::QuebecServiceProvider;
use laravel_rust_quebec_consent::{COOKIE, QuebecConsentServiceProvider, marketing};
use serde_json::{Value, json};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub email: String,
    #[serde(skip)]
    pub password: Option<laravel::hash::PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
            ("APP_URL", "http://localhost"),
            ("SESSION_DRIVER", "memory"),
            ("DB_CONNECTION", "primary"),
            ("DATABASE_URL", "sqlite::memory:"),
        ]))
        .with_providers(|providers| {
            providers.add(QuebecServiceProvider::new().purpose("marketing", marketing()));
            providers.add(QuebecConsentServiceProvider::<User>::new());
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .refresh_database()
        .create()
}

#[tokio::test]
async fn a_visitor_grants_then_revokes_through_the_banner_endpoint() {
    let app = app();
    let granted = app
        .post("/quebec/consent")
        .header("content-type", "application/json")
        .body(json!({ "purpose": "marketing", "granted": true }).to_string())
        .await;
    granted.assert_status(200);
    let body: Value = serde_json::from_str(&granted.text()).unwrap();
    assert_eq!(body["action"], "granted");
    assert_eq!(body["version"], "2026-11");
    assert!(
        body["expires_at"].is_string(),
        "marketing grants last a year"
    );
    assert!(
        granted
            .headers()
            .get_all("set-cookie")
            .iter()
            .any(|cookie| cookie.to_str().unwrap_or_default().starts_with(COOKIE)),
        "a new visitor gets an anonymous id"
    );

    app.post("/quebec/consent")
        .with_cookies_from(&granted)
        .header("content-type", "application/json")
        .body(json!({ "purpose": "marketing", "granted": false }).to_string())
        .await
        .assert_status(200);

    app.post("/quebec/consent")
        .header("content-type", "application/json")
        .body(json!({ "purpose": "newsletter", "granted": true }).to_string())
        .await
        .assert_status(422);

    app.scope(async || {
        let records = ConsentRecord::query().get().await?;
        assert_eq!(records.len(), 2);
        assert!(records[0].anonymous_id.is_some());
        assert_eq!(
            records[0].anonymous_id, records[1].anonymous_id,
            "same visitor"
        );
        assert_eq!(records[1].action, "revoked");
        assert_eq!(records[1].source.as_deref(), Some("banner"));
        Ok::<(), laravel::Error>(())
    })
    .await
    .unwrap();
}
