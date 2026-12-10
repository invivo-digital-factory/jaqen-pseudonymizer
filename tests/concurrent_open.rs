use std::sync::Barrier;

use jaqen::composition::pseudonymize::open_pseudonymize_texts;
use jaqen::domain::types::{GeneratorConfig, Kind};
use jaqen::infrastructure::data_sources::data_directory::SECRET_FILE;
use jaqen::infrastructure::errors::DataDirError;

const OPENERS: usize = 8;
const VALUE: &str = "ylwenna.kervadec@canary-mail.fr";

#[test]
fn plusieurs_ouvertures_simultanees_d_un_repertoire_vide_donnent_le_meme_pseudonyme() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("data");
    let barrier = Barrier::new(OPENERS);

    let pseudonyms: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..OPENERS)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    let pseudonymizer = open_pseudonymize_texts(&dir, GeneratorConfig::default())
                        .expect("every concurrent open succeeds");
                    pseudonymizer.pseudonymize_value(Kind::Email, VALUE).text
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    });

    assert!(pseudonyms.iter().all(|text| *text == pseudonyms[0]));
    assert_ne!(pseudonyms[0], VALUE);

    std::fs::write(dir.join(SECRET_FILE), [7u8; 32]).unwrap();
    let error = open_pseudonymize_texts(&dir, GeneratorConfig::default())
        .err()
        .expect("a different key is refused");
    assert!(matches!(error, DataDirError::SecretMismatch { .. }));
}
