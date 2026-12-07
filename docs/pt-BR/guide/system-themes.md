# Temas do Sistema

O Vitral oferece crates opcionais de tema e visual que seguem a linguagem de design nativa de cada sistema operacional desktop, desenhados inteiramente com os próprios tokens e primitivas do Vitral sobre o mesmo comportamento e acessibilidade dos componentes.

## Temas disponíveis

| Crate | Feature do `vitral` | Visual alvo | Características |
| --- | --- | --- | --- |
| `vitral-theme-fluent` | `theme-fluent` | Windows 11 (Fluent 2) | Superfícies neutras, barra inferior de destaque em campos com foco, camadas flutuantes translúcidas estilo acrílico |
| `vitral-theme-macos` | `theme-macos` | macOS (HIG) | Controles compactos, destaque preenchido com a cor de acento em menus e selects, camadas flutuantes translúcidas |
| `vitral-theme-adwaita` | `theme-adwaita` | GNOME (libadwaita) | Superfícies opacas, botões com preenchimento suave sem borda em repouso, cantos bem arredondados |
| `vitral-theme-breeze` | `theme-breeze` | KDE Plasma (Breeze) | Superfícies opacas, contornos nítidos de 1px que acendem na cor de destaque em hover e foco, linha superior na aba ativa |

Habilite a feature `system-themes` para incluir os quatro crates de uma vez, ou habilite apenas as features `theme-*` que a sua aplicação precisa.

## Usando o visual do sistema atual

`vitral::system_theme_choice()` e `vitral::system_look()` escolhem o visual correspondente ao sistema operacional atual quando a respectiva feature está habilitada (Fluent no Windows, macOS no macOS, Breeze quando `XDG_CURRENT_DESKTOP` inclui `KDE` no Linux e Adwaita nos demais casos no Linux), caindo para o padrão equilibrado do Vitral caso contrário:

```rust
use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .theme(system_theme_choice())
        .window(WindowOptions::new("App"), root)
        .run()
}

fn root() -> impl View {
    provide_look(system_look());
    column((button("Salvar").emphasis(Emphasis::Primary),))
}
```

Todos os temas de sistema compilam e rodam em Windows, Linux e macOS, então as aplicações também podem escolher ou pré-visualizar qualquer visual diretamente (por exemplo via `vitral::theme_fluent::{theme_choice, look}`), como no exemplo `system_themes`:

```sh
cargo run -p vitral --features system-themes --example system_themes
```

## Contraste, preferências e licenciamento

- **Sem ativos proprietários:** nenhum crate de tema do sistema distribui fontes ou pacotes de ícones licenciados (como Segoe UI, SF Pro ou SF Symbols). Eles usam `SystemPreferences.font_family` quando o sistema fornece e desenham os indicadores com as primitivas do Vitral.
- **Reatividade completa:** `theme_choice()` usa `ThemeChoice::follow_with`, então modo escuro, alto contraste, cor de destaque, escala de texto, movimento reduzido e transparência reduzida atualizam em tempo real.
- **Garantias WCAG:** todo tema é verificado quanto ao contraste nos modos Light, Dark, HighContrastLight e HighContrastDark (`>= 4,5:1` em texto, `>= 7:1` no alto contraste, `>= 3:1` em controles e anéis de foco, `>= 2:1` em texto desabilitado), leitura em camadas translúcidas sobre preto e branco e adaptação segura a qualquer cor de destaque do sistema.
