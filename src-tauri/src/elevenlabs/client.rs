use crate::domain::quality::VoiceSettings;
use serde::{Deserialize, Serialize};

pub const MISSING_API_KEY_MESSAGE: &str =
    "Configure a variável ELEVENLABS_API_KEY para gerar áudios.";

pub const MISSING_API_KEY_VOICES_MESSAGE: &str =
    "Configure a variável ELEVENLABS_API_KEY para listar vozes.";

#[derive(Debug, Clone)]
pub struct SynthesisOptions {
    pub voice_id: String,
    pub model_id: String,
    pub output_format: Option<String>,
    pub language_code: Option<String>,
    pub voice_settings: VoiceSettings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SynthesisResponse {
    pub audio: Vec<u8>,
    pub content_type: String,
    pub request_id: Option<String>,
    pub history_item_id: Option<String>,
    pub character_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    pub labels: serde_json::Value,
}

/// Injectable ElevenLabs client for production HTTP and test doubles.
pub trait ElevenLabsClient: Send + Sync {
    fn synthesize_speech(
        &self,
        text: &str,
        opts: &SynthesisOptions,
    ) -> Result<SynthesisResponse, String>;

    fn list_voices(&self) -> Result<Vec<VoiceInfo>, String>;
}
