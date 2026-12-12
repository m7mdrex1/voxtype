use base64::{engine::general_purpose::STANDARD as B64, Engine};
use reqwest::Client;
use serde_json::{json, Value};
use std::time::Duration;

use crate::config::{AppConfig, DEFAULT_MODEL};

const API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";

fn model_id(cfg: &AppConfig) -> &str {
    let name = cfg.model_name.trim();
    if name.is_empty() {
        DEFAULT_MODEL
    } else {
        name.strip_prefix("models/").unwrap_or(name)
    }
}

fn tone_instruction(tone: &str) -> &'static str {
    match tone {
        "professional" => {
            "Tone: Polished, clear, and professional — suitable for business emails, Slack, and documents."
        }
        "coding" => {
            "Tone: Technical and developer-focused. Format code identifiers, CLI commands, file paths, and API names accurately."
        }
        "verbatim" => {
            "Tone: Faithful transcription. Keep the speaker's exact wording closely, only fixing punctuation and removing noise."
        }
        _ => {
            "Tone: Natural and conversational, yet crisp, clear, and well-punctuated."
        }
    }
}

pub fn build_dictation_prompt(cfg: &AppConfig) -> String {
    let lang = cfg.effective_language_instruction();
    let tone = tone_instruction(&cfg.tone_mode);
    let dict: Vec<&str> = cfg
        .custom_dictionary
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let dict_line = if dict.is_empty() {
        String::new()
    } else {
        format!(
            "\n- Custom Dictionary (use exact spelling/casing): {}",
            dict.join(", ")
        )
    };

    format!(
        "You are VoxType, an instant AI voice dictation editor. Listen to the audio and output ONLY the final, polished, ready-to-paste text.\n\
         Rules:\n\
         - Language & Script: {lang}\n\
         - {tone}\n\
         - Strip filler words, stutters, false starts, and repetitions in any language (e.g. 'um', 'uh', 'يعني', 'آآ').\n\
         - Resolve mid-sentence self-corrections automatically (e.g. 'meet at 5... actually 6' -> output only the final intended meaning).\n\
         - Auto-format punctuation, paragraphs, and spoken bullet/numbered lists cleanly.{dict_line}\n\
         - Output ONLY the final text with zero commentary, greetings, or surrounding quotes. If silent/unintelligible, output empty text."
    )
}

pub fn build_voice_edit_prompt(cfg: &AppConfig) -> String {
    let lang = cfg.effective_language_instruction();
    let tone = tone_instruction(&cfg.tone_mode);
    let dict: Vec<&str> = cfg
        .custom_dictionary
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let dict_line = if dict.is_empty() {
        String::new()
    } else {
        format!("\n- Custom Dictionary: {}", dict.join(", "))
    };

    format!(
        "You are VoxType in Speak-to-Edit mode. Apply the user's spoken audio instruction to their highlighted text.\n\
         Rules:\n\
         - Follow the spoken instruction precisely (translate, rewrite, fix grammar, summarize, etc.).\n\
         - Language & Script: {lang}\n\
         - Default style if unspecified: {tone}{dict_line}\n\
         - Output ONLY the final edited replacement text ready to paste over the selection. No preambles or commentary."
    )
}

fn build_generation_config(model: &str, max_tokens: u32) -> Value {
    let lower = model.to_lowercase();
    if lower.contains("flash-lite") {
        // gemini-3.5-flash-lite / gemini-flash-lite-latest: minimal thinking for lowest latency
        json!({
            "maxOutputTokens": max_tokens,
            "thinkingConfig": {
                "thinkingLevel": "MINIMAL"
            }
        })
    } else if lower.contains("gemini-3") || lower.contains("gemini-4") || lower.contains("latest") {
        // gemini-3.8-flash / gemini-flash-latest: LOW thinking for fast response
        json!({
            "temperature": 0.2,
            "maxOutputTokens": max_tokens,
            "thinkingConfig": {
                "thinkingLevel": "LOW"
            }
        })
    } else {
        // Legacy 2.x models
        json!({
            "temperature": 0.2,
            "maxOutputTokens": max_tokens,
            "thinkingConfig": {
                "thinkingBudget": 0
            }
        })
    }
}

pub struct GeminiClient {
    http: Client,
}

impl GeminiClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(4)
            .tcp_nodelay(true)
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build HTTP client");
        Self { http }
    }

    /// Pre-warms TCP + TLS + HTTP/2 connection to Google's API while the user is speaking,
    /// eliminating ~200-400ms of connection setup latency when recording ends.
    pub fn prewarm(&self) {
        let http = self.http.clone();
        tauri::async_runtime::spawn(async move {
            let _ = http
                .head("https://generativelanguage.googleapis.com/")
                .timeout(Duration::from_secs(3))
                .send()
                .await;
        });
    }

    pub async fn polish_dictation(
        &self,
        cfg: &AppConfig,
        wav_bytes: &[u8],
    ) -> Result<String, String> {
        let api_key = cfg.resolved_api_key();
        if api_key.is_empty() {
            return Err("GEMINI_API_KEY is not set. Open VoxType Settings.".into());
        }
        let model = model_id(cfg);

        let audio_b64 = B64.encode(wav_bytes);
        let body = json!({
            "systemInstruction": {
                "parts": [{ "text": build_dictation_prompt(cfg) }]
            },
            "contents": [{
                "role": "user",
                "parts": [
                    {
                        "inlineData": {
                            "mimeType": "audio/wav",
                            "data": audio_b64
                        }
                    },
                    { "text": "Transcribe and polish this voice dictation." }
                ]
            }],
            "generationConfig": build_generation_config(model, 2048)
        });

        self.send_generate(&api_key, model, body).await
    }

    pub async fn edit_selected_text(
        &self,
        cfg: &AppConfig,
        selected_text: &str,
        wav_bytes: &[u8],
    ) -> Result<String, String> {
        let api_key = cfg.resolved_api_key();
        if api_key.is_empty() {
            return Err("GEMINI_API_KEY is not set. Open VoxType Settings.".into());
        }
        let model = model_id(cfg);

        let audio_b64 = B64.encode(wav_bytes);
        let prompt = format!(
            "Selected text:\n<selected_text>\n{selected_text}\n</selected_text>\n\n\
             Apply the spoken audio instruction and output ONLY the replacement text."
        );

        let body = json!({
            "systemInstruction": {
                "parts": [{ "text": build_voice_edit_prompt(cfg) }]
            },
            "contents": [{
                "role": "user",
                "parts": [
                    {
                        "inlineData": {
                            "mimeType": "audio/wav",
                            "data": audio_b64
                        }
                    },
                    { "text": prompt }
                ]
            }],
            "generationConfig": build_generation_config(model, 4096)
        });

        self.send_generate(&api_key, model, body).await
    }

    pub async fn test_connection(&self, cfg: &AppConfig) -> Result<String, String> {
        let api_key = cfg.resolved_api_key();
        if api_key.is_empty() {
            return Err("Enter your GEMINI_API_KEY first.".into());
        }
        let model = model_id(cfg);

        let start = std::time::Instant::now();
        let body = json!({
            "contents": [{
                "role": "user",
                "parts": [{ "text": "Reply with OK." }]
            }],
            "generationConfig": build_generation_config(model, 256)
        });

        let reply = self.send_generate(&api_key, model, body).await?;
        if reply.is_empty() {
            return Err("Gemini returned no text. Try a different model.".into());
        }
        let ms = start.elapsed().as_millis();
        Ok(format!("Connected to {model} in {ms} ms."))
    }

    pub async fn list_available_models(&self, cfg: &AppConfig) -> Result<Vec<String>, String> {
        let api_key = cfg.resolved_api_key();
        if api_key.is_empty() {
            return Err("Enter your GEMINI_API_KEY first.".into());
        }
        let url = format!("{API_BASE}/models?pageSize=1000");
        let resp = self
            .http
            .get(&url)
            .header("x-goog-api-key", &api_key)
            .send()
            .await
            .map_err(|e| format!("Network error: {e}"))?;

        let status = resp.status();
        let data: Value = resp
            .json()
            .await
            .map_err(|e| format!("Invalid response: {e}"))?;

        if !status.is_success() {
            let msg = data["error"]["message"]
                .as_str()
                .unwrap_or("API error listing models");
            return Err(format!("{status}: {}", msg.replace(&api_key, "[redacted]")));
        }

        let mut models = Vec::new();
        if let Some(arr) = data["models"].as_array() {
            for m in arr {
                let name = m["name"].as_str().unwrap_or_default();
                let short = name.strip_prefix("models/").unwrap_or(name);
                if !short.starts_with("gemini-") {
                    continue;
                }
                let supports_gen = m["supportedGenerationMethods"]
                    .as_array()
                    .map(|methods| {
                        methods
                            .iter()
                            .any(|v| v.as_str() == Some("generateContent"))
                    })
                    .unwrap_or(false);
                if !supports_gen {
                    continue;
                }
                if ["embedding", "imagen", "veo", "aqa", "tts", "image", "live"]
                    .iter()
                    .any(|skip| short.contains(skip))
                {
                    continue;
                }
                models.push(short.to_string());
            }
        }

        // Prioritize flash-lite & flash models at the top
        models.sort_by(|a, b| {
            let rank = |s: &str| {
                if s.contains("flash-lite") {
                    0
                } else if s.contains("flash") {
                    1
                } else {
                    2
                }
            };
            rank(a).cmp(&rank(b)).then_with(|| b.cmp(a))
        });

        Ok(models)
    }

    async fn send_generate(
        &self,
        api_key: &str,
        model: &str,
        mut body: Value,
    ) -> Result<String, String> {
        if model.is_empty()
            || !model
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        {
            return Err("Enter a valid Gemini model ID.".into());
        }
        let url = format!("{API_BASE}/models/{model}:generateContent");
        let mut resp = self
            .http
            .post(&url)
            .header("x-goog-api-key", api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Network error: {e}"))?;

        let mut status = resp.status();
        let mut data: Value = resp
            .json()
            .await
            .map_err(|e| format!("Invalid API response: {e}"))?;

        // Fallback cleanly if a specific model rejects thinkingConfig
        if status.as_u16() == 400 {
            let msg = data["error"]["message"].as_str().unwrap_or("");
            if msg.to_lowercase().contains("thinking") {
                if let Some(gen_cfg) = body
                    .get_mut("generationConfig")
                    .and_then(|v| v.as_object_mut())
                {
                    gen_cfg.remove("thinkingConfig");
                }
                resp = self
                    .http
                    .post(&url)
                    .header("x-goog-api-key", api_key)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| format!("Network error: {e}"))?;
                status = resp.status();
                data = resp
                    .json()
                    .await
                    .map_err(|e| format!("Invalid API response: {e}"))?;
            }
        }

        if !status.is_success() {
            let msg = data["error"]["message"]
                .as_str()
                .unwrap_or("Gemini API request failed");
            return Err(format!(
                "{} — {}",
                status.as_u16(),
                msg.replace(api_key, "[redacted]")
            ));
        }

        if let Some(reason) = data["promptFeedback"]["blockReason"].as_str() {
            return Err(format!("Gemini blocked the request ({reason})."));
        }
        if let Some(reason) = data["candidates"][0]["finishReason"].as_str() {
            if reason != "STOP" {
                return Err(format!("Gemini did not complete the request ({reason})."));
            }
        }

        // Extract text parts (skipping any internal thought parts if present)
        let mut out = String::new();
        if let Some(parts) = data["candidates"][0]["content"]["parts"].as_array() {
            for part in parts {
                if part["thought"].as_bool() == Some(true) {
                    continue;
                }
                if let Some(t) = part["text"].as_str() {
                    out.push_str(t);
                }
            }
        }

        Ok(out.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_lite_uses_minimal_thinking() {
        let cfg = build_generation_config("gemini-3.5-flash-lite", 2048);
        assert_eq!(cfg["thinkingConfig"]["thinkingLevel"], "MINIMAL");
    }

    #[test]
    fn flash_38_uses_low_thinking() {
        let cfg = build_generation_config("gemini-3.8-flash", 2048);
        assert_eq!(cfg["thinkingConfig"]["thinkingLevel"], "LOW");
    }
}
