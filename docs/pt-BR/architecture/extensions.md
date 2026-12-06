# Arquitetura das Extensões

Crates opcionais como `vitral-tray`, `vitral-notify` e `vitral-webview` ampliam o que uma aplicação pode fazer, sem que a crate de plataforma saiba delas. Três peças tornam isso possível: extensões de plataforma, serviços e hosts nativos. Cada uma é genérica, então aplicações e crates de terceiros também podem usá-las.

## Extensões de plataforma (`vitral-platform`)

`PlatformExtension` é um trait. Uma aplicação registra extensões com `App::extension`, e o runner as chama na thread do event loop, que é a thread principal no macOS:

| Método | Chamado quando |
| --- | --- |
| `started` | O event loop começa, antes de as primeiras janelas abrirem. |
| `services` | Uma janela vai construir a interface; a extensão adiciona serviços para as views dela. |
| `window_opened` / `window_closed` | Uma janela abriu e mostra a interface / fechou, então o conteúdo nativo dentro dela precisa sair. |
| `message` | Chega uma mensagem enviada pelo `ExtensionProxy` desta extensão. |
| `about_to_wait` | O loop tratou todos os eventos pendentes. `ExtensionCx::wake_at` pede para ser chamado de novo até um certo momento, por exemplo para processar os eventos de outro toolkit. |
| `keeps_running` | O loop pergunta se a aplicação continua rodando sem janelas, como um ícone na bandeja precisa. |
| `exiting` | A aplicação termina; os recursos nativos são liberados. |

Todos os métodos têm uma implementação padrão vazia. Pelo `ExtensionCx`, uma extensão pode:

- obter o seu `ExtensionProxy`;
- listar as janelas abertas como `WindowAccess`;
- abrir janelas (`app_windows`) ou alcançar uma (`window_handle`);
- informar um erro ao gancho de erros da aplicação (`report`);
- encerrar a aplicação (`exit`).

`WindowAccess` implementa `HasWindowHandle` e `HasDisplayHandle` do `raw-window-handle`, reexportado pela `vitral-platform`, para que conteúdo nativo possa ter a janela como pai. Ele também dá a chave, o tamanho e a escala da janela.

### Mensagens de outras threads

Callbacks do sistema costumam chegar em outras threads: uma conexão D-Bus, um callback COM ou o IPC de um motor web. `ExtensionProxy` é `Send + Clone`. `send` embrulha a mensagem num evento de usuário do event loop, marcado com o índice da extensão. O runner a entrega ao `message` daquela extensão, na thread do loop, em ordem. Nada da interface é tocado fora dessa thread.

## Serviços (`vitral-view`)

`Services` é um mapa de tipos para valores `Rc`. O runner reúne os serviços de todas as extensões quando uma janela constrói a árvore, e a árvore os fornece como contexto. Uma view lê um com `use_service::<T>()`, que devolve `None` quando nenhuma extensão o fornece. As crates embrulham isso numa função própria, como `use_tray` ou `use_notifier`.

Nos testes, `HarnessOptions::service` fornece os mesmos tipos sem sistema nenhum, por exemplo `Notifier::memory()` ou um `TrayHandle` sem ligação com o sistema.

## Hosts nativos (`vitral-view`)

`native_host(handle)` é um elemento que reserva espaço para conteúdo que o Vitral não desenha, como uma webview ou a janela filha de um player de vídeo. Ele faz layout, recebe entrada e tem semântica como um contêiner. Depois de cada quadro, a árvore informa `NativeBounds` ao seu `NativeHostHandle`:

- `rect`: a área que o elemento reservou, em pixels lógicos da janela;
- `visible`: a parte de `rect` que sobra depois do recorte pelos ancestrais, como um contêiner de rolagem;
- `covered`: se algo foi pintado sobre a área, como um menu, popover ou diálogo.

A cena registra a área de cada host e o seu lugar na ordem de pintura (`NativeArea` na `vitral-render`). `covered` confere se algum item pintado depois dele se sobrepõe à parte visível. Os limites viram `None` quando o host é escondido, fica totalmente transparente ou sai da árvore.

O código dono do conteúdo nativo acompanha o sinal dos limites num effect. A extensão de webview, por exemplo, faz isto:

- posiciona a página em `visible`;
- esconde a página enquanto `covered` é verdadeiro, porque janelas nativas sempre aparecem acima da superfície da GPU;
- destrói a página quando o elemento sai da árvore ou a janela fecha.

## Por que este desenho

- **Nenhuma dependência da plataforma em crates opcionais.** O runner só conhece o trait. Uma crate como a `vitral-tray` depende da plataforma, nunca o contrário, então as aplicações compilam só o que usam.
- **Uma thread para a interface.** As extensões rodam na thread do loop, e o proxy é o único caminho vindo de outras threads. O runtime reativo, que é de uma thread só, continua seguro.
- **Testável sem sistema.** As views dependem de serviços, não do sistema, então os testes fornecem simulações pelo harness. Cada crate mantém o código de sistema atrás de um trait interno de backend, que os testes substituem.
