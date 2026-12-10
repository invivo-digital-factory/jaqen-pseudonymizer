use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;

pub const PANIC_MESSAGE: &str = "internal error: the run was aborted and no output was written";

pub fn install_panic_hook_with(sink: impl Fn(&str) + Send + Sync + 'static) {
    std::panic::set_hook(Box::new(move |_| sink(PANIC_MESSAGE)));
}

pub fn install_panic_hook() {
    install_panic_hook_with(|message| eprintln!("{message}"));
}

pub fn guarded(run: impl FnOnce() -> ExitCode) -> ExitCode {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or(ExitCode::FAILURE)
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn une_panique_rend_le_code_d_echec() {
        let code = guarded(|| panic!("ylwenna.kervadec@canary-mail.fr"));
        assert_eq!(code, ExitCode::FAILURE);
    }

    #[test]
    fn sans_panique_le_code_est_celui_de_l_execution() {
        assert_eq!(guarded(|| ExitCode::from(2)), ExitCode::from(2));
    }

    #[test]
    fn le_message_fixe_ne_porte_aucune_valeur() {
        assert!(!PANIC_MESSAGE.contains("canary"));
    }
}
