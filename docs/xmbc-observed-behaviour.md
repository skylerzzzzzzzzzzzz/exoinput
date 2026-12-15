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
- Um "tap" do XMBC mantém a tecla ~2–3 ms entre descer e subir. O meu daemon Linux manda descer e subir no mesmo lote (0 ms): alguns jogos podem perder. Ver `PROGRESS.md`.
- **O perfil é escolhido pela janela sob o cursor**, não pela janela em foco (a sonda só funcionou depois de pôr o cursor em cima da janela dela). No meu daemon é pela janela em foco. Ver `PROGRESS.md`.
- Logo depois de abrir, o XMBC leva um instante para ativar o perfil (a 1ª rodada saiu vazia).
- Rodando sem admin ele roda em integridade média e funciona na janela da sonda.
