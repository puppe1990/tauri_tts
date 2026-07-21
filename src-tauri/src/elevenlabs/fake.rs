use std::sync::Mutex;

use uuid::Uuid;

use super::client::{
    ElevenLabsClient, SynthesisOptions, SynthesisResponse, VoiceInfo, MISSING_API_KEY_MESSAGE,
    MISSING_API_KEY_VOICES_MESSAGE,
};

/// Test double that returns fixed audio bytes and voice lists without network I/O.
pub struct FakeElevenLabsClient {
    pub audio_bytes: Vec<u8>,
    pub content_type: String,
    pub voices: Vec<VoiceInfo>,
    pub fail_with: Mutex<Option<String>>,
    pub require_api_key: bool,
    pub api_key: Option<String>,
    pub last_text: Mutex<Option<String>>,
    pub last_opts_voice_id: Mutex<Option<String>>,
    pub call_count: Mutex<usize>,
}

impl Default for FakeElevenLabsClient {
    fn default() -> Self {
        Self {
            audio_bytes: b"FAKE_MP3_AUDIO".to_vec(),
            content_type: "audio/mpeg".into(),
            voices: vec![VoiceInfo {
                id: "voice_fake_1".into(),
                name: "Fake Voice".into(),
                category: Some("premade".into()),
                labels: serde_json::json!({"accent": "neutral"}),
            }],
            fail_with: Mutex::new(None),
            require_api_key: false,
            api_key: None,
            last_text: Mutex::new(None),
            last_opts_voice_id: Mutex::new(None),
            call_count: Mutex::new(0),
        }
    }
}

impl ElevenLabsClient for FakeElevenLabsClient {
    fn synthesize_speech(
        &self,
        text: &str,
        opts: &SynthesisOptions,
    ) -> Result<SynthesisResponse, String> {
        if self.require_api_key && self.api_key.as_deref().unwrap_or("").is_empty() {
            return Err(MISSING_API_KEY_MESSAGE.to_string());
        }
        if let Some(err) = self.fail_with.lock().unwrap().clone() {
            return Err(err);
        }
        *self.last_text.lock().unwrap() = Some(text.to_string());
        *self.last_opts_voice_id.lock().unwrap() = Some(opts.voice_id.clone());
        let n = {
            let mut count = self.call_count.lock().unwrap();
            *count += 1;
            *count
        };

        // Unique per call so SQLite UNIQUE(request_id) allows multiple generations
        // against the same fake client / database.
        let request_id = format!("fake-request-{}-{}", n, Uuid::new_v4());
        let history_item_id = format!("fake-history-{}-{}", n, Uuid::new_v4());

        Ok(SynthesisResponse {
            audio: self.audio_bytes.clone(),
            content_type: self.content_type.clone(),
            request_id: Some(request_id),
            history_item_id: Some(history_item_id),
            character_count: Some(text.chars().count() as i64),
        })
    }

    fn list_voices(&self) -> Result<Vec<VoiceInfo>, String> {
        if self.require_api_key && self.api_key.as_deref().unwrap_or("").is_empty() {
            return Err(MISSING_API_KEY_VOICES_MESSAGE.to_string());
        }
        if let Some(err) = self.fail_with.lock().unwrap().clone() {
            return Err(err);
        }
        Ok(self.voices.clone())
    }
}
