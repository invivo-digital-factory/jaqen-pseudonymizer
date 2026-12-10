use crate::domain::types::Kind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacedText {
    pub text: String,
    pub kinds: Vec<Kind>,
    pub exhausted: Option<Kind>,
    pub unavailable: bool,
}
