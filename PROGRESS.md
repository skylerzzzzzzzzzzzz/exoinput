# Progresso

`[x]` = feito e testado · `[~]` = escrito, sem teste real · `[ ]` = falta

## Núcleo (`core`)
- [x] Perfis por processo / título / classe, com fallback para o Default
- [x] Camadas 1–5, próxima/anterior camada
- [x] Ações: desativar, "mesmo que o Default", sem mudança (não interceptar)
- [x] Cliques (esq/dir/meio/X1/X2), duplo clique, Button Held, roda e tilt
- [x] Simulated Keys com os 9 modos de tempo (4/5 valem como 1/2)
- [x] Button Chording (sub-mapa)
- [x] Sticky (click-drag, teclas presas, repeat)
- [x] Slow down cursor (pressionado / sticky) e Cycle speed
- [x] Mídia, operações de janela, Run
- [x] Config TOML + lógica de edição compartilhada (`core::edit`)
- [ ] Sintaxe de macro do XMBC (`{CTRL}{APPS}`, `{DELAY}`)
- [ ] "Disable in Next/Previous layer commands"
- [ ] Opções do final da lista de ações do XMBC (lista cortada no print)
- [ ] Velocidade do ponteiro / rolagem por perfil

## Linux
- [x] Captura evdev + saída uinput (X11 e Wayland)
- [x] Teste ponta a ponta (`linux/tests/e2e.py`, 7/7 na VM Ubuntu e na VM Arch)
- [x] Perfil por janela: GNOME Wayland (extensão, testado), com e sem app em foco
- [x] Perfil por janela: KDE Wayland (`kdotool`) e Hyprland (`hyprctl`), testados na VM Arch (e2e_focus 2/2 cada)
- [~] Perfil por janela: X11 (`xdotool`) e sway (VM Arch não tem)
- [~] Repeat e slow down com eventos reais (só testados no `core`)
- [ ] Ações de janela via IPC do compositor (hoje são atalhos GNOME/KDE)
- [ ] Intervalo do repeat configurável (fixo em 50 ms)

## Arch Linux
- [x] PKGBUILD + udev (`/dev/uinput`) + módulo + serviço systemd de usuário
- [x] `makepkg` e instalação na VM Arch
- [ ] Testar perfil por janela numa sessão gráfica Arch (sway/Hyprland/KDE)
- [ ] Publicar no AUR

## TUI
- [x] Editar perfis, camadas, matcher, ações e timing; salvar
- [x] Seletor de apps em execução
- [x] Tema Material 3 (aproximação HSL, não é o HCT completo) + tela de Configurações
- [~] Visual real num terminal (só testes unitários)
- [ ] Editar o sub-mapa do Chord e o dx/dy do Scroll (hoje só no TOML)
- [ ] Renomear perfil existente

## GUI (egui)
- [x] Compila e abre no Plasma Wayland e no Hyprland (Arch): perfis, camadas 1–5, tabela de botões, Salvar/Carregar, engrenagem de configurações
- [x] Tema Material 3 claro e escuro, com contraste corrigido (teste WCAG ≥ 4.5:1) e conferido em screenshots
- [x] Parâmetros por ação visíveis na tela: texto das teclas + 9 modos, fator/sticky do Slow, camada, mídia, dx/dy, alvo do clique
- [ ] Testar na GUI: seletor de app, Adicionar/Excluir perfil, Salvar/Carregar (só olhei, não cliquei)
- [ ] Popup do dropdown de ações: conferir contraste depois da correção

## Fora de escopo
- macOS: removido a pedido.
