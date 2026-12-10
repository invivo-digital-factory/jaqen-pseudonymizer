use std::sync::{Arc, Mutex};

use jaqen::composition::panic_guard::{PANIC_MESSAGE, guarded, install_panic_hook_with};

#[test]
fn le_crochet_de_panique_n_ecrit_que_le_message_fixe_sans_la_charge_utile() {
    let captured = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&captured);
    install_panic_hook_with(move |message| sink.lock().unwrap().push(message.to_string()));

    let code = guarded(|| panic!("ylwenna.kervadec@canary-mail.fr"));

    assert_eq!(code, std::process::ExitCode::FAILURE);
    assert_eq!(*captured.lock().unwrap(), vec![PANIC_MESSAGE.to_string()]);
}
