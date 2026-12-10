# jaqen

Detects the personal values of a free text (e-mail, phone, IBAN, SIREN, SIRET, NIR, card number, IP address, address, and names) and replaces them by stable, realistic pseudonyms. It is a Rust library and a command line binary that reads and writes JSON.

## Binary contract

jaqen reads all of standard input, writes one JSON line on standard output, and exits.

Input:

```json
{"texts": ["Appeler Mme Ylwenna Kervadec au 06 41 27 83 95", "RAS"]}
```

Output, exit code 0:

```json
{"version": "0.1.0", "texts": [{"pseudonymized": "Appeler Mme <pseudonymized name> au <pseudonymized phone>", "typed": "Appeler Mme PERSON_NAME au PHONE"}, {"pseudonymized": "RAS", "typed": "RAS"}]}
```

- `texts` keeps the order and the length of the input. An empty array is accepted and an empty string stays empty.
- `pseudonymized` replaces each detected value by a pseudonym that stays the same for the same value and the same key.
- `typed` replaces each detected value by its type in upper case. It does not depend on the key.
- `version` is the version of the detector that produced `typed`. Any change of a `typed` output comes with a new version, which a snapshot test enforces for a binary built with `--locked` on the toolchain of `rust-toolchain.toml`.
- Any failure (invalid input, missing key, unreachable mapping table, including in the middle of a run) gives exit code 1, an empty standard output and one line on standard error that never contains an input value. An unknown argument gives exit code 2.

### Limit of the name detection

In a free text, a name is only detected after a civility (`Mme`, `M.`, `Dr`...) or when it is in the French name dictionary of the `fake` crate. Exit code 0 means that the values the detector recognizes are pseudonymized, not that the text holds no personal data.

## Configuration

- `JAQEN_DATA_DIR`: absolute path of the directory that holds the secret and the mapping table. Without it, jaqen uses a `jaqen` directory in the data directory of the user. A relative path is refused. jaqen never reads the variables of any other tool.
- `RUST_LOG`: log level, written on standard error.

If the secret and the mapping table disagree, empty `JAQEN_DATA_DIR` to start a new mapping.

## Install

```sh
cargo +1.94.0 install --locked --git https://github.com/invivo-digital-factory/jaqen-pseudonymizer --tag vX.Y.Z
```

## Library

The crate exposes the detection (`detect_spans`, `structural_spans`, `typed_text`), the keyed pseudonymization (`Pseudonymizer`), the text replacement, the `PseudonymStore` port and its SQLite adapter. It depends on no other tool.

## License

Apache-2.0.
