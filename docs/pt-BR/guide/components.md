# Componentes

O `vitral-widgets` tem os componentes básicos, reexportados pelo `vitral` e pelo seu prelude. Cada um tem suporte completo a teclado e leitores de tela e o visual do próprio Vitral nas variantes Neutra, Equilibrada e Vidro, seguindo o tema da janela. [Os visuais podem ser trocados](custom-looks.md) sem mudar o comportamento.

```rust
use vitral::prelude::*;

let news = signal(false);
let name = signal(String::new());
column((
    text_field(name).accessible_label("Nome"),
    checkbox(news, "Quero receber novidades"),
    button("Salvar").emphasis(Emphasis::Primary).on_click(move || salvar()),
))
```

## O que todos compartilham

- **Valores** são ligados com um `Signal`, ou com `Binding::new(get, set)` para uma parte de um valor maior, como um campo de uma struct de configurações.
- **`on_change`** só roda em mudanças feitas pelo usuário, com ponteiro, teclado ou tecnologia assistiva, nunca nas escritas da própria aplicação. Os callbacks rodam por último, então podem remover o componente.
- **Nomes:** um componente com conteúdo de texto recebe o nome dele. Caso contrário, dê `.accessible_label(...)`, ou `.labelled_by(element_ref)` apontando para um rótulo visível. `.accessible_description(...)` acrescenta mais informação, como o motivo de um campo ser inválido. O framework não tem palavras próprias: os nomes são da aplicação, no idioma do usuário.
- **Ajustes:** `.disabled(prop)`, `.hidden(prop)`, `.focus(handle)`, `.width`, `.height`, `.min_width`, `.max_width`, `.grow`, `.shrink`, `.margin`, `.align_self` e `.map(...)` para mudar o elemento montado.

## Botão

`button(conteudo)` com `.on_click(...)` e `.emphasis(Emphasis::{Normal, Primary, Danger, Subtle})`. Espaço ativa ao soltar, o que pode ser cancelado com Esc ou movendo o foco; Enter ativa na hora.

## Checkbox, switch e radio

```rust
checkbox(accepted, "Eu aceito").mixed(move || alguns_marcados.get())
switch(wifi, "Wi-Fi")
radio_group(column((
    radio(plan, Plan::Free, "Grátis"),
    radio(plan, Plan::Pro, "Pro"),
)))
.accessible_label("Plano")
```

Espaço ou um clique alternam. Enter fica para o que está em volta, como um formulário que envia. Um grupo de radios é uma única parada de Tab; as setas movem e selecionam, pulando os desabilitados. Os radios compartilham o valor ao qual são ligados, então também podem vir de um `for_each`. Use um `Option` como valor quando nada puder estar selecionado.

## Slider

```rust
slider(volume)
    .range(0.0..=100.0)
    .step(5.0)
    .accessible_label("Volume")
    .value_text(|value| format!("{value} %"))
    .on_commit(|value| aplicar(value))
```

Arraste o botão deslizante ou pressione o trilho; o ponteiro é acompanhado mesmo fora da janela. As setas avançam um passo, PageUp e PageDown dão passos maiores (`.page_step`), Home e End vão às pontas. `.orientation(Orientation::Vertical)` cresce para cima. `on_change` roda durante o arraste, `on_commit` quando a mudança termina.

## Barra de progresso

`progress_bar(move || feito.get())` recebe `Option<f64>`: `None` significa quantidade desconhecida, mostrada como um padrão uniforme ao longo da barra toda, que não se move. `.range(...)` define a escala, de 0 a 1 por padrão.

## Campo de texto

```rust
text_field(email)
    .accessible_label("E-mail")
    .placeholder("nome@exemplo.com")
    .max_length(254)
    .invalid(move || problema.get())
    .on_submit(|texto| enviar(texto))
```

`.filter(...)` muda o que o usuário digita ou cola, `.password(prop)` esconde o texto, `.read_only(prop)` impede mudanças, `.multiline()` aceita várias linhas, e `.leading(view)` e `.trailing(view)` põem conteúdo dentro da moldura. Filtros e limites valem para o que o usuário insere, inclusive por métodos de entrada e tecnologia assistiva, nunca para o que a aplicação define. Veja [edição de texto](text-editing.md).

## Campo numérico

```rust
number_field(price)               // Signal<f64>, <i32>, <Option<u8>>, ...
    .range(0.0..=10_000.0)
    .step(0.5)
    .format(NumberFormat::new().decimal_separator(',').precision(2))
    .accessible_label("Preço")
```

O que é digitado vira o valor com Enter ou ao sair do campo, limitado à faixa e arredondado à precisão do formato. Esc, ou um texto que não é número, devolvem o valor anterior. Para cima e para baixo avançam um passo, PageUp e PageDown dão passos maiores, a partir do que está digitado. Vazio só é um valor para tipos `Option`. O `NumberFormat` recebe os separadores do idioma do usuário, ou funções próprias com `.custom(escrever, ler)`.

## Select

```rust
select(country, move || {
    countries.with(|list| list.iter().map(|c| SelectOption::new(Some(c.code), &c.name)).collect())
})
.placeholder("Escolha um país")
.accessible_label("País")
```

Espaço, Enter, as setas ou um clique abrem a lista por cima da interface, abaixo do select ou acima quando há mais espaço lá. Nela, setas, Home, End e a digitação movem; Enter, Espaço ou um clique escolhem; Esc, Tab ou um clique fora fecham sem escolher. Fechado, digitar já escolhe. `SelectOption::disabled`, `.option_view(...)` e `.on_change(...)` personalizam. A lista ainda não é virtualizada, então listas muito longas demoram a abrir.

## Imagem

```rust
let bitmap = Bitmap::from_rgba8(largura, altura, pixels)?;
image(bitmap).fit(Fit::Cover).corner_radius(8.0).accessible_label("A capa")
```

A aplicação decodifica os arquivos com a biblioteca que escolher e entrega pixels RGBA com alfa direto. `.pixel_density(2.0)` é para imagens feitas para telas com escala. Dê à imagem um nome sobre o que ela mostra, ou marque-a como `.decorative()`. Ler arquivos de imagem e SVG vem no estágio 5.

## Popovers, menus, diálogos e toasts

Veja [o guia deles](menus-and-dialogs.md).

## Testes

O `TestHarness` encontra os componentes como os leitores de tela:

```rust
ui.click_role(Role::Button, "Salvar");
ui.focus_role(Role::Slider, "Volume");
ui.press("End");
assert_eq!(ui.get_by_role(Role::CheckBox, "Novidades").data.toggled, Some(Toggled::On));
ui.assert_accessible();   // todo controle e imagem tem nome
```
