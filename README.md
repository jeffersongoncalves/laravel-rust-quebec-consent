![Laravel Rust Quebec Consent](banners/laravel-rust-quebec-consent.png)

# Laravel Rust Quebec Consent

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-quebec-consent?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-quebec-consent/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-quebec-consent/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-quebec-consent/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-quebec-consent?style=flat-square)](LICENSE.md)

Quebec Law 25 consent (s. 14: manifest, free, enlightened, for specific purposes) for [Laravel for Rust](https://laravel.com/rust): an append-only consent ledger per purpose and terms version, a `POST quebec/consent` endpoint for cookie banners that records a logged-in user's or a visitor's choice, and claiming a visitor's choices when they log in. The ledger is the [laravel-rust-privacy](https://github.com/jeffersongoncalves/laravel-rust-privacy) engine's; purposes are declared on [laravel-rust-quebec](https://github.com/jeffersongoncalves/laravel-rust-quebec).

Rust port of [jeffersongoncalves/laravel-quebec-consent](https://github.com/jeffersongoncalves/laravel-quebec-consent).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-quebec = { git = "https://github.com/jeffersongoncalves/laravel-rust-quebec" }
laravel-rust-quebec-consent = { git = "https://github.com/jeffersongoncalves/laravel-rust-quebec-consent" }
```

```rust
use laravel_rust_quebec::QuebecServiceProvider;
use laravel_rust_quebec_consent::{QuebecConsentServiceProvider, marketing};

Application::configure()
    .with_providers(|providers| {
        providers.add(QuebecServiceProvider::new().purpose("marketing", marketing()));
        providers.add(QuebecConsentServiceProvider::<User>::new()); // POST /quebec/consent, web group
    })
```

`marketing()` is the PHP package's default purpose: terms version `2026-11`, grants expire after a year. Declare your own with `laravel_rust_privacy::Purpose { version, expires_after }`; once any purpose is declared, others answer `422`.

| Env | Default | |
|---|---|---|
| `QUEBEC_CONSENT_ROUTE` | `quebec/consent` | Path of the banner endpoint |

## Usage

The banner posts the choice; a visitor without the `quebec_consent_id` cookie gets one (an anonymous id, a year):

```js
fetch('/quebec/consent', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json', 'X-CSRF-TOKEN': token },
  body: JSON.stringify({ purpose: 'marketing', granted: true }),
}); // {"purpose":"marketing","action":"granted","version":"2026-11","expires_at":"..."}
```

From code, through the engine:

```rust
use laravel_rust_quebec_consent::{claim_visitor, consent};
use laravel_rust_privacy::{ConsentSubject, Details, Subject};

let me = ConsentSubject::User(Subject::of(&user));
consent::grant(&me, "marketing", Details::from_request(&request).source("settings")).await?;
consent::has(&me, "marketing", None).await?;      // latest decision is an unexpired grant of the current version
consent::history(&me, Some("marketing")).await?;  // every decision, oldest first

// Right after a login: carry the visitor's banner choices over to the account.
claim_visitor(&request, &Subject::of(&user)).await?;
```

Records can't be updated or deleted (only their IP and user agent, to anonymize them). Errors come back as `laravel::Result`: `422` for a bad body or an undeclared purpose, `413` for a body over 16 KB.

Differences from the PHP package: the ledger table is the engine's `privacy_consent_records`, and claiming at login is a function call (`claim_visitor`) since Laravel for Rust has no login event to listen to.

## Testing

```bash
cargo test
```

On Windows, run the database tests in Docker (`rust:1`); SQLite paths on `D:\` trip the test database.

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
