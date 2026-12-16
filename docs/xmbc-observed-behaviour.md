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

Não medido: o que acontece com o original se o Default for "No Change" (o meu motor repete o clique completo ao soltar) e o chord com ações de rolagem.

## Formato do XML (só o necessário para os testes)
- `action="28"` = Simulated Keys, `action="40"` = No Change, `action="128"` = Button Chording. O Chording grava um bloco filho:
  `<chords Description BlockUntilEstablished UnblockAfterDelay UnblockDelay UnblockMovement UnblockMPixels="5">` com um elemento por botão (`Left`, `Right`, `Middle`, `XLeft`, `XRight`, `TiltLeft`, `TiltRight`, `WheelUp`, `WheelDown`); o elemento com o **nome do próprio botão do chord** é a ação "Default (No Chord)".
- Armadilha da automação: mudar um dropdown da janela por teclado (PostMessage) altera só o texto, o XMBC não grava o valor. Para testar, escrever o XML direto.


## Button Held (ações por tempo)

Medido com `tools/blackbox/exp_held.py` (X1; normal=`n`, 500 ms=`a`, 1000 ms=`b`, 1500 ms=`c`, todas "During"; 5 variantes de opções).
Janela: "Button Held Time Dependent Actions" (dropdown "Button Held"). Até 3 passos "Held for N ms", cada um com a sua ação, mais a ação **Normal Click**.

- Soltou antes do 1º passo (100 e 300 ms): a ação Normal roda **ao soltar**, como tap de ~3 ms (mesmo em modo During).
- Soltou entre passos (700 ms → `a`; 1200 ms → `b`): a ação do último passo atingido roda **ao soltar**, como tap de ~3 ms.
- Soltou depois do **último passo habilitado** (1800 ms): essa ação **começa ao atingir o tempo** (medido 1494–1514 ms para 1500) e, com "Wait until the physical button is released before releasing the last timed action" ligado, só **termina ao soltar**. Desligado: termina ~3 ms depois de começar.
- Passo desligado (1000 ms sem a caixa): é ignorado; segurar 1200 ms dá o passo de 500 ms.
- Mover o mouse (20 px), sem nenhum "Abort": não muda nada.
- "Abort and revert to the normal click action when the mouse moves": mover antes da última ação começar roda a ação **Normal já**, que desce na hora e sobe ao soltar (a de 500 ms deixa de valer). Mover depois da última ter começado: nada muda.
- "Abort and revert to the last held action when the mouse moves": igual, mas roda a **última ação** (a do 3º passo, mesmo sem ter chegado nos 1500 ms).
- **Fronteira de tempo** (`exp_held_edge.py`: passos de 5 ms × 3 repetições, espera ativa): um passo só vale **~10 ms depois** do tempo configurado. 500 ms → `n` até 500 e `a` a partir de ~515 (505–510 misto); 1000 ms → `a` até 1000 e `b` a partir de 1010 (1005 misto); a última ação (1500) começa por tempo a partir de ~1510 (medido de 1491 a 1523 depois do aperto; antes disso o soltar roda `b`). Constante `HELD_SLACK_MS = 10` no motor.

XML: `action="133"` com `<timedclicks ReleaseOnUp AbortOnMove AbortOnMove2 AbortPixels="5" Time0="0" Enable0 Time1..3 Enable1..3>` e filhos `Press0` (normal) a `Press3`; cada `PressN` é uma ação comum. `AbortOnMove` = "normal click", `AbortOnMove2` = "last held" (deduzido do comportamento).

Não medido: ações que não são teclas nos passos, 3 passos com tempos fora de ordem, Held junto com camadas.

## Distância do "mover" (Chording `UnblockMPixels` e Held `AbortPixels`)

Medido com `tools/blackbox/exp_move2.py`: cursor levado ao ponto do aperto, depois **1 contagem relativa por vez**, conferindo cada posição com `GetCursorPos` (malha fechada, para a aceleração do ponteiro não distorcer).
- Dispara quando o **deslocamento desde o ponto do aperto passa de N px** em **qualquer eixo**: limite 5 dispara em **6**, limite 10 em **11**. O limite vem do XML e é o mesmo nos dois recursos.
- Vale nos dois sentidos (-6 também dispara). Na diagonal os eixos **não** se somam: (6,5) dispara só porque x chegou a 6.
- É **deslocamento, não caminho**: ir e voltar 3 px dezenas de vezes (caminho enorme, deslocamento 0) nunca dispara.
- A origem é a posição do cursor no instante do aperto (andar 4 px antes de apertar não conta).
- Armadilhas do experimento: (1) o XMBC escolhe o perfil pela janela sob o cursor, então tudo fora da janela da sonda parece "não disparou"; (2) movimento ABSOLUTE do `SendInput` **não** conta (nem 15 px); só relativo.
- Com a aceleração do Windows ligada, 1 contagem às vezes não move o cursor e `dx=7` andou 6 px: o XMBC mede em pixels do cursor, não em contagens do mouse.

## Ações de mouse (direto no botão e dentro do Button Held)

Medido com `exp_held_actions.py` e `exp_actions2.py` (X1/X2 com a ação; aperto longo e toque; mesma ação nos 3 passos do Held). Nomes e códigos conferidos pelo XML.

| Ação (código) | Mapeada direto no botão | Dentro do Held |
|---|---|---|
| Left/Right/Middle Click, Click Button 4/5 (0, 1, 5, 119, 120) | **espelha o botão**: desce ao pressionar, sobe ao soltar (arrastar funciona) | tap entre passos: desce e sobe ao soltar. Como última: desce aos ~1510 ms e sobe ao soltar |
| Double Click (10) | 2 cliques inteiros ao pressionar; nada ao soltar | tap: 2 cliques ao soltar. Última: 2 cliques aos ~1510 ms, nada ao soltar |
| Double Click Drag (64) | desce, sobe, desce ao pressionar; sobe ao soltar | tap: 2 cliques ao soltar. Última: desce, sobe, desce aos ~1510 ms; sobe ao soltar |
| Wheel Up / Down (42, 43) | 1 passo ao pressionar e **repete a cada ~28 ms** enquanto preso | tap: 1 passo ao soltar. Última: começa aos ~1510 ms e repete até soltar |
| Sticky Left / Right (49, 50) | 1º aperto: desce ao pressionar e **fica**. Aperto seguinte: sobe ao **soltar** | tap: liga ao soltar; o seguinte desliga ao soltar. Última: liga aos ~1510 ms e fica; o seguinte desliga ao soltar (nada aos 1510) |
| Disable (6) | nada | nada |

Não observado: **Tilt Left/Right** (65, 66) e **Scroll Window Up** (67) não geraram nenhum evento no hook de baixo nível (o XMBC provavelmente manda mensagem direta à janela). Não sei o que fazem na prática; o meu motor trata tilt como roda horizontal.
O dropdown tem **115 ações** (códigos 0–139 com lacunas). Os códigos estão em `tools/blackbox/actions_map.json`, mas só os nomes acima foram conferidos por comportamento; o resto da lista ainda não foi transcrito.
Linha solta sem explicação: num teste de Sticky dentro do Held apareceu um `L down` em 0 ms que não pude atribuir (suspeita: contaminação do meu próprio clique de limpeza).

## Mouse speed, scroll invert, uppercase keys, inheritance (2026-12-15, XMBC 2.20.5)
Method: only my own XMBC instance (no admin), the user's copy closed; each round starts XMBC with a generated XML for a `python.exe` profile and reads the global hook + the window (`tools/blackbox/exp_curve.py`, `exp_inv_shift.py`). The **first round after starting XMBC is often empty or raw** (it does not know the profile until a mouse-move event), so only rounds after a mouse move count.

- **Speed**: XMBC has no curve of its own. The XML `Speed` (1-20) is written to the Windows pointer speed. The curve is Windows' (enhance precision off), same for 1 px x200, 100 px x1, 5 px x40: 1=1/32, 2=1/16, 3=1/8, 4..10=(v-2)/8, 11..20=1+0.25*(v-10). `curve_out.txt`
- **Invert scrolling applies to the MAPPED wheel too**: with Invert on, turning up fires the WheelDown mapping and the other way round (`inv4_out.txt`, rows "move antes"; unmapped and mapped agree). Seen once cleanly for the mapped case (the other mapped rounds were start-up noise)
- **Uppercase**: `A` sends only the A key, no Shift (identical to `a`); `{SHIFT}a` sends Shift down, a, a up, Shift up. `shift_out.txt`, `shift2_out.txt`
- **Scrolling options are not inherited**: Default Invert=true + app Invert=false -> the app is not inverted. Each profile uses its own. `inh_out.txt`
- **Speed is not reverted when the profile changes**: a profile without "Override speed" leaves the previous profile's speed in Windows until another override or XMBC exiting (first measurement, round 1, before it was discarded for leaking state; then the second run in `inh_out.txt` shows speed 3 with the app active while only the Default overrides it, which fits both "leftover" and "inherited"). **Not decided**; ExoInput does not copy this: no override = speed 1.0
