# Seletores de Data e de Cor

Duas crates opcionais adicionam seletores. As duas seguem o padrão de partes, skin e visual dos outros componentes (veja [Visuais próprios](custom-looks.md)) e recebem o visual próprio do Vitral com a feature padrão `vitral-look`:

```toml
vitral = { version = "0.0.6", features = ["date-picker", "color-picker"] }
```

| Feature | Crate | Reexportada como |
| --- | --- | --- |
| `date-picker` | `vitral-date-picker` | `vitral::date_picker` |
| `color-picker` | `vitral-color-picker` | `vitral::color_picker` |

## Datas

`Date` é um dia do calendário, sem hora nem fuso horário, com aritmética própria: `add_days`, `add_months`, `add_years`, `weekday`, `days_until`, `first_of_month` e outras. Ela é escrita e lida no formato ISO 8601 (`2024-02-09`). `Date::today_utc()` dá a data de hoje em UTC; uma aplicação que conhece o fuso do usuário passa o seu próprio hoje.

### Rótulos

O Vitral não traz textos, então `DateLabels` carrega os nomes dos meses, os nomes curtos dos dias da semana (a partir de segunda) e os nomes dos botões, no idioma da aplicação. Ele também pode mudar como as datas são escritas e lidas no campo, como um dia é falado e o título do mês:

```rust
use vitral::date_picker::{Date, DateLabels};

let labels = DateLabels::new(MESES, ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"])
    .previous_month("Mês anterior")
    .next_month("Próximo mês")
    .open_calendar("Escolher uma data")
    .format(|date| format!("{:02}/{:02}/{}", date.day(), date.month(), date.year()))
    .parse(ler_dia_mes_ano)
    .spoken(|date| format!("{} de {}", date.day(), MESES[usize::from(date.month()) - 1]));
```

### Calendário

`calendar(selected, labels)` mostra um mês como uma grade de seis semanas:

```rust
use vitral::date_picker::{Weekday, calendar};

let day = signal(None::<Date>);
calendar(day, labels)
    .min(Date::new(2024, 1, 1))
    .max(Date::new(2024, 12, 31))
    .disable(|date| date.weekday() == Weekday::Sunday)
    .first_weekday(Weekday::Sunday)
    .today(Date::today_utc())
    .accessible_label("Chegada")
```

O teclado segue o padrão de grade de datas da APG:

| Teclas | Movem |
| --- | --- |
| Setas | Um dia ou uma semana |
| Home / End | Início ou fim da semana |
| Page Up / Page Down | Um mês |
| Shift+Page Up / Shift+Page Down | Um ano |
| Enter / Espaço | Escolhem o dia |

Os movimentos pulam os dias desabilitados e param nos limites. A grade tem semântica de `Grid` e `GridCell`: cada dia é falado por extenso e marcado quando está selecionado, desabilitado ou é hoje.

### Campo de data

`date_field(value, labels)` é um campo de texto para uma data, com um botão que abre o calendário num popover. O texto digitado é lido com o `parse` dos rótulos quando o usuário pressiona Enter ou sai do campo. Um texto que ele não consegue ler, ou uma data fora dos limites, marca o campo como inválido e deixa o valor como estava. Ele aceita as mesmas opções `min`, `max`, `disable`, `first_weekday` e `today` do calendário, além de `placeholder`.

## Cores

`color_picker(value, labels)` edita uma `Color` com:

- uma área de saturação e brilho;
- faixas de matiz e, opcionalmente, de opacidade;
- um campo hexadecimal e campos de vermelho, verde e azul;
- as amostras da aplicação.

`color_button(value, labels)` mostra a cor e o seu código hex, e abre o seletor num popover.

```rust
use vitral::color_picker::{ColorLabels, Swatch, color_button};

let tag = signal(Color::from_hex("#2463d9").unwrap());
color_button(tag, ColorLabels {
    area: "Saturação e brilho".into(),
    hue: "Matiz".into(),
    alpha: "Opacidade".into(),
    hex: "Hex".into(),
    red: "Vermelho".into(),
    green: "Verde".into(),
    blue: "Azul".into(),
    ..ColorLabels::default()
})
.alpha(false)
.swatches(vec![Swatch::new(teal, "Verde-azulado"), Swatch::new(orange, "Laranja")])
.accessible_label("Cor da etiqueta")
```

- **Teclado:** na área, as setas mudam a saturação e o brilho em 1%, ou 10% com Shift, e Page Up e Page Down mudam o brilho em 10%. As faixas são sliders. Cada parte tem um nome vindo dos rótulos, e a área anuncia seus valores por meio de `ColorLabels::area_value`.
- **Matiz:** o seletor mantém a matiz enquanto a cor é cinza ou preta, para que a área não salte quando o arraste passa por elas.
- **Conversões:** `Hsv`, `Hsl`, `to_hex`, `parse_hex`, `to_rgba8` e `same_rgba8` são públicas, para aplicações que mostram cores do seu próprio jeito.

## Exemplo

```sh
cargo run -p vitral --example booking_form --features date-picker,color-picker
```

Um formulário de reserva de quarto: um calendário de disponibilidade com os dias reservados desabilitados, campos de entrada e saída que podem ser digitados ou escolhidos, e um botão de cor para etiquetar a reserva.
