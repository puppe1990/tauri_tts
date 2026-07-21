# Phoenix TTS Studio (Tauri + SQLite)

Desktop migration of the Phoenix TTS studio **without login or password**.

- **Stack:** Tauri 2 (Rust) + Vite/TypeScript + Tailwind + SQLite (`rusqlite`)
- **Auth:** none — the studio opens immediately
- **Persistence:** local SQLite (`audio_voices`, `audio_generations`) with embedded audio bytes
- **Synthesis:** ElevenLabs when `ELEVENLABS_API_KEY` is set; injectable fake client in tests/CLI

The original Phoenix web app is a separate project and is not required to run this desktop app.

## Security

- **Do not commit API keys.** Put secrets only in environment variables or a local `.env` (gitignored).
- Copy `.env.example` → `.env` and fill values locally; never push `.env`.
- The app reads `ELEVENLABS_API_KEY` from the process environment at runtime. There is no hardcoded secret in source.
- Local SQLite files (`*.sqlite`) and `node_modules` / `src-tauri/target` are gitignored.

If you fork this repo, rotate any keys you accidentally committed and purge them from git history.

## Develop

```bash
cp .env.example .env
# edit .env with your ElevenLabs key (optional for UI/tests with --fake)

npm install
npm run tauri dev
```

Optional env:

| Variable | Purpose |
|---|---|
| `ELEVENLABS_API_KEY` | Real synthesis / remote voice sync |
| `ELEVENLABS_BASE_URL` | Override API base (default `https://api.elevenlabs.io`) |
| `PHOENIX_TTS_DB_PATH` | Custom SQLite path |

## Headless CLI (no GUI)

```bash
cd src-tauri
cargo run --bin phoenix_tts_cli -- --fake --db ./studio-dev.sqlite status
cargo run --bin phoenix_tts_cli -- --fake --db ./studio-dev.sqlite list-voices
cargo run --bin phoenix_tts_cli -- --fake --db ./studio-dev.sqlite create-generation \
  --text "Olá, este é um texto de teste para o CLI de TTS."
cargo run --bin phoenix_tts_cli -- --fake --db ./studio-dev.sqlite list-generations
```

## Tests (TDD)

```bash
cd src-tauri
cargo test
```

Coverage includes generation validation, SQLite voice/generation round-trips, multi-generation unique `request_id`, and synthesis with a fake ElevenLabs client (no network/secrets required).
