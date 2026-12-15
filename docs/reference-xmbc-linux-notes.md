# Notas sobre o XMBC-Linux do Jiiks (referência, só leitura)

Projeto olhado: `Jiiks/XMBC-Linux` (MIT, Rust, "very wip", 3,7 mil linhas, só X11, GUI em iced). Li para entender a arquitetura. **Nenhum código foi copiado**:
estas notas são minhas, escritas depois de ler, e o clone foi apagado. O meu motor (`core`) e o daemon já existiam com outra estrutura.

## O que ele faz
- Mesma base que a minha: pega o mouse físico com `grab` (evdev) e reemite por dispositivos virtuais (uinput).
- Remapeamento 1 para 1 (esq/dir/meio/botão 4/5/tilt/roda/duplo clique/tecla), **uma camada por perfil**, perfil só pela classe da janela. Sem Chording, Held, Sticky, camadas múltiplas, velocidade do cursor.
- Roda remapeada vira clique emitido de uma vez (descer, sincronizar e subir juntos); a roda de alta resolução está na lista de pendências dele.
- Foco da janela por evento no X11 (muda a propriedade da janela ativa na raiz), em vez de perguntar a cada tanto.
- Dois dispositivos virtuais: um **mouse** (botões e movimento) e um **teclado** (todos os códigos de 1 a 255). Teclas simuladas saem pelo teclado.
- Escolhe o mouse físico por propriedades do udev (`ID_INPUT_MOUSE`) e descarta caminhos de som, ACPI e "virtual".
- Roda como root (`sudo`) e só rebaixa o privilégio para abrir o navegador. A minha usa grupo `input` + regra udev.
- Config em RON.

## O que isso mudou para o meu projeto (a checar, não implementado)
1. **Dispositivo único.** O meu dispositivo virtual leva botões, movimento **e** teclas. Os testes leem a saída do uinput, mas nunca conferi se uma tecla simulada chega num app dentro do compositor (Hyprland/KDE). Se algum ignorar teclas de um dispositivo "ponteiro", separar em dois dispositivos resolve.
2. **Escolha do dispositivo.** Eu aceito qualquer dispositivo com `BTN_LEFT` e eixos relativos, menos o meu. Isso pode pegar o mouse virtual de outra ferramenta (KVM, outro remapeador). Vale pular dispositivos virtuais de terceiros.
3. **Foco no X11** por evento em vez de `xdotool` a cada 150 ms (já está marcado como `shortcut` no `watcher.rs`).
4. O que ele **não** tem e eu tenho: tudo do item "mais completo" (chord, held com tempo, sticky, camadas, velocidade, roda de alta resolução, hotplug, vários compositores).
