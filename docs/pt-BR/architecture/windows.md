# Janelas e Diálogos de Arquivo

A árvore de elementos não sabe nada sobre as janelas do sistema. Uma interface pede o que precisa, e quem roda as árvores executa: o `vitral-platform`, ou um teste.

## O hub

Um `WindowHub`, compartilhado por todas as janelas de uma aplicação, guarda:

- uma entrada por janela, com um sinal que diz se ela está aberta e o seu handler de fechamento;
- os `WindowCommand`s pedidos e ainda não executados: abrir, fechar, focar, definir o título e mostrar um diálogo de arquivo;
- um escopo próprio, para os sinais que sobrevivem a qualquer janela.

`use_windows`, `use_window` e `use_file_dialog` encontram o hub no contexto que a árvore fornece. Fora de uma aplicação, abrir não faz nada e um diálogo de arquivo responde que está indisponível.

## Na plataforma

Os pedidos entram em uma fila e nunca são executados dentro do handler de evento que os fez: criar uma janela exige o loop de eventos, e fechar uma descartaria a árvore que está rodando. O loop os executa antes de voltar a esperar. Uma janela que não consegue abrir é relatada a `App::on_error` e contada como fechada. Quando o usuário fecha uma janela, `WindowHub::request_close` pergunta antes ao handler da interface. A aplicação termina quando não resta nenhuma janela nem há outra esperando para abrir.

Cada janela tem sua própria árvore, renderizador e adaptador de acessibilidade. O runtime reativo é compartilhado, então um sinal alterado por uma janela atualiza as outras. Os sinais de uma árvore param quando a janela dela fecha; o estado compartilhado entre janelas é criado com `Windows::shared`, no escopo do hub.

Não há janelas modais nativas. A modalidade é a dos [diálogos](controls-and-overlays.md) dentro de uma janela.

## Diálogos de arquivo

Com a feature `file-dialogs`, o `vitral-platform` mostra os diálogos do sistema com o [`rfd`](https://docs.rs/rfd): os diálogos do Windows e do macOS, e o portal de desktop XDG no Linux. A thread da interface nunca espera. O diálogo é criado nela, como o macOS exige, e aguardado em uma thread própria, que envia a resposta de volta ao loop de eventos; nenhum runtime async é necessário. O callback fica na thread da interface e só roda se a janela que pediu ainda estiver aberta.

`Ok(None)` significa que o diálogo fechou sem escolha. `Err` significa que ele não pôde ser mostrado: sem a feature, ou se ele não conseguir iniciar ou parar de forma inesperada. O `rfd` não informa por que um diálogo do sistema deixou de aparecer, por exemplo em um desktop Linux sem portal; essa falha parece um cancelamento.

## Testes

O `TestHarness` compartilha um hub com os harnesses das janelas que ele abre. Nada acontece até o teste executar um comando: abrir a janela com `TestHarness::open_window`, relatar um fechamento com `WindowHub::closed`, ou chamar o `done` de um diálogo com uma resposta.
