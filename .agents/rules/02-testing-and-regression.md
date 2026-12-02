---
trigger: always_on
---
# Regras de Testes Automatizados e Anti-Regressão

## 1. Princípio Geral (100% Offline e Determinístico)
- A controladora física pode estar desconectada (`COM5` ausente). **Todos** os testes automatizados (`cargo test`) e verificações do `verify.ps1` devem rodar 100% offline usando `MockTransport` para serial e loopback UDP (`127.0.0.1:0`), sem depender de portas COM reais, rede externa ou ferramentas CLI externas (`gs`, `inkscape`, `soffice`).
- É proibido usar `#[ignore]` como contorno para falhas, relaxar asserções de testes existentes ou desabilitar clippy.

## 2. Portão de Qualidade Antes de Qualquer Entrega
Sempre que código Rust, scripts ou manifests forem criados ou editados em `beeworks/`, execute o pipeline completo de verificação:
```powershell
powershell -ExecutionPolicy Bypass -File "D:\PROJETOS\22 - Laser Soft\beeworks\scripts\verify.ps1"
```
Esse script valida:
1. `cargo test --workspace` — **zero** falhas em todas as crates (`bw-protocol`, `bw-comm`, `bw-cad`, `bw-import`, `bw-cam`, `bw-cli`).
2. `cargo clippy --workspace --all-targets -- -D warnings` — **zero** warnings (incluindo alvos de teste).
3. Smoke tests offline do `beeworks-cli`: `cad-demo`, `cam-demo`, `udp-echo-test`, `cal-pulse`, além de `import` e `cam-plan` sobre arquivo SVG temporário (limpo ao final).

## 3. Contrato de Evolução por Nova Feature ou Bugfix
- **Nova funcionalidade**: deve incluir testes unitários e/ou de integração cobrindo o fluxo nominal e pelo menos um caso de borda ou erro esperado (ex.: valor fora do intervalo, camada desabilitada, contorno aberto vs fechado).
- **Correção de bug**: antes ou junto com a correção, adicione um teste de regressão que reproduza a falha corrigida.
- **Testes de Ouro Protegidos (nunca quebrar nem remover)**:
  - `bw-protocol`: vetores binários da `COM5` (`com5_live_captured_phsoft34_vectors_match`), decodificação de `CardInfo` (`968869`), escalas de telemetria em milímetros, chunking `<= 1024`, regras de `LayerParams`.
  - `bw-comm`: filtro FTDI `VID_0403`/`PID_6001`, framing `RawStream` vs UDP `Checksum16Header` em loopback, `write_register_verified` contra registradores somente leitura.
  - `bw-cad`: invariante `palette_strictly_obeys_zero_red_rule`, booleanos (`Weld`/`Trim`), sinal de *kerf offset* e histórico Undo/Redo.
  - `bw-import`: importação SVG/DXF (com conversão de polegadas)/PLT/PDF-AI/Raster, pré-processamento e `ExternalToolMissing` limpo.
  - `bw-cam`: detecção de defeitos geométricos, ordenação *In-to-Out*, redução de deslocamento em vazio via *2-Opt* dentro da mesma partição de profundidade, geração de *scanlines* de gravação, lead-in/out sem invadir furos/contornos errados e compilação `PhSoft34` válida.
