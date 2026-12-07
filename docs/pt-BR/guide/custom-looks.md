# Visuais Próprios

Todo componente tem duas camadas. O **comportamento** cuida de estado, entrada, foco e acessibilidade, e nunca desenha. O **visual** é um *skin*: uma função das partes do componente para elementos. Trocar o visual nunca significa reescrever um componente.

## Looks

Um `Look` reúne um skin para cada componente.

- `Look::vitral()` é o padrão: o visual do próprio Vitral, seguindo o tema.
- `Look::unstyled()` não desenha nada além do conteúdo da aplicação. O suporte a teclado e leitores de tela funciona igual.

```rust
pub fn menu() -> impl View {
    provide_look(Look::unstyled().with_button(menu_button));
    column((button("Continuar"), button("Novo jogo")))
}
```

`provide_look` vale para os componentes montados dali em diante no escopo em execução; chame-o no começo da função de view, ou dentro de uma closure de `dynamic` para aquela parte. Um componente mantém o visual com que foi montado, então trocar de visual em tempo de execução significa montá-lo de novo, como o `dynamic` faz. Aplicações que nunca usam o visual do Vitral podem desligar a feature `vitral-look` do `vitral`; o padrão passa a ser sem estilo.

## Escrevendo um skin

Um skin recebe as partes do seu componente, como `ButtonParts { content, state, emphasis }`, e devolve elementos. Ele roda uma vez; o que muda vai em propriedades com closures que leem o estado:

```rust
fn menu_button(parts: ButtonParts) -> Element {
    let state = parts.state;
    row(parts.content)
        .padding(Edges::symmetric(12.0, 24.0))
        .background(move || if state.is_hovered() { aceso } else { apagado })
        .outline(move || state.is_focus_visible().then(|| anel))
}
```

Lembre de mostrar todos os estados: hover, pressionado, foco pelo teclado e desabilitado. Um skin só desenha: o componente liga seu foco, sua entrada e sua semântica ao elemento devolvido. Texto decorativo, como um indicador desenhado, deve usar `.semantics_hidden()` para não entrar no nome do componente.

Algumas partes pedem que o skin marque elementos: o skin de um slider liga `parts.track` e `parts.thumb` com `.element_ref(...)`, para que o arraste leve o ponteiro ao que foi desenhado.

`.skin(...)` num builder muda uma única instância; o select também tem `.list_skin` e `.option_skin`. Popovers, menus, itens e separadores de menu, diálogos, toasts e a pilha de toasts também têm skins. Um visual ainda decide como essas camadas aparecem (`with_layer_motion`) e a cor que um diálogo desenha atrás de si (`with_scrim`); o visual sem estilo as mostra na hora, sem nada atrás.

## Ajustando o visual do Vitral

Com a feature `vitral-look`, cada skin vem de uma struct de estilo simples montada a partir do tema, como `ButtonStyle`, `ToggleStyle`, `SliderStyle`, `ProgressStyle`, `FieldStyle`, `SelectStyle`, `PanelStyle`, `MenuStyle`, `DialogStyle`, `ToastStyle`, `ItemStyle`, `TabStyle` ou `SplitterStyle`, em `vitral::widgets::vitral_look`. Mude os campos que quiser (incluindo opções como `ButtonStyle::shadow`, `FieldStyle::focus_bottom_bar`, `MenuStyle::highlight_text` ou `TabStyle::indicator`) e use o construtor correspondente (`*_with`, incluindo `menu_separator_with`, `toast_stack_with`, `grid_cell_with`, `tree_item_with`, `tab_with` e `splitter_with`):

```rust
let mais_redondo = Look::vitral().with_button(vitral_look::button_with(|theme, emphasis| {
    let mut style = ButtonStyle::from_theme(theme, emphasis);
    style.radius = 999.0;
    style
}));
```

Veja no exemplo `custom_look` um menu de jogo montado sobre o visual sem estilo.
