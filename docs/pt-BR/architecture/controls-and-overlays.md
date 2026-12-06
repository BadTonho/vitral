# Controles e Camadas Flutuantes

As primitivas de que os componentes são feitos. Elas são públicas, então outras crates podem criar componentes do mesmo jeito.

## Controles

Um `Control` é comportamento ligado a um elemento, num lugar separado dos handlers da aplicação, então um nunca substitui o outro. Ele é compartilhado e recebe `&self`: pode mover o foco de dentro de uma chamada e ser chamado de novo. Ele recebe:

- pressionamentos e, com `ControlCx::capture_pointer`, arrastes aonde o ponteiro for, terminando com o soltar ou um cancelamento (janela sem foco, elemento desabilitado ou removido);
- `Click`, antes do handler de clique da aplicação;
- `ControlAction`s (`Press`, `Confirm`, setas, `PageUp`, `PageDown`, `Home`, `End`, `Open`, `Cancel`, `ContextMenu`), ligadas pelo keymap padrão e religáveis. Uma tecla ligada a várias coisas tenta a edição, depois o controle focado e depois a rolagem;
- o ponteiro chegando sobre ele;
- teclas soltas, texto digitado que nenhum atalho usou, mudanças de foco, movimentos dentro de um grupo de foco e pedidos de tecnologias assistivas.

Um controle atualiza o próprio estado antes de chamar o código da aplicação, que pode remover o elemento. `ElementRef` permite que um controle encontre partes do que desenhou, como o botão deslizante de um slider.

## Grupos de foco

`.focus_group()` faz dos elementos focáveis internos uma única parada de Tab: o que tem foco, ou o `.group_current`, ou o primeiro que pode receber foco. `ControlCx::focus_in_group` move entre eles, pulando os desabilitados e ocultos.

## Regras de entrada

Só o botão esquerdo clica e mostra elementos pressionados; o visual de pressionado acompanha o ponteiro entrando e saindo do elemento. O estado desabilitado chega ao `Interaction` de tudo dentro de um elemento desabilitado, e elementos desabilitados não definem o cursor.

## Camadas flutuantes

`Element::overlay` liga um conteúdo mostrado enquanto um sinal é verdadeiro. A raiz da camada tem o dono como pai lógico, então teclas, ações, estado desabilitado e contexto o seguem, mas o layout a coloca sob a janela, e ela é pintada e testada acima de tudo, na ordem em que as camadas abriram, sem os recortes dos ancestrais do dono. Eventos de ponteiro, a roda e a rolagem até um elemento param na raiz dela.

Ela é posicionada ao lado da âncora (o dono, ou `anchor_to`), no lado preferido ou no outro quando este tem mais espaço, deslocada para ficar na janela e limitada ao espaço disponível; o limite depende só da âncora e da janela, então o posicionamento nunca oscila.

Ela fecha com Esc (a do topo), um clique fora dela e da âncora (consumido por padrão), Tab (ou prende o Tab), a janela perdendo o foco, e o dono sendo ocultado, desabilitado ou removido, ou a âncora saindo da vista pela rolagem. Ela pega o foco quando pedido (`initial_focus`, `focus_first`) e o devolve quando fecha com ele. O lugar do foco é registrado antes de o conteúdo ser construído, então um conteúdo que foca um de seus elementos enquanto é construído mantém esse foco, e fechar ainda devolve o foco para onde estava. Camadas se aninham; fechar uma fecha as que ela possui.

Além de ficar ao lado de uma âncora, uma camada pode ficar no centro ou em um canto da janela, ou ao lado de um ponto. Só as ancoradas fecham quando a âncora sai da vista pela rolagem. Uma camada **modal** desenha um véu sobre o que está embaixo; enquanto ela está aberta, o teste de ponteiro, o foco, as ações assistivas e a árvore semântica param nela e no que está acima, e a janela perder o foco não a fecha. Uma camada **sempre no topo** fica acima das outras, até das abertas depois, como os toasts. O que um clique fora faz (`OutsidePress::Consume`, `PassThrough` ou `Ignore`), e se Escape e a perda de foco da janela a fecham, são opções. Escape passa pelas camadas sempre no topo que não fecha, e uma modal que ele não fecha fica com a tecla.

## O que é construído sobre isto

Popovers, menus, diálogos e toasts do `vitral-widgets` usam só essa API pública. Um submenu é uma camada do seu item, e por isso fechar um menu fecha os submenus; um clique fora de um submenu passa adiante para fechar os menus em volta. Um menu de contexto é colocado em um ponto e aberto por `Element::on_context_menu`, alcançado pelo botão direito e pela tecla Menu ou Shift+F10. Tudo flutua dentro da janela: não há janelas de popup.
