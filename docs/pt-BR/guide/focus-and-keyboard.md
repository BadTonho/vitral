# Foco, Teclado e Atalhos

A entrada do teclado vai para o elemento que tem o **foco**. Esta página mostra como deixar elementos focáveis, mover o foco, tratar teclas e ligar atalhos a ações.

## Foco

```rust
let search = FocusHandle::new();
column((
    container(text("Perfil")).focusable(),
    text_edit(query).focus(search),
    container(text("Avançado")).focusable().tab_stop(false),
))
```

- `.focusable()` permite que um elemento receba o foco, por Tab ou por clique. O texto editável (`text_edit`) já é focável.
- `.focus(handle)` liga um elemento a um `FocusHandle`. `handle.focus()` e `handle.blur()` movem o foco pelo código, por exemplo a partir de um atalho. `handle.is_focused()` e `handle.is_focus_visible()` são reativos, então propriedades com closures podem desenhar um anel de foco:

  ```rust
  .border(move || if search.is_focus_visible() { anel } else { simples })
  ```

  `is_focus_visible` só é verdadeiro quando o foco veio do teclado (Tab ou `FocusHandle::focus`), como os anéis de foco dos navegadores: um clique dá o foco sem anel.
- `.tab_stop(false)` tira um elemento focável da ordem do Tab; ele ainda recebe o foco por cliques e pelo código.
- `.focus_on_click(false)` faz um clique no elemento, ou em qualquer coisa dentro dele, deixar o foco onde estava, como fazem os botões de uma barra de ferramentas: o texto em edição continua recebendo as teclas. O Tab e `FocusHandle::focus` ainda dão o foco a ele.
- `.on_focus(...)` e `.on_blur(...)` rodam quando o elemento ganha ou perde o foco.
- `.disabled(prop)` ignora o ponteiro, o teclado e o foco no elemento e em tudo dentro dele. Um elemento que fica desabilitado perde o foco.
- `.focus_trap()` mantém Tab e Shift+Tab dentro do elemento enquanto o foco está nele, como os diálogos precisam.
- `.focus_group()` faz dos elementos focáveis internos uma única parada de Tab, como os radios.
- `.outline(prop)` desenha um anel em volta do elemento, sem ocupar espaço, para indicar o foco.

Tab e Shift+Tab percorrem os elementos focáveis na ordem em que aparecem na árvore, voltando ao início nas pontas. Focar um elemento pelo teclado o rola para a vista.

Clicar move o foco para o elemento focável mais próximo sob o ponteiro; clicar onde nada é focável remove o foco.

## Estilo por estado

`Interaction` informa se um elemento está sob o ponteiro, pressionado, focado ou desabilitado:

```rust
let state = Interaction::new();
container(text("Salvar"))
    .focusable()
    .interaction(state)
    .background(move || if state.is_pressed() { escuro } else if state.is_hovered() { realce } else { normal })
```

O `StateStyle` do crate de temas escolhe um valor para um `InteractionState` inteiro, na ordem desabilitado, pressionado, sob o ponteiro, focado, normal.

## Teclas

Os eventos de tecla começam no elemento focado e sobem até a raiz. Sem nada focado, começam no elemento mais externo da view.

```rust
.on_key_down(|event: &KeyEvent| {
    if event.key == Key::Named(NamedKey::Escape) {
        fechar();
        Propagation::Stop
    } else {
        Propagation::Continue
    }
})
```

`KeyEvent` traz a tecla lógica `key` (o que a tecla significa no layout atual, como `"a"` ou `"é"`), o código físico `code` (onde ela fica no teclado), os `modifiers`, se é uma repetição (`repeat`) e o `text` que ela digita. Devolver `Propagation::Stop` encerra o evento: os pais, os atalhos e a entrada de texto não o veem.

`.on_text_input(...)` recebe o texto digitado e o texto confirmado por um método de entrada, para elementos que editam texto do seu próprio jeito. `.on_ime_preedit(...)` recebe o texto que um método de entrada ainda está compondo, com o seu cursor, para o elemento desenhá-lo; um texto vazio encerra a composição. `.ime_area(...)` informa onde está o cursor do elemento, em relação a ele, para o método de entrada abrir a lista de candidatos ao lado dele e não no canto do elemento.

## Ações e atalhos

Uma **ação** é qualquer tipo definido pela aplicação. Atalhos disparam ações; elementos as tratam:

```rust
#[derive(Clone, Copy)]
enum Command { Save, Find }

column(content)
    .bind("Mod+S", Command::Save)
    .bind("Mod+F", Command::Find)
    .on_action(|command: &Command| match command {
        Command::Save => salvar(),
        Command::Find => search.focus(),
    })
```

- Uma ação viaja do elemento focado (ou, sem foco, do elemento sob o ponteiro, ou do elemento mais externo da view) até a raiz. O primeiro elemento com um handler `on_action` para o seu tipo a executa.
- Os atalhos de elementos mais próximos do foco têm prioridade sobre os de mais acima. `App::bind` e `App::keymap` adicionam atalhos a todas as janelas, procurados depois dos atalhos dos elementos.
- `ViewTree::dispatch(acao)` envia uma ação pelo código, por exemplo a partir de um menu.

### Escrevendo atalhos

`Shortcut::parse` entende `Ctrl`, `Alt`, `Shift`, `Meta` (também `Cmd`, `Super`, `Win`) e `Mod`, que é Command no macOS e Control nos outros sistemas, unidos por `+`. As teclas são um único caractere ou um nome como `Enter`, `Tab`, `Space`, `Backspace`, `Delete`, `Escape`, `Left`, `PageDown`, `Home` ou `F1` a `F35`; `Plus` é a tecla `+`. Teclas separadas por espaços formam uma **sequência**: `"Mod+K Mod+S"`.

- Uma tecla que começa uma sequência espera a próxima, mesmo quando também tem um atalho sozinha. Uma segunda tecla que não completa nada descarta a sequência e é consumida.
- Letras correspondem ao caractere digitado, então os atalhos seguem o layout do teclado. Em layouts que digitam outro alfabeto, como cirílico ou grego, também correspondem à tecla no mesmo lugar de um teclado americano, então `Ctrl+C` continua copiando.
- Atalhos que não podem ser lidos não param a aplicação: a ligação é ignorada e o problema é informado por `App::on_error` (`ViewTree::take_errors` nos testes).

`Shortcut::label(plataforma, nome)` escreve um atalho para menus. A aplicação dá os nomes dos modificadores e das teclas, então os rótulos podem ser traduzidos; `LabelPart::mac_symbol` dá os símbolos do macOS, como `⌘` e `⇧`.

### As teclas do próprio Vitral

Tab, as teclas de edição dos campos de texto, as teclas dos componentes e as de rolagem também são ações: `FocusAction`, `EditAction`, `ControlAction` e `ScrollAction`, ligadas por `Keymap::platform_defaults` com as convenções de cada sistema. Uma aplicação pode ligar os mesmos atalhos às suas próprias ações, que têm prioridade. Uma tecla pode disparar várias ações em sequência: as setas movem o cursor num campo de texto, senão agem no componente focado (como um slider), senão rolam.

### Digitação e atalhos

Quando um texto editável tem o foco, uma tecla que digita texto (sem Control nem Command; AltGr continua digitando) vai para o texto antes de qualquer atalho, então atalhos de uma tecla só, como `J`, não atrapalham a digitação.

## Testes

O `TestHarness` pressiona atalhos com `press("Mod+S")`, digita com `type_text`, move o foco com `tab` e `shift_tab` e informa o elemento focado com `focused`. `HarnessOptions::platform` escolhe as convenções seguidas por `Mod` e pelas teclas padrão.
