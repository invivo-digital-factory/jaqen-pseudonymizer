use std::path::Path;
use std::process::ExitCode;

use super::config::data_dir_from_env;
use crate::application::use_cases::pseudonymize_texts::PseudonymizeTexts;
use crate::domain::services::keys::Keys;
use crate::domain::services::pseudonymizer::Pseudonymizer;
use crate::domain::types::{GeneratorConfig, Ipv4Pool};
use crate::infrastructure::data_sources::data_directory::open_data_directory;
use crate::infrastructure::errors::DataDirError;
use crate::infrastructure::repositories::sqlite_pseudonym_store::SqlitePseudonymStore;
use crate::presentation::pseudonymize::PseudonymizeHandler;

pub fn open_pseudonymize_texts(
    data_dir: &Path,
    config: GeneratorConfig,
) -> Result<PseudonymizeTexts, DataDirError> {
    let directory = open_data_directory(data_dir)?;
    let keys = Keys::new(directory.secret);
    let store = SqlitePseudonymStore::open(&directory.store_path, &keys.key_check())?;
    Ok(PseudonymizeTexts::new(
        Pseudonymizer::new(keys, config),
        Box::new(store),
    ))
}

pub fn pseudonymize_handler(data_dir: &Path) -> Result<PseudonymizeHandler, String> {
    let config = GeneratorConfig {
        ipv4_pool: Ipv4Pool::DocumentationNetworksThenIpv6,
        ..GeneratorConfig::default()
    };
    let use_case = open_pseudonymize_texts(data_dir, config).map_err(|error| error.to_string())?;
    Ok(PseudonymizeHandler::new(use_case))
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

#[cfg(test)]
mod unit {
    use super::*;
    use crate::domain::types::Kind;
    use crate::infrastructure::data_sources::data_directory::{SECRET_FILE, STORE_FILE};
    use crate::infrastructure::repositories::sqlite_pseudonym_store::companion_files;
    use std::os::unix::fs::PermissionsExt;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn known_pseudonym(dir: &Path) -> String {
        open_pseudonymize_texts(dir, GeneratorConfig::default())
            .unwrap()
            .pseudonymize_value(Kind::Email, "alice@example.org")
            .text
    }

    #[test]
    fn un_repertoire_vide_recoit_une_base() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("data");
        open_pseudonymize_texts(&dir, GeneratorConfig::default()).unwrap();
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
        let error = open_pseudonymize_texts(root.path(), GeneratorConfig::default())
            .err()
            .unwrap();
        assert!(matches!(error, DataDirError::MissingSecret { .. }));
    }

    #[test]
    fn un_secret_remplace_est_refuse() {
        let root = tempfile::tempdir().unwrap();
        known_pseudonym(root.path());
        std::fs::write(root.path().join(SECRET_FILE), [7u8; 32]).unwrap();
        let error = open_pseudonymize_texts(root.path(), GeneratorConfig::default())
            .err()
            .unwrap();
        assert!(matches!(error, DataDirError::SecretMismatch { .. }));
    }

    #[test]
    fn la_base_et_ses_fichiers_wal_et_shm_sont_prives_apres_une_ecriture() {
        let root = tempfile::tempdir().unwrap();
        let pseudonymizer =
            open_pseudonymize_texts(root.path(), GeneratorConfig::default()).unwrap();
        pseudonymizer.pseudonymize_value(Kind::Email, "alice@example.org");
        let store = root.path().join(STORE_FILE);
        assert_eq!(mode(&store), 0o600);
        for companion in companion_files(&store) {
            if companion.exists() {
                assert_eq!(mode(&companion), 0o600, "{}", companion.display());
            }
        }
    }

    #[test]
    fn une_base_preexistante_en_0644_ressort_en_0600() {
        let root = tempfile::tempdir().unwrap();
        known_pseudonym(root.path());
        let store = root.path().join(STORE_FILE);
        std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o644)).unwrap();
        open_pseudonymize_texts(root.path(), GeneratorConfig::default()).unwrap();
        assert_eq!(mode(&store), 0o600);
    }

    #[test]
    fn un_pseudonyme_se_traduit_en_retour_sur_la_vraie_base() {
        let root = tempfile::tempdir().unwrap();
        let pseudonymizer =
            open_pseudonymize_texts(root.path(), GeneratorConfig::default()).unwrap();
        let pseudonym = pseudonymizer.pseudonymize_value(Kind::Email, "alice@example.org");
        assert_eq!(
            pseudonymizer.reverse(&pseudonym.text).unwrap(),
            Some((Kind::Email, "alice@example.org".to_string()))
        );
    }
}
