# Roadmap — checklist

Ordem de execução (mais simples → mais complexa). Detalhes, limites e histórico ficam no [`PROGRESS.md`](PROGRESS.md).

## Fila
- [x] **1. Fecha-pacote** — PROGRESS limpo (só falta o que falta de verdade) + 2 correções com teste: camada volta ao limite ao trocar de perfil/reload; Scroll Lock solta Held/Chord sem disparar clique; TUI cria a pasta da config ao salvar; combos sem borda
- [x] **2. Entrega** — Release GitHub [v0.1.0](https://github.com/skylerzzzzzzzzzzzz/exoinput/releases/tag/v0.1.0) com `exoinput-x86_64.AppImage` (12,3 MB, sha256 conferido); `LICENSE` Apache-2.0 + `NOTICE` (crédito "based on ExoInput"); `packaging/aur/` com PKGBUILD + `.SRCINFO` (tarball da release, sha256 conferido, `makepkg` buildado na VM: pacote 33 arquivos); README com License/AUR/release
- [ ] Publicar no AUR (v0.2.1 pronto: PKGBUILD sha256 `8916e5e0...`, `.SRCINFO`, `makepkg` testado; cadastro da AUR está temporariamente fechado — quando reabrir, criar conta, cadastrar `~/.ssh/id_ed25519_aur.pub` e `git push aur master` de `~/aur-publish/exoinput`)
- [x] **3. TUI completa** — abas Rolagem (`6`)/Opções (`7`), menu ⋮ (`g`), editores de Chord/Held (TUI em tela cheia; GUI em janela `Editar…`), `profile_by` (GUI cartão; TUI `s` → `b`) — limites no PROGRESS
- [x] **4. Robustez** — repeat (tecla/Scroll/Sticky) para com outro botão e soltar o antigo não para o novo; repeat interrompível sem repetição atrasada em cliques rápidos; `debounce_ms` por perfil (GUI/TUI); locks documentados (`eng → repeat → out`) + `e2e_live` 14000/14000 + estresse `e2e_repeat` — limites no PROGRESS
- [ ] **5. Perfis** — `a||b`, regex em título/classe, "só se não tiver janela pai", perfil pela janela sob o cursor no KDE, região da janela
- [ ] **6. Ações grandes do XMBC** — Change Movement to Scroll (8 variações), Sticky Left/Right X/Y, travar eixo, Drag to Move/Size Window, Scroll Window; camadas até 10; modificadoras de camada; hotkeys globais; tags `{LAYER}`, `{RUN}`, `{LOCK}`, `{OD}/{OU}/{OR}`, `{SCROLLLOCKON/OFF}`
- [ ] **7. Testes reais** — mouse físico, cliques manuais no QEMU, sway/X11 de verdade, GTK/Qt de terceiros (Darkly etc.), blur
- [ ] Pendência de medição (XMBC real fechado): Left→C "dispara ambos"; `blockmouseactive`

## Feito (detalhes no PROGRESS)
- [x] Motor, daemon evdev/uinput, hub ao vivo, GUI e TUI na mesma config, aplicar atômico com confirmação
- [x] Temas: Material 3 / Matugen, GTK (Adwaita | instalado — Adwaita refeito do CSS da libadwaita 1.10, claro e escuro), Qt/KDE (instalado | aplicado); TUI estilo btop++; `theme.toml` estilo Alacritty; escala 75–200%
- [x] Telas Rolagem/Opções, menu ⋮, informações do perfil (GUI); Block original; Scroll Lock; rename ExoInput; i18n EN/PT
- [x] Macros na sintaxe do XMBC (`{CTRL}`, `{WAIT}`, `{HOLD}`, `{PRESS}`, `{MWUP}`, `{LMB}`…)
- [x] Medições no XMBC real: curva de velocidade, Invert na roda mapeada, maiúscula sem Shift, opções não herdam do Default

## Fora de escopo / limites conhecidos
- Qt/KDE sem raio legível em arquivo; "Qt instalado" depende de qt6ct/qt5ct configurado
- Blur só documentado; TUI sem escala (fonte é do terminal)
