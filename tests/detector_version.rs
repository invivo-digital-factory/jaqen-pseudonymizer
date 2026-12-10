use jaqen::domain::services::typed_text::typed_text;
use serde_json::Value;
use sha2::{Digest, Sha256};

const SNAPSHOT: &str = include_str!("fixtures/detector_snapshot.json");

const CORPUS: &[&str] = &[
    "Contact : ylwenna.kervadec@canary-mail.fr, tél 06 41 27 83 95.",
    "Appeler Mme Ylwenna Kervadec au 06 41 27 83 95",
    "Appeler Ylwenna Kervadec demain",
    "écrire à o.hazvekmor@canary-mail.fr ou à kervadec.ylwenna@canary-mail.fr",
    "adresse yk.pro@canary-mail.fr et ylwenna.k@canary-mail.fr",
    "tél 07 58 14 92 36 ou 33758149236",
    "appeler le +33 6 52 18 74 30",
    "virement FR76 3000 4000 0312 3456 7890 143 reçu",
    "IBAN FR14 2004 1010 0505 0001 3M02 606",
    "NIR 2851175123456 22 du dossier",
    "siren 418273652 de la société",
    "siret 732 829 320 00074 de l'établissement",
    "carte 4111 1111 1111 1111 refusée",
    "serveur 203.0.113.9 puis 10.1.2.3",
    "livraison au 12 rue des Quenvrelles, merci",
    "M. Hazvekmor a rappelé",
    "Mme Maëlouz Brizolier est arrivée",
    "Dr Odrigan Hazvekmor absent",
    "Odrigan Hazvekmor a écrit à odrigan.hazvekmor@canary-mail.fr",
    "contact zivrel.quanteb@canary-mail.fr",
    "Mademoiselle O'Zivrelle au guichet",
    "Le déploiement du service est terminé.",
    "RAS",
    "",
    "numéro 12345 sans signification",
    "date 2026-12-10 et version 1.2.3",
    "a.b1@example.org et b.c2@example.com",
    "IBAN faux FR76 3000 4000 0312 3456 7890 144",
    "téléphone 06 41 27 83 9 incomplet",
    "Dupont a appelé Jean Martin hier",
    "mail: ylwenna.kervadec@canary-mail.fr / tel: 06 41 27 83 95 / ip 192.0.2.15",
];

fn fingerprint() -> String {
    let joined = CORPUS
        .iter()
        .map(|text| typed_text(text))
        .collect::<Vec<_>>()
        .join("\n");
    hex::encode(Sha256::digest(joined.as_bytes()))
}

fn recorded(field: &str) -> String {
    let snapshot: Value = serde_json::from_str(SNAPSHOT).expect("a JSON snapshot");
    snapshot[field]
        .as_str()
        .unwrap_or_else(|| panic!("the snapshot has no {field}"))
        .to_string()
}

fn verdict(
    version: &str,
    fingerprint: &str,
    recorded_version: &str,
    recorded_fingerprint: &str,
) -> Result<(), String> {
    let current = format!("version \"{version}\" fingerprint \"{fingerprint}\"");
    if version != recorded_version {
        return Err(format!(
            "the crate version changed from {recorded_version} to {version}: record version and \
             fingerprint together in tests/fixtures/detector_snapshot.json ({current})"
        ));
    }
    if fingerprint != recorded_fingerprint {
        return Err(format!(
            "the typed outputs changed while the version stayed {version}: bump the crate version, \
             then record version and fingerprint together in tests/fixtures/detector_snapshot.json \
             ({current})"
        ));
    }
    Ok(())
}

mod unit {
    use super::*;

    #[test]
    fn la_version_et_l_empreinte_des_sorties_typees_sont_celles_de_l_instantane() {
        let outcome = verdict(
            env!("CARGO_PKG_VERSION"),
            &fingerprint(),
            &recorded("version"),
            &recorded("fingerprint"),
        );
        assert!(outcome.is_ok(), "{}", outcome.unwrap_err());
    }

    #[test]
    fn le_corpus_couvre_chaque_type_detectable() {
        let typed = CORPUS
            .iter()
            .map(|text| typed_text(text))
            .collect::<Vec<_>>()
            .join("\n");
        for label in [
            "EMAIL",
            "PHONE",
            "IBAN",
            "NIR",
            "SIREN",
            "SIRET",
            "CARD_NUMBER",
            "IP_ADDRESS",
            "PERSON_NAME",
            "ADDRESS",
        ] {
            assert!(typed.contains(label), "no corpus text yields {label}");
        }
    }

    #[test]
    fn une_regle_modifiee_a_version_egale_demande_une_montee_de_version() {
        let error = verdict("0.1.0", "changed", "0.1.0", "recorded").unwrap_err();
        assert!(error.contains("bump the crate version"));
    }

    #[test]
    fn une_version_montee_demande_de_reenregistrer_meme_a_sorties_inchangees() {
        for fingerprint in ["recorded", "changed"] {
            let error = verdict("0.2.0", fingerprint, "0.1.0", "recorded").unwrap_err();
            assert!(error.contains("record version and fingerprint together"));
        }
    }

    #[test]
    fn version_et_empreinte_reenregistrees_ensemble_passent() {
        assert!(verdict("0.2.0", "changed", "0.2.0", "changed").is_ok());
    }

    #[test]
    fn le_corpus_ne_contient_que_des_valeurs_inventees() {
        let canaries = include_str!("common/canary_values.rs");
        assert!(canaries.contains("canary-mail.fr"));
        assert!(CORPUS.iter().all(|text| !text.contains("@gmail")));
    }
}
