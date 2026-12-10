use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use jaqen::domain::services::detect::detect_spans;
use jaqen::domain::services::text_replacement::replace_spans;
use jaqen::domain::types::{GeneratorConfig, Kind};
use jaqen::infrastructure::data_sources::data_directory::open_pseudonymizer;
use serde_json::Value;

use super::world::JaqenWorld;

fn body(outcome: &Option<Result<String, String>>) -> Value {
    let output = outcome
        .as_ref()
        .expect("the tool was run")
        .as_ref()
        .expect("the run succeeded");
    serde_json::from_str(output).expect("a JSON output")
}

fn texts(outcome: &Option<Result<String, String>>) -> Vec<Value> {
    body(outcome)["texts"]
        .as_array()
        .expect("a texts array")
        .clone()
}

fn field(outcome: &Option<Result<String, String>>, position: usize, name: &str) -> String {
    texts(outcome)[position - 1][name]
        .as_str()
        .unwrap_or_else(|| panic!("text {position} has no {name}"))
        .to_string()
}

fn input_text(world: &JaqenWorld, position: usize) -> String {
    let parsed: Value =
        serde_json::from_str(world.input.as_deref().expect("an input")).expect("JSON input");
    parsed["texts"][position - 1]
        .as_str()
        .expect("an input text")
        .to_string()
}

fn failure(world: &JaqenWorld) -> &String {
    world
        .outcome
        .as_ref()
        .and_then(|outcome| outcome.as_ref().err())
        .expect("the run failed")
}

#[given(regex = r"^un répertoire de données neuf$")]
async fn fresh_data_dir(world: &mut JaqenWorld) {
    let entries = std::fs::read_dir(world.data_dir.path()).expect("readable directory");
    assert_eq!(entries.count(), 0);
}

#[given(regex = r"^un second poste avec son propre répertoire de données$")]
async fn second_workstation(world: &mut JaqenWorld) {
    world.other_data_dir = Some(tempfile::tempdir().expect("a second data directory"));
}

#[given(regex = r"^un magasin dont le secret a disparu$")]
async fn store_without_secret(world: &mut JaqenWorld) {
    let pseudonymizer = open_pseudonymizer(world.data_dir.path(), GeneratorConfig::default())
        .expect("an opened store");
    pseudonymizer.pseudonymize(Kind::Email, "ylwenna.kervadec@canary-mail.fr");
    drop(pseudonymizer);
    std::fs::remove_file(world.data_dir.path().join("secret")).expect("secret removed");
}

#[given(regex = r"^une table de correspondance qui devient inaccessible après le premier texte$")]
async fn store_goes_down(world: &mut JaqenWorld) {
    world.store_down = true;
}

#[when(regex = r"^l'outil local envoie sur l'entrée standard :$")]
async fn tool_sends_docstring(world: &mut JaqenWorld, step: &Step) {
    let input = step.docstring.as_deref().expect("a docstring").to_string();
    world.outcome = Some(world.run(world.data_dir.path(), &input));
    world.input = Some(input);
}

#[when(regex = r"^l'outil local envoie sur l'entrée standard l'entrée brute (.+)$")]
async fn tool_sends_raw(world: &mut JaqenWorld, input: String) {
    world.outcome = Some(world.run(world.data_dir.path(), &input));
    world.input = Some(input);
}

#[when(regex = r"^l'outil local envoie la même entrée au second poste$")]
async fn tool_sends_same_input_to_second(world: &mut JaqenWorld) {
    let other = world.other_data_dir.as_ref().expect("a second workstation");
    let input = world.input.as_deref().expect("an input");
    world.second_outcome = Some(world.run(other.path(), input));
}

#[then(regex = r"^la sortie contient (\d+) textes?$")]
async fn output_length(world: &mut JaqenWorld, count: usize) {
    assert_eq!(texts(&world.outcome).len(), count);
}

#[then(regex = r"^la version est celle du crate jaqen$")]
async fn version_is_crate_version(world: &mut JaqenWorld) {
    assert_eq!(body(&world.outcome)["version"], env!("CARGO_PKG_VERSION"));
}

#[then(regex = r#"^le texte (\d+) pseudonymisé ne contient ni "([^"]+)" ni "([^"]+)"$"#)]
async fn pseudonymized_lacks(
    world: &mut JaqenWorld,
    position: usize,
    first: String,
    second: String,
) {
    let pseudonymized = field(&world.outcome, position, "pseudonymized");
    assert!(!pseudonymized.contains(&first), "{pseudonymized}");
    assert!(!pseudonymized.contains(&second), "{pseudonymized}");
    assert_ne!(pseudonymized, input_text(world, position));
}

#[then(
    regex = r"^le texte (\d+) pseudonymisé est celui que donne le remplacement de la bibliothèque$"
)]
async fn pseudonymized_is_library_replacement(world: &mut JaqenWorld, position: usize) {
    let pseudonymizer = open_pseudonymizer(world.data_dir.path(), GeneratorConfig::default())
        .expect("an opened store");
    let text = input_text(world, position);
    let expected = replace_spans(&text, &detect_spans(&text), &pseudonymizer, |fragment| {
        pseudonymizer.looks_like_pseudonym(fragment).is_some()
    })
    .text;
    assert_eq!(field(&world.outcome, position, "pseudonymized"), expected);
}

#[then(regex = r#"^le texte (\d+) pseudonymisé vaut "([^"]*)"$"#)]
async fn pseudonymized_equals(world: &mut JaqenWorld, position: usize, expected: String) {
    assert_eq!(field(&world.outcome, position, "pseudonymized"), expected);
}

#[then(regex = r#"^le texte (\d+) typé vaut "([^"]*)"$"#)]
async fn typed_equals(world: &mut JaqenWorld, position: usize, expected: String) {
    assert_eq!(field(&world.outcome, position, "typed"), expected);
}

#[then(regex = r"^le texte (\d+) pseudonymisé se termine par le texte (\d+) pseudonymisé$")]
async fn pseudonymized_ends_with(world: &mut JaqenWorld, longer: usize, shorter: usize) {
    let longer = field(&world.outcome, longer, "pseudonymized");
    let shorter = field(&world.outcome, shorter, "pseudonymized");
    assert!(longer.ends_with(&shorter), "{longer} / {shorter}");
}

#[then(regex = r"^le texte (\d+) pseudonymisé du second poste diffère de celui du premier$")]
async fn second_pseudonymized_differs(world: &mut JaqenWorld, position: usize) {
    assert_ne!(
        field(&world.outcome, position, "pseudonymized"),
        field(&world.second_outcome, position, "pseudonymized")
    );
}

#[then(regex = r"^le texte (\d+) typé du second poste est celui du premier$")]
async fn second_typed_matches(world: &mut JaqenWorld, position: usize) {
    assert_eq!(
        field(&world.outcome, position, "typed"),
        field(&world.second_outcome, position, "typed")
    );
}

#[then(regex = r"^l'exécution échoue avec un message et sans sortie$")]
async fn run_fails_with_message(world: &mut JaqenWorld) {
    assert!(!failure(world).trim().is_empty());
}

#[then(regex = r#"^le message conseille "([^"]+)"$"#)]
async fn message_advises(world: &mut JaqenWorld, advice: String) {
    let message = failure(world);
    assert!(message.contains(&advice), "{message}");
}

#[then(regex = r#"^le message ne contient pas "([^"]+)"$"#)]
async fn message_omits(world: &mut JaqenWorld, value: String) {
    let message = failure(world);
    assert!(!message.contains(&value), "{message}");
}
