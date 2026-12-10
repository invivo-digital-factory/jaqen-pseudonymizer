use rand::SeedableRng;
use rand_chacha::ChaCha20Rng;
use unicode_normalization::UnicodeNormalization;

use super::generators;
use super::keys::Keys;
use crate::domain::errors::PseudoError;
use crate::domain::types::{GeneratorConfig, Kind, Pseudonym};

pub struct Pseudonymizer {
    keys: Keys,
    config: GeneratorConfig,
}

impl Pseudonymizer {
    pub fn new(keys: Keys, config: GeneratorConfig) -> Self {
        Self { keys, config }
    }

    pub fn normalize(&self, value: &str) -> String {
        value.nfc().collect()
    }

    pub fn seed(&self, kind: Kind, normalized: &str) -> [u8; 32] {
        self.keys.seed(kind, normalized)
    }

    pub fn drawer<'a>(
        &'a self,
        kind: Kind,
        normalized: &'a str,
        seed: [u8; 32],
    ) -> impl FnMut() -> String + 'a {
        let mut rng = ChaCha20Rng::from_seed(seed);
        let mut attempt = 0;
        move || {
            let text = generators::generate(kind, normalized, &mut rng, &self.config, attempt);
            attempt += 1;
            text
        }
    }

    pub fn encrypt(&self, kind: Kind, normalized: &str) -> Result<Vec<u8>, PseudoError> {
        self.keys.encrypt(kind, normalized)
    }

    pub fn decrypt_rows(&self, rows: Vec<(String, Vec<u8>)>) -> Option<(Kind, String)> {
        rows.into_iter().find_map(|(name, ciphertext)| {
            let kind = Kind::parse(&name).filter(|kind| kind.is_reversible())?;
            self.keys
                .decrypt(kind, &ciphertext)
                .map(|value| (kind, value))
        })
    }

    pub fn opaque_pseudonym(
        &self,
        kind: Kind,
        seed: &[u8; 32],
        exhausted: bool,
        unavailable: bool,
    ) -> Pseudonym {
        Pseudonym {
            text: format!("<{} id={}>", kind.as_str(), hex::encode(&seed[..4])),
            reversible: false,
            exhausted,
            unavailable,
        }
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

#[cfg(test)]
mod unit {
    use super::*;

    fn secret(offset: u8) -> [u8; 32] {
        std::array::from_fn(|index| index as u8 + offset)
    }

    fn with_keys(offset: u8) -> Pseudonymizer {
        Pseudonymizer::new(Keys::new(secret(offset)), GeneratorConfig::default())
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
        let first = with_keys(0);
        let second = with_keys(0);
        let token = first.opaque_token("value", "Kervadec2026");
        assert_eq!(token, first.opaque_token("value", "Kervadec2026"));
        assert_eq!(token, second.opaque_token("value", "Kervadec2026"));
    }

    #[test]
    fn un_jeton_opaque_respecte_le_format_label_id_huit_hexadecimaux() {
        let pseudonymizer = with_keys(0);
        for label in ["value", "digest", "derived"] {
            let token = pseudonymizer.opaque_token(label, "ylwenna.kervadec");
            assert!(is_opaque_format(&token, label), "{token}");
        }
    }

    #[test]
    fn un_jeton_opaque_differe_selon_la_cle_la_valeur_et_le_label() {
        let first = with_keys(0);
        let second = with_keys(1);
        let token = first.opaque_token("value", "Kervadec2026");
        assert_ne!(token, second.opaque_token("value", "Kervadec2026"));
        assert_ne!(token, first.opaque_token("value", "xKERVADECx"));
        assert_ne!(token, first.opaque_token("derived", "Kervadec2026"));
    }

    #[test]
    fn un_jeton_opaque_ne_contient_jamais_la_valeur() {
        let pseudonymizer = with_keys(0);
        let value = "ylwenna.kervadec";
        let token = pseudonymizer.opaque_token("derived", value);
        assert!(!token.contains(value));
        assert!(!token.contains("kervadec"));
    }

    #[test]
    fn le_jeton_opaque_d_un_secret_fixe_est_celui_de_scarif() {
        assert_eq!(
            with_keys(0).opaque_token("value", "Kervadec2026"),
            "<value id=71db42f9>"
        );
    }

    #[test]
    fn un_pseudonyme_opaque_ne_porte_que_le_type_et_huit_hexadecimaux_de_la_graine() {
        let pseudonymizer = with_keys(0);
        let seed = pseudonymizer.seed(Kind::Email, "ylwenna.kervadec@canary-mail.fr");
        let pseudonym = pseudonymizer.opaque_pseudonym(Kind::Email, &seed, false, true);
        assert!(is_opaque_format(&pseudonym.text, "email"));
        assert!(pseudonym.unavailable && !pseudonym.exhausted && !pseudonym.reversible);
    }

    #[test]
    fn le_pseudonymiseur_est_send_et_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Pseudonymizer>();
    }
}
