use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

pub fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod unit {
    use super::fold;

    #[test]
    fn le_pliage_retire_les_accents_et_la_casse() {
        assert_eq!(fold("Lefèvre"), "lefevre");
        assert_eq!(fold("ÉLÉONORE"), "eleonore");
        assert_eq!(fold("Maëlouz"), "maelouz");
    }
}
