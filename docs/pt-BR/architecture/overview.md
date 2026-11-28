# Visão Geral da Arquitetura

## Camadas

```
vitral-platform  ─► janelas, entrada, webviews (winit, wry)
vitral-a11y      ─► leitores de tela (accesskit)
vitral-render    ─► desenho na GPU (wgpu, modelagem de texto)
vitral-animation ─► transições e easing
vitral-layout    ─► Flexbox e Grid
        │
        ▼
vitral-core      ─► geometria, cores, tipos compartilhados (sem dependências)
```

Toda crate pode depender de `vitral-core`. Camadas superiores dependem das inferiores só quando precisam, então uma crate como `vitral-layout` pode ser usada e testada sem janela nem GPU.

## `vitral-core`

- `Point`, `Size`, `Rect` e `Edges` descrevem posições e tamanhos em pixels lógicos, com `y` crescendo para baixo. Tamanhos nunca são negativos.
- `Rect::contains` inclui as bordas superior e esquerda e exclui as bordas direita e inferior, então dois retângulos lado a lado nunca reivindicam o mesmo ponto.
- `Rect::intersect` retorna `None` quando os retângulos apenas se tocam. `Rect::inset` encolhe um retângulo pelo padding ou pela largura da borda sem gerar tamanho negativo.
- `Color` guarda alfa direto (não pré-multiplicado), com canais entre 0.0 e 1.0. Aceita `#rgb`, `#rgba`, `#rrggbb` e `#rrggbbaa`, e `lerp` mistura duas cores para transições.

## Escopo

O Vitral é um framework de uso geral para todo tipo de aplicação desktop, de uma pequena janela de configurações a um editor de mídia, um dashboard ou uma ferramenta de desenvolvimento. As crates principais têm apenas os blocos de construção que qualquer interface precisa. Componentes que só fazem sentido para um tipo de aplicação ficam em crates opcionais construídas sobre a API pública, para que as aplicações que não precisam deles nunca paguem por eles.

## Independência

O framework é desenvolvido junto com uma aplicação, mas precisa funcionar sem ela:

- Nenhuma crate pode depender de código fora deste repositório, e as aplicações construídas com o framework nunca são dependências dele. `vitral-workspace-checks` roda `cargo metadata` no workspace durante `cargo test --workspace` e lista toda dependência `path` que sai do repositório.
- O framework não grava logs. Ele retorna os erros e deixa a aplicação registrá-los.
- Os textos exibidos ao usuário vêm da aplicação, então o framework não tem traduções próprias.
