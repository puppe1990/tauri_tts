pub mod commands;
pub mod db;
pub mod domain;
pub mod elevenlabs;
pub mod service;

use std::fs;
use std::path::PathBuf;

use commands::AppStateV2;
use db::Repository;

fn default_db_path() -> PathBuf {
    if let Ok(custom) = std::env::var("PHOENIX_TTS_DB_PATH") {
        return PathBuf::from(custom);
    }
    let base = dirs_data_local().unwrap_or_else(|| PathBuf::from("."));
    base.join("phoenix_tts_desktop").join("studio.sqlite")
}

/// Prefer platform data dir without extra deps: $HOME/Library/Application Support on macOS,
/// $XDG_DATA_HOME or ~/.local/share on Linux, %APPDATA% on Windows.
fn dirs_data_local() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return Some(PathBuf::from(xdg));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    let home = PathBuf::from(home);
    #[cfg(target_os = "macos")]
    {
        return Some(home.join("Library/Application Support"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return Some(PathBuf::from(appdata));
        }
        return Some(home.join("AppData").join("Roaming"));
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Some(home.join(".local/share"))
    }
}

pub fn ensure_database(path: &PathBuf) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    Repository::open(path.to_str().ok_or("invalid db path")?).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db_path = default_db_path();
    ensure_database(&db_path).expect("failed to initialize sqlite database");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppStateV2 {
            db_path: db_path.to_string_lossy().into_owned(),
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::get_default_form,
            commands::list_voices,
            commands::sync_voices,
            commands::available_voices,
            commands::list_generations,
            commands::create_generation,
            commands::get_generation_audio,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Library entry used by the CLI smoke binary (no GUI).
pub fn run_cli(args: &[String]) -> Result<String, String> {
    use domain::generation::GenerationInput;
    use elevenlabs::FakeElevenLabsClient;
    use service::AudioService;

    let mut db_path = std::env::var("PHOENIX_TTS_DB_PATH").unwrap_or_else(|_| {
        let tmp = std::env::temp_dir().join(format!(
            "phoenix_tts_cli_{}.sqlite",
            std::process::id()
        ));
        tmp.to_string_lossy().into_owned()
    });

    let mut text_override: Option<String> = None;
    let mut voice_override: Option<String> = None;
    let mut use_fake = std::env::var("ELEVENLABS_API_KEY")
        .map(|k| k.trim().is_empty())
        .unwrap_or(true);
    let mut cmd: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--db" => {
                let p = args
                    .get(i + 1)
                    .ok_or_else(|| "--db requires a path".to_string())?;
                db_path = p.clone();
                i += 2;
            }
            "--text" => {
                let t = args
                    .get(i + 1)
                    .ok_or_else(|| "--text requires a value".to_string())?;
                text_override = Some(t.clone());
                i += 2;
            }
            "--voice" => {
                let v = args
                    .get(i + 1)
                    .ok_or_else(|| "--voice requires a value".to_string())?;
                voice_override = Some(v.clone());
                i += 2;
            }
            "--fake" => {
                use_fake = true;
                i += 1;
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown flag: {flag}"));
            }
            other => {
                if cmd.is_none() {
                    cmd = Some(other.to_string());
                    i += 1;
                } else {
                    return Err(format!("unexpected argument: {other}"));
                }
            }
        }
    }

    let cmd = cmd.as_deref().unwrap_or("status");

    ensure_database(&PathBuf::from(&db_path))?;
    let repo = Repository::open(&db_path).map_err(|e| e.to_string())?;

    // When using real key path for create, still support --fake force.
    if use_fake {
        let client = FakeElevenLabsClient::default();
        let service = AudioService::new(repo, client);
        match cmd {
            "status" => Ok(serde_json::json!({
                "db_path": db_path,
                "api_key_configured": false,
                "has_login": false,
                "client": "fake",
            })
            .to_string()),
            "list-voices" => {
                // seed from fake via sync
                let voices = service.sync_voices()?;
                Ok(serde_json::to_string_pretty(&voices).map_err(|e| e.to_string())?)
            }
            "list-generations" => {
                let gens = service.list_generations()?;
                Ok(serde_json::to_string_pretty(&gens).map_err(|e| e.to_string())?)
            }
            "create-generation" => {
                let input = GenerationInput {
                    text: text_override.unwrap_or_else(|| {
                        "Olá, este é um texto de teste para o CLI de TTS.".into()
                    }),
                    voice_id: voice_override.unwrap_or_else(|| "voice_fake_1".into()),
                    model_id: "eleven_multilingual_v2".into(),
                    output_format: Some("mp3_44100_128".into()),
                    language_code: Some("pt".into()),
                    quality_preset: Some("high".into()),
                    stability: Some(0.35),
                    similarity_boost: Some(0.9),
                    style: Some(0.15),
                    speaker_boost: Some(true),
                };
                let gen = service
                    .create_generation(input)
                    .map_err(|e| e.to_string())?;
                Ok(serde_json::json!({
                    "id": gen.id,
                    "text": gen.text,
                    "voice_id": gen.voice_id,
                    "model_id": gen.model_id,
                    "character_count": gen.character_count,
                    "content_type": gen.content_type,
                    "audio_path": gen.audio_path,
                    "has_audio": gen.audio_binary.is_some(),
                    "quality_preset": gen.quality_preset,
                })
                .to_string())
            }
            other => Err(format!("unknown command: {other}")),
        }
    } else {
        let client = elevenlabs::HttpElevenLabsClient::from_env();
        let service = AudioService::new(repo, client);
        match cmd {
            "status" => Ok(serde_json::json!({
                "db_path": db_path,
                "api_key_configured": true,
                "has_login": false,
                "client": "http",
            })
            .to_string()),
            "list-voices" => {
                let voices = service.available_voices()?;
                Ok(serde_json::to_string_pretty(&voices).map_err(|e| e.to_string())?)
            }
            "list-generations" => {
                let gens = service.list_generations()?;
                Ok(serde_json::to_string_pretty(&gens).map_err(|e| e.to_string())?)
            }
            "create-generation" => {
                let input = GenerationInput {
                    text: text_override.unwrap_or_else(|| {
                        "Olá, este é um texto de teste para o CLI de TTS.".into()
                    }),
                    voice_id: voice_override
                        .unwrap_or_else(|| "21m00Tcm4TlvDq8ikWAM".into()),
                    model_id: "eleven_multilingual_v2".into(),
                    output_format: Some("mp3_44100_128".into()),
                    language_code: Some("pt".into()),
                    quality_preset: Some("high".into()),
                    stability: Some(0.35),
                    similarity_boost: Some(0.9),
                    style: Some(0.15),
                    speaker_boost: Some(true),
                };
                let gen = service
                    .create_generation(input)
                    .map_err(|e| e.to_string())?;
                Ok(serde_json::json!({
                    "id": gen.id,
                    "text": gen.text,
                    "voice_id": gen.voice_id,
                    "model_id": gen.model_id,
                    "character_count": gen.character_count,
                    "content_type": gen.content_type,
                    "audio_path": gen.audio_path,
                    "has_audio": gen.audio_binary.is_some(),
                })
                .to_string())
            }
            other => Err(format!("unknown command: {other}")),
        }
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn cli_create_and_list_without_auth_using_fake_client() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path().to_str().unwrap().to_string();

        let create_out = run_cli(&[
            "create-generation".into(),
            "--fake".into(),
            "--db".into(),
            path.clone(),
            "--text".into(),
            "Olá, geração via CLI sem login nem senha.".into(),
            "--voice".into(),
            "voice_fake_1".into(),
        ])
        .expect("create");

        assert!(create_out.contains("voice_fake_1"), "{create_out}");
        assert!(create_out.contains("\"id\""), "{create_out}");
        assert!(create_out.contains("has_audio"), "{create_out}");
        assert!(
            create_out.contains("Olá, geração via CLI sem login nem senha."),
            "{create_out}"
        );

        let list_out = run_cli(&[
            "list-generations".into(),
            "--fake".into(),
            "--db".into(),
            path.clone(),
        ])
        .expect("list");
        assert!(
            list_out.contains("Olá, geração via CLI sem login nem senha."),
            "{list_out}"
        );

        let voices = run_cli(&["list-voices".into(), "--fake".into(), "--db".into(), path])
            .expect("voices");
        assert!(voices.contains("Fake Voice") || voices.contains("voice_fake_1"), "{voices}");

        let status = run_cli(&["status".into(), "--fake".into()]).expect("status");
        assert!(status.contains("\"has_login\": false") || status.contains("\"has_login\":false"));
    }
}
