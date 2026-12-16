# Roadmap

O que está feito, parcial ou pendente item a item fica em [`PROGRESS.md`](PROGRESS.md). Aqui só a direção.

## Feito (resumo; detalhes e limites no PROGRESS)
- Motor, daemon (evdev/uinput), hub ao vivo, GUI e TUI editando a mesma config, aplicação atômica com confirmação do daemon.
- Temas: Material 3 / Matugen (componentes M3 com containers tonais, FAB, switch com ✓), GTK com escolha **Adwaita | GTK instalado**, Qt/KDE com escolha **Qt instalado | KDE aplicado**. Modo Adwaita refeito com os tokens do CSS da própria libadwaita 1.10 (claro e escuro; o switch Dark/Light vale no Adwaita).
- TUI no visual do btop++ (títulos/setas na borda, destaque, keys), `theme.toml` estilo Alacritty (cores, fonte, opacidade, sidebar, borda da TUI), escala 75–200% (a janela encolhe junto).
- Telas Scrolling/Options, menu ⋮ e informações do perfil (GUI). Impede o botão original (Block original mouse input). Scroll Lock (3 modos). Rename para ExoInput. i18n completo (EN/PT).
- Medições do XMBC real: curva de velocidade do Windows, Invert na roda mapeada, maiúscula sem Shift, opções não herdam do Default.
- Macros na sintaxe do XMBC: `{CTRL}`, `{WAIT}`, `{HOLD}`, `{PRESS}`, `{MWUP}`, `{LMB}`, etc.

## Próxima fila (mais simples → mais complexa)
1. **Fecha-pacote** (pequeno): limpar no PROGRESS os itens antigos já feitos e revisar dois pontos pequenos levantados na leitura do código (troca de camada ao trocar para perfil com menos camadas; `set_lock` liberando Held/Chord).
2. **Entrega**: Release no GitHub com o AppImage x86_64 (`packaging/appimage/build.sh`), AUR (`packaging/arch/PKGBUILD`) e README de instalação.
3. **TUI completa**: abas Rolagem/Opções na TUI, menu ⋮, editores de Chord (sub-mapa) e Button Held (passos) na GUI e na TUI, `profile_by` editável (hoje só no TOML).
4. **Robustez**: repeat cancela ao apertar outro botão/chord (#816/#822), sem repetições extras em cliques rápidos (#814), debounce de clique, revisar a ordem dos locks sob carga (#820).
5. **Perfis**: vários processos `a||b`, regex em título/classe, "só se não tiver janela pai", perfil pela janela sob o cursor no KDE (kdotool), região de janela.
6. **Ações grandes do XMBC**: Change Movement to Scroll (8 variações), Sticky Left/Right X/Y, travar eixo, Drag to Move/Size Window, Scroll Window; camadas até 10; teclas modificadoras de camada; hotkeys globais; tags `{LAYER}`, `{RUN}`, `{LOCK}`, `{OD}/{OU}/{OR}`, `{SCROLLLOCKON/OFF}`.
7. **Testes reais**: mouse de hardware, cliques manuais no QEMU, sway e X11 de verdade, teclas chegando em apps fora do Konsole, GTK/Qt de terceiros (Darkly etc.), blur.
- Pendência da medição no XMBC real: Left→C "dispara ambos" e `blockmouseactive` (exige o XMBC fechado e uma sonda nova).

## Fora de escopo / limites conhecidos
- Qt/KDE não tem raio legível em arquivo (fica o do `theme.toml`); "Qt instalado" depende do qt6ct/qt5ct configurado.
- Blur depende do compositor e nunca foi testado; a TUI não tem escala (a fonte é do terminal).
- `tools/blackbox/` e `docs/xmbc-observed-behaviour.md` guardam o que foi medido; nada de código descompilado do XMBC no repo.
