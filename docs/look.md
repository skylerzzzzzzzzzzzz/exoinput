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

- **Material 3 e Matugen** usam os assets do M3 na GUI: fonte **Roboto**, ícones **Material Icons** (arredondados) e componentes do M3 (switch com ✓, botão tonal, chip/aba selecionada em secondary-container, FAB em primary-container). Os papéis M3 agora incluem `primary_container`, `on_primary_container`, `secondary_container`, `on_secondary_container` e `outline_variant` (tons 30/90, 10/90 e 30/80). Os outros temas ficam com os widgets normais. Roboto e os ícones são Apache 2.0 (`gui/assets/NOTICE.md`). A TUI não tem assets (é terminal); ela usa só as cores.
- **GTK** tem uma escolha de dois em Configurações (chips): **Adwaita** (paleta padrão do GNOME, fonte **Adwaita Sans** 11pt; não lê o tema instalado; visual do libadwaita 1.10 copiado do css da própria toolkit (`gresource extract /usr/lib/libadwaita-1.so.0 /org/gnome/Adwaita/styles/gtk.css`): janela #fafafb/#222226, headerbar #ffffff/#2e2e32, sidebar #ebebed/#2e2e32, seleção em pílula cinza, botões com fundo tonal a 10% e rótulo em negrito, cantos 9 (botão) e 15 (janela/popover), campo de texto preenchido em cinza; **claro/escuro pelo switch do app** (o Adwaita escuro é suportado; o GTK instalado e o Qt continuam seguindo o sistema) — o negrito vem de `fc-match "<fonte>:bold"`; se a fonte do sistema for só variável (Adwaita Sans no Arch), gere uma instância estática com fontTools ou os títulos ficam em peso normal) ou **GTK instalado** (o de sempre: `gsettings` `color-scheme`/`font-name`/`accent-color` + `@define-color` do `gtk.css` do tema e do usuário; canto = `border-radius` do `button` no gtk.css). Gravado como `gtk_source = "adwaita"` no `ui.toml` (o padrão `installed` não é gravado).
- **Qt / KDE** tem a mesma escolha: **KDE aplicado** (lê `~/.config/kdeglobals`: `[Colors:Window]`, `[Colors:Selection]`, `[Colors:View]`, `[General] font`) ou **Qt instalado** (só a paleta personalizada do **qt6ct/qt5ct**, precisa de `custom_palette=true`; sem ela, avisa). Gravado como `qt_source`.
- Nos dois, **claro/escuro, cores, fonte e canto vêm do sistema** (o switch de claro/escuro fica desabilitado e mostra o modo dele). Relê a cada 3 s, e na hora quando você troca a fonte do tema. Uma família em `[font]` do `theme.toml` ainda vence a do sistema, e `[colors]` do `theme.toml` ainda sobrescreve papéis.
- Limites: `@define-color` com `shade()`/`mix()` é ignorado (usa o padrão do Adwaita naquele papel); o Qt/KDE não tem raio legível em arquivo (fica o do `theme.toml`); outros apps Qt sem KDE nem qt6ct (ex.: só `QT_QPA_PLATFORMTHEME` com Kvantum) não são lidos. No Matugen, no Plasma o wallpaper é o `Image=` do appletsrc; sem ele, usa `[Wallpaper] Image=` do look-and-feel (`org.kde.breeze.desktop` se o kdeglobals não disser qual) e pega a maior imagem do pacote em `/usr/share/wallpapers/`.

## A TUI é um subtema
GUI e TUI compartilham o mesmo tema (`ui.toml`): escolher Material 3, Matugen, GTK ou Qt muda as cores das duas, e nos temas GTK/Qt o claro/escuro também vem do sistema. A diferença é só o que um terminal não tem: **a fonte é sempre a do seu terminal** (Roboto, ícones e componentes do M3 são só da GUI), e a transparência/blur é do terminal. Na TUI, `t` troca o tema (em Configurações, `s`), `m` o claro/escuro e `u` o subtema. O visual da TUI segue o btop++: título e colchetes `┐Título┌` na cor primária em negrito dentro da borda (`[tui] border` = rounded/plain/double/thick), cabeçalho da tabela em destaque, linha selecionada com fundo primário, teclas do rodapé em destaque e o aviso de pausa na cor de erro.

## Qt/KDE: o visual segue o application style do KDE

No `Qt / KDE -> Applied KDE` o app lê o `[KDE] widgetStyle` do `kdeglobals` e aplica um preset de geometria/bordas medido
em apps Qt reais na VM (KCM do KDE com cada estilo, janela `34,34,34`):

| widgetStyle | raio | fundo do botão (repouso/hover/apertado) | borda | seleção (abas/chips) | botão "Aplicar" |
|---|---|---|---|---|---|
| **Darkly** | `darklyrc [Common] CornerRadius` (padrão 9; 1–16) | 7% / 11% / 17% | nenhuma | pílula cinza | normal |
| **Breeze** | 5 | 7% / 11% / 17% | nenhuma | destaque | tingido de azul (botão default do Breeze) |
| **Fusion** | 3 | 13% / 21% / 9% | 1px, 15% do fg | destaque | contorno azul |
| **Windows (MS 9x)** | 0 (quadrado) | 7% / 11% / 4% | 1px/bevel, 15% | destaque | normal (quadrado) |
| outro / ausente | 9 (cap) | 9% / 12,6% / 16,2% | outline do esquema | destaque | normal |

- Entrada de texto: preenchida em ~7% no Darkly/Breeze; lisa com borda no Fusion/Windows (como o QLineEdit de cada estilo).
- Limites (`shortcut`): é uma releitura em egui, não o QStyle. O gradiente do botão do Fusion e o bevel duplo do Windows 9x viram 1px de borda; combos seguem sem contorno (pedido anterior: "No Change" sem borda) mesmo no Fusion/Windows; `Installed Qt` (qt6ct/qt5ct) não tem `widgetStyle` e fica no preset neutro.
- Teste: `qt_application_styles_drive_widget_geometry` (GUI) e `qt_widget_style_comes_from_kdeglobals` (core); visto na VM trocando o estilo com o app aberto (as cores/raio/borda mudam em até 3 s).
