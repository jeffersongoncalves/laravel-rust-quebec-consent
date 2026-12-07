//! Quebec Law 25 consent (s. 14: manifest, free, enlightened, for specific purposes) for Laravel for Rust. The append-only ledger is the
//! privacy engine's ([`consent`]); this crate adds the Law 25 defaults (a `marketing` purpose), a
//! `POST quebec/consent` endpoint for cookie banners that records a user's or a visitor's choice,
//! and claiming a visitor's choices when they log in.

use std::marker::PhantomData;

use laravel::auth::Authenticatable;
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::cookie::Cookie;
use laravel::foundation::ServiceProvider;
use laravel::http::{IntoResponse, Json, Request, Response};
use laravel::time::ToSpan;
use laravel_rust_privacy::{ConsentRecord, ConsentSubject, Details, Purpose, Subject};
use serde_json::json;

pub use laravel_rust_privacy::consent;

/// The cookie holding a visitor's anonymous id.
pub const COOKIE: &str = "quebec_consent_id";

/// The `marketing` purpose of the PHP package's config: terms version `2026-11`, grants last a
/// year. Declare it with `QuebecServiceProvider::new().purpose("marketing", marketing())`.
#[must_use]
pub fn marketing() -> Purpose {
    Purpose {
        version: Some("2026-11".into()),
        expires_after: Some(1.year()),
    }
}

/// What the banner posts.
#[derive(Debug, serde::Deserialize)]
pub struct Choice {
    pub purpose: String,
    pub granted: bool,
    /// Defaults to `banner`.
    pub source: Option<String>,
}

/// `POST quebec/consent` with `{"purpose": "marketing", "granted": true}`: records the logged-in
/// user's choice, or a visitor's under the anonymous id of the [`COOKIE`] (set when missing).
/// Answers `{"purpose", "action", "version", "expires_at"}`.
///
/// # Errors
///
/// `422` for a bad body or an undeclared purpose; query errors.
pub async fn record_consent<U: Authenticatable>(request: Request) -> laravel::Result<Response> {
    let user = request.user::<U>().await?.map(|user| Subject::of(&user));
    let visitor = request.cookie(COOKIE).filter(|id| !id.is_empty());
    let details = Details::from_request(&request);
    let body = laravel::axum::body::to_bytes(request.into_http().into_body(), 16 * 1024)
        .await
        .map_err(|_| laravel::abort(413))?;
    let choice: Choice = serde_json::from_slice(&body)
        .map_err(|_| laravel::abort_with(422, "Send {\"purpose\": string, \"granted\": bool}."))?;

    let (subject, new_cookie) = match (user, visitor) {
        (Some(user), _) => (ConsentSubject::User(user), None),
        (None, Some(id)) => (ConsentSubject::Anonymous(id), None),
        (None, None) => {
            let id = laravel::str::uuid().to_string();
            (ConsentSubject::Anonymous(id.clone()), Some(id))
        }
    };
    let details = details.source(choice.source.unwrap_or_else(|| "banner".into()));
    let record = if choice.granted {
        consent::grant(&subject, &choice.purpose, details).await?
    } else {
        consent::revoke(&subject, &choice.purpose, details).await?
    };

    let response = Json(answer(&record)).into_response();
    Ok(match new_cookie {
        Some(id) => response.with_cookie(Cookie::new(COOKIE, id).max_age(1.year()).path("/")),
        None => response,
    })
}

fn answer(record: &ConsentRecord) -> serde_json::Value {
    json!({
        "purpose": record.purpose,
        "action": record.action,
        "version": record.version,
        "expires_at": record.expires_at.map(|at| at.to_string()),
    })
}

/// After a login: carry the visitor's choices (from the [`COOKIE`]) over to `user`. Returns the
/// records created; none without the cookie.
///
/// # Errors
///
/// When a query fails.
pub async fn claim_visitor(
    request: &Request,
    user: &Subject,
) -> laravel::Result<Vec<ConsentRecord>> {
    match request.cookie(COOKIE).filter(|id| !id.is_empty()) {
        Some(id) => consent::claim(&id, user).await,
        None => Ok(Vec::new()),
    }
}

/// Registers the `POST` endpoint in the `web` group, at `QUEBEC_CONSENT_ROUTE` (default
/// `quebec/consent`). The purposes are declared on `QuebecServiceProvider`.
pub struct QuebecConsentServiceProvider<U>(PhantomData<fn() -> U>);

impl<U> QuebecConsentServiceProvider<U> {
    #[must_use]
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U> Default for QuebecConsentServiceProvider<U> {
    fn default() -> Self {
        Self::new()
    }
}

/// The endpoint's path.
#[derive(Debug, Clone)]
pub struct ConsentRoute(pub String);

impl<U: Authenticatable> ServiceProvider for QuebecConsentServiceProvider<U> {
    fn config(&self, config: &mut Config, env: &Env) {
        let path = env.get::<String>("QUEBEC_CONSENT_ROUTE");
        config.set(ConsentRoute(
            path.unwrap_or_else(|| "quebec/consent".into()),
        ));
    }

    fn register(&self, app: &mut Registrar) {
        let path = format!(
            "/{}",
            app.config().section::<ConsentRoute>().0.trim_matches('/')
        );
        app.routing().web(move |route| {
            route.post(&path, record_consent::<U>);
        });
    }
}
