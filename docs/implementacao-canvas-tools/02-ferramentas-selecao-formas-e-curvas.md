# 02 — Ferramentas de Seleção, Formas Geométricas, Curvas e Nós

> Base conceitual: [`01-selecao-e-visao.md`](../tools/ferramentas/01-selecao-e-visao.md), [`02-formas-geometricas.md`](../tools/ferramentas/02-formas-geometricas.md) e [`03-curvas-e-nos.md`](../tools/ferramentas/03-curvas-e-nos.md).

---

## 1. Família Seleção e Visão (`01-selecao-e-visao.md`)

### 1.1 `PickTool` (`ToolKind::Select` · Atalho `V` ou `Barra de Espaço` alternado)
- **Já implementado em [`canvas.rs`](../../beeworks/apps/beeworks-native/src/ui/canvas.rs):**
  - 2 estágios na seleção: 1º clique seleciona e mostra **8 alças de escala** + **`X` central**; 2º clique em objeto já selecionado alterna `SelectionTransformMode::{Scale, RotateSkew}` com **4 alças de rotação nos cantos**, **4 alças de inclinação (`Skew`) nos meios** e **pivô arrastável (`DraggingPivot`)**.
  - Trava angular de `15°` com `Ctrl` na rotação; `Ctrl` no resize escala a partir do centro; `Shift` mantém proporção (`keep_aspect`); `Shift+clique` adiciona/remove da seleção; `Alt+arrasto` ativa seleção por **cruzamento** (contorno pontilhado ciano); botão direito durante arrasto marca `duplicate_on_drop = true` (fantasma no canvas + duplicata no `mouseUp`).
  - Duplo clique em curva abre `ToolKind::NodeEdit`.
- **Evoluções planejadas:**
  - Duplo clique em entidade com `EntitySourceMeta::Text` (quando implementada) abre diretamente o editor inline de texto no canvas em vez de `NodeEdit`.
  - Seleção através de grupos e objetos sobrepostos com `Alt+clique` (ciclo *dig-through* no `hit_test_entity` para alcançar objetos abaixo do topo).
  - Extrair toda a lógica de `Select` para `apps/beeworks-native/src/tools/pick.rs`.

---

## 2. Família Formas Geométricas (`02-formas-geometricas.md`)

Regra comum a todas as ferramentas de criação:
- `MouseMove` calcula apenas a `BBox2` ou eixos provisórios e desenha **overlay leve** (moldura azul `#38BDF8` + HUD de medidas ao lado do cursor via `draw_live_hud`).
- `Ctrl` força proporção 1:1 (ou trava ângulo de `15°` em linhas/3-pontos); `Shift` cria a partir do centro; `Esc` cancela criação sem sujar `Undo`.
- `MouseUp` executa 1 chamada em `bw-app` criando o `Path2D` com nós Bézier reais.

### 2.1 `RectangleTool` (`F6`) & `ThreePtRectTool`
- **Atual:** `Path2D::rectangle` gera 4 ou 8 nós Bézier com `Entity.corner_radii = Some([r; 4])`; `create_rect_3_points` cria retângulo inclinado em 2 estágios (linha base inclinada + altura perpendicular).
- **Melhoria (`[PROPOSTO]`):**
  - Ao arrastar canto em `NodeEdit`, suportar também `Alt` para alternar estilo de canto entre **Arredondado (`Fillet`)**, **Recortado/Vieira (`Scallop`)** e **Chanfrado (`Chamfer`)** (armazenado junto a `corner_radii` para corte técnico de peças de encaixe/chapas).

### 2.2 `EllipseTool` (`F7`) & `ThreePtEllipseTool`
- **Atual:** gera 4 nós Bézier de quadrante usando constante tangente $\frac{4}{3}\tan\left(\frac{\pi}{8}\right) \approx 0.55228475$; aceita `EllipseMode::{Full, Pie, Arc}` com `ellipse_start_deg` / `ellipse_end_deg` na Barra de Propriedades.
- **Gap a implementar (`[PROPOSTO]` — conforme [`02-formas-geometricas.md` §Alças de edição](../tools/ferramentas/02-formas-geometricas.md#L133-L181)):**
  - Guardar metadados não-destrutivos `EllipseMeta { center, rx, ry, rot_rad, mode, start_deg, end_deg, clockwise }` opcionalmente na `Entity` recém-criada.
  - Expor **alça azul (`#38BDF8`) interativa no contorno** quando selecionada no `Pick` ou `NodeEdit`: arrastar pelo lado de **fora** gera **Arco** aberto; arrastar pelo lado de **dentro** gera **Setor (`Pie`)** fechado pelo centro, recalculando os nós sem destruir e recriar a entidade.

### 2.3 `PolygonTool` (`Y`), `Star`, `SpiralTool` (`A`), `GraphPaperTool` (`G`), `Impact`, `CommonShape`, `LineTool` (`L`)
- **Atual:** todos presentes em `ToolKind` e apoiados pelas funções puras de [`bw-cad/src/nodes.rs`](../../beeworks/crates/bw-cad/src/nodes.rs): `create_star_or_polygon`, `create_spiral`, `create_grid_lines_no_duplicates`, `create_impact_lines` e `create_common_shape`.
- **Refinos (`[PROPOSTO]`):**
  - **Estrela Complexa (`PolygonTool`):** adicionar modo *complex star* (entrelaçada com passo configurável > 1 para vértices internos) e cache de geração (`PolygonCache`).
  - **Espiral (`SpiralTool`):** adicionar controle contínuo do fator de expansão `exp_factor` (em vez de apenas booleano `spiral_log`), permitindo ajuste fino entre espaçamento constante ($E = 1.0$) e logarítmico ($E > 1.0$).
  - **`NodeEdit` em polígonos simétricos:** quando `LiveShapeMeta::Polygon` estiver presente, mover um vértice no `NodeEdit` opcionalmente replica a deformação simetricamente em todas as pontas/lados.

### 2.4 `BSplineTool` — Curva B-Spline Cúbica (`[PROPOSTO · Fase C]`)
- **Diferença fundamental para `Bezier` ([`02-formas-geometricas.md`](../tools/ferramentas/02-formas-geometricas.md#L354-L378)):**
  - Cliques do usuário posicionam **pontos de controle (CVs)** `P_0..P_n`, **fora da curva**, ligados visualmente por um polígono guia tracejado em azul `#38BDF8`.
  - A curva resulta da avaliação uniforme cúbica $C^2$ (ou *clamped* nos extremos para ancorar início/fim quando aberta): para cada trecho $[P_i, P_{i+1}, P_{i+2}, P_{i+3}]$, os nós Bézier cúbicos exatos são obtidos pela conversão de base B-Spline → Bézier:
    - $B_0 = \frac{P_i + 4 P_{i+1} + P_{i+2}}{6}$, $\quad B_1 = \frac{2 P_{i+1} + P_{i+2}}{3}$, $\quad B_2 = \frac{P_{i+1} + 2 P_{i+2}}{3}$, $\quad B_3 = \frac{P_{i+1} + 4 P_{i+2} + P_{i+3}}{6}$.
  - Armazenar `LiveShapeMeta::BSpline { control_points, closed }` na `Entity` permite editar pontos de controle suavemente no `F10` antes de `Ctrl+Q` (`ConvertToCurves`), enquanto `Path2D` já recebe os segmentos Bézier exatos para render e CAM.

### 2.5 `ConnectTool` — Conector Vivo entre Objetos (`[PROPOSTO · Fase C]`)
- **Mecânica ([`02-formas-geometricas.md`](../tools/ferramentas/02-formas-geometricas.md#L381-L404)):**
  - 1º clique anexa a uma âncora de `Entity A` (`(entity_id, anchor_kind_or_node)`); 2º clique anexa a `Entity B`.
  - Suporta modos **Linha Reta**, **Ângulo Reto (Ortogonal para diagramas/esquemas técnicos)** e **Curva S**.
  - Sempre que `Entity A` ou `Entity B` for movida ou escalada no `bw-app`, um passo de propagação pós-transformação recalcula automaticamente o `Path2D` dos conectores dependentes (`connector_meta`).

---

## 3. Família Curvas e Nós (`03-curvas-e-nos.md`)

### 3.1 `NodeEditTool` (`F10`) — Máquina de Estados Completa
- **Já implementado:** hot-track visual em hover, seleção única e múltipla (`Shift+clique` + `MarqueeNodes` box), seleção e destaque de segmento clicado, duplo clique em segmento insere nó no parâmetro `t` exato (`Path2D::nearest_segment` + `insert_node_de_casteljau`), duplo clique em nó deleta, alças Bézier diretas, 4 alças de raio de canto em retângulos (`Ctrl` solto = os 4 juntos, `Ctrl` pressionado = 1 canto), `Del` remove selecionados em lote e setas executam *nudge* em lote (`move_nodes_batch`).
- **Funcionalidades faltantes da especificação (`[PROPOSTO]`):**
  1. **Seleção Irregular / Laço (`IrrMarqueeSelection`):** com `Alt+arrasto` vazio no `F10`, desenhar laço poligonal livre e testar ponto-em-polígono contra os nós da entidade selecionada.
  2. **Espelhamento Simétrico ao Editar Nós (`PrepareForMirror` / `ToggleMirrorHor` / `ToggleMirrorVer`):** toggles na Barra de Propriedades do `F10` que emparelham nós opostos da seleção pelo eixo X/Y da BBox durante o arrasto.
  3. **`SnapToJoin` Automático durante Arrasto de Nó:** ao soltar um nó terminal de subcaminho aberto a `< snap_radius` do outro extremo aberto, unir os nós (`join_end_nodes`) e emitir toast de confirmação para fechar o contorno antes do corte laser.
  4. **Alinhar / Distribuir Nós & Suavizar (`AutoReduceNodes`):**
     - `AlignNodes` (Alinhar nós selecionados horizontal ou verticalmente no F10).
     - `DistributeNodes` (espaçar uniformemente nós intermediários entre extremos).
     - `ReverseSubpaths` (inverter sentido horário/anti-horário — útil para direção de corte e *lead-in*).
     - `AutoReduceNodes` (slider de tolerância Ramer-Douglas-Peucker usando `simplify_polyline_rdp` adaptado para preservar arcos Bézier dentro da tolerância em mm).

### 3.2 Unificação `BezierTool` (`B`), `FreehandTool` (`F5`) e `PenTool` (`[PROPOSTO · Fase B]`)
Seguindo [`03-curvas-e-nos.md` §Bezier/FreeHand/Pen](../tools/ferramentas/03-curvas-e-nos.md#L217-L249):
- Extrair um núcleo único **`BezierFreehandCore`**:
  - **Modo `Bezier`:** clique cria vértice; clique-arrasto define tangentes simétricas no próprio nó; Enter ou clique no nó inicial fecha; Esc encerra aberta.
  - **Modo `Pen` (Novo):** sempre desenha segmento **preview pontilhado em `#38BDF8`** do último nó até a posição atual do cursor; se houver tangente anterior, desenha a curva Bézier viva antes mesmo de clicar; clique adiciona ponto, clique-arrasto molda a curva de saída; botão direito ou `Esc` finaliza aberta.
  - **Modo `Freehand`:** acumula pontos densos durante o arrasto, aplica filtro angular/distância + slider `Suavidade` (tolerância RDP de `0.15 mm` a `2.0 mm` na Barra de Propriedades) antes do commit e fecha automaticamente se o final terminar dentro do raio de snap do ponto inicial.

### 3.3 `EraserTool` (`[PROPOSTO · Fase C]`) — Borracha Vetorial e Raster
- **Modo Vetorial (prioritário para laser):**
  - Recebe espessura/raio em milímetros (círculo de cursor em `#38BDF8`).
  - Ao arrastar sobre qualquer entidade selecionada (ou visível se nenhuma selecionada):
    - Calcula interseção da cápsula/círculo da borracha com os segmentos planificados/Bézier de `Path2D`.
    - Divide contornos fechados removendo o trecho cortado e opcionalmente fecha as duas novas extremidades se a opção `Fechar caminhos ao apagar` estiver ativa (essencial para corte laser sem caminhos abertos acidentais!).
- **Modo Raster:** se o objeto alvo for um `RasterEntity` apoiado por [`RasterTileBank`](./01-motor-canvas-e-infra.md#3-banco-de-ladrilhos-raster-rastertilebank), pinta alfa/branco `0` nos tiles tocados usando o pincel circular (1 passo de undo por lote de tiles no `mouseUp`).

### 3.4 `ShapeRecognitionTool` — Desenho Inteligente (`[PROPOSTO · Fase C]`)
- **Fluxo automático pós-traço ([`03-curvas-e-nos.md`](../tools/ferramentas/03-curvas-e-nos.md#L299-L320)):**
  1. Usuário desenha traço livre rápido.
  2. `simplify_polyline_rdp` reduz ruído manual.
  3. **Classificador geométrico puro em `bw-cad`:**
     - **Aberto + 2 vértices simplificados** → cria `Linha 2 Pontos`.
     - **Fechado (extremos próximos)** → calcula erro quadrático contra círculo/elipse de mínimos quadrados da `BBox2`:
       - Se erro normalizado $< 6\%$: gera `Path2D::ellipse` (círculo perfeito se razão de eixos $\in [0.85, 1.15]$).
       - Se polígono simplificado tem **4 vértices** com ângulos próximos a $90^\circ$ ($\pm 18^\circ$): gera `Path2D::rectangle` (alinhado ao eixo principal ou inclinado).
       - Se **3 a 8 vértices** com lados regulares: gera polígono ou triângulo ajustado.
     - Caso não case nenhuma forma regular, cai graciosamente em curva suavizada `Freehand`.

### 3.5 `BoundaryTool` & `DrwRoughenTool`
- **`BoundaryTool` (`[Parcial → Promover na Fase C]`):** a operação `auto_boundary_selection` já existe em [`bw-cad/src/ops.rs`](../../beeworks/crates/bw-cad/src/ops.rs) e [`bw-app/src/state.rs`](../../beeworks/crates/bw-app/src/state.rs#L2345). Falta expor como ferramenta/botão direto contextual ao selecionar 2+ formas e na família de modelagem, criando um único contorno externo para corte em volta de artes compostas.
- **`DrwRoughenTool` (`[PROPOSTO · Fase C]`):** amostragem uniforme ao longo do comprimento de arco de `Path2D` com passo `frequência` (ex.: `0.5..10 mm`), deslocando os nós amostrados ao longo da normal local com amplitude configurável (`±mm`, semente determinística + variação gaussiana/triangular opcional) para criar bordas artesanais cortáveis a laser.
