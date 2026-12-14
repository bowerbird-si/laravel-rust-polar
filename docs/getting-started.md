# Getting started

Install `laravel-rust-polar` alongside Laravel for Rust 0.3:

```shellscript
cargo add laravel-rust-polar --git https://github.com/bowerbird-si/laravel-rust-polar
```

## Create checkout and customer portal sessions

Configure `PolarClient` with your organization access token (`PolarClient::new` for Production at `https://api.polar.sh`, or `PolarClient::sandbox` for `https://sandbox-api.polar.sh`):

```rust
use laravel_rust_polar::{
    CreateCheckoutRequest, CreateCustomerSessionRequest, MetadataValue, PolarClient, PolarError,
};

async fn create_sessions(token: &str) -> Result<(), PolarError> {
    let client = PolarClient::sandbox(token)?;

    let checkout = client
        .create_checkout_session(
            &CreateCheckoutRequest::single_product("product-example")
                .with_external_customer_id("user-123")
                .with_success_url("https://example.test/billing?checkout_id={CHECKOUT_ID}")
                .with_return_url("https://example.test/account")
                .with_metadata("source", MetadataValue::String("web".into())),
        )
        .await?;

    let portal = client
        .create_customer_session(
            &CreateCustomerSessionRequest::for_external_customer_id("user-123")
                .with_return_url("https://example.test/account"),
        )
        .await?;

    let _responses = (checkout.into_redirect_response()?, portal.into_redirect_response()?);
    Ok(())
}
```

`into_redirect_response()` validates that the destination is `https://` without userinfo or control characters and returns `303 See Other` with `Cache-Control: no-store`.

## Verify webhooks in Laravel for Rust

Attach `VerifyPolarWebhook` to your webhook route before any handler reads the JSON body. On success the middleware restores the exact raw body and attaches `VerifiedWebhookId`:

```rust
use std::process::ExitCode;

use laravel::Application;
use laravel::http::{Request, Response, StatusCode};
use laravel_rust_polar::{
    CreateCheckoutRequest, PolarClient, PolarWebhookEvent, PolarWebhookVerifier, VerifiedWebhookId,
    VerifyPolarWebhook,
};

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let client = PolarClient::sandbox(std::env::var("POLAR_ACCESS_TOKEN")?)?;
    let verifier = PolarWebhookVerifier::from_standard_secret(&std::env::var("POLAR_WEBHOOK_SECRET")?)?;
    let checkout = CreateCheckoutRequest::single_product(std::env::var("POLAR_PRODUCT_ID")?)
        .with_success_url("https://example.test/success?checkout_id={CHECKOUT_ID}");

    Ok(Application::configure()
        .with_routing(move |routing, _| {
            routing.routes(move |router| {
                router
                    .post("/webhooks/polar", receive_webhook)
                    .middleware(VerifyPolarWebhook::new(verifier));
                router.post("/checkout", move || {
                    let client = client.clone();
                    let checkout = checkout.clone();
                    async move { start_checkout(&client, &checkout).await }
                });
            });
        })
        .run())
}

async fn start_checkout(client: &PolarClient, checkout: &CreateCheckoutRequest) -> Response {
    match client.create_checkout_session(checkout).await {
        Ok(session) => session
            .into_redirect_response()
            .unwrap_or_else(|_| Response::new(StatusCode::BAD_GATEWAY)),
        Err(_) => Response::new(StatusCode::BAD_GATEWAY),
    }
}

async fn receive_webhook(request: Request) -> StatusCode {
    let Some(id) = request.extension::<VerifiedWebhookId>() else {
        return StatusCode::UNAUTHORIZED;
    };
    let Some(body) = request.content() else {
        return StatusCode::BAD_REQUEST;
    };
    let Ok(event) = PolarWebhookEvent::parse(body) else {
        return StatusCode::BAD_REQUEST;
    };
    let _delivery = (id.as_str(), event);
    StatusCode::NO_CONTENT
}
```

Mount checkout and customer-portal creation routes behind your application's authentication and authorization middleware. See the [compiled Laravel example](https://github.com/bowerbird-si/laravel-rust-polar/blob/main/crates/laravel-rust-polar/examples/laravel.rs) and the [security guide](security.md).
