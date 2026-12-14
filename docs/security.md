# Security

`laravel-rust-polar` handles billing API tokens, pre-authenticated customer portal links, and webhook authenticity checks. Follow these practices in production:

## API credentials and transport

- Keep `POLAR_ACCESS_TOKEN` in your secret manager or environment. Never log tokens, `CheckoutSession.client_secret`, `CustomerSession.token`, or `CustomerSession.customer_portal_url` (their `Debug` implementations redact sensitive fields).
- Use `PolarClient::new` (Production) or `PolarClient::sandbox` (Sandbox). Only use `with_base_url` with a trusted `https://` origin; `with_insecure_loopback_base_url` is strictly for local loopback testing.
- `PolarClient` disables HTTP redirects (`Policy::none()`) so your Bearer token is never forwarded to another host, and caps response body reads (default 1 MiB).
- Mount your checkout and customer-portal creation routes behind your application's authentication and authorization checks so users can only open billing sessions for their own account.

## Webhook authentication and replay protection

- Always verify webhooks on the **raw request bytes** before parsing JSON: use `VerifyPolarWebhook` in Laravel routes or `PolarWebhookVerifier::verify_and_parse` outside Laravel.
- Use `PolarWebhookVerifier::from_standard_secret` when Polar's webhook endpoint page indicates a Standard Webhooks `whsec_<base64>` secret (secrets generated or reset on or after September 8, 2026), and `from_legacy_utf8_secret` only for legacy Polar secrets that sign with the entire secret string verbatim as UTF-8 bytes (including any `whsec_` prefix). Generate distinct random high-entropy secrets per endpoint.
- Deduplicate verified deliveries using `VerifiedWebhookId` (or the `webhook-id` header) scoped per endpoint in an atomic store before updating subscriptions. Retain processed IDs for at least the longer of Polar's retry horizon and the signature freshness window (including allowed future clock skew).
- Delivery-ID deduplication prevents processing the same delivery twice, but webhook deliveries can still arrive out of order. Guard subscription state transitions by comparing event timestamps (or reconciling against the current subscription state in Polar) before applying updates.
- `VerifyPolarWebhook` runs as route middleware on JSON webhook endpoints. If your application also receives signed form or multipart payloads, disable Laravel's global `SpoofMethods` middleware (`middleware.remove::<laravel::http::middleware::SpoofMethods>()`) so the request body is not consumed before verification.

See the [threat model](https://github.com/bowerbird-si/laravel-rust-polar/blob/main/design/threat-model.md) and the [cookbook](cookbook.md) for rotation and idempotency patterns.
