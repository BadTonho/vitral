# Roadmap e Decisões

O Vitral é um framework de UI de uso geral para aplicações desktop em Rust de qualquer tipo. Esta página registra as decisões de produto tomadas até agora e a ordem em que o framework é construído.

## Decisões

| Tema | Decisão |
| --- | --- |
| Plataformas | Windows, Linux e macOS. Celular e web ficam fora por enquanto. |
| Como escrever interfaces | Rust puro com métodos encadeados, como `button("Salvar").on_click(...)`. Uma macro opcional pode vir depois como conveniência, nunca como exigência. |
| Licença | `MIT OR Apache-2.0`, à escolha de quem usa. |
| Visual padrão | Em aberto. A meta é oferecer três: a linguagem visual própria do Vitral, um visual que acompanha cada sistema operacional e um modo sem estilo para aplicações que desenham tudo por conta própria. Decidido no último estágio. |
| Versão mínima do Rust | 1.89 (edition 2024), conferida pela CI. Subiu de 1.85 na 0.0.2, porque o `cosmic-text` e o `wgpu` exigem. |
| Versões | Versões `0.0.x` iniciais no crates.io, para que os nomes pertençam ao projeto. Elas são honestas sobre o estado atual. |

## Escolhas de arquitetura

- **Árvore de elementos persistente com sinais reativos.** Quando um valor muda, só as partes da interface que o leem são atualizadas, o que mantém interfaces grandes rápidas e as pequenas simples.
- **Comportamento separado da aparência.** Todo componente tem duas camadas: o comportamento (estado, eventos, foco e acessibilidade), que nunca desenha nada, e o tema, que decide a aparência. Os três visuais padrão acima são temas sobre o mesmo comportamento, então escolher entre eles nunca significa reescrever componentes.
- **Async sem runtime fixo.** O trabalho em segundo plano entrega os resultados à interface, e a aplicação escolhe o executor.
- **Partes opcionais atrás de features do Cargo,** como webviews, SVG e o renderizador por software, para que as aplicações paguem só pelo que usam.
- **Base:** `taffy` (layout), `cosmic-text` (texto), `wgpu` (GPU), `resvg` (SVG), `winit` (janelas e entrada), `accesskit` (acessibilidade) e `wry` (webviews), além de um renderizador por software para máquinas sem GPU utilizável, como máquinas virtuais e área de trabalho remota.

## Estágios

1. **Núcleo** (concluído na 0.0.2): aplicação e janela, árvore de elementos com sinais, layout Flexbox/Grid, retângulos com cantos arredondados, bordas e sombras, texto simples, entrada de mouse e um harness de testes que roda sem janela. Termina com os exemplos "olá mundo" e "contador".
2. **Interação:** edição de texto com métodos de entrada (IME), foco e navegação por Tab, atalhos de teclado e ações, área de transferência, rolagem, listas virtualizadas e tokens de tema (claro, escuro, alto contraste).
3. **Componentes básicos,** cada um com comportamento, tema e acessibilidade: botão, checkbox, radio, switch, slider, campos de texto e número, select, barra de progresso e imagem.
4. **Camadas e janelas:** animações (transições, molas e a opção "reduzir movimento" do sistema), popups, menus, diálogos, toasts, várias janelas e diálogos de arquivo.
5. **Mídia:** imagens, SVG, um canvas vetorial, uma superfície `wgpu` da própria aplicação (para jogos, CAD, vídeo e 3D) e arrastar e soltar.
6. **Componentes avançados:** data grid, árvore, abas, painéis divididos, um inspetor de elementos e o renderizador por software.
7. **Integração com o sistema:** webviews, bandeja do sistema, notificações e crates opcionais como gráficos, seletores de data e cor, uma visão de código e painéis acopláveis.
8. **Visual padrão:** resolver a decisão em aberto acima e entregar os temas escolhidos.

Cada estágio adiciona testes para tudo o que entrega e exemplos de tipos diferentes de aplicação.
