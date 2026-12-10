use std::sync::Mutex;

use crate::domain::errors::PseudoError;
use crate::domain::repositories::PseudonymStore;
use crate::domain::types::{Kind, StoreOutcome};

struct Row {
    kind: Kind,
    forward_key: [u8; 32],
    pseudonym: String,
    ciphertext: Vec<u8>,
}

#[derive(Default)]
pub struct MemoryStore {
    rows: Mutex<Vec<Row>>,
}

impl PseudonymStore for MemoryStore {
    fn get_or_create(
        &self,
        kind: Kind,
        forward_key: &[u8; 32],
        max_draws: usize,
        draw: &mut dyn FnMut() -> String,
        encrypt: &dyn Fn() -> Result<Vec<u8>, PseudoError>,
    ) -> Result<StoreOutcome, PseudoError> {
        let mut rows = self.rows.lock().unwrap();
        if let Some(row) = rows
            .iter()
            .find(|row| row.kind == kind && row.forward_key == *forward_key)
        {
            return Ok(StoreOutcome::Known(row.pseudonym.clone()));
        }
        for _ in 0..max_draws {
            let candidate = draw();
            if !rows
                .iter()
                .any(|row| row.kind == kind && row.pseudonym == candidate)
            {
                rows.push(Row {
                    kind,
                    forward_key: *forward_key,
                    pseudonym: candidate.clone(),
                    ciphertext: encrypt()?,
                });
                return Ok(StoreOutcome::Created(candidate));
            }
        }
        Ok(StoreOutcome::Exhausted)
    }

    fn find(&self, pseudonym: &str) -> Result<Vec<(String, Vec<u8>)>, PseudoError> {
        let rows = self.rows.lock().unwrap();
        let mut found: Vec<(String, Vec<u8>)> = rows
            .iter()
            .filter(|row| row.pseudonym == pseudonym)
            .map(|row| (row.kind.as_str().to_string(), row.ciphertext.clone()))
            .collect();
        found.sort();
        Ok(found)
    }
}

pub struct FailingStore;

impl PseudonymStore for FailingStore {
    fn get_or_create(
        &self,
        _kind: Kind,
        _forward_key: &[u8; 32],
        _max_draws: usize,
        _draw: &mut dyn FnMut() -> String,
        _encrypt: &dyn Fn() -> Result<Vec<u8>, PseudoError>,
    ) -> Result<StoreOutcome, PseudoError> {
        Err(PseudoError::Store("unavailable".to_string()))
    }

    fn find(&self, _pseudonym: &str) -> Result<Vec<(String, Vec<u8>)>, PseudoError> {
        Err(PseudoError::Store("unavailable".to_string()))
    }
}

pub struct ExhaustedStore;

impl PseudonymStore for ExhaustedStore {
    fn get_or_create(
        &self,
        _kind: Kind,
        _forward_key: &[u8; 32],
        _max_draws: usize,
        _draw: &mut dyn FnMut() -> String,
        _encrypt: &dyn Fn() -> Result<Vec<u8>, PseudoError>,
    ) -> Result<StoreOutcome, PseudoError> {
        Ok(StoreOutcome::Exhausted)
    }

    fn find(&self, _pseudonym: &str) -> Result<Vec<(String, Vec<u8>)>, PseudoError> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
pub struct FindFailingStore {
    inner: MemoryStore,
}

impl PseudonymStore for FindFailingStore {
    fn get_or_create(
        &self,
        kind: Kind,
        forward_key: &[u8; 32],
        max_draws: usize,
        draw: &mut dyn FnMut() -> String,
        encrypt: &dyn Fn() -> Result<Vec<u8>, PseudoError>,
    ) -> Result<StoreOutcome, PseudoError> {
        self.inner
            .get_or_create(kind, forward_key, max_draws, draw, encrypt)
    }

    fn find(&self, _pseudonym: &str) -> Result<Vec<(String, Vec<u8>)>, PseudoError> {
        Err(PseudoError::Store("unavailable".to_string()))
    }
}
