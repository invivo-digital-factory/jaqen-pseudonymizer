use std::sync::Arc;

use crate::domain::services::detect::detect_spans;
use crate::domain::services::pseudonymizer::Pseudonymizer;
use crate::domain::services::text_replacement::replace_spans;
use crate::domain::services::typed_text::typed_text;
use crate::domain::types::Kind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PseudonymizedText {
    pub pseudonymized: String,
    pub typed: String,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PseudonymizeTextsError {
    #[error("the pseudonym store is unavailable; no output was written")]
    StoreUnavailable,
    #[error("the pseudonym space for kind {} is exhausted; no output was written", .0.as_str())]
    NamespaceExhausted(Kind),
}

#[derive(Clone)]
pub struct PseudonymizeTexts {
    pseudonymizer: Arc<Pseudonymizer>,
}

impl PseudonymizeTexts {
    pub fn new(pseudonymizer: Arc<Pseudonymizer>) -> Self {
        Self { pseudonymizer }
    }

    pub fn execute(
        &self,
        texts: &[String],
    ) -> Result<Vec<PseudonymizedText>, PseudonymizeTextsError> {
        texts.iter().map(|text| self.pseudonymize(text)).collect()
    }

    fn pseudonymize(&self, text: &str) -> Result<PseudonymizedText, PseudonymizeTextsError> {
        let replaced =
            replace_spans(
                text,
                &detect_spans(text),
                &self.pseudonymizer,
                |fragment| match (
                    self.pseudonymizer.looks_like_pseudonym(fragment),
                    self.pseudonymizer.reverse(fragment),
                ) {
                    (Some(shape), Some((issued, _))) => shape == issued,
                    _ => false,
                },
            );
        if let Some(kind) = replaced.exhausted {
            return Err(PseudonymizeTextsError::NamespaceExhausted(kind));
        }
        if replaced.unavailable {
            return Err(PseudonymizeTextsError::StoreUnavailable);
        }
        Ok(PseudonymizedText {
            pseudonymized: replaced.text,
            typed: typed_text(text),
        })
    }
}

#[cfg(test)]
mod unit {
    use super::*;
    use crate::domain::repositories::PseudonymStore;
    use crate::domain::services::keys::Keys;
    use crate::domain::services::test_stores::{ExhaustedStore, FailingStore, MemoryStore};
    use crate::domain::types::GeneratorConfig;

    fn use_case(store: Box<dyn PseudonymStore>) -> PseudonymizeTexts {
        let keys = Keys::new(std::array::from_fn(|index| index as u8));
        PseudonymizeTexts::new(Arc::new(Pseudonymizer::new(
            keys,
            store,
            GeneratorConfig::default(),
        )))
    }

    fn texts(values: &[&str]) -> Vec<String> {
        values.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn chaque_texte_rend_sa_version_pseudonymisee_et_sa_version_typee_dans_l_ordre() {
        let result = use_case(Box::new(MemoryStore::default()))
            .execute(&texts(&[
                "écrire à ylwenna.kervadec@canary-mail.fr",
                "",
                "RAS",
            ]))
            .unwrap();
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].typed, "écrire à EMAIL");
        assert!(!result[0].pseudonymized.contains("kervadec"));
        assert_eq!(result[1].pseudonymized, "");
        assert_eq!(result[2].pseudonymized, "RAS");
        assert_eq!(result[2].typed, "RAS");
    }

    #[test]
    fn un_pseudonyme_deja_produit_n_est_pas_pseudonymise_une_seconde_fois() {
        let use_case = use_case(Box::new(MemoryStore::default()));
        let first = use_case
            .execute(&texts(&["ylwenna.kervadec@canary-mail.fr"]))
            .unwrap();
        let again = use_case
            .execute(&texts(&[first[0].pseudonymized.as_str()]))
            .unwrap();
        assert_eq!(again[0].pseudonymized, first[0].pseudonymized);
    }

    #[test]
    fn un_texte_externe_qui_ressemble_a_un_pseudonyme_sans_etre_emis_par_le_magasin_est_pseudonymise()
     {
        let result = use_case(Box::new(MemoryStore::default()))
            .execute(&texts(&[
                "tester avec jean.dupont@example.com",
                "contact etienne.martin@example.org",
                "serveur 192.0.2.7",
            ]))
            .unwrap();
        assert_eq!(result[0].typed, "tester avec EMAIL");
        assert!(!result[0].pseudonymized.contains("jean.dupont"));
        assert!(!result[1].pseudonymized.contains("etienne.martin"));
        assert!(!result[2].pseudonymized.contains("192.0.2.7"));
        assert_ne!(
            result[0].pseudonymized,
            "tester avec jean.dupont@example.com"
        );
        assert_ne!(
            result[1].pseudonymized,
            "contact etienne.martin@example.org"
        );
        assert_ne!(result[2].pseudonymized, "serveur 192.0.2.7");
    }

    #[test]
    fn repasser_la_sortie_de_jaqen_ne_change_rien_pour_email_telephone_iban_et_ip() {
        let use_case = use_case(Box::new(MemoryStore::default()));
        let first = use_case
            .execute(&texts(&[
                "ylwenna.kervadec@canary-mail.fr",
                "06 41 27 83 95",
                "FR76 3000 6000 0112 3456 7890 189",
                "10.12.34.56",
            ]))
            .unwrap();
        for item in &first {
            let again = use_case
                .execute(&texts(&[item.pseudonymized.as_str()]))
                .unwrap();
            assert_eq!(again[0].pseudonymized, item.pseudonymized);
        }
    }

    #[test]
    fn un_nom_realiste_emis_comme_pseudonyme_n_est_pas_conserve_dans_un_texte_externe() {
        let keys = Keys::new(std::array::from_fn(|index| index as u8));
        let store = MemoryStore::default();
        store
            .get_or_create(
                Kind::LastName,
                &[7; 32],
                1,
                &mut || "Petit".to_string(),
                &|| keys.encrypt(Kind::LastName, "Dupont"),
            )
            .unwrap();
        let pseudonymizer = Pseudonymizer::new(
            Keys::new(std::array::from_fn(|index| index as u8)),
            Box::new(store),
            GeneratorConfig::default(),
        );
        assert!(pseudonymizer.reverse("Petit").is_some());
        let result = PseudonymizeTexts::new(Arc::new(pseudonymizer))
            .execute(&texts(&["rappeler M. Petit demain"]))
            .unwrap();
        assert!(!result[0].pseudonymized.contains("Petit"));
    }

    #[test]
    fn une_forme_email_emise_sous_un_autre_type_n_est_pas_conservee_dans_un_texte_externe() {
        let keys = Keys::new(std::array::from_fn(|index| index as u8));
        let store = MemoryStore::default();
        store
            .get_or_create(
                Kind::Phone,
                &[9; 32],
                1,
                &mut || "florent.greprocourt45@example.com".to_string(),
                &|| keys.encrypt(Kind::Phone, "06 41 27 83 95"),
            )
            .unwrap();
        let pseudonymizer = Pseudonymizer::new(
            Keys::new(std::array::from_fn(|index| index as u8)),
            Box::new(store),
            GeneratorConfig::default(),
        );
        assert!(matches!(
            pseudonymizer.reverse("florent.greprocourt45@example.com"),
            Some((Kind::Phone, _))
        ));
        let result = PseudonymizeTexts::new(Arc::new(pseudonymizer))
            .execute(&texts(&["écrire à florent.greprocourt45@example.com"]))
            .unwrap();
        assert!(
            !result[0]
                .pseudonymized
                .contains("florent.greprocourt45@example.com")
        );
    }

    #[test]
    fn une_forme_reservee_avec_un_magasin_en_panne_fait_echouer_le_passage() {
        let result = use_case(Box::new(FailingStore))
            .execute(&texts(&["tester avec jean.dupont@example.com"]));
        assert_eq!(result, Err(PseudonymizeTextsError::StoreUnavailable));
    }

    #[test]
    fn un_magasin_en_panne_fait_echouer_tout_le_passage() {
        let result = use_case(Box::new(FailingStore))
            .execute(&texts(&["RAS", "ylwenna.kervadec@canary-mail.fr"]));
        assert_eq!(result, Err(PseudonymizeTextsError::StoreUnavailable));
    }

    #[test]
    fn un_espace_de_pseudonymes_epuise_fait_echouer_tout_le_passage() {
        let result = use_case(Box::new(ExhaustedStore)).execute(&texts(&["06 41 27 83 95"]));
        assert_eq!(
            result,
            Err(PseudonymizeTextsError::NamespaceExhausted(Kind::Phone))
        );
    }

    #[test]
    fn le_message_d_echec_ne_contient_aucune_valeur() {
        for error in [
            PseudonymizeTextsError::StoreUnavailable,
            PseudonymizeTextsError::NamespaceExhausted(Kind::IpAddress),
        ] {
            assert!(!error.to_string().contains("canary"));
        }
    }

    #[test]
    fn les_deux_messages_d_echec_se_distinguent() {
        assert_ne!(
            PseudonymizeTextsError::StoreUnavailable.to_string(),
            PseudonymizeTextsError::NamespaceExhausted(Kind::IpAddress).to_string()
        );
    }
}
