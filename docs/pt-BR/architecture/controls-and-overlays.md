# Controles e Camadas Flutuantes

As primitivas de que os componentes são feitos. Elas são públicas, então outras crates podem criar componentes do mesmo jeito.

## Controles

Um `Control` é comportamento ligado a um elemento, num lugar separado dos handlers da aplicação, então um nunca substitui o outro. Ele é compartilhado e recebe `&self`: pode mover o foco de dentro de uma chamada e ser chamado de novo. Ele recebe:

- pressionamentos e, com `ControlCx::capture_pointer`, arrastes aonde o ponteiro for, terminando com o soltar ou um cancelamento (janela sem foco, elemento desabilitado ou removido);
- `Click`, antes do handler de clique da aplicação;
- `ControlAction`s (`Press`, `Confirm`, setas, `PageUp`, `PageDown`, `Home`, `End`, `Open`, `Cancel`), ligadas pelo keymap padrão e religáveis. Uma tecla ligada a várias coisas tenta a edição, depois o controle focado e depois a rolagem;
- teclas soltas, texto digitado que nenhum atalho usou, mudanças de foco, movimentos dentro de um grupo de foco e pedidos de tecnologias assistivas.

Um controle atualiza o próprio estado antes de chamar o código da aplicação, que pode remover o elemento. `ElementRef` permite que um controle encontre partes do que desenhou, como o botão deslizante de um slider.

## Grupos de foco

`.focus_group()` faz dos elementos focáveis internos uma única parada de Tab: o que tem foco, ou o `.group_current`, ou o primeiro que pode receber foco. `ControlCx::focus_in_group` move entre eles, pulando os desabilitados e ocultos.

## Regras de entrada

Só o botão esquerdo clica e mostra elementos pressionados; o visual de pressionado acompanha o ponteiro entrando e saindo do elemento. O estado desabilitado chega ao `Interaction` de tudo dentro de um elemento desabilitado, e elementos desabilitados não definem o cursor.

## Camadas flutuantes

`Element::overlay` liga um conteúdo mostrado enquanto um sinal é verdadeiro. A raiz da camada tem o dono como pai lógico, então teclas, ações, estado desabilitado e contexto o seguem, mas o layout a coloca sob a janela, e ela é pintada e testada acima de tudo, na ordem em que as camadas abriram, sem os recortes dos ancestrais do dono. Eventos de ponteiro, a roda e a rolagem até um elemento param na raiz dela.

Ela é posicionada ao lado da âncora (o dono, ou `anchor_to`), no lado preferido ou no outro quando este tem mais espaço, deslocada para ficar na janela e limitada ao espaço disponível; o limite depende só da âncora e da janela, então o posicionamento nunca oscila.

Ela fecha com Esc (a do topo), um clique fora dela e da âncora (consumido por padrão), Tab (ou prende o Tab), a janela perdendo o foco, e o dono sendo ocultado, desabilitado ou removido, ou a âncora saindo da vista pela rolagem. Ela pega o foco quando pedido (`initial_focus`) e o devolve quando fecha com ele. Camadas se aninham; fechar uma fecha as que ela possui. O estágio 4 monta popups, menus e diálogos sobre isto.
