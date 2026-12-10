use std::sync::Arc;

use crate::domain::errors::PseudoError;
use crate::domain::repositories::PseudonymStore;
use crate::domain::services::detect::detect_spans;
use crate::domain::services::pseudonymizer::Pseudonymizer;
use crate::domain::services::text_replacement::replace_spans;
use crate::domain::services::typed_text::typed_text;
use crate::domain::types::{Kind, Pseudonym, ReplacedText, Span, StoreOutcome};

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

const MAX_DRAWS: usize = 64;

#[derive(Clone)]
pub struct PseudonymizeTexts {
    pseudonymizer: Arc<Pseudonymizer>,
    store: Arc<dyn PseudonymStore>,
}

impl PseudonymizeTexts {
    pub fn new(pseudonymizer: Pseudonymizer, store: Box<dyn PseudonymStore>) -> Self {
        Self {
            pseudonymizer: Arc::new(pseudonymizer),
            store: Arc::from(store),
        }
    }

    pub fn execute(
        &self,
        texts: &[String],
    ) -> Result<Vec<PseudonymizedText>, PseudonymizeTextsError> {
        texts.iter().map(|text| self.pseudonymize(text)).collect()
    }

    pub fn pseudonymize_value(&self, kind: Kind, value: &str) -> Pseudonym {
        if value.trim().is_empty() {
            return Pseudonym {
                text: value.to_string(),
                reversible: false,
                exhausted: false,
                unavailable: false,
            };
        }
        let normalized = self.pseudonymizer.normalize(value);
        let seed = self.pseudonymizer.seed(kind, &normalized);
        let mut draw = self.pseudonymizer.drawer(kind, &normalized, seed);
        if !kind.is_reversible() {
            return Pseudonym {
                text: draw(),
                reversible: false,
                exhausted: false,
                unavailable: false,
            };
        }
        let outcome = self
            .store
            .get_or_create(kind, &seed, MAX_DRAWS, &mut draw, &|| {
                self.pseudonymizer.encrypt(kind, &normalized)
            });
        match outcome {
            Ok(StoreOutcome::Known(text) | StoreOutcome::Created(text)) => Pseudonym {
                text,
                reversible: true,
                exhausted: false,
                unavailable: false,
            },
            Ok(StoreOutcome::Exhausted) => {
                tracing::warn!(
                    kind = kind.as_str(),
                    "pseudonym namespace exhausted; an opaque token replaces the value"
                );
                self.pseudonymizer
                    .opaque_pseudonym(kind, &seed, true, false)
            }
            Err(error) => {
                tracing::warn!(
                    kind = kind.as_str(),
                    %error,
                    "pseudonym store unavailable; an opaque token replaces the value"
                );
                self.pseudonymizer
                    .opaque_pseudonym(kind, &seed, false, true)
            }
        }
    }

    pub fn reverse(&self, text: &str) -> Result<Option<(Kind, String)>, PseudoError> {
        let rows = self.store.find(text)?;
        Ok(self.pseudonymizer.decrypt_rows(rows))
    }

    pub fn replace(&self, text: &str) -> Result<ReplacedText, PseudonymizeTextsError> {
        self.replace_spans_of(text, &detect_spans(text))
    }

    fn replace_spans_of(
        &self,
        text: &str,
        spans: &[Span],
    ) -> Result<ReplacedText, PseudonymizeTextsError> {
        let mut ordered = spans.to_vec();
        ordered.sort_by_key(|span| std::cmp::Reverse(span.start));
        let mut replacements = Vec::new();
        for span in ordered {
            let Some(fragment) = text.get(span.start..span.end) else {
                continue;
            };
            if self.is_emitted_pseudonym(fragment)? {
                continue;
            }
            replacements.push((span, self.pseudonymize_value(span.kind, fragment)));
        }
        let replaced = replace_spans(text, &replacements);
        if let Some(kind) = replaced.exhausted {
            return Err(PseudonymizeTextsError::NamespaceExhausted(kind));
        }
        if replaced.unavailable {
            return Err(PseudonymizeTextsError::StoreUnavailable);
        }
        Ok(replaced)
    }

    fn is_emitted_pseudonym(&self, fragment: &str) -> Result<bool, PseudonymizeTextsError> {
        match self.reverse(fragment) {
            Ok(found) => Ok(found.is_some()),
            Err(error) => {
                tracing::warn!(%error, "pseudonym store lookup failed");
                Err(PseudonymizeTextsError::StoreUnavailable)
            }
        }
    }

    fn pseudonymize(&self, text: &str) -> Result<PseudonymizedText, PseudonymizeTextsError> {
        let replaced = self.replace(text)?;
        Ok(PseudonymizedText {
            pseudonymized: replaced.text,
            typed: typed_text(text),
        })
    }
}

#[cfg(test)]
mod unit {
    use super::*;
    use crate::domain::services::keys::Keys;
    use crate::domain::services::test_stores::{
        ExhaustedStore, FailingStore, FindFailingStore, MemoryStore,
    };
    use crate::domain::types::{GeneratorConfig, Ipv4Pool};

    fn secret(offset: u8) -> [u8; 32] {
        std::array::from_fn(|index| index as u8 + offset)
    }

    fn use_case_with(
        offset: u8,
        config: GeneratorConfig,
        store: Box<dyn PseudonymStore>,
    ) -> PseudonymizeTexts {
        PseudonymizeTexts::new(Pseudonymizer::new(Keys::new(secret(offset)), config), store)
    }

    fn use_case(store: Box<dyn PseudonymStore>) -> PseudonymizeTexts {
        use_case_with(0, GeneratorConfig::default(), store)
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

    #[test]
    fn la_meme_cle_et_la_meme_valeur_donnent_le_meme_pseudonyme() {
        let first = use_case(Box::new(MemoryStore::default()));
        let second = use_case(Box::new(MemoryStore::default()));
        let value = "ylwenna.kervadec@canary-mail.fr";
        let pseudonym = first.pseudonymize_value(Kind::Email, value);
        assert_eq!(pseudonym, first.pseudonymize_value(Kind::Email, value));
        assert_eq!(
            pseudonym.text,
            second.pseudonymize_value(Kind::Email, value).text
        );
        assert!(pseudonym.reversible && !pseudonym.exhausted);
        assert_ne!(pseudonym.text, value);
    }

    #[test]
    fn deux_cles_differentes_donnent_des_pseudonymes_differents() {
        let first = use_case(Box::new(MemoryStore::default()));
        let second = use_case_with(
            1,
            GeneratorConfig::default(),
            Box::new(MemoryStore::default()),
        );
        let value = "ylwenna.kervadec@canary-mail.fr";
        assert_ne!(
            first.pseudonymize_value(Kind::Email, value).text,
            second.pseudonymize_value(Kind::Email, value).text
        );
    }

    #[test]
    fn une_valeur_non_reversible_est_generee_sans_toucher_au_magasin() {
        let use_case = use_case(Box::new(FailingStore));
        for kind in [Kind::FirstName, Kind::City, Kind::PostalCode, Kind::Gender] {
            let pseudonym = use_case.pseudonymize_value(kind, "Ylwenna");
            assert!(!pseudonym.reversible && !pseudonym.exhausted, "{kind:?}");
            assert!(!pseudonym.unavailable && !pseudonym.text.is_empty());
        }
    }

    #[test]
    fn un_magasin_qui_echoue_rend_un_jeton_opaque_marque_indisponible() {
        let pseudonym = use_case(Box::new(FailingStore))
            .pseudonymize_value(Kind::Email, "ylwenna.kervadec@canary-mail.fr");
        assert!(pseudonym.unavailable && !pseudonym.exhausted && !pseudonym.reversible);
        assert!(pseudonym.text.starts_with("<email id="));
        assert!(pseudonym.text.ends_with('>'));
    }

    #[test]
    fn un_espace_de_pseudonymes_epuise_rend_un_jeton_opaque_marque_epuise() {
        let pseudonym =
            use_case(Box::new(ExhaustedStore)).pseudonymize_value(Kind::Phone, "06 41 27 83 95");
        assert!(pseudonym.exhausted);
        assert!(pseudonym.text.starts_with("<phone id="));
    }

    #[test]
    fn l_option_ipv6_laisse_passer_plus_de_valeurs_que_les_reseaux_ipv4_de_documentation() {
        let distinct = 1_000;
        let default = use_case(Box::new(MemoryStore::default()));
        let wide = use_case_with(
            0,
            GeneratorConfig {
                ipv4_pool: Ipv4Pool::DocumentationNetworksThenIpv6,
                ..GeneratorConfig::default()
            },
            Box::new(MemoryStore::default()),
        );
        let address = |index: usize| {
            format!(
                "10.{}.{}.{}",
                index / 65_536,
                index / 256 % 256,
                index % 256
            )
        };
        let default_exhausted = (0..distinct).any(|index| {
            default
                .pseudonymize_value(Kind::IpAddress, &address(index))
                .exhausted
        });
        let wide_exhausted = (0..distinct).any(|index| {
            wide.pseudonymize_value(Kind::IpAddress, &address(index))
                .exhausted
        });
        assert!(default_exhausted);
        assert!(!wide_exhausted);
    }

    #[test]
    fn une_valeur_vide_reste_vide() {
        let pseudonym = use_case(Box::new(FailingStore)).pseudonymize_value(Kind::Email, "  ");
        assert_eq!(pseudonym.text, "  ");
        assert!(!pseudonym.exhausted && !pseudonym.unavailable);
    }

    #[test]
    fn un_pseudonyme_se_retraduit_en_valeur_reelle() {
        let use_case = use_case(Box::new(MemoryStore::default()));
        let value = "ylwenna.kervadec@canary-mail.fr";
        let pseudonym = use_case.pseudonymize_value(Kind::Email, value);
        assert_eq!(
            use_case.reverse(&pseudonym.text).unwrap(),
            Some((Kind::Email, value.to_string()))
        );
        assert_eq!(use_case.reverse("inconnu@example.org").unwrap(), None);
    }

    #[test]
    fn les_pseudonymes_d_un_secret_fixe_sont_ceux_de_scarif() {
        let use_case = use_case(Box::new(MemoryStore::default()));
        assert_eq!(
            use_case
                .pseudonymize_value(Kind::Email, "ylwenna.kervadec@canary-mail.fr")
                .text,
            "florent.greprocourt45@example.com"
        );
        assert_eq!(
            use_case
                .pseudonymize_value(Kind::IpAddress, "10.12.34.56")
                .text,
            "203.0.113.200"
        );
    }

    #[test]
    fn la_sortie_egale_celle_de_scarif_sur_les_textes_figes() {
        let frozen = [
            (
                "Contact : ylwenna.kervadec@canary-mail.fr, tél 06 41 27 83 95.",
                "Contact : florent.greprocourt45@example.com, tél 06 39 98 04 52.",
            ),
            (
                "Appeler Mme Ylwenna Kervadec au 06 41 27 83 95",
                "Appeler Mme Adolphe Saufralard au 06 39 98 04 52",
            ),
            ("RAS", "RAS"),
            ("", ""),
            (
                "ylwenna.kervadec@canary-mail.fr",
                "florent.greprocourt45@example.com",
            ),
            (
                "écrire à ylwenna.kervadec@canary-mail.fr ou ylwenna.kervadec@canary-mail.fr",
                "écrire à florent.greprocourt45@example.com ou florent.greprocourt45@example.com",
            ),
            (
                "livraison au 12 rue des Quenvrelles, merci",
                "livraison au 106 rue des Peupliers, merci",
            ),
            (
                "serveur 10.1.2.3, siret 732 829 320 00074",
                "serveur 192.0.2.15, siret 290 121 367 39903",
            ),
            (
                "virement FR1420041010050500013M02606 pour M. Hazvekmor",
                "virement FR7699999298149986549377705 pour M. Blévaibert",
            ),
            (
                "écrit à o.hazvekmor@canary-mail.fr",
                "écrit à edmee.depaizet61@example.org",
            ),
            (
                "NIR 2851175123456 22 et carte 4111 1111 1111 1111",
                "NIR 2830732813023 59 et carte 4000 0018 4106 6897",
            ),
            (
                "Dupont a appelé Jean Martin hier",
                "Sedoulilard a appelé Virgile Lébronssier hier",
            ),
        ];
        let use_case = use_case(Box::new(MemoryStore::default()));
        for (input, expected) in frozen {
            assert_eq!(use_case.replace(input).unwrap().text, expected, "{input}");
        }
    }

    #[test]
    fn les_types_rendus_suivent_l_ordre_de_remplacement_sans_les_fragments_deja_emis() {
        let use_case = use_case(Box::new(MemoryStore::default()));
        let emitted = use_case.pseudonymize_value(Kind::Email, "a.b1@example.org");
        let text = format!(
            "mail {} puis ylwenna.kervadec@canary-mail.fr tél 06 41 27 83 95",
            emitted.text
        );
        let replaced = use_case.replace(&text).unwrap();
        assert_eq!(replaced.kinds, vec![Kind::Phone, Kind::Email]);
        assert!(
            replaced
                .text
                .starts_with(&format!("mail {} puis ", emitted.text))
        );
    }

    #[test]
    fn un_span_hors_du_texte_est_ignore() {
        let use_case = use_case(Box::new(MemoryStore::default()));
        let spans = [Span {
            start: 2,
            end: 99,
            kind: Kind::Email,
        }];
        let replaced = use_case.replace_spans_of("abc", &spans).unwrap();
        assert_eq!(replaced.text, "abc");
        assert!(replaced.kinds.is_empty());
    }

    #[test]
    fn une_recherche_en_panne_alors_que_l_ecriture_reussit_fait_echouer_le_passage() {
        let use_case = use_case(Box::new(FindFailingStore::default()));
        let value = "ylwenna.kervadec@canary-mail.fr";
        let emitted = use_case.pseudonymize_value(Kind::Email, value);
        assert!(emitted.reversible && !emitted.unavailable);
        assert!(use_case.reverse(&emitted.text).is_err());
        let result = use_case.execute(&texts(&[emitted.text.as_str()]));
        assert_eq!(result, Err(PseudonymizeTextsError::StoreUnavailable));
    }
}
