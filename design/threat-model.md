# Threat Model: `laravel-rust-polar`

## Assets and trust boundaries

1. **Polar organization access token (`Authorization: Bearer`)** — grants API privileges over checkout and customer portal sessions. Must never leak into `Debug` output, logs, error strings, or third-party hosts via redirects or untrusted base URLs.
2. **Customer portal session token & URL (`CustomerSession.token`, `customer_portal_url`) and checkout `client_secret`** — grant pre-authenticated access to a customer's billing portal or checkout session. Must be redacted from `Debug` output and never cached by browsers or proxies (`Cache-Control: no-store`, sensitive `Location` header).
3. **Webhook signing secret** — authenticates Polar deliveries. Untrusted HTTP requests cross the network boundary into `VerifyPolarWebhook` or `PolarWebhookVerifier::verify_and_parse`.
4. **Upstream API responses and incoming webhook bodies** — untrusted bytes that could be oversized, malformed JSON, or unexpected event types.

## Threats and mitigations

| Threat | Mitigation in crate | Application responsibility |
|---|---|---|
| **Bearer token leakage on HTTP redirect** | `PolarClient` configures `reqwest::redirect::Policy::none()`. Any 3xx response fails as `PolarError::ApiStatus`. | Do not manually retry redirects with the Polar Bearer token. |
| **Plaintext token transmission / SSRF via base URL** | `with_base_url` requires `https://` with non-empty host and rejects userinfo, query, and fragment. `with_insecure_loopback_base_url` restricts `http://` strictly to `127.0.0.1`, `[::1]`, or `localhost` and disables proxies (`no_proxy`). | Do not pass untrusted user input to `with_base_url` or `with_insecure_loopback_base_url`. |
| **Header injection via config values** | Access token and optional `Polar-Version` are validated to reject blanks and control characters before building default headers; the `Authorization` header is marked sensitive. | Load secrets from a secret manager or environment variables, never user input. |
| **Credential leakage in logs/traces** | Custom `Debug` implementations on `PolarClient`, `PolarClientBuilder`, `CheckoutSession`, `CustomerSession`, and `PolarWebhookVerifier` redact secrets. `PolarError` never embeds raw tokens or upstream response bodies. | Do not log `CheckoutSession.client_secret`, `CustomerSession.token`, or `CustomerSession.customer_portal_url`. |
| **Memory exhaustion from huge responses or webhooks** | `PolarClient` streams response chunks incrementally against `max_response_bytes` (default 1 MiB). `VerifyPolarWebhook` enforces `laravel-rust-webhooks`' bounded streaming body cap (default 1 MiB) before HMAC verification. | Keep body caps tight for your endpoints; configure upstream proxy/body limits too. |
| **Webhook forgery & replay** | Constant-time HMAC-SHA256 verification and inclusive timestamp freshness window (default 300 s) delegated to `laravel-rust-webhooks`. `verify_and_parse` authenticates raw bytes before parsing JSON. Duplicate auth headers are rejected by `VerifyPolarWebhook`. | Store `(endpoint, VerifiedWebhookId)` atomically in your application's idempotency store before applying billing changes; retain claims for at least the longer of Polar's retry window and the signature freshness window (including future skew). |
| **Ambiguous webhook secret encoding** | Explicit `from_standard_secret` (`whsec_<base64>`) vs `from_legacy_utf8_secret` (literal UTF-8 bytes) with no silent cross-mode fallback. | Use distinct random high-entropy secrets per endpoint and migrate legacy secrets to `whsec_<base64>` when rotating. |
| **Open redirect / insecure redirect / caching of portal links** | `into_redirect_response` validates `https://` without userinfo or control characters, marks `Location` sensitive, and sets `303 See Other` with `Cache-Control: no-store`. | Only invoke redirect helpers on sessions returned directly by `PolarClient`, and protect checkout/portal routes with your application's authentication and authorization. |
| **Untrusted JSON / parser panics** | `#![forbid(unsafe_code)]`, denied `unwrap`/`expect` in library code, strict typed decoding, and three libFuzzer targets (`verify_and_parse`, `normalize_subscription`, `api_responses`) seeded with 18 committed corpus inputs. | Handle `PolarError` without panicking; treat `SubscriptionStatus::Unknown` conservatively. |

## Fuzzing

The `fuzz/` workspace (excluded from the root workspace) provides three libFuzzer targets with committed synthetic corpora under `fuzz/corpus/`:
- `verify_and_parse` — exercises Standard Webhooks and legacy UTF-8 verification + JSON envelope parsing.
- `normalize_subscription` — exercises `PolarWebhookEvent::parse`, `as_subscription`, and `ProductTierMap::normalize_subscription`.
- `api_responses` — exercises `CheckoutSession` and `CustomerSession` JSON deserialization and HTTPS redirect URL validation.
