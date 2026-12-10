use crate::domain::errors::PseudoError;
use crate::infrastructure::errors::DataDirError;

impl From<rusqlite::Error> for PseudoError {
    fn from(error: rusqlite::Error) -> Self {
        PseudoError::Store(error.to_string())
    }
}

impl From<rusqlite::Error> for DataDirError {
    fn from(error: rusqlite::Error) -> Self {
        DataDirError::Pseudonymization(error.into())
    }
}
