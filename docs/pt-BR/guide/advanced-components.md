# Componentes avançados

## Grade de dados editável

Monte a grade com `data_grid(label, columns, rows, selection, read_cell)`. A função de linhas retorna chaves únicas e estáveis na ordem atual de exibição. Cada `GridColumn` define o cabeçalho, a largura em pixels lógicos e se a coluna pode ser ordenada ou editada. A grade só cria as linhas próximas da área visível. O vínculo de seleção guarda uma chave de linha e o índice da coluna, contado a partir de zero.

Conecte `.sort(binding)` ao estado que ordena as linhas. Selecionar um cabeçalho ordenável alterna entre ordem crescente e decrescente. Use as setas para navegar pelas células. Selecione uma célula editável e pressione Enter ou F2, ou dê um clique duplo para editá-la. Pressione Enter para chamar `.on_edit` ou Esc para descartar o rascunho. Sair da célula ou remover a linha também descarta o rascunho. Se a função retornar um erro, a grade mostra a mensagem da aplicação e mantém o editor aberto.

```sh
cargo run -p vitral --example inventory
```

## Árvores, abas e painéis divididos

- `tree_view` recebe valores `TreeItem` aninhados com chaves estáveis, um vínculo de seleção única e um vínculo com as chaves expandidas. Use as setas para Direita e Esquerda para expandir, recolher ou navegar entre pai e filho. Cima, Baixo, Home e End navegam pelas linhas visíveis.
- `tabs` mostra um painel conforme um vínculo de seleção contado a partir de zero. Cada `Tab` recebe um rótulo e uma função que cria o painel. Esquerda e Direita ativam e focam a aba anterior ou seguinte, voltando ao início ou ao fim nas extremidades. Guarde fora dessa função o estado que precisa persistir ao trocar de aba. `Tab::closable(label, on_close)` acrescenta um botão de fechar, chamado `label` para as tecnologias assistivas, e faz o Delete na aba fechá-la; `on_close` tira a aba da lista da aplicação. `Tab::focus(handle)` dá ao cabeçalho da aba um `FocusHandle`, para que a aplicação possa mover o foco até ele. `Tab::header(change)` muda o elemento do cabeçalho enquanto ele é construído, por exemplo para torná-lo origem de um arraste ou dar a ele um menu de contexto; o cabeçalho já trata cliques e teclas, então não troque esses handlers.
- `split_pane` vincula a fração de espaço do primeiro painel a um número de 0 a 1. Na orientação horizontal, os painéis ficam lado a lado. Arraste o divisor ou ajuste-o com as setas. Home e End levam o divisor aos limites definidos pelos tamanhos mínimos.

Esses componentes aceitam o visual padrão do Vitral e `Look::unstyled()`. Use `with_grid_cell`, `with_tree_item`, `with_tab` e `with_splitter` para personalizar as aparências.

## Inspetor e renderização por software

Habilite o inspetor com `App::inspector()`. Pressione F12 para abri-lo na janela atual. Clique em um elemento fora do inspetor ou escolha um item na árvore. Use as setas para navegar pela árvore e Esc para fechar. O inspetor mostra os identificadores dos elementos, o layout, a geometria e os papéis de acessibilidade. Nomes, textos e valores ficam de fora.

Com a feature `software-renderer`, o padrão `RendererPreference::Auto` tenta inicializar a GPU primeiro. Se houver falha, uma janela opaca pode usar a CPU. Escolha `RendererPreference::Software` para forçar CPU ou `RendererPreference::Gpu` para exigir GPU. Janelas nativas transparentes e superfícies `wgpu` incorporadas exigem GPU. O hook de erros da aplicação recebe um aviso para cada superfície dessas omitida no modo CPU.

```sh
cargo run -p vitral --example outline_browser --features software-renderer -- --software
```
