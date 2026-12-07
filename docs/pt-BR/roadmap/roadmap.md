# Roadmap e Decisões

O Vitral é um framework de UI de uso geral para aplicações desktop em Rust de qualquer tipo. Esta página registra as decisões de produto tomadas até agora e a ordem em que o framework é construído.

## Decisões

| Tema | Decisão |
| --- | --- |
| Plataformas | Windows, Linux e macOS. Celular e web ficam fora por enquanto. |
| Como escrever interfaces | Rust puro com métodos encadeados, como `button("Salvar").on_click(...)`. Uma macro opcional pode vir depois como conveniência, nunca como exigência. |
| Licença | `MIT OR Apache-2.0`, à escolha de quem usa. |
| Visuais | Três tipos de tema sobre os mesmos componentes: sem estilo, o tema próprio do Vitral (em três variantes) e temas que seguem o visual de cada sistema operacional. Veja [Temas](#temas). |
| Visual padrão | O tema próprio do Vitral, adaptado às preferências do sistema, na variante Equilibrada. |
| Versão mínima do Rust | 1.89 (edition 2024), conferida pela CI. Subiu de 1.85 na 0.0.2, porque o `cosmic-text` e o `wgpu` exigem. |
| Versões | Versões `0.0.x` iniciais no crates.io, para que os nomes pertençam ao projeto. Elas são honestas sobre o estado atual. |

## Escolhas de arquitetura

- **Árvore de elementos persistente com sinais reativos.** Quando um valor muda, só as partes da interface que o leem são atualizadas, o que mantém interfaces grandes rápidas e as pequenas simples.
- **Comportamento separado da aparência.** Todo componente tem duas camadas: o comportamento (estado, eventos, foco e acessibilidade), que nunca desenha nada, e o tema, que decide a aparência em cada estado (normal, hover, pressionado, com foco, desabilitado). Todos os visuais abaixo são temas sobre o mesmo comportamento, então trocar de visual nunca significa reescrever componentes.
- **Async sem runtime fixo.** O trabalho em segundo plano entrega os resultados à interface, e a aplicação escolhe o executor.
- **Partes opcionais atrás de features do Cargo,** como webviews, SVG e o renderizador por software, para que as aplicações paguem só pelo que usam.
- **Base:** `taffy` (layout), `cosmic-text` (texto), `wgpu` (GPU), `resvg` (SVG), `winit` (janelas e entrada), `accesskit` (acessibilidade) e `wry` (webviews), além de um renderizador por software para máquinas sem GPU utilizável, como máquinas virtuais e área de trabalho remota.

## Temas

A aplicação escolhe um visual; nada no comportamento dos componentes muda com ele.

### Sem estilo

Componentes com comportamento completo, suporte a teclado e acessibilidade, mas sem aparência. A aplicação desenha cada estado por conta própria. Feito para aplicações com identidade visual própria, como produtos com marca forte, launchers, ferramentas criativas e menus de jogos. Esta camada é a base sobre a qual todos os outros temas são construídos.

### Tema próprio do Vitral

Um tema desenhado, com modos claro, escuro e alto contraste, em três variantes que a aplicação escolhe:

| Variante | Característica |
| --- | --- |
| **Neutra** | Limpa e discreta. Superfícies opacas; combina com qualquer aplicação sem chamar atenção para si. |
| **Equilibrada** (padrão) | Uma base neutra e muito legível, com translucidez só nas camadas que flutuam sobre o conteúdo: menus, popups, diálogos e toasts. |
| **Vidro** | O visual mais marcante do Vitral: superfícies translúcidas com desfoque, camadas e profundidade, inspiradas no nome. A legibilidade vem primeiro: o texto sempre fica sobre uma superfície com contraste suficiente. |

Os valores do tema são reativos, então uma aplicação pode deixar seus usuários trocarem de variante ou de modo em tempo real, por exemplo numa tela de configurações, sem reiniciar.

### Visual do sistema

Crates opcionais com temas que seguem o design de cada sistema operacional, desenhados pelo Vitral em vez de usar os widgets do próprio sistema (misturar controles nativos com uma superfície desenhada na GPU quebra a sobreposição, o recorte e as animações). Ordem planejada:

1. `vitral-theme-fluent`: Windows 11.
2. `vitral-theme-macos`: macOS.
3. `vitral-theme-adwaita` e `vitral-theme-breeze`: GNOME e KDE, já que o Linux não tem um visual nativo único.

Eles usam as fontes e os ícones do sistema quando estão instalados, mas nunca distribuem recursos cuja licença proíbe isso, como Segoe UI, SF Pro ou SF Symbols. Cada tema sai completo ou não sai, para evitar um visual que é quase, mas não exatamente, nativo.

### Preferências do sistema

Todo tema pode ler o que o usuário escolheu no sistema operacional: modo claro ou escuro, cor de destaque, fonte padrão e escala de texto, alto contraste e "reduzir movimento". O tema próprio do Vitral as segue por padrão, o que dá boa parte da sensação de uma aplicação nativa sem imitar nenhuma.

### Tokens de tema

Todos os temas são construídos sobre os mesmos tokens, então podem ser combinados e ajustados:

- **Cores por função**, não por tom: superfície, superfície elevada, texto, texto secundário, destaque, texto sobre destaque, borda, anel de foco, perigo, aviso, sucesso, seleção e barra de rolagem.
- **Forma e espaço:** raios dos cantos, passos de espaçamento, larguras de borda.
- **Tipografia:** famílias, tamanhos, pesos e alturas de linha para cada função de texto.
- **Profundidade e materiais:** sombras para cada elevação, e se uma superfície é opaca ou translúcida com desfoque.
- **Movimento:** durações e curvas de easing, zeradas quando o sistema pede para reduzir o movimento.
- **Estilos de componente por estado:** como cada componente fica normal, em hover, pressionado, com foco ou desabilitado.

## Estágios

1. **Núcleo** (concluído na 0.0.2): aplicação e janela, árvore de elementos com sinais, layout Flexbox/Grid, retângulos com cantos arredondados, bordas e sombras, texto simples, entrada de mouse e um harness de testes que roda sem janela. Termina com os exemplos "olá mundo" e "contador".
2. **Interação** (concluído na 0.0.3): edição de texto com métodos de entrada (IME), foco e navegação por Tab, atalhos de teclado e ações, área de transferência, rolagem, listas virtualizadas, os tokens de tema acima e a leitura das preferências do sistema (modo, cor de destaque, fonte, contraste, movimento reduzido).
3. **Componentes básicos** (concluídos na 0.0.4, com [dívida técnica de leitor de tela](#dívida-técnica)), cada um com comportamento sem estilo, acessibilidade e o tema do Vitral nas variantes Neutra e Equilibrada: botão, checkbox, radio, switch, slider, campos de texto e número, select, barra de progresso e imagem. O suporte a leitores de tela no macOS (VoiceOver) e no Linux (Orca) ainda não foi verificado.
4. **Camadas e janelas** (concluído na 0.0.5): animações (transições, molas e a opção "reduzir movimento" do sistema), popovers, menus, diálogos, toasts, várias janelas e diálogos de arquivo, além de superfícies translúcidas com desfoque do fundo, que completam a variante Equilibrada e habilitam a variante Vidro. O desfoque mostra o que está atrás de uma superfície dentro da janela; a janela em si é opaca. Os componentes novos não foram conferidos com leitor de tela.
5. **Mídia** (concluído na 0.0.6): decodificação de imagens (feature `images`), filtragem linear/nearest e tintagem, renderização SVG em HiDPI via `resvg` (feature `svg`), um canvas vetorial 2D reativo, uma superfície `wgpu` da própria aplicação composta com cantos arredondados e camadas translúcidas (para jogos, CAD, vídeo e 3D), e arrastar e soltar interno e de arquivos do sistema operacional.
6. **Componentes avançados** (implementados na versão em desenvolvimento): grade editável e virtualizada, árvore virtualizada, abas, painéis divididos, inspetor de elementos somente leitura e renderização opcional por software quando a inicialização da GPU falha. Veja [Componentes avançados](../guide/advanced-components.md).
7. **Integração com o sistema** (implementada na versão em desenvolvimento): um ponto de extensão para crates opcionais (extensões de plataforma, serviços e hosts nativos), um ícone na bandeja do sistema, notificações do sistema e webviews, além de crates opcionais de gráficos, seletores de data e de cor, um visualizador de código e painéis encaixáveis, cada uma atrás de uma feature do `vitral`. Veja [Integração com o sistema](../guide/system-integration.md), [Gráficos](../guide/charts.md), [Seletores de data e de cor](../guide/pickers.md), [Visualizador de código](../guide/code-view.md), [Painéis encaixáveis](../guide/docking.md) e [Extensões](../architecture/extensions.md).
8. **Visuais do sistema** (implementados na versão em desenvolvimento): crates opcionais de tema e visual (`vitral-theme-fluent`, `vitral-theme-macos`, `vitral-theme-adwaita` e `vitral-theme-breeze`) atrás das features `theme-*` / `system-themes`, `system_theme_choice()` e `system_look()`, structs completas de estilo para componentes avançados (`ItemStyle`, `TabStyle`, `SplitterStyle`) e acabamento final das variantes próprias do Vitral. Veja [Temas do sistema](../guide/system-themes.md).

Cada estágio adiciona testes para tudo o que entrega e exemplos de tipos diferentes de aplicação.

## Dívida técnica

Problemas conhecidos que não bloqueiam o próximo estágio.

### Leitores de tela

Encontrados com o Narrator no Windows (em português), usando o exemplo `gallery` no estilo padrão.

- **Posição errada nos conjuntos.** Botões de rádio e opções de lista são anunciados uma posição acima. O Vitral conta as posições a partir de um, o AccessKit conta a partir de zero, e o `vitral-a11y` repassa o número sem ajuste.
- **Total ausente.** O Narrator não diz quantas opções existem. A causa vista no código é que o `vitral-a11y` define o total em cada item, enquanto o AccessKit o espera no grupo ou na lista.
- **Teste ausente.** Os testes conferem as posições na árvore do próprio Vitral, não nos nós convertidos para o AccessKit. A correção precisa de um teste destes últimos, e os grupos de rádio e os selects precisam ser conferidos de novo com o Narrator.
- **A confirmar.** Uma barra de progresso sem valor conhecido é lida como "0%", embora o Vitral não envie um valor atual. Apagar um texto selecionado foi lido como "nova linha" na única vez em que foi testado. Nenhum dos dois foi comparado com outra aplicação.
- **Não conferido.** Os estilos Neutral e Unstyled, os modos claro, escuro e de alto contraste escolhidos no exemplo, campos inválidos, descrições e os outros exemplos.
- **Componentes do estágio 4.** Popovers, menus, diálogos, toasts e os anúncios deles não foram experimentados com o Narrator nem com outro leitor de tela. A semântica deles só é conferida em testes.
- **Componentes do estágio 6.** Grade, árvore, abas e painéis divididos têm testes automatizados de teclado e acessibilidade. Os anúncios ainda precisam de verificação manual com Narrator, VoiceOver e Orca.
- **Componentes do estágio 7.** Gráficos, calendários, seletores de cor, o visualizador de código e os painéis encaixáveis só são conferidos em testes. O visualizador de código ainda não expõe a seleção às tecnologias assistivas.

### Estágio 7

- **Verificação manual.** O ícone na bandeja, as notificações e as webviews foram construídos e testados com simulações, e o código de sistema deles compila para cada plataforma na CI. Ainda precisam ser experimentados à mão: no Windows, com os exemplos `background_sync` e `help_browser`, e no Linux (KDE, GNOME com AppIndicator, Xfce) e no macOS, onde nada foi experimentado ainda.
- **Webviews no Wayland.** Uma página não pode ser colocada dentro de uma janela Wayland, então informa `Unsupported` nele. O XWayland funciona.
- **Webviews acima da interface.** Uma página é uma janela nativa, então sempre aparece acima do que o Vitral desenha. Ela se esconde enquanto algo a cobre, em vez de ser desenhada por baixo.
- **Notificações no macOS** exigem que a aplicação esteja num bundle.
- **Visualizador de código.** Não há quebra de linha. Caracteres que as fontes desenham mais largos que uma célula, como muitos do Leste Asiático, não são medidos. Um Shift+clique não estende a seleção, porque os eventos do ponteiro não trazem as teclas modificadoras.
- **Camadas que não cabem.** Um popover ou calendário mais alto que a janela é cortado, em vez de encolher ou rolar.
- **Painéis encaixáveis.** Abas não podem ser arrastadas entre janelas, então um grupo flutuante só volta quando sua janela fecha ou pelo menu da aba. Janelas flutuantes abrem na posição padrão do sistema.
