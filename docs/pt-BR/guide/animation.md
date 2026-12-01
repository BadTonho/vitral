# Animação

## Transições

`.transition(...)` faz um elemento se mover até os novos valores em vez de saltar: fundo, borda, raio de canto, sombra, contorno, cor do texto, opacidade e deslocamento.

```rust
let theme = use_theme();
let hovered = Interaction::new();
card()
    .interaction(hovered)
    .transition(move || {
        let motion = theme.get().motion;
        Some(Transition::eased(motion.fast, motion.standard))
    })
    .offset(move || Point::new(0.0, if hovered.is_hovered() { -4.0 } else { 0.0 }))
```

Use as durações e curvas do `motion` do tema, que é zero quando o usuário pede menos movimento. Um `.transition(Transition::spring(Spring::BOUNCY))` fixo também funciona, e também é ignorado com movimento reduzido.

`.opacity(...)` esmaece um elemento e tudo o que há nele; cada forma esmaece por conta própria. `.offset(...)` move apenas o que é desenhado, não o lugar do elemento para o layout ou a entrada.

## Valores animados

Para todo o resto, como um número que vai subindo ou um gráfico que cresce:

```rust
let shown = animated(
    move || total.get(),
    || Transition::eased(Duration::from_millis(300), Easing::LINEAR),
);
text(move || format!("{:.0}", shown.get()))
```

Números, pontos, cores, cantos, bordas e sombras podem ser animados; implemente `Interpolate` para os seus próprios tipos. Um valor animado com duração fixa também é ignorado com movimento reduzido.

## Temporizadores

`use_timers().after(delay, callback)` roda código depois, na thread da interface. Ele devolve um handle para cancelar. O callback precisa conferir se o que ele usa ainda existe, ou ser cancelado com `on_cleanup`.

## Camadas

Popovers, menus, diálogos e toasts do Vitral aparecem e somem esmaecendo. Mude isso com `Look::with_layer_motion`; o visual sem estilo os mostra na hora. Overlays próprios usam `Overlay::motion`.

## Testes

`TestHarness::advance_time` move o relógio; o próximo layout ou `scene()` avança o que se move. Defina `reduce_motion` nas preferências do harness para testar o comportamento sem esperar as animações.
