use crate::db::{GenerationRecord, NewGeneration, NewVoice, Repository, VoiceRecord};
use crate::domain::generation::{validate_generation_input, GenerationInput, GenerationValidationError};
use crate::elevenlabs::{ElevenLabsClient, SynthesisOptions, VoiceInfo};

#[derive(Debug, thiserror::Error)]
pub enum CreateGenerationError {
    #[error("{0}")]
    Validation(#[from] GenerationValidationError),
    #[error("{0}")]
    Synthesis(String),
    #[error("database error: {0}")]
    Database(String),
}

pub struct AudioService<C: ElevenLabsClient> {
    repo: Repository,
    client: C,
}

impl<C: ElevenLabsClient> AudioService<C> {
    pub fn new(repo: Repository, client: C) -> Self {
        Self { repo, client }
    }

    pub fn list_voices(&self) -> Result<Vec<VoiceRecord>, String> {
        self.repo.list_voices().map_err(|e| e.to_string())
    }

    pub fn sync_voices(&self) -> Result<Vec<VoiceRecord>, String> {
        let remote = self.client.list_voices()?;
        for voice in remote {
            self.repo
                .upsert_voice(&NewVoice {
                    voice_id: voice.id,
                    name: voice.name,
                    category: voice.category,
                    labels: voice.labels,
                })
                .map_err(|e| e.to_string())?;
        }
        self.list_voices()
    }

    /// Prefer remote sync; fall back to local cache on failure.
    pub fn available_voices(&self) -> Result<Vec<VoiceRecord>, String> {
        match self.sync_voices() {
            Ok(voices) => Ok(voices),
            Err(_) => self.list_voices(),
        }
    }

    pub fn list_generations(
        &self,
    ) -> Result<Vec<crate::db::GenerationSummary>, String> {
        self.repo.list_generations().map_err(|e| e.to_string())
    }

    pub fn get_generation(&self, id: i64) -> Result<Option<GenerationRecord>, String> {
        self.repo.get_generation(id).map_err(|e| e.to_string())
    }

    pub fn create_generation(
        &self,
        input: GenerationInput,
    ) -> Result<GenerationRecord, CreateGenerationError> {
        let validated = validate_generation_input(input)?;

        let opts = SynthesisOptions {
            voice_id: validated.voice_id.clone(),
            model_id: validated.model_id.clone(),
            output_format: Some(validated.output_format.clone()),
            language_code: validated.language_code.clone(),
            voice_settings: validated.voice_settings.clone(),
        };

        let response = self
            .client
            .synthesize_speech(&validated.text, &opts)
            .map_err(CreateGenerationError::Synthesis)?;

        let character_count = response
            .character_count
            .unwrap_or_else(|| validated.text.chars().count() as i64);

        let new_gen = NewGeneration {
            text: validated.text,
            voice_id: validated.voice_id,
            model_id: validated.model_id,
            output_format: validated.output_format,
            language_code: validated.language_code,
            quality_preset: Some(validated.quality_preset),
            stability: Some(validated.voice_settings.stability),
            similarity_boost: Some(validated.voice_settings.similarity_boost),
            style: Some(validated.voice_settings.style),
            speaker_boost: Some(validated.voice_settings.use_speaker_boost),
            audio_path: None,
            audio_binary: Some(response.audio),
            character_count,
            content_type: response.content_type,
            request_id: response.request_id,
            remote_history_item_id: response.history_item_id,
        };

        self.repo
            .insert_generation(&new_gen)
            .map_err(|e| CreateGenerationError::Database(e.to_string()))
    }

    pub fn upsert_local_voice(&self, voice: VoiceInfo) -> Result<VoiceRecord, String> {
        self.repo
            .upsert_voice(&NewVoice {
                voice_id: voice.id,
                name: voice.name,
                category: voice.category,
                labels: voice.labels,
            })
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::generation::DEFAULT_OUTPUT_FORMAT;
    use crate::elevenlabs::{
        FakeElevenLabsClient, HttpElevenLabsClient, MISSING_API_KEY_MESSAGE,
    };
    use serde_json::json;

    fn valid_input() -> GenerationInput {
        GenerationInput {
            text: "Olá, este é um texto de teste para TTS.".into(),
            voice_id: "voice_abc".into(),
            model_id: "eleven_multilingual_v2".into(),
            output_format: Some(DEFAULT_OUTPUT_FORMAT.into()),
            language_code: Some("pt".into()),
            quality_preset: Some("high".into()),
            stability: Some(0.35),
            similarity_boost: Some(0.9),
            style: Some(0.15),
            speaker_boost: Some(true),
        }
    }

    #[test]
    fn create_generation_uses_fake_client_and_persists_audio_and_metadata() {
        let fake = FakeElevenLabsClient {
            audio_bytes: b"SYNTHESIZED_BYTES_FROM_FAKE".to_vec(),
            ..FakeElevenLabsClient::default()
        };
        let repo = Repository::open_in_memory().unwrap();
        let service = AudioService::new(repo, fake);

        let generation = service
            .create_generation(valid_input())
            .expect("create_generation should succeed with fake client");

        // Drive the real orchestration: audio must come from the fake client payload.
        assert_eq!(
            generation.audio_binary.as_ref().unwrap(),
            b"SYNTHESIZED_BYTES_FROM_FAKE"
        );
        assert_eq!(generation.voice_id, "voice_abc");
        assert_eq!(generation.model_id, "eleven_multilingual_v2");
        assert_eq!(generation.content_type, "audio/mpeg");
        let request_id = generation.request_id.as_deref().expect("request_id");
        assert!(
            request_id.starts_with("fake-request-"),
            "expected unique fake request id, got {request_id}"
        );
        let history_id = generation
            .remote_history_item_id
            .as_deref()
            .expect("history_item_id");
        assert!(
            history_id.starts_with("fake-history-"),
            "expected unique fake history id, got {history_id}"
        );
        assert!(generation.audio_path.starts_with("embedded://"));
        assert_eq!(
            generation.character_count,
            "Olá, este é um texto de teste para TTS.".chars().count() as i64
        );

        // Survives listing via the same service/repo path
        let list = service.list_generations().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, generation.id);
        assert!(list[0].has_audio);

        let again = service.get_generation(generation.id).unwrap().unwrap();
        assert_eq!(
            again.audio_binary.unwrap(),
            b"SYNTHESIZED_BYTES_FROM_FAKE"
        );
    }

    #[test]
    fn create_two_generations_on_same_db_with_unique_request_ids() {
        let service =
            AudioService::new(Repository::open_in_memory().unwrap(), FakeElevenLabsClient::default());

        let first = service
            .create_generation(valid_input())
            .expect("first generation");
        let mut second_input = valid_input();
        second_input.text = "Segundo texto válido para gerar outro áudio.".into();
        let second = service
            .create_generation(second_input)
            .expect("second generation must not fail UNIQUE(request_id)");

        assert_ne!(first.id, second.id);
        assert_ne!(first.request_id, second.request_id);
        assert_ne!(first.remote_history_item_id, second.remote_history_item_id);
        assert!(first.request_id.as_ref().unwrap().starts_with("fake-request-"));
        assert!(second.request_id.as_ref().unwrap().starts_with("fake-request-"));

        let list = service.list_generations().unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|g| g.has_audio));
        let ids: Vec<i64> = list.iter().map(|g| g.id).collect();
        assert!(ids.contains(&first.id));
        assert!(ids.contains(&second.id));
    }

    #[test]
    fn create_generation_rejects_invalid_input_without_calling_client() {
        let fake = FakeElevenLabsClient::default();
        let service = AudioService::new(Repository::open_in_memory().unwrap(), fake);
        let mut input = valid_input();
        input.text = "tiny".into();

        let err = service.create_generation(input).unwrap_err();
        match err {
            CreateGenerationError::Validation(_) => {}
            other => panic!("expected validation error, got {other:?}"),
        }
        assert_eq!(service.list_generations().unwrap().len(), 0);
    }

    #[test]
    fn create_generation_surfaces_synthesis_errors() {
        let fake = FakeElevenLabsClient {
            fail_with: std::sync::Mutex::new(Some("upstream boom".into())),
            ..FakeElevenLabsClient::default()
        };
        let service = AudioService::new(Repository::open_in_memory().unwrap(), fake);
        let err = service.create_generation(valid_input()).unwrap_err();
        match err {
            CreateGenerationError::Synthesis(msg) => assert_eq!(msg, "upstream boom"),
            other => panic!("expected synthesis error, got {other:?}"),
        }
    }

    #[test]
    fn missing_api_key_path_is_clear_via_http_client() {
        let client = HttpElevenLabsClient::new(None, None);
        let service = AudioService::new(Repository::open_in_memory().unwrap(), client);
        let err = service.create_generation(valid_input()).unwrap_err();
        match err {
            CreateGenerationError::Synthesis(msg) => {
                assert_eq!(msg, MISSING_API_KEY_MESSAGE);
            }
            other => panic!("expected synthesis missing-key error, got {other:?}"),
        }
    }

    #[test]
    fn sync_voices_upserts_from_client_into_sqlite() {
        let fake = FakeElevenLabsClient {
            voices: vec![
                VoiceInfo {
                    id: "v1".into(),
                    name: "Alpha".into(),
                    category: Some("premade".into()),
                    labels: json!({}),
                },
                VoiceInfo {
                    id: "v2".into(),
                    name: "Beta".into(),
                    category: None,
                    labels: json!({"lang": "pt"}),
                },
            ],
            ..FakeElevenLabsClient::default()
        };
        let service = AudioService::new(Repository::open_in_memory().unwrap(), fake);
        let voices = service.sync_voices().unwrap();
        assert_eq!(voices.len(), 2);
        assert_eq!(voices[0].name, "Alpha");
        assert_eq!(voices[1].voice_id, "v2");

        // Second sync updates rather than duplicating
        let voices2 = service.sync_voices().unwrap();
        assert_eq!(voices2.len(), 2);
    }

    #[test]
    fn create_generation_prepares_text_before_persist() {
        let service =
            AudioService::new(Repository::open_in_memory().unwrap(), FakeElevenLabsClient::default());
        let mut input = valid_input();
        input.text = "  Texto preparado   com espaços  extras ok.".into();
        let gen = service.create_generation(input).unwrap();
        assert_eq!(gen.text, "Texto preparado com espaços extras ok.");
        assert_eq!(
            gen.audio_binary.as_ref().unwrap(),
            b"FAKE_MP3_AUDIO",
            "audio must come from the injected fake client, not a hardcoded bypass"
        );
    }
}
