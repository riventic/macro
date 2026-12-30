//! SMTP delivery for local mode. Sends to a plaintext SMTP sink (Mailpit) so
//! local email flows are inspectable without SES or real credentials.

use anyhow::{Context, Result};
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// Send an HTML email over plaintext SMTP (no TLS/auth — Mailpit accepts any).
pub async fn send_email_smtp(
    host: &str,
    port: u16,
    from_email: &str,
    to_email: &str,
    subject: &str,
    content: &str,
) -> Result<()> {
    let from = mailbox(from_email).context("parsing from address")?;
    let to = mailbox(to_email).context("parsing to address")?;

    let email = Message::builder()
        .from(from)
        .to(to)
        .subject(subject)
        .header(ContentType::TEXT_HTML)
        .body(content.to_string())
        .context("building SMTP message")?;

    let mailer: AsyncSmtpTransport<Tokio1Executor> =
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
            .port(port)
            .build();

    mailer.send(email).await.context("sending via SMTP")?;
    Ok(())
}

/// Parse `address` or `"Name" <address>`.
fn mailbox(email: &str) -> Result<Mailbox> {
    email
        .parse()
        .with_context(|| format!("invalid email '{email}'"))
}

#[cfg(test)]
mod test {
    use super::mailbox;

    #[test]
    fn mailbox_accepts_a_bare_and_a_named_address() {
        let bare = mailbox("no-reply@example.com").unwrap();
        assert_eq!(
            (bare.name, bare.email.to_string()),
            (None, "no-reply@example.com".into())
        );

        let named = mailbox("\"Ada (via Macro)\" <no-reply@example.com>").unwrap();
        assert_eq!(named.name.as_deref(), Some("Ada (via Macro)"));
        assert_eq!(named.email.to_string(), "no-reply@example.com");
    }
}
