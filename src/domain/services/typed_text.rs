use super::detect::detect_spans;
use crate::domain::types::Span;

pub fn typed_text(text: &str) -> String {
    render(text, detect_spans(text))
}

fn render(text: &str, mut spans: Vec<Span>) -> String {
    spans.sort_by_key(|span| span.start);
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    for span in spans {
        if span.start < cursor {
            continue;
        }
        output.push_str(&text[cursor..span.start]);
        output.push_str(&span.kind.as_str().to_uppercase());
        cursor = span.end;
    }
    output.push_str(&text[cursor..]);
    output
}

#[cfg(test)]
mod unit {
    use super::*;
    use crate::domain::types::Kind;

    #[test]
    fn un_nom_apres_civilite_et_un_telephone_prennent_leur_type() {
        assert_eq!(
            typed_text("Appeler Mme Ylwenna Kervadec au 06 41 27 83 95"),
            "Appeler Mme PERSON_NAME au PHONE"
        );
    }

    #[test]
    fn un_courriel_et_un_telephone_prennent_leur_type() {
        assert_eq!(
            typed_text("Contact : ylwenna.kervadec@canary-mail.fr, tél 06 41 27 83 95."),
            "Contact : EMAIL, tél PHONE."
        );
    }

    #[test]
    fn un_texte_sans_valeur_personnelle_reste_identique() {
        assert_eq!(typed_text("RAS"), "RAS");
        assert_eq!(typed_text(""), "");
        assert_eq!(
            typed_text("Le déploiement du service est terminé."),
            "Le déploiement du service est terminé."
        );
    }

    #[test]
    fn un_nom_sans_civilite_hors_gazetteer_n_est_pas_detecte() {
        assert_eq!(
            typed_text("Appeler Ylwenna Kervadec demain"),
            "Appeler Ylwenna Kervadec demain"
        );
    }

    #[test]
    fn deux_segments_qui_se_chevauchent_ne_remplacent_que_le_premier_par_position() {
        let text = "abcdefghij";
        let spans = vec![
            Span {
                start: 5,
                end: 9,
                kind: Kind::Phone,
            },
            Span {
                start: 2,
                end: 6,
                kind: Kind::Email,
            },
        ];
        assert_eq!(render(text, spans), "abEMAILghij");
    }
}
