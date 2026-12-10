use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cucumber::World;
use jaqen::application::use_cases::pseudonymize_texts::PseudonymizeTexts;
use jaqen::domain::errors::PseudoError;
use jaqen::domain::repositories::PseudonymStore;
use jaqen::domain::services::keys::Keys;
use jaqen::domain::services::pseudonymizer::Pseudonymizer;
use jaqen::domain::types::{GeneratorConfig, Kind, StoreOutcome};
use jaqen::presentation::pseudonymize::PseudonymizeHandler;

pub struct StoreDownAfterFirstValue {
    served: AtomicUsize,
}

impl PseudonymStore for StoreDownAfterFirstValue {
    fn get_or_create(
        &self,
        _kind: Kind,
        _forward_key: &[u8; 32],
        _max_draws: usize,
        draw: &mut dyn FnMut() -> String,
        _encrypt: &dyn Fn() -> Result<Vec<u8>, PseudoError>,
    ) -> Result<StoreOutcome, PseudoError> {
        if self.served.fetch_add(1, Ordering::SeqCst) == 0 {
            Ok(StoreOutcome::Created(draw()))
        } else {
            Err(PseudoError::Store("unavailable".to_string()))
        }
    }

    fn find(&self, _pseudonym: &str) -> Result<Vec<(String, Vec<u8>)>, PseudoError> {
        Ok(Vec::new())
    }
}

#[derive(World)]
#[world(init = Self::new)]
pub struct JaqenWorld {
    pub data_dir: tempfile::TempDir,
    pub other_data_dir: Option<tempfile::TempDir>,
    pub store_down: bool,
    pub input: Option<String>,
    pub outcome: Option<Result<String, String>>,
    pub second_outcome: Option<Result<String, String>>,
}

impl std::fmt::Debug for JaqenWorld {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("JaqenWorld")
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

impl JaqenWorld {
    fn new() -> Self {
        Self {
            data_dir: tempfile::tempdir().expect("a temporary data directory"),
            other_data_dir: None,
            store_down: false,
            input: None,
            outcome: None,
            second_outcome: None,
        }
    }

    pub fn run(&self, data_dir: &Path, input: &str) -> Result<String, String> {
        if self.store_down {
            let keys = Keys::new([9u8; 32]);
            let store = StoreDownAfterFirstValue {
                served: AtomicUsize::new(0),
            };
            let pseudonymizer =
                Pseudonymizer::new(keys, Box::new(store), GeneratorConfig::default());
            return PseudonymizeHandler::new(PseudonymizeTexts::new(Arc::new(pseudonymizer)))
                .respond(input);
        }
        jaqen::composition::pseudonymize::pseudonymize_handler(data_dir)?.respond(input)
    }
}
