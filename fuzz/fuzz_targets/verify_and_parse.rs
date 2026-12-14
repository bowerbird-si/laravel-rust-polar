#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_polar::{PolarError, PolarWebhookVerifier};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    const ID: &str = "msg_example";
    const TIME: i64 = 1_750_000_000;
    const STAMP: &str = "1750000000";

    let verifiers = [
        PolarWebhookVerifier::from_standard_secret("whsec_ZXhhbXBsZS1rZXk=").expect("fixed synthetic key"),
        PolarWebhookVerifier::from_legacy_utf8_secret("whsec_legacy_example_key")
            .expect("fixed legacy key"),
    ];

    for verifier in &verifiers {
        let signature = verifier.sign(ID, TIME, input).expect("fixed delivery ID");
        let _ = verifier.verify_and_parse(ID, STAMP, &signature, input, TIME);
        assert!(matches!(
            verifier.verify_and_parse("msg_other", STAMP, &signature, input, TIME),
            Err(PolarError::Webhook(_))
        ));
    }

    let mut fields = input.splitn(4, |&byte| byte == b'\n');
    if let (Some(id), Some(stamp), Some(signatures), Some(body)) =
        (fields.next(), fields.next(), fields.next(), fields.next())
        && let (Ok(id), Ok(stamp), Ok(signatures)) = (
            std::str::from_utf8(id),
            std::str::from_utf8(stamp),
            std::str::from_utf8(signatures),
        )
    {
        for verifier in &verifiers {
            let _ = verifier.verify_and_parse(id, stamp, signatures, body, TIME);
        }
    }
});
