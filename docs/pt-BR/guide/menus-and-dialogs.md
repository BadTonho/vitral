# Popovers, Menus, Diálogos e Toasts

Todos flutuam sobre a interface, dentro da janela: um menu perto de uma borda se move ou encolhe para caber, sem sair da janela. Cada um tem suporte a teclado, semântica para leitores de tela, o visual do Vitral e uma [forma sem estilo](custom-looks.md). Todo texto vem da aplicação.

## Popover

```rust
let open = signal(false);
popover(
    open,
    button("Filtrar").on_click(move || open.update(|open| *open = !*open)),
    move || switch(only_favorites, "Só favoritas"),
)
.accessible_label("Filtrar")
```

Ele abre ao lado da âncora (`.placement(...)`), recebe o foco, mantém o Tab dentro e devolve o foco. Escape ou um clique fora o fecha.

## Menus

```rust
menu_button("Exibir", move || {
    Menu::new()
        .item(MenuItem::new("Atualizar").shortcut("F5").on_select(refresh))
        .item(MenuItem::new("Exportar").disabled(true))
        .separator()
        .item(MenuItem::checkbox("Grade", grid))
        .item(MenuItem::submenu("Zoom", move || {
            Menu::new()
                .item(MenuItem::radio("100%", zoom, 100))
                .item(MenuItem::radio("200%", zoom, 200))
        }))
})
```

O menu é montado a cada abertura. Um clique, Espaço, Enter ou ↓ o abre; setas, Home, End e a digitação movem; → e ← abrem e deixam submenus; Escape fecha um menu por vez; Tab ou um clique fora fecha todos. Escolher fecha o menu e devolve o foco antes de `on_select` rodar. `.shortcut(...)` apenas mostra as teclas: vincule-as com `Element::bind` ou um keymap.

`context_menu(content, menu)` abre um menu com o botão direito, ou com a tecla Menu ou Shift+F10 abaixo do elemento com foco. Para elementos próprios, `Element::on_context_menu` recebe o ponto.

`menu_popup(open, anchor, menu)` serve para menus que a própria aplicação abre, como depois de descobrir o que está sob o ponteiro num canvas que ela mesma desenha: coloque `open` em `true` e o menu aparece ao lado de `anchor`, ou em `.at_point(...)` em coordenadas da janela. O menu volta `open` para `false` ao fechar, então a aplicação fica sabendo que ele foi dispensado.

## Diálogos

```rust
dialog(confirm, "Excluir esta foto?", move || {
    column((
        text("Não dá para desfazer."),
        row((
            button("Cancelar").on_click(move || confirm.set(false)),
            button("Excluir").emphasis(Emphasis::Danger).on_click(delete),
        )),
    ))
})
.alert()
```

Um diálogo é modal: enquanto está aberto, nada mais na janela recebe o ponteiro ou o foco, e os leitores de tela recebem apenas o diálogo e o que está acima dele. Ele não ocupa espaço, então coloque-o em qualquer lugar da view. O foco vai para o primeiro controle (`.initial_focus(...)` escolhe outro, como a resposta segura), o Tab fica dentro, e o foco volta quando ele fecha. Um conteúdo que move o foco para dentro de si enquanto é construído, como um calendário que foca o dia selecionado, mantém esse foco, e o foco continua voltando para onde estava quando a camada fecha. Escape o fecha (`.close_on_escape(false)` o mantém) e um clique fora não (`.close_on_outside_press(true)` permite). `.on_dismiss(...)` informa por que ele se fechou.

Atalhos da janela inteira, vinculados com `App::bind` ou `App::keymap`, continuam funcionando com um diálogo aberto.

## Toasts

```rust
let toasts = toaster();
// Em qualquer lugar da view; não ocupa espaço.
toast_host(toasts).corner(Corner::BottomRight)
// Depois, em um handler:
toasts.show(
    Toast::new("Foto excluída")
        .duration(Duration::from_secs(8))
        .action("Desfazer", undo),
);
```

Toasts nunca pegam o foco e ficam acima dos diálogos. Duram cinco segundos, a menos que `.duration` ou `.persistent` diga outra coisa, e o tempo não passa enquanto o ponteiro ou o foco está sobre um deles. `.close_button(label)` adiciona um botão para fechar. `Info` e `Success` são marcados para anúncio sem interromper, e `Warning` e `Error` para anúncio na hora. O host mostra cinco por vez (`.max_visible`); os outros esperam. O que importa também precisa estar acessível de outra forma, já que um toast vai embora.

## Conteúdo flutuante próprio

`Element::overlay` é a primitiva por trás de todos eles. Um `Overlay` pode ser ancorado, `.centered()`, `.in_corner(...)` ou `.at_point(...)`, `.modal(scrim)` e `.topmost()`. Veja [controles e overlays](../architecture/controls-and-overlays.md).

Conteúdo que só mostra algo sobre o que está embaixo, como um cartão de hover descrevendo o texto sob o ponteiro, pode ser `.pointer_transparent()`: cliques, hover e a roda do mouse passam por ele e por seus filhos até o que está abaixo, como se ele não estivesse ali.
