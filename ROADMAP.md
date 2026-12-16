# Roadmap

O que está feito, parcial ou pendente item a item fica em [`PROGRESS.md`](PROGRESS.md). Aqui só a direção.

## Em andamento: visual e "ver o que está acontecendo"
- **Clique ao vivo**: o botão que você aperta acende na GUI e na TUI (o daemon publica os eventos num socket local, só botões do mouse, nunca teclas).
- **Cores**: troca claro/escuro na barra do topo; cores do wallpaper pelo **matugen**; `theme.toml` no estilo do Alacritty (`import`, recarrega ao salvar) para cores, fonte, opacidade e tamanho da sidebar.
- **Sidebar de perfis** mais larga e completa (ativar/desativar, copiar, mover, perfil ativo agora).
- **TUI com o mesmo layout da GUI**, também configurável pelo `theme.toml`.
- **Material 3 de verdade** (Roboto, ícones, componentes M3 com containers tonais, FAB, switch com ✓; Matugen derivado do M3 e com o wallpaper do Plasma), **GTK** com escolha Adwaita / instalado e **Qt/KDE** com Qt instalado / KDE aplicado, e a **TUI no visual do btop++**. Feito; detalhes e limites em `PROGRESS.md`.
- **Transparência** (feita) e **blur** (documentado em `docs/look.md`; o app só pede transparência e o compositor borra; ainda não testado). Detalhes e o que está testado: `PROGRESS.md`.

- **Telas do XMBC**: abas **Scrolling** e **Options**, menu **⋮** na sidebar (copiar, excluir, ordem, salvar/carregar perfil em arquivo), nome da camada e painel de informações do perfil. Feito na GUI; TUI ainda não. Detalhes e o que não foi medido: `PROGRESS.md`.

- **UI cleanup**: one font size, full-screen settings with back arrow, interface scale, open-theme.toml button, English README. Done; see `PROGRESS.md`.

- **Do manual do XMBC** (detalhes em `PROGRESS.md`): até 10 camadas, `a||b` e regex no casamento de perfil, hotkeys globais, travar/inverter eixo, curva de velocidade do Windows, filtro de bounce.

## Depois
- Macros do XMBC (`{CTRL}`, `{WAIT}`, `{HOLD}`…) e atrasos acumulados.
- Editar Chording e Button Held (linha do tempo dos passos) na GUI e na TUI.
- Ações que faltam: arrastar para mover/redimensionar janela, travar eixo, Change Movement to Scroll, camadas extras.
- Opções por perfil que faltam: vários processos, regex; TUI com as abas Scrolling/Options; itens de janela/cursor desabilitados na aba Options (precisam de suporte por compositor).
