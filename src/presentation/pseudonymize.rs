use std::io::{Read, Write};
use std::process::ExitCode;

use serde::{Deserialize, Serialize};

use crate::application::use_cases::pseudonymize_texts::PseudonymizeTexts;

pub const DETECTOR_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Deserialize)]
struct Request {
    texts: Vec<String>,
}

#[derive(Serialize)]
struct Response {
    version: &'static str,
    texts: Vec<ResponseText>,
}

#[derive(Serialize)]
struct ResponseText {
    pseudonymized: String,
    typed: String,
}

pub struct PseudonymizeHandler {
    pseudonymize_texts: PseudonymizeTexts,
}

impl PseudonymizeHandler {
    pub fn new(pseudonymize_texts: PseudonymizeTexts) -> Self {
        Self { pseudonymize_texts }
    }

    pub fn respond(&self, input: &str) -> Result<String, String> {
        let request: Request = serde_json::from_str(input).map_err(|error| {
            format!(
                "invalid input: expected {{\"texts\": [string, ...]}} ({:?} error at line {} column {})",
                error.classify(),
                error.line(),
                error.column()
            )
        })?;
        let texts = self
            .pseudonymize_texts
            .execute(&request.texts)
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(|text| ResponseText {
                pseudonymized: text.pseudonymized,
                typed: text.typed,
            })
            .collect();
        serde_json::to_string(&Response {
            version: DETECTOR_VERSION,
            texts,
        })
        .map_err(|error| format!("cannot encode output: {error}"))
    }

    pub fn run(&self, mut stdin: impl Read, mut stdout: impl Write) -> ExitCode {
        let mut input = String::new();
        if let Err(error) = stdin.read_to_string(&mut input) {
            eprintln!("cannot read standard input: {error}");
            return ExitCode::FAILURE;
        }
        match self.respond(&input) {
            Ok(output) => match writeln!(stdout, "{output}").and_then(|()| stdout.flush()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("cannot write standard output: {error}");
                    ExitCode::FAILURE
                }
            },
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(test)]
mod unit {
    use std::sync::Arc;

    use super::*;
    use crate::domain::services::keys::Keys;
    use crate::domain::services::pseudonymizer::Pseudonymizer;
    use crate::domain::services::test_stores::MemoryStore;
    use crate::domain::types::GeneratorConfig;

    fn handler() -> PseudonymizeHandler {
        let keys = Keys::new(std::array::from_fn(|index| index as u8));
        let pseudonymizer = Pseudonymizer::new(
            keys,
            Box::new(MemoryStore::default()),
            GeneratorConfig::default(),
        );
        PseudonymizeHandler::new(PseudonymizeTexts::new(Arc::new(pseudonymizer)))
    }

    #[test]
    fn la_reponse_porte_la_version_du_crate_et_les_textes() {
        let output = handler().respond(r#"{"texts": ["RAS"]}"#).unwrap();
        assert_eq!(
            output,
            format!(
                r#"{{"version":"{}","texts":[{{"pseudonymized":"RAS","typed":"RAS"}}]}}"#,
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn une_liste_vide_rend_une_liste_vide_avec_la_version() {
        let output = handler().respond(r#"{"texts": []}"#).unwrap();
        assert_eq!(
            output,
            format!(
                r#"{{"version":"{}","texts":[]}}"#,
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn une_entree_invalide_est_decrite_sans_recopier_sa_valeur() {
        let secret = "ylwenna.kervadec@canary-mail.fr";
        for input in [
            format!(r#"{{"texts": "{secret}"}}"#),
            format!(r#""{secret}""#),
            format!(r#"{{"texts": ["ok", 33641278395, "{secret}"]}}"#),
            format!("{secret} pas du json"),
        ] {
            let message = handler().respond(&input).unwrap_err();
            assert!(!message.contains(secret) && !message.contains("33641278395"));
            assert!(message.starts_with("invalid input"));
        }
    }

    #[test]
    fn la_sortie_est_une_ligne_terminee_par_un_saut_de_ligne() {
        let mut output = Vec::new();
        let code = handler().run(r#"{"texts": ["RAS"]}"#.as_bytes(), &mut output);
        assert_eq!(code, ExitCode::SUCCESS);
        let text = String::from_utf8(output).unwrap();
        assert!(text.ends_with('\n') && text.matches('\n').count() == 1);
    }

    #[test]
    fn un_echec_n_ecrit_rien_sur_la_sortie() {
        let mut output = Vec::new();
        let code = handler().run("pas du json".as_bytes(), &mut output);
        assert_eq!(code, ExitCode::FAILURE);
        assert!(output.is_empty());
    }

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }

    #[test]
    fn une_entree_non_utf8_echoue_sans_rien_ecrire_sur_la_sortie() {
        let mut output = Vec::new();
        let code = handler().run(&[0xff, 0xfe, b'{'][..], &mut output);
        assert_eq!(code, ExitCode::FAILURE);
        assert!(output.is_empty());
    }

    #[test]
    fn une_sortie_fermee_echoue() {
        let code = handler().run(r#"{"texts": ["RAS"]}"#.as_bytes(), FailingWriter);
        assert_eq!(code, ExitCode::FAILURE);
    }
}
