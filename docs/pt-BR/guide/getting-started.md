# Primeiros Passos

Este guia monta um contador: um texto e um botão que soma um a cada clique.

## Adicione o Vitral

```sh
cargo add vitral
```

O Vitral precisa do Rust 1.89 ou mais recente e roda no Windows, no Linux e no macOS.

## Abra uma janela

```rust
use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Contador").size(360.0, 240.0), contador)
        .run()
}
```

`App::window` recebe as opções da janela e uma **função de view**. A função roda uma vez, quando a janela abre, e devolve o que a janela mostra. `run` retorna quando a última janela fecha, ou um erro se a janela não puder ser exibida.

## Descreva a interface

```rust
fn contador() -> impl View {
    let count = signal(0);
    column((
        text(move || format!("Cliques: {}", count.get())).font_size(22.0),
        container(text("Somar").color(Color::WHITE))
            .padding(Edges::symmetric(10.0, 20.0))
            .background(Color::from_hex("#3366ff").unwrap())
            .corner_radius(8.0)
            .on_click(move |_| count.update(|count| *count += 1)),
    ))
    .gap(16.0)
    .grow(1.0)
    .center()
}
```

- `signal(0)` cria o estado. Ele é um handle `Copy`, então cada closure abaixo pode capturá-lo.
- `column(( ... ))` empilha os filhos na vertical. `row` os coloca lado a lado, e `container` envolve um ou mais filhos numa caixa.
- `text(move || ...)` é um texto **reativo**: a closure roda de novo sempre que `count` muda, e só esse texto é atualizado.
- `.padding`, `.background`, `.corner_radius` e os outros métodos estilizam o elemento. Qualquer método de aparência aceita um valor ou uma closure.
- `.on_click` roda quando o botão é pressionado e solto sobre ele.
- `.grow(1.0).center()` faz a coluna ocupar a janela e centraliza o conteúdo.

## Use componentes

[Os componentes básicos](components.md) vêm com o visual do Vitral e suporte completo a teclado e leitores de tela:

```rust
button("Somar")
    .emphasis(Emphasis::Primary)
    .on_click(move || count.update(|count| *count += 1))
```

## Reaja ao ponteiro

Propriedades passadas como closures acompanham sinais, então efeitos de hover não precisam de suporte especial:

```rust
let hovered = signal(false);
container(text("Somar"))
    .background(move || if hovered.get() { azul_escuro } else { azul })
    .on_pointer_enter(move |_| hovered.set(true))
    .on_pointer_leave(move |_| hovered.set(false))
```

## Teste sem janela

O `vitral-testing` monta a view numa janela de mentira e a conduz como um usuário:

```rust
let mut ui = TestHarness::new(360.0, 240.0, contador);
ui.click_text("Somar");
assert!(ui.has_text("Cliques: 1"));
```

Ele mede o texto com uma fonte embutida, então os testes dão o mesmo resultado em qualquer máquina. `render_image` também desenha o frame numa GPU para conferir pixels, quando há uma disponível.

## Rode os exemplos

```sh
cargo run -p vitral --example hello
cargo run -p vitral --example counter
cargo run -p vitral --example form
cargo run -p vitral --example notes
cargo run -p vitral --example log_viewer
cargo run -p vitral --example themes
cargo run -p vitral --example gallery
cargo run -p vitral --example preferences
cargo run -p vitral --example order_form
cargo run -p vitral --example dashboard
cargo run -p vitral --example custom_look
cargo run -p vitral --example photo_library --features file-dialogs
```

- `hello` e `counter`: o básico acima, nas cores do tema.
- `form`: um formulário de cadastro com campos, ordem de Tab, Enter para enviar e validação.
- `notes`: uma lista de notas e um editor de várias linhas, com desfazer, área de transferência e atalhos.
- `log_viewer`: 100.000 linhas numa lista virtual com filtro.
- `themes`: as variantes e os modos do tema, trocados em tempo de execução.
- `gallery`: todos os componentes e estados, trocando de estilo e modo.
- `preferences`: as configurações de um player de mídia.
- `order_form`: um formulário de negócios com validação e total.
- `dashboard`: barras de progresso e gráficos desenhados em imagens.
- `custom_look`: um menu de jogo com visual próprio sobre os componentes sem estilo.
- `photo_library`: uma biblioteca de fotos na variante Vidro, com menus, diálogos, toasts, várias janelas e o diálogo de arquivo.

## Próximos passos

- [Visão geral da arquitetura](../architecture/overview.md): as crates e o que acontece num frame.
- [Reatividade](../architecture/reactivity.md): sinais, efeitos, memos e escopos em detalhe.
- [Renderização](../architecture/rendering.md): como caixas, sombras e texto são desenhados.
- [Foco, teclado e atalhos](focus-and-keyboard.md), [edição de texto](text-editing.md), [rolagem e listas](scrolling-and-lists.md) e [temas](theming.md).
- [Componentes avançados](advanced-components.md): grades editáveis, árvores, abas, painéis divididos, inspetor e renderização por CPU.
- [Roadmap](../roadmap/roadmap.md): os estágios concluídos e o que vem a seguir.
