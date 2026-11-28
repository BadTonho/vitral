# Compilação e Testes

## Requisitos

- Rust 1.85 ou mais recente (o `rust-version` de todas as crates; a CI confere), com os componentes `rustfmt` e `clippy`.

## Comandos

Execute na pasta do framework:

```sh
cargo build --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`cargo test --workspace` inclui duas verificações do workspace. `vitral_workspace_is_self_contained` falha quando alguma crate tem uma dependência `path` fora deste repositório. `published_crates_ship_the_license_files` falha quando uma crate publicável não tem `LICENSE-MIT` ou `LICENSE-APACHE`, ou quando as cópias dela diferem das que estão na raiz: o Cargo só empacota arquivos de dentro da pasta da crate, então cada crate publicada mantém a própria cópia. Os testes precisam do `cargo` disponível, o que sempre acontece quando eles rodam pelo Cargo.

## Convenções

- Mantenha as crates focadas; divida uma crate quando ela misturar responsabilidades.
- Adicione ou atualize testes a cada mudança de comportamento, incluindo casos de falha.
- Suporte Windows, Linux e macOS.
- Atualize `docs/en/` e o arquivo correspondente em `docs/pt-BR/` na mesma mudança.
