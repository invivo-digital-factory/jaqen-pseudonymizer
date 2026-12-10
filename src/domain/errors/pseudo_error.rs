use std::path::{Path, PathBuf};

pub const DEFAULT_REMEDY: &str = "empty JAQEN_DATA_DIR to start a new mapping";

#[derive(Debug, thiserror::Error)]
pub enum PseudoError {
    #[error("no data directory could be determined")]
    NoDataDir,
    #[error("cannot {action} {}: {source}", path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "the pseudonym store {} exists but its secret {} is missing, so stored pseudonyms can no longer be translated back; {remedy}",
        store.display(),
        secret.display()
    )]
    MissingSecret {
        store: PathBuf,
        secret: PathBuf,
        remedy: String,
    },
    #[error("the pseudonym secret {} is corrupt; {remedy}", path.display())]
    CorruptSecret { path: PathBuf, remedy: String },
    #[error(
        "the pseudonym store {} was created with another secret; {remedy}",
        store.display()
    )]
    SecretMismatch { store: PathBuf, remedy: String },
    #[error("the pseudonym store {} cannot use WAL journaling (got {mode})", store.display())]
    WalUnavailable { store: PathBuf, mode: String },
    #[error("pseudonym store error: {0}")]
    Store(String),
    #[error("system randomness unavailable: {0}")]
    Random(String),
    #[error("encryption of a mapping entry failed")]
    Crypto,
}

impl PseudoError {
    pub fn io(action: &'static str, path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }

    pub fn missing_secret(store: PathBuf, secret: PathBuf) -> Self {
        Self::MissingSecret {
            store,
            secret,
            remedy: DEFAULT_REMEDY.to_string(),
        }
    }

    pub fn corrupt_secret(path: PathBuf) -> Self {
        Self::CorruptSecret {
            path,
            remedy: DEFAULT_REMEDY.to_string(),
        }
    }

    pub fn secret_mismatch(store: PathBuf) -> Self {
        Self::SecretMismatch {
            store,
            remedy: DEFAULT_REMEDY.to_string(),
        }
    }

    pub fn with_remedy(self, text: impl Into<String>) -> Self {
        match self {
            Self::MissingSecret { store, secret, .. } => Self::MissingSecret {
                store,
                secret,
                remedy: text.into(),
            },
            Self::CorruptSecret { path, .. } => Self::CorruptSecret {
                path,
                remedy: text.into(),
            },
            Self::SecretMismatch { store, .. } => Self::SecretMismatch {
                store,
                remedy: text.into(),
            },
            other => other,
        }
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    fn every_message() -> Vec<String> {
        let path = PathBuf::from("/data/secret");
        let store = PathBuf::from("/data/mapping.sqlite");
        [
            PseudoError::NoDataDir,
            PseudoError::io("read", &path, std::io::Error::other("denied")),
            PseudoError::missing_secret(store.clone(), path.clone()),
            PseudoError::corrupt_secret(path),
            PseudoError::secret_mismatch(store.clone()),
            PseudoError::WalUnavailable {
                store,
                mode: "delete".into(),
            },
            PseudoError::Store("busy".into()),
            PseudoError::Random("none".into()),
            PseudoError::Crypto,
        ]
        .iter()
        .map(ToString::to_string)
        .collect()
    }

    #[test]
    fn aucun_message_ne_nomme_scarif() {
        for message in every_message() {
            assert!(!message.contains("SCARIF"), "{message}");
            assert!(!message.contains("scarif-database-mcp"), "{message}");
        }
    }

    #[test]
    fn un_secret_absent_avec_le_remede_de_scarif_garde_le_message_de_scarif() {
        let error = PseudoError::missing_secret(
            PathBuf::from("/data/mapping.sqlite"),
            PathBuf::from("/data/secret"),
        )
        .with_remedy("run `scarif-database-mcp mapping purge` to start a new mapping");
        assert_eq!(
            error.to_string(),
            "the pseudonym store /data/mapping.sqlite exists but its secret /data/secret is missing, so stored pseudonyms can no longer be translated back; run `scarif-database-mcp mapping purge` to start a new mapping"
        );
    }

    #[test]
    fn un_secret_corrompu_et_un_secret_different_prennent_le_remede_pose() {
        let remedy = "run `scarif-database-mcp mapping purge` to start a new mapping";
        assert_eq!(
            PseudoError::corrupt_secret(PathBuf::from("/data/secret"))
                .with_remedy(remedy)
                .to_string(),
            "the pseudonym secret /data/secret is corrupt; run `scarif-database-mcp mapping purge` to start a new mapping"
        );
        assert_eq!(
            PseudoError::secret_mismatch(PathBuf::from("/data/mapping.sqlite"))
                .with_remedy(remedy)
                .to_string(),
            "the pseudonym store /data/mapping.sqlite was created with another secret; run `scarif-database-mcp mapping purge` to start a new mapping"
        );
    }

    #[test]
    fn les_autres_erreurs_ignorent_le_remede() {
        assert_eq!(
            PseudoError::Crypto.with_remedy("anything").to_string(),
            PseudoError::Crypto.to_string()
        );
    }

    #[test]
    fn sans_remede_pose_un_secret_absent_conseille_de_vider_le_dossier() {
        let message =
            PseudoError::missing_secret(PathBuf::from("/s"), PathBuf::from("/k")).to_string();
        assert!(message.ends_with("empty JAQEN_DATA_DIR to start a new mapping"));
    }
}
