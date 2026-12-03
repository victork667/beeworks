# Especificação de Implementação — Motor do Canvas e Ferramentas (BeeWorks Native)

> Documento técnico de engenharia *clean-room* que traduz a arquitetura conceitual de [`docs/tools/`](../tools/INDEX.md) para a base Rust do **BeeWorks** ([`bw-cad`](../../beeworks/crates/bw-cad/src/lib.rs), [`bw-app`](../../beeworks/crates/bw-app/src/state.rs) e [`beeworks-native`](../../beeworks/apps/beeworks-native/src/app.rs)).

---

## 1. Objetivo e Princípios Invariantes

Esta especificação consolida como estruturar o **motor do canvas vetorial/raster** e o conjunto completo das **66 ferramentas/componentes do manifesto** em [`ferramentas/00-indice.md`](../tools/ferramentas/00-indice.md) para uma estação de trabalho **CAD/CAM de Corte e Gravação a Laser** de 60 FPS, eliminando gargalos de estado acoplado, mutações destrutivas por movimento de mouse e discrepâncias de usabilidade.

### Cinco Pilares Arquiteturais (Adaptados ao Laser CAD/CAM)

1. **Forma vira Geometria Editável (com Metadados Opcionais Não-Destrutivos):**
   Toda forma criada na mesa gera nós Bézier cúbicos em `Path2D` ([`geometry.rs`](../../beeworks/crates/bw-cad/src/geometry.rs)) imediatamente, permitindo edição ponto a ponto no `F10` (`NodeEdit`). Parâmetros vivos adicionais (como `Entity.corner_radii` hoje existente em [`document.rs`](../../beeworks/crates/bw-cad/src/document.rs#L89-L90), ou futuros parâmetros de elipse/arco, estrela e texto) vivem como metadados reversíveis que derivam `Path2D` até uma conversão explícita (`Ctrl+Q`).
2. **Três Caminhos de Custo Separados (`Preview` / `Arrasto Congelado` / `Commit`):**
   - **Preview:** desenho leve em overlay de viewport (`painter`), sem criar entidades no `Document`.
   - **Arrasto Congelado (`DeepFreezeHierarchy`):** durante `DraggingSelection`, `ResizingHandle`, `RotatingSelection`, `SkewingSelection` ou `DraggingNode`, o `Document` permanece imutável; o canvas aplica `Transform2D` em tela ou geometria transitória sobre o cache planificado (`FlattenCacheEntry`) e realiza **1 único commit com snapshot Undo/Redo** no `mouseUp`.
   - **Resultado Final (`Thaw`):** invalida seletivamente `entity_flatten_cache` e marca `cam_plan` para recálculo apenas após o fim da operação.
3. **Ferramenta como Máquina de Estados com Contexto Injetado (`BaseToolCore`):**
   Em vez de toda lógica residir em um único arquivo monolítico ([`canvas.rs`](../../beeworks/apps/beeworks-native/src/ui/canvas.rs) hoje com ~121 KB), cada ferramenta implementa uma trait de estado recebendo serviços injetados (`Document`, `CanvasCamera`, `AnchorManager`, `AppState`/transações, modificadores e HUD), mantendo políticas separadas de objeto (`ObjectPolicy`), seleção (`SelectionPolicy`) e fonte de propriedades (`ToolDataSource` com suporte a `"—"` para seleções mistas).
4. **Efeitos como Pilha de Receitas Reexecutáveis (`EffectRecipe`):**
   Efeitos vetoriais para laser (`Contour`, `Symmetry`, `Blend`, `Distortion`, `Envelope`) armazenam parâmetros na árvore do objeto sem destruir os nós originais, permitindo editar parâmetros ou remover efeitos a qualquer instante, e "achatar" (*bake*) somente na exportação ou compilação `bw-cam`.
5. **Regras Rígidas de Segurança e Identidade Visual BeeWorks:**
   - **ZERO VERMELHO:** Proibido usar tons de vermelho (`r > 170 && g < 80 && b < 80`) em paletas, alças, pré-visualizações ou alertas. Acentos: Ouro (`#F5B800`, `#FFD038`), Azul Preview (`#38BDF8`), Teal Pronto (`#2DD4BF`) e Âmbar Alerta (`#F59E0B`).
   - **Coordenadas em milímetros (`f64`)** no modelo; zoom e pan operam apenas na transformação lógica→tela da `CanvasCamera`.
   - **Testabilidade 100% offline** via [`verify.ps1`](../../beeworks/scripts/verify.ps1).

---

## 2. Mapa da Documentação de Implementação

| Documento | Conteúdo Principal | Base em `docs/tools/` |
| :--- | :--- | :--- |
| **Índice Mestre** (este arquivo) | Visão geral, fluxo de camadas Rust e matriz completa dos **66 componentes** | [`INDEX.md`](../tools/INDEX.md), [`00-indice.md`](../tools/ferramentas/00-indice.md) |
| **[01-motor-canvas-e-infra.md](./01-motor-canvas-e-infra.md)** | Pipeline vetorial + `RasterTileBank`, `FlattenCache`, 3 caminhos de custo, `ToolTrait`, `ToolDataSource`/`PartialDataSource`, `AnchorManager` (`IConstraint`), `SaveExitAndReturnState`, Zoom/Pan & Bookmarks | [`00-como-o-canvas-funciona.md`](../tools/00-como-o-canvas-funciona.md), [`08-navegacao-e-infra.md`](../tools/ferramentas/08-navegacao-e-infra.md), [`08-infraestrutura.md`](../tools/ferramentas/08-infraestrutura.md) |
| **[02-ferramentas-selecao-formas-e-curvas.md](./02-ferramentas-selecao-formas-e-curvas.md)** | Máquinas de estado e matemática para Seleção (`Pick` 2 estágios, pivô, contexto), Zoom/Pan, todas as Formas Geométricas (`3Pt`, `BSpline`, `Connect`, `Arc Handle`, `Spiral`, `Polygon/Star`, `GraphPaper`), e Curvas/Nós (`NodeEdit` completo, `AutoReduceNodes`, `Pen`/`Bezier`/`Freehand`, `Eraser`, `ShapeRecognition`, `Boundary`, `Roughen`) | [`01-selecao-e-visao.md`](../tools/ferramentas/01-selecao-e-visao.md), [`02-formas-geometricas.md`](../tools/ferramentas/02-formas-geometricas.md), [`03-curvas-e-nos.md`](../tools/ferramentas/03-curvas-e-nos.md) |
| **[03-objetos-texto-efeitos-e-atributos.md](./03-objetos-texto-efeitos-e-atributos.md)** | Motor de Texto editável + Texto em Curva, Tabelas sem sobreposição, Símbolos instanciados, Folhas de Estilo, `ConvertTo`, `Crop`, `Callout`, Pilha de Efeitos não-destrutivos (`Contour`, `Symmetry`, `Blend`, `Envelope`, `Distortion`, `DropShadow/Bevel/Extrude` p/ gravação 3D), Preenchimento/Hachura, Contorno tracejado/perfuração e Pincéis/Eyedropper | [`04-pintura-artistica.md`](../tools/ferramentas/04-pintura-artistica.md), [`05-preenchimento-e-contorno.md`](../tools/ferramentas/05-preenchimento-e-contorno.md), [`06-efeitos.md`](../tools/ferramentas/06-efeitos.md), [`07-objetos-e-texto.md`](../tools/ferramentas/07-objetos-e-texto.md) |
| **[04-plano-de-fases-e-criterios-de-aceite.md](./04-plano-de-fases-e-criterios-de-aceite.md)** | Cronograma granular em **12 fases testáveis** (`01` Canvas/Pick até `12` LaserSoft), estrutura modular e critérios de aceite | Consolidação `re_corel` + `re_lasersoft` |
| **[fases/fase-01-canvas-e-pick-corel.md](./fases/fase-01-canvas-e-pick-corel.md)** | **Fase 01:** Canvas puro Corel (`Pick Tool`, `Zoom/Pan` `F2`/`F3`/`F4`/`Space`, RMB-Marquee, Grupos `0..9`, Snap `Edge`, `"—"`) | [`01`](../tools/ferramentas/01-selecao-e-visao.md), [`08`](../tools/ferramentas/08-navegacao-e-infra.md) |
| **[fases/fase-02-forma-e-nos-f10.md](./fases/fase-02-forma-e-nos-f10.md)** | **Fase 02:** `Forma (F10)` completa (Laço `Alt`, `SnapToJoin`, Espelho `eCenterLine`, Alinhar/AutoReduce, cantos) | [`03-curvas-e-nos.md`](../tools/ferramentas/03-curvas-e-nos.md) |
| **[fases/fase-03-curvas-bezier-pen-freehand.md](./fases/fase-03-curvas-bezier-pen-freehand.md)** | **Fase 03:** `Bezier (B)` (`C`/`S`/`Alt`), `Pen` (`AutoAddDel`, `Esc` commit), `Freehand (F5)` e `Linha (L)` | [`03-curvas-e-nos.md`](../tools/ferramentas/03-curvas-e-nos.md) |
| **[fases/fase-04-primitivas-core.md](./fases/fase-04-primitivas-core.md)** | **Fase 04:** `Retângulo (F6/3Pt)`, `Elipse (F7/3Pt)` (**alça azul Arco/Setor**), `Polígono/Estrela Complexa (Y)` | [`02-formas-geometricas.md`](../tools/ferramentas/02-formas-geometricas.md) |
| **[fases/fase-05-bspline-espiral-grade.md](./fases/fase-05-bspline-espiral-grade.md)** | **Fase 05:** `BSpline` (ponta aberta, RMB move CVs, `V`), `Espiral (A)`, `Papel Gráfico (G)`, `Formas Comuns`, `Impacto` | [`02-formas-geometricas.md`](../tools/ferramentas/02-formas-geometricas.md) |
| **[fases/fase-06-texto-e-texto-em-curva.md](./fases/fase-06-texto-e-texto-em-curva.md)** | **Fase 06:** `Texto (F8)` *inline* no canvas, caixa *word-wrap* e Texto em Curva c/ *Tick Snap* | [`07-objetos-e-texto.md`](../tools/ferramentas/07-objetos-e-texto.md) |
| **[fases/fase-07-borracha-reconhecimento-boundary.md](./fases/fase-07-borracha-reconhecimento-boundary.md)** | **Fase 07:** `Eraser` (cápsula fechada + `Shift+Tab`), `Shape Recognition (14 classes)`, `Boundary`, `Roughen` | [`03-curvas-e-nos.md`](../tools/ferramentas/03-curvas-e-nos.md) |
| **[fases/fase-08-conectores-crop-callout-tabelas.md](./fases/fase-08-conectores-crop-callout-tabelas.md)** | **Fase 08:** `Connect` vivo, `Crop`, `Callout`, `Table` editável, `SmartDim (D)`, `Measure (M)` | [`02`](../tools/ferramentas/02-formas-geometricas.md), [`07`](../tools/ferramentas/07-objetos-e-texto.md) |
| **[fases/fase-09-eyedropper-picote-hachura-convert.md](./fases/fase-09-eyedropper-picote-hachura-convert.md)** | **Fase 09:** `EyeDropper (C)`, Picote (`Perforation Cut`), Hachura (`Crosshatch`) e `ConvertTo+` | [`05`](../tools/ferramentas/05-preenchimento-e-contorno.md), [`07`](../tools/ferramentas/07-objetos-e-texto.md) |
| **[fases/fase-10-efeitos-vivos-e-midia-artistica.md](./fases/fase-10-efeitos-vivos-e-midia-artistica.md)** | **Fase 10:** `Contour`, `Symmetry`, `Blend`, `Envelope/Perspective`, `Distortion`, `VariableOutline`, `ArtisticMedia` | [`04`](../tools/ferramentas/04-pintura-artistica.md), [`06`](../tools/ferramentas/06-efeitos.md) |
| **[fases/fase-11-simbolos-estilos-tiles-relevo.md](./fases/fase-11-simbolos-estilos-tiles-relevo.md)** | **Fase 11:** `Symbol`, `Styles`, `RasterTileBank`, `Bevel 2.5D`, `DropShadow`, `RasterStudio` (`PP*`) | [`00`](../tools/00-como-o-canvas-funciona.md), [`06`](../tools/ferramentas/06-efeitos.md), [`07`](../tools/ferramentas/07-objetos-e-texto.md) |
| **[fases/fase-12-lasersoft-protocolo-cam-maquina.md](./fases/fase-12-lasersoft-protocolo-cam-maquina.md)** | **Fase 12 (Última):** Correções LaserSoft (`Laser 2`, UDP `1025/1026`, escrita 14B, `WorkProcess`, Raster CAM, `RevlenLib`, `LimitspeedLib`) | `re_lasersoft` |

---

## 3. Arquitetura de Camadas no Workspace Rust

```mermaid
flowchart TD
    UI["beeworks-native UI (egui)<br/>Toolbar Flyouts, PropertyBar (DataSource), RightDock, Canvas"] -->|Despacha eventos + Contexto injetado| TM["ToolManager (Proposto)<br/>ToolTrait + SaveExitAndReturnState + Shortcuts"]
    TM -->|Preview / Drag congelado| CACHE["Render & Viewport Cache<br/>FlattenCacheEntry + BBox/Quadtree + RasterTileBank (Proposto)"]
    TM -->|FindClosestAnchor| SNAP["AnchorManager (IConstraint)<br/>bw-cad::snap + Guias + BBox arrastada"]
    TM -->|Commit atômico| APP["bw-app::AppState<br/>Undo/Redo, Parametrics, CAM Compile, IO"]
    APP --> CAD["bw-cad<br/>Path2D, hit_test, nearest_segment, Sketch, Text, Ops"]
    APP --> CAM["bw-cam<br/>Defeitos, In-to-Out, 2-Opt, PhSoft34"]
```

---

## 4. Matriz Completa dos 66 Componentes do Manifesto

A tabela abaixo mapeia integralmente os **66 componentes** catalogados em [`ferramentas/00-indice.md`](../tools/ferramentas/00-indice.md#L72-L136), indicando a aplicabilidade real para **Corte e Gravação a Laser** e o estado verificado hoje no código de `beeworks`.

> **Legenda de Status Atual:**
> - **Implementado:** fluxo funcional no canvas (`beeworks-native`) e motor (`bw-cad`/`bw-app`).
> - **Parcial:** núcleo parcial ou variante existente, faltando interações-chave especificadas em `docs/tools/`.
> - **Planejado:** especificado nesta documentação para desenvolvimento nas Fases A–E.
> - **Fora de Escopo Laser:** específico de suíte gráfica legada (VBA/VSTA, editor fotográfico dedicado, 3D nativo CAD proprietário), mantido apenas como referência ou coberto por alternativa laser.

### 4.1 Ferramentas e Componentes do Editor Vetorial (46 itens)

| # | Componente (`docs/tools`) | Família | Relevância Laser | Status Atual em `beeworks` | Mapeamento Atual / Plano |
|---:|---|---|---|---|---|
| 1 | `PickTool` | Seleção | Crítica | **Implementado (refino 2 estágios feito)** | `ToolKind::Select` — escala, rotação/skew 2 estágios, pivô, `Alt`-cruzamento, dir.-duplica, menu contexto. Falta *desacoplar em módulo próprio*. |
| 2 | `ZoomPanTool` | Visão / Infra | Crítica | **Implementado** | `ToolKind::Zoom` e `ToolKind::Pan` + `CanvasCamera` + `ViewBookmark` (`bars.rs`). Falta *pan por barra de espaço momentâneo* e *menu de contexto na lupa*. |
| 3 | `NodeEditTool` | Curvas e Nós | Crítica | **Parcial avançado** | `ToolKind::NodeEdit` — seleção múltipla, inserção/remoção em `t` exato, 4 cantos, *nudge* em lote. Faltam *marquee lasso*, *espelho de nós simétrico*, *alinhar/distribuir nós*, *AutoReduce* na barra. |
| 4 | `RectangleTool` | Formas | Crítica | **Implementado** | `ToolKind::Rect` (`F6`) + 4 raios de canto (`corner_radii`) editáveis no canvas e barra. |
| 5 | `ThreePtRectTool` | Formas | Alta | **Implementado** | `ToolKind::Rect3Pt` + `create_rect_3_points` (`Picking3Points`). |
| 6 | `EllipseTool` | Formas | Crítica | **Parcial** | `ToolKind::Ellipse` (`F7`) + modos `Full`/`Pie`/`Arc` na barra. Falta **alça azul interativa no canvas** para arrastar `ellipse_start_deg` / `ellipse_end_deg` após criar e conversão dinâmica sem recriar. |
| 7 | `ThreePtEllipseTool` | Formas | Alta | **Implementado** | `ToolKind::Ellipse3Pt` + `create_ellipse_3_points`. |
| 8 | `PolygonTool` | Formas | Alta | **Implementado** | `ToolKind::Polygon` (`Y`) + `ToolKind::Star` + `CommonShape` + `Impact`. |
| 9 | `SpiralTool` | Formas | Média | **Implementado** | `ToolKind::Spiral` (`A`) — simétrica (arquimediana) e logarítmica via `create_spiral`. |
| 10 | `GraphPaperTool` | Formas | Alta (gab. laser) | **Implementado** | `ToolKind::GraphPaper` (`G`) via `create_grid_lines_no_duplicates` (zero linhas duplas para não queimar borda duas vezes). |
| 11 | `LineTool` | Formas | Crítica | **Implementado** | `ToolKind::Line` (`L`) + `add_line` (2 pontos / polilinha via `Freehand`/`Bezier`). |
| 12 | `BSplineTool` | Formas | Média | **Planejado (Fase C)** | Pontos de controle $C^2$ que atraem a curva sem passar por eles, convertendo em Bézier cúbica ao commitar. |
| 13 | `ConnectTool` | Formas | Baixa/Média | **Planejado (Fase C)** | Conector vivo ligado a âncoras de duas entidades (atualiza ao mover objetos). |
| 14 | `BezierTool` | Curvas | Crítica | **Implementado** | `ToolKind::Bezier` (`B`) — nó a nó com tangentes simétricas ao arrastar. |
| 15 | `FreeHandTool` | Curvas | Média | **Parcial** | `ToolKind::Freehand` (`F5`) — captura pontos e simplifica com `simplify_polyline_rdp`. Falta slider de suavidade (`AutoReduce`) na Barra de Propriedades. |
| 16 | `PenTool` | Curvas | Alta | **Planejado (Fase B)** | Unificar com `BezierTool` adicionando segmento preview até o cursor + definição prévia de alça antes de soltar. |
| 17 | `SketcherTool` | Curvas/Esboço | Alta | **Implementado (variante CAD)** | Esboço paramétrico em `bw-cad::sketch`, `ToolKind::SmartDim` (`D`), restrições (`bars.rs`) e variáveis `fx`. |
| 18 | `ShapeRecognitionTool` | Curvas | Média | **Planejado (Fase C)** | Classificador pós-traço para linha, triângulo/retângulo/polígono, círculo e elipse perfeitos. |
| 19 | `BoundaryTool` | Curvas | Alta (corte) | **Parcial** | `auto_boundary_selection` existe no menu `Objeto`, mas falta expor como ferramenta/botão direto de fluxo contextual. |
| 20 | `EraserTool` | Curvas/Raster | Alta | **Planejado (Fase C)** | Borracha vetorial (divide e apaga segmentos dentro do raio do cursor) + borracha raster para máscaras de gravação. |
| 21 | `DrwRoughenTool` | Curvas | Baixa/Média | **Planejado (Fase C)** | Serrilhamento/rugosidade geométrica paramétrica (frequência e amplitude) no contorno vetorial. |
| 22 | `SmudgeTool` | Curvas/Raster | Baixa | **Planejado (Fase E / opcional)** | Escopo focado em retoque de bitmap de gravação raster; não prioritário para corte vetorial. |
| 23 | `TextTool` | Texto | Crítica | **Parcial** | `ToolKind::Text` (`F8`) gera texto vetorizado imediatamente via `vectorize_text`. Faltam **modelo fonte editável** (`TextEntity`), **edição inline no canvas**, **quebra automática em caixa** e **Texto em Curva** (`FitToPath`). |
| 24 | `TableTool` | Objetos | Média | **Parcial** | `ToolKind::TableGrid` gera grade sem duplicatas (`add_table_grid`). Falta container celular editável com texto por célula e mesclagem. |
| 25 | `SymbolTool` | Objetos | Alta (produção) | **Planejado (Fase D)** | Biblioteca de símbolos (`SymbolDef` + instâncias sincronizadas para gabaritos repetidos em chapa). |
| 26 | `StylesTool` | Objetos | Média | **Planejado (Fase D)** | Estilos nomeados combinando camada laser, modo (`Cut`/`Engrave`), cor Zero-Red e atributos. |
| 27 | `ConvertToTool` | Objetos | Crítica | **Parcial** | `convert_to_curves` (`Ctrl+Q`) existe no `bw-app`. Faltam **Contorno → Objeto** (expansão de espessura de linha para corte) e **Vetor → Bitmap** (rasterização para gravação). |
| 28 | `CropTool` | Objetos | Média | **Planejado (Fase C)** | Recorte retangular sobre seleção (trim em caixa) ou corte de bitmap/mesa. |
| 29 | `ObjectProperties` | Infra/UI | Crítica | **Parcial** | Painel direito (`right_dock.rs`) + `PropertyBar` (`bars.rs`). Falta generalizar via `PartialDataSource` com marcador `"—"` em seleção heterogênea. |
| 30 | `FillTool` | Preench./CAM | Alta (gravação) | **Parcial** | Cor sólida por camada/swatch Zero-Red (`palette.rs`). Faltam **Hachura Vetorial (`Crosshatch`)** direta para gravação e gradientes para gravação 3D. |
| 31 | `OutlineTool` | Contorno/CAM | Alta | **Parcial** | Traço desenhado pela cor da camada/paleta. Faltam **estilo tracejado / picote (`Perforation Cut`)** com passo configurável para dobra/vinco a laser e **pontas/setas**. |
| 32 | `TransparencyTool` | Preenchimento | Média (gravação) | **Planejado (Fase E)** | Transparência uniforme/gradiente aplicada principalmente à composição de gravação raster/escala de potência. |
| 33 | `MeshFillTool` | Preenchimento | Baixa | **Fora do Escopo Prioritário** | Voltado a ilustração fotorrealista; impacto pequeno em corte laser (potencial futuro apenas para mapas 3D de relevo). |
| 34 | `EyeDropperTool` | Atributos | Média | **Planejado (Fase C)** | Captura camada, cor/potência e atributos de estilo de um objeto/pixel e aplica em outros objetos com 1 clique. |
| 35 | `VariableOutlineTool` | Pintura Vetor. | Média | **Planejado (Fase D)** | Perfil de espessura variável ao longo da curva convertível em contorno fechado via `offset_path` variável. |
| 36 | `ArtisticMediaTool` | Pintura Vetor. | Média | **Planejado (Fase D)** | Modos Caligráfico e `Sprayer` de símbolos ao longo de um caminho (gera curvas editáveis cortáveis/graváveis). |
| 37 | `PainterTool` | Pintura Raster | Baixa (gravação) | **Fora do Escopo Prioritário** | Motor fluido LBM não agrega ao corte; só retoque de máscara bitmap na Fase E. |
| 38 | `ContourTool` | Efeitos | Crítica (laser) | **Parcial** | `offset_copies` no modal Matriz/Contorno e `offset_selection`. Falta promover para **efeito não-destrutivo vivo** (`ContourEffect` com passos internos/externos ajustáveis). |
| 39 | `BlendTool` | Efeitos | Média | **Planejado (Fase D)** | Interpolação paramétrica de N passos entre dois caminhos (padrões/luminárias/grades paramétricas). |
| 40 | `DistortionTool` | Efeitos | Baixa/Média | **Planejado (Fase D)** | `Push/Pull`, `Zipper`, `Twister` sobre `Path2D` com parâmetros reversíveis. |
| 41 | `EnvPerspTool` | Efeitos | Média | **Planejado (Fase D)** | Caixa de envelope/perspectiva reversível (matriz projetiva ou Bézier 3×3) antes do *bake*. |
| 42 | `SymmetryTool` | Efeitos | Alta (artesanato) | **Planejado (Fase D)** | Espelhamento vivo axial/radial em tempo real (mandalas e peças simétricas). |
| 43 | `LiveShapeTool` | Efeitos | Alta | **Parcial** | `Entity.corner_radii` já vive editável em retângulos; expandir conceito para estrela, polígono e arco vivos. |
| 44 | `DropShadowTool` | Efeitos | Baixa (raster) | **Planejado (Fase E / raster)** | Útil para gerar fundo sombreado em gravações de placa; saída raster para `RasterEntity`. |
| 45 | `ExtrudeTool` | Efeitos | Baixa (raster) | **Planejado (Fase E / raster)** | Renderização 3D rasterizada opcional (não gera corte direto sem contorno). |
| 46 | `BevelTool` | Efeitos | Média (gravação 3D) | **Planejado (Fase E / relevo)** | Mapa de altura (*heightmap* em tons de cinza) ideal para **gravação em relevo 2.5D** em madeira/acrílico via potência variável. |

> **Observações do Índice de Famílias:** `CalloutTool` (descrita em [`07-objetos-e-texto.md`](../tools/ferramentas/07-objetos-e-texto.md#L241-L268)) e `CrlImgToolbox` ([`04-pintura-artistica.md`](../tools/ferramentas/04-pintura-artistica.md#L299-L310)) também estão especificadas nos arquivos de família; no **BeeWorks**, o conjunto inclui ainda ferramentas específicas de CAD/CAM ausentes na suíte puramente gráfica: `SmartDim` (`D`), `Measure` (`M`) e `Simulate` (`S`).

### 4.2 Integrações, Exclusivos de Outro Produto, Foto (`PP*`) e Núcleo Base (20 itens restantes)

| # | Componente (`docs/tools`) | Categoria | Aplicabilidade ao BeeWorks | Destino Arquitetural |
|---:|---|---|---|---|
| 47 | `PluginBaseToolCore` | Infraestrutura | **Crítica** | Traduzida para o trait **`CanvasTool` + `ToolServices`** (`01-motor-canvas-e-infra.md`). |
| 48 | `CircleTool` | Designer | Substituída | Já coberta integralmente por `EllipseTool` (`Shift` = círculo 1:1). |
| 49 | `Import3D` | Designer | Fora do Escopo 2D Laser | Fora do escopo do editor 2D; se necessário no futuro, apenas projeção STL/OBJ → slices 2D (slicer). |
| 50 | `MacroManager` | Automação | Média (longo prazo) | Futuro suporte a *scripts/batch* via `beeworks-cli` e macros JSON de parametrização (`fx`). |
| 51 | `VstaIntegration` | Automação legada | Fora do Escopo | Específico .NET Windows legado; substituído por API Rust/`bw-cli`. |
| 52 | `VbaIntegration` | Automação legada | Fora do Escopo | Específico COM/VBA legado; substituído por variáveis `fx` e scripts Rust. |
| 53 | `PdfCompare` | Utilitário | Baixa | Ferramenta externa opcional de revisão; `bw-import` já importa PDF/AI vetorialmente. |
| 54 | `CrlFX` | Filtros Bitmap | Média (gravação) | Equivalente aos filtros de preparo raster em `bw-cad::Document::RasterPipeline` (dither, contraste, brilho, inversão). |
| 55–65 | `PPBRUSH`, `PPCROP`, `PPEYEDROP`, `PPFILL`, `PPMASK`, `PPNODE`, `PPSHAPE`, `PPTEXT`, `PPTRANS`, `PPZOOM`, `PPWEB` (11 itens) | Editor de Foto (`PP*`) | **Adaptação seletiva para Gravação Raster** | Não faz sentido replicar um clone de editor fotográfico completo no CAD laser; porém `PPCROP` (recorte de bitmap), `PPEYEDROP` (amostra de cinza), `PPMASK` (remoção/recorte de fundo p/ gravação) e `PPBrush` simples de máscara integram o módulo **`RasterStudio`** sobre [`RasterTileBank`](./01-motor-canvas-e-infra.md#3-banco-de-ladrilhos-raster-rastertilebank). |
| 66 | `PPPrepAndStretch` | Editor de Foto | Baixa (gravação) | Ajuste de proporção/DPI/remuestragem de `RasterEntity` para resolução de ponto da mesa laser. |
