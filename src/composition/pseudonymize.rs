use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use super::config::data_dir_from_env;
use crate::application::use_cases::pseudonymize_texts::PseudonymizeTexts;
use crate::domain::types::GeneratorConfig;
use crate::infrastructure::data_sources::data_directory::open_pseudonymizer;
use crate::presentation::pseudonymize::PseudonymizeHandler;

pub fn pseudonymize_handler(data_dir: &Path) -> Result<PseudonymizeHandler, String> {
    let pseudonymizer = open_pseudonymizer(data_dir, GeneratorConfig::default())
        .map_err(|error| error.to_string())?;
    Ok(PseudonymizeHandler::new(PseudonymizeTexts::new(Arc::new(
        pseudonymizer,
    ))))
}

pub fn pseudonymize() -> ExitCode {
    let handler = data_dir_from_env().and_then(|dir| pseudonymize_handler(&dir));
    match handler {
        Ok(handler) => handler.run(std::io::stdin().lock(), std::io::stdout().lock()),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
