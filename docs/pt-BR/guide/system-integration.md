# Integração com o Sistema

Três crates opcionais ligam uma aplicação ao sistema operacional: um ícone na bandeja do sistema, as notificações do sistema e páginas web dentro da interface. Cada uma é uma feature do Cargo no `vitral`, então aplicações que não as usam não as compilam:

```toml
vitral = { version = "0.0.6", features = ["tray", "notifications", "webview"] }
```

| Feature | Crate | Reexportada como |
| --- | --- | --- |
| `tray` | `vitral-tray` | `vitral::tray` |
| `notifications` | `vitral-notify` | `vitral::notify` |
| `webview` | `vitral-webview` | `vitral::webview` |

As três seguem o mesmo padrão. A aplicação adiciona uma *extensão* ao `App`. A extensão conversa com o sistema na thread do event loop e entrega às views um handle por meio de um *serviço*. As views obtêm esse handle com `use_tray`, `use_notifier` ou com o elemento `webview`. Veja [Extensões](../architecture/extensions.md) para saber como isso funciona por dentro.

O Vitral não traz textos. Todo rótulo, dica, título e texto de botão vem da aplicação, no idioma dos seus usuários.

## Bandeja do sistema

Um ícone na área de notificação no Windows, na barra de menus no macOS e na área de status no Linux. Ele tem uma dica e um menu de ações, itens marcáveis, separadores e submenus.

```rust
use vitral::tray::{Tray, TrayEvent, TrayExtension, TrayMenu};

let tray = Tray::new(icon)
    .tooltip("Backup")
    .menu(
        TrayMenu::new()
            .item("open", "Abrir")
            .check("pause", "Pausar backups", false)
            .separator()
            .item("quit", "Sair"),
    );

App::new()
    .extension(
        TrayExtension::new(tray)
            .keep_running() // fechar a última janela mantém o ícone
            .on_event(|event, cx| {
                if matches!(event, TrayEvent::Item { id, .. } if id == "quit") {
                    cx.exit();
                }
            }),
    )
    .window(WindowOptions::new("Backup"), app)
    .run()
```

- **Numa view:** `use_tray()` devolve um `TrayHandle`. Com ele, uma view muda o ícone (`set_icon`), a dica, o menu e a visibilidade, marca ou habilita itens e escuta eventos (`on_event`). `TrayHandle::new` cria um substituto, sem ligação com o sistema, para fornecer nos testes com `HarnessOptions::service`.
- **Eventos:** clicar no ícone gera `TrayEvent::Activated`. Escolher um item gera `TrayEvent::Item { id, checked }`, em que `checked` é o novo estado de um item marcável.
- **`keep_running`:** a aplicação continua rodando depois que a última janela fecha, para que a bandeja possa trazer uma janela de volta com `cx.app_windows().open(...)`.
- **Ícones:** use ícones quadrados de 32 por 32 pixels ou mais; eles são redimensionados para caber.

| Sistema | Como aparece |
| --- | --- |
| Windows | `Shell_NotifyIconW`, com um menu popup nativo. |
| macOS | Um `NSStatusItem` na barra de menus, com um `NSMenu`. |
| Linux | O protocolo StatusNotifierItem, com o menu pelo D-Bus, como o KDE, o Xfce, o Cinnamon, o Budgie e o GNOME com a extensão AppIndicator o mostram. Onde nada o hospeda, o gancho de erros da aplicação é avisado de que a bandeja está indisponível. |

## Notificações

Notificações do sistema, com título, corpo, ícone, urgência e botões.

```rust
use vitral::notify::{AppIdentity, Notification, NotificationEvent, NotifyExtension, use_notifier};

App::new()
    .extension(NotifyExtension::new(AppIdentity::new("Backup", "com.example.backup")))
    .window(WindowOptions::new("Backup"), || {
        let notifier = use_notifier().expect("a extensão o fornece");
        notifier.on_event(|event| {
            if let NotificationEvent::Action { action, .. } = event {
                // "open" foi pressionado
            }
        });
        button("Fazer backup agora").on_click(move || {
            let _ = notifier.show(
                &Notification::new("Backup concluído")
                    .body("128 arquivos estão seguros.")
                    .action("open", "Mostrar arquivos"),
            );
        })
    })
    .run()
```

`show` devolve um `NotificationId`, ou um `NotifyError`:

- `Unavailable`: o sistema não consegue mostrar notificações aqui;
- `Denied`: o usuário as desativou;
- `Failed`: o sistema recusou.

Os eventos informam cliques, botões e dispensas com o mesmo id. `Notifier::memory()` registra as notificações em vez de mostrá-las, para testes.

Cada sistema tem suas regras:

- **Windows** mostra toasts para um AppUserModelID, o `id` do `AppIdentity`. Aplicações instaladas o registram com o atalho no menu Iniciar. Caso contrário, na primeira vez que a aplicação roda, a extensão o registra para o usuário atual, com o nome da aplicação.
- **macOS** só permite notificações a aplicações dentro de um bundle, e pergunta ao usuário uma vez. Fora de um bundle, como com `cargo run`, as notificações ficam indisponíveis.
- **Linux** usa o servidor de notificações da área de trabalho (`org.freedesktop.Notifications`), ou o portal da área de trabalho dentro de um sandbox Flatpak.

## Páginas web

`webview(&page)` coloca uma página web na interface, renderizada pelo motor do sistema: WebView2 no Windows, WKWebView no macOS e WebKitGTK no Linux.

```rust
use vitral::webview::{WebView, WebViewExtension, webview};

App::new()
    .extension(WebViewExtension::new().data_dir(cache_dir))
    .window(WindowOptions::new("Ajuda"), || {
        let page = WebView::url("https://example.com/help");
        page.on_message(|text| println!("a página diz {text}"));
        page.on_navigation(|url| url.starts_with("https://example.com/"));
        let shown = page.clone();
        column((text(move || shown.title()), webview(&page).grow(1.0)))
    })
    .run()
```

- **Conteúdo:** `WebView::url` ou `WebView::html` para começar, depois `navigate`, `load_html`, `reload` e `eval(script)`.
- **Mensagens:** a página envia texto com `window.ipc.postMessage(text)`, que chega em `on_message` na thread da interface.
- **Navegação:** `on_navigation` decide quais endereços a página pode abrir. `on_new_window` impede que a página abra janelas próprias e entrega à aplicação cada endereço que ela pedir.
- **Estado:** `title()`, `is_loading()`, `current_url()` e `error()` seguem sinais, então um texto ligado a eles se atualiza sozinho.
- **Opções:** `transparent`, `devtools`, `user_agent`, `initialization_script`, `background` (a cor exibida antes de a página pintar), e `deny_downloads` e `deny_permissions` para páginas que não devem salvar arquivos nem pedir câmera, microfone ou localização.
- **Teclado:** `focus` dá o teclado à página; `release_focus` o devolve à janela, já que uma página clicada pelo usuário continua com ele mesmo quando um elemento recebe o foco. `WebViewExtension::data_dir` define onde o motor guarda o cache e o armazenamento; a aplicação escolhe a pasta.

A página é uma janela nativa sobre a interface, então sempre aparece acima do que o Vitral desenha. O elemento acompanha o layout, a rolagem e o recorte. Enquanto um menu, popover ou diálogo o cobre, a página fica escondida, e o fundo do próprio elemento aparece no lugar dela. Quando um contêiner de rolagem corta parte do elemento, a página é ajustada à parte que continua visível.

No Linux, as páginas precisam do WebKitGTK (`libwebkit2gtk-4.1`) e de uma sessão X11, incluindo o XWayland. Numa janela Wayland, a página informa `WebViewError::Unsupported`, e o elemento fica vazio.

## Exemplos

```sh
cargo run -p vitral --example background_sync --features tray,notifications
cargo run -p vitral --example help_browser --features webview
```

`background_sync` continua sincronizando pela bandeja depois que sua janela fecha, e notifica com um botão. `help_browser` mostra páginas de ajuda com navegação, mensagens vindas da página e um menu que cobre a página.
