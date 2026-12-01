# Preferências do Sistema

O `vitral-platform` lê as preferências de aparência do usuário quando a aplicação inicia e as mantém atualizadas num `Signal<SystemPreferences>` compartilhado por todas as janelas. Os temas que seguem o sistema o leem, então uma mudança nas configurações do sistema muda o estilo de todas as janelas sem reiniciar.

| Preferência | Windows | Linux | macOS |
| --- | --- | --- | --- |
| Claro ou escuro | Cor de fundo do `UISettings` | `color-scheme` de `org.freedesktop.appearance` no portal | Aparência efetiva (Aqua ou Dark Aqua) |
| Cor de destaque | Cor de destaque do `UISettings` | `accent-color` do portal | `NSColor.controlAccentColor` |
| Fonte da interface | Fonte das mensagens do sistema (`SystemParametersInfoW`) | `font-name` do GNOME ou `font` do KDE, pelo portal | Família da fonte do sistema |
| Escala do texto | `UISettings.TextScaleFactor` | `text-scaling-factor` do GNOME | Não existe; sempre 1 |
| Alto contraste | `AccessibilitySettings.HighContrast` | `contrast` do portal | Aumentar contraste |
| Reduzir movimento | `UISettings.AnimationsEnabled` | `reduced-motion` do portal, `enable-animations` do GNOME ou `AnimationDurationFactor` do KDE | Reduzir movimento |
| Reduzir transparência | `UISettings.AdvancedEffectsEnabled` | Não existe; sempre desligada | Reduzir transparência |

No Linux, tudo vem da interface de configurações do portal de desktop XDG, oferecida pelo GNOME, pelo KDE e por outros desktops; os valores do próprio `org.freedesktop.appearance` do portal têm prioridade sobre os específicos de cada desktop.

## Mudanças

- **Windows:** eventos de mudança do `UISettings` e do `AccessibilitySettings`.
- **Linux:** o sinal `SettingChanged` do portal, recebido numa thread em segundo plano.
- **macOS:** a mudança de aparência da janela e uma nova leitura sempre que a aplicação volta a ficar ativa, o que cobre mudanças feitas nos Ajustes do Sistema.

Em todos os sistemas as preferências também são lidas de novo quando o sistema informa uma mudança de tema ou uma janela ganha o foco.

## Quando não podem ser lidas

Sem portal de desktop ou barramento de sessão, como em contêineres mínimos, os valores padrão são usados sem aviso. Outras falhas são informadas por `App::on_error` como `Error::Preferences`, e a aplicação continua com os valores padrão.

Os valores são verificados antes do uso: uma escala de texto que não é um número positivo vira 1 e fica limitada entre 0,5 e 4, e nomes de fonte vazios são descartados.

## Código

`crates/platform/src/preferences/` tem um módulo por sistema mais o `parse.rs`, que transforma os valores guardados por cada sistema (valores do portal, descrições de fonte do Pango e do Qt, cores e nomes de fonte do Windows) em `SystemPreferences`. Os leitores são testados em todos os sistemas.
