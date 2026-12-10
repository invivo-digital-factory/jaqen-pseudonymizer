use std::ffi::OsString;
use std::path::PathBuf;

pub const DATA_DIR_VAR: &str = "JAQEN_DATA_DIR";
const DIRECTORY_NAME: &str = "jaqen";

pub fn resolve_data_dir(
    explicit: Option<OsString>,
    data_home: Option<PathBuf>,
) -> Result<PathBuf, String> {
    match explicit.filter(|value| !value.is_empty()) {
        Some(value) => {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                Ok(path)
            } else {
                Err(format!("{DATA_DIR_VAR} must be an absolute path"))
            }
        }
        None => data_home
            .map(|home| home.join(DIRECTORY_NAME))
            .ok_or_else(|| {
                format!(
                    "no data directory could be determined; set {DATA_DIR_VAR} to an absolute path"
                )
            }),
    }
}

pub fn data_dir_from_env() -> Result<PathBuf, String> {
    resolve_data_dir(
        std::env::var_os(DATA_DIR_VAR),
        directories::BaseDirs::new().map(|dirs| dirs.data_dir().to_path_buf()),
    )
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn un_chemin_absolu_explicite_est_retenu() {
        let resolved = resolve_data_dir(Some("/srv/jaqen".into()), Some("/home/data".into()));
        assert_eq!(resolved, Ok(PathBuf::from("/srv/jaqen")));
    }

    #[test]
    fn un_chemin_relatif_est_refuse() {
        let resolved = resolve_data_dir(Some("relative/dir".into()), Some("/home/data".into()));
        assert!(resolved.unwrap_err().contains(DATA_DIR_VAR));
    }

    #[test]
    fn sans_variable_le_dossier_est_celui_de_jaqen_dans_les_donnees_du_systeme() {
        let resolved = resolve_data_dir(None, Some("/home/data".into()));
        assert_eq!(resolved, Ok(PathBuf::from("/home/data/jaqen")));
    }

    #[test]
    fn une_variable_vide_vaut_une_variable_absente() {
        let resolved = resolve_data_dir(Some("".into()), Some("/home/data".into()));
        assert_eq!(resolved, Ok(PathBuf::from("/home/data/jaqen")));
    }

    #[test]
    fn sans_variable_ni_donnees_du_systeme_aucun_dossier_n_est_resolu() {
        assert!(resolve_data_dir(None, None).is_err());
    }
}
