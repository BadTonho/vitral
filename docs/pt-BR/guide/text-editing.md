# Edição de Texto

`text_edit` é um texto editável ligado a um sinal. Ele oferece o comportamento de um campo de texto; molduras e rótulos vêm da aplicação ou dos [campos de texto e número](components.md).

```rust
let name = signal(String::new());
text_edit(name)
    .width(240.0)
    .on_submit(|text| println!("enviado: {text}"))
```

Digitar muda o sinal, e mudar o sinal substitui o texto (levando o cursor ao fim e limpando o histórico de desfazer).

## Opções

- `.multiline()` aceita quebras de linha: Enter insere uma e linhas longas quebram. Sem isso, Enter chama `.on_submit`, e quebras de linha em texto colado viram espaços.
- `.read_only(prop)` deixa o texto ser selecionado e copiado, mas não alterado.
- `.placeholder(texto)` mostra uma dica enquanto o campo está vazio; ela nunca é o valor.
- `.max_length(n)` limita o que o usuário pode inserir, contado em caracteres como são vistos (grafemas), e `.input_filter(f)` muda o que é digitado ou colado antes de entrar. Nenhum dos dois limita o que a aplicação define.
- `.password(prop)` mostra pontos, não deixa copiar nem recortar o texto, trata-o como uma única palavra e pede ao sistema que o trate como senha.
- `.on_change(f)` roda depois de cada mudança feita pelo usuário, quando o sinal já tem o texto novo.
- Os métodos de estilo de texto (`font_size`, `family`, `weight`, `color`, `text_style`) se aplicam ao texto editado.

## O que ele trata

- **Cursor e seleção** nos limites de grafemas, então letras acentuadas, emoji e caracteres combinados se movem como um só.
- **Teclado**: movimento por caractere, palavra, linha, página e documento, com Shift para selecionar; apagar por caractere, por palavra ou até a borda da linha; selecionar tudo; desfazer e refazer; copiar, recortar e colar. As teclas seguem as convenções de cada sistema (por exemplo, Ctrl+Esquerda no Windows e no Linux, Option+Esquerda no macOS) e podem ser religadas, pois são `EditAction`s.
- **Mouse**: um clique posiciona o cursor, arrastar seleciona, um clique duplo seleciona uma palavra, um triplo um parágrafo, e Shift+clique estende a seleção.
- **Desfazer** agrupa a digitação em passos do tamanho de palavras; colar, recortar ou apagar depois de mover o cursor é um passo próprio.
- **Área de transferência** do sistema. Falhas são informadas por `App::on_error`.
- **Métodos de entrada** para idiomas como chinês, japonês e coreano: o texto em composição aparece sublinhado no cursor, a janela de candidatos do sistema fica ao lado do cursor e o resultado é inserido como um único passo de desfazer. Durante uma composição, as teclas pertencem ao método de entrada.
- **Linhas longas** rolam para o lado para manter o cursor visível; o texto de várias linhas faz o elemento crescer, e um contêiner de rolagem ao redor acompanha o cursor.

O cursor pisca no ritmo de `motion.caret_blink` do tema e fica sempre visível quando o sistema pede menos movimento.

## O mecanismo por baixo

O `vitral-text` guarda as partes que não precisam de janela:

- `EditBuffer`: conteúdo, seleção, movimento, remoção, desfazer agrupado por palavras e composição. Pode ser usado sozinho, por exemplo num editor próprio.
- `TextLayout::hit`, `caret_rect`, `selection_rects`, `offset_above`, `offset_below` e `line_range`: a geometria do texto modelado.

## Testes

```rust
let mut ui = TestHarness::new(400.0, 200.0, view);
ui.tab();
ui.type_text("Olá");
ui.press("Mod+A");
ui.press("Mod+C");
assert_eq!(ui.clipboard().contents().as_deref(), Some("Olá"));
ui.ime_preedit("にほ");
ui.ime_commit("日本");
```

`focused_editor` e `focused_text` devolvem o conteúdo e a seleção do editor focado.
