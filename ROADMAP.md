# Roadmap — checklist

Estado atual: **v0.2.1** publicada (2026-12-16). Detalhes, limites e histórico completo ficam no [`PROGRESS.md`](PROGRESS.md).
Ordem sugerida: mais simples → mais complexa; cada versão só sai depois de testes + release.

## Próximas versões

### v0.3.0 — Perfis avançados (item 5)
- [ ] **Matcher `a||b`**: combinar condições com OU (hoje é só E) em processo/título/classe
- [ ] **Regex em título/classe**: match por expressão regular (ex.: `/.../`), com validação e erro visível na GUI/TUI
- [ ] **"Só se não tiver janela pai"**: opção do matcher pra casar só janelas de topo (diálogos filhos não pegam o perfil)
- [ ] **Perfil pela janela sob o cursor no KDE Wayland**: hoje `profile_by = "cursor"` funciona em Hyprland/X11 e cai no foco em KDE/GNOME; falta o caminho via KWin (script/efeito) com fallback
- [ ] **Região da janela**: matcher por retângulo/posição (multi-monitor/janela fixa)
- [ ] UI (GUI + TUI) para todas as opções novas + testes core/GUI/TUI + e2e de perfis

### v0.4.0 — Ações grandes do XMBC (item 6)
- [ ] **Change Movement to Scroll** (as 8 variações) + **Sticky Left/Right X/Y** + **travar eixo**
- [ ] **Drag to Move/Size Window** e **Scroll Window**
- [ ] **Camadas até 10** + modificadoras de camada
- [ ] **Hotkeys globais** + tags `{LAYER}`, `{RUN}`, `{LOCK}`, `{OD}/{OU}/{OR}`, `{SCROLLLOCKON/OFF}`
- [ ] UI (GUI + TUI) + testes core/GUI/TUI + e2e

### v0.5.0 — Testes reais e estabilização (item 7)
- [ ] Mouse físico, cliques manuais no QEMU, sway/X11 de verdade, GTK/Qt de terceiros (Darkly etc.), blur
- [ ] Medições que faltam no XMBC real (quando der): Left→C "dispara ambos"; `blockmouseactive`
- [ ] Rodar todos os e2e em sequência (script único) + regressão de throughput (`e2e_live` 14000/14000)
- [ ] Revisar limites anotados no PROGRESS (debounce/Sticky Repeat, `profile_by` cursor, TUI sem escala)

### v1.0.0 — Entrega ampla e divulgação
- [ ] **Publicar no AUR** quando o cadastro reabrir (conta + chave SSH `~/.ssh/id_ed25519_aur`; repo staging `~/aur-publish/exoinput` na 0.2.1 pronta)
- [ ] **LinuxToys** (pedido ao psygreg: AppImage v0.2.1, Apache-2.0 + NOTICE, daemon precisa de udev/uinput + serviço de usuário)
- [x] **Post no Reddit** (texto pronto em inglês; usar a release mais recente)
- [ ] Opcional se a AUR seguir fechada: **repo pacman próprio** (GitHub Pages/Cloudflare Pages) ou archlinuxcn/chaotic
- [ ] Opcional: build aarch64 / testar em outra distro (Debian/Fedora)

## Feito (detalhes no PROGRESS)
- [x] **1. Fecha-pacote** — camada volta ao limite ao trocar de perfil/reload; Scroll Lock solta Held/Chord sem disparar clique; TUI cria pasta da config; combos sem borda
- [x] **2. Entrega** — Releases [v0.1.0](https://github.com/skylerzzzzzzzzzzzz/exoinput/releases/tag/v0.1.0) → [v0.2.0](https://github.com/skylerzzzzzzzzzzzz/exoinput/releases/tag/v0.2.0) → [v0.2.1](https://github.com/skylerzzzzzzzzzzzz/exoinput/releases/tag/v0.2.1) com `exoinput-x86_64.AppImage` (12,4 MB, sha256 conferido); `LICENSE` Apache-2.0 + `NOTICE` ("based on ExoInput"); `packaging/aur/` (PKGBUILD + `.SRCINFO`, `makepkg` testado: `exoinput-0.2.1-1-x86_64.pkg.tar.zst`, 34 arquivos); README com License/AUR/release
- [x] **3. TUI completa** — abas Rolagem (`6`)/Opções (`7`), menu ⋮ (`g`), editores de Chord/Held (TUI tela cheia; GUI janela `Editar…`), `profile_by` (GUI cartão; TUI `s` → `b`), rodapé curto até `c` + janelinha de keybinds (`K`/`k`, uma tecla por linha, `Space` em EN, rolagem `↑↓`)
- [x] **4. Robustez** — repeat (tecla/Scroll/Sticky) para com outro botão (X1/X2 inclusos) e soltar o antigo não para o novo; repeat interrompível sem repetição atrasada em cliques rápidos; `debounce_ms` por perfil (Left/Right/Middle/X1/X2; GUI/TUI); locks `eng → repeat → out` + `bypass` atômico; `e2e_repeat` 8/8, `e2e_live` 14000/14000, `e2e_chord` 11/11 ×3
- [x] Motor, daemon evdev/uinput, hub ao vivo, GUI e TUI na mesma config, aplicar atômico com confirmação
- [x] Temas: Material 3 / Matugen, GTK (Adwaita | instalado — Adwaita refeito do CSS da libadwaita 1.10, claro e escuro), Qt/KDE (instalado | aplicado — presets Darkly/Breeze/Fusion/Windows); TUI estilo btop++; `theme.toml` estilo Alacritty; escala 75–200%
- [x] Telas Rolagem/Opções, menu ⋮, informações do perfil (GUI); Block original (switch geral); Scroll Lock; rename ExoInput; i18n EN/PT
- [x] Macros na sintaxe do XMBC (`{CTRL}`, `{WAIT}`, `{HOLD}`, `{PRESS}`, `{MWUP}`, `{LMB}`…)
- [x] Medições no XMBC real: curva de velocidade, Invert na roda mapeada, maiúscula sem Shift, opções não herdam do Default
- [x] Teste do usuário no QEMU (Arch/KDE Wayland): app funcionando bem

## Bloqueado / fora de escopo
- **AUR**: cadastro temporariamente fechado (anti-spam, sem fila manual); nome `exoinput` livre; pacote pronto pra push quando reabrir
- **Flatpak/Flathub**: avaliado e descartado — `--device=input` não expõe `/dev/uinput`, precisaria de `--device=all` (bandeira vermelha no Flathub) + regra udev no host (Flatpak não instala) + serviço systemd fora do sandbox; caso do Input Remapper no Flathub morreu nisso
- Qt/KDE sem raio legível em arquivo; "Qt instalado" depende de qt6ct/qt5ct configurado
- Blur só documentado; TUI sem escala (fonte é do terminal)
