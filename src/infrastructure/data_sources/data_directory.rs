use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use super::secret_file;
use crate::domain::errors::PseudoError;
use crate::domain::services::keys::Keys;
use crate::domain::services::pseudonymizer::Pseudonymizer;
use crate::domain::types::GeneratorConfig;
use crate::infrastructure::repositories::sqlite_pseudonym_store::SqlitePseudonymStore;

pub const SECRET_FILE: &str = "secret";
pub const STORE_FILE: &str = "mapping.sqlite";
const PRIVATE_DIR_MODE: u32 = 0o700;

pub fn open_pseudonymizer(
    data_dir: &Path,
    config: GeneratorConfig,
) -> Result<Pseudonymizer, PseudoError> {
    create_private_dir(data_dir)?;
    let secret_path = data_dir.join(SECRET_FILE);
    let store_path = data_dir.join(STORE_FILE);
    if store_path.exists() && !secret_path.exists() {
        return Err(PseudoError::missing_secret(store_path, secret_path));
    }
    let keys = Keys::new(secret_file::load_or_create(&secret_path)?);
    let store = SqlitePseudonymStore::open(&store_path, &keys.key_check())?;
    Ok(Pseudonymizer::new(keys, Box::new(store), config))
}

fn create_private_dir(path: &Path) -> Result<(), PseudoError> {
    DirBuilder::new()
        .recursive(true)
        .mode(PRIVATE_DIR_MODE)
        .create(path)
        .map_err(|source| PseudoError::io("create", path, source))
}

#[cfg(test)]
mod unit {
    use super::*;
    use crate::domain::types::Kind;
    use std::os::unix::fs::PermissionsExt;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn known_pseudonym(dir: &Path) -> String {
        open_pseudonymizer(dir, GeneratorConfig::default())
            .unwrap()
            .pseudonymize(Kind::Email, "alice@example.org")
            .text
    }

    #[test]
    fn un_repertoire_vide_recoit_un_secret_prive_un_dossier_prive_et_une_base() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("data");
        open_pseudonymizer(&dir, GeneratorConfig::default()).unwrap();
        assert_eq!(std::fs::read(dir.join(SECRET_FILE)).unwrap().len(), 32);
        assert_eq!(mode(&dir.join(SECRET_FILE)), 0o600);
        assert_eq!(mode(&dir), 0o700);
        assert!(dir.join(STORE_FILE).exists());
    }

    #[test]
    fn la_reouverture_rend_le_meme_pseudonyme_pour_le_meme_texte() {
        let root = tempfile::tempdir().unwrap();
        let first = known_pseudonym(root.path());
        assert_eq!(known_pseudonym(root.path()), first);
    }

    #[test]
    fn une_base_sans_secret_est_refusee() {
        let root = tempfile::tempdir().unwrap();
        known_pseudonym(root.path());
        std::fs::remove_file(root.path().join(SECRET_FILE)).unwrap();
        let error = open_pseudonymizer(root.path(), GeneratorConfig::default())
            .err()
            .unwrap();
        assert!(matches!(error, PseudoError::MissingSecret { .. }));
    }

    #[test]
    fn un_secret_remplace_est_refuse() {
        let root = tempfile::tempdir().unwrap();
        known_pseudonym(root.path());
        std::fs::write(root.path().join(SECRET_FILE), [7u8; 32]).unwrap();
        let error = open_pseudonymizer(root.path(), GeneratorConfig::default())
            .err()
            .unwrap();
        assert!(matches!(error, PseudoError::SecretMismatch { .. }));
    }

    #[test]
    fn un_secret_de_mauvaise_longueur_est_refuse() {
        let root = tempfile::tempdir().unwrap();
        known_pseudonym(root.path());
        std::fs::write(root.path().join(SECRET_FILE), [7u8; 5]).unwrap();
        let error = open_pseudonymizer(root.path(), GeneratorConfig::default())
            .err()
            .unwrap();
        assert!(matches!(error, PseudoError::CorruptSecret { .. }));
    }
}
