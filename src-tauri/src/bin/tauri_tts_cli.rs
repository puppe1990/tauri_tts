//! Headless entry point for the TTS studio domain (no login, no GUI).
//!
//! Usage:
//!   tauri_tts_cli --fake --db /path/to.sqlite status
//!   tauri_tts_cli --fake --db /path/to.sqlite list-voices
//!   tauri_tts_cli --fake --db /path/to.sqlite create-generation --text "..."
//!   tauri_tts_cli --fake --db /path/to.sqlite list-generations

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match tauri_tts_lib::run_cli(&args) {
        Ok(out) => {
            println!("{out}");
        }
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}
