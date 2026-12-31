# ses_client

Authentication and notifications use SES by default. SMTP_HOST selects SMTP. A new kind of email builds its HTML and
calls `Ses::send_email`; don't add a transport branch per email kind.

- `#[cfg(test)] pub use MockSesClient as Ses`: tests always get the mock, so
  the real `SesClient` can't be exercised under `cargo test`.
- Plaintext SMTP is for local capture only. Remote relays require TLS and credentials.
