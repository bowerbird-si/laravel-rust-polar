# Troubleshooting

## Webhook verification fails with `SignatureMismatch`

- Confirm you are passing the **exact raw request bytes** received over HTTP, not re-serialized JSON.
- Confirm you selected the matching secret constructor based on the scheme shown on Polar's webhook endpoint page (which depends on when the signing secret was generated or reset, not when the endpoint was created): `PolarWebhookVerifier::from_standard_secret` for Standard Webhooks `whsec_<base64>` secrets, and `PolarWebhookVerifier::from_legacy_utf8_secret` for legacy Polar secrets signed with the entire secret string verbatim as UTF-8 (including any `whsec_` prefix).
- Check whether a reverse proxy stripped or duplicated `webhook-id`, `webhook-timestamp`, or `webhook-signature` headers (`VerifyPolarWebhook` rejects duplicate auth headers).

## Webhook verification fails with `TimestampOutOfTolerance`

The default freshness window is 300 seconds inclusive in either direction. Ensure your host clock is synchronized via NTP, or adjust the window with `PolarWebhookVerifier::with_tolerance_secs`.

## `PolarError::ApiStatus` on a 3xx redirect

`PolarClient` intentionally disables HTTP redirects (`Policy::none()`) so your `Authorization: Bearer` token is never forwarded to another origin. Check that your base URL points directly to `https://api.polar.sh` (Production) or `https://sandbox-api.polar.sh` (Sandbox) without a trailing redirect path.

## `PolarError::InvalidUrl` when configuring `with_base_url`

`with_base_url` requires `https://` with a non-empty host and no userinfo, query string, or fragment. For local integration tests against a mock server on `127.0.0.1`, `[::1]`, or `localhost`, use `with_insecure_loopback_base_url`.

## `PolarError::ResponseTooLarge`

The default response body cap is 1 MiB (`1_048_576` bytes). If your API response legitimately exceeds that cap, raise it explicitly with `PolarClientBuilder::with_max_response_bytes`.
