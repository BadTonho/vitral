# Temas

Toda janela tem um tema, feito de tokens, que segue as preferências do sistema a menos que a aplicação o fixe. Componentes e aplicações leem tokens em vez de valores fixos, então trocar a variante ou o modo muda a aparência de tudo sem mudar o comportamento de nada.

## Escolhendo um tema

```rust
App::new()
    .theme(ThemeChoice::FollowSystem(Variant::Glass))
    .window(options, view)
    .run()
```

- `ThemeChoice::FollowSystem(variante)` (o padrão, com `Variant::Balanced`) usa o tema do próprio Vitral nessa variante, seguindo o modo claro ou escuro do sistema, o alto contraste, a cor de destaque, a fonte da interface, o tamanho do texto e o movimento reduzido.
- `ThemeChoice::fixed(tema)` usa exatamente `tema`.

As views podem trocar em tempo de execução, por exemplo numa tela de configurações:

```rust
let choice = use_theme_choice();
container(text("Escuro")).on_click(move |_| {
    choice.set(ThemeChoice::fixed(Theme::vitral(Variant::Balanced, Mode::Dark)))
})
```

## Lendo o tema

`use_theme()` devolve o tema como um `Memo<Theme>` reativo. Leia-o em propriedades com closures e elas acompanham cada mudança:

```rust
let theme = use_theme();
container(text("Cartão"))
    .background(move || theme.get().colors.raised_surface)
    .corner_radius(move || Corners::all(theme.get().shape.radii.large))
    .shadow(move || theme.get().elevation.shadow(2))
```

Texto sem cor usa a cor de texto do tema. Uma janela sem cor de fundo usa a cor de superfície do tema. Propriedades de layout e estilos de texto não são reativos; uma parte que usa a tipografia do tema pode ser envolvida em `dynamic` para acompanhá-la.

`use_system_preferences()` dá as próprias preferências do sistema.

## Tokens

| Grupo | Conteúdo |
| --- | --- |
| `colors` | Cores por função: superfície, superfície elevada, texto, texto secundário, destaque, texto sobre destaque, borda, anel de foco, perigo, aviso, sucesso, seleção e barra de rolagem. |
| `shape` | Raios dos cantos (pequeno, médio, grande), larguras de borda, largura e distância do anel de foco, largura da barra de rolagem. |
| `spacing` | Oito passos de espaçamento, do mais justo ao mais folgado. |
| `typography` | Um `TextStyle` por função de texto: destaque, título, cabeçalho, corpo, rótulo, legenda e código. |
| `elevation` | Uma sombra por nível, de 0 (plano) a 4. |
| `materials` | Opaco ou translúcido com desfoque, por camada: base, elevada, flutuante e sobreposição. `Material::fallback` dá uma cor opaca para onde a translucidez ainda não é desenhada. |
| `motion` | Durações (rápida, normal, lenta, piscar do cursor) e curvas de aceleração (padrão, entrada, saída), todas zero quando o sistema pede menos movimento. |

`StateStyle<T>` guarda um valor por estado de interação para os estilos dos componentes.

## O tema do próprio Vitral

`Theme::vitral(variante, modo)` o monta diretamente, e `Theme::from_preferences(variante, &preferencias)` segue as preferências dadas.

- **Variantes:** `Neutral` (opaco em tudo), `Balanced` (translúcido só nas camadas flutuantes e sobreposições) e `Glass` (camadas translúcidas em toda parte). A translucidez é desenhada a partir do estágio 4; até lá, os materiais usam cores opacas.
- **Modos:** `Light`, `Dark`, `HighContrastLight` e `HighContrastDark`. O alto contraste é sempre opaco e mantém o seu próprio destaque.
- As cores de texto atingem um contraste de pelo menos 4,5:1 em todas as superfícies (7:1 no alto contraste), e o anel de foco pelo menos 3:1. Uma cor de destaque do sistema é ajustada quando preciso para manter esses contrastes, e o texto sobre ela é preto ou branco, o que for mais legível. As seleções ficam claras o bastante para o texto sobre elas.

`contrast_ratio`, `with_contrast`, `readable_on` e `contrast_problems` permitem que as aplicações verifiquem as suas próprias paletas da mesma forma.

## Preferências do sistema

Veja [preferências do sistema](../architecture/system-preferences.md) para saber de onde vem cada uma no Windows, no Linux e no macOS.
