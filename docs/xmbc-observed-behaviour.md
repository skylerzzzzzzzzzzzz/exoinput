# Comportamento observado do XMBC 2.20.5 (caixa-preta)

Medido no Windows 11 com uma sonda minha (`tools/blackbox/`): hooks globais de mouse/teclado, X1/X2 injetados com marca em `dwExtraInfo`,
perfil de teste só para `python.exe`. Nenhum binário do XMBC foi lido ou decompilado; só entrada e saída, escritas aqui com minhas palavras.

## Simulated Keys: os 9 métodos (X1/X2, tecla `a`, repeat de 100 ms)

| # | Método | Observado |
|---|---|---|
| 1 | Pressed | tecla ao pressionar (desce e sobe em ~3 ms) |
| 2 | Released | tecla ao soltar |
| 3 | During | desce ao pressionar, sobe ao soltar |
| 4 | Thread press | idêntico ao 1 |
| 5 | Thread release | idêntico ao 2 |
| 6 | Repeat | tecla imediata, depois a cada intervalo (medido 101–103 ms para 100 ms); para ao soltar; clique curto (< intervalo) manda uma só |
| 7 | Sticky Repeat | 1º aperto: começa imediato e segue depois de soltar. 2º aperto: para, sem mandar tecla |
| 8 | Sticky Hold | 1º aperto: desce e fica descida. 2º aperto: sobe **ao soltar** o botão (não ao pressionar) |
| 9 | Both | tecla ao pressionar e de novo ao soltar |

## Outras observações
- No XML, `keyaction` é o número do método menos 1 (0..8) e `keyrepeat` é o intervalo do repeat em ms.
- Um "tap" do XMBC mantém a tecla ~3 ms entre descer e subir. O daemon Linux agora também espera entre descer e subir (`TAP_MS`).
- **O perfil é escolhido pela janela sob o cursor**, não pela janela em foco (a sonda só funcionou depois de pôr o cursor em cima da janela dela). O daemon tem `profile_by = "cursor"` para isso (padrão `focus`).
- Logo depois de abrir, o XMBC leva um instante para ativar o perfil (a 1ª rodada saiu vazia).
- Rodando sem admin ele roda em integridade média e funciona na janela da sonda.
## Button Chording (X1 = botão do chord, X2 dentro do chord, ação "Default (No Chord)")

Medido com `tools/blackbox/exp_chord.py` (3 variantes de opções × 5 cenários).

Com **"Block / Delay original button action until chord is established"** ligado (padrão):
- O botão original nunca chega ao app.
- Botão sozinho: a ação Default roda ao **soltar**.
- Botão + outro botão: a ação do chord roda quando o **outro botão é pressionado**. Vários chords seguidos funcionam. Ao soltar o botão do chord depois de usá-lo, **nada** roda.
- **"Unblock after N ms"** ligado: segurado por N ms (medido 754 ms para 750), o Default roda **nesse instante**, uma vez. Soltar depois não repete. O chord morre: o outro botão passa a agir normal.
- **"Unblock when the mouse moves"** ligado: ao mover o mouse o Default roda **na hora** e o chord morre (o outro botão age normal).
- Com as duas opções desligadas, segurar e mover não mudam nada e o Default roda só ao soltar, mesmo depois de muito tempo.

Com o bloqueio **desligado**: o Default roda ao **pressionar**, o chord continua valendo (inclusive depois de mover o mouse) e soltar não roda nada.

Não medido: a distância exata do "mover" (o XML guarda `UnblockMPixels="5"`, o manual diz 4 px), o que acontece com o original se o Default for "No Change" (o meu motor repete o clique completo ao soltar) e o chord com ações de rolagem.

## Formato do XML (só o necessário para os testes)
- `action="28"` = Simulated Keys, `action="40"` = No Change, `action="128"` = Button Chording. O Chording grava um bloco filho:
  `<chords Description BlockUntilEstablished UnblockAfterDelay UnblockDelay UnblockMovement UnblockMPixels="5">` com um elemento por botão (`Left`, `Right`, `Middle`, `XLeft`, `XRight`, `TiltLeft`, `TiltRight`, `WheelUp`, `WheelDown`); o elemento com o **nome do próprio botão do chord** é a ação "Default (No Chord)".
- Armadilha da automação: mudar um dropdown da janela por teclado (PostMessage) altera só o texto, o XMBC não grava o valor. Para testar, escrever o XML direto.

