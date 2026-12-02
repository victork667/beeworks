# BeeWorks — Engenharia Natural em Precisão a Laser

Plataforma modular *clean-room* em Rust de baixíssimo consumo de RAM para controle laser, edição vetorial ergonomia CorelDRAW e importação multi-formato, seguindo a identidade visual definida em `../id-visual` (obsidiana `#0D0E10`, grafite `#15171B`, ouro `#F5B800`, azul preview `#38BDF8`, regra absoluta de **zero vermelho**).

## Estrutura do Workspace (`beeworks`)

- `crates/bw-protocol` — Núcleo de protocolo (Zero-I/O): codificação 7-bit big-endian, perfis `PhSoft34`/`PhSoft38`/`PhSoftRaw`/`RuidaSwizzle0x88`, catálogo completo de registradores (`Status`, `Telemetry`, `CardIdentity`, `AxisRangeAndLimits`, `FactoryLaserAndIo`, `UserCraftsParams`), telemetria `µm → mm` e calculadoras de calibração.
- `crates/bw-comm` — Transporte síncrono USB FTDI (`921600 8N1`, `RawStream`, `VID_0403`) + Ethernet UDP (`Checksum16Header`), `DeviceManager`, `LaserSession` com `capture_snapshot` e `write_register_verified`.
- `crates/bw-cad` — Motor vetorial canônico (`mm`, `f64`): paleta BeeWorks de 16 cores sem vermelho, curvas Bézier cúbicas (`Cusp`/`Smooth`/`Symmetrical`), alinhamento estilo Corel (`P/C/E/L/R/T/B`), booleanas (`Weld`/`Trim`/`Intersect`/`Xor`), *Offset/Kerf* via `cavalier_contours`, *snapping* magnético e `CommandHistory` (Undo/Redo).
- `crates/bw-import` — Pipeline multi-formato para **`.SVG`**, **`.DXF`**, **`.PLT` (HPGL)**, **`.PDF` / `.AI`**, **imagens raster** (PNG/JPG/BMP/TIFF/WEBP + dithering Floyd-Steinberg e Atkinson) e adaptadores externos para **`.EPS`** (Ghostscript) e **`.CDR`** (Inkscape), com higienização automática (união de segmentos, auto-fechamento e remoção de linhas sobrepostas).
- `crates/bw-cam` — Motor CAM: verificação de defeitos geométricos, *lead-in*/*lead-out* orientados para sucata, *scanlines* de gravação (`XSwing`/`XUnilateralism`/`YSwing`/`YUnilateralism`), otimização *In-to-Out* + *NearestNeighbor*/*2-Opt* particionada por profundidade, compensação de *kerf*, simulador de tempo/custo e compilador binário `PhSoft34`.
- `crates/bw-cli` (`beeworks-cli`) — CLI de diagnóstico, calibração, importação, CAD e planejamento CAM.
- `apps/beeworks-desktop` (`beeworks-desktop`) — Aplicação desktop Tauri v2 + React + TypeScript com canvas vetorial HiDPI, atalhos estilo Corel, inspetor de camadas, simulador CAM animado e diagnóstico somente leitura de hardware.

## Aplicação Desktop (`beeworks-desktop`)

```powershell
# Preview rápido no navegador (modo Web Preview)
cd .\apps\beeworks-desktop
npm run dev

# Executar janela desktop nativa (Tauri v2 + WebView2 + núcleo Rust)
cd .\apps\beeworks-desktop
npm run tauri dev
```

## Comandos Principais (`beeworks-cli`)

```powershell
# Verificação completa anti-regressão offline (testes + clippy -D warnings + demos CLI)
powershell -ExecutionPolicy Bypass -File .\scripts\verify.ps1

# Demonstração offline do motor CAD (booleanas, kerf, alinhamento P, snap, undo/redo)
cargo run -p bw-cli -- cad-demo

# Demonstração offline do motor CAM (detecção de defeitos, In-to-Out, lead-in, PhSoft34)
cargo run -p bw-cli -- cam-demo

# Planejamento CAM, simulação e compilação a partir de arquivo vetorial/raster
cargo run -p bw-cli -- cam-plan arquivo.svg --kerf-mm 0.2 --lead line --out-json plano.json

# Importar vetor/imagem com relatório e documento canônico JSON
cargo run -p bw-cli -- import arquivo.svg --center --out-json saida.json

# Diagnóstico e calibração de hardware (validado ao vivo na COM5)
cargo run -p bw-cli -- scan
cargo run -p bw-cli -- telemetry
cargo run -p bw-cli -- dump-params --out backup-maquina.json
cargo run -p bw-cli -- diff-params antes.json depois.json
cargo run -p bw-cli -- cal-pulse --current-um 12.5 --expected-mm 100 --measured-mm 99.5
cargo run -p bw-cli -- cal-rotary --microsteps 6400 --driven-teeth 48 --motor-teeth 16 --diameter-mm 80
cargo run -p bw-cli -- udp-echo-test
```
