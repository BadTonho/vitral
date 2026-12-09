# Acessibilidade

O Vitral descreve a interface aos leitores de tela pelas interfaces de acessibilidade do sistema, com o [AccessKit](https://accesskit.dev). Os componentes fazem isso sozinhos; a aplicação fornece os nomes.

## O que é descrito automaticamente

Texto, texto editável (com cursor e seleção, linha por linha), contêineres de rolagem e todos os componentes, com papel, nome, estado e valor. Contêineres que não significam nada por si ficam de fora. Senhas são descritas só pelo comprimento.

## O que a aplicação fornece

- **Nomes** para o que não mostra texto próprio: botões com ícone, sliders, campos, selects, barras de progresso e imagens. Use `.accessible_label(...)` no idioma do usuário, ou `.labelled_by(element_ref)` para usar um rótulo visível.
- **Descrições** com `.accessible_description(...)`, como o motivo de um campo ser inválido.
- **Decoração** escondida com `.semantics_hidden()`, ou `.decorative()` para imagens.

```rust
let caption = ElementRef::new();
column((
    text("E-mail").element_ref(caption),
    text_field(email).labelled_by(caption),
))
```

## Seus próprios componentes

Descreva um elemento com `.semantics(Semantics::new(Role::...))`, com propriedades reativas como `.toggled(...)`, `.value(...)` ou `.numeric(...)`. Pedidos de tecnologias assistivas chegam ao `Control` do elemento como `ControlEvent::Assistive`; foco, cliques, rolagem até o elemento e edição de texto são tratados pela árvore.

Um elemento que desenha o próprio texto editável, como um editor de código num canvas, o descreve com `.text(...)`: um `TextContent` com o texto, o cursor e a seleção como deslocamentos em bytes, e cada linha visual com seus limites e caracteres. Leitores de tela passam a lê-lo linha por linha como um campo de texto, e seus pedidos para mover a seleção ou mudar o texto (`SetTextSelection`, `ReplaceSelectedText`, `SetValue`) chegam ao `Control` do elemento. Num documento longo, descreva as linhas na tela.

```rust
let editor = canvas(draw)
    .focusable()
    .semantics(
        Semantics::new(Role::MultilineTextInput)
            .label("main.rs")
            .text(move || visible_text(document.get())),
    )
    .control(EditorRequests);
```

## Conferindo

- `TestHarness::assert_accessible()` falha quando um controle ou uma imagem não tem nome.
- Use a interface só com o teclado: Tab, Shift+Tab, Espaço, Enter, setas e Esc.
- Experimente um leitor de tela: Narrator no Windows (Win+Ctrl+Enter), VoiceOver no macOS (Cmd+F5) ou Orca no Linux.

**Situação:** no Windows, a árvore e as ações foram conferidas pela UI Automation, a interface que o Narrator usa. Uma conferência com o Narrator encontrou problemas, listados como [dívida técnica](../roadmap/roadmap.md#dívida-técnica). O VoiceOver no macOS e o Orca no Linux ainda não foram verificados.
