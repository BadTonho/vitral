# Arquitetura da Acessibilidade

Três camadas, para que cada uma possa ser testada sem as que estão acima.

## Semântica no `vitral-view`

Os elementos têm um papel e propriedades (`Semantics`, reativas como as outras). `ViewTree::semantics` lista uma `SemanticTree`: os papéis implícitos pelo conteúdo (texto, editores, contêineres de rolagem, imagens) são preenchidos, contêineres sem significado são achatados, elementos ocultos e subárvores com `semantics_hidden` ficam de fora, camadas flutuantes aparecem sob o seu dono (com uma modal aberta, só ela e o que está acima são listados), e radios e opções de lista são numerados. Os nomes vêm do rótulo, depois do elemento que rotula e depois do conteúdo, para os papéis nomeados por ele; o texto usado como nome não é repetido. O texto editável informa o conteúdo como é mostrado (senhas mascaradas), a seleção e as linhas visuais com a posição de cada caractere.

`ViewTree::perform_semantic_action` recusa elementos removidos, ocultos ou desabilitados. O controle do elemento vê a ação primeiro, para que um campo numérico confira um valor ditado; senão, a árvore foca, clica, rola até o elemento ou edita texto, com as mesmas regras do teclado.

O vocabulário é do próprio Vitral, então as mudanças do AccessKit ficam fora do `vitral-view` e o harness consulta papéis sem ele.

## `vitral-a11y`

`AccessibilityTree` transforma uma `SemanticTree` em atualizações do AccessKit, enviando só os nós que mudaram e sempre onde está o foco. O texto editável ganha um filho `TextRun` por linha visual, dividido a cada 255 caracteres, e é isso que permite aos leitores de tela acompanhar o cursor. Os pedidos viram `SemanticAction`s; posições de texto voltam a ser posições em bytes. Os testes entregam cada atualização ao `accesskit_consumer`, que rejeita árvores malformadas.

## A plataforma

Cada janela recebe um adaptador do `accesskit_winit`. Ele precisa existir antes de a janela ser mostrada pela primeira vez, então as janelas são criadas ocultas e mostradas depois. A árvore só é listada enquanto uma tecnologia assistiva está ouvindo, então aplicações sem uma não pagam nada. Todo evento de janela vai primeiro ao adaptador; depois de cada frame, o que mudou é enviado.
