use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use super::secret_file;
use crate::domain::services::keys::SECRET_LEN;
use crate::infrastructure::errors::DataDirError;

pub const SECRET_FILE: &str = "secret";
pub const STORE_FILE: &str = "mapping.sqlite";
const PRIVATE_DIR_MODE: u32 = 0o700;

pub struct DataDirectory {
    pub secret: [u8; SECRET_LEN],
    pub store_path: PathBuf,
}

pub fn open_data_directory(data_dir: &Path) -> Result<DataDirectory, DataDirError> {
    create_private_dir(data_dir)?;
    let secret_path = data_dir.join(SECRET_FILE);
    let store_path = data_dir.join(STORE_FILE);
    if store_path.exists() && !secret_path.exists() {
        return Err(DataDirError::missing_secret(store_path, secret_path));
    }
    let secret = secret_file::load_or_create(&secret_path)?;
    Ok(DataDirectory { secret, store_path })
}

fn create_private_dir(path: &Path) -> Result<(), DataDirError> {
    DirBuilder::new()
        .recursive(true)
        .mode(PRIVATE_DIR_MODE)
        .create(path)
        .map_err(|source| DataDirError::io("create", path, source))
}

#[cfg(test)]
mod unit {
    #[test]
    fn un_secret_existant_aux_droits_ouverts_repasse_en_prive() {
        let root = tempfile::tempdir().unwrap();
        let secret_path = root.path().join(SECRET_FILE);
        std::fs::write(&secret_path, [9u8; SECRET_LEN]).unwrap();
        std::fs::set_permissions(&secret_path, std::fs::Permissions::from_mode(0o644)).unwrap();
        let opened = open_data_directory(root.path()).unwrap();
        assert_eq!(mode(&secret_path), 0o600);
        assert_eq!(opened.secret, [9u8; SECRET_LEN]);
    }

    #[test]
    fn un_secret_partiel_est_attendu_jusqu_a_sa_fin_d_ecriture() {
        let root = tempfile::tempdir().unwrap();
        let secret_path = root.path().join(SECRET_FILE);
        std::fs::write(&secret_path, [7u8; 5]).unwrap();
        let writer_path = secret_path.clone();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            std::fs::write(writer_path, [7u8; SECRET_LEN]).unwrap();
        });
        let loaded = secret_file::load_or_create(&secret_path).unwrap();
        writer.join().unwrap();
        assert_eq!(loaded, [7u8; SECRET_LEN]);
    }

    #[test]
    fn un_secret_trop_long_est_refuse_sans_attendre() {
        let root = tempfile::tempdir().unwrap();
        let secret_path = root.path().join(SECRET_FILE);
        std::fs::write(&secret_path, [7u8; SECRET_LEN + 1]).unwrap();
        let started = std::time::Instant::now();
        let error = secret_file::load_or_create(&secret_path).err().unwrap();
        assert!(matches!(error, DataDirError::CorruptSecret { .. }));
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
    }

    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn un_repertoire_vide_recoit_un_secret_prive_et_un_dossier_prive() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("data");
        let opened = open_data_directory(&dir).unwrap();
        assert_eq!(std::fs::read(dir.join(SECRET_FILE)).unwrap(), opened.secret);
        assert_eq!(mode(&dir.join(SECRET_FILE)), 0o600);
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(opened.store_path, dir.join(STORE_FILE));
    }

    #[test]
    fn la_reouverture_rend_le_meme_secret() {
        let root = tempfile::tempdir().unwrap();
        let first = open_data_directory(root.path()).unwrap();
        assert_eq!(
            open_data_directory(root.path()).unwrap().secret,
            first.secret
        );
    }

    #[test]
    fn une_base_sans_secret_est_refusee() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join(STORE_FILE), b"").unwrap();
        let error = open_data_directory(root.path()).err().unwrap();
        assert!(matches!(error, DataDirError::MissingSecret { .. }));
    }

    #[test]
    fn un_secret_de_mauvaise_longueur_est_refuse() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join(SECRET_FILE), [7u8; 5]).unwrap();
        let error = open_data_directory(root.path()).err().unwrap();
        assert!(matches!(error, DataDirError::CorruptSecret { .. }));
    }
}
