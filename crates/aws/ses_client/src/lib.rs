mod invite_user;
mod send_email;
mod send_email_smtp;

use aws_sdk_sesv2 as ses;
#[allow(unused_imports)]
use mockall::automock;

#[cfg(test)]
pub use MockSesClient as Ses;
#[cfg(not(test))]
pub use SesClient as Ses;

/// Outbound delivery selected at startup.
#[derive(Clone, Debug)]
enum Transport {
    Ses(ses::Client),
    Smtp(send_email_smtp::Relay),
}

#[derive(Clone, Debug)]
pub struct SesClient {
    transport: Transport,
    invite_email: Option<String>,
    environment: String,
}

#[cfg_attr(test, automock)]
impl SesClient {
    /// Validate SMTP configuration at startup. Without SMTP settings, use SES.
    pub fn from_env(inner: ses::Client, environment: &str) -> anyhow::Result<Self> {
        let transport = match send_email_smtp::Relay::from_env()? {
            Some(relay) => Transport::Smtp(relay),
            None => Transport::Ses(inner),
        };
        Ok(Self {
            transport,
            invite_email: None,
            environment: environment.to_string(),
        })
    }

    /// Sets the invite_email
    pub fn invite_email(mut self, invite_email: &str) -> Self {
        self.invite_email = Some(invite_email.to_string());
        self
    }

    /// Sends an invitation email to the user
    #[tracing::instrument(skip(self))]
    pub async fn invite_user(&self, organization_name: &str, email: &str) -> anyhow::Result<()> {
        let Some(invite_email) = self.invite_email.clone() else {
            return Err(anyhow::anyhow!("invite_email is not set"));
        };
        let html = invite_user::build_user_invite_message(organization_name, &self.environment);
        self.deliver(
            &invite_email,
            email,
            invite_user::INVITE_USER_SUBJECT,
            &html,
        )
        .await
    }

    /// Sends an email to the user
    #[tracing::instrument(skip(self, subject, content))]
    pub async fn send_email(
        &self,
        from_email: &str,
        to_email: &str,
        subject: &str,
        content: &str,
    ) -> anyhow::Result<()> {
        self.deliver(from_email, to_email, subject, content).await
    }
}

impl SesClient {
    /// SES delivery supports native reply-to, alternative text and tracking.
    pub fn ses_transport(&self) -> Option<&ses::Client> {
        match &self.transport {
            Transport::Ses(client) => Some(client),
            Transport::Smtp(_) => None,
        }
    }

    /// Route a fully-rendered HTML email through the active transport.
    async fn deliver(
        &self,
        from_email: &str,
        to_email: &str,
        subject: &str,
        content: &str,
    ) -> anyhow::Result<()> {
        match &self.transport {
            Transport::Ses(client) => {
                send_email::send_email(client, from_email, to_email, subject, content).await
            }
            Transport::Smtp(relay) => relay.send(from_email, to_email, subject, content).await,
        }
    }
}
