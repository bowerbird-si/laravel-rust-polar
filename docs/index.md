# laravel-rust-polar

Polar.sh REST checkout and customer-portal client, verified webhooks, and configurable subscription mapping for Laravel for Rust.

Community package, not affiliated with Laravel.

- [Getting started](getting-started.md) — install the crate, create checkout and customer portal sessions, and wire `VerifyPolarWebhook` into Laravel for Rust 0.3.
- [Cookbook](cookbook.md) — configurable `ProductTierMap` normalization, framework-free usage (`--no-default-features`), legacy secret migration, and custom client timeouts and API versions.
- [Security](security.md) — credential handling, redirect and SSRF protections, webhook replay defense, and raw-body verification requirements.
- [Troubleshooting](troubleshooting.md) — diagnosing signature mismatches, timestamp drift, blocked redirects, URL validation errors, and response limits.
