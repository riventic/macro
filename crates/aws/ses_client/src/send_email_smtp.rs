//! SMTP delivery to the local sink or an authenticated submission server.

use anyhow::{Context, Result, bail};
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use macro_env_var::optional_read_env_var as setting;

#[derive(Clone, Debug)]
pub(super) struct Relay {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
    sender: Option<lettre::Address>,
}

impl Relay {
    pub(super) fn from_env() -> Result<Option<Self>> {
        Self::configure(
            setting("SMTP_HOST")?,
            setting("SMTP_PORT")?,
            setting("SMTP_USERNAME")?,
            setting("SMTP_PASSWORD")?,
        )
    }

    fn configure(
        host: Option<String>,
        port: Option<String>,
        username: Option<String>,
        password: Option<String>,
    ) -> Result<Option<Self>> {
        let Some(host) = host else {
            if port.is_some() || username.is_some() || password.is_some() {
                bail!("SMTP settings require SMTP_HOST");
            }
            return Ok(None);
        };
        let port = port
            .as_deref()
            .map(str::parse::<std::num::NonZeroU16>)
            .transpose()
            .context("invalid SMTP_PORT")?
            .map(u16::from);
        type Mailer = AsyncSmtpTransport<Tokio1Executor>;
        let (builder, sender) = match (username, password) {
            (None, None)
                if matches!(host.as_str(), "mailpit" | "localhost" | "127.0.0.1" | "::1") =>
            {
                (
                    Mailer::builder_dangerous(&host).port(port.unwrap_or(1025)),
                    None,
                )
            }
            (Some(user), Some(password))
                if !password.trim().is_empty() && !host.trim().is_empty() =>
            {
                let address = user
                    .parse()
                    .context("SMTP_USERNAME must be the sender address")?;
                let builder = match port {
                    Some(465) => Mailer::relay(&host)?,
                    _ => Mailer::starttls_relay(&host)?.port(port.unwrap_or(587)),
                };
                (
                    builder.credentials(Credentials::new(user, password)),
                    Some(address),
                )
            }
            _ => bail!(
                "SMTP requires a host and both SMTP_USERNAME and SMTP_PASSWORD outside the local sink"
            ),
        };
        Ok(Some(Self {
            mailer: builder.build(),
            sender,
        }))
    }

    pub(super) async fn send(
        &self,
        from_email: &str,
        to_email: &str,
        subject: &str,
        content: &str,
    ) -> Result<()> {
        let mut from = mailbox(from_email).context("parsing from address")?;
        if let Some(address) = &self.sender {
            from.email = address.clone();
        }
        let to = mailbox(to_email).context("parsing to address")?;
        let email = Message::builder()
            .from(from)
            .to(to)
            .subject(subject)
            .header(ContentType::TEXT_HTML)
            .body(content.to_string())
            .context("building SMTP message")?;
        self.mailer.send(email).await.context("sending via SMTP")?;
        Ok(())
    }
}

/// Parse `address` or `"Name" <address>`.
fn mailbox(email: &str) -> Result<Mailbox> {
    email
        .parse()
        .with_context(|| format!("invalid email '{email}'"))
}

#[cfg(test)]
mod test {
    use super::{Relay, mailbox};

    #[test]
    fn only_the_local_sink_allows_plaintext() -> anyhow::Result<()> {
        let host = || Some("smtp.example.com".to_owned());
        let user = || Some("sender@example.com".to_owned());
        let password = || Some("test-value".to_owned());
        assert!(Relay::configure(None, None, None, None)?.is_none());
        assert!(Relay::configure(Some("mailpit".into()), None, None, None)?.is_some());
        assert!(Relay::configure(host(), None, None, None).is_err());
        assert!(Relay::configure(None, None, user(), password()).is_err());
        assert!(Relay::configure(host(), None, user(), None).is_err());
        assert!(Relay::configure(host(), None, None, password()).is_err());
        assert!(Relay::configure(host(), Some("0".into()), user(), password()).is_err());
        for port in ["465", "587"] {
            let relay = Relay::configure(host(), Some(port.into()), user(), password())?
                .expect("authenticated relay");
            assert_eq!(relay.sender.as_ref().map(ToString::to_string), user());
            assert!(!format!("{relay:?}").contains("test-value"));
        }
        Ok(())
    }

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
