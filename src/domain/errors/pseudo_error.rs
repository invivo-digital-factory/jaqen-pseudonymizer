#[derive(Debug, thiserror::Error)]
pub enum PseudoError {
    #[error("pseudonym store error: {0}")]
    Store(String),
    #[error("system randomness unavailable: {0}")]
    Random(String),
    #[error("encryption of a mapping entry failed")]
    Crypto,
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn aucun_message_ne_nomme_scarif() {
        for error in [
            PseudoError::Store("busy".into()),
            PseudoError::Random("none".into()),
            PseudoError::Crypto,
        ] {
            let message = error.to_string();
            assert!(!message.contains("SCARIF"), "{message}");
            assert!(!message.contains("scarif-database-mcp"), "{message}");
        }
    }
}
