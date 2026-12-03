# 01 — Motor do Canvas 60 FPS e Infraestrutura de Ferramentas

> Base conceitual: [`00-como-o-canvas-funciona.md`](../tools/00-como-o-canvas-funciona.md), [`08-navegacao-e-infra.md`](../tools/ferramentas/08-navegacao-e-infra.md) e [`08-infraestrutura.md`](../tools/ferramentas/08-infraestrutura.md).
> Base Rust atual: [`bw-cad`](../../beeworks/crates/bw-cad/src/lib.rs), [`ui_state.rs`](../../beeworks/apps/beeworks-native/src/ui_state.rs) e [`canvas.rs`](../../beeworks/apps/beeworks-native/src/ui/canvas.rs).

---

## 1. Modelo de Dados Unificado (Página → Camada → Entidade → Nó)

No BeeWorks, a separação entre geometria vetorial de corte/gravação e superfície raster segue estritamente duas árvores coordenadas no `Document`:

```
Document (bed_width_mm, bed_height_mm, origin: BedOrigin)
 ├─ layers: Vec<Layer> + layer_presets: BTreeMap<u8, LayerParams>
 ├─ entities: Vec<Entity>               ← Vetores editáveis ponto a ponto (WObjectNode)
 │   ├─ id, layer_id, group_id          ← Organização estrutural (WGroupNode / WStructuralNode)
 │   ├─ path: Path2D (SubPath → Vec<BezierNode>)
 │   ├─ corner_radii: Option<[f64; 4]>  ← Estado vivo editável do retângulo
 │   ├─ source_meta: Option<EntitySourceMeta>   [PROPOSTO: TextModel / SymbolRef / LiveShape]
 │   └─ effects: Vec<EffectRecipe>              [PROPOSTO: pilha não-destrutiva]
 └─ rasters: Vec<RasterEntity>          ← Imagens de gravação (halftone/dither/3D)
     └─ backed by RasterTileBank (~512×512 RGBA / ~1 MiB por ladrilho)  [PROPOSTO]
```

### Regra de Coordenadas Lógicas × Tela
- **Modelo (`bw-cad`):** sempre em milímetros reais (`Point2 { x: f64, y: f64 }`). Nenhuma operação de `Zoom`, `Pan` ou arrasto temporário muta os pontos do `Document`.
- **Câmera (`CanvasCamera` em [`ui_state.rs`](../../beeworks/apps/beeworks-native/src/ui_state.rs#L248-L321)):** converte `world_to_screen` e `screen_to_world` usando `center_mm` e `px_per_mm`.
- **Precisão adaptativa de tesselação:** ao planificar curvas Bézier (`Path2D::flatten(tol_mm)`), a tolerância acompanha o zoom atual (`(0.25 / px_per_mm).clamp(0.02, 0.45)`), mantendo curvas suaves no zoom máximo sem desperdiçar vértices no zoom mínimo.

---

## 2. Os Três Caminhos de Custo Separados & Caches de Render

Seguindo a lição de [`00-como-o-canvas-funciona.md` §8](../tools/00-como-o-canvas-funciona.md#L156-L168), o viewport nunca recalcula o documento inteiro a cada movimento de mouse.

### 2.1 Estado Atual já Implementado
- **`FlattenCacheEntry` + `UiState::cached_flatten` ([`ui_state.rs`](../../beeworks/apps/beeworks-native/src/ui_state.rs#L557-L561)):** calcula hash FNV-1a dos nós/alças de cada `Entity` + bucket de tolerância; se inalterado, reutiliza as polilinhas já tesseladas.
- **Drag Congelado (`DeepFreezeHierarchy`):** em `CanvasInteraction::{DraggingSelection, ResizingHandle, RotatingSelection, SkewingSelection}`, `draw_entities` usa `compute_preview_transform` e transforma os pontos já planificados em memória de render sem tocar no `AppState`; na soltura (`drag_stopped`), executa uma única chamada em `bw-app` com 1 único snapshot `Undo`.
- **Preview Transitório de Nó:** em `CanvasInteraction::{DraggingNode, DraggingBezierHandle, DraggingCornerHandle}`, `draw_transient_node_preview` clona apenas a entidade manipulada, aplica o preview pontual e commita em lote apenas no `drag_stopped`.

### 2.2 Evoluções Planejadas de Performance (`[PROPOSTO]`)
1. **Viewport Frustum Culling + Spatial Index:** armazenar `bbox_mm` pré-calculado por `Entity` (junto ao `FlattenCacheEntry`) e pular entidades cuja `BBox2` não intercepte a viewport visível (`bed_visible_bbox`). Para documentos com >5.000 objetos, manter grade espacial simples (*uniform grid*) para `hit_test_entity` e *marquee* em $O(k)$ ao invés de $O(N)$.
2. **Invalidação de CAM Desacoplada:** durante qualquer edição contínua no canvas, invalidar `cam_plan` como sujo (`cam_dirty = true`) sem disparar reordenação `In-to-Out`/`2-Opt` automaticamente a cada nó movido; recompilar apenas sob demanda ou no modo `Simulate`.

---

## 3. Banco de Ladrilhos Raster (`RasterTileBank`) `[PROPOSTO]`

Para gravação de imagens grandes (`BMP`/`PNG`/`TIFF`, gravação em relevo/escala de cinza e edição com `Eraser` / máscara raster sem travar a RAM), aplicar exatamente o modelo de ladrilhos de [`00-como-o-canvas-funciona.md` §2–3](../tools/00-como-o-canvas-funciona.md#L42-L73):

```rust
// [PROPOSTO] crates/bw-cad/src/raster_tiles.rs
pub const TILE_SIDE_PX: usize = 512; // 512x512x4 = 1.048.576 bytes (~1 MiB)

pub enum TileStorage {
    Constant([u8; 4]),         // IsConstant: tile uniforme ocupa 4 bytes, zero alocação 1 MiB
    Bitmap(Arc<Vec<u8>>),      // Buffer RGBA/Luma; Arc permite Copy-on-Write (IsAliased)
    Spilled(PathBuf),          // DiskAddr: spill temporário quando orçamento de RAM atingir limite
}

pub struct RasterTile {
    pub storage: TileStorage,
    pub dirty: bool,           // IsCacheDirty
    pub touched: bool,         // IsTileTouched (evita processar tiles não tocados)
    pub undone: bool,          // IsUndone (undo por ladrilho, não por imagem inteira!)
}
```

**Regras operacionais do Banco de Ladrilhos:**
- **Orçamento de memória configurável** (piso de 8 tiles / 16 MiB) com política LRU para *spill* em arquivo temporário.
- **Undo granular por ladrilho:** ao pintar máscara ou apagar parte de uma imagem com `EraserTool`, cada passo de Undo guarda apenas os `Arc<Tile>` tocados (`touched == true`), economizando >95% de memória em relação a duplicar o bitmap inteiro.
- **Pipeline de composição/preview separado:** edição em tela compõe apenas os tiles dentro da área visível na escala corrente do viewport; a rasterização `DitherAlgorithm` (Floyd-Steinberg / Stucki / Jarvis / Threshold) continua rodando para gerar `bw-cam` scanlines.

---

## 4. Contrato Desacoplado de Ferramenta (`BaseToolCore`) `[PROPOSTO]`

Atualmente, o arquivo [`canvas.rs`](../../beeworks/apps/beeworks-native/src/ui/canvas.rs) concentra entrada de mouse, máquina de estados de todas as 22 `ToolKind`, renderização e menus de contexto. Para suportar as 46+ ferramentas vetoriais com manutenção limpa, refatorar seguindo o modelo `Tool` + `Core` + `Services`:

```rust
// [PROPOSTO] apps/beeworks-native/src/tools/mod.rs
pub struct ToolContext<'a> {
    pub app: &'a mut AppState,
    pub ui_state: &'a mut UiState,
    pub viewport: egui::Rect,
    pub pointer_world_mm: Option<Point2>,
    pub modifiers: egui::Modifiers,
    pub shift_down: bool,
    pub ctrl_down: bool,
    pub alt_down: bool,
    pub is_tablet_pressure: Option<f32>, // IsPenTabletInUse
}

pub trait CanvasTool {
    fn kind(&self) -> ToolKind;
    fn on_enter(&mut self, ctx: &mut ToolContext<'_>) {}
    fn on_exit(&mut self, ctx: &mut ToolContext<'_>) {}

    fn on_mouse_down(&mut self, ctx: &mut ToolContext<'_>, btn: egui::PointerButton, pos_mm: Point2, click_count: u8);
    fn on_mouse_move(&mut self, ctx: &mut ToolContext<'_>, pos_mm: Point2);
    fn on_mouse_up(&mut self, ctx: &mut ToolContext<'_>, btn: egui::PointerButton, pos_mm: Point2);
    fn on_key_down(&mut self, ctx: &mut ToolContext<'_>, key: egui::Key) -> bool { false }

    fn draw_overlay(&self, ctx: &ToolContext<'_>, painter: &egui::Painter) {}
    fn cursor_icon(&self, ctx: &ToolContext<'_>) -> egui::CursorIcon { egui::CursorIcon::Crosshair }
    fn context_menu(&mut self, ui: &mut egui::Ui, ctx: &mut ToolContext<'_>) {}
}
```

### 4.1 `SaveExitAndReturnState` (Ferramentas Temporárias)
Conforma descrito em [`01-selecao-e-visao.md`](../tools/ferramentas/01-selecao-e-visao.md#L79-L80) e [`08-infraestrutura.md`](../tools/ferramentas/08-infraestrutura.md#L249-L252):
- Segurar **Barra de Espaço** em qualquer ferramenta ativa empilha `(active_tool, interaction_snapshot)` e entra em `ToolKind::Pan` momentâneo; ao soltar Espaço, restaura exatamente a ferramenta e a operação anterior sem perder nós já lançados em `Bezier`/`BSpline`.
- Trocar para `Zoom` via atalho rápido e apertar `Esc` retorna à ferramenta anterior na pilha (`tool_return_stack`).

---

## 5. `ToolDataSource`, `SelectionPolicy` e `PartialDataSource` `[PROPOSTO]`

Inspirado nos 4 símbolos de parâmetro descritos em [`00-indice.md`](../tools/ferramentas/00-indice.md#L33-L57) e [`08-infraestrutura.md`](../tools/ferramentas/08-infraestrutura.md#L133-L153), a **Barra de Propriedades** ([`bars.rs`](../../beeworks/apps/beeworks-native/src/ui/bars.rs)) não deve escrever regras de validação diretamente na UI nem exibir valores falsos quando múltiplos objetos diferentes estão selecionados.

```rust
// [PROPOSTO]
pub enum PropValue<T> {
    Uniform(T),
    Ambiguous, // Renderiza "—" na UI (Get<Param>Blank)
}

pub trait ToolDataSource {
    fn read_selection(&mut self, doc: &Document, selected_ids: &[u64]); // ReadFirst / ReadNext
    fn is_selection_valid(&self) -> bool;                                // SelectionPolicy
    fn validate(&self) -> Result<(), String>;                            // ValidateData (Min/Max)
    fn apply_changes(&self, app: &mut AppState, ids: &[u64]) -> Result<(), String>; // MergeChangedData -> 1 Undo
}
```

**Benefícios diretos no BeeWorks:**
1. Ao selecionar dois retângulos com raios de canto distintos (`2 mm` e `8 mm`), o campo `Cantos` mostra `"—"` (`PropValue::Ambiguous`) em vez de sobrescrever ou enganar o usuário. Digitar `5 mm` envia apenas o campo alterado (`ChangedDataFlags`) dentro de um único `CommandHistory::checkpoint`.
2. Seleção mista (ex.: Texto + Polígono) desabilita automaticamente opções incompatíveis (`ObjectPolicy`) mantendo propriedades geométricas comuns (`X`, `Y`, `L`, `A`, `Camada`, `Construção`).
3. Presets "Definir como Padrão" (`OnApplyAsDefault`) salvam `ToolCreationSettings` nas preferências persistentes do workspace.

---

## 6. Orquestrador de Snap (`AnchorManager` / `IConstraint`)

O módulo [`bw-cad/src/snap.rs`](../../beeworks/crates/bw-cad/src/snap.rs) já implementa `SnapKind::{BedOrigin, Node, Midpoint, BBoxCenter, BBoxCorner, Grid}`, complementado em [`canvas.rs`](../../beeworks/apps/beeworks-native/src/ui/canvas.rs) por guias horizontais/verticais (`UserAnchor`), centro e cantos da bounding box arrastada e linhas guia amarelas dinâmicas (`snap_guide_x`/`snap_guide_y`).

Para fechar paridade completa com [`08-infraestrutura.md`](../tools/ferramentas/08-infraestrutura.md#L64-L93):

| Constraint (`docs/tools`) | Equivalente no BeeWorks | Gap Técnico a Completar (`[PROPOSTO]`) |
|---|---|---|
| `BedOrigin` | `SnapKind::BedOrigin` | Já completo. |
| `NodeAnchorBase` | `SnapKind::Node` | Já completo + adicionar `SnapToJoin` real ao aproximar dois nós finais durante `NodeEdit` para soldar automaticamente (`join_end_nodes`). |
| `BBoxAnchor` | `SnapKind::BBoxCorner` / `BBoxCenter` | Já completo + guias de alinhamento dinâmico com BBox arrastada. |
| `EdgeAnchor` | `SnapKind::Edge` `[PROPOSTO]` | Consultar `Path2D::nearest_segment` nos objetos próximos dentro do raio de tolerância (`snap.edges` existe em `SnapSettingsUi`, mas hoje cai só em `Node`/`Midpoint` no `bw-cad`). |
| `ObjectAnchor` | Quadrantes de elipse / interseções | Adicionar cálculo exato de interseção entre segmentos próximos (`Intersection`) e pontos de tangência/quadrante para montagem técnica de encaixes laser. |
| `UserAnchor` | `CanvasCamera::guides` | Já interativo (arrasto da régua, mover guia, duplo clique e `Del` para remover). |

---

## 7. Câmera, `ZoomPanTool` e Gerenciador de Vistas

Baseado em [`01-selecao-e-visao.md`](../tools/ferramentas/01-selecao-e-visao.md#L103-L147) e [`08-navegacao-e-infra.md`](../tools/ferramentas/08-navegacao-e-infra.md#L3-L160):
- **Já implementado:** Scroll no cursor (`zoom_around`), Pan com botão do meio / `ToolKind::Pan` (`H`), `ZoomBox` (arrasto de retângulo na ferramenta Lupa `Z`), `Ctrl+1` (100% real em pixels/mm), `Ctrl+0` / `F4` (ajustar mesa), `Shift+F2` (zoom na seleção), e `ViewBookmark` (`bars.rs` menu `"Vistas Salvas"`).
- **Refinos planejados:**
  - `Shift+clique` ou botão direito na ferramenta `Zoom` aplica *zoom out* progressivo; menu de contexto com `Zoom In`, `Zoom Out`, `100%`, `Mesa (F4)`, `Seleção (Shift+F2)`.
  - `ZOOAutoPan` (auto-pan suave): quando o ponteiro encosta a `< 12 px` da borda interna do viewport durante um arrasto de seleção, nó ou criação de forma longa, deslocar `camera.center_mm` continuamente usando `stable_dt` sem precisar soltar o mouse.
  - Renomear vista salva inline dentro do menu de `ViewBookmark`.
