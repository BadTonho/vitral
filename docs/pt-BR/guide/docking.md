# Painéis Encaixáveis

A feature `dock` adiciona a `vitral-dock`, reexportada como `vitral::dock`. Ela organiza painéis em grupos de abas dentro de divisões redimensionáveis, como fazem editores, IDEs, ferramentas de design e telas de operação. As pessoas arrastam abas para reorganizá-las e podem mover um painel para uma janela própria:

```toml
vitral = { version = "0.0.6", features = ["dock"] }
# Com `serde`, os layouts podem ser salvos e restaurados:
vitral = { version = "0.0.6", features = ["dock", "serde"] }
```

## O layout

Um `DockLayout` é um dado simples. Os grupos encaixados ficam numa árvore de divisões, e outros grupos flutuam em janelas. Os painéis são nomeados por ids que a aplicação escolhe, e cada id aparece uma vez.

```rust
use vitral::dock::{DockLayout, Zone};

let mut layout = DockLayout::new();
let files = layout.add("files", None);
let editor = layout.split(files, Zone::Right, ["main.rs", "lib.rs"]).unwrap();
layout.split(editor, Zone::Bottom, ["terminal"]);
layout.resize(files, 0.25); // o grupo de arquivos ocupa um quarto da largura
```

| Operação | Faz |
| --- | --- |
| `add(panel, group)` | Adiciona um painel como a aba mostrada de um grupo, ou do primeiro grupo. |
| `split(group, zone, panels)` | Põe painéis num novo grupo ao lado de um grupo, ocupando metade do espaço dele. |
| `dock(panel, group, zone)` | Move um painel para as abas de um grupo (`Zone::Center`) ou para o lado dele. |
| `move_to(panel, group, index)` | Move um painel para uma posição de aba, também dentro do próprio grupo. |
| `float(panel, width, height)` | Move um painel para um grupo flutuante. |
| `dock_floating(group)` | Devolve os painéis de um grupo flutuante como abas do primeiro grupo encaixado. |
| `close(panel)` | Remove um painel. Um grupo vazio sai, e a divisão dele dá o espaço ao outro lado. |
| `activate(panel)`, `set_active(group, index)` | Mostram uma aba. |
| `resize(group, fraction)` | Define a parte que um grupo ocupa na divisão em que está. |
| `find`, `group`, `groups`, `panels`, `floating`, `root` | Leem o layout. |

## A view

`dock(layout, labels, panel)` mostra um layout guardado num sinal. `panel` diz o que cada id mostra, como um `Panel` com título e conteúdo. O conteúdo é construído quando a aba é mostrada, e de novo depois que o painel se move.

```rust
use vitral::dock::{DockLabels, Panel, dock};

let layout = signal(start);
dock(layout, DockLabels {
    panels: "Painéis".into(),
    close: "Fechar".into(),
    resize: "Redimensionar".into(),
    float: "Abrir numa nova janela".into(),
    dock: "Devolver".into(),
}, |id| match id {
    "files" => Panel::new("Arquivos", file_list),
    file => {
        let file = file.to_owned();
        Panel::new(file.clone(), move || editor(&file)).closable(true)
    }
})
```

O sinal do layout muda conforme as pessoas movem os painéis, então a aplicação pode acompanhá-lo, por exemplo para salvá-lo quando a janela fecha. Mudanças nos divisores ou na aba mostrada não reconstroem nenhum painel; só mover painéis faz isso.

## Interação

- **Arrastar uma aba** sobre um grupo mostra para onde ela iria. Sobre o quarto externo de um lado, um novo grupo se separa naquele lado; sobre o meio, o painel entra nas abas do grupo. Soltar sobre uma aba põe o painel antes dela, o que também reordena as abas dentro de um grupo.
- **Arrastar uma aba para fora da janela** move o painel para uma janela flutuante. Isso funciona onde o sistema continua mandando eventos do ponteiro enquanto um botão está pressionado fora da janela: no Windows, no macOS e no X11.
- **O menu de contexto de cada aba** (clique direito, a tecla Menu ou Shift+F10) tem "flutuar" nos grupos encaixados e "encaixar" nos flutuantes, com as palavras dos rótulos. É o jeito do teclado de fazer um painel flutuar e de devolvê-lo.
- **Janelas flutuantes** abrem no tamanho que o layout registra, com o título do painel mostrado. Fechar uma devolve os painéis dela à área encaixada. Uma janela flutuante tem um grupo, que só recebe abas.
- **Painéis que podem ser fechados** têm um botão de fechar na aba, e o Delete na aba focada os fecha.
- **F6 e Shift+F6** movem o foco para a aba mostrada do grupo encaixado seguinte ou anterior. Dentro de um grupo, as abas seguem as teclas de sempre: as setas, Home e End.
- **Os divisores** são splitters: arraste-os, ou foque-os e use as setas.

`Dock::floating_windows(false)` mantém os painéis na janela principal: arrastar para fora dela não faz nada, o menu não tem efeito, e grupos flutuantes que já estejam no layout não são mostrados.

## Salvar layouts

Com a feature `serde`, `DockLayout` e as suas partes implementam `Serialize` e `Deserialize`, em qualquer formato que a aplicação escolher:

```rust
let saved = serde_json::to_string(&layout.get())?;
// Depois:
layout.set(serde_json::from_str(&saved)?);
```

Um layout salvo pode citar painéis que a aplicação não tem mais. Remova-os com `close` antes de mostrá-lo.

## Exemplo

```sh
cargo run -p vitral --example source_browser --features code-view,dock
```
