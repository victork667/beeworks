<div align="center">

<img src="id-visual/logo.jpg" alt="BeeWorks" width="128" />

# BeeWorks

**CAD/CAM e controle de máquinas de corte e gravação a laser — escrito em Rust.**

Edição vetorial com a ergonomia do CorelDRAW, planejamento CAM completo e comunicação direta
com controladoras LaserSoft (`PhSoft34`) por USB e Ethernet, numa interface escura própria
**100% livre de vermelho**.

[![BeeWorks CI](https://github.com/victork667/beeworks/actions/workflows/ci.yml/badge.svg)](https://github.com/victork667/beeworks/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2021-F5B800?logo=rust&logoColor=white)
![Plataforma](https://img.shields.io/badge/plataforma-Windows-38BDF8)
![UI](https://img.shields.io/badge/UI-egui%20%2F%20GPU-2DD4BF)
![Status](https://img.shields.io/badge/status-em%20desenvolvimento-F59E0B)

</div>

<p align="center">
  <img src="docs/images/beeworks-canvas-escuro.png" alt="BeeWorks no tema escuro: hexágono, estrela e retângulo com cantos arredondados, elipse e texto na mesa de 1300 × 900 mm, com o painel de camadas e da controladora à direita" width="100%" />
</p>

---

## Capturas de tela

| Arredondamento de cantos no `F10` | Tema claro |
| :---: | :---: |
| <img src="docs/images/beeworks-arredondamento-f10.png" alt="Estrela no F10 com uma bolinha dourada em cada canto para arredondar" /> | <img src="docs/images/beeworks-canvas-claro.png" alt="Canvas do BeeWorks no tema claro" /> |
| Arraste a bolinha de qualquer canto vivo; com `Ctrl`, só aquele canto muda. | Tema claro e escuro alternam em **Exibir** ou no canto superior direito. |

| Tela de Início |
| :---: |
| <img src="docs/images/beeworks-inicio.png" alt="Tela de Início do BeeWorks com novo documento, modelos laser e projetos recentes" width="80%" /> |

## Sumário

- [Capturas de tela](#capturas-de-tela)
- [Sobre](#sobre)
- [Destaques](#destaques)
- [Status do desenvolvimento](#status-do-desenvolvimento)
- [Arquitetura](#arquitetura)
- [Estrutura do repositório](#estrutura-do-repositório)
- [Primeiros passos](#primeiros-passos)
- [Qualidade e testes](#qualidade-e-testes)
- [Regras do projeto](#regras-do-projeto)
- [Documentação](#documentação)

## Sobre

O BeeWorks é uma reescrita *clean-room* de um fluxo completo de produção a laser:
desenhar ou importar a peça, preparar o corte (ordem, *kerf*, *lead-in*, gravação raster),
simular tempo e custo e enviar o trabalho para a controladora da máquina.

Ele junta três referências de mercado numa ferramenta só:

| Referência | O que o BeeWorks traz dela |
| :--- | :--- |
| **CorelDRAW** | Ferramenta de seleção, nós (`F10`), curvas Bézier, primitivas paramétricas, atalhos e modificadores (`Ctrl`, `Shift`, `Alt`), alinhamento e booleanas |
| **SolidWorks / Fusion** | Esboço paramétrico, cotas inteligentes, restrições geométricas e variáveis |
| **LaserSoft** | Camadas de corte e gravação, CAM, protocolo `PhSoft34` e controle da máquina |

## Destaques

**Desenho vetorial**
- Canvas GPU a 60 FPS com réguas, guias, grade e *snap* magnético visual.
- Ferramenta Forma (`F10`) com nós Cúspide/Suave/Simétrico, espelhamento e edição elástica.
- Curvas: Bézier, Caneta, Mão Livre, Linha 2 Pontos e **B-Spline** (pontos de controle, *clamped*/*floating*, extensão pelas pontas).
- Primitivas paramétricas que continuam editáveis após transformar: Retângulo (4 raios independentes), Elipse/Arco/Setor, Polígono, Estrela, Espiral (expansão logarítmica contínua), Papel Gráfico sem linhas duplicadas, Formas Comuns e Impacto.
- **Arredondamento de cantos vivos em qualquer objeto** (Arredondar, Concha, Chanfro): uma alça por canto no `F10`, todos juntos ou só um com `Ctrl`.
- Booleanas (Soldar, Aparar, Interseção), *offset*/*kerf* e Desfazer/Refazer com um passo por gesto.

**Importação**
- `SVG`, `DXF`, `PLT/HPGL`, `PDF`/`AI`, projetos LaserSoft `.pwj`/`.pwjx` e imagens `PNG`/`JPG`/`BMP`/`TIFF`/`WEBP`.
- Higienização automática: união de segmentos, fechamento de contornos e remoção de sobreposições.

**CAM**
- Detecção e correção de defeitos geométricos, *lead-in*/*lead-out*, compensação de *kerf*.
- Ordenação de dentro para fora com *Nearest Neighbor* e *2-Opt*.
- *Scanlines* de gravação e *dithering* (Floyd-Steinberg, Atkinson).
- Simulador visual com estimativa de tempo e custo, e compilador binário `PhSoft34`.

**Máquina**
- Controladoras LC-980S/LaserSoft por USB (FTDI `921600 8N1`) e Ethernet UDP.
- Telemetria, backup e comparação de parâmetros, escrita verificada de registradores e calibração.
- Leitura é sempre somente leitura; mover eixos ou disparar o laser exige confirmação explícita.

## Status do desenvolvimento

A evolução do canvas e das ferramentas segue um plano de [12 fases testáveis](docs/implementacao-canvas-tools/04-plano-de-fases-e-criterios-de-aceite.md).
Cada fase só começa depois que a anterior é testada e aprovada no `beeworks-native.exe`.

| Fase | Escopo | Status |
| :---: | :--- | :---: |
| 01 | Canvas e seleção idênticos ao CorelDRAW (zoom/pan, réguas, guias, *snap*) | ✅ Concluída |
| 02 | Ferramenta Forma / Nós (`F10`) | ✅ Concluída |
| 03 | Curvas: Bézier, Caneta, Mão Livre e Linha 2 Pontos | ✅ Concluída |
| 04 | Primitivas core: Retângulo, Elipse com alça de arco, Polígono e Estrela | ✅ Concluída |
| 05 | B-Spline, Espiral, Papel Gráfico, Formas Comuns, Impacto e arredondamento de cantos | 🧪 Em teste |
| 06 | Texto editável, texto em caixa e texto em curva | ⏳ Planejada |
| 07 | Borracha, reconhecimento de formas, limite e áspero | ⏳ Planejada |
| 08 | Conectores, cortar, legendas, tabelas e medição | ⏳ Planejada |
| 09 | Conta-gotas, picote, hachura vetorial e conversões | ⏳ Planejada |
| 10 | Efeitos paramétricos não destrutivos e mídia artística | ⏳ Planejada |
| 11 | Símbolos, estilos e gravação 2.5D/relevo | ⏳ Planejada |
| 12 | LaserSoft completo: protocolo, CAM e hardware real | ⏳ Planejada |

O histórico das entregas anteriores (workspace, nós, esboço paramétrico, dockers, CAM visual,
controladora e instalador) está em [`docs/README.md`](docs/README.md) e no [CHANGELOG](CHANGELOG.md).

## Arquitetura

```mermaid
flowchart TD
    NATIVE["beeworks-native<br/>(eframe / egui, GPU)"] --> APP["bw-app<br/>(estado, comandos, Undo)"]
    DESKTOP["beeworks-desktop<br/>(Tauri v2 + React)"] --> APP
    CLI["bw-cli<br/>(beeworks-cli)"] --> COMM
    CLI --> CAM
    CLI --> IMP
    APP --> CAD["bw-cad<br/>(geometria f64, nós, primitivas, cantos, booleanas, kerf)"]
    APP --> IMP["bw-import<br/>(SVG, DXF, PLT, PDF/AI, PWJ, raster)"]
    APP --> CAM["bw-cam<br/>(defeitos, ordem, lead, scanlines, PhSoft34)"]
    APP --> COMM["bw-comm<br/>(USB FTDI, UDP, LaserSession)"]
    CAM --> PROTO["bw-protocol<br/>(codificação 7-bit, registradores, telemetria)"]
    COMM --> PROTO
    IMP --> CAD
    CAM --> CAD
    CAD --> PROTO
```

As duas interfaces gráficas (nativa e Tauri) passam pelo mesmo `bw-app`: a regra de negócio,
o histórico de Desfazer e as validações ficam num lugar só e são cobertas por testes offline.
A CLI usa os motores diretamente, para diagnóstico e automação.

## Estrutura do repositório

```text
.
├── beeworks/                      # Workspace Rust
│   ├── apps/
│   │   ├── beeworks-native/       # Interface principal (eframe/egui, GPU)
│   │   │   └── src/tools/         # Uma ferramenta de canvas por módulo
│   │   └── beeworks-desktop/      # Interface Tauri v2 + React + TypeScript
│   ├── crates/
│   │   ├── bw-app/                # Estado da aplicação e API de comandos
│   │   ├── bw-cad/                # Motor vetorial
│   │   ├── bw-cam/                # Motor CAM e compilador PhSoft34
│   │   ├── bw-comm/               # Transportes USB/UDP e sessão da máquina
│   │   ├── bw-import/             # Importadores vetoriais e raster
│   │   ├── bw-protocol/           # Protocolo da controladora
│   │   └── bw-cli/                # beeworks-cli
│   └── scripts/verify.ps1         # Portão de qualidade obrigatório
├── docs/                          # Especificações, fases e referência das ferramentas
│   ├── implementacao-canvas-tools/
│   ├── tools/
│   └── images/                # Capturas de tela
├── id-visual/                     # Guia de identidade visual e logotipo
├── .agents/rules/                 # Regras permanentes de engenharia
└── .github/                       # CI e modelos de issue/PR
```

## Primeiros passos

### Requisitos

- Windows 10/11
- [Rust](https://rustup.rs/) estável (com `clippy`)
- [Node.js](https://nodejs.org/) 24+ (apenas para a interface Tauri e para o `verify.ps1`)

### Interface nativa (recomendada)

```powershell
cd beeworks
cargo run --release -p beeworks-native
```

O executável fica em `beeworks\target\release\beeworks-native.exe`.

### Interface Tauri

```powershell
cd beeworks\apps\beeworks-desktop
npm install
npm run tauri dev
```

### Linha de comando

```powershell
cd beeworks
cargo run -p bw-cli -- cad-demo                                  # motor CAD offline
cargo run -p bw-cli -- cam-plan peca.svg --kerf-mm 0.2 --lead line  # plano CAM de um arquivo
cargo run -p bw-cli -- import peca.svg --center --out-json saida.json
cargo run -p bw-cli -- scan                                      # procura controladoras (somente leitura)
```

Mais comandos em [`beeworks/README.md`](beeworks/README.md).

## Qualidade e testes

Toda alteração precisa passar pelo portão offline:

```powershell
powershell -ExecutionPolicy Bypass -File .\beeworks\scripts\verify.ps1
```

Ele executa, em ordem:

1. Verificação **zero vermelho** e build TypeScript/Vite da interface Tauri.
2. `cargo test --workspace` — mais de 180 testes de geometria, CAM, protocolo e ponta a ponta das ferramentas.
3. `cargo clippy --workspace --all-targets -- -D warnings` — nenhum aviso permitido.
4. Demonstrações offline da CLI.
5. Importação de SVG seguida de plano CAM completo.

O mesmo portão roda no GitHub Actions a cada *push* e *pull request* para `main`.

## Regras do projeto

- **Zero vermelho:** nenhum tom de vermelho em paletas, ícones ou alertas. Estados usam ouro `#F5B800`, azul `#38BDF8`, verde-água `#2DD4BF` e âmbar `#F59E0B`.
- **Segurança da máquina:** diagnóstico é somente leitura; mover eixos ou disparar o laser sempre pede confirmação.
- **Ferramentas completas:** cada ferramenta entra com `Esc` para cancelar, modificadores do Corel, um passo de Desfazer por operação, alças com *snap* e testes.
- **Clean-room:** as referências de terceiros ficam fora do versionamento e nunca são copiadas.

As regras completas estão em [`AGENTS.md`](AGENTS.md) e [`.agents/rules/`](.agents/rules/).

## Documentação

| Documento | Conteúdo |
| :--- | :--- |
| [`docs/README.md`](docs/README.md) | Índice técnico e histórico das entregas |
| [`docs/implementacao-canvas-tools/`](docs/implementacao-canvas-tools/README.md) | Arquitetura do motor do canvas e plano das 12 fases |
| [`docs/tools/`](docs/tools/INDEX.md) | Referência de cada ferramenta do canvas |
| [`docs/implementations/`](docs/implementations/) | Dossiê do sistema |
| [`id-visual/`](id-visual/) | Guia de identidade visual |
| [`CHANGELOG.md`](CHANGELOG.md) | Histórico de mudanças |
