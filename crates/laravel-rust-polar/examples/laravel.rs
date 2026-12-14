//! Laravel sandbox checkout and webhook routes.
//!
//! Set `POLAR_ACCESS_TOKEN`, `POLAR_WEBHOOK_SECRET`, and `POLAR_PRODUCT_ID` in the
//! environment. Mount the checkout action behind your application's authentication
//! and authorization when integrating it into an existing app.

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
    let redirect = match client.create_checkout_session(checkout).await {
        Ok(session) => session.into_redirect_response(),
        Err(error) => Err(error),
    };
    redirect.unwrap_or_else(|_| Response::new(StatusCode::BAD_GATEWAY))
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

    // Use id.as_str() as the key in your application's idempotency store.
    let _delivery = (id.as_str(), event);
    StatusCode::NO_CONTENT
}
