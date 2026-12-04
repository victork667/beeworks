# Changelog

Mudanças relevantes do BeeWorks, da mais recente para a mais antiga.
O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e as mensagens de commit
seguem [Conventional Commits](https://www.conventionalcommits.org/pt-br/).

## [Não lançado]

### Adicionado — Fase 05 (em teste)
- Ferramenta **B-Spline**: pontos de controle com polígono tracejado azul, CVs *clamped*/*floating* (`V`),
  `Backspace`, deslocamento com botão direito, fechar com `Space`, extensão pelas pontas e edição no `F10`
  (`Tab`, `Numpad +/-`).
- **Espiral** (`A`) com fator de expansão contínuo (1–100) no modo logarítmico.
- **Papel Gráfico** (`G`) com `Ctrl` quadrado, `Shift` pelo centro e sem linhas duplicadas.
- **Formas Comuns** e **Impacto** paramétricos, com alça de glifo dourada/ciano.
- **Arredondamento de cantos vivos em qualquer objeto** (Arredondar, Concha, Chanfro): campo "Cantos" na
  barra de propriedades e uma alça por canto no `F10`. `Ctrl` arredonda só o canto agarrado.

### Adicionado — Fase 04
- Primitivas paramétricas que continuam editáveis após transformar: Retângulo (inclusive 3 pontos) com
  4 raios independentes, Elipse/Arco/Setor com alça azul, Polígono e Estrela complexa.
- Barra de propriedades das primitivas com "—" para valores mistos.
- Importador de projetos LaserSoft `.pwj`/`.pwjx`.

## Fase 03 — 2026-12-04
- Curvas Bézier, Caneta, Mão Livre e Linha 2 Pontos unificadas; Caneta distinta da Bézier clássica.
- Curvas Bézier abertas preservadas e retomadas ao trocar de ferramenta; ícones redesenhados.

## Fase 02 — 2026-12-03
- Ferramenta Forma (`F10`) completa: laço, junção por *snap*, operações em lote de nós,
  espelhamento/elástico e estilos de canto.

## Fase 01 — 2026-12-03
- Canvas modular fiel ao CorelDRAW: seleção em 2 estágios, zoom/pan, *snap* por aresta e barra de
  propriedades mista.
- Tema claro/escuro, ícones vetoriais e painel lateral compacto.

## Interface nativa — 2026-12-02 a 2026-12-03
- Extração do `bw-app` e nova interface nativa GPU (`eframe`/`egui`) com paridade de recursos com a
  versão Tauri.

## Entregas 1–7 (interface Tauri) — 2026-12-01 a 2026-12-02
- **Entrega 1:** workspace desktop Corel + LaserSoft com canvas a 60 FPS.
- **Entrega 2:** editor de nós Bézier, texto vetorial e refinos de UX.
- **Entrega 3:** esboço paramétrico, cotas inteligentes e formato de projeto nativo.
- **Entrega 4:** dockers, booleanas estendidas, matrizes e medição.
- **Entrega 5:** CAM visual, simulador 1x/5x/20x, economia *2-Opt* e preview raster.
- **Entrega 6:** controladora com ciclo seguro, backup e comparação, escrita verificada e instalador Windows.
- **Entrega 7:** correções de produção, diálogos nativos, tela de início, exportação EPS/AI/Raster/RD e
  ajustes do protocolo `PhSoft34` com a LC-980S.
