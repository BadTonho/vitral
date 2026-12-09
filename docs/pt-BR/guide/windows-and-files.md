# Janelas e Diálogos de Arquivo

## Abrir janelas

`App::window` abre janelas no início; a interface pode abrir outras.

```rust
let windows = use_windows();
button("Abrir").on_click(move || {
    windows.open(
        WindowOptions::new("Detalhes").size(420.0, 320.0),
        details,
    );
})
```

Chame `use_windows()` na função de view e mova o resultado para os handlers. A view da nova janela roda uma vez, depois do evento atual. O `WindowHandle` devolvido pode `close` (fechar), `focus` (focar) e `set_title` (renomear), minimizar, maximizar ou arrastar a janela e colocá-la em tela cheia com `set_fullscreen` ou `toggle_fullscreen`; `is_open()`, `is_maximized()` e `is_fullscreen()` são reativos. `use_window()` é a janela sendo montada, então o conteúdo dela pode fechá-la. A aplicação termina quando a última janela fecha.

## Janelas sem decorações

`WindowOptions::decorations(false)` deixa a barra de título e as bordas por conta da aplicação, que desenha as suas e move a janela com `drag_window`. Uma janela redimensionável sem decorações continua sendo redimensionada pelas bordas: uma faixa de `resize_border` pixels lógicos (4 por padrão) ao longo delas mostra as setas de redimensionar, e um clique ali redimensiona a janela em vez de chegar à interface. `resize_border(0.0)` desliga a faixa. Janelas maximizadas e em tela cheia não têm a faixa.

## Estado compartilhado entre janelas

Sinais criados na view de uma janela param quando ela fecha. Crie o que várias janelas usam com `Windows::shared`, uma única vez:

```rust
let windows = use_windows();
let playlist = windows.shared(|| signal(Vec::<Track>::new()));
```

Uma janela nova não vê o contexto fornecido na que a abriu, como `provide_look`; forneça de novo na view dela.

## Manter uma janela que o usuário pediu para fechar

```rust
let window = use_window();
let asking = signal(false);
window.on_close_requested(move || {
    if unsaved.get_untracked() {
        asking.set(true); // mostra um diálogo
        false
    } else {
        true
    }
});
```

Devolva false para manter a janela e chame `window.close()` quando o usuário responder; `close` não pergunta de novo. Não há janelas modais nativas: use um [diálogo](menus-and-dialogs.md).

## Diálogos de arquivo

Ligue a feature:

```sh
cargo add vitral --features file-dialogs
```

```rust
let files = use_file_dialog();
button("Abrir…").on_click(move || {
    files
        .clone()
        .title("Abrir uma imagem")
        .filter("Imagens", ["png", "jpg"])
        .open_file(move |result| match result {
            Ok(Some(path)) => load(path),
            Ok(None) => {}               // fechado sem escolher
            Err(error) => report(error), // não pôde ser mostrado
        });
})
```

Há também `open_files`, `save_file` (com `.file_name(...)`) e `pick_folder`; `.directory(...)` escolhe onde ele começa. A interface continua rodando enquanto o diálogo está aberto. O callback roda depois, na thread da interface, só se a janela ainda estiver aberta; confira se os sinais que ele usa continuam vivos quando pertencem a uma parte da interface que pode sumir. `save_file` apenas devolve o caminho: quem grava o arquivo é a aplicação.

Títulos e nomes de filtros vêm da aplicação, no idioma do usuário. No Linux, os diálogos vêm do portal de desktop XDG; onde não houver um, o diálogo pode não aparecer e a resposta parece um cancelamento.

## Testes

`TestHarness::take_window_commands` devolve o que a interface pediu. Abra uma janela com `ui.open_window(...)`, peça para fechar com `request_close`, e responda a um diálogo de arquivo chamando o `done` do comando. Nenhuma janela ou diálogo real é necessário.
