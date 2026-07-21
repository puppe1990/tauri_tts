//! Headless entry point for the TTS studio domain (no login, no GUI).
//!
//! Usage:
//!   phoenix_tts_cli --fake --db /path/to.sqlite status
//!   phoenix_tts_cli --fake --db /path/to.sqlite list-voices
//!   phoenix_tts_cli --fake --db /path/to.sqlite create-generation --text "..."
//!   phoenix_tts_cli --fake --db /path/to.sqlite list-generations

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match phoenix_tts_desktop_lib::run_cli(&args) {
        Ok(out) => {
            println!("{out}");
        }
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}
