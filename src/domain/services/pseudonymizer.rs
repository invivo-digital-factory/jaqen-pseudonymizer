use rand::SeedableRng;
use rand_chacha::ChaCha20Rng;
use unicode_normalization::UnicodeNormalization;

use super::generators;
use super::keys::Keys;
use crate::domain::repositories::PseudonymStore;
use crate::domain::types::{GeneratorConfig, Kind, Pseudonym, StoreOutcome};

const MAX_DRAWS: usize = 64;

pub struct Pseudonymizer {
    keys: Keys,
    store: Box<dyn PseudonymStore>,
    config: GeneratorConfig,
}

impl Pseudonymizer {
    pub fn new(keys: Keys, store: Box<dyn PseudonymStore>, config: GeneratorConfig) -> Self {
        Self {
            keys,
            store,
            config,
        }
    }

    pub fn pseudonymize(&self, kind: Kind, value: &str) -> Pseudonym {
        if value.trim().is_empty() {
            return Pseudonym {
                text: value.to_string(),
                reversible: false,
                exhausted: false,
                unavailable: false,
            };
        }
        let normalized: String = value.nfc().collect();
        let seed = self.keys.seed(kind, &normalized);
        let mut rng = ChaCha20Rng::from_seed(seed);
        if !kind.is_reversible() {
            return Pseudonym {
                text: generators::generate(kind, &normalized, &mut rng, &self.config, 0),
                reversible: false,
                exhausted: false,
                unavailable: false,
            };
        }
        let mut attempt = 0;
        let outcome = self.store.get_or_create(
            kind,
            &seed,
            MAX_DRAWS,
            &mut || {
                let text = generators::generate(kind, &normalized, &mut rng, &self.config, attempt);
                attempt += 1;
                text
            },
            &|| self.keys.encrypt(kind, &normalized),
        );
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
                opaque(kind, &seed, true, false)
            }
            Err(error) => {
                tracing::warn!(
                    kind = kind.as_str(),
                    %error,
                    "pseudonym store unavailable; an opaque token replaces the value"
                );
                opaque(kind, &seed, false, true)
            }
        }
    }

    pub fn reverse(&self, text: &str) -> Option<(Kind, String)> {
        let rows = match self.store.find(text) {
            Ok(rows) => rows,
            Err(error) => {
                tracing::warn!(%error, "pseudonym store lookup failed");
                return None;
            }
        };
        rows.into_iter().find_map(|(kind, ciphertext)| {
            if !kind.is_reversible() {
                return None;
            }
            self.keys
                .decrypt(kind, &ciphertext)
                .map(|value| (kind, value))
        })
    }

    pub fn looks_like_pseudonym(&self, text: &str) -> Option<Kind> {
        generators::recognise(text)
    }

    pub fn opaque_token(&self, label: &str, value: &str) -> String {
        let seed = self
            .keys
            .seed(Kind::PersonName, &format!("opaque\u{0}{label}\u{0}{value}"));
        format!("<{label} id={}>", hex::encode(&seed[..4]))
    }
}

fn opaque(kind: Kind, seed: &[u8; 32], exhausted: bool, unavailable: bool) -> Pseudonym {
    Pseudonym {
        text: format!("<{} id={}>", kind.as_str(), hex::encode(&seed[..4])),
        reversible: false,
        exhausted,
        unavailable,
    }
}

#[cfg(test)]
mod unit {
    use super::*;
    use crate::domain::services::test_stores::{ExhaustedStore, FailingStore, MemoryStore};
    use crate::domain::types::Ipv4Pool;

    fn secret(offset: u8) -> [u8; 32] {
        std::array::from_fn(|index| index as u8 + offset)
    }

    fn with_store(offset: u8, store: Box<dyn PseudonymStore>) -> Pseudonymizer {
        Pseudonymizer::new(Keys::new(secret(offset)), store, GeneratorConfig::default())
    }

    #[test]
    fn la_meme_cle_et_la_meme_valeur_donnent_le_meme_pseudonyme() {
        let first = with_store(0, Box::new(MemoryStore::default()));
        let second = with_store(0, Box::new(MemoryStore::default()));
        let value = "ylwenna.kervadec@canary-mail.fr";
        let pseudonym = first.pseudonymize(Kind::Email, value);
        assert_eq!(pseudonym, first.pseudonymize(Kind::Email, value));
        assert_eq!(pseudonym.text, second.pseudonymize(Kind::Email, value).text);
        assert!(pseudonym.reversible && !pseudonym.exhausted);
        assert_ne!(pseudonym.text, value);
    }

    #[test]
    fn deux_cles_differentes_donnent_des_pseudonymes_differents() {
        let first = with_store(0, Box::new(MemoryStore::default()));
        let second = with_store(1, Box::new(MemoryStore::default()));
        let value = "ylwenna.kervadec@canary-mail.fr";
        assert_ne!(
            first.pseudonymize(Kind::Email, value).text,
            second.pseudonymize(Kind::Email, value).text
        );
    }

    #[test]
    fn une_valeur_non_reversible_est_generee_sans_toucher_au_magasin() {
        let pseudonymizer = with_store(0, Box::new(FailingStore));
        for kind in [Kind::FirstName, Kind::City, Kind::PostalCode, Kind::Gender] {
            let pseudonym = pseudonymizer.pseudonymize(kind, "Ylwenna");
            assert!(!pseudonym.reversible && !pseudonym.exhausted, "{kind:?}");
            assert!(!pseudonym.text.is_empty());
        }
    }

    #[test]
    fn un_magasin_qui_echoue_rend_un_jeton_opaque_marque_epuise() {
        let pseudonymizer = with_store(0, Box::new(FailingStore));
        let pseudonym = pseudonymizer.pseudonymize(Kind::Email, "ylwenna.kervadec@canary-mail.fr");
        assert!(pseudonym.unavailable && !pseudonym.exhausted && !pseudonym.reversible);
        assert!(pseudonym.text.starts_with("<email id="));
        assert!(pseudonym.text.ends_with('>'));
    }

    #[test]
    fn un_espace_de_pseudonymes_epuise_rend_un_jeton_opaque_marque_epuise() {
        let pseudonymizer = with_store(0, Box::new(ExhaustedStore));
        let pseudonym = pseudonymizer.pseudonymize(Kind::Phone, "06 41 27 83 95");
        assert!(pseudonym.exhausted);
        assert!(pseudonym.text.starts_with("<phone id="));
    }

    #[test]
    fn l_option_ipv6_laisse_passer_plus_de_valeurs_que_les_reseaux_ipv4_de_documentation() {
        let distinct = 1_000;
        let default = with_store(0, Box::new(MemoryStore::default()));
        let wide = Pseudonymizer::new(
            Keys::new(secret(0)),
            Box::new(MemoryStore::default()),
            GeneratorConfig {
                ipv4_pool: Ipv4Pool::DocumentationNetworksThenIpv6,
                ..GeneratorConfig::default()
            },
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
                .pseudonymize(Kind::IpAddress, &address(index))
                .exhausted
        });
        let wide_exhausted = (0..distinct).any(|index| {
            wide.pseudonymize(Kind::IpAddress, &address(index))
                .exhausted
        });
        assert!(default_exhausted);
        assert!(!wide_exhausted);
    }

    #[test]
    fn une_valeur_vide_reste_vide() {
        let pseudonymizer = with_store(0, Box::new(FailingStore));
        let pseudonym = pseudonymizer.pseudonymize(Kind::Email, "  ");
        assert_eq!(pseudonym.text, "  ");
        assert!(!pseudonym.exhausted);
    }

    #[test]
    fn un_pseudonyme_se_retraduit_en_valeur_reelle() {
        let pseudonymizer = with_store(0, Box::new(MemoryStore::default()));
        let value = "ylwenna.kervadec@canary-mail.fr";
        let pseudonym = pseudonymizer.pseudonymize(Kind::Email, value);
        assert_eq!(
            pseudonymizer.reverse(&pseudonym.text),
            Some((Kind::Email, value.to_string()))
        );
        assert_eq!(pseudonymizer.reverse("inconnu@example.org"), None);
    }

    fn is_opaque_format(token: &str, label: &str) -> bool {
        let prefix = format!("<{label} id=");
        token
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_suffix('>'))
            .is_some_and(|id| {
                id.len() == 8 && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
            })
    }

    #[test]
    fn un_jeton_opaque_est_stable_pour_la_meme_cle_label_et_valeur() {
        let first = with_store(0, Box::new(MemoryStore::default()));
        let second = with_store(0, Box::new(FailingStore));
        let token = first.opaque_token("value", "Kervadec2026");
        assert_eq!(token, first.opaque_token("value", "Kervadec2026"));
        assert_eq!(token, second.opaque_token("value", "Kervadec2026"));
    }

    #[test]
    fn un_jeton_opaque_respecte_le_format_label_id_huit_hexadecimaux() {
        let pseudonymizer = with_store(0, Box::new(MemoryStore::default()));
        for label in ["value", "digest", "derived"] {
            let token = pseudonymizer.opaque_token(label, "ylwenna.kervadec");
            assert!(is_opaque_format(&token, label), "{token}");
        }
    }

    #[test]
    fn un_jeton_opaque_differe_selon_la_cle_la_valeur_et_le_label() {
        let first = with_store(0, Box::new(MemoryStore::default()));
        let second = with_store(1, Box::new(MemoryStore::default()));
        let token = first.opaque_token("value", "Kervadec2026");
        assert_ne!(token, second.opaque_token("value", "Kervadec2026"));
        assert_ne!(token, first.opaque_token("value", "xKERVADECx"));
        assert_ne!(token, first.opaque_token("derived", "Kervadec2026"));
    }

    #[test]
    fn un_jeton_opaque_ne_contient_jamais_la_valeur() {
        let pseudonymizer = with_store(0, Box::new(MemoryStore::default()));
        let value = "ylwenna.kervadec";
        let token = pseudonymizer.opaque_token("derived", value);
        assert!(!token.contains(value));
        assert!(!token.contains("kervadec"));
    }

    #[test]
    fn les_jetons_et_pseudonymes_d_un_secret_fixe_sont_ceux_de_scarif() {
        let pseudonymizer = with_store(0, Box::new(MemoryStore::default()));
        assert_eq!(
            pseudonymizer.opaque_token("value", "Kervadec2026"),
            "<value id=71db42f9>"
        );
        assert_eq!(
            pseudonymizer
                .pseudonymize(Kind::Email, "ylwenna.kervadec@canary-mail.fr")
                .text,
            "florent.greprocourt45@example.com"
        );
        assert_eq!(
            pseudonymizer
                .pseudonymize(Kind::IpAddress, "10.12.34.56")
                .text,
            "203.0.113.200"
        );
    }

    #[test]
    fn une_valeur_ecrite_en_nfc_ou_en_nfd_donne_le_meme_pseudonyme() {
        let pseudonymizer = with_store(0, Box::new(MemoryStore::default()));
        let composed = pseudonymizer.pseudonymize(Kind::LastName, "Kerv\u{e9}dec");
        let decomposed = pseudonymizer.pseudonymize(Kind::LastName, "Kerve\u{301}dec");
        assert!(composed.reversible);
        assert_eq!(composed.text, decomposed.text);
        assert_eq!(
            pseudonymizer.reverse(&decomposed.text),
            Some((Kind::LastName, "Kerv\u{e9}dec".to_string()))
        );
    }

    #[test]
    fn le_pseudonymiseur_est_send_et_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Pseudonymizer>();
    }
}
