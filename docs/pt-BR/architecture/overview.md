# Visão Geral da Arquitetura

## Crates

```
vitral            ─► o que as aplicações usam: reexportações e um prelude
  ├─► vitral-widgets  ─► os componentes básicos, sem estilo e no visual do Vitral
  │
vitral-platform   ─► App, janelas, loop de eventos (winit), área de transferência, preferências do sistema
  ├─► vitral-a11y     ─► a árvore semântica para o AccessKit e de volta
  │
vitral-view       ─► árvore de elementos, construtores, entrada, foco, controles, camadas flutuantes,
  │                   edição, listas, semântica, pedidos de janelas e diálogos de arquivo
  ├─► vitral-animation ─► interpolação, curvas, molas, tweens
  ├─► vitral-reactive ─► sinais, memos, efeitos, escopos, contexto
  ├─► vitral-layout   ─► Flexbox, Grid e rolagem (taffy)
  ├─► vitral-theme    ─► tokens de tema, o tema do Vitral, o tipo das preferências do sistema
  └─► vitral-render   ─► cenas e o renderizador de GPU (wgpu)
        └─► vitral-text ─► fontes, modelagem, glifos, texto editável (cosmic-text)

vitral-core       ─► geometria, cores, tipos de pintura (usado por todas, não depende de nada)
```

Cada crate pode ser usada e testada sem as que estão acima dela. `vitral-layout`, `vitral-text`, `vitral-theme` e `vitral-reactive` não precisam de janela nem de GPU; `vitral-view` também não, e é assim que o `vitral-testing` conduz interfaces inteiras nos testes.

Veja [animação](animation.md) e [janelas e diálogos de arquivo](windows.md).

O `vitral-widgets` depende só do `vitral-view` e das crates abaixo dele: os componentes usam as mesmas primitivas públicas que outras crates de componentes podem usar. Veja [controles e camadas flutuantes](controls-and-overlays.md) e [acessibilidade](accessibility.md).

O `vitral-theme` guarda apenas dados: os tokens, o tema do Vitral e o tipo `SystemPreferences`. Ler as preferências de cada sistema é trabalho da plataforma.

## Um frame, passo a passo

1. **Montagem, uma vez.** `App::window` recebe uma função de view. Quando a janela abre, `ViewTree::with_options` a executa e transforma a descrição `Element` devolvida em elementos vivos. Propriedades passadas como closures viram efeitos; `dynamic`, `for_each` e `virtual_list` reconstroem a sua parte da árvore quando os seus sinais mudam. Veja [reatividade](reactivity.md).
2. **Mudança.** Um sinal muda, normalmente dentro de um handler de evento. Os efeitos que o leem guardam o novo valor no elemento e marcam o que ele precisa: repintura (uma cor), novo layout (visibilidade) ou nova medição (conteúdo de texto).
3. **Agendamento.** O runtime reativo chama seu hook de mudança; a plataforma acorda o loop de eventos e pede redesenho só às janelas cuja árvore mudou.
4. **Layout.** `ViewTree::frame` só recalcula o layout se algo o marcou, medindo textos e editores com o `vitral-text`. As posições de rolagem são aplicadas, e o que depende do layout se atualiza: os handles de rolagem recebem o tamanho visível, as listas virtuais montam as linhas que entraram em vista e os editores mantêm o cursor visível. Isso se repete, poucas vezes no máximo, enquanto mudar a árvore.
5. **Pintura.** A árvore é percorrida em ordem para uma `Scene`: em cada elemento, sua sombra, sua caixa, seu texto, imagem ou linha (ou, num editor, a seleção, o texto, o sublinhado da composição e o cursor), depois os filhos, recortados se o elemento recorta, e por fim suas barras de rolagem e seu contorno. As camadas flutuantes são pintadas depois da árvore toda, cada modal depois do seu véu. As tecnologias assistivas que estão ouvindo recebem então o que mudou.
6. **Desenho.** O `Renderer` converte a cena em instâncias de GPU na escala da janela e as desenha numa única passada. Veja [renderização](rendering.md).

A entrada faz o caminho inverso: a plataforma converte os eventos para pixels lógicos e tipos do Vitral, e a árvore os encaminha para handlers, foco, editores, contêineres de rolagem e ações. Veja [entrada](input.md).

## Regras que o código segue

- **Pixels lógicos em tudo** acima do renderizador. Só o renderizador multiplica pela escala da tela, então texto e formas ficam nítidos em telas de alta densidade.
- **Nenhum empréstimo mantido enquanto o código da aplicação roda.** O runtime reativo e a árvore de elementos tiram handlers e corpos de efeito antes de chamá-los. Um handler de clique pode mudar um sinal cujos efeitos atualizam a própria árvore que despachou o clique.
- **Erros são devolvidos, não registrados.** `App::run` devolve o motivo de não ter conseguido iniciar; `App::on_error` recebe problemas que não param a aplicação, como atalhos que não podem ser lidos, falhas da área de transferência e preferências que não podem ser lidas.
- **Nenhum texto para o usuário.** Os rótulos de atalhos recebem os nomes das teclas da aplicação, para que possam ser traduzidos.

## `vitral-core`

- `Point`, `Size`, `Rect` e `Edges` descrevem posições e tamanhos em pixels lógicos, com `y` crescendo para baixo. Tamanhos nunca são negativos.
- `Rect::contains` inclui as bordas superior e esquerda e exclui as bordas direita e inferior, então dois retângulos lado a lado nunca reivindicam o mesmo ponto.
- `Rect::intersect` retorna `None` quando os retângulos apenas se tocam. `Rect::inset` encolhe um retângulo pelo padding; `Rect::expanded` e `Rect::translated` o aumentam e o deslocam.
- `Color` guarda alfa direto (não pré-multiplicado), com canais entre 0.0 e 1.0. Aceita `#rgb`, `#rgba`, `#rrggbb` e `#rrggbbaa`, e `lerp` mistura duas cores.
- `Corners` (um raio por canto, limitado à metade do lado menor), `Border` e `Shadow` descrevem como uma caixa é pintada.

## Escopo

O Vitral é um framework de uso geral para todo tipo de aplicação desktop, de uma pequena janela de configurações a um editor de mídia, um dashboard ou uma ferramenta de desenvolvimento. As crates principais têm apenas os blocos de construção que qualquer interface precisa. Componentes que só fazem sentido para um tipo de aplicação ficam em crates opcionais construídas sobre a API pública, para que as aplicações que não precisam deles nunca paguem por eles.

## Independência

O framework é desenvolvido junto com uma aplicação, mas precisa funcionar sem ela:

- Nenhuma crate pode depender de código fora deste repositório, e as aplicações construídas com o framework nunca são dependências dele. `vitral-workspace-checks` roda `cargo metadata` no workspace durante `cargo test --workspace` e lista toda dependência `path` que sai do repositório.
- O framework não grava logs. Ele retorna os erros e deixa a aplicação registrá-los.
- Os textos exibidos ao usuário vêm da aplicação, então o framework não tem traduções próprias.
