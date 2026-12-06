# Compilação e Testes

## Requisitos

- Rust 1.89 ou mais recente (o `rust-version` de todas as crates; a CI confere), com os componentes `rustfmt` e `clippy`.
- No Linux, o WebKitGTK para a feature `webview`, que `--all-features` inclui: `sudo apt install libwebkit2gtk-4.1-dev` no Debian e no Ubuntu, `sudo dnf install webkit2gtk4.1-devel` no Fedora.

## Comandos

Execute na pasta do framework:

```sh
cargo build --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test -p vitral-widgets --no-default-features
```

`cargo test --workspace` inclui duas verificações do workspace. `vitral_workspace_is_self_contained` falha quando alguma crate tem uma dependência `path` fora deste repositório. `published_crates_ship_the_license_files` falha quando uma crate publicável não tem `LICENSE-MIT` ou `LICENSE-APACHE`, ou quando as cópias dela diferem das que estão na raiz: o Cargo só empacota arquivos de dentro da pasta da crate, então cada crate publicada mantém a própria cópia. Os testes precisam do `cargo` disponível, o que sempre acontece quando eles rodam pelo Cargo.

`--all-features` inclui os diálogos de arquivo, que são opcionais, e todas as crates opcionais; compile também o `vitral` sem ela depois de mudá-los.

## Testes de GPU

Alguns testes desenham numa GPU de verdade, ou num adaptador por software (WARP no Windows, lavapipe no Linux), e conferem os pixels. Sem nenhum adaptador, eles imprimem `SKIPPED` e retornam. Defina `VITRAL_REQUIRE_GPU=1` para que a falta de adaptador os faça falhar; a CI faz isso no Windows e no Linux, então um teste pulado lá nunca passa em silêncio.

```sh
VITRAL_REQUIRE_GPU=1 cargo test --workspace
```

Os exemplos abrem janelas de verdade; confira-os manualmente depois de mudanças no desenho ou na entrada:

```sh
cargo run -p vitral --example hello
cargo run -p vitral --example counter
cargo run -p vitral --example form
cargo run -p vitral --example notes
cargo run -p vitral --example log_viewer
cargo run -p vitral --example themes
cargo run -p vitral --example gallery
cargo run -p vitral --example preferences
cargo run -p vitral --example order_form
cargo run -p vitral --example dashboard
cargo run -p vitral --example custom_look
cargo run -p vitral --example photo_library --features file-dialogs
cargo run -p vitral --example vector_studio --features svg
cargo run -p vitral --example background_sync --features tray,notifications
cargo run -p vitral --example help_browser --features webview
cargo run -p vitral --example sales_dashboard --features charts
cargo run -p vitral --example booking_form --features date-picker,color-picker
cargo run -p vitral --example source_browser --features code-view,dock
```

Coisas que os testes não cobrem e que vale experimentar à mão: digitar com um método de entrada (por exemplo, japonês, também em campos de senha e numéricos), a área de transferência do sistema com outras aplicações, e mudar o modo escuro, a cor de destaque, o alto contraste ou o tamanho do texto nas configurações do sistema com um exemplo aberto. Depois de mudanças nos componentes, use a `gallery` só com o teclado, nas escalas de 100%, 150% e 200%, com um leitor de tela, e abra um select perto de cada borda da janela.

O código de plataforma de cada sistema só compila nele. Para verificar o código de Linux e macOS a partir de outro sistema, adicione os alvos com `rustup target add x86_64-unknown-linux-gnu aarch64-apple-darwin` e rode `cargo clippy --workspace --all-targets --target <alvo> -- -D warnings`.

## Convenções

- Mantenha as crates focadas; divida uma crate quando ela misturar responsabilidades.
- Adicione ou atualize testes a cada mudança de comportamento, incluindo casos de falha.
- Suporte Windows, Linux e macOS.
- Atualize `docs/en/` e o arquivo correspondente em `docs/pt-BR/` na mesma mudança.
