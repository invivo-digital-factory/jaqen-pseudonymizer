use std::io::Write;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

fn run(data_dir: &std::path::Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_jaqen"))
        .args(args)
        .env("JAQEN_DATA_DIR", data_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("binary runs");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("input written");
    child.wait_with_output().expect("binary exits")
}

mod e2e {
    use super::*;

    fn batch_of_addresses(range: std::ops::Range<u32>) -> String {
        let addresses: Vec<String> = range
            .map(|index| {
                format!(
                    "\"10.{}.{}.{}\"",
                    index / 65_536 % 256,
                    index / 256 % 256,
                    index % 256
                )
            })
            .collect();
        format!(r#"{{"texts": [{}]}}"#, addresses.join(","))
    }

    #[test]
    fn un_espace_ipv4_rempli_n_empeche_pas_de_nouveaux_passages_de_reussir() {
        let dir = tempfile::tempdir().unwrap();
        let first = run(dir.path(), &[], &batch_of_addresses(0..900));
        assert_eq!(first.status.code(), Some(0));
        let second = run(dir.path(), &[], &batch_of_addresses(900..1_100));
        assert_eq!(second.status.code(), Some(0));
        let body: Value = serde_json::from_slice(&second.stdout).unwrap();
        assert_eq!(body["texts"].as_array().unwrap().len(), 200);
    }

    #[test]
    fn une_entree_valide_donne_le_json_attendu_et_le_code_zero() {
        let dir = tempfile::tempdir().unwrap();
        let output = run(
            dir.path(),
            &[],
            r#"{"texts": ["Appeler Mme Ylwenna Kervadec au 06 41 27 83 95", "RAS"]}"#,
        );
        assert_eq!(output.status.code(), Some(0));
        let body: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
        let texts = body["texts"].as_array().unwrap();
        assert_eq!(texts.len(), 2);
        assert_eq!(texts[0]["typed"], "Appeler Mme PERSON_NAME au PHONE");
        let pseudonymized = texts[0]["pseudonymized"].as_str().unwrap();
        assert!(!pseudonymized.contains("Ylwenna") && !pseudonymized.contains("06 41 27 83 95"));
        assert_eq!(texts[1]["pseudonymized"], "RAS");
        assert_eq!(
            output.stdout.iter().filter(|byte| **byte == b'\n').count(),
            1
        );
    }

    #[test]
    fn une_liste_vide_donne_le_code_zero_et_une_liste_vide() {
        let dir = tempfile::tempdir().unwrap();
        let output = run(dir.path(), &[], r#"{"texts": []}"#);
        assert_eq!(output.status.code(), Some(0));
        let body: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(body["texts"], Value::Array(Vec::new()));
    }

    #[test]
    fn une_entree_invalide_echoue_avec_un_message_sur_stderr_et_rien_sur_stdout() {
        let dir = tempfile::tempdir().unwrap();
        let output = run(
            dir.path(),
            &[],
            r#"{"texts": "ylwenna.kervadec@canary-mail.fr"}"#,
        );
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!stderr.is_empty() && !stderr.contains("kervadec"));
    }

    #[test]
    fn un_argument_inconnu_donne_le_code_deux_une_ligne_d_usage_et_rien_sur_stdout() {
        let dir = tempfile::tempdir().unwrap();
        let output = run(dir.path(), &["pseudonymize"], r#"{"texts": []}"#);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains("usage"));
    }

    #[test]
    fn un_dossier_de_donnees_relatif_est_refuse_sans_rien_ecrire_sur_stdout() {
        let output = run(
            std::path::Path::new("relative/jaqen"),
            &[],
            r#"{"texts": ["RAS"]}"#,
        );
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("JAQEN_DATA_DIR")
        );
    }

    #[test]
    fn le_secret_est_cree_dans_le_dossier_de_jaqen_et_celui_de_scarif_reste_intact() {
        let jaqen_dir = tempfile::tempdir().unwrap();
        let scarif_dir = tempfile::tempdir().unwrap();
        std::fs::write(scarif_dir.path().join("secret"), [3u8; 32]).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_jaqen"))
            .env("JAQEN_DATA_DIR", jaqen_dir.path())
            .env("SCARIF_DATA_DIR", scarif_dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("binary runs");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(br#"{"texts": ["ylwenna.kervadec@canary-mail.fr"]}"#)
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert!(jaqen_dir.path().join("secret").exists());
        assert_eq!(std::fs::read_dir(scarif_dir.path()).unwrap().count(), 1);
        assert_eq!(
            std::fs::read(scarif_dir.path().join("secret")).unwrap(),
            vec![3u8; 32]
        );
    }

    #[test]
    fn rust_log_ecrit_sur_stderr_sans_polluer_la_sortie_standard_ni_fuiter_la_valeur() {
        let dir = tempfile::tempdir().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_jaqen"))
            .env("JAQEN_DATA_DIR", dir.path())
            .env("RUST_LOG", "trace")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("binary runs");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(br#"{"texts": ["ylwenna.kervadec@canary-mail.fr"]}"#)
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 1);
        let body: Value = serde_json::from_str(stdout.trim_end()).unwrap();
        assert!(body.get("version").is_some() && body.get("texts").is_some());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!stderr.contains("kervadec"));
    }

    #[test]
    fn la_version_demandee_est_rendue_sans_toucher_au_dossier_de_donnees() {
        let dir = tempfile::tempdir().unwrap();
        let output = run(dir.path(), &["--version"], "");
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("jaqen {}", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
