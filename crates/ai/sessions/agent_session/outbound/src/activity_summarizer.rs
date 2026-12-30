//! Nemotron-backed activity summaries: the live status line over a running
//! session's tool calls.
//!
//! A failed or rate-limited call degrades to no line: viewers keep the label
//! their client derives from the fold itself, and the next call retries.

use agent_loop::{Message, complete_with_history_and_params};
use agent_session_core::activity_summary::{ActivityDigest, ActivitySummarizer};
use std::sync::Arc;
use {ai_usage_core::UsageContext, ai_usage_core::UsageRecorder};

/// Upstream's model: fast and cheap; already serving Command K's extraction.
const DEFAULT_ACTIVITY_SUMMARY_MODEL: &str = "fireworks/nemotron-lightning-3p5-30b-a3b";
const ACTIVITY_SUMMARY_SYSTEM_PROMPT: &str = include_str!("activity_summarizer_prompt.md");
/// Longest line kept, in characters; the prompt asks for far less.
const MAX_SUMMARY_CHARS: usize = 60;

/// Routing id of the summary model: `ACTIVITY_SUMMARY_MODEL` when set (e.g.
/// `melious/<id>`), else `DEFAULT_ACTIVITY_SUMMARY_MODEL`. Read once. The id must
/// route: an unroutable one falls back to the default model without an error, so the
/// host checks it at start.
#[must_use]
pub fn activity_summary_model() -> &'static str {
    static MODEL: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        std::env::var("ACTIVITY_SUMMARY_MODEL")
            .ok()
            .filter(|model| !model.is_empty())
            .unwrap_or_else(|| DEFAULT_ACTIVITY_SUMMARY_MODEL.to_owned())
    });
    &MODEL
}

/// Summarizes with [`activity_summary_model`], recording usage through `recorder`.
#[derive(Clone)]
pub struct NemotronActivitySummarizer {
    recorder: Arc<dyn UsageRecorder>,
}

impl NemotronActivitySummarizer {
    /// Build a summarizer that records model usage through `recorder`.
    #[must_use]
    pub fn new(recorder: Arc<dyn UsageRecorder>) -> Self {
        Self { recorder }
    }
}

impl ActivitySummarizer for NemotronActivitySummarizer {
    #[tracing::instrument(
        name = "agent.session.activity_summary.complete",
        skip_all,
        err,
        fields(gen_ai.request.model = activity_summary_model())
    )]
    async fn summarize(
        &self,
        usage: UsageContext,
        previous: Option<&str>,
        digest: &ActivityDigest,
    ) -> Result<Option<String>, rootcause::Report> {
        let input = serde_json::json!({
            "previous": previous,
            "steps": digest.steps,
        });
        let response = complete_with_history_and_params(
            activity_summary_model(),
            ACTIVITY_SUMMARY_SYSTEM_PROMPT,
            vec![Message::user(input.to_string())],
            Some(serde_json::json!({
                "reasoning_effort": "none",
                "temperature": 0,
                "max_tokens": 24,
            })),
            self.recorder.as_ref(),
            usage,
        )
        .await
        .map_err(|error| rootcause::report!(error))?;
        Ok(clean_summary(&response))
    }
}

fn clean_summary(raw: &str) -> Option<String> {
    let line = raw.lines().find(|line| !line.trim().is_empty())?;
    let line = line.trim().trim_matches(['"', '\'']).trim();
    // The line is a status, not a tally: a trailing count the model adds goes.
    let line = lazy_regex::regex_replace!(r"\s*\(\d+\)\s*(…|\.\.\.)?$", line, "$1");
    if !line.chars().any(char::is_alphanumeric) {
        return None;
    }

    Some(line.chars().take(MAX_SUMMARY_CHARS).collect())
}

#[cfg(test)]
mod test;
