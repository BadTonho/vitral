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
```

## Próximos passos

- [Visão geral da arquitetura](../architecture/overview.md): as crates e o que acontece num frame.
- [Reatividade](../architecture/reactivity.md): sinais, efeitos, memos e escopos em detalhe.
- [Renderização](../architecture/rendering.md): como caixas, sombras e texto são desenhados.
- [Roadmap](../roadmap/roadmap.md): o que vem a seguir, como teclado e componentes prontos.
