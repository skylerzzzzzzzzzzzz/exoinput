# xmbc-rs

Clone do X-Mouse Button Control. Crates: `core`, `linux`, `macos`.

## macOS permissions

O backend usa um `CGEventTap` ativo (intercepta e engole cliques) e injeta eventos. Em **Ajustes do Sistema → Privacidade e Segurança** conceda ao binário (ou ao Terminal que o executa):

- **Acessibilidade** — necessário para engolir eventos e injetar cliques/teclas.
- **Monitoramento de Entrada** (Input Monitoring) — necessário para ouvir o mouse.
- **Gravação de Tela** (opcional) — sem ela o título da janela vem vazio; perfis por `process`/`class` funcionam igual.

Se o tap falhar ao criar, o programa sai com erro apontando para isto. Após rebuild, o macOS pode invalidar a permissão (ela é atrelada à assinatura): remova e adicione de novo.

**Assinatura:** binários sem assinatura estável perdem as permissões a cada build. Assine com uma identidade fixa:

```sh
codesign --force --sign "Apple Development: Seu Nome" --identifier com.exemplo.xmbc target/release/xmbc-macos
# sem conta de desenvolvedor: codesign --force --sign - (ad-hoc; permissão pode resetar a cada build)
```

Uso: `xmbc-macos config.toml`. X1/X2 = botões 4/5 (otherMouse 3/4), Middle = 3 (otherMouse 2).
