use super::client::{
    ElevenLabsClient, SynthesisOptions, SynthesisResponse, VoiceInfo, MISSING_API_KEY_MESSAGE,
    MISSING_API_KEY_VOICES_MESSAGE,
};

const DEFAULT_BASE_URL: &str = "https://api.elevenlabs.io";

/// Production ElevenLabs HTTP client. API key comes from env/config only — never hardcoded.
pub struct HttpElevenLabsClient {
    api_key: Option<String>,
    base_url: String,
    client: reqwest::blocking::Client,
}

impl HttpElevenLabsClient {
    pub fn from_env() -> Self {
        let api_key = std::env::var("ELEVENLABS_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let base_url = std::env::var("ELEVENLABS_BASE_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());

        Self {
            api_key,
            base_url,
            client: reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(180))
                .build()
                .expect("reqwest client"),
        }
    }

    pub fn new(api_key: Option<String>, base_url: Option<String>) -> Self {
        Self {
            api_key: api_key.filter(|s| !s.trim().is_empty()),
            base_url: base_url
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_BASE_URL.to_string()),
            client: reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(180))
                .build()
                .expect("reqwest client"),
        }
    }

    pub fn api_key_configured(&self) -> bool {
        self.api_key.as_ref().map(|k| !k.is_empty()).unwrap_or(false)
    }
}

impl ElevenLabsClient for HttpElevenLabsClient {
    fn synthesize_speech(
        &self,
        text: &str,
        opts: &SynthesisOptions,
    ) -> Result<SynthesisResponse, String> {
        let key = self
            .api_key
            .as_deref()
            .filter(|k| !k.is_empty())
            .ok_or_else(|| MISSING_API_KEY_MESSAGE.to_string())?;

        let url = format!(
            "{}/v1/text-to-speech/{}",
            self.base_url.trim_end_matches('/'),
            opts.voice_id
        );

        let mut body = serde_json::json!({
            "text": text,
            "model_id": opts.model_id,
            "voice_settings": {
                "stability": opts.voice_settings.stability,
                "similarity_boost": opts.voice_settings.similarity_boost,
                "style": opts.voice_settings.style,
                "use_speaker_boost": opts.voice_settings.use_speaker_boost,
            }
        });
        if let Some(lang) = &opts.language_code {
            body["language_code"] = serde_json::json!(lang);
        }
        if let Some(fmt) = &opts.output_format {
            body["output_format"] = serde_json::json!(fmt);
        }

        let response = self
            .client
            .post(&url)
            .header("xi-api-key", key)
            .header("accept", "audio/mpeg")
            .json(&body)
            .send()
            .map_err(|e| e.to_string())?;

        let status = response.status();
        let request_id = header_str(&response, "request-id");
        let history_item_id = header_str(&response, "history-item-id");
        let character_count = header_str(&response, "x-character-count")
            .and_then(|s| s.parse::<i64>().ok());
        let content_type = header_str(&response, "content-type")
            .unwrap_or_else(|| "audio/mpeg".into())
            .split(';')
            .next()
            .unwrap_or("audio/mpeg")
            .to_string();

        let bytes = response.bytes().map_err(|e| e.to_string())?;

        if !status.is_success() {
            let msg = String::from_utf8_lossy(&bytes);
            if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                let detail = json
                    .get("detail")
                    .or_else(|| json.get("message"))
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| msg.to_string());
                return Err(detail);
            }
            return Err(format!(
                "Falha ao gerar audio na ElevenLabs (HTTP {}).",
                status.as_u16()
            ));
        }

        Ok(SynthesisResponse {
            audio: bytes.to_vec(),
            content_type,
            request_id,
            history_item_id,
            character_count,
        })
    }

    fn list_voices(&self) -> Result<Vec<VoiceInfo>, String> {
        let key = self
            .api_key
            .as_deref()
            .filter(|k| !k.is_empty())
            .ok_or_else(|| MISSING_API_KEY_VOICES_MESSAGE.to_string())?;

        let url = format!("{}/v1/voices", self.base_url.trim_end_matches('/'));
        let response = self
            .client
            .get(&url)
            .header("xi-api-key", key)
            .query(&[("page_size", "25")])
            .send()
            .map_err(|e| e.to_string())?;

        if !response.status().is_success() {
            return Err(format!(
                "Falha ao listar vozes na ElevenLabs (HTTP {}).",
                response.status().as_u16()
            ));
        }

        let body: serde_json::Value = response.json().map_err(|e| e.to_string())?;
        let voices = body
            .get("voices")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(voices
            .into_iter()
            .filter_map(|v| {
                Some(VoiceInfo {
                    id: v.get("voice_id")?.as_str()?.to_string(),
                    name: v.get("name")?.as_str()?.to_string(),
                    category: v
                        .get("category")
                        .and_then(|c| c.as_str())
                        .map(|s| s.to_string()),
                    labels: v.get("labels").cloned().unwrap_or(serde_json::json!({})),
                })
            })
            .collect())
    }
}

fn header_str(response: &reqwest::blocking::Response, key: &str) -> Option<String> {
    response
        .headers()
        .get(key)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::quality::default_voice_settings;
    use crate::elevenlabs::client::MISSING_API_KEY_MESSAGE;

    #[test]
    fn missing_api_key_returns_clear_error_on_synthesize() {
        let client = HttpElevenLabsClient::new(None, None);
        let err = client
            .synthesize_speech(
                "texto de teste com mais de dez caracteres",
                &SynthesisOptions {
                    voice_id: "v1".into(),
                    model_id: "m1".into(),
                    output_format: Some("mp3_44100_128".into()),
                    language_code: Some("pt".into()),
                    voice_settings: default_voice_settings(),
                },
            )
            .unwrap_err();
        assert!(
            err.contains("ELEVENLABS_API_KEY"),
            "expected clear key error, got: {err}"
        );
        assert_eq!(err, MISSING_API_KEY_MESSAGE);
    }

    #[test]
    fn missing_api_key_returns_clear_error_on_list_voices() {
        let client = HttpElevenLabsClient::new(Some("".into()), None);
        let err = client.list_voices().unwrap_err();
        assert!(err.contains("ELEVENLABS_API_KEY"));
    }

    #[test]
    fn api_key_is_not_hardcoded_in_source_module() {
        // Structural: empty constructor must not invent a secret key.
        let client = HttpElevenLabsClient::new(None, None);
        assert!(!client.api_key_configured());
    }
}
