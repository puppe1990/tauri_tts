use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde::Serialize;
use tauri::State;

use crate::db::{GenerationSummary, VoiceRecord};
use crate::domain::generation::{default_generation_form, GenerationInput};
use crate::elevenlabs::HttpElevenLabsClient;
use crate::service::AudioService;

pub struct AppStateV2 {
    pub db_path: String,
}

impl AppStateV2 {
    pub fn service(&self) -> Result<AudioService<HttpElevenLabsClient>, String> {
        let repo = crate::db::Repository::open(&self.db_path).map_err(|e| e.to_string())?;
        Ok(AudioService::new(repo, HttpElevenLabsClient::from_env()))
    }
}

#[derive(Debug, Serialize)]
pub struct GenerationCreated {
    pub id: i64,
    pub text: String,
    pub voice_id: String,
    pub model_id: String,
    pub output_format: String,
    pub language_code: Option<String>,
    pub quality_preset: Option<String>,
    pub character_count: i64,
    pub content_type: String,
    pub audio_path: String,
    pub has_audio: bool,
    pub request_id: Option<String>,
    pub remote_history_item_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GenerationAudio {
    pub id: i64,
    pub content_type: String,
    pub audio_base64: String,
}

#[derive(Debug, Serialize)]
pub struct AppStatus {
    pub api_key_configured: bool,
    pub has_login: bool,
}

#[tauri::command]
pub fn app_status() -> AppStatus {
    let client = HttpElevenLabsClient::from_env();
    AppStatus {
        api_key_configured: client.api_key_configured(),
        has_login: false,
    }
}

#[tauri::command]
pub fn get_default_form() -> GenerationInput {
    default_generation_form()
}

#[tauri::command]
pub fn list_voices(state: State<'_, AppStateV2>) -> Result<Vec<VoiceRecord>, String> {
    state.service()?.list_voices()
}

#[tauri::command]
pub fn sync_voices(state: State<'_, AppStateV2>) -> Result<Vec<VoiceRecord>, String> {
    state.service()?.sync_voices()
}

#[tauri::command]
pub fn available_voices(state: State<'_, AppStateV2>) -> Result<Vec<VoiceRecord>, String> {
    state.service()?.available_voices()
}

#[tauri::command]
pub fn list_generations(state: State<'_, AppStateV2>) -> Result<Vec<GenerationSummary>, String> {
    state.service()?.list_generations()
}

#[tauri::command]
pub fn create_generation(
    state: State<'_, AppStateV2>,
    input: GenerationInput,
) -> Result<GenerationCreated, String> {
    let service = state.service()?;
    let generation = service
        .create_generation(input)
        .map_err(|e| e.to_string())?;

    Ok(GenerationCreated {
        id: generation.id,
        text: generation.text,
        voice_id: generation.voice_id,
        model_id: generation.model_id,
        output_format: generation.output_format,
        language_code: generation.language_code,
        quality_preset: generation.quality_preset,
        character_count: generation.character_count,
        content_type: generation.content_type,
        audio_path: generation.audio_path,
        has_audio: generation.audio_binary.is_some(),
        request_id: generation.request_id,
        remote_history_item_id: generation.remote_history_item_id,
    })
}

#[tauri::command]
pub fn get_generation_audio(
    state: State<'_, AppStateV2>,
    id: i64,
) -> Result<GenerationAudio, String> {
    let service = state.service()?;
    let generation = service
        .get_generation(id)?
        .ok_or_else(|| format!("generation {id} not found"))?;
    let bytes = generation
        .audio_binary
        .ok_or_else(|| "generation has no embedded audio".to_string())?;

    Ok(GenerationAudio {
        id: generation.id,
        content_type: generation.content_type,
        audio_base64: BASE64.encode(bytes),
    })
}
