# Gráficos

A feature `charts` adiciona a `vitral-charts`, reexportada como `vitral::charts`. Ela desenha gráficos de linha, área, barras, barras empilhadas e dispersão, além de pizzas e roscas:

```toml
vitral = { version = "0.0.6", features = ["charts"] }
```

## Dados

Um gráfico mostra um `ChartData`, montado com séries. Uma série tem um nome e um valor por categoria (`Series::values`) ou pontos com o próprio x (`Series::points`):

```rust
use vitral::charts::{ChartData, ChartKind, Series, chart};

let sales = ChartData::new()
    .categories(["Jan", "Fev", "Mar"])
    .series(Series::values("Norte", [120.0, 135.0, 150.0]))
    .series(Series::values("Sul", [90.0, 110.0, 95.0]));

chart(ChartKind::Bar, "Vendas por região", sales)
    .description("O Norte cresce todo mês; o Sul tem o pico em fevereiro.")
    .format_value(|value| format!("R$ {value:.0} mil"))
```

Para seguir sinais, passe uma closure que monta os dados em vez dos próprios dados. O gráfico é redesenhado quando um sinal lido por ela muda:

```rust
let region = signal(None::<usize>);
chart(ChartKind::Line, "Receita", move || revenue_for(region.get()))
```

## Tipos e opções

| `ChartKind` | Desenha |
| --- | --- |
| `Line` | Uma linha pelos pontos de cada série. |
| `Area` | Linhas com a área abaixo delas preenchida. |
| `Bar` | Barras lado a lado em cada categoria. |
| `StackedBar` | Barras empilhadas em cada categoria; valores negativos descem. |
| `Scatter` | Um ponto em cada posição. |

- `y_scale(ScaleKind::Log)` usa uma escala logarítmica; `y_range(min, max)` fixa o intervalo; `y_ticks(count)` pede cerca dessa quantidade de marcas. As marcas são números "redondos": 1, 2 ou 5 vezes uma potência de dez.
- `legend(false)` e `grid(false)` escondem a legenda e as linhas de grade.
- `format_value` escreve os números no eixo, na dica e no que os leitores de tela ouvem, então as unidades e o formato de número do usuário vêm da aplicação.
- `Series::color` troca a cor de uma série. Sem ela, as cores vêm das cores `data` do tema: oito cores escolhidas para serem distinguidas e para manter um contraste de pelo menos 4,5:1 sobre a superfície, em todos os modos.

## Pizzas e roscas

```rust
use vitral::charts::{Slice, pie_chart};

pie_chart("Receita por produto", vec![
    Slice::new("Assinaturas", 420.0),
    Slice::new("Hardware", 260.0),
    Slice::new("Serviços", 180.0),
])
.donut(0.6) // o furo, como parte do raio
.format_value(|value| format!("R$ {value:.0} mil"))
```

A legenda lista cada fatia com a sua parte, escrita por `format_share`.

## Interação e acessibilidade

- Passar o mouse mostra uma dica com os valores sob o ponteiro: todas as séries de uma categoria, o ponto mais próximo ou a fatia.
- Um gráfico recebe foco. As setas passam entre categorias, pontos ou fatias, Home e End vão para o primeiro e o último, e Escape esconde a dica. Cada passo mostra a dica, e o texto dela é anunciado de forma educada, como um status.
- Um gráfico é uma `Figure` nomeada pelo rótulo, com a descrição dada pela aplicação, então escreva uma descrição que diga o que o gráfico mostra.

## Exemplo

```sh
cargo run -p vitral --example sales_dashboard --features charts
```

Um painel com a receita por região (barras ou linhas, filtradas por um select), uma rosca dos produtos e uma dispersão logarítmica das visitas.
