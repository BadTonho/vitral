# Animação

Nada no Vitral se move em uma thread própria. Tudo o que muda com o tempo avança quando um quadro é desenhado, a partir do `Clock` da árvore, que os testes movem à mão.

## `vitral-animation`

A parte pura, sem relógio nem janela:

- `Interpolate` mistura números, pontos, cores, cantos, bordas, sombras e contornos. As cores são misturadas pré-multiplicadas pelo alfa, então desvanecer para transparente mantém o matiz, e continuam dentro da faixa quando uma mola passa do alvo. Uma sombra ou contorno ausente aparece a partir de, ou some até, uma cópia transparente do outro.
- `Transition` é como uma mudança se move: uma duração ao longo de uma curva `Easing`, ou uma `Spring` (mola). As molas são resolvidas de forma exata, sem integração passo a passo, então o resultado não depende da taxa de quadros. A duração delas é o tempo até ficarem a um milésimo do alvo, nunca mais que dez segundos.
- `Tween<T>` é um valor a caminho. Trocar o alvo parte do valor atual, então nada salta. A velocidade não é carregada adiante.

## Na árvore

Três coisas se movem:

- **Propriedades de elementos.** Com `Element::transition`, um novo fundo, borda, raio de canto, sombra, contorno, cor de texto, opacidade ou deslocamento vira uma trilha do valor mostrado até o novo. O primeiro valor é aplicado na hora. Uma cor de texto herdada não tem de onde partir e muda na hora.
- **Valores.** `animated(source, transition)` é um sinal que segue `source`. Ele para junto com o escopo que o criou.
- **Temporizadores.** `use_timers().after(delay, callback)` roda uma vez quando um quadro o encontra vencido. Os toasts expiram assim.

`ViewTree::layout` e `ViewTree::frame` primeiro avançam os três. Temporizadores e valores animados executam código da aplicação, então rodam com a árvore liberada. `needs_frame` é verdadeiro enquanto algo se move ou um temporizador venceu, e `next_deadline` cobre o próximo temporizador e, enquanto algo se move, o próximo quadro; no resto do tempo o loop de eventos dorme. Uma janela sem nada a mostrar, como uma minimizada, não é acordada.

Com movimento reduzido (um tema cuja duração normal é zero, que é o que `Theme::from_preferences` entrega quando o sistema pede), as mudanças acontecem na hora e as trilhas em andamento terminam. Os temporizadores continuam rodando.

## Overlays saindo

Um overlay com `Overlay::motion` aparece e some esmaecendo e deslizando. Ao fechar, ele sai imediatamente da lista de overlays abertos: não recebe entrada nem foco, não é descrito para tecnologias assistivas, e o foco já voltou. Ele continua desenhado até as trilhas terminarem, e então seus elementos e efeitos são removidos. Reabri-lo, ou remover o dono, o remove imediatamente.

## Opacidade e deslocamento

`Element::opacity` multiplica a opacidade de cada primitiva desenhada dentro do elemento. Não é composição de grupo: onde as formas se sobrepõem, o que está embaixo aparece através do que está em cima. `Element::offset` move apenas o desenho; o layout e a entrada continuam onde o elemento está.
