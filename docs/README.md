# Documentação Técnica — BeeWorks (7 Entregas)

Este diretório concentra a especificação arquitetural, funcional, matemática e de verificação das **7 Entregas** do aplicativo desktop **BeeWorks** — uma reescrita *clean-room* em Rust que combina a ergonomia vetorial do **CorelDRAW**, o esboço paramétrico e cotas inteligentes do **SolidWorks / Autodesk Fusion**, e o fluxo direto de corte e gravação a laser do **LaserSoft V7.22.20** sob identidade visual escura própria (**100% livre de vermelho**).

## 1. Arquitetura Geral do Workspace

```mermaid
flowchart TD
    UI["Frontend Desktop React + TS (60 FPS Canvas)"] -->|IPC Tauri v2| Tauri["beeworks-desktop src-tauri (AppState + Comandos)"]
    Tauri --> CAD["bw-cad (Geometria f64, Booleanas, Kerf, Sketch Solver)"]
    Tauri --> IMP["bw-import (SVG, DXF, PLT, PDF, AI, EPS/CDR, Raster)"]
    Tauri --> CAM["bw-cam (Defeitos, In-to-Out, 2-Opt, Lead, PhSoft34)"]
    Tauri --> COMM["bw-comm (USB FTDI RawStream, UDP Checksum16, LaserSession)"]
    CAD --> PROTO["bw-protocol (7-bit Encoding, PhSoft34, Registradores, Telemetria)"]
    CAM --> PROTO
    COMM --> PROTO
    CLI["bw-cli (beeworks-cli)"] --> PROTO
    CLI --> COMM
    CLI --> CAD
    CLI --> IMP
    CLI --> CAM
```

## 2. Matriz de Status das 7 Entregas

| Entrega | Escopo Principal | Status | Documento |
| :--- | :--- | :--- | :--- |
| **Entrega 1** | Workspace Desktop Corel + LaserSoft, Canvas 60 FPS, 9-Pontos, Alças de Rotação/Skew, Multi-abas e Tabela de Camadas/Máquina | **Concluída e Verificada** (`3e1fe17`) | [entrega-01-workspace-desktop-60fps.md](./entrega-01-workspace-desktop-60fps.md) |
| **Entrega 2** | Editor de Nós Bézier (`F10`), Arredondamento Interativo de Cantos (4 cantos), Ferramentas de Desenho Corel (`B`, `F5`, `F6`, `F7`, `Y`, `F8`) e Refinos UX (snap objeto-a-objeto, guias móveis, cursor/indicador de rotação e ícones BeeWorks) | **Concluída e Verificada** | [entrega-02-nos-bezier-e-ferramentas-corel.md](./entrega-02-nos-bezier-e-ferramentas-corel.md) |
| **Entrega 3** | Esboço Paramétrico & Cotas Inteligentes (`D`), Solver 2D (`sketch.rs`), Restrições Geométricas, Construção (`X`), Variáveis Globais e Projeto `.bw` | **Concluída e Verificada** (`36aeef7`) | [entrega-03-esboco-parametrico-cotas.md](./entrega-03-esboco-parametrico-cotas.md) |
| **Entrega 4** | Dockers (`Objetos`, `Alinhar e Distribuir`), Modelagem Avançada (Frente-Verso / Limite), Matriz/Array, Contorno Múltiplo e Medição (`M`) | **Concluída e Verificada** (`e4f6499`) | [entrega-04-dockers-modelagem-medicao-bwk.md](./entrega-04-dockers-modelagem-medicao-bwk.md) |
| **Entrega 5** | CAM Visual Integrado no Canvas (Ordem `#`, Setas de Direção, Pinos Âmbar de Defeitos + Auto-Fix), Player `1x/5x/20x` com Economia `2-Opt %` e Preview/Pipeline Raster | **Concluída e Verificada** (`d0e1f15`) | [entrega-05-cam-visual-simulador-raster.md](./entrega-05-cam-visual-simulador-raster.md) |
| **Entrega 6** | Controladora Física (`COM5` FTDI / UDP + Simulador Seguro), Backup 6 Grupos & Diff, Escrita Verificada, Memória Interna, Mira no Canvas e Instalador Windows (`.exe`/`.msi`) | **Concluída e Verificada** (`ff71fff`) | [entrega-06-controladora-fabrica-instalador.md](./entrega-06-controladora-fabrica-instalador.md) |
| **Entrega 7** | Correções Críticas de Produção & UX CorelDRAW (PropertyBar sem Scrollbar, Download LaserSoft real, Poda de Camadas Fantasmas, Origem no Objeto, Explorer Nativo, Tela de Início, Exportação 2 Passos `.EPS`/`.AI`/Raster/`.RD` e Flyouts Corel) | **Concluída e Verificada** | [entrega-07-correcoes-ux-producao-corel.md](./entrega-07-correcoes-ux-producao-corel.md) |

## 2.1 Especificação de Implementação — Motor do Canvas e Ferramentas (66 Componentes)

A arquitetura *clean-room* completa para evolução do motor do canvas 60 FPS e das ferramentas mapeadas em [`docs/tools/`](./tools/INDEX.md) está documentada em:

- **[implementacao-canvas-tools/README.md](./implementacao-canvas-tools/README.md)** — Índice mestre e matriz completa dos 66 componentes do manifesto.
- **[01-motor-canvas-e-infra.md](./implementacao-canvas-tools/01-motor-canvas-e-infra.md)** — `RasterTileBank`, `FlattenCache`, 3 caminhos de custo, `CanvasTool`, `ToolDataSource` e `AnchorManager`.
- **[02-ferramentas-selecao-formas-e-curvas.md](./implementacao-canvas-tools/02-ferramentas-selecao-formas-e-curvas.md)** — Seleção 2 estágios, Formas Geométricas (`BSpline`, `Connect`, alça de Arco) e Curvas/Nós (`NodeEdit`, `Pen`, `Eraser`, `ShapeRecognition`, `Boundary`, `Roughen`).
- **[03-objetos-texto-efeitos-e-atributos.md](./implementacao-canvas-tools/03-objetos-texto-efeitos-e-atributos.md)** — Texto editável/em curva, Símbolos, Estilos, `ConvertTo`, Pilha de Efeitos não-destrutivos, Picote/Hachura e Pincéis.
- **[04-plano-de-fases-e-criterios-de-aceite.md](./implementacao-canvas-tools/04-plano-de-fases-e-criterios-de-aceite.md)** — Cronograma granular em **12 fases testáveis**: começa com **Canvas + Pick idênticos ao Corel (`Fase 01`)**, adiciona ferramentas aos poucos (**`Fases 02–11`**) e finaliza com **LaserSoft Protocolo/CAM/Hardware (`Fase 12`)**.

## 3. Invariantes Obrigatórias em Todas as Entregas

1. **Regra Absoluta ZERO VERMELHO:** Proibido usar tons de vermelho (`r > 170 && g < 80 && b < 80`) em paletas, tokens CSS, overlays ou alertas. Estados usam `#F5B800`/`#FFD038` (Ouro), `#38BDF8` (Preview/Sub-definido), `#2DD4BF` (Pronto/Definido) e `#F59E0B` (Alerta/Conflito). Validado por `npm run check:zero-red` e `palette_strictly_obeys_zero_red_rule`.
2. **Segurança em Hardware Físico:** Leitura (`Scan`, `Probe`, `Info`, `Telemetry`, `DumpParams`) é sempre somente leitura; escrita exige `write_register_verified`; comandos que movam eixos ou disparem o feixe dependem de conexão ativa e confirmação explícita.
3. **Contrato de Protocolo Validado (`COM5`):** USB Serial `FTDI FT232R` (`VID_0403`, `PID_6001`, `921600 8N1 DTR=1 RTS=1`) utiliza `FramingMode::RawStream`; Ethernet UDP (`40200`/`50200`) utiliza `FramingMode::Checksum16Header`. Pacotes de upload respeitam limite máximo de `1024` bytes.
4. **Portão de Qualidade 100% Offline:** Toda alteração deve passar integralmente por:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\beeworks\scripts\verify.ps1
   ```
   Sem `#[ignore]` nem supressão de warnings do `clippy -- -D warnings`.
