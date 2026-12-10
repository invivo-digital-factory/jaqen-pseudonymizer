use crate::domain::types::{Pseudonym, ReplacedText, Span};

pub fn replace_spans(text: &str, replacements: &[(Span, Pseudonym)]) -> ReplacedText {
    let mut output = text.to_string();
    let mut kinds = Vec::new();
    let mut exhausted = None;
    let mut unavailable = false;
    let mut ordered: Vec<&(Span, Pseudonym)> = replacements.iter().collect();
    ordered.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    for (span, pseudonym) in ordered {
        if output.get(span.start..span.end).is_none() {
            continue;
        }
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
    use crate::domain::types::Kind;

    fn pseudonym(text: &str) -> Pseudonym {
        Pseudonym {
            text: text.to_string(),
            reversible: true,
            exhausted: false,
            unavailable: false,
        }
    }

    fn span(start: usize, end: usize, kind: Kind) -> Span {
        Span { start, end, kind }
    }

    #[test]
    fn chaque_remplacement_prend_la_place_de_son_span_quel_que_soit_l_ordre_donne() {
        let replacements = [
            (span(0, 1, Kind::Email), pseudonym("XX")),
            (span(5, 6, Kind::Phone), pseudonym("Y")),
        ];
        let replaced = replace_spans("a bc d", &replacements);
        assert_eq!(replaced.text, "XX bc Y");
        assert_eq!(replaced.kinds, vec![Kind::Phone, Kind::Email]);
    }

    #[test]
    fn les_marqueurs_d_epuisement_et_d_indisponibilite_remontent() {
        let exhausted = Pseudonym {
            exhausted: true,
            ..pseudonym("<phone id=00000000>")
        };
        let unavailable = Pseudonym {
            unavailable: true,
            ..pseudonym("<email id=00000000>")
        };
        let replaced = replace_spans(
            "a b",
            &[
                (span(0, 1, Kind::Phone), exhausted),
                (span(2, 3, Kind::Email), unavailable),
            ],
        );
        assert_eq!(replaced.exhausted, Some(Kind::Phone));
        assert!(replaced.unavailable);
    }

    #[test]
    fn un_span_hors_du_texte_est_ignore() {
        let replaced = replace_spans("abc", &[(span(2, 99, Kind::Email), pseudonym("X"))]);
        assert_eq!(replaced.text, "abc");
        assert!(replaced.kinds.is_empty());
    }

    #[test]
    fn sans_remplacement_le_texte_est_rendu_tel_quel() {
        let replaced = replace_spans("RAS", &[]);
        assert_eq!(replaced.text, "RAS");
        assert!(replaced.exhausted.is_none() && !replaced.unavailable);
    }
}
