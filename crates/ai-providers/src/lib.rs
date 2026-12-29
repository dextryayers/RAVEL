//! Provider adapters for RAVEL AI.
//!
//! Network concerns are isolated behind [`ProviderTransport`]. The adapters
//! never receive raw API keys from configuration; they resolve a named secret
//! only at the transport boundary.

use ai_core::{
    AiError, AiProvider, ContextPack, ProviderCapabilities, ProviderRequest, ProviderResponse,
    TokenUsage,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use telemetry::SecretStore;

/// Provider family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// Local Ollama `/api/chat`.
    Ollama,
    /// OpenAI-compatible `/chat/completions`.
    OpenAiCompatible,
}

/// Provider settings safe to persist. The API key is a secret name only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Provider family.
    pub kind: ProviderKind,
    /// Model name.
    pub model: String,
    /// Base or full endpoint URL.
    pub endpoint: String,
    /// Secret-store name, required only for remote providers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_secret: Option<String>,
    /// Advertised context capacity.
    pub context_tokens: u32,
}

impl ProviderConfig {
    /// Validate endpoint and secret reference without exposing secret values.
    pub fn validate(&self) -> Result<(), AiError> {
        if self.model.trim().is_empty() || self.endpoint.trim().is_empty() {
            return Err(AiError::InvalidProvider(
                "model and endpoint must be non-empty".into(),
            ));
        }
        if !self.endpoint.starts_with("http://") && !self.endpoint.starts_with("https://") {
            return Err(AiError::InvalidProvider(
                "provider endpoint must use http:// or https://".into(),
            ));
        }
        if self.context_tokens == 0 {
            return Err(AiError::InvalidProvider(
                "context_tokens must be greater than zero".into(),
            ));
        }
        if self.kind == ProviderKind::OpenAiCompatible
            && self
                .api_key_secret
                .as_deref()
                .map(|name| !telemetry::is_valid_secret_name(name))
                .unwrap_or(true)
        {
            return Err(AiError::InvalidProvider(
                "OpenAI-compatible provider requires a valid api_key_secret name".into(),
            ));
        }
        Ok(())
    }
}

/// Human-readable disclosure shown before the first external send
/// (TASK-14.02.003). It reports destination, model, and context size only:
/// never evidence content and never secret values (endpoint userinfo is
/// stripped, secrets appear by name only).
pub fn disclosure_summary(config: &ProviderConfig, context: &ContextPack) -> String {
    let (provider, locality) = match config.kind {
        ProviderKind::Ollama => ("ollama", "local"),
        ProviderKind::OpenAiCompatible => ("openai-compatible", "remote"),
    };
    format!(
        "Provider: {provider} ({locality})\nDestination: {}\nModel: {}\nContext: {} evidence item(s), {} rendered bytes, truncated: {}\nSecret: resolved by name at send time only",
        endpoint_display(&config.endpoint),
        config.model,
        context.items.len(),
        context.rendered.len(),
        if context.truncated { "yes" } else { "no" },
    )
}

/// Endpoint display form with any userinfo (`user:pass@host`) stripped.
fn endpoint_display(endpoint: &str) -> String {
    let Some((scheme, rest)) = endpoint.split_once("://") else {
        return "<invalid endpoint>".into();
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    format!("{scheme}://{host}")
}

/// Reject output budgets that cannot fit inside the advertised context
/// window, before any transport call happens.
fn validate_request_budget(
    capabilities: &ProviderCapabilities,
    request: &ProviderRequest,
) -> Result<(), AiError> {
    if request.max_output_tokens == 0 || request.max_output_tokens >= capabilities.context_tokens {
        return Err(AiError::BudgetExceeded(format!(
            "max_output_tokens must be 1..{} for this provider context window",
            capabilities.context_tokens
        )));
    }
    Ok(())
}

/// Minimal HTTP seam used by both adapters.
pub trait ProviderTransport: Send + Sync {
    /// Perform a JSON POST. Implementations must enforce endpoint allowlists,
    /// timeouts, response caps, and TLS policy.
    fn post_json(
        &self,
        endpoint: &str,
        headers: &BTreeMap<String, String>,
        body: &Value,
    ) -> Result<Value, TransportError>;
    /// Perform a JSON GET for a capability probe.
    fn get_json(&self, endpoint: &str) -> Result<Value, TransportError>;
}

/// Transport failure with safe detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransportError {
    /// Safe diagnostic message.
    pub message: String,
    /// Whether retrying may succeed.
    pub retryable: bool,
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for TransportError {}

/// Ollama-compatible provider.
pub struct OllamaProvider<T> {
    config: ProviderConfig,
    transport: T,
    capabilities: ProviderCapabilities,
}

impl<T> OllamaProvider<T> {
    /// Construct a validated local provider.
    pub fn new(config: ProviderConfig, transport: T) -> Result<Self, AiError> {
        if config.kind != ProviderKind::Ollama {
            return Err(AiError::InvalidProvider(
                "OllamaProvider requires kind=ollama".into(),
            ));
        }
        config.validate()?;
        let capabilities = ProviderCapabilities {
            provider_id: "ollama".into(),
            model: config.model.clone(),
            streaming: false,
            structured_output: true,
            local: true,
            context_tokens: config.context_tokens,
        };
        Ok(Self {
            config,
            transport,
            capabilities,
        })
    }
}

impl<T: ProviderTransport> AiProvider for OllamaProvider<T> {
    fn capabilities(&self) -> &ProviderCapabilities {
        &self.capabilities
    }

    fn probe(&self) -> Result<ProviderCapabilities, AiError> {
        let endpoint = ollama_tags_endpoint(&self.config.endpoint);
        let listing = self
            .transport
            .get_json(&endpoint)
            .map_err(provider_transport_error)?;
        // A reachable server without the configured model is not a usable
        // provider; never report "connected" for an uninstalled model.
        let wanted = self.config.model.strip_suffix(":latest").unwrap_or(&self.config.model);
        let installed = listing
            .pointer("/models")
            .and_then(Value::as_array)
            .map(|models| {
                models.iter().any(|entry| {
                    entry
                        .get("name")
                        .and_then(Value::as_str)
                        .map(|name| name.strip_suffix(":latest").unwrap_or(name) == wanted)
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if !installed {
            return Err(AiError::Provider(format!(
                "Ollama model {:?} is not installed on the configured server",
                self.config.model
            )));
        }
        Ok(self.capabilities.clone())
    }

    fn complete(&self, request: &ProviderRequest) -> Result<ProviderResponse, AiError> {
        validate_request_budget(&self.capabilities, request)?;
        let body = json!({
            "model": self.config.model,
            "stream": false,
            "messages": [
                {"role": "system", "content": request.system},
                {"role": "user", "content": format!("{}\n\n{}", request.context.rendered, request.user)}
            ],
            "options": {"num_predict": request.max_output_tokens}
        });
        let output = self
            .transport
            .post_json(&self.config.endpoint, &BTreeMap::new(), &body)
            .map_err(provider_transport_error)?;
        let text = output
            .pointer("/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| AiError::Provider("Ollama response omitted message.content".into()))?;
        Ok(ProviderResponse {
            text: text.into(),
            usage: Some(TokenUsage {
                input_tokens: output
                    .get("prompt_eval_count")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32,
                output_tokens: output
                    .get("eval_count")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32,
            }),
            capabilities: self.capabilities.clone(),
        })
    }
}

/// OpenAI-compatible chat-completions provider.
pub struct OpenAiCompatibleProvider<T, S> {
    config: ProviderConfig,
    transport: T,
    secrets: S,
    capabilities: ProviderCapabilities,
}

impl<T, S> OpenAiCompatibleProvider<T, S>
where
    S: SecretStore,
{
    /// Construct a validated provider with an injected secret store.
    pub fn new(config: ProviderConfig, transport: T, secrets: S) -> Result<Self, AiError> {
        if config.kind != ProviderKind::OpenAiCompatible {
            return Err(AiError::InvalidProvider(
                "OpenAiCompatibleProvider requires kind=open_ai_compatible".into(),
            ));
        }
        config.validate()?;
        let capabilities = ProviderCapabilities {
            provider_id: "openai_compatible".into(),
            model: config.model.clone(),
            streaming: false,
            structured_output: true,
            local: false,
            context_tokens: config.context_tokens,
        };
        Ok(Self {
            config,
            transport,
            secrets,
            capabilities,
        })
    }
}

impl<T, S> AiProvider for OpenAiCompatibleProvider<T, S>
where
    T: ProviderTransport,
    S: SecretStore,
{
    fn capabilities(&self) -> &ProviderCapabilities {
        &self.capabilities
    }

    fn probe(&self) -> Result<ProviderCapabilities, AiError> {
        let listing = self
            .transport
            .get_json(&models_endpoint(&self.config.endpoint))
            .map_err(provider_transport_error)?;
        let listed = listing
            .pointer("/data")
            .and_then(Value::as_array)
            .map(|models| {
                models.iter().any(|entry| {
                    entry.get("id").and_then(Value::as_str) == Some(self.config.model.as_str())
                })
            })
            .unwrap_or(false);
        if !listed {
            return Err(AiError::Provider(format!(
                "model {:?} is not listed by the configured compatible endpoint",
                self.config.model
            )));
        }
        Ok(self.capabilities.clone())
    }

    fn complete(&self, request: &ProviderRequest) -> Result<ProviderResponse, AiError> {
        validate_request_budget(&self.capabilities, request)?;
        let secret_name = self
            .config
            .api_key_secret
            .as_deref()
            .ok_or_else(|| AiError::InvalidProvider("missing API key secret name".into()))?;
        let secret = self
            .secrets
            .get(secret_name)
            .filter(|secret| !secret.is_empty())
            .ok_or_else(|| AiError::InvalidProvider("configured API key secret is unavailable".into()))?;
        let mut headers = BTreeMap::new();
        headers.insert("authorization".into(), format!("Bearer {}", secret.expose()));
        headers.insert("content-type".into(), "application/json".into());
        let body = json!({
            "model": self.config.model,
            "stream": false,
            "messages": [
                {"role": "system", "content": request.system},
                {"role": "user", "content": format!("{}\n\n{}", request.context.rendered, request.user)}
            ],
            "max_tokens": request.max_output_tokens
        });
        let output = self
            .transport
            .post_json(&chat_endpoint(&self.config.endpoint), &headers, &body)
            .map_err(provider_transport_error)?;
        let text = output
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| AiError::Provider("compatible response omitted choices[0].message.content".into()))?;
        Ok(ProviderResponse {
            text: text.into(),
            usage: Some(TokenUsage {
                input_tokens: output
                    .pointer("/usage/prompt_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32,
                output_tokens: output
                    .pointer("/usage/completion_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32,
            }),
            capabilities: self.capabilities.clone(),
        })
    }
}

fn provider_transport_error(error: TransportError) -> AiError {
    AiError::Provider(error.message)
}

fn ollama_tags_endpoint(endpoint: &str) -> String {
    if endpoint.ends_with("/api/chat") {
        endpoint.trim_end_matches("/api/chat").to_string() + "/api/tags"
    } else {
        endpoint.trim_end_matches('/').to_string() + "/api/tags"
    }
}

fn models_endpoint(endpoint: &str) -> String {
    if endpoint.ends_with("/chat/completions") {
        endpoint.trim_end_matches("/chat/completions").to_string() + "/models"
    } else {
        endpoint.trim_end_matches('/').to_string() + "/models"
    }
}

fn chat_endpoint(endpoint: &str) -> String {
    if endpoint.ends_with("/chat/completions") {
        endpoint.into()
    } else {
        endpoint.trim_end_matches('/').to_string() + "/v1/chat/completions"
    }
}

/// A transport implementation used when the host has not installed an HTTP
/// client. It fails explicitly instead of pretending the provider is online.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnconfiguredTransport;

impl ProviderTransport for UnconfiguredTransport {
    fn post_json(
        &self,
        _endpoint: &str,
        _headers: &BTreeMap<String, String>,
        _body: &Value,
    ) -> Result<Value, TransportError> {
        Err(TransportError {
            message: "no HTTP transport configured for this build".into(),
            retryable: false,
        })
    }
    fn get_json(&self, _endpoint: &str) -> Result<Value, TransportError> {
        Err(TransportError {
            message: "no HTTP transport configured for this build".into(),
            retryable: false,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use ai_core::{ContextPack, EvidenceItem, EvidenceLocator, EvidenceTrust};
    use shared_types::{Confidence, FactMeta, Provenance};
    use std::sync::{Arc, Mutex};
    use telemetry::MemorySecretStore;

    #[derive(Clone)]
    struct FakeTransport {
        response: Value,
        get_response: Value,
        calls: Arc<Mutex<Vec<(String, BTreeMap<String, String>, Value)>>>,
    }

    impl ProviderTransport for FakeTransport {
        fn post_json(
            &self,
            endpoint: &str,
            headers: &BTreeMap<String, String>,
            body: &Value,
        ) -> Result<Value, TransportError> {
            self.calls
                .lock()
                .expect("calls")
                .push((endpoint.into(), headers.clone(), body.clone()));
            Ok(self.response.clone())
        }
        fn get_json(&self, _endpoint: &str) -> Result<Value, TransportError> {
            Ok(self.get_response.clone())
        }
    }

    fn request() -> ProviderRequest {
        let item = EvidenceItem {
            id: "ev-1".into(),
            kind: "symbol".into(),
            locator: EvidenceLocator::Address {
                image_id: "image".into(),
                rva: "0x1000".into(),
            },
            content: "main".into(),
            meta: FactMeta::new(
                Provenance::Parser {
                    format: "elf".into(),
                    version: "1".into(),
                },
                Confidence::Confirmed,
                "fixture",
            ),
            trust: EvidenceTrust::FirstParty,
        };
        ProviderRequest {
            system: "cite evidence".into(),
            user: "explain".into(),
            context: ContextPack::build([item], 1024).expect("context"),
            response_format: ai_core::ResponseFormat::Text,
            max_output_tokens: 64,
        }
    }

    #[test]
    fn ollama_probe_requires_the_configured_model_to_be_installed() {
        let transport = FakeTransport {
            response: json!({}),
            get_response: json!({"models": [{"name": "other-model:latest"}]}),
            calls: Arc::new(Mutex::new(Vec::new())),
        };
        let provider = OllamaProvider::new(
            ProviderConfig {
                kind: ProviderKind::Ollama,
                model: "llama3".into(),
                endpoint: "http://127.0.0.1:11434/api/chat".into(),
                api_key_secret: None,
                context_tokens: 4096,
            },
            transport,
        )
        .expect("provider");
        assert!(provider.probe().is_err(), "missing model must not probe as connected");
    }

    #[test]
    fn ollama_probe_accepts_default_latest_tag_of_configured_model() {
        let transport = FakeTransport {
            response: json!({}),
            get_response: json!({"models": [{"name": "llama3:latest"}]}),
            calls: Arc::new(Mutex::new(Vec::new())),
        };
        let provider = OllamaProvider::new(
            ProviderConfig {
                kind: ProviderKind::Ollama,
                model: "llama3".into(),
                endpoint: "http://127.0.0.1:11434/api/chat".into(),
                api_key_secret: None,
                context_tokens: 4096,
            },
            transport,
        )
        .expect("provider");
        assert!(provider.probe().is_ok());
    }

    #[test]
    fn openai_probe_requires_the_configured_model_to_be_listed() {
        let transport = FakeTransport {
            response: json!({}),
            get_response: json!({"data": [{"id": "someone-else"}]}),
            calls: Arc::new(Mutex::new(Vec::new())),
        };
        let provider = OpenAiCompatibleProvider::new(
            ProviderConfig {
                kind: ProviderKind::OpenAiCompatible,
                model: "compatible-model".into(),
                endpoint: "https://example.invalid".into(),
                api_key_secret: Some("OPENAI_KEY".into()),
                context_tokens: 4096,
            },
            transport,
            MemorySecretStore::new(),
        )
        .expect("provider");
        assert!(provider.probe().is_err(), "unlisted model must not probe as connected");
    }

    #[test]
    fn complete_rejects_output_budget_without_room_for_input_before_transport() {
        let transport = FakeTransport {
            response: json!({"message": {"content": "answer"}}),
            get_response: json!({}),
            calls: Arc::new(Mutex::new(Vec::new())),
        };
        let calls = transport.calls.clone();
        let provider = OllamaProvider::new(
            ProviderConfig {
                kind: ProviderKind::Ollama,
                model: "llama3".into(),
                endpoint: "http://127.0.0.1:11434/api/chat".into(),
                api_key_secret: None,
                context_tokens: 128,
            },
            transport,
        )
        .expect("provider");
        let mut oversized = request();
        oversized.max_output_tokens = 128;
        assert!(provider.complete(&oversized).is_err());
        assert!(calls.lock().expect("calls").is_empty(), "transport must not be called");
    }

    #[test]
    fn disclosure_summary_excludes_evidence_content_and_secrets() {
        let item_request = request();
        let summary = disclosure_summary(
            &ProviderConfig {
                kind: ProviderKind::OpenAiCompatible,
                model: "compatible-model".into(),
                endpoint: "https://user:pass@example.invalid:8443/v1".into(),
                api_key_secret: Some("OPENAI_KEY".into()),
                context_tokens: 4096,
            },
            &item_request.context,
        );
        assert!(summary.contains("compatible-model"));
        assert!(summary.contains("example.invalid:8443"));
        assert!(!summary.contains("user:pass"), "endpoint userinfo must be redacted: {summary}");
        assert!(!summary.contains("secret-value"));
        assert!(summary.contains("1 evidence item"), "{summary}");
    }

    #[test]
    fn ollama_adapter_maps_chat_response_and_usage() {
        let transport = FakeTransport {
            response: json!({
                "message": {"content": "answer"},
                "prompt_eval_count": 12,
                "eval_count": 8
            }),
            get_response: json!({}),
            calls: Arc::new(Mutex::new(Vec::new())),
        };
        let provider = OllamaProvider::new(
            ProviderConfig {
                kind: ProviderKind::Ollama,
                model: "llama3".into(),
                endpoint: "http://127.0.0.1:11434/api/chat".into(),
                api_key_secret: None,
                context_tokens: 4096,
            },
            transport,
        )
        .expect("provider");
        let response = provider.complete(&request()).expect("response");
        assert_eq!(response.text, "answer");
        assert_eq!(response.usage.expect("usage").output_tokens, 8);
    }

    #[test]
    fn remote_adapter_resolves_secret_only_at_call_boundary() {
        let store = MemorySecretStore::new();
        store.set("OPENAI_KEY", "secret-value").expect("secret");
        let transport = FakeTransport {
            response: json!({"choices": [{"message": {"content": "answer"}}]}),
            get_response: json!({}),
            calls: Arc::new(Mutex::new(Vec::new())),
        };
        let calls = transport.calls.clone();
        let provider = OpenAiCompatibleProvider::new(
            ProviderConfig {
                kind: ProviderKind::OpenAiCompatible,
                model: "compatible-model".into(),
                endpoint: "https://example.invalid".into(),
                api_key_secret: Some("OPENAI_KEY".into()),
                context_tokens: 4096,
            },
            transport,
            store,
        )
        .expect("provider");
        let response = provider.complete(&request()).expect("response");
        assert_eq!(response.text, "answer");
        assert_eq!(
            calls.lock().expect("calls")[0].1.get("authorization"),
            Some(&"Bearer secret-value".to_string())
        );
    }
}
