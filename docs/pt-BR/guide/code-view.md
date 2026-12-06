# Visualizador de Código

A feature `code-view` adiciona a `vitral-code-view`, reexportada como `vitral::code_view`. Ela oferece uma visualização somente leitura de código, logs ou qualquer outro texto monoespaçado:

```toml
vitral = { version = "0.0.6", features = ["code-view"] }
# Ou, para realçar muitas linguagens com gramáticas completas:
vitral = { version = "0.0.6", features = ["syntect"] }
```

```rust
use vitral::code_view::{CodeViewHandle, KeywordHighlighter, code_view};

let handle = CodeViewHandle::new();
code_view(source)
    .highlighter(KeywordHighlighter::new(["fn", "let", "pub"]).line_comment("//"))
    .tab_width(4)
    .handle(handle)
    .accessible_label("main.rs")
```

O texto pode ser um `&str`, uma `String`, um `Rc<str>`, um `Signal<String>` ou uma closure que devolve uma `String`. Com um sinal ou uma closure, a visualização acompanha as mudanças, e a seleção continua dentro do novo texto.

## Textos longos

Só as linhas visíveis são construídas, então um log de um milhão de linhas abre tão rápido quanto um arquivo curto. Os números de linha ficam numa margem. Linhas longas rolam para o lado: ainda não há quebra de linha. Cada caractere ocupa uma célula, tão larga quanto o `0` da fonte, e as tabulações preenchem até a próxima parada. Caracteres que as fontes desenham mais largos, como muitos do Leste Asiático, não são medidos, então o texto depois deles naquela linha se desloca.

## Selecionar e copiar

| Entrada | Faz |
| --- | --- |
| Clique, arraste | Posiciona o cursor, seleciona |
| Clique duplo / triplo | Seleciona uma palavra / uma linha, com a quebra de linha |
| Setas, Home, End, Page Up, Page Down | Movem o cursor; para cima e para baixo mantêm a coluna |
| Mod+Home / Mod+End | Vão para o início / fim do texto |
| Shift com qualquer movimento | Estende a seleção |
| Mod+A | Seleciona tudo |
| Mod+C | Copia, com as quebras de linha originais |
| Escape | Limpa a seleção |

`Mod` é Ctrl no Windows e no Linux, e Command no macOS. Um Shift+clique ainda não estende a seleção, porque os eventos do ponteiro não trazem as teclas modificadoras. Quando a cópia falha, `on_error` recebe o motivo.

`CodeViewHandle` permite à aplicação ler e definir a seleção (`selection`, `select`, `selected_text`) e rolar (`scroll_to_line`, `scroll`).

## Realce

Um `Highlighter` transforma o texto inteiro em tokens: intervalos de bytes, cada um com um `TokenKind`, como palavra-chave, string, número, comentário, função ou tipo. O que nenhum token cobre é texto simples. As cores vêm das cores `data` do tema, que mantêm o contraste em todos os modos; `token_colors` as substitui.

- **`KeywordHighlighter`** conhece palavras-chave, tipos, constantes, comentários de linha e de bloco, strings entre aspas e números. Isso basta para arquivos de configuração e linguagens simples.
- **`SyntectHighlighter`** (feature `syntect`) usa as gramáticas do Sublime Text que o `syntect` traz, para Rust, Python, C, Go, JavaScript, HTML, JSON, YAML e muitas outras: `SyntectHighlighter::for_extension("rs")` ou `for_name("Python")`. `languages()` lista todas.
- **O seu próprio:** qualquer `Fn(&str) -> Vec<Token>` é um highlighter, por exemplo um que use um servidor de linguagem.

## Decorações

`decorations` marca trechos do texto, como resultados de busca ou erros, com a cor de aviso do tema, esmaecida, ou com uma cor própria (`Decoration::color`):

```rust
let query = signal(String::new());
code_view(source).decorations(move || {
    find_all(source, &query.get())
        .map(|(start, end)| Decoration::new(start, end))
        .collect()
})
```

As posições são `TextPos { line, column }`, contadas a partir de zero, com as colunas em caracteres.

## Acessibilidade

A visualização é um único `Document` focável, nomeado por `accessible_label`. As tecnologias assistivas encontram as linhas visíveis como texto dentro dele; a seleção ainda não é exposta a elas.

## Exemplo

```sh
cargo run -p vitral --example source_browser --features code-view,dock
```

Um navegador de código-fonte com visualizadores de código em [painéis encaixáveis](docking.md), e um painel de busca que marca cada resultado.
