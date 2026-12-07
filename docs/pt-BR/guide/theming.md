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
- `ThemeChoice::follow_with(id, builder)` resolve um tema próprio ou [tema do sistema](system-themes.md) reativamente a partir de `SystemPreferences`.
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

Texto sem cor usa a cor de texto do tema. A cor e o estilo de texto de um contêiner (`.color`, `.text_style`, `.font_size`, ...) passam para o texto dentro dele que não define o próprio. Uma janela sem cor de fundo usa a cor de superfície do tema. Propriedades de layout e de estilo de texto também aceitam closures, então espaçamento e tipografia acompanham o tema:

```rust
column(content)
    .gap(move || theme.get().spacing.step(3))
    .text_style(move || theme.get().typography.body.clone())
```

`use_system_preferences()` dá as próprias preferências do sistema.

## Tokens

| Grupo | Conteúdo |
| --- | --- |
| `colors` | Cores por função: superfície, superfície elevada, texto, texto secundário, destaque, texto sobre destaque, borda, borda de controle, anel de foco, perigo, texto sobre perigo, aviso, sucesso, seleção, barra de rolagem, e texto, superfície e borda desabilitados; além de `data`, oito cores para dados que precisam ser distinguidos, como as séries de um gráfico ou os tokens de código, cada uma com contraste de pelo menos 4,5:1 sobre a superfície. |
| `shape` | Raios dos cantos (pequeno, médio, grande), larguras de borda, largura e distância do anel de foco, largura da barra de rolagem. |
| `spacing` | Oito passos de espaçamento, do mais justo ao mais folgado. |
| `typography` | Um `TextStyle` por função de texto: destaque, título, cabeçalho, corpo, rótulo, legenda e código. |
| `elevation` | Uma sombra por nível, de 0 (plano) a 4. |
| `materials` | Opaco ou translúcido com desfoque, por camada: base, elevada, flutuante e sobreposição. Desenhe um com `Element::material`; `Material::fallback` dá a cor opaca dele. |
| `motion` | Durações (rápida, normal, lenta, piscar do cursor) e curvas de aceleração (padrão, entrada, saída), todas zero quando o sistema pede menos movimento. |

`StateStyle<T>` guarda um valor por estado de interação para os estilos dos componentes.

## O tema do próprio Vitral

`Theme::vitral(variante, modo)` o monta diretamente, e `Theme::from_preferences(variante, &preferencias)` segue as preferências dadas. Famílias externas de tema podem aplicar `preferencias` a qualquer `Theme` base com `Theme::with_preferences(&preferencias)`; veja [temas do sistema](system-themes.md).

- **Variantes:** `Neutral` (opaco em tudo), `Balanced` (translúcido só nas camadas flutuantes e sobreposições) e `Glass` (camadas translúcidas em toda parte, com texto secundário mais forte). O desfoque mostra o que a própria janela desenha atrás de uma superfície; o fundo da janela continua opaco. O alto contraste, e a opção do sistema que reduz a transparência, deixam todos os materiais opacos.
- O texto e o texto secundário atingem pelo menos 4,5:1 sobre qualquer material translúcido, com qualquer coisa atrás.
- **Modos:** `Light`, `Dark`, `HighContrastLight` e `HighContrastDark`. O alto contraste é sempre opaco e mantém o seu próprio destaque.
- As cores de texto atingem um contraste de pelo menos 4,5:1 em todas as superfícies (7:1 no alto contraste); o anel de foco, o destaque e o contorno dos controles (`control_border`), pelo menos 3:1. O texto desabilitado, que a WCAG dispensa, mantém pelo menos 2:1. Uma cor de destaque do sistema é ajustada quando preciso para manter esses contrastes, e o texto sobre ela é preto ou branco, o que for mais legível. As seleções ficam claras o bastante para o texto sobre elas.

`contrast_ratio`, `with_contrast`, `readable_on` e `contrast_problems` permitem que as aplicações verifiquem as suas próprias paletas da mesma forma.

## Componentes

Os componentes do Vitral seguem o tema pelas structs de estilo, como `ButtonStyle::from_theme`; veja [visuais próprios](custom-looks.md). Camadas flutuantes, como menus e a lista de um select, usam o material flutuante do tema, e os diálogos usam o material de sobreposição.

```rust
container(toolbar).material(move || theme.get().materials.get(Layer::Raised))
```

## Preferências do sistema

Veja [preferências do sistema](../architecture/system-preferences.md) para saber de onde vem cada uma no Windows, no Linux e no macOS.
