# BeeWorks — Engenharia Natural em Precisão a Laser

Software desktop **clean-room** em Rust para corte e gravação a laser, combinando:
- Comunicação e protocolo de controladora validado ao vivo (`PhSoft34`, USB FTDI `921600 8N1` e Ethernet UDP);
- Ergonomia vetorial rápida inspirada no **CorelDRAW** (alinhamento direto, curvas Bézier, nós, booleanas e *kerf*);
- Esboço paramétrico e cotas inteligentes inspirados no **SolidWorks / Fusion** (em evolução no roadmap);
- Fluxo de produção direto inspirado no **LaserSoft** sobre identidade visual escura própria **100% livre de vermelho** (`id-visual/`).

## Estrutura do Repositório

- `beeworks/crates/bw-protocol`: codificação 7-bit (`PhSoft34`, `PhSoft38`, `PhSoftRaw`, `RuidaSwizzle0x88`), framing USB/UDP, registradores, telemetria `µm → mm` e calculadoras de calibração.
- `beeworks/crates/bw-comm`: transportes (`FtdiSerialTransport`, `UdpNetworkTransport`, `MockTransport`), `WireTap` e `LaserSession`/`DeviceManager`.
- `beeworks/crates/bw-cad`: paleta BeeWorks sem vermelho, primitivas 2D, `Document`/`Layer`/`Entity`, booleanas e *kerf offset* (`cavalier_contours`), snapping magnético, alinhamento estilo Corel e `CommandHistory` (Undo/Redo).
- `beeworks/crates/bw-import`: importação vetorial e raster (`SVG`, `DXF`, `PLT`, `PDF`/`AI`, `PNG`/`JPG`/`BMP`/`TIFF`/`WEBP`, além de hooks para `EPS`/`CDR`) com higienização automática.
- `beeworks/crates/bw-cam`: detector de defeitos geométricos, *lead-in/out*, *scanlines* de gravação, ordenação *In-to-Out* + *NearestNeighbor*/*2-Opt*, compensação de *kerf*, simulador/orçamento e compilador `PhSoft34`.
- `beeworks/crates/bw-cli`: binário `beeworks-cli` para diagnóstico somente leitura, calibração, importação e planejamento CAM.
- `beeworks/apps/beeworks-desktop`: aplicação desktop **Tauri v2 + React + TypeScript**.
- `id-visual/`: guia de identidade visual oficial e logotipo da BeeWorks.

## Verificação e Desenvolvimento

```powershell
# Executar todas as barreiras anti-regressão offline (zero-red, Vite/TS, cargo test, clippy -D warnings, demos CLI)
powershell -ExecutionPolicy Bypass -File .\beeworks\scripts\verify.ps1

# Iniciar aplicativo desktop nativo (Tauri v2)
cd .\beeworks\apps\beeworks-desktop
npm install
npm run tauri dev
```

## Roadmap de Entregas Desktop & Documentação Técnica

Índice completo das especificações arquiteturais, matemáticas e planos de teste em [`docs/README.md`](./docs/README.md):

1. **Entrega 1 ([ver spec](./docs/entrega-01-workspace-desktop-60fps.md)) — Concluída (`3e1fe17`):** Workspace Desktop Profissional (Corel + LaserSoft) & Canvas 60 FPS (Menu Bar, Barra Padrão, Property Bar contextual 9-pontos, abas de documentos, 8 alças de redimensionamento, 2º clique Rotação/Skew, réguas com linhas-guia, Snap magnético visual e tabela lateral de Camadas + Máquina).
2. **Entrega 2 ([ver spec](./docs/entrega-02-nos-bezier-e-ferramentas-corel.md)) — Concluída e Verificada:** Editor de Nós Bézier (`F10`), arredondamento de 4 cantos independentes, ferramentas de desenho (`Bézier B`, `Mão Livre/RDP F5`, `Retângulo F6`, `Elipse/Torta/Arco F7`, `Polígono/Estrela Y`, `Texto Vetorial F8` via `ttf-parser`) e refinos UX (snap magnético ponto-a-ponto e linha-a-linha, guias arrastáveis, indicador explícito de rotação, remoção de setinhas em inputs numéricos e ícones SVG BeeWorks).
3. **Entrega 3 ([ver spec](./docs/entrega-03-esboco-parametrico-cotas.md)):** Esboço Paramétrico & Cotas Inteligentes (`D`), solver 2D (`bw-cad/src/sketch.rs`), restrições geométricas, geometria de construção (`X`) e tabela de variáveis/parâmetros.
4. **Entrega 4 ([ver spec](./docs/entrega-04-dockers-modelagem-medicao-bwk.md)):** Dockers (`Objetos`, `Alinhar e Distribuir`), modelagem avançada, matriz/array, medição (`M`), projeto nativo `.bwk` e exportação `.SVG`/`.DXF`.
5. **Entrega 5 ([ver spec](./docs/entrega-05-cam-visual-simulador-raster.md)):** CAM Visual Integrado no canvas (defeitos, ordem numérica `1, 2, 3...`, *kerf*/*lead-in*, player `1x/5x/20x`) e preview raster.
6. **Entrega 6 ([ver spec](./docs/entrega-06-controladora-fabrica-instalador.md)):** Integração total com controladora física USB/UDP, janela de parâmetros/calibração e instalador Windows (`.exe`/`.msi`).
