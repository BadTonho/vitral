# Rolagem, Conteúdo Dinâmico e Listas

## Contêineres de rolagem

```rust
let scroll = ScrollHandle::new();
column(rows)
    .height(300.0)
    .scroll_with(scroll, ScrollAxes::Vertical)
```

`.scroll(eixos)` deixa rolar o conteúdo maior que o elemento; `.scroll_with(handle, eixos)` faz o mesmo com um handle para ler e mudar a posição. Um contêiner de rolagem:

- recebe o tamanho do pai ou das suas propriedades de tamanho, não do conteúdo;
- mantém os filhos no tamanho deles, em vez de encolhê-los para caber;
- recorta o conteúdo e desenha barras de rolagem sobrepostas nas cores do tema, que podem ser arrastadas e cujo trilho avança uma página ao ser clicado;
- rola com a roda do mouse e o touchpad (Shift deixa a roda vertical rolar para o lado), e com as teclas de rolagem enquanto o foco está dentro dele, ou o ponteiro está sobre ele quando nada tem foco: setas, Page Up/Down, Espaço, Home e End.

Com contêineres de rolagem aninhados, o mais interno que ainda pode se mover na direção da roda a recebe.

O `ScrollHandle` dá `offset()` e `metrics()` reativos (o tamanho visível e quanto o conteúdo pode rolar), e move o conteúdo com `scroll_to`, `scroll_by` e `scroll_into_view`. Uma posição definida antes de o conteúdo existir é guardada até o primeiro layout e então limitada ao conteúdo. Focar um elemento pelo teclado o rola para a vista.

### Tamanhos em layouts aninhados

Um filho flex normalmente não encolhe abaixo do seu conteúdo. O elemento mais externo da janela é a exceção: o Vitral dá a ele tamanho mínimo zero, então uma view nunca cresce além da janela. Dentro dele, quando uma coluna tem um cabeçalho e uma lista que rola, dê a essa coluna `.min_height(0.0)` se ela não deve crescer com o conteúdo da lista, ou dê um tamanho à lista.

## Conteúdo que muda

```rust
dynamic(move || if signed_in.get() { text("Bem-vindo de volta") } else { text("Entrar") })
```

`dynamic` monta de novo o seu conteúdo quando os sinais que a closure lê mudam. O estado criado dentro dele recomeça a cada vez.

## Listas com chave

```rust
for_each(
    move || people.get(),
    |person| person.id,
    |person| text(person.name),
)
```

`for_each` mostra uma linha por item e associa as linhas pela chave: linhas cuja chave continua são mantidas, com o seu estado, e movidas; chaves novas ganham linhas novas; linhas cuja chave sumiu são removidas com tudo o que criaram. Chaves repetidas mostram o primeiro item. O conteúdo de uma linha é montado uma vez a partir do seu item, então valores que mudam enquanto a chave continua devem ser sinais lidos pela linha.

## Listas virtuais

```rust
virtual_list(
    move || lines.with(Vec::len),
    ItemHeight::Fixed(20.0),
    move |index| text(lines.with(|lines| lines[index].clone())),
)
.into_element()
.grow(1.0)
```

`virtual_list` monta só as linhas visíveis mais uma margem (`overscan`, 200 pixels por padrão), então continua rápida com milhões de linhas. As linhas são montadas a partir do índice quando entram em vista e removidas quando saem; as que continuam em vista são mantidas, então conteúdo que pode mudar deve ler sinais. O tamanho da lista pode ler sinais.

- `ItemHeight::Fixed(altura)` para linhas de uma só altura, sem custo por linha; `ItemHeight::variable(|indice| ...)` para alturas conhecidas pelo índice, que podem ler sinais.
- `.handle(scroll)` liga um `ScrollHandle`; `VirtualList::scroll_to_index` rola uma linha para a vista.
- As alturas das linhas precisam ser conhecidas sem montar as linhas. Linhas com altura definida pelo conteúdo ainda não são aceitas.
- As posições são pixels lógicos em `f32`, exatos até cerca de 16 milhões de pixels; além disso, linhas cuja altura não é um número par de pixels podem ficar até um pixel fora do lugar.

## Testes

`TestHarness::scroll(ponto, delta)` gira a roda, `drag(de, para)` arrasta o polegar de uma barra de rolagem e `ViewTree::element_count` verifica se as listas montam só o que mostram.
