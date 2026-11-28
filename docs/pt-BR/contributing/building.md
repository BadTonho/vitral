# Compilação e Testes

## Requisitos

- Toolchain Rust estável e recente, com os componentes `rustfmt` e `clippy`.

## Comandos

Execute na pasta do framework:

```sh
cargo build --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`cargo test --workspace` inclui `vitral_workspace_is_self_contained`, que falha quando alguma crate depende de código fora da pasta do framework ou de uma crate da aplicação. O teste precisa do `cargo` disponível, o que sempre acontece quando ele roda pelo Cargo.

## Convenções

- Mantenha as crates focadas; divida uma crate quando ela misturar responsabilidades.
- Adicione ou atualize testes a cada mudança de comportamento, incluindo casos de falha.
- Suporte Windows e Linux.
- Atualize `docs/en/` e o arquivo correspondente em `docs/pt-BR/` na mesma mudança.
