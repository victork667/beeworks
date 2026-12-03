# BeeWorks — Guia Persistente do Repositório

Este repositório contém a reescrita *clean-room* em Rust do software **BeeWorks** (inspirado no fluxo CAM/laser do `LaserSoft V7.22.20`, ergonomia vetorial no estilo CorelDRAW e identidade visual escura própria).

## Estrutura do Workspace
- `beeworks/crates/bw-protocol`: codificação 7-bit (`PhSoft34`, `PhSoft38`, `PhSoftRaw`, `RuidaSwizzle0x88`), framing USB/UDP, registradores, telemetria em micrômetros/milímetros, calculadoras de calibração e parâmetros de camada.
- `beeworks/crates/bw-comm`: transportes (`FtdiSerialTransport` e `UdpNetworkTransport`), `MockTransport`, `WireTap` e `LaserSession`/`DeviceManager`.
- `beeworks/crates/bw-cad`: paleta BeeWorks (**ZERO vermelho**), primitivas 2D, `Document`/`Layer`/`Entity`, operações booleanas e *kerf offset* (`cavalier_contours`), snapping magnético, alinhamento estilo Corel e `CommandHistory` (Undo/Redo).
- `beeworks/crates/bw-import`: importação vetorial e raster (`SVG`, `DXF`, `PLT`, `PDF`/`AI`, `PNG`/`JPG`/`BMP`/`TIFF`/`WEBP`, além de ganchos externos `EPS`/`CDR`) com pré-processamento (mesclagem, fechamento e deduplicação).
- `beeworks/crates/bw-cam`: verificação de defeitos geométricos, lead-in/out, geração de *scanlines* de gravação, ordenação *In-to-Out* + *NearestNeighbor*/*2-Opt*, compensação de *kerf*, simulador de tempo/custo e compilador `PhSoft34`.
- `beeworks/crates/bw-cli`: binário `beeworks-cli` para diagnóstico de hardware, calibração, importação, CAD e planejamento CAM.
- `beeworks/apps/beeworks-desktop`: interface desktop Tauri v2 + React + TypeScript (`beeworks-desktop`) com canvas vetorial estilo Corel, inspetor de camadas/CAM e diagnóstico somente leitura.

## Pastas Protegidas (Somente Leitura)
- `LaserSoft-V7.22.20/`, `re_software/` e `id-visual/` são referências de engenharia reversa e identidade visual: **nunca modifique, mova ou delete arquivos nessas pastas**.

## Regras Permanentes de Execução e Completude
- As regras em `.agents/rules/` (`01-beeworks-context.md`, `02-testing-and-regression.md`, `03-tools-completeness-and-corel-fidelity.md` e `04-engineering-rigor-no-rush.md`) são obrigatórias em todas as tarefas: nenhuma ferramenta pode ser entregue "enxuta" ou pela metade, nada pode ser feito com pressa ou improviso, e as fases `01` → `12` devem ser bem estruturadas, concluídas e testadas no `beeworks-native.exe` uma por vez.

## Verificação Obrigatória
Antes de concluir qualquer alteração de código em `beeworks/`, execute:
```powershell
powershell -ExecutionPolicy Bypass -File "D:\PROJETOS\22 - Laser Soft\beeworks\scripts\verify.ps1"
```
Todas as suites (`cargo test --workspace`), `cargo clippy --workspace --all-targets -- -D warnings` e os smoke tests offline da CLI devem passar com 0 erros e 0 warnings.
