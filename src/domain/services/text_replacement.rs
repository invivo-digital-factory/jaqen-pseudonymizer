use super::pseudonymizer::Pseudonymizer;
use crate::domain::types::{ReplacedText, Span};

pub fn replace_spans(
    text: &str,
    spans: &[Span],
    pseudonymizer: &Pseudonymizer,
    keep: impl Fn(&str) -> bool,
) -> ReplacedText {
    let mut output = text.to_string();
    let mut kinds = Vec::new();
    let mut exhausted = None;
    let mut unavailable = false;
    let mut ordered = spans.to_vec();
    ordered.sort_by_key(|span| std::cmp::Reverse(span.start));
    for span in ordered {
        let Some(fragment) = text.get(span.start..span.end) else {
            continue;
        };
        if keep(fragment) {
            continue;
        }
        let pseudonym = pseudonymizer.pseudonymize(span.kind, fragment);
        kinds.push(span.kind);
        if pseudonym.exhausted {
            exhausted = exhausted.or(Some(span.kind));
        }
        unavailable |= pseudonym.unavailable;
        output.replace_range(span.start..span.end, &pseudonym.text);
    }
    ReplacedText {
        text: output,
        kinds,
        exhausted,
        unavailable,
    }
}

#[cfg(test)]
mod unit {
    use super::*;
    use crate::domain::services::detect::detect_spans;
    use crate::domain::services::keys::Keys;
    use crate::domain::services::pseudonymizer::Pseudonymizer;
    use crate::domain::services::test_stores::{FailingStore, MemoryStore};
    use crate::domain::types::{GeneratorConfig, Kind, Span};

    fn secret(offset: u8) -> [u8; 32] {
        std::array::from_fn(|index| index as u8 + offset)
    }

    fn pseudonymizer() -> Pseudonymizer {
        Pseudonymizer::new(
            Keys::new(secret(0)),
            Box::new(MemoryStore::default()),
            GeneratorConfig::default(),
        )
    }

    fn pseudonymize_text(pseudonymizer: &Pseudonymizer, text: &str) -> String {
        replace_spans(text, &detect_spans(text), pseudonymizer, |fragment| {
            pseudonymizer.looks_like_pseudonym(fragment).is_some()
        })
        .text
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
                "serveur 203.0.113.9 puis 10.1.2.3, siret 732 829 320 00074",
                "serveur 203.0.113.9 puis 192.0.2.15, siret 290 121 367 39903",
            ),
            (
                "virement FR1420041010050500013M02606 pour M. Hazvekmor",
                "virement FR7699999298149986549377705 pour M. Blévaibert",
            ),
            (
                "a.b1@example.org a écrit à o.hazvekmor@canary-mail.fr",
                "a.b1@example.org a écrit à edmee.depaizet61@example.org",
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
        let pseudonymizer = pseudonymizer();
        for (input, expected) in frozen {
            assert_eq!(
                pseudonymize_text(&pseudonymizer, input),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn un_fragment_que_le_predicat_garde_n_est_pas_repseudonymise() {
        let pseudonymizer = pseudonymizer();
        let text = "a.b1@example.org et ylwenna.kervadec@canary-mail.fr";
        let replaced = replace_spans(text, &detect_spans(text), &pseudonymizer, |fragment| {
            fragment == "a.b1@example.org"
        });
        assert!(replaced.text.starts_with("a.b1@example.org et "));
        assert!(!replaced.text.contains("canary-mail"));
        assert_eq!(replaced.kinds, vec![Kind::Email]);
    }

    #[test]
    fn les_types_rendus_suivent_l_ordre_de_remplacement_sans_les_fragments_gardes() {
        let pseudonymizer = pseudonymizer();
        let text = "mail a.b1@example.org puis ylwenna.kervadec@canary-mail.fr tél 06 41 27 83 95";
        let replaced = replace_spans(text, &detect_spans(text), &pseudonymizer, |fragment| {
            pseudonymizer.looks_like_pseudonym(fragment).is_some()
        });
        assert_eq!(replaced.kinds, vec![Kind::Phone, Kind::Email]);
        assert!(replaced.exhausted.is_none() && !replaced.unavailable);
    }

    #[test]
    fn un_magasin_defaillant_leve_le_marqueur_d_epuisement() {
        let pseudonymizer = Pseudonymizer::new(
            Keys::new(secret(0)),
            Box::new(FailingStore),
            GeneratorConfig::default(),
        );
        let text = "ylwenna.kervadec@canary-mail.fr";
        let replaced = replace_spans(text, &detect_spans(text), &pseudonymizer, |_| false);
        assert!(replaced.unavailable && replaced.exhausted.is_none());
        assert!(replaced.text.starts_with("<email id="));
    }

    #[test]
    fn un_span_hors_du_texte_est_ignore() {
        let pseudonymizer = pseudonymizer();
        let spans = [Span {
            start: 2,
            end: 99,
            kind: Kind::Email,
        }];
        let replaced = replace_spans("abc", &spans, &pseudonymizer, |_| false);
        assert_eq!(replaced.text, "abc");
        assert!(replaced.kinds.is_empty());
    }
}
