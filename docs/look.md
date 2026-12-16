# Visual: `theme.toml`, matugen, transparência e blur

O visual do exoinput (GUI e TUI) é configurado num arquivo escrito por você, no estilo do `alacritty.toml`:
`~/.config/exoinput/theme.toml` (ou `$XDG_CONFIG_HOME/exoinput/theme.toml`). O app **nunca** sobrescreve esse arquivo.
O que o app grava sozinho (tema, claro/escuro, idioma) fica em `ui.toml`.
O arquivo recarrega sozinho quando você salva; se você errar uma chave, aparece um ⚠ na barra do topo e o visual anterior continua.

## Exemplo completo

```toml
import = ["~/.config/exoinput/colors.toml"]   # até 5 níveis; o arquivo principal vence os importados

[colors]                 # vale nos dois modos; papéis Material 3
highlight = "#ffb86c"    # cor do botão apertado (padrão: o terciário do tema)

[colors.dark]            # só no modo escuro
surface = "#1b1b24"

[colors.light]           # só no modo claro
surface = "#fbf8ff"

[matugen]                # só usado quando o tema do app é "Matugen"
wallpaper = "auto"       # "auto" (GNOME, swww, KDE) ou um caminho de imagem
scheme = "scheme-tonal-spot"
prefer = "saturation"    # o matugen exige uma preferência quando não há terminal
contrast = 0.0

[font]
family = "Inter"         # nome do fontconfig; vazio = a sans-serif do sistema
size = 15.0

[window]
opacity = 0.85           # 0.2 a 1.0; menos que 1 deixa a janela translúcida
sidebar_width = 280      # px (a GUI); também dá para arrastar a borda
radius = 12

[tui]
sidebar_width = 30       # colunas
border = "rounded"       # plain | rounded | double | thick
```

Papéis de cor: `primary on_primary surface on_surface surface_container outline error on_surface_variant highlight`.
Cor tem de ser `#RRGGBB`. Chave desconhecida ou cor inválida vira aviso, não quebra o app.

## Cores do wallpaper (matugen)

Em ⚙ Configurações, escolha o tema **Matugen**. O app roda `matugen image <wallpaper> --prefer saturation --json hex`
em segundo plano e usa as duas paletas (escura e clara) da mesma chamada, então o switch claro/escuro continua funcionando.
Requer o `matugen` instalado. O wallpaper é achado no GNOME (`gsettings`), no swww e no KDE; fora disso, defina `[matugen] wallpaper`.

Se você já roda o matugen a cada troca de wallpaper, use o template pronto em `packaging/matugen/`
(`exoinput-colors.toml` + o trecho de `config.toml`): ele gera `~/.config/exoinput/colors.toml`, que o `theme.toml` importa.

## Transparência e blur

- **Transparência**: `opacity < 1` deixa os painéis da GUI translúcidos. Na **TUI** o fundo deixa de ser pintado, então vale a transparência do **seu terminal**.
- **Blur**: o app só pede janela transparente (o eframe não expõe o blur). Quem borra é o compositor. A janela tem `app_id = "exoinput"`.
  - **Hyprland**: `windowrule = blur on, match:class ^exoinput$` (sintaxe nova) ou `windowrulev2 = blur, class:^(exoinput)$` (antiga); e `decoration.blur.enabled = true`.
  - **KDE**: Configurações do Sistema → Regras de janela → classe `exoinput` → *Desfoque do fundo*.
  - **TUI**: o blur é do terminal (kitty `background_blur`, Alacritty `window.blur`, ou a regra do compositor).
  - Estas regras **não foram testadas por nós**: veja o `PROGRESS.md`.

## Temas do sistema (GTK e Qt) e Material 3

Em ⚙ Configurações há cinco temas: **Default**, **Material 3**, **Matugen**, **GTK** e **Qt / KDE**.

- **Material 3 e Matugen** usam os assets do M3 na GUI: fonte **Roboto**, ícones **Material Icons** (arredondados) e componentes do M3 (switch, botão pill, chips, FAB). Os outros temas ficam com os widgets normais. Roboto e os ícones são Apache 2.0 (`gui/assets/NOTICE.md`). A TUI não tem assets (é terminal); ela usa só as cores.
- **GTK** lê o `gsettings` (`color-scheme`, `font-name`, `accent-color`) e os `@define-color` do `gtk.css` do tema e do usuário (`~/.config/gtk-3.0|4.0/gtk.css`). O que faltar vem do padrão do libadwaita.
- **Qt / KDE** lê `~/.config/kdeglobals` (`[Colors:Window]`, `[Colors:Selection]`, `[Colors:View]`, `[General] font`). Sem KDE, lê a paleta personalizada do **qt6ct/qt5ct** (precisa de `custom_palette=true`).
- Nos dois, **claro/escuro, cores e fonte vêm do sistema** (o switch fica desabilitado e mostra o modo dele). Relê a cada 3 s, então acompanha a troca de tema do sistema. Uma família em `[font]` do `theme.toml` ainda vence a do sistema, e `[colors]` do `theme.toml` ainda sobrescreve papéis.
- Limites: `@define-color` com `shade()`/`mix()` é ignorado (usa o padrão do Adwaita naquele papel); outros apps Qt sem KDE nem qt6ct (ex.: só `QT_QPA_PLATFORMTHEME` com Kvantum) não são lidos.

## A TUI é um subtema
GUI e TUI compartilham o mesmo tema (`ui.toml`): escolher Material 3, Matugen, GTK ou Qt muda as cores das duas, e nos temas GTK/Qt o claro/escuro também vem do sistema. A diferença é só o que um terminal não tem: **a fonte é sempre a do seu terminal** (Roboto, ícones e componentes do M3 são só da GUI), e a transparência/blur é do terminal. Na TUI, `t` troca o tema (em Configurações, `s`) e `m` o claro/escuro.
