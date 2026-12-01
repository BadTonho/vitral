# Entrada

Como a árvore transforma eventos de ponteiro, roda, teclado e método de entrada em handlers, ações e texto. A camada de plataforma converte os eventos do sistema e os entrega à `ViewTree`; a árvore não sabe nada sobre janelas, e é assim que o `vitral-testing` a conduz.

## A árvore nunca fica emprestada enquanto o código da aplicação roda

Os handlers são tirados do elemento, chamados e devolvidos. As mudanças de sinais que a própria árvore faz, como um editor gravando o seu valor ou um contêiner de rolagem informando a sua posição, entram numa fila e rodam quando a árvore é liberada. Todo método público da `ViewTree` termina rodando essa fila. Assim, um handler pode mudar sinais cujos efeitos atualizam a árvore que o chamou.

## Ponteiro

1. A árvore encontra o elemento sob o ponteiro e os seus ancestrais, do mais interno para fora: a cadeia de acerto. Os filhos são testados antes do pai, o último desenhado primeiro, e só dentro de um pai que recorta. Elementos desabilitados e tudo dentro deles ficam fora da cadeia para pressionamentos, cliques e movimentos; o estado de ponteiro por cima ainda os vê.
2. Um pressionamento fora de uma camada flutuante aberta a fecha e, por padrão, não segue adiante. Um pressionamento numa barra de rolagem pega o polegar ou avança uma página, e não segue adiante.
3. Senão, o foco vai para o elemento focável mais próximo na cadeia, ou sai quando não há nenhum. Com o botão esquerdo, os elementos com um handle `Interaction` são marcados como pressionados, só enquanto o ponteiro fica sobre eles, e os [controles](controls-and-overlays.md) recebem o pressionamento, do mais interno até um deles usá-lo.
4. Um pressionamento num editor posiciona o cursor ou seleciona, por palavra num pressionamento duplo e por parágrafo num triplo (pressionamentos contam como repetidos dentro de 500 ms e 4 pixels).
5. O handler `on_pointer_down` mais próximo roda. Ao soltar, `on_pointer_up` roda, e o elemento pressionado com o botão esquerdo é clicado se o ponteiro estiver sobre ele.

Arrastar o polegar de uma barra de rolagem, uma seleção de texto ou um controle que capturou o ponteiro o acompanha até o botão ser solto, aonde quer que ele vá.

Soltar o botão direito pede um menu na posição do ponteiro ao elemento mais próximo com `on_context_menu`.

A roda vai para o contêiner de rolagem mais interno sob o ponteiro que ainda pode se mover na sua direção.

## Teclado

Uma tecla pressionada passa por estes passos até um deles usá-la:

1. Handlers `on_key_down`, do elemento focado até a raiz (a partir do elemento mais externo da view quando nada tem foco). `Propagation::Stop` encerra o evento.
2. Texto digitado no editor focado, quando a tecla digita texto imprimível sem Control nem Command.
3. Atalhos: a tecla, depois das teclas de uma sequência digitadas antes dela, é comparada com os atalhos do elemento focado e dos seus ancestrais, do mais próximo para fora, depois com o keymap da aplicação e por fim com os padrões do Vitral. Uma tecla que começa uma sequência mais longa espera a próxima. Uma correspondência completa dispara as suas ações em ordem até um elemento tratar uma; se nenhum tratar, a tecla segue adiante.
4. Texto para elementos com `on_text_input`, ou senão para o controle do elemento focado.

Teclas soltas vão para os handlers `on_key_up` e depois para o controle do elemento focado.

## Ações

Uma ação é um valor de qualquer tipo. Ela é enviada a partir do elemento focado, ou do elemento sob o ponteiro quando nada tem foco, ou do elemento mais externo da view, até a raiz. Em cada elemento, nesta ordem:

1. um handler `on_action` para o tipo da ação, que a trata;
2. para uma `ControlAction`, o controle do elemento;
3. para uma `EditAction`, a edição do próprio elemento se ele for texto editável;
4. para uma `ScrollAction`, a rolagem do próprio elemento se ele rola naquele eixo.

Uma `FocusAction` que ninguém trata move o foco para a próxima ou a anterior parada de Tab. Uma `ControlAction::Cancel` que ninguém trata fecha a camada flutuante do topo.

## Métodos de entrada

A plataforma informa ao método de entrada se o elemento focado aceita texto (`ViewTree::ime_allowed`) e onde fica o seu cursor (`ViewTree::ime_cursor_area`), para que a janela de candidatos apareça ao lado dele. As composições chegam como `ime_preedit` (mostrada no cursor, ainda fora do conteúdo) e `ime_commit` (inserida como um único passo de desfazer). Um clique encerra a composição sem inseri-la.

## Tempo

A árvore lê o tempo de um `Clock`, o real nas aplicações e um `ManualClock` nos testes, para cliques duplos, o piscar do cursor e [animações e temporizadores](animation.md). `ViewTree::next_deadline` diz à plataforma quando desenhar de novo mesmo sem mudanças, como na próxima piscada do cursor; o loop de eventos dorme até lá.
