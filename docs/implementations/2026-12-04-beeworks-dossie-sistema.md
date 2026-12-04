# Documentação Exaustiva de Sistema — BeeWorks (CAD/CAM & Controladora Laser LC-980S)

> **Propósito:** Dossiê técnico e arquitetural completo (*Híbrido: As-Built + Roadmap Fases 04–12*) do ecossistema **BeeWorks**, elaborado para alinhamento de engenharia e trabalho conjunto entre agentes (Antigravity + Claude) sem perda de contexto, sem pressupostos implícitos e com rastreabilidade direta até arquivos, símbolos e testes reais do repositório.

---

## 1. Metadados, Contexto e Rastreabilidade

| Campo | Valor |
| :--- | :--- |
| **ID do Documento** | `DOC-IMPL-20261204-beeworks-dossie-sistema` |
| **Modo** | `Híbrido` (`[IMPLEMENTADO]` até Fase 03 + refino `Pen`/`Bezier`; `[PENDENTE / PLANEJADO]` Fases 04–12) |
| **Status** | `Vigente — Fase 03 implementada e validada offline; aprovação prática pelo proprietário PENDENTE` |
| **Última Revisão** | `2026-12-04` — auditoria de consistência entre dossiê, código e cadernos (ver §19) |
| **Data / Hora** | `2026-12-04 11:26` (`America/Sao_Paulo`) |
| **Repositório / Branch / Commit Base** | `victork667/beeworks` / `main` / HEAD `382f618` (inclui o refino `Pen` vs `Bezier` e este dossiê; base anterior `fcf7d91`) |
| **Módulo / Serviço / Domínio** | Workspace completo `beeworks/` (`bw-protocol`, `bw-comm`, `bw-cad`, `bw-import`, `bw-cam`, `bw-app`, `bw-cli`, `beeworks-native`, `beeworks-desktop`) |
| **Solicitante / Autor / Executor** | Solicitado pelo proprietário do projeto (`Victor Bueno`); redigido com inspeção direta por `Antigravity` para colaboração com `Claude` |
| **Documentos Relacionados** | [AGENTS.md](file:///D:/PROJETOS/22%20-%20Laser%20Soft/AGENTS.md), [README Canvas Tools](file:///D:/PROJETOS/22%20-%20Laser%20Soft/docs/implementacao-canvas-tools/README.md), [Plano de Fases](file:///D:/PROJETOS/22%20-%20Laser%20Soft/docs/implementacao-canvas-tools/04-plano-de-fases-e-criterios-de-aceite.md), [Curvas e Nós](file:///D:/PROJETOS/22%20-%20Laser%20Soft/docs/tools/ferramentas/03-curvas-e-nos.md) |

### Matriz de Rastreabilidade (Requisito -> Implementação -> Validação)

| ID Requisito | Descrição do Requisito | Seções do Doc | Arquivos / Símbolos | Testes que Validam |
| :--- | :--- | :--- | :--- | :--- |
| `REQ-01` | Protocolo 7-bit `PhSoft34`/`PhSoft38`/`RuidaSwizzle0x88`, framing USB `RawStream` vs UDP `Checksum16Header` e registradores `LC-980S` | `3, 5, 6, 7` | [encoding.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/encoding.rs), [frame.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/frame.rs), [manager.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-comm/src/manager.rs) | `com5_live_captured_phsoft34_vectors_match`, `usb_raw_stream_two_phase_download_and_start_work_without_rx_timeout` |
| `REQ-02` | Motor CAD 2D em milímetros (`f64`), primitivas Bézier, booleanas (`Weld`/`Trim`), kerf `cavalier_contours` e Undo/Redo | `3, 5, 7, 12` | [geometry.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/geometry.rs), [document.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/document.rs), [ops.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/ops.rs) | `boolean_weld_trim_and_kerf_offset`, `corel_align_shortcuts_and_history_undo_redo` |
| `REQ-03` | Identidade visual **ZERO VERMELHO** nas paletas CAM, UI nativa Claro/Escuro e frontend React | `2, 7, 9, 17` | [palette.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/palette.rs), [theme.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/theme.rs), `apps/beeworks-desktop/scripts/check-zero-red.mjs` | `palette_strictly_obeys_zero_red_rule`, `native_theme_strictly_obeys_zero_red_rule`, `npm run check:zero-red` |
| `REQ-04` | Importação vetorial/raster (`SVG`, `DXF`, `PLT`, `PDF`, `AI`, `EPS`, `CDR`, `PNG/JPG/BMP/TIFF/WEBP`) e exportação | `4, 6, 8` | [bw-import/lib.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-import/src/lib.rs), [export.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-import/src/export.rs) | `imports_dxf_in_inches_and_converts_to_mm`, `external_formats_report_missing_tool_cleanly_when_absent` |
| `REQ-05` | Pipeline CAM (`check_document`, `In-to-Out + 2-Opt`, `scanlines`, `lead-in/out`, simulador e `compile_to_phsoft`) | `3, 6, 7, 12` | [bw-cam/lib.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/lib.rs), [optimize.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/optimize.rs), [compiler.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/compiler.rs) | `inside_first_cuts_hole_before_outer_even_with_two_opt`, `phsoft34_matches_workprocess_box_header_laser1_enable_and_moves` |
| `REQ-06` | Fase 01 + Fase 02 (`Canvas` CorelDRAW 60 FPS, `PickTool`, `Zoom/Pan`, `Snap`, `NodeEdit F10` c/ Laço, Espelho, Alinhar/Distribuir, Cantos) | `3, 4, 7, 9` | [pick.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/tools/pick.rs), [node_edit.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/tools/node_edit.rs), [nodes.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/nodes.rs) | `corner_styles_fillet_chamfer_scallop_produce_valid_closed_loops`, `directional_marquee_distinguishes_window_vs_crossing` |
| `REQ-07` | Fase 03 (`Bezier`, `Pen` distinta c/ prévia ciano + trava `15°` + `Auto +/- Nó` + recolhimento de alça, `Freehand`, `Linha 2 Pontos`) | `4, 6, 7, 9` | [curves.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/tools/curves.rs), [bars.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/bars.rs), [app.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/app.rs) | `bezier_cusp_and_smooth_shortcuts_produce_valid_handles`, `pen_preview_and_esc_preserves_open_curve`, `freehand_auto_reduce_reduces_node_count_within_tolerance` |
| `REQ-08` | Isolamento físico de máquina e execução segura sem congelar a UI nem disparar laser acidentalmente | `7, 8, 11` | [machine_worker.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/machine_worker.rs), [bw-app/state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-app/src/state.rs) | `worker_connects_offline_guards_physical_ops_and_downloads_job`, `session_write_register_verified_enforces_readonly_and_readback` |

---

## 2. Resumo Executivo Técnico e Objetivos

### 2.1 Contexto e Problema Original
O **BeeWorks** é a reescrita *clean-room* em Rust de uma suíte integrada **CAD Vetorial + CAM + Controladora Laser** para máquinas baseadas na placa **LC-980S / PhSoft** (historicamente operadas via `LaserSoft V7.22.20`), unindo ergonomia de criação vetorial no padrão **CorelDRAW** com um pipeline determinístico de preparação, otimização e disparo controlado de corte/gravação a laser.

O projeto enfrentava três desafios estruturais:
1. Substituir binários legados opacos (`LaserSoft V7.22.20`) por uma pilha Rust verificável offline, validada contra capturas reais em hardware USB `FTDI FT232R` (`COM5`, `VID_0403`, `PID_6001`) e UDP, protegendo a máquina contra comandos não confirmados.
2. Evitar acoplamento entre geometria, interface desktop e driver de comunicação, mantendo tanto a UI nativa GPU (`beeworks-native` em `eframe/egui`) quanto a camada Tauri (`beeworks-desktop`) alimentadas por um núcleo único de orquestração (`bw-app`) e bibliotecas puras (`bw-cad`, `bw-cam`, `bw-import`, `bw-protocol`, `bw-comm`).
3. Desacoplar o monolito inicial de canvas em módulos por família de ferramentas em `beeworks-native/src/tools/` ao longo das **Fases 01 a 12** sem degradar a taxa de 60 FPS durante arrastos e mantendo 100% de aderência à identidade visual **ZERO VERMELHO** nos modos Claro e Escuro.

### 2.2 Motivação Arquitetural
A arquitetura em workspace Rust de 9 membros garante separação rígida de responsabilidades: cálculo geométrico em `f64` e milímetros sem dependência de UI (`bw-cad`), compilação CAM pura sem I/O (`bw-cam`), protocolo binário sem sockets/portas seriais (`bw-protocol`), abstração de transporte testável em loopback/mock (`bw-comm`) e orquestração multi-aba com histórico de Undo/Redo (`bw-app`). Para edição vetorial fluida de alta densidade sem travar o WebView, a interface principal em evolução contínua das Fases 01–12 é `beeworks-native` (`eframe` `0.38` + OpenGL `glow`), enquanto `beeworks-desktop` (`Tauri v2 + React 19`) permanece funcional e sincronizada sobre os mesmos comandos de `bw-app`.

### 2.3 Objetivos Mensuráveis
- `OBJ-01`: Manter **100% dos testes unitários e de regressão** executando offline (`MockTransport` e loopback UDP `127.0.0.1:0`) via `verify.ps1`, com **0 erros e 0 warnings** no `cargo clippy --workspace --all-targets -- -D warnings`.
- `OBJ-02`: Garantir fidelidade binária integral nos vetores ouro capturados na `COM5` (`PhSoft34` raw `[DA 00 04 00]` ↔ wire `[F0 36 32 36]`, `machine_key: "968869"` e chunking `<= 1024` bytes).
- `OBJ-03`: Assegurar latência interativa de canvas de **60 FPS** durante arrasto/zoom com mutação em **1 único checkpoint atômico** de `CommandHistory` ao concluir operações.
- `OBJ-04`: Concluir incrementalmente o plano de **12 fases** (`Fase 01` → `Fase 12`), entregando atualmente **Fases 01, 02 e 03 completas e compiladas** em `beeworks-native.exe` (`release`) antes de avançar para a `Fase 04`.
- `OBJ-05`: Impor a regra **ZERO VERMELHO** (`r > 170 && g < 80 && b < 80` proibido) em `bw-cad`, `beeworks-native` (Claro/Escuro) e `beeworks-desktop`.

### 2.4 Não-Objetivos (Fora de Escopo Explícito)
- `NO-01`: Copiar código proprietário descompilado de `LaserSoft-V7.22.20/` ou `re_software/` — ambas as pastas são referências **estritamente somente leitura** e toda implementação é *clean-room* em Rust.
- `NO-02`: Implementar controle multiusuário em nuvem, autenticação JWT ou banco de dados SQL remoto nesta etapa — trata-se de estação desktop local monousuário.
- `NO-03`: Antecipar ferramentas das **Fases 04 a 12** no mesmo ciclo da Fase 03 (como B-Spline, texto em curva, borracha vetorial, efeitos vivos `Contour`/`Blend`/`Symmetry` ou ajustes finais `WorkProcess`/`Backlash`) antes da aprovação prática da Fase 03 pelo usuário.

### 2.5 Critérios de Aceite
- `CA-01`: `verify.ps1` encerrar com código `0` e mensagem `ALL BEEWORKS VERIFICATION GATES PASSED.`.
- `CA-02`: Binário `beeworks/target/release/beeworks-native.exe` compilado sem erros após cada entrega de fase.
- `CA-03`: Diferenciação clara e verificada entre **`Caneta Bézier` (`B`)** (sem prévia elástica no cursor) e **`Caneta` (`Pen`)** (prévia curva ciano contínua, trava `15°` com `Ctrl`, recolhimento de alça ao clicar no último nó, `Auto +/- Nó` no hover de nós internos/segmentos e preservação aberta no `Esc`).
- `CA-04`: Zero panics `.unwrap()`/`.expect()` em caminhos interativos de mouse, UI ou importação de arquivos externos ausentes.

---

## 3. Arquitetura Geral e Topologia de Componentes

### 3.1 Visão Macro e Posicionamento no Sistema
O sistema organiza-se em camadas acíclicas no workspace Cargo `beeworks/`:
- **Camada de Domínio e Protocolo Puro (`bw-protocol`, `bw-cad`):** define tipos de geometria (`Point2`, `BezierNode`, `SubPath`, `Path2D`, `Document`, `Layer`), codificação 7-bit (`PhSoft34`, `PhSoft38`, `PhSoftRaw`, `RuidaSwizzle0x88`), tabelas de registradores e erros tipados (`LaserError`, `CadError`).
- **Camada de I/O e Manufatura (`bw-comm`, `bw-import`, `bw-cam`):** comunica com hardware via `FtdiSerialTransport` (`serialport`) ou `UdpNetworkTransport` (`UdpSocket`), importa/exporta formatos CAD/raster (`usvg`, `dxf`, `lopdf`, `image`) e compila trajetórias otimizadas (`In-to-Out + 2-Opt`) para pacotes `CompiledJob`.
- **Camada de Aplicação (`bw-app`):** centraliza `AppState`, gerenciamento de abas (`TabState`), histórico `CommandHistory`, estado de máquina (`MachineLifecycleState`) e DTOs serializáveis (`serde`).
- **Camadas de Apresentação e CLI (`beeworks-native`, `beeworks-desktop`, `bw-cli`):**
  - `beeworks-native` consome `&mut AppState` localmente e isola operações de máquina em `MachineWorkerHandle` por canal `std::sync::mpsc`.
  - `beeworks-desktop` expõe 105 comandos `#[tauri::command]` sobre `Mutex<AppState>` para o frontend React 19/TypeScript (`apps/beeworks-desktop/src/`).
  - `beeworks-cli` fornece 13 subcomandos de diagnóstico, calibração e pipeline offline.

### 3.2 Diagrama de Arquitetura e Topologia
```mermaid
flowchart TD
    UI_NAT["beeworks-native (eframe/egui GPU)<br/>app.rs · canvas.rs · bars.rs · right_dock.rs"] --> TM["Dispatcher de ferramentas (tools/mod.rs)<br/>pick · node_edit · curves · creators · nav · smart_dim"]
    UI_TAURI["beeworks-desktop Frontend<br/>React 19 + VectorCanvas.tsx"] --> IPC["Tauri IPC (src-tauri/commands.rs)<br/>Mutex&lt;AppState&gt; (105 comandos)"]
    CLI["bw-cli (beeworks-cli)<br/>13 subcomandos diagnósticos/CAM"] --> CAD
    CLI --> CAM
    CLI --> IMP
    CLI --> COMM

    TM -->|"Commit atômico 1-checkpoint"| APP["bw-app::AppState<br/>Multi-abas · Undo/Redo · Snapshot DTO"]
    UI_NAT -->|"std::sync::mpsc (MachineTask)"| WORKER["MachineWorkerHandle<br/>Thread dedicada offline/hardware"]
    IPC --> APP
    WORKER --> APP

    APP --> CAD["bw-cad<br/>Path2D · Boolean/Kerf · Sketch · Snap · Paleta ZERO-RED"]
    APP --> IMP["bw-import<br/>SVG · DXF · PLT · PDF/AI · EPS/CDR · Raster"]
    APP --> CAM["bw-cam<br/>Check · Lead · In-to-Out+2Opt · Scanlines · PhSoft Compiler"]
    APP --> COMM["bw-comm<br/>DeviceManager · LaserSession · WireTap · MockTransport"]

    CAD --> PROTO["bw-protocol<br/>WireProfile · Checksum16 · Registradores · Telemetria"]
    CAM --> PROTO
    COMM --> PROTO
    COMM --> USB["FTDI USB FT232R (COM5)<br/>RawStream · 921600 8N1"]
    COMM --> UDP["UDP IPv4 (40200/50200)<br/>Checksum16Header"]
```

### 3.3 Tabela de Componentes e Fronteiras de Responsabilidade

| Componente / Módulo | Camada | Responsabilidade Única | Entradas | Saídas | Dependências Diretas |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `bw-protocol` | Protocolo Puro | Codificação 7-bit, swizzle (`PhSoft34`), framing, catálogo de registradores e telemetria `µm -> mm` | Bytes brutos, `DeviceCommand`, `LayerParams` | Frames codificados, `RegisterReply`, `LiveTelemetry` | `thiserror`, `serde` |
| `bw-comm` | Transporte I/O | Descoberta FTDI, `FtdiSerialTransport`, `UdpNetworkTransport`, `MockTransport`, `LaserSession`, `WireTap` | `SerialConfig`, `UdpConfig`, pacotes | Leituras/escritas verificadas, `TransferProgress` | `bw-protocol`, `serialport`, `serde`, `tracing` |
| `bw-cad` | Motor Geométrico | Primitivas `f64`, nós Bézier, booleanas/kerf, snap magnético, esboço paramétrico, texto vetorial, paleta zero-red | Pontos/parâmetros em `mm`, `SnapConfig` | `Document`, `Path2D`, `SnapHit`, `CommandHistory` | `bw-protocol`, `cavalier_contours`, `ttf-parser`, `serde`, `thiserror` |
| `bw-import` | Interoperabilidade | Leitura/escrita `SVG`, `DXF`, `PLT`, `PDF/AI`, `EPS/CDR` (CLI externa opcional) e dithering raster | Bytes ou `Path`, `ImportOptions`, `ExportOptions` | `ImportResult` (`Document` + `ImportReport`) ou `ImportError` | `bw-cad`, `bw-protocol`, `usvg`, `dxf`, `lopdf`, `image` |
| `bw-cam` | Manufatura CAM | Auditoria de defeitos, lead-in/out, *In-to-Out + 2-Opt*, scanlines, simulação de tempo/custo e compilação `PhSoft` | `&Document`, `CheckConfig`, `OptimizeConfig` | `CamPlan`, `ToolpathProgram`, `CompiledJob` | `bw-cad`, `bw-protocol`, `serde`, `thiserror` |
| `bw-app` | Aplicação / Orquestração | Gerencia abas, seleções, persistência `.bw`, snapshot DTOs e máquina de estados de conexão/disparo | Requests (`AddRectReq`, `CamRunReq`, `MachineConnectReq`) | `WorkspaceSnapshot`, `Result<T, String>` | `bw-protocol`, `bw-comm`, `bw-cad`, `bw-import`, `bw-cam`, `image` |
| `beeworks-native` | Desktop GPU Nativo | Interface desktop principal em `eframe/egui`, viewport 60 FPS com `FlattenCacheEntry`, flyouts e `MachineWorkerHandle` | Eventos `egui`, entrada mouse/teclado | Render OpenGL GPU, chamadas a `AppState` e `MachineTask` | `eframe`, `rfd`, `image`, `serde`, `bw-*` |
| `beeworks-desktop` | Desktop WebView (Tauri) | Casca Tauri v2 (`commands.rs`) + frontend React 19 (`VectorCanvas.tsx`, `PropertyBar.tsx`, `RightDock.tsx`) | Eventos DOM/Canvas e chamadas IPC | Invocação Tauri `Mutex<AppState>` | `tauri`, `tauri-plugin-dialog`, React 19, `bw-*` |
| `bw-cli` | Interface CLI | Diagnóstico somente leitura, calibração, conversão e testes de regressão offline (`beeworks-cli`) | Argumentos `clap` | Relatórios stdout e exit codes | `bw-protocol`, `bw-comm`, `bw-cad`, `bw-import`, `bw-cam`, `clap`, `tracing` |

---

## 4. Inventário Completo de Arquivos e Símbolos

| Arquivo | Status | Responsabilidade na Implementação | Símbolos Criados / Alterados / Impactados | Escopo / Linhas |
| :--- | :--- | :--- | :--- | :--- |
| [Cargo.toml](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/Cargo.toml) | `[IMPLEMENTADO]` | Manifesto workspace Cargo, versões compartilhadas e perfil `[profile.release]` (`opt-level="z"`, `lto=true`, `strip=true`) | `workspace.members` (`9` membros), `workspace.dependencies` | `L1-L40` |
| [verify.ps1](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/scripts/verify.ps1) | `[IMPLEMENTADO]` | Portão completo offline: zero-red JS, build React, `cargo test`, `clippy -D warnings`, 4 demos CLI + smoke SVG | Script PowerShell 5 estágios | `L1-L79` |
| [bw-protocol/src/lib.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/lib.rs) | `[IMPLEMENTADO]` | Reexports públicos e 14 testes unitários incluindo vetores ouro da `COM5` | `com5_live_captured_phsoft34_vectors_match`, `card_identity_decodes_com5_live_values` | `L1-L415` |
| [bw-protocol/src/encoding.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/encoding.rs) | `[IMPLEMENTADO]` | Swizzles 7-bit (`PhSoft34`, `PhSoft38`, `PhSoftRaw`, `RuidaSwizzle0x88`) e codecs `u14`/`u32`/`i32` | `WireProfile`, `swap_bit3_bit4`, `swap_bit0_bit7`, `encode_u14`, `decode_u32_5byte` | `L1-L152` |
| [bw-protocol/src/frame.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/frame.rs) | `[IMPLEMENTADO]` | Framing `RawStream` vs `Checksum16Header` e fragmentação de pacote em chunks `<= 1024 B` | `FramingMode`, `TransportPacket`, `checksum16`, `chunk_payload`, `DEFAULT_CHUNK_SIZE` | File completo |
| [bw-protocol/src/commands.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/commands.rs) | `[IMPLEMENTADO]` | Opcodes, registradores `regs`, parâmetros de camada `LayerParams` e cabeçalho `PARAMDL` | `LayerParams`, `WorkMode`, `DeviceCommand`, `RealtimeCommand`, `DocumentOp` | File completo |
| [bw-protocol/src/registers.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/registers.rs) | `[IMPLEMENTADO]` | Catálogo completo `REGISTER_CATALOG`, grupos, `AccessMode` (`ReadOnly`/`ReadWrite`) e diff de snapshot | `RegisterDef`, `RegisterGroup`, `AccessMode`, `RegisterSnapshot`, `lookup_register` | File completo |
| [bw-protocol/src/telemetry.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/telemetry.rs) | `[IMPLEMENTADO]` | Decodificação `CardInfo`, escalas `µm -> mm`, calculadoras de pulso/rotativo e `BacklashEntry` | `LiveTelemetry`, `DecodedCardIdentity`, `calc_pulse_unit_um`, `calc_rotary_pulse_unit_um` | File completo |
| [bw-protocol/src/error.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/error.rs) | `[IMPLEMENTADO]` | Enum de erros canônicos do protocolo e hardware | `LaserError` (`15` variantes), `Result<T>` | `L1-L52` |
| [bw-comm/src/lib.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-comm/src/lib.rs) | `[IMPLEMENTADO]` | Reexports e 10 testes de transporte mock/loopback UDP | `usb_raw_stream_two_phase_download_and_start_work_without_rx_timeout`, `udp_loopback_end_to_end_checksum_roundtrip` | `L1-L268` |
| `bw-comm/src/{transport,serial,udp,manager}.rs` | `[IMPLEMENTADO]` | Trait `LaserTransport`, `FtdiSerialTransport` (`921600 8N1`), `UdpNetworkTransport` (`40200/50200`), `DeviceManager`, `LaserSession`, `WireTap` | `FTDI_VID`, `FTDI_PIDS`, `is_supported_ftdi`, `write_register_verified`, `TransferProgress` | Módulo `bw-comm` |
| [bw-cad/src/lib.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/lib.rs) | `[IMPLEMENTADO]` | Núcleo CAD reexportado e testes de primitivas/snaps/constraints | `palette_strictly_obeys_zero_red_rule`, `snap_edge_hits_nearest_point_on_line_and_cubic_bezier` | `L1-L573` |
| [bw-cad/src/geometry.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/geometry.rs) | `[IMPLEMENTADO]` | Primitivas 2D (`f64`), Bézier cúbico, `SubPath::flatten`, `nearest_segment`, `Transform2D` | `Point2`, `BBox2`, `BezierNode`, `NodeType`, `SubPath`, `Path2D`, `Transform2D` | File completo |
| [bw-cad/src/document.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/document.rs) | `[IMPLEMENTADO]` | Modelo `Document`, `Entity`, `Layer`, `RasterEntity`, `CommandHistory` | `Document`, `Entity`, `Layer`, `RasterEntity`, `RasterPipeline`, `CommandHistory`, `BedOrigin` | `L1-L332` |
| [bw-cad/src/nodes.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/nodes.rs) | `[IMPLEMENTADO]` | Edição de nós (Fase 02) + ajuste cúbico de mão livre e `backtrack` (Fase 03) | `move_nodes_edited`, `align_nodes`, `distribute_nodes`, `fillet_path_corners`, `auto_reduce_polyline_to_cubic_beziers`, `fit_freehand_strokes_with_corners`, `backtrack_trim_polyline` | `L1-L1782` |
| `bw-cad/src/{ops,palette,sketch,snap,text}.rs` | `[IMPLEMENTADO]` | Booleanas/kerf (`cavalier_contours`), paleta zero-red, solver paramétrico, snap magnético e vetorização `ttf-parser` | `boolean_paths`, `offset_path`, `BEEWORKS_DEFAULT_PALETTE`, `solve_sketch`, `find_snap`, `vectorize_text` | Módulo `bw-cad` |
| `bw-import/src/{lib,svg,dxf,plt,pdf_ai,eps,raster,preprocess,export,external,options,error}.rs` | `[IMPLEMENTADO]` | Pipeline multi-formato de entrada, pré-processamento (mesclagem/fechamento/dedup) e exportação | `import_file`, `import_bytes`, `ImportOptions`, `ImportReport`, `ImportError`, `export_svg`, `export_dxf` | Módulo `bw-import` |
| [bw-cam/src/lib.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/lib.rs) | `[IMPLEMENTADO]` | Orquestrador `build_cam_plan` e 14 testes CAM incluindo `PhSoft34` e `LC-980S` | `CamPlan`, `build_cam_plan`, `inside_first_cuts_hole_before_outer_even_with_two_opt` | `L1-L728` |
| `bw-cam/src/{check,lead,optimize,toolpath,compiler}.rs` | `[IMPLEMENTADO]` | Auditoria de defeitos, lead-in/out, *In-to-Out + 2-Opt* particionado, simulação e compilador `PhSoft34` | `check_document`, `generate_toolpath`, `generate_engrave_scanlines`, `simulate_toolpath`, `compile_to_phsoft` | Módulo `bw-cam` |
| [bw-app/src/state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-app/src/state.rs) | `[IMPLEMENTADO]` | Estado central da aplicação, histórico multi-aba, comandos CAD/CAM, `.bw` IO e máquina protegida | `AppState`, `TabState`, `WorkspaceSnapshot`, `MachineStatusDto`, `AddFreehandStrokesReq`, `delete_entity_removes_linked_dimensions_and_supports_batch_dim_delete` | `L1-L6549` ⚠ monolito |
| [bw-cli/src/main.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cli/src/main.rs) | `[IMPLEMENTADO]` | Binário `beeworks-cli` com 13 subcomandos de hardware e pipeline offline | `Cli`, `Commands` (`Scan`..`UdpEchoTest`), `ProfileArg`, `DxfUnitArg` | `L1-L918` |
| [beeworks-native/src/main.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/main.rs) | `[IMPLEMENTADO]` | Entrypoint `eframe` GPU nativo (`1420x880`, min `1024x660`, maximizado) | `main`, `load_window_icon` | `L1-L45` |
| [beeworks-native/src/app.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/app.rs) | `[IMPLEMENTADO]` | Shell principal `BeeWorksNativeApp`, atalhos de teclado protegidos durante desenho, drain do worker e 21 testes | `BeeWorksNativeApp`, `handle_shortcuts`, `pen_preview_and_esc_preserves_open_curve`, `bezier_cusp_and_smooth_shortcuts_produce_valid_handles` | `L1-L1447` |
| [beeworks-native/src/ui_state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui_state.rs) | `[IMPLEMENTADO]` | Estado reativo de UI (`ToolKind`, `CanvasInteraction`, `ToolCreationSettings`, `FlattenCacheEntry`, `PartialDataSource`) | `ToolKind`, `CanvasInteraction`, `ToolCreationSettings`, `UiState`, `preserve_active_bezier_draft` | `L1-L1232` |
| [beeworks-native/src/theme.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/theme.rs) | `[IMPLEMENTADO]` | Dual tema **ZERO VERMELHO** (`DARK_PALETTE` Adwaita Dark + `LIGHT_PALETTE` Corel Clean) | `BeePalette`, `DARK_PALETTE`, `LIGHT_PALETTE`, `apply_beeworks_theme` | `L1-L258` |
| [beeworks-native/src/machine_worker.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/machine_worker.rs) | `[IMPLEMENTADO]` | Worker dedicado `beeworks-machine-worker` via `mpsc` para impedir bloqueio da UI por serial/UDP | `MachineWorkerHandle`, `MachineTask`, `MachineSyncPayload`, `MachineWorkerResponse` | `L1-L198` |
| [beeworks-native/src/tools/mod.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/tools/mod.rs) | `[IMPLEMENTADO]` | Dispatcher central de ferramentas (`dispatch_drag_*`, `dispatch_clicked`, `draw_tool_interaction_overlay`, `resolve_tool_cursor`) | `ToolInputCtx`, `apply_magnetic_snap`, `draw_live_hud`, `dispatch_drag_started` | `L1-L946` |
| `beeworks-native/src/tools/{nav,pick,node_edit,curves,creators,smart_dim}.rs` | `[IMPLEMENTADO]` | Fases 01–03 modularizadas: `Zoom/Pan`, `Pick` 2 estágios, `NodeEdit` (`F10`), `Bezier`/`Pen`/`Freehand`/`Line`, primitivas e `SmartDim` | `curves::poll_in_flight_keys`, `curves::find_open_bezier_endpoint`, `pick::hover_cursor`, `node_edit::draw_interaction_overlay` | Módulo `tools/`: curves 1024, smart_dim 1142, pick 983, node_edit 863, creators 505, nav 129 linhas |
| `beeworks-native/src/ui/{canvas,bars,toolbar,icons,right_dock,modals,palette,welcome}.rs` | `[IMPLEMENTADO]` | Viewport 60 FPS, réguas/guias não-bloqueantes, Barra de Propriedades contextual, flyouts, ícones vetoriais pixel-snapped, dock colapsável 268 px e tela Início | `show_property_bar`, `TOOL_GROUPS`, `draw_tool_icon`, `draw_std_icon`, `RightDock` | Módulo `ui/`: canvas 1338, bars 2947 ⚠ monolito, right_dock 1789 ⚠ monolito linhas |
| `beeworks-desktop/src-tauri/src/{lib,commands,main}.rs` + `src/**` | `[IMPLEMENTADO]` | Casca Tauri v2 (`105` comandos) e UI React/TS sincronizada com `check:zero-red` | `run`, `get_workspace`, `VectorCanvas.tsx`, `RightDock.tsx`, `PropertyBar.tsx` | App `beeworks-desktop` |
| `beeworks-native/src/tools/{shapes,text_objects,effects_ui,styles_attr}.rs` e `bw-cad/src/{effects,raster_tiles}.rs` | `[PENDENTE / PLANEJADO]` | Fases 04–11: alça azul Arco/Setor, `BSpline`, Texto em Curva, `Eraser`, `ShapeRecognition`, `Connect`/`Crop`/`Callout`, `EyeDropper`/Picote/Hachura, Efeitos Vivos e `RasterTileBank` | Ver plano detalhado em [04-plano-de-fases-e-criterios-de-aceite.md](file:///D:/PROJETOS/22%20-%20Laser%20Soft/docs/implementacao-canvas-tools/04-plano-de-fases-e-criterios-de-aceite.md) | Roadmap Fases 04–11 |
| `bw-protocol` / `bw-cam` extensões `WorkProcess` / Raster CAM / `RevlenLib` | `[PENDENTE / PLANEJADO]` | Fase 12: polaridade Laser 2, UDP `1025/1026`, trailer 6B, tags `WorkProcess`, `0xE8 0x01`, Raster CAM `0xC7`/`0xC8`, Backlash e Pequenos Círculos | Ver caderno [fase-12-lasersoft-protocolo-cam-maquina.md](file:///D:/PROJETOS/22%20-%20Laser%20Soft/docs/implementacao-canvas-tools/fases/fase-12-lasersoft-protocolo-cam-maquina.md) | Roadmap Fase 12 |

### Detalhamento por Arquivo Relevante
- **`curves.rs` vs `creators.rs`:** na Fase 03, toda a família de curvas (`Bezier`, `Pen`, `Freehand` e `Linha 2 Pontos`) foi extraída de `creators.rs` para `curves.rs`, mantendo `creators.rs` focado exclusivamente em primitivas geométricas (`Rect`, `Rect3Pt`, `Ellipse`, `Ellipse3Pt`, `Polygon`, `Star`, `Spiral`, `GraphPaper`, `CommonShape`, `Impact`, `Text`).
- **`app.rs` e `ui_state.rs`:** `ui_state.rs` preserva o estado transitório do canvas sem tocar no `Document` até o commit final; em especial, `preserve_active_bezier_draft()` e `paused_bezier_anchor` asseguram que curvas abertas nunca sejam perdidas ao trocar para outra ferramenta ou pressionar `Esc`.
- **`bw-cad/src/nodes.rs`:** concentra algoritmos puros de edição vetorial usados tanto pela `Shape Tool (F10)` (espelhamento `eCenterLine`, alinhamento/distribuição, `SnapToJoin`, cantos `Fillet`/`Chamfer`/`Scallop`) quanto pela `Freehand Tool` (suavização `fit_freehand_strokes_with_corners` e remoção reversa `backtrack_trim_polyline`).

---

## 5. Modelo de Dados, Esquemas, Contratos de Estado e Persistência

### 5.1 Diagrama Entidade-Relacionamento
```mermaid
erDiagram
    APP_STATE ||--|{ TAB_STATE : "gerencia"
    APP_STATE ||--|| MACHINE_STATUS_DTO : "reporta"
    TAB_STATE ||--|| DOCUMENT : "contem"
    TAB_STATE ||--|| COMMAND_HISTORY : "registra_undo_redo"
    TAB_STATE ||--o| CAM_PLAN : "compila"
    TAB_STATE ||--o{ CANVAS_DIMENSION : "exibe_cotas_vinculadas"
    DOCUMENT ||--|{ LAYER : "ordena_corte"
    DOCUMENT ||--o{ ENTITY : "armazena_vetores"
    DOCUMENT ||--o{ RASTER_ENTITY : "armazena_rasters"
    LAYER ||--|| LAYER_PARAMS : "configura_cam"
    ENTITY ||--|| PATH_2D : "possui_geometria"
    PATH_2D ||--|{ SUB_PATH : "composto_por"
    SUB_PATH ||--|{ BEZIER_NODE : "ligado_por"
    RASTER_ENTITY ||--|| RASTER_PIPELINE : "processa_dither"
```

### 5.2 Dicionário de Dados Completo

#### Entidade / Struct: `bw_cad::Document` (`document.rs`)
| Campo | Tipo Exato | Obrigatório | Default | Constraints / Validações | Descrição & Semântica |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `name` | `String` | `Sim` | `"Sem Título"` | UTF-8 não vazio em UX | Nome lógico do documento/aba |
| `bed_width_mm` | `f64` | `Sim` | `1300.0` (demo) | `> 0.0` | Largura útil da mesa laser em milímetros |
| `bed_height_mm` | `f64` | `Sim` | `900.0` (demo) | `> 0.0` | Altura útil da mesa laser em milímetros |
| `origin` | `BedOrigin` | `Sim` | `BedOrigin::TopLeft` | Enum `{TopLeft, TopRight, BottomLeft, BottomRight, Center}` | Origem coordenada da máquina/mesa |
| `layers` | `Vec<Layer>` | `Sim` | `[]` | Ordem define sequência CAM | Camadas de saída associadas a canetas (`pen_index`) |
| `entities` | `Vec<Entity>` | `Sim` | `[]` | `id` único via `next_entity_id` | Objetos vetoriais no canvas |
| `rasters` | `Vec<RasterEntity>` | `Sim` | `[]` | `pixel_width > 0 && pixel_height > 0` | Bitmaps em escala de cinza com pipeline de dithering |
| `layer_presets` | `BTreeMap<u8, LayerParams>` | `Sim` | `BTreeMap::new()` | Chave `0..=15` (`pen_index`) | Presets persistidos por cor mesmo após poda de camadas vazias |
| `next_entity_id` | `u64` (privado) | `Sim` | `1` | Monotônico crescente | Gerador interno de IDs de entidades e rasters |
| `next_group_id` | `u64` (privado) | `Sim` | `1` | Monotônico crescente | Gerador interno de IDs de agrupamento (`group_id`) |

#### Entidade / Struct: `bw_cad::Entity` e `bw_cad::BezierNode` (`document.rs`, `geometry.rs`)
| Campo | Tipo Exato | Obrigatório | Default | Constraints / Validações | Descrição & Semântica |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `Entity.id` | `u64` | `Sim` | Atribuído por `Document` | Único no documento | Identificador imutável da entidade vetorial |
| `Entity.layer_id` | `u32` | `Sim` | `0` | Deve existir em `Document.layers` | Referência à camada (`Layer.id`) |
| `Entity.group_id` | `Option<u64>` | `Não` | `None` | `Some(gid)` compartilhado pelos membros | Agrupamento lógico para seleção estilo Corel |
| `Entity.path` | `Path2D` | `Sim` | `Path2D::default()` | Coordenadas em `mm` (`f64`) | Contém `Vec<SubPath>` com segmentos Bézier cúbicos |
| `Entity.corner_radii` | `Option<[f64; 4]>` | `Não` | `None` | Raios `>= 0.0` (TL, TR, BR, BL) | Metadado não-destrutivo de cantos para retângulos paramétricos |
| `Entity.corner_style` | `CornerStyle` | `Sim` | `CornerStyle::Round` | `{Round, Scallop, Chamfer}` | Estilo aplicado nos cantos paramétricos |
| `Entity.is_construction` | `bool` | `Sim` | `false` | `false` para corte/gravação | Geometria auxiliar excluída da compilação `bw-cam` |
| `BezierNode.pos` | `Point2` | `Sim` | Obrigatório | `x, y` finitos em `mm` | Âncora principal do nó |
| `BezierNode.handle_in` | `Option<Point2>` | `Não` | `None` | Ponto de controle de entrada | Tangente anterior (`None` = reta de entrada) |
| `BezierNode.handle_out` | `Option<Point2>` | `Não` | `None` | Ponto de controle de saída | Tangente posterior (`None` = reta de saída) |
| `BezierNode.node_type` | `NodeType` | `Sim` | `NodeType::Cusp` | `{Cusp, Smooth, Symmetrical}` | Regra de acoplamento entre `handle_in` e `handle_out` |

#### Contrato de Estado Transitório UI: `ToolCreationSettings` e `CanvasInteraction` (`ui_state.rs`)
| Campo / Variante | Tipo Exato | Obrigatório | Default | Restrições | Descrição & Semântica |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `freehand_smooth_mm` | `f64` | `Sim` | `0.35` | `0.15..=2.50` na UI | Tolerância RDP/ajuste cúbico da `Freehand Tool` |
| `freehand_auto_close` | `bool` | `Sim` | `true` | Booleano | Fecha automaticamente o traço livre se terminar a `<= 12 px` e `<= 10 mm` do início |
| `pen_auto_add_del` | `bool` | `Sim` | `true` | Booleano | Habilita inserção em segmento e remoção de nó interno ao clicar com a `Pen` |
| `DrawingBezier` | Variante `CanvasInteraction` | `Sim` (enquanto desenha) | `Idle` fora do desenho | `nodes`, `cur_world`, `dragging_handle`, `close_on_release`, `continue_target`, `force_next_cusp`, `next_symmetric` | Rascunho em voo de `Bezier` e `Pen` sem mutar o `Document` antes do commit |
| `DrawingFreehand` | Variante `CanvasInteraction` | `Sim` (enquanto desenha) | `Idle` fora do desenho | `segments: Vec<(Vec<Point2>, bool)>`, `cur_world` | Acumula trechos curvos (`false`) e retos (`true`, alternados por `Tab`) até soltar |

### 5.3 Índices, Chaves, Constraints e Integridade Referencial em Memória
| Estrutura | Chave / Índice | Tipo / Estratégia | Regra Atendida |
| :--- | :--- | :--- | :--- |
| `Document.layers` | `Layer.id` (`u32`) + posição no `Vec` | Busca linear / índice de ordem | Ordem de execução de camadas no CAM e atribuição de `Entity.layer_id` |
| `Document.layer_presets` | `pen_index: u8` (`0..=15`) | `BTreeMap<u8, LayerParams>` | Preservação determinística de parâmetros de corte/gravação por cor |
| `UiState.entity_flatten_cache` | `entity_id: u64` + `FlattenCacheEntry` | `HashMap<u64, FlattenCacheEntry>` | Evita replanificação (`flatten`) em 60 FPS invalidando por geração/hash de geometria |
| `TabState.dimensions` | `linked_entity_ids` em `CanvasDimension` | Vetor vinculado por ID | Deleção automática de cotas vinculadas quando `delete_entities` remove o objeto pai |

### 5.4 Persistência de Projeto (`.bw`) e Compatibilidade Retroativa
| Ordem | Artefato / Formato | Operação / Serialização | Compatibilidade | Estratégia de Rollback |
| :--- | :--- | :--- | :--- | :--- |
| `1` | Arquivo `.bw` (`SaveProjectBwReq` / `SaveProjectPathReq`) | JSON serializado via `serde_json` contendo documento, camadas, presets, dimensões e esboço paramétrico | Campos novos usam `#[serde(default)]` (`corner_radii`, `corner_style`, `is_construction`, `layer_presets`) | Mantém arquivos `.bw` anteriores legíveis sem script de migração SQL (`N/A`) |
| `2` | Histórico de Arquivos Recentes (`RecentFileEntry`) | Lista local em estado da aplicação com suporte a fixar (`pin`) e remover | Tolerante a ausência do arquivo em disco | Remoção limpa da entrada sem corromper inicialização |

### 5.5 Cache e Retenção de Dados
- **`FlattenCacheEntry` (`beeworks-native/src/ui_state.rs`):** cacheia polilinhas planificadas por `entity_id` em memória de UI durante renderização e arrasto congelado; é invalidado seletivamente quando o estado geométrico da entidade muda (`cached_flatten_reuses_entry_and_invalidates_on_geometry_change`).
- **`CommandHistory` (`bw-cad/src/document.rs`):** mantém pilhas de snapshots para Undo/Redo com **1 entrada por operação confirmada** no canvas (sem criar entradas durante `mouseMove`).

---

## 6. Contratos de Interface (Protocolo, Estado `AppState`, Tauri IPC e CLI)

### 6.1 Contrato 1: Transporte & Protocolo Controladora (`bw-protocol` / `bw-comm`)
- **Tipo:** Binário 7-bit (`PhSoft34` / `PhSoft38` / `RuidaSwizzle0x88`) sobre USB Serial FTDI (`RawStream`) ou UDP IPv4 (`Checksum16Header`).
- **Autenticação & Autorização:** Conexão física direta USB VCP (`VID_0403`, `PID_6001`/`6010`/`6015`, baud `921600 8N1`, `DTR = 1`, `RTS = 1`) ou UDP portas locais `40200` -> dispositivo `50200`. Ações de escrita e movimento passam por `write_register_verified` e `confirmed_by_operator: true`.
- **Fragmentação & Framing:** Upload de job dividido via `chunk_payload` com tamanho máximo de chunk **`1024` bytes** (`DEFAULT_CHUNK_SIZE`).

#### Esquema de Transformação Wire (`WireProfile::PhSoft34`)
| Campo / Etapa | Direção | Fórmula Exata | Restrição | Descrição |
| :--- | :--- | :--- | :--- | :--- |
| Encode byte `b` | Host -> Placa | `(swap_bit3_bit4(b) ^ 0x34).wrapping_add(2)` | `RawStream` em USB; `+ Checksum16Header` em UDP | Ofuscação validada ao vivo na porta `COM5` |
| Decode byte `w` | Placa -> Host | `swap_bit3_bit4(w.wrapping_sub(2) ^ 0x34)` | Validação de 7-bit nos campos `u14`/`u32` (`MSB == 0`) | Decodificação determinística sem perda |
| `Checksum16Header` | UDP bidirecional | Soma de 16 bits big-endian nos 2 bytes iniciais + payload | Obrigatório apenas em UDP; proibido em USB FTDI | Detecta corrupção de datagrama (`LaserError::ChecksumMismatch`) |

#### Exemplo Real Verificado na `COM5` (Vetor Ouro)
```text
Leitura do registrador 0x0200 (Status/Estado):
  TX raw  : DA 00 04 00
  TX wire : F0 36 32 36
  RX wire : F0 37 32 36 36 36 24 36 36
  RX raw  : DA 01 04 00 00 00 0E 00 00  -> Reg 0x0200 = 0x00038000
```

#### Matriz Completa de Erros (`bw_protocol::LaserError`)
| Código / Variante `LaserError` | Condição Exata de Ocorrência | Mensagem Emitida | Ação Esperada do Cliente |
| :--- | :--- | :--- | :--- |
| `NoDevice` | Nenhum adaptador FTDI ou alvo UDP encontrado | `no compatible laser controller device found` | Informar operador e sugerir `Scan` USB ou IP UDP |
| `PortOccupied(port)` | Porta serial já aberta por outro processo (ex.: `LaserSoft`) | `serial port '<port>' is occupied by another process` | Fechar software concorrente e reconectar |
| `DeviceBusy` | Placa executando trabalho ativo no registrador de estado | `controller is busy executing a job` | Aguardar término ou enviar `Stop` explícito |
| `Timeout` | Sem resposta dentro de `timeout_ms` (`DEFAULT_TIMEOUT_MS`) | `communication timeout waiting for controller response` | Verificar cabo USB/rede ou framing configurado |
| `ChecksumMismatch` | Checksum16 recebido no UDP diverge do calculado | `checksum mismatch: expected 0xXXXX, got 0xYYYY` | Retentar pacote ou verificar integridade de rede |
| `InsufficientMemory` | Memória interna da controladora sem espaço para o trabalho | `controller internal memory is full` | Listar e excluir documentos antigos na placa |
| `DuplicateDeviceAddress(ip)` | IP cadastrado em duplicidade no `DeviceManager` | `duplicate device address '<ip>' already registered` | Selecionar perfil existente ou informar IP distinto |
| `LocalIpCollision(ip)` | IP local configurado idêntico ao IP da máquina laser | `device IP '<ip>' cannot match local interface IP` | Corrigir `UdpConfig` antes do bind |
| `InvalidParameter(msg)` | Valor fora de faixa (`u14 > 0x3FFF`, registrador `ReadOnly` em escrita, eixo inválido) | `invalid parameter: <msg>` | Corrigir parâmetro antes de reenviar |
| `FilenameTooLong` | Nome do job ultrapassa o limite de bytes suportado pela placa | `controller filename '<actual>' bytes exceeds limit of <max> bytes` | Usar nome ASCII curto (ex.: truncado até 8 chars no download) |
| `UnclosedShapeInEngrave` | Camada em modo `Engrave` possui caminho vetorial aberto | `engrave layer cannot contain unclosed vector shapes` | Fechar contorno ou alterar camada para `Cut` |
| `NotConnected` | Operação solicitada com `LaserSession` desconectada | `controller session is not connected` | Executar `machine_connect_readonly` antes |
| `MachineLocked { period }` | Controladora bloqueada por período comercial | `machine locked by commercial period <period>` | Exibir aviso ao operador com código do período |

### 6.2 Contrato 2: Orquestração `bw-app::AppState` e IPC Tauri (`beeworks-desktop`)
- **Tipo:** Chamadas Rust síncronas em `&mut AppState` (`beeworks-native`) e 105 comandos `#[tauri::command]` em `Mutex<AppState>` ([commands.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src-tauri/src/commands.rs)).
- **Principais Famílias de Contrato:**
  - **Workspace & Documento:** `get_workspace`, `create_tab`, `switch_tab`, `close_tab`, `new_document`, `set_bed_size`, `save_project_bw`, `load_project_bw`, `save_project_bw_to_path`, `load_project_bw_from_path`, `list_recent_files`.
  - **Criação & Edição CAD:** `add_rectangle`, `add_rect_3_points`, `add_ellipse`, `add_ellipse_mode`, `add_ellipse_3_points`, `add_polygon`, `add_star_polygon`, `add_spiral`, `add_common_shape`, `add_graph_paper`, `add_table_grid`, `add_impact`, `add_line`, `add_bezier_path`, `add_freehand_path`, `add_freehand_strokes` (via `AppState`), `add_vector_text`, `transform_selection`, `set_selection_bounds`, `mirror_selection`, `align_selection`, `distribute_selection`, `boolean_selection`, `offset_selection`, `offset_copies_selection`, `apply_corner_radius`, `apply_corner_radii_4`, `convert_to_curves`, `commit_node_edit`, `node_topology_op`, `move_nodes_batch`, `fillet_entity_corners`, `auto_boundary_selection`, `toggle_construction`.
  - **Esboço Paramétrico & Cotas:** `create_or_open_sketch`, `close_sketch`, `add_sketch_line`, `add_sketch_circle`, `add_sketch_constraint`, `add_smart_dimension`, `edit_dimension_expression`, `upsert_canvas_dimension`, `move_canvas_dimension`, `delete_canvas_dimension`, `upsert_global_var`, `delete_global_var`, `apply_quick_constraint`.
  - **Importação, Exportação & CAM:** `import_bytes_doc`, `import_file_doc`, `export_document`, `export_document_to_path`, `run_cam_plan`, `auto_fix_geometry`, `compile_current_job`, `update_raster_pipeline`.
  - **Máquina & Diagnóstico:** `scan_serial_ports`, `probe_hardware`, `calc_pulse_calibration`, `calc_rotary_calibration`, `machine_connect_readonly`, `machine_disconnect`, `machine_status`, `machine_capture_backup`, `machine_diff_backup`, `machine_write_register_safe`, `machine_execute_guarded`, `machine_list_internal_docs`, `machine_delete_internal_doc`.

#### Exemplo Completo de Contrato (`AddFreehandStrokesReq` + `GuardedMachineActionReq`)
```json
{
  "segments": [
    [[{ "x": 10.0, "y": 10.0 }, { "x": 25.0, "y": 12.5 }, { "x": 40.0, "y": 10.0 }], false],
    [[{ "x": 40.0, "y": 10.0 }, { "x": 40.0, "y": 35.0 }], true]
  ],
  "smooth_tol_mm": 0.35,
  "closed": false,
  "pen_index": 0
}
```
```json
{
  "action": "download",
  "axis": null,
  "delta_mm": null,
  "doc_name": "PECABOX",
  "confirmed_by_operator": true
}
```
Resposta esperada de sucesso na UI/IPC: `Result<WorkspaceSnapshot, String>` com `entities` atualizadas e `can_undo: true`, ou `Result<MachineStatusDto, String>` com `wire_log` preenchido; em erro de validação ou segurança (`confirmed_by_operator == false` para movimento/disparo físico), retorna `Err(String)` legível exibido como toast de alerta `#F59E0B`.

### 6.3 Contrato 3: Binário CLI `beeworks-cli` (`bw-cli/src/main.rs`)
- **Tipo:** CLI `clap v4` com 13 subcomandos e código de saída `0` em sucesso ou `!= 0` em falha de transporte/arquivo/validação.

| Subcomando | Flags Obrigatórias / Principais | Modo HW | Função Exata |
| :--- | :--- | :--- | :--- |
| `scan` | Nenhuma | Somente Leitura | Lista portas COM destacando adaptadores FTDI (`VID_0403`) |
| `probe` | `--usb <PORT>` ou `--udp <IP>`, `--cmd <card-info\|status\|list-docs>`, `--profile` | Somente Leitura | Sonda cartão, status ou memória interna |
| `info` | `--usb <PORT>` ou `--udp <IP>`, `--profile`, `--baud` | Somente Leitura | Lê registradores crus de cartão/estado |
| `telemetry` | `--usb <PORT>` ou `--udp <IP>`, `--profile` | Somente Leitura | Lê identidade (`968869`) e posição `X/Y/Z` em `mm` |
| `dump-params` | `--usb` / `--udp`, `--out <FILE>` | Somente Leitura | Captura snapshot JSON completo dos registradores |
| `diff-params` | `<BEFORE_JSON> <AFTER_JSON>` | Offline | Compara dois snapshots JSON mostrando alterações |
| `cal-pulse` | `--expected-mm <F64> --measured-mm <F64> --current-um <F64>` | Offline | Calcula novo `um/pulse` ajustado |
| `cal-rotary` | Parâmetros mecânicos do eixo rotativo | Offline | Calcula pulsos por volta e passo rotativo |
| `import` | `<FILE> [--center]` | Offline | Importa SVG/DXF/PLT/PDF/AI/EPS/CDR/Raster e imprime `ImportReport` |
| `cad-demo` | Nenhuma | Offline | Executa booleanas `Weld`/`Trim`, `Kerf(+0.15mm)`, alinhamento `P`, snap e Undo/Redo |
| `cam-plan` | `<FILE> [--kerf-mm <F64>] [--lead <none\|line\|arc>]` | Offline | Roda auditoria, otimização, simulação e compila pacotes `PhSoft34` |
| `cam-demo` | Nenhuma | Offline | Demonstra In-to-Out (`hole_id=2` antes `outer_id=1`) e `Compile` <= 1024 B |
| `udp-echo-test` | Nenhuma | Offline Loopback | Valida roundtrip UDP com `Checksum16Header` + `PhSoft34` |

#### Matriz de Erros de Importação (`bw_import::ImportError`)
| Variante `ImportError` | Condição Exata de Ocorrência | Ação Esperada do Consumidor |
| :--- | :--- | :--- |
| `UnsupportedFormat(ext)` | Extensão não pertence a SVG/DXF/PLT/PDF/AI/EPS/CDR/Raster | Rejeitar arquivo com toast informativo |
| `ParseError(msg)` | XML/DXF/HPGL/PDF sintaticamente inválido | Abortar importação sem alterar o `Document` ativo |
| `ExternalToolMissing { tool, formats, install_hint }` | Conversão de `.CDR`/`.EPS` sem `Inkscape`/`Ghostscript` no `PATH` | Retornar erro tipado sem pânico exibindo `install_hint` |
| `ExternalToolFailed { tool, message }` | Subprocesso externo retornou código `!= 0` | Exibir stderr capturado ao usuário |
| `Cad(CadError)` | Geometria resultante inválida no domínio `bw-cad` | Propagar erro de validação geométrica |
| `Io(std::io::Error)` | Arquivo inexistente ou sem permissão de leitura | Abortar com mensagem de sistema de arquivos |

---

## 7. Fluxos de Execução Passo a Passo e Lógica de Negócio

### 7.1 Diagrama de Sequência (Criação em Canvas -> Commit Atômico -> Compilação CAM -> Worker de Máquina)
```mermaid
sequenceDiagram
    autonumber
    actor Op as Operador
    participant UI as Canvas / Dispatcher de ferramentas (beeworks-native)
    participant App as AppState (bw-app)
    participant Cad as bw-cad (Document + History)
    participant Cam as bw-cam (Plan + Compiler)
    participant Wrk as MachineWorkerHandle
    participant Ctrl as Controladora (COM5 FTDI / UDP)

    Op->>UI: Arrasta/clica com ferramenta ativa (ex. Pen)
    UI->>UI: Atualiza CanvasInteraction (prévia transitória 60 FPS)
    Op->>UI: Solta mouse / pressiona Esc / duplo clique
    UI->>App: add_bezier_path / add_freehand_strokes / commit_node_edit
    App->>Cad: Aplica mutação + grava 1 checkpoint em CommandHistory
    Cad-->>UI: Entidade criada e FlattenCacheEntry invalidado
    Op->>UI: Clica "Simular CAM" ou "Download"
    UI->>App: build_cam_plan(CheckConfig, OptimizeConfig)
    App->>Cam: check_document -> In-to-Out + 2-Opt -> compile_to_phsoft
    Cam-->>App: CamPlan + Vec&lt;Vec&lt;u8&gt;&gt; (chunks &lt;= 1024 B)
    App-->>UI: Exibe métricas (tempo, custo, defeitos)
    Op->>UI: Confirma "Download" (confirmed_by_operator = true)
    UI->>Wrk: Envia MachineTask::ExecuteGuarded(doc_snapshot)
    Wrk->>Ctrl: Envia PARAMDL Phase 1 + chunks PhSoft34
    Ctrl-->>Wrk: ACK / RegisterReply
    Wrk-->>UI: MachineWorkerResponse + ctx.request_repaint()
```

### 7.2 Diagramas de Estados (`CanvasInteraction` e `MachineLifecycleState`)
```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> DrawingBezier: click_ou_drag_em_Bezier_ou_Pen
    DrawingBezier --> DrawingBezier: click_novo_no / drag_alca / teclas_C_S_Backspace
    DrawingBezier --> Idle: fechar_no_inicio / duplo_clique / Esc_salva_aberta
    Idle --> DrawingFreehand: drag_em_Freehand
    DrawingFreehand --> DrawingFreehand: mouseMove / Shift_backtrack / Tab_reta
    DrawingFreehand --> Idle: soltar_mouse_commit_unico
    Idle --> DraggingSelection: arrasto_Pick_acima_limiar
    DraggingSelection --> Idle: mouseUp_1_transform_checkpoint
```

```mermaid
stateDiagram-v2
    [*] --> Disconnected
    Disconnected --> ConnectedReadOnly: machine_connect_readonly_OK
    ConnectedReadOnly --> ArmedConfirmed: operador_confirma_acao_guardada
    ArmedConfirmed --> Executing: envia_Start_Jog_ou_Download
    Executing --> ConnectedReadOnly: job_concluido_ou_Stop
    ConnectedReadOnly --> Error: timeout_ou_checksum_invalido
    Executing --> Error: falha_transporte_ou_DeviceBusy
    Error --> Disconnected: machine_disconnect
```

### 7.3 Execução Passo a Passo (Ponta a Ponta — Fluxo de Curvas Fase 03)
1. **Passo 1 — Interceptação de Atalhos em Voo (`app.rs` & `curves.rs#poll_in_flight_keys`):** enquanto `ui_state.interaction` estiver em `DrawingBezier` ou `DrawingFreehand`, `app.rs` bloqueia atalhos globais de letra única (`C`, `S`, `P`, `L`, `R`, `B`, `F`) e bloqueia deleção por `Backspace`, redirecionando `C` (cúspide), `S` (`Smooth`/`Symmetrical`), `Backspace` (desfaz último nó) e `Tab` (`Freehand` curvo/reto) diretamente para `curves::poll_in_flight_keys`.
2. **Passo 2 — Snap Magnético & Restrição (`tools/mod.rs#apply_magnetic_snap` + `curves.rs#pen_constrain_point`):** `canvas.rs` converte a posição do ponteiro para milímetros (`screen_to_world`), aplica snap magnético (`Endpoint`, `Midpoint`, `Center`, `Edge`, `Grid`, `Guide`, `BedOrigin`) e, na ferramenta `Pen` com `Ctrl` pressionado, trava o ângulo do vetor em múltiplos de `15°`.
3. **Passo 3 — Diferenciação `Bezier` vs `Pen` (`curves.rs#handle_bezier_or_pen_click` e `draw_overlay`):**
   - Em `Bezier`: move o cursor sem prévia elástica ligada ao ponteiro; clique coloca canto e arraste puxa alças tangentes (`Alt` quebra simetria para `Cusp`).
   - Em `Pen`: desenha em tempo real a curva Bézier prevista em ciano `#38BDF8` (`1.8 px`) com HUD de comprimento e ângulo; clicar sobre o último nó recém-arrastado recolhe `handle_out` virando canto vivo; no modo `Idle` com `Auto +/- Nó`, detecta pontas abertas primeiro (`find_open_bezier_endpoint`), nós internos depois (`PenHoverHit::DeleteNode` com ícone `−`) e segmentos por último (`PenHoverHit::InsertOnSeg` com ícone `+`).
4. **Passo 4 — Preservação de Curvas Abertas (`ui_state.rs#preserve_active_bezier_draft` & `curves.rs#flush_pending_bezier`):** ao pressionar `Esc` ou trocar de ferramenta no meio do traçado de `Bezier`/`Pen` com `>= 2` nós, a curva aberta é automaticamente salva como entidade real no `Document` (em `CommandHistory`) e pode ser retomada continuamente clicando em uma de suas pontas abertas.
5. **Passo 5 — Ajuste Cúbico e Backtrack no `Freehand` (`bw-cad/nodes.rs` & `bw-app/state.rs`):** enquanto `Shift` estiver pressionado durante o arrasto livre, `backtrack_trim_polyline` varre até os últimos 32 pontos removendo o trecho percorrido de volta; ao soltar o mouse, `fit_freehand_strokes_with_corners` converte trechos livres com `auto_reduce_polyline_to_cubic_beziers` na tolerância configurada e trechos retos em segmentos lineares num único commit atômico.

### 7.4 Catálogo de Regras de Negócio e Invariantes
| ID | Regra de Negócio / Invariante | Condição / Fórmula Exata | Exceção / Falha | Onde Está Implementada |
| :--- | :--- | :--- | :--- | :--- |
| `RN-01` | **ZERO VERMELHO Absoluto** | Proibido qualquer token com `r > 170 && g < 80 && b < 80`; cores vermelhas importadas redirecionadas para `pen 0` (`#F5B800`) | Falha em testes automatizados e `check:zero-red` | [palette.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/palette.rs), [theme.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/theme.rs) |
| `RN-02` | **Framing Estrito por Transporte** | USB Serial FTDI usa `FramingMode::RawStream`; UDP usa `FramingMode::Checksum16Header` (2 bytes big-endian + payload) | Misturar framing causa erro de protocolo ou `ChecksumMismatch` | [bw-comm/src/serial.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-comm/src/serial.rs), [bw-comm/src/udp.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-comm/src/udp.rs) |
| `RN-03` | **Sinal de Kerf em `cavalier_contours`** | Em polilinha CCW (`area() >= 0.0`), `delta_mm > 0` expande via `parallel_offset(-delta_mm)` e `delta_mm < 0` contrai | Inversão de sinal encolheria peças externas | [bw-cad/src/ops.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/ops.rs) |
| `RN-04` | **Hierarquia CAM *In-to-Out + 2-Opt*** | Ordenação particionada estritamente por `(layer_order, Reverse(nesting_depth))`; `2-Opt` nunca cruza partições de profundidade | Quebrar partição faria contorno externo cair antes do furo | [bw-cam/src/optimize.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/optimize.rs) |
| `RN-05` | **Exclusão de Construção no CAM** | Entidades com `is_construction == true` ou camada com `is_output == false` não geram disparo laser (`Work`) | — | [bw-cam/src/optimize.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/optimize.rs) |
| `RN-06` | **Engrave Requer Contorno Fechado** | Camada `WorkMode::Engrave` rejeita polilinhas/formas vetoriais abertas | Retorna `LaserError::UnclosedShapeInEngrave` ou `IssueSeverity::Error` | [bw-cam/src/check.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/check.rs) |
| `RN-07` | **Escala e Chunking do Controlador** | Coordenadas em `µm / 1000.0 = mm`; upload particionado em pacotes de no máximo `1024` bytes | Exceder `1024` bytes viola buffer da controladora | [bw-protocol/src/frame.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/frame.rs), [bw-protocol/src/telemetry.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-protocol/src/telemetry.rs) |
| `RN-08` | **Proteção de Escrita e Disparo Físico** | Operações de leitura são livres; escrita verifica `AccessMode::ReadWrite` com readback (`write_register_verified`) e movimento/disparo exigem `confirmed_by_operator == true` | Erro imediato sem enviar comando à placa | [bw-comm/src/manager.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-comm/src/manager.rs), [bw-app/src/state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-app/src/state.rs) |
| `RN-09` | **Deleção em Cascata de Cotas Vinculadas** | Ao deletar entidade em `delete_entities`, todas as `CanvasDimension` vinculadas ao seu ID são removidas na mesma transação | Deixaria cotas órfãs na tela | [bw-app/src/state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-app/src/state.rs) |
| `RN-10` | **Guias Não-Bloqueantes com Nudge** | Linhas-guia nunca interceptam seleção/desenho quando ferramentas de criação estão ativas; podem ser selecionadas no `Select` e movidas por setas | Bloquearia criação de nós próximos a guias | [beeworks-native/src/ui/canvas.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/canvas.rs), [app.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/app.rs) |

### 7.5 Concorrência, Threading e Fronteiras Transacionais
- **`beeworks-native`:** loop single-thread na UI `eframe` detém posse exclusiva de `BeeWorksNativeApp` (`app: AppState`, `ui_state: UiState`) evitando qualquer `RwLock`/`Mutex` na renderização (o bug antigo de deadlock com `Enter` foi eliminado e coberto por `enter_on_canvas_opens_quick_nudge_without_deadlock_and_sets_single_xy_step`). A comunicação física com a controladora roda em thread dedicada (`beeworks-machine-worker`) recebendo snapshot (`Box<(Document, Option<CamPlan>)>`) por `mpsc` e devolvendo `MachineSyncPayload` com `ctx.request_repaint()`.
- **`beeworks-desktop`:** utiliza `tauri::State<'_, Mutex<AppState>>` em [commands.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src-tauri/src/commands.rs) com tratamento de lock via `.map_err(|_| "Estado interno bloqueado".to_string())`.
- **Undo/Redo Transacional:** cada operação em `AppState` executa a mutação no `Document` da aba ativa e grava 1 único registro no `CommandHistory`, garantindo rollback instantâneo por `Ctrl+Z` e avanço por `Ctrl+Shift+Z` / `Ctrl+Y`.

---

## 8. Casos de Borda, Modos de Falha e Resiliência (FMEA)

| ID | Cenário / Falha / Caso de Borda | Causa Raiz | Detecção | Impacto | Mitigação no Código | Retry / Timeout / Fallback | Recuperação / Compensação |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `FMEA-01` | Porta serial `COM5` ocupada ou desconectada | Outro processo abriu a porta ou cabo FTDI removido | `FtdiSerialTransport::open` retorna `LaserError::PortOccupied` / `NoDevice` | Operação de máquina indisponível; canvas CAD continua normal | Isolamento na thread `MachineWorkerHandle` + estado `Disconnected`/`Error` | Sem retry automático cego; timeout explícito `DEFAULT_TIMEOUT_MS` | Operador fecha software concorrente e reconecta ou ativa `simulate_offline` |
| `FMEA-02` | Colisão de IP UDP ou pacote corrompido em rede | IP local igual ao do equipamento ou ruído UDP | `UdpConfig::lasersoft_default` (`LocalIpCollision`) ou `ChecksumMismatch` | Recusa abertura de socket ou descarta pacote inválido | Validação pré-bind + cabeçalho 16-bit checksum | Timeout por pacote no `UdpNetworkTransport` | Reconfigurar IP no modal de máquina e tentar `Probe` novamente |
| `FMEA-03` | Tentativa de escrita em registrador somente leitura da placa | Bug de chamada ou entrada manual do operador | `write_register_verified` verifica `RegisterDef.access == AccessMode::ReadOnly` | Previne alteração ou travamento indevido de firmware | Bloqueio antes da transmissão + readback obrigatório após escrita | Sem retry em `InvalidParameter` | Exibir erro claro ao operador; hardware permanece intacto |
| `FMEA-04` | Importação de `.CDR` ou `.EPS` sem `Inkscape`/`Ghostscript` instalado | Ferramenta CLI opcional ausente no sistema | `bw-import::external` não encontra executável | Formato externo específico não convertido | Retorna `ImportError::ExternalToolMissing` com instrução de instalação | Sem pânico; fallback de `.AI` tenta PDF/EPS interno antes | Operador instala ferramenta opcional ou exporta para `.SVG`/`.DXF` |
| `FMEA-05` | Contorno aberto ou microssegmento em camada `Engrave` | Desenho importado ou traço incompleto | `bw-cam::check_document` detecta `UnclosedShape` / microsegmento / duplicata | Risco de gravação falha ou queima dupla | `blocking_error_count > 0` bloqueia ou alerta + botão `AutoFix` (`auto_fix_minimal_entities`) | Correção determinística offline antes do compile | Operador aciona `AutoFix` ou fecha o contorno na `Shape Tool (F10)` |
| `FMEA-06` | Troca de ferramenta ou `Esc` com curva `Bezier`/`Pen` aberta no meio do desenho | Usuário alterna para `Select`/`Zoom` ou pressiona `Esc` | Checagem em `app.rs::ui()` e `handle_shortcuts(Key::Escape)` | Sem proteção, o rascunho de vários nós seria descartado | `preserve_active_bezier_draft()` + `flush_pending_bezier()` gravam curva aberta automaticamente | Commit único no `CommandHistory` | Retomada contínua clicando em qualquer extremidade aberta da curva |
| `FMEA-07` | Backtrack `Freehand` com movimento rápido do mouse | Usuário volta rapidamente com `Shift` apagando além do índice inicial | `backtrack_trim_polyline` | Poderia esvaziar inteiramente o vetor e gerar `NaN`/panic | Limita varredura aos últimos 32 pontos mantendo sempre a âncora `pts[0]` intacta | Preserva no mínimo 1 ponto enquanto o arrasto continua | Traçado continua normalmente a partir do último ponto preservado |
| `FMEA-08` | Seleção múltipla com parâmetros mistos (ex.: larguras ou raios diferentes) | Seleção de 2+ objetos com propriedades heterogêneas | `PartialDataSource` em `ui_state.rs` | Aplicar um valor acidentalmente sobrescreveria todos os objetos | Exibe `"—"` na `PropertyBar` e só aplica quando o operador edita e confirma | Validação numérica estrita (`range` e `numeric_expr_parser`) | `Ctrl+Z` desfaz eventual alteração aplicada em lote |

---

## 9. Integração Frontend, UX e Estado de Interface

### 9.1 Árvore de Componentes, Rotas e Fluxo de Estado
O ecossistema conta com duas cascas de UI compartilhando o mesmo núcleo `bw-app`:

1. **Interface Principal Nativa GPU (`beeworks-native/src/`) — foco das Fases 01–12:**
   - **Tela de Boas-Vindas (`ui/welcome.rs`):** listagem de projetos recentes fixados, criação rápida de arquivo em branco com presets de mesa e atalhos de importação.
   - **Shell Principal (`app.rs`):**
     - **Menu Superior + Barra Padrão (`ui/bars.rs`):** Arquivo, Editar, Exibir, Objeto, Processo/CAM, Máquina, Ajuda, alternador de Tema Claro/Escuro, zoom %, botões de grade/réguas/guias/cotas e menu de `Snap`.
     - **Barra de Propriedades (`ui/bars.rs#show_property_bar`):** contextual ao `active_tool` e à seleção atual via `PartialDataSource` (`"—"` para valores mistos); na Fase 03 exibe controles de `Bezier`, `Pen` (`Auto +/- Nó`, `Cúspide`, `Simétrico`, `Desfazer Nó`, `Finalizar`), `Freehand` (`Suavidade 0.15..=2.50 mm`, `Auto-Fechar`) e `Linha 2 Pontos`.
     - **Caixa de Ferramentas Lateral (`ui/toolbar.rs` + `ui/icons.rs`):** ícones vetoriais *pixel-snapped* com grupos *flyout* (ex.: `Bezier` + `Pen`, `Rect` + `Rect3Pt`, `Ellipse` + `Ellipse3Pt`, `Polygon` + `Star` + `Spiral` + `CommonShape` + `Impact` + `GraphPaper`).
     - **Canvas Interativo (`ui/canvas.rs`):** réguas milimétricas com criação de guias por arraste, grade configurável, viewport vetorial com `FlattenCacheEntry`, HUD numérico próximo ao cursor (`draw_live_hud`) e overlays de ferramentas.
     - **Dock Direito (`ui/right_dock.rs`) + Paleta Vertical (`ui/palette.rs`) + Barra de Status:** dock compacto (`268 px`) colapsável em faixa estreita vertical estilo Corel com abas **Laser**, **Objetos** e **Alinhar**.
     - **Modais (`ui/modals.rs`):** edição de parâmetros de camada, variáveis paramétricas `fx`, diálogo de máquina/diagnóstico, atalhos (`F1`) e exportação.

2. **Interface Tauri + React (`beeworks-desktop/src/`):**
   - `App.tsx` gerencia snapshot retornado de `bridge/api.ts` (chamadas IPC a `src-tauri/commands.rs`), renderiza `VectorCanvas.tsx`, `Toolbar.tsx`, `PropertyBar.tsx`, `RightDock.tsx`, `WelcomeView.tsx` e modais auxiliares (`MachineModal.tsx`, `LayerEditModal.tsx`, `ArrayModal.tsx`, `ExportModal.tsx`), estilizados por `tokens.css` e `app.css` auditados pelo script `check-zero-red.mjs`.

### 9.2 Matriz de Estados da Interface
| Estado | Gatilho | Comportamento Visual | Ações Disponíveis ao Usuário | Arquivo / Componente |
| :--- | :--- | :--- | :--- | :--- |
| `Loading / Busy` | Conexão/Download na thread `MachineWorkerHandle` (`worker.busy == true`) | Indicador de atividade na barra/dock de máquina sem travar edição no canvas | Continuar desenhando ou cancelar operação quando permitido | [machine_worker.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/machine_worker.rs), [right_dock.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/right_dock.rs) |
| `Empty` | Tela inicial ou documento sem entidades | Tela `Início` limpa ou mesa em branco com origem/grade e CTA de ferramentas | Criar novo projeto, importar arquivo ou desenhar forma | [welcome.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/welcome.rs), [canvas.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/canvas.rs) |
| `Success` | Commit CAD, geração de `CamPlan` ou resposta OK da placa | Geometria renderizada, toast informativo/teal `#2DD4BF` e atualização da barra/objetos | Editar nós, simular CAM, exportar ou enviar para máquina | [app.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/app.rs), [bars.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/bars.rs) |
| `Partial Error` | `check_document` aponta avisos/erros ou seleção mista (`"—"`) | Contador `Defeitos (N)` destacado em âmbar `#F59E0B` e campos mistos exibindo `"—"` | Executar `AutoFix`, corrigir nó aberto ou digitar novo valor na barra | [bars.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/bars.rs), [right_dock.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/right_dock.rs) |
| `Fatal Error` | Falha de IO, importação corrompida ou erro de transporte | Toast de alerta `#F59E0B` e `MachineLifecycleState::Error` mantendo documento salvo em memória | Ler detalhe do erro, desconectar placa ou reabrir arquivo | [app.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/app.rs), [modals.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/modals.rs) |
| `Offline / Modo Seguro` | Controladora não conectada ou modo simulação ativo | Badge `Controladora Offline` / `Modo Seguro` na `StatusBar` e dock direito | Operar integralmente o CAD, importação, simulação CAM e calibração offline | [right_dock.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/right_dock.rs), [bars.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-native/src/ui/bars.rs) |
| `Permissão Negada / Guardado` | Disparo/movimento físico ou escrita em registrador `ReadOnly` | Ação física bloqueada sem confirmação explícita (`confirmed_by_operator`) | Confirmar ação no diálogo de segurança ou permanecer em leitura | [bw-app/src/state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-app/src/state.rs) |

### 9.3 Validação Client-Side, Acessibilidade, Teclado e Dual Tema
- **Expressões e Limites:** `numeric_expr_parser` em `ui/bars.rs` aceita vírgula decimal PT-BR, unidades (`mm`, `cm`, `in`) e expressões aritméticas diretas (`+`, `-`, `*`, `/`) antes de aplicar transformações via `bw-app`, prevenindo `NaN` ou dimensões `<= 0`.
- **Acessibilidade e Teclado:** suporte `accesskit` habilitado em `eframe`; navegação integral por atalhos CorelDRAW (`V` Selecionar, `F10`/`N` Forma/Nós, `Z`/`F2`/`F3`/`F4`/`Shift+F2`/`Shift+F4` Zoom, `H`/`Space` Pan, `B` Bézier, `F5`/`F` Mão Livre, `L` Linha, `F6`/`R` Retângulo, `F7`/`O`/`E` Elipse, `Y` Polígono, `A` Espiral, `G` Papel Gráfico, `F8`/`T` Texto, `D` Cota Inteligente, `M` Medição, `P`/`L`/`R`/`T`/`B`/`C`/`E` Alinhamento em repouso, `Ctrl+0..9` grupos de seleção).
- **Dual Tema ZERO-RED:** alternância em runtime entre `DARK_PALETTE` (obsidiana/grafite `#0D0E10`–`#1E2127` com acento ouro `#F5B800`) e `LIGHT_PALETTE` (superfícies claras `#EAEDF2`/`#FFFFFF` com texto `#181B22` e ouro `#E09E00`).

---

## 10. Configuração, Variáveis de Ambiente, Secrets e Feature Flags

### 10.1 Variáveis de Ambiente e Constantes Operacionais
| Nome Exato | Tipo | Obrigatória | Default | Validação | Secret? | Ambientes | Comportamento se Ausente/Inválida |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `RUST_LOG` | `string` (`EnvFilter`) | `Não` | Padrão `tracing_subscriber` | Filtragem padrão `EnvFilter` em `bw-cli` | `Não` | `dev, cli` | Usa nível padrão de console sem falha |
| `PATH` (`%USERPROFILE%\.cargo\bin`) | `string` | `Sim` (build/verify) | Injetado por [verify.ps1](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/scripts/verify.ps1) | Verificado via `Test-Path` | `Não` | `dev, ci` | Sem `cargo`/`clippy` no `PATH`, scripts de verificação falham imediatamente |
| `FTDI_BAUD_RATE` | `u32` (constante) | `Sim` | `921600` (`8N1`, `DTR=1`, `RTS=1`) | Compilado em `bw-comm` | `Não` | `prod, hw` | Taxa fixa da controladora `LC-980S`; alteração incorreta gera `Timeout` |
| `DEFAULT_LOCAL_UDP_PORT` / `DEFAULT_DEVICE_UDP_PORT` | `u16` (constantes) | `Sim` | `40200` / `50200` | Sobrescrita via `UdpConfig` | `Não` | `prod, hw` | Bind local e porta destino UDP; colisão de IP rejeitada antes do socket |
| `DEFAULT_CHUNK_SIZE` | `usize` (constante) | `Sim` | `1024` bytes | Validado em `bw-protocol::frame` | `Não` | `all` | Limite máximo por pacote de upload para controladora |
| `dark_theme` (`UiState`) | `bool` | `Não` | Definido em `UiState::default()` | Alternável em runtime | `Não` | `desktop` | Aplica `DARK_PALETTE` ou `LIGHT_PALETTE` sem reiniciar app |

### 10.2 Flags / Switches de Comportamento em Runtime e Cargo Config
| Flag / Chave | Default | Critério de Ativação | Escopo | Plano de Remoção / Evolução |
| :--- | :--- | :--- | :--- | :--- |
| `simulate_offline` (`MachineConnectReq`) | `false` | Operador seleciona conexão simulada offline no dock/modal | `bw-app` / `beeworks-native` | Permanente para testes offline e treinamento sem hardware |
| `pen_auto_add_del` (`ToolCreationSettings`) | `true` | Toggle `Auto +/- Nó` na Barra de Propriedades da `Pen` | `beeworks-native` | Permanente como opção da ferramenta `Pen` |
| `freehand_auto_close` (`ToolCreationSettings`) | `true` | Toggle `Auto-Fechar` na Barra de Propriedades da `Freehand` | `beeworks-native` | Permanente como opção da ferramenta `Freehand` |
| `[profile.release]` em `Cargo.toml` | `opt-level="z"`, `lto=true`, `codegen-units=1`, `strip=true` | `cargo build --release` | Workspace Cargo | Otimização permanente de binário final `beeworks-native.exe` |

---

## 11. Segurança, Controle de Acesso, Privacidade e Conformidade

### 11.1 Modelo de Ameaças e Superfície de Ataque
O BeeWorks opera como aplicação **desktop local e CLI de manufatura industrial** (sem servidor HTTP multi-tenant exposto na rede pública). A superfície de risco concentra-se em **segurança física do equipamento laser** (movimento de eixos e disparo de feixe), integridade de arquivos locais importados e proteção de propriedades intelectuais de referência:

- **Prevenção de Disparo/Movimento Acidental:** comandos físicos de máquina (`Start`, `Stop`, `Jog`, `Origin`, `Datum`, `Download`, `DeleteInternalDoc`) exigem passagem explícita por `machine_execute_guarded` com `confirmed_by_operator: true` e bloqueiam qualquer ação se a confirmação estiver ausente (`worker_connects_offline_guards_physical_ops_and_downloads_job`).
- **Proteção de Firmware/Registradores:** `write_register_verified` em `bw-comm` bloqueia escrita em qualquer registrador marcado `AccessMode::ReadOnly` em `REGISTER_CATALOG` e executa leitura de confirmação (*readback*) após escritas autorizadas.
- **Blindagem contra Pânico em Entradas Externas:** parsers de `bw-import` (`SVG`, `DXF`, `PLT`, `PDF/AI`, `EPS`, `Raster`) e `bw-cad::nodes` tratam arquivos malformados, ausência de ferramentas externas (`ExternalToolMissing`) e geometrias degeneradas sem `.unwrap()` no caminho interativo.
- **Sanitização de Nomes na Controladora:** nomes enviados no cabeçalho `PARAMDL` são sanitizados e validados quanto ao limite de bytes (`LaserError::FilenameTooLong`, ex.: até `8` caracteres no fluxo compatível `WorkProcess`).
- **Proteção de Pastas de Referência (`AGENTS.md`):** os diretórios `LaserSoft-V7.22.20/`, `re_software/` e `id-visual/` são estritamente **somente leitura** e não podem ser alterados por código de runtime ou agentes.

### 11.2 Matriz de Modos de Operação e Segurança de Máquina
| Perfil / Estado (`MachineLifecycleState`) | Ação / Recurso | Condição de Segurança Exigida | Regra Aplicada em |
| :--- | :--- | :--- | :--- |
| `Disconnected` | Edição CAD, Import/Export, `CamPlan`, `Simular` | Offline sem I/O físico | [bw-app/src/state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-app/src/state.rs) |
| `ConnectedReadOnly` | `Scan`, `Probe`, `Info`, `Telemetry`, `DumpParams`, backup de parâmetros | Nenhuma escrita ou disparo permitido | [bw-comm/src/manager.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-comm/src/manager.rs) |
| `ArmedConfirmed` / `Executing` | `write_register_verified`, `Download`, `Jog`, `StartWork`, `DeleteInternalDoc` | `AccessMode::ReadWrite` + `confirmed_by_operator == true` | [bw-app/src/state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-app/src/state.rs) |

### 11.3 Dados Sensíveis, PII/LGPD e Trilha de Auditoria
- Não há coleta de dados pessoais (PII), telemetria em nuvem ou credenciais de terceiros no BeeWorks.
- Arquivos `.bw` e dumps JSON de registradores permanecem inteiramente no sistema de arquivos local do operador.
- O fluxo completo enviado e recebido na controladora é auditável localmente em memória por sessão via `WireTap` (`WireTapEvent`) e `MachineStatusDto.wire_log` (`ts_unix`, `direction`, `command`, `detail`).

---

## 12. Performance, Escalabilidade e Limites Operacionais

### 12.1 Complexidade Algorítmica e Arquitetura de Render 60 FPS
- **Três Caminhos de Custo no Canvas (`beeworks-native`):**
  1. *Preview:* desenho leve exclusivo em `egui::Painter` com zero escrita no `Document`.
  2. *Arrasto Congelado:* `FlattenCacheEntry` evita replanificação cúbica de curvas durante `DraggingSelection`, `ResizingHandle`, `RotatingSelection` e `SkewingSelection`; a viewport aplica `Transform2D` apenas sobre polilinhas já planificadas em cache.
  3. *Commit Único:* apenas no encerramento da interação (`mouseUp` / `Enter` / `Esc`) ocorre mutação no `Document`, invalidação seletiva do cache e registro de **1 entrada** no `CommandHistory`.
- **Otimização CAM Particionada (`bw-cam/src/optimize.rs`):** o algoritmo `2-Opt` executa localmente dentro de cada partição `(layer_order, Reverse(nesting_depth))`, mantendo custo polinomial controlado por camada e garantindo que furos internos precedam contornos externos sem degradação quadrática global entre camadas distintas.
- **Backtrack em Tempo Constante Limite (`bw-cad/src/nodes.rs`):** `backtrack_trim_polyline` restringe a busca de retorno aos últimos **`32` pontos** do traçado (`tail_window`), mantendo operação `O(1)` por frame de `mouseMove` mesmo em traçados longos de mão livre.

### 12.2 Limites Rígidos, Timeouts e Estratégias de Cache
| Recurso / Operação | Limite / Timeout Configurado | Estratégia de Controle / Cache | Impacto ao Exceder |
| :--- | :--- | :--- | :--- |
| Pacote de upload `PhSoft` | `1024` bytes por chunk (`DEFAULT_CHUNK_SIZE`) | `chunk_payload` fragmenta job sequencialmente | Rejeitado por invariante de protocolo antes do envio |
| Resposta de transporte USB/UDP | `DEFAULT_TIMEOUT_MS` (`bw-comm/src/transport.rs`) | Erro explícito `LaserError::Timeout` sem trava de thread UI | Worker aborta operação e preserva UI responsiva |
| Cache de planificação vetorial | `FlattenCacheEntry` em `UiState` | Invalidação por alteração geométrica/transformação | Recalcula apenas entidades modificadas no quadro seguinte |
| Slider de suavidade `Freehand` | `0.15..=2.50 mm` (default `0.35 mm`) | `Clamp` direto no `DragValue` e na tolerância mínima de `fit_freehand_strokes_with_corners` | Impede ruído excessivo de nós ou colapso total de curvas |
| Tolerância de fechamento/clique em tela | `<= 12.0 px` (`close_on_release`, ponta aberta) e `<= 9.0–9.5 px` (`Auto +/- Nó`, recolher alça) | Métrica em pixels de tela via `world_to_screen` (independente de zoom) | Garante ergonomia consistente em qualquer nível de zoom |

---

## 13. Observabilidade, Logs, Métricas e Runbook Operacional

### 13.1 Catálogo de Eventos, WireTap e Feedback em UI
| Evento / Mensagem | Nível | Campos / Destino | Quando É Emitido | Dados Mascarados |
| :--- | :--- | :--- | :--- | :--- |
| `WireTapEvent` (`TX` / `RX`) | `DEBUG` / `WireLogDto` | `ts_unix`, `direction`, `command`, `detail` (`hex`) | Em cada quadro enviado/recebido em `LaserSession` | Nenhum dado pessoal aplicável |
| `ToastNotification` (`Info` / `Success` / `Warning`) | `INFO` / `WARN` | Mensagem PT-BR em `UiState` (ex.: recolhimento de alça da `Pen`, `Ctrl+Alt` duplicação) | Após eventos de UI ou retorno de `MachineWorkerHandle` | N/A |
| Relatórios `beeworks-cli` (`cad-demo`, `cam-plan`, `udp-echo-test`) | `INFO` | Stdout estruturado (distâncias em `mm`, tempo em `s`, custo, bytes compilados) | Sob invocação manual ou execução do `verify.ps1` | N/A |

### 13.2 Healthchecks e Diagnóstico Offline
Não há endpoint HTTP `/health` (aplicação desktop/CLI local); o equivalente diagnóstico oficial é composto por:
1. `beeworks-cli udp-echo-test` — valida loopback UDP + checksum16 + codificação `PhSoft34`.
2. `beeworks-cli scan` e `beeworks-cli probe --cmd status` — valida enumeração USB FTDI e leitura passiva da controladora.
3. `beeworks/scripts/verify.ps1` — valida saúde integral de compilação, testes unitários, clippy e regressão CLI.

### 13.3 Runbook de Diagnóstico e Resposta a Incidentes
| Sintoma / Alerta | Causa Provável | Como Diagnosticar (Comandos) | Mitigação Imediata | Escalonamento |
| :--- | :--- | :--- | :--- | :--- |
| `PortOccupied("COM5")` ao conectar | `LaserSoft` ou outro processo usando FTDI | `beeworks-cli scan`; checar processos abertos no Windows | Fechar software concorrente e reconectar cabo USB | Operador local / Manutenção máquina |
| `ChecksumMismatch` ou `Timeout` em UDP | Cabo de rede instável, IP errado ou placa em `RawStream` | `beeworks-cli udp-echo-test`; `beeworks-cli probe --udp <IP> --cmd status` | Verificar IP da placa e portas `40200`/`50200` | Suporte engenharia / Rede fábrica |
| `ImportError::ExternalToolMissing` em `.CDR`/`.EPS` | `Inkscape` ou `Ghostscript` ausente no `PATH` | Testar comando `inkscape --version` / `gswin64c -v` | Instalar ferramenta externa ou converter entrada para `SVG`/`DXF` | Operador CAD |
| `Defeitos (N)` antes de enviar trabalho | Contorno aberto em camada `Engrave`, microssegmento ou duplicata | Acionar `Simular CAM` / verificar lista no dock `Laser` | Executar `AutoFix` ou corrigir nós na `Shape Tool (F10)` | Operador CAD/CAM |
| Falha no gate `verify.ps1` por lint/vermelho | Novo token de cor vermelha ou warning Clippy | Executar `verify.ps1` e ler estágio `[1/5]`–`[5/5]` que falhou | Substituir cor para paleta ouro/âmbar/ciano e corrigir lint | Desenvolvedor / Agente (Antigravity/Claude) |

---

## 14. Estratégia e Evidências de Testes e Qualidade

### 14.1 Matriz de Cenários Testados (Verificados na Sessão Atual)
| ID | Cenário Testado | Tipo | Arquivo / Crate | Mocks / Fixtures | Assertivas Principais | Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `TEST-01` | Vetores ouro `COM5` (`PhSoft34` raw/wire, `CardInfo` `968869`, `chunk <= 1024`, regras `LayerParams`) | Unitário | `bw-protocol` (`src/lib.rs`) | Vetores binários fixos da `COM5` | Decodificação exata de `0x0200 = 0x00038000` e `14/14` testes | `Passou (14/14)` |
| `TEST-02` | Filtro FTDI (`0403/6001`), framing `RawStream` vs UDP `Checksum16Header` em loopback, proteção `ReadOnly` | Unitário / Loopback | `bw-comm` (`src/lib.rs`) | `MockTransport` e loopback `127.0.0.1:0` | Two-phase download + readback verificado sem timeout (`10/10`) | `Passou (10/10)` |
| `TEST-03` | Invariante ZERO-RED, booleanas `Weld`/`Trim`, sinal de kerf, cantos `Fillet`/`Chamfer`/`Scallop`, `AutoReduce` e `backtrack` | Unitário | `bw-cad` (`src/lib.rs`, `src/nodes.rs`) | Geometrias analíticas em `f64` | `palette_strictly_obeys_zero_red_rule`, redução cúbica dentro da tolerância (`31/31`) | `Passou (31/31)` |
| `TEST-04` | Importação `SVG`, `DXF` (polegadas->mm), `PLT`, `PDF/AI`, `Raster`, pré-processamento e `ExternalToolMissing` | Unitário | `bw-import` (`src/lib.rs`) | Buffers sintéticos em memória | Erro tipado sem pânico quando ferramenta externa falta (`8/8`) | `Passou (8/8)` |
| `TEST-05` | Defeitos CAM, *In-to-Out*, redução *2-Opt* dentro de partição, *scanlines*, *lead-in/out* e compilação `PhSoft34` | Unitário | `bw-cam` (`src/lib.rs`) | `Document` com furo interno + externo | Furo cortado antes do contorno externo + chunks `<= 1024` (`14/14`) | `Passou (14/14)` |
| `TEST-06` | Orquestração multi-aba, `.bw` roundtrip, cotas vinculadas deletadas com objeto pai, `add_freehand_strokes` e máquina protegida | Unitário / Integração | `bw-app` (`src/state.rs`) | `AppState::new_demo()` + `MockTransport` | Deleção em cascata de cotas, Undo atômico, guarda de ação (`26/26`) | `Passou (26/26)` |
| `TEST-07` | UI nativa headless `egui`: ZERO-RED Claro/Escuro, `Enter` sem deadlock, `PropertyBar`, `Pick`, `SmartDim`, `Bezier`, `Pen` (alça recolhida + trava `15°` + `Esc` + `Auto +/- Nó`) | Integração Headless | `beeworks-native` (`app.rs`, `ui_state.rs`, `theme.rs`, `tools/*.rs`, `ui/bars.rs`) | `egui::Context` + `RawInput` sintético | `21/21` testes headless aprovados sem pânico | `Passou (21/21)` |
| `TEST-08` | Build Web/Tauri + checagem ZERO-RED em `apps/beeworks-desktop/src/` + smoke tests CLI | Contrato / Regressão | `beeworks-desktop` + `bw-cli` | SVG temporário limpo ao final | `0` tokens vermelhos, `tsc`/`vite build`, `clippy -D warnings`, 6 demos CLI OK | `Passou (0 erros / 0 warnings)` |

### 14.2 Comandos Executados e Evidências Reais (Sessão 2026-12-04)
```text
Comando 1: powershell -ExecutionPolicy Bypass -File "D:\PROJETOS\22 - Laser Soft\beeworks\scripts\verify.ps1"
Resultado (exit code 0):
  [1/5] check:zero-red -> "BeeWorks ZERO-RED check passed (0 red tokens in src/)."
        tsc --noEmit && vite build -> built in 1.52s
  [2/5] cargo test --workspace:
        - beeworks-desktop (lib/bin): 0 passed; 0 failed
        - beeworks-native:           21 passed; 0 failed
        - bw-app:                    26 passed; 0 failed
        - bw-cad:                    31 passed; 0 failed
        - bw-cam:                    14 passed; 0 failed
        - bw-cli:                     0 passed; 0 failed
        - bw-comm:                   10 passed; 0 failed
        - bw-import:                  8 passed; 0 failed
        - bw-protocol:               14 passed; 0 failed
        (Total verificado nesta sessão: 124 testes unitários/integração passando, 0 falhas, 0 ignorados)
  [3/5] cargo clippy --workspace --all-targets -- -D warnings -> Finished (0 errors, 0 warnings)
  [4/5] beeworks-cli demos (cad-demo, cam-demo, udp-echo-test, cal-pulse) -> OK
  [5/5] beeworks-cli import + cam-plan sobre SVG temporário -> OK
  Saída final: ALL BEEWORKS VERIFICATION GATES PASSED.

Comando 2: cargo build --release -p beeworks-native
Resultado (exit code 0):
  Finished `release` profile [optimized] target(s) in 1m 50s
  Artefato: D:\PROJETOS\22 - Laser Soft\beeworks\target\release\beeworks-native.exe
  Tamanho:  10920960 bytes | LastWriteTime: 04/12/2026 11:27:06
```

### 14.3 Plano de Testes Obrigatórios para as Próximas Fases (`[PENDENTE / PLANEJADO]` Fases 04–12)
- Toda ferramenta nova nas Fases 04–11 deverá acrescentar testes unitários em `bw-cad` (geometria pura `f64` e casos degenerados) e testes headless `egui` em `beeworks-native` validando os **7 Pilares de Completude** (máquina de estados, modificadores, 1 checkpoint de Undo atômico, alças interativas no canvas, `PropertyBar`/`"—"`, zero vermelho e segurança CAM).
- A Fase 12 (`LaserSoft`) exigirá vetores binários offline validando polaridade Laser 2, portas UDP `1025/1026`, trailer 6B, escrita 14B, tags `WorkProcess`, `0xE8 0x01`, Raster CAM `0xC7`/`0xC8`, `Backlash` e `Pequenos Círculos`.

---

## 15. Dependências Externas, Pacotes e Impacto em Terceiros

| Pacote / Biblioteca | Versão Exata | Licença | Finalidade | Fallback / Risco de Indisponibilidade |
| :--- | :--- | :--- | :--- | :--- |
| `eframe` | `0.38` (`glow`, `accesskit`, `clipboard`, `system_fonts`, `links`) | MIT / Apache-2.0 | Janela nativa GPU, loop de eventos e renderização 2D imediata em `beeworks-native` | Fallback secundário via shell `beeworks-desktop` (Tauri WebView) |
| `rfd` | `0.18` | MIT | Diálogos nativos de abrir/salvar arquivos no Windows em `beeworks-native` | Sem dependência de rede |
| `cavalier_contours` | `0.6` | MIT / Apache-2.0 | Offset paralelo (*kerf*) e operações booleanas 2D em `bw-cad` | Implementação interna crítica; coberta por testes de sinal e área |
| `ttf-parser` | `0.25` | MIT / Apache-2.0 | Extração de glifos TrueType/OpenType offline para vetorização de texto | Fallback seguro com erro se fonte não carregar |
| `usvg` | `0.45` | MPL-2.0 | Parsing normalizado de árvores SVG e curvas | Coberto offline por `imports_svg_with_colors_and_bezier_curves` |
| `dxf` | `0.6` | MIT | Leitura/escrita DXF com detecção e conversão de polegadas para `mm` | Coberto offline por `imports_dxf_in_inches_and_converts_to_mm` |
| `lopdf` | `0.34` | MIT | Parsing de streams vetoriais PDF e Adobe Illustrator compatível com PDF | Coberto offline por `imports_pdf_and_ai_compatible_vector_streams` |
| `image` | `0.25` (`png`, `jpeg`, `bmp`, `tiff`, `webp`) | MIT / Apache-2.0 | Decodificação/exportação raster e conversão para escala de cinza/ícones | Feature set enxuto sem codecs desnecessários |
| `serialport` | `4` | MPL-2.0 | Enumeração e comunicação USB VCP FTDI (`COM5`, `921600 8N1`) | `MockTransport` permite 100% dos testes sem porta serial conectada |
| `serde` / `serde_json` | `1` | MIT / Apache-2.0 | Serialização de projetos `.bw`, snapshots `WorkspaceSnapshot` e IPC | Tipagem estática com `#[serde(default)]` |
| `thiserror` | `2` | MIT / Apache-2.0 | Definição ergonômica de `LaserError`, `CadError`, `ImportError`, `CamError` | Padrão Rust zero runtime overhead |
| `clap` | `4` (`derive`) | MIT / Apache-2.0 | Parser de subcomandos e flags da `beeworks-cli` | Offline local |
| `tracing` / `tracing-subscriber` | `0.1` / `0.3` | MIT | Logging estruturado em `bw-comm` e `bw-cli` | Opcional em runtime |
| `tauri` / `tauri-plugin-dialog` | `2` / `2` | MIT / Apache-2.0 | Shell WebView alternativo `beeworks-desktop` | Independente da rota principal `beeworks-native` |
| `react` / `vite` / `typescript` | `^19.0.0` / `^6.1.0` / `^5.7.3` | MIT | Frontend WebView em `apps/beeworks-desktop` | Validado por `verify.ps1` |
| `Inkscape` / `Ghostscript` (OS) | Externos opcionais | GPL / AGPL | Conversão opcional de arquivos legados `.CDR` e `.EPS` | Ausência tratada com `ImportError::ExternalToolMissing` limpo |

---

## 16. Plano de Deploy, Migração, Compatibilidade e Rollback

### 16.1 Sequência Ordenada de Build, Validação e Liberação Local
1. Garantir que nenhum processo `beeworks-native.exe` esteja em execução travando o executável alvo (`Stop-Process -Name "beeworks-native" -Force -ErrorAction SilentlyContinue`).
2. Executar integralmente `powershell -ExecutionPolicy Bypass -File "D:\PROJETOS\22 - Laser Soft\beeworks\scripts\verify.ps1"` e confirmar `ALL BEEWORKS VERIFICATION GATES PASSED.` (`exit code 0`).
3. Compilar o binário otimizado de produção com `cargo build --release -p beeworks-native` em `beeworks/` gerando `target/release/beeworks-native.exe`.
4. Validar timestamp e tamanho de `beeworks-native.exe` e testar manualmente os fluxos da fase recém-entregue antes de iniciar a fase subsequente (`04` → `12`).
5. Registrar apenas arquivos intencionais de `beeworks/` e `docs/` em commit Git limpo e enviar para `origin/main`.

### 16.2 Compatibilidade Retroativa e Regra de Trabalho Conjunto (Antigravity + Claude)
- **Compatibilidade `.bw` (N / N-1):** novos atributos em `Entity`, `Document` e `ToolCreationSettings` devem sempre usar `#[serde(default)]` ou `Option<T>` para abrir projetos salvos antes de novas fases sem falhar desserialização.
- **Fronteira de Atuação entre Agentes:**
  - `Antigravity` executa alterações e compilações locais no workspace Windows com portões obrigatórios (`verify.ps1` e `cargo build --release -p beeworks-native`).
  - `Claude` deve respeitar estritamente as regras em [AGENTS.md](file:///D:/PROJETOS/22%20-%20Laser%20Soft/AGENTS.md), `.agents/rules/01` a `04` (ZERO VERMELHO, 7 Pilares de Completude por ferramenta, proibido entregar ferramentas incompletas ou `.unwrap()` em entrada do usuário, manter `LaserSoft-V7.22.20/`, `re_software/` e `id-visual/` somente leitura, e avançar estritamente uma fase por vez de `04` até `12`).

### 16.3 Procedimento Exato de Rollback
| Ordem | Ação de Reversão | Gatilho | Impacto / Blast Radius | Verificação Pós-Rollback |
| :--- | :--- | :--- | :--- | :--- |
| `1` | Identificar último commit estável via `git log --oneline -n 10` | Regressão crítica em hardware, UI ou arquivo `.bw` | Restrito ao binário local e branch `main` | Conferir hash estável (ex.: `fcf7d91` para Fase 03) |
| `2` | Executar `git revert <commit_problematico>` (ou `git checkout <hash> -- beeworks/...` antes de commitar) | Falha pós-merge que impeça operação de corte/gravação | Nenhum dado físico ou firmware da placa alterado | Rodar `verify.ps1` confirmando código `0` |
| `3` | Recompilar `cargo build --release -p beeworks-native` | Binário anterior substituído | Restaura `beeworks-native.exe` funcional | Validar abertura do `.exe` e projeto `.bw` de referência |

---

## 17. Decisões Arquiteturais (ADRs) e Trade-offs

### `ADR-01`: Reescrita *Clean-Room* em Workspace Rust Modular (9 Crates/Apps)
- **Status:** `Aceita`
- **Contexto:** O software legado (`LaserSoft V7.22.20`) acoplava interface Windows antiga, geometria e comunicação serial em DLLs opacas sem testes automatizados.
- **Alternativas Consideradas:**
  1. Manter wrapper fino em C#/C++ sobre `Comm.dll` proprietária — Prós: menor código inicial. Contras: dependência perpétua de binários 32-bit legados, zero portabilidade e impossibilidade de testes offline determinísticos.
  2. Reescrita limpa em workspace Rust segmentado (`bw-protocol`, `bw-comm`, `bw-cad`, `bw-import`, `bw-cam`, `bw-app`, `bw-cli`, `beeworks-native`, `beeworks-desktop`) — Prós: tipagem forte, ausência de data races, testes offline via `MockTransport` e loopback UDP. Contras: maior investimento inicial de engenharia reversa limpa.
- **Decisão:** Adotado workspace modular Rust *clean-room* com separação estrita entre matemática/protocolo puro e I/O/UI.
- **Consequências:** Cobertura completa offline (`124` testes passando) e zero dependência de hardware conectado durante desenvolvimento.

### `ADR-02`: `beeworks-native` (`eframe/egui` GPU) como UI Primária Frente ao Tauri WebView
- **Status:** `Aceita`
- **Contexto:** Ferramentas vetoriais estilo CorelDRAW exigem responsividade imediata de mouse, cursores dinâmicos, snap magnético em 60 FPS e renderização de milhares de nós/segmentos sem latência de serialização JSON por quadro.
- **Alternativas Consideradas:**
  1. Evoluir todas as 12 fases exclusivamente em `beeworks-desktop` (React + Canvas 2D + IPC JSON Tauri) — Prós: ecossistema HTML/CSS familiar. Contras: custo de serialização IPC entre WebView e Rust a cada operação de arrasto e menor determinismo em ponteiros/atalhos globais.
  2. Evoluir `beeworks-native` (`eframe` `0.38` + `glow`) compartilhando `bw-app` com `beeworks-desktop` — Prós: acesso direto em memória a `AppState` e `FlattenCacheEntry`, rendering GPU imediato e zero deadlock WebView. Contras: widgets customizados desenhados em `egui` requerem cuidado artesanal de alinhamento e ícones vetoriais.
- **Decisão:** `beeworks-native` é o alvo principal das Fases 01–12; `beeworks-desktop` continua compilado e auditado pelo `verify.ps1`.
- **Consequências:** Fluidez nativa de 60 FPS e suíte de testes headless `egui` executando em menos de `1 s`.

### `ADR-03`: Três Caminhos de Custo e 1 Checkpoint Atômico no `CommandHistory`
- **Status:** `Aceita`
- **Contexto:** Mutar `Document` a cada evento `mouseMove` cria centenas de estados falsos de Undo e força recálculo caro de `Path2D::flatten`.
- **Alternativas Consideradas:**
  1. Mutar `Document` continuamente no `mouseMove` e agrupar transações no final — Prós: render usa o mesmo pipeline. Contras: polui clones e destrói framerate em arquivos complexos.
  2. Separar estado transitório em `CanvasInteraction` + `FlattenCacheEntry` com **1 commit atômico** ao finalizar — Prós: 60 FPS constantes e Undo exato de 1 etapa por ação. Contras: exige módulo dedicado por família de ferramentas para renderizar overlays transitórios.
- **Decisão:** Toda ferramenta em `apps/beeworks-native/src/tools/` utiliza `CanvasInteraction` transitório e realiza exatamente 1 chamada a `AppState` no commit.
- **Consequências:** Desacoplamento progressivo de `canvas.rs` em módulos coesos (`pick.rs`, `node_edit.rs`, `curves.rs`, `creators.rs`, `nav.rs`, `smart_dim.rs`).

### `ADR-04`: Regra Inviolável **ZERO VERMELHO** nas Paletas e UI
- **Status:** `Aceita`
- **Contexto:** A identidade visual oficial BeeWorks proíbe qualquer tom de vermelho tanto em alertas quanto nas cores de camada laser, diferenciando o produto visualmente e garantindo alto contraste em tema escuro e claro.
- **Alternativas Consideradas:**
  1. Usar vermelho tradicional para erros/exclusão e paleta RGB legada — Prós: convenção comum. Contras: viola diretamente a especificação visual da marca BeeWorks.
  2. Adotar ouro/âmbar (`#F5B800`, `#FFD038`, `#F59E0B`), ciano preview (`#38BDF8`) e teal pronto (`#2DD4BF`) com testes automatizados de regressão de cor — Prós: coerência visual rígida garantida por CI/script. Contras: requer mapeamento de hairlines vermelhos de arquivos DXF/SVG legados para `pen 0` (`nearest_palette_pen`).
- **Decisão:** Aplicar testes `palette_strictly_obeys_zero_red_rule`, `native_theme_strictly_obeys_zero_red_rule` e script `check:zero-red`.
- **Consequências:** Nenhuma regressão cromática passa pelo portão `verify.ps1`.

### `ADR-05`: Separação Clara Entre `Caneta Bézier (B)` e `Caneta (Pen)` na Fase 03
- **Status:** `Aceita`
- **Contexto:** Na primeira versão unificada da Fase 03, ambas as ferramentas desenhavam a mesma linha de prévia até o cursor e respondiam de maneira quase indistinguível ao usuário.
- **Alternativas Consideradas:**
  1. Manter `Pen` apenas como atalho redundante da `Bezier` com diferença mínima de espessura — Prós: zero código extra. Contras: quebra fidelidade CorelDRAW e viola a regra de completude sem redundâncias enganosas.
  2. Remover a prévia elástica da `Bezier` clássica (fiel ao CorelDRAW) e tornar a `Pen` uma ferramenta interativa distinta com prévia curva ciano `#38BDF8` em tempo real, HUD de distância/ângulo, trava `Ctrl` em `15°`, recolhimento de alça ao clicar no último nó e `Auto +/- Nó` explícito com badges `+`/`−` — Prós: distinção funcional e visual imediata para o operador. Contras: exige cobertura separada nos testes headless.
- **Decisão:** Implementado em `tools/curves.rs` e validado em `app.rs::tests::pen_preview_and_esc_preserves_open_curve`.
- **Consequências:** Fluxos distintos e complementares compartilhando o mesmo motor Bézier e preservação de curvas abertas.

---

## 18. Glossário, Dívidas Técnicas e Próximos Passos Rastreáveis

### 18.1 Glossário do Domínio
| Termo / Sigla | Definição Precisa |
| :--- | :--- |
| **`PhSoft34`** | Algoritmo de ofuscação byte-a-byte `(swap_bit3_bit4(b) ^ 0x34).wrapping_add(2)` usado pela controladora `LC-980S`, validado na porta `COM5`. |
| **`FramingMode::RawStream`** | Modo de transporte sem cabeçalho de checksum usado exclusivamente no canal USB Serial FTDI (`921600 8N1`). |
| **`FramingMode::Checksum16Header`** | Envelopamento UDP com soma de verificação 16-bit big-endian nos 2 primeiros bytes seguida do payload codificado. |
| **`In-to-Out`** | Estratégia CAM em que contornos aninhados internos (furos, maior `nesting_depth`) são sempre cortados antes da borda externa envolvente. |
| **`Kerf`** | Largura de remoção de material pelo feixe laser; compensada via offset paralelo mantendo peças na medida nominal. |
| **`Lead-in / Lead-out`** | Rampa ou arco auxiliar de entrada/saída do feixe fora do contorno útil para evitar marca de perfuração na borda da peça. |
| **`ZERO VERMELHO`** | Invariante arquitetural que proíbe tons de vermelho (`r > 170 && g < 80 && b < 80`) em paletas, ícones, alças, alertas e temas. |
| **`Backtrack Erase`** | Remoção interativa dos últimos pontos capturados na `Freehand Tool` ao mover o cursor para trás com `Shift` pressionado. |
| **`Auto +/- Nó`** | Modo da ferramenta `Pen` que insere nó ao clicar sobre segmento existente (`+`) e remove nó interno ao clicar sobre ele (`−`) sem trocar de ferramenta. |
| **`PartialDataSource` (`"—"`)** | Contrato da Barra de Propriedades que exibe `"—"` quando uma seleção múltipla contém valores divergentes em largura, altura, posição ou raio. |

### 18.2 Dívidas Técnicas, Lacunas Atuais e Roadmap Fases 04–12 (Handoff Antigravity + Claude)
| ID | Descrição | Severidade | Impacto Atual | Plano de Endereçamento |
| :--- | :--- | :--- | :--- | :--- |
| `DT-01` | Primitivas avançadas (`Elipse` c/ alça azul interativa Arco/Setor no canvas, `Estrela Complexa`, `BSpline`, `Espiral` contínua) ainda dependem de conclusão plena | `Média` | `Elipse` usa parâmetros numéricos na barra sem arraste direto de alça azul no canvas; `BSpline` ainda não implementada | Executar **Fase 04** (`Primitivas Core`) e **Fase 05** (`BSpline/Espiral/Grade`) modulares em `tools/shapes.rs` e `bw-cad/nodes.rs` |
| `DT-02` | `Texto (F8)` ainda não possui digitação *inline* direta no canvas com *word-wrap* nem **Texto em Curva** com *Tick Snap* | `Média` | Criação de texto depende da caixa na Barra de Propriedades sem edição direta sobre glifos | Executar **Fase 06** (`tools/text_objects.rs` + `bw-cad/src/text.rs`) |
| `DT-03` | Ferramentas corretivas/diagramação/atributos (`Eraser`, `ShapeRecognition`, `Roughen`, `Connect`, `Crop`, `Callout`, `EyeDropper`, Picote, Hachura) planejadas | `Média` | Funcionalidades ausentes na caixa de ferramentas de `beeworks-native` | Executar sequencialmente **Fases 07, 08 e 09** conforme cadernos em `docs/implementacao-canvas-tools/fases/` |
| `DT-04` | Efeitos vivos não-destrutivos (`Contour`, `Symmetry`, `Blend`, `Envelope`, `Distortion`), `Symbol`, `Styles`, `RasterTileBank (512x512)` e `Bevel 2.5D` | `Média` | Operações destrutivas ou ausentes para relevo/simetria dinâmica | Executar **Fases 10 e 11** (`bw-cad/src/effects.rs`, `raster_tiles.rs`, `tools/effects_ui.rs`) |
| `DT-05` | Ajustes finais de protocolo/CAM específicos do `LaserSoft` (`Laser 2`, UDP `1025/1026` + trailer 6B, escrita 14B, `WorkProcess`, `0xE8 0x01`, Raster CAM `0xC7`/`0xC8`, `Backlash`, `Pequenos Círculos`) | `Alta` | Recursos específicos de produção avançada na controladora reservados para a etapa final de hardware | Executar **Fase 12 (Última)** após fechamento visual e CAD das Fases 04–11 |
| `DT-06` | `verify.ps1` roda `tsc`/`vite build` e `cargo test` em todas as crates, porém `beeworks-desktop/src-tauri` possui `0` testes Rust unitários próprios | `Baixa` | Cobertura da casca Tauri fica indireta via `bw-app` (26 testes) e compilação IPC | Opcionalmente adicionar testes de integração de comandos IPC caso `beeworks-desktop` volte ao foco |
| `DT-07` | Arquitetura de ferramentas divergente do plano: `docs/implementacao-canvas-tools/04-plano-de-fases-e-criterios-de-aceite.md` §1.2 e `01-motor-canvas-e-infra.md` preveem trait `CanvasTool`/`ToolTrait` e `ToolManager`; o código usa dispatch por funções (`dispatch_drag_started`, `dispatch_clicked`, … em `tools/mod.rs`) sobre `ToolInputCtx`. Não existem `ToolManager`, `CanvasTool`, `ToolTrait` nem a struct `SaveExitAndReturnState` | `Média` | Fases 04+ seriam construídas sobre um padrão diferente do planejado | Decidir antes da Fase 04: (a) manter o dispatch e corrigir os cadernos, ou (b) introduzir a trait; registrar a decisão em ADR-06 |
| `DT-08` | Monolitos de UI e de domínio: `ui/bars.rs` (2947 linhas, 115 KB), `bw-app/src/state.rs` (6549 linhas, 247 KB) e `ui/right_dock.rs` (1789 linhas, 75 KB). O `canvas.rs` caiu para 1338 linhas, mas o crescimento migrou para esses arquivos | `Média` | Fases 04–11 vão crescer exatamente nesses arquivos; aumenta risco de regressão e de conflito de edição | Extrair por família (barras por grupo; `state` por domínio: CAD, CAM, máquina, IO) sem mudar comportamento; os 124 testes devem continuar passando sem alteração |
| `DT-09` | Nomes de módulos divergentes entre o plano `04` §1.2 (`shapes.rs`, `text_objects.rs`, `styles_attr.rs`, `legacy_tools.rs`) e os cadernos de fase (`shapes_core.rs`, `bspline.rs`, `text_tool.rs`, `correction.rs`, `diagramming.rs`, `attributes.rs`, `effects_ui.rs`) | `Média` | Cada caderno cria um nome diferente; a ordem e o escopo de implementação ficam ambíguos | Adotar uma lista única de nomes no plano `04` e alinhar os cadernos antes da Fase 04 |
| `DT-10` | Documentação desatualizada: `04-plano` §4.1 ainda usa rótulos A–E antigos e marca Pen como "Planejado (Fase B)" e Pick como "falta desacoplar"; o caderno `fase-05` contém rascunho ("alça vermelha? Não — alça amarela/ciano") | `Baixa` | Quem planejar a partir desses documentos recebe um estado errado | Atualizar §4.1 com o estado real deste dossiê e limpar o texto do caderno 05 |
| `DT-11` | Rastreabilidade da Fase 01: os testes citados em `fase-01` `save_exit_and_return_restores_previous_tool_on_space_release` e `selection_groups_0_to_9_store_and_recall_existing_ids` não existem com esses nomes. Os equivalentes reais são `space_toggle_and_one_shot_zoom_return_restore_active_tool` e `partial_data_source_marks_mixed_selection_as_ambiguous_and_groups_filter_locked` (ambos em `ui_state.rs`). Os grupos `Ctrl+Shift+0..9` não têm teste dedicado | `Média` | A Fase 01 aparenta estar coberta por testes que não existem com o nome citado | Escrever teste dedicado para os grupos `0..9` e atualizar os nomes no caderno 01 |
| `DT-12` | `fase-12` classifica como **BUG CRÍTICO** a polaridade invertida do Laser 2 em `bw-cam/src/compiler.rs`, mas a correção está agendada para a última fase | `Alta` | Possível saída de corte incorreta já hoje (não verificado contra `re_software/`) | Verificar contra `re_software/re_lasersoft` e avaliar antecipar a correção como hotfix antes da Fase 04 |
| `DT-13` | Portas UDP: a Fase 12 usa 1025/1026 (`PhSoftUdpRaw`), enquanto o dossiê usa 40200/50200 com `Checksum16Header` para a controladora | `Média` | Não está claro qual protocolo a placa real usa em cada caso | Esclarecer com `re_lasersoft` e captura real de tráfego antes da Fase 12 |
| `DT-14` | `docs/tools/` (não versionada) é referenciada por todos os cadernos e por este dossiê; `re_software/` também não está no git | `Alta` | Links quebram em outro clone; referências não são rastreáveis | Versionar `docs/tools/`; decidir se `re_software/` entra no repositório (é somente leitura) ou fica fora com README |

### 18.3 Próximos Passos Rastreáveis e Checklist Final
1. Aguardar validação prática do usuário no novo [beeworks-native.exe](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/target/release/beeworks-native.exe) validando a diferenciação entre **`Caneta Bézier` (`B`)** e **`Caneta` (`Pen`)**.
2. Em conjunto com o **Claude**, revisar este dossiê e planejar/executar a **Fase 04 — Primitivas Core** ([fase-04-primitivas-core.md](file:///D:/PROJETOS/22%20-%20Laser%20Soft/docs/implementacao-canvas-tools/fases/fase-04-primitivas-core.md)) sem pular fases nem acumular código em `canvas.rs`.
3. **Pré-requisitos antes da Fase 04 (ver §18.2 DT-07 a DT-09 e DT-12):** decidir a arquitetura de ferramentas (dispatch ou trait), planejar a quebra dos monolitos `bars.rs`, `state.rs` e `right_dock.rs`, unificar os nomes de módulos entre plano e cadernos, e confirmar a polaridade do Laser 2.
4. Checklist Final de Conformidade Documental:
   - [x] Todas as 18 seções obrigatórias presentes e preenchidas sem placeholders ou termos vagos
   - [x] Diagramas Mermaid (`flowchart`, `erDiagram`, `sequenceDiagram`, `stateDiagram-v2`) preenchidos com componentes reais do repositório
   - [x] Inventário de arquivos, contratos e evidências literais do `verify.ps1` (`124` testes aprovados, `0` falhas, `0` warnings Clippy) conferidos diretamente no workspace
   - [x] Auditoria automática (`audit_doc.py --mode hybrid`) executada com resultado `PASS`

---

## 19. Registro de Revisão (2026-12-04)

### 19.1 Escopo
Conferência deste dossiê contra o código no HEAD `382f618` e contra os cadernos em `docs/implementacao-canvas-tools/`.

### 19.2 Correções aplicadas
| Item | Antes | Depois | Evidência |
| :--- | :--- | :--- | :--- |
| Comandos `#[tauri::command]` | 106 | 105 | grep em `commands.rs` |
| Linhas de `bw-app/src/state.rs` | 7001 | 6549 | contagem de linhas do arquivo |
| Linhas de `beeworks-native/src/app.rs` | 1515 | 1447 | contagem de linhas do arquivo |
| Linhas de `ui_state.rs`, `tools/mod.rs`, `theme.rs`, `machine_worker.rs` | 1311 / 998 / 281 / 214 | 1232 / 946 / 258 / 198 | contagem de linhas do arquivo |
| Linhas de `nodes.rs`, `document.rs` | 1880 / 366 | 1782 / 332 | contagem de linhas do arquivo |
| Linhas de `bw-cad/lib.rs`, `bw-cam/lib.rs`, `bw-protocol/lib.rs`, `bw-comm/lib.rs`, `bw-cli/main.rs` | 640 / 779 / 441 / 304 / 982 | 573 / 728 / 415 / 268 / 918 | contagem de linhas do arquivo |
| Status da Fase 03 | "Aprovada" | "implementada; aprovação prática pendente" | §18.3 já exigia a validação do usuário |
| Nome da camada de ferramentas | `ToolManager` | dispatcher por funções em `tools/mod.rs` | ausência de `ToolManager`, `CanvasTool` e `ToolTrait` no código |
| Typos de contagem em TEST-04 e TEST-05 | `Passou (8/8`) / `(14/14` | `(8/8)` / `(14/14)` | forma do texto |

### 19.3 Verificado nesta revisão (análise estática)
- Os testes das Fases 02 e 03 citados nas tabelas existem com esses nomes: `node_align_distribute_and_auto_reduce_preserve_shape`, `node_mirror_moves_paired_opposite_nodes`, `snap_to_join_closes_single_open_endpoint`, `corner_styles_fillet_chamfer_scallop_produce_valid_closed_loops`, `pen_preview_and_esc_preserves_open_curve`, `bezier_cusp_and_smooth_shortcuts_produce_valid_handles`, `freehand_auto_reduce_reduces_node_count_within_tolerance`, `freehand_backtrack_trims_trailing_points`.
- Contagem de `#[test]`: 103 nos crates e 21 em `beeworks-native`, totalizando 124, de acordo com §14.1.
- Não existem ainda os tipos planejados para as Fases 04–11: `EntitySourceMeta`, `TextModelMeta`, `Entity::base_path`, `SymbolDef`, `RasterTileBank`, `FramingMode::PhSoftUdpRaw`, `bw-cad/src/effects.rs` e `bw-cad/src/raster_tiles.rs`. Esse estado confirma `[PENDENTE / PLANEJADO]` para essas fases.
- `git status` mostra `docs/tools/` e `re_software/` como não versionados (DT-14).

### 19.4 Não verificado nesta revisão
- Execução de `verify.ps1`, `cargo test --workspace` e `cargo clippy`. A evidência da §14.2 é a da sessão original de 2026-12-04 e não foi reexecutada.
- Re-execução de `audit_doc.py --mode hybrid` (o `[x]` da §18.3 é de execução anterior).
- Polaridade do Laser 2 contra `re_software/` (DT-12).
- Contagens de linhas de arquivos não listados nesta seção (`Cargo.toml`, `verify.ps1`, `main.rs`, `encoding.rs`, etc.).
- Docs externos ao dossiê: `04-plano` §4.1 e o caderno `fase-05` ainda estão desatualizados (DT-10). Não foram alterados aqui.

### 19.5 Pendências abertas
DT-07 a DT-14, mais a validação prática da Fase 03 pelo proprietário (§18.3, item 1).
