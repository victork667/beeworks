# 04 — Plano de Fases, Estrutura de Módulos e Critérios de Aceite

> Consolida a ordem recomendada de implementação no workspace **BeeWorks** ([`bw-cad`](../../beeworks/crates/bw-cad/src/lib.rs), [`bw-app`](../../beeworks/crates/bw-app/src/state.rs) e [`beeworks-native`](../../beeworks/apps/beeworks-native/src/app.rs)), mantendo cada etapa 100% compilável, testável offline e dentro da regra **ZERO VERMELHO**.

---

## 1. Estrutura de Módulos Alvo (`[PROPOSTO]`)

### 1.1 `crates/bw-cad/src/`
- `geometry.rs` *(existente + `hit_test`, `nearest_segment`)* — primitivas e métricas exatas em `f64`.
- `document.rs` *(existente)* — adicionar `EntitySourceMeta` (Texto editável, Símbolo, Conector, LiveShape) e `EffectRecipe`.
- `nodes.rs` *(existente)* — adicionar conversão B-Spline→Bézier, `AutoReduceNodes` compatível com Bézier, `roughen_path`, inversão/alinhamento/distribuição de nós e corte por cápsula/círculo (`erase_path_circle`).
- `snap.rs` *(existente)* — completar `SnapKind::Edge` (via `nearest_segment`), interseção segmento×segmento e quadrantes de elipse/arco.
- `text.rs` *(existente)* — separar `TextModelMeta` (string + fonte + caixa wrap) e implementar layout de **Texto em Curva** por comprimento de arco.
- `effects.rs` *(novo)* — avaliação não-destrutiva de `Contour`, `Symmetry`, `Envelope`, `Distortion`, `Blend` e *bake* determinístico para `bw-cam`.
- `raster_tiles.rs` *(novo, Fase E)* — `RasterTileBank` (~512×512 RGBA / `IsConstant` / `IsAliased` CoW / `IsUndone` por tile / *spill* em disco) + filtros de altura/relevo `BevelHeightmap`.

### 1.2 `apps/beeworks-native/src/tools/` *(desacoplamento progressivo de `canvas.rs`)*
```
apps/beeworks-native/src/
 ├─ ui/canvas.rs          ← Viewport, Câmera, Rulers, Grid, Render Pipeline (FlattenCache) + Dispatch ToolManager
 └─ tools/
     ├─ mod.rs            ← ToolTrait, ToolContext, ToolDataSource / PartialDataSource, SaveExitAndReturnState
     ├─ pick.rs           ← Select 2 estágios, pivô, Alt-crossing, menu contexto
     ├─ node_edit.rs      ← F10, marquee retangular + lasso, espelho, SnapToJoin, 4 cantos, alça de arco
     ├─ curves.rs         ← Bezier, Pen, Freehand, BSpline, Eraser, ShapeRecognition, Roughen
     ├─ shapes.rs         ← Rect/3Pt, Ellipse/3Pt, Polygon/Star, Spiral, GraphPaper, Connect, Callout
     ├─ text_objects.rs   ← Text inline, Table, Symbol, Crop
     ├─ effects_ui.rs     ← Alças interativas de Contour, Symmetry, Blend, Envelope, Distortion
     └─ styles_attr.rs    ← Eyedropper, Outline (picote/setas), Fill (hachura), Measure/SmartDim
```

---

## 2. Cronograma Incremental por Fases (Testável Fase a Fase no `beeworks-native.exe`)

> **Ordem definida pelo usuário:** começar deixando o **Canvas + Pick + Zoom/Pan 100% fiéis ao CorelDRAW (Fase 01)**, adicionar as ferramentas aos poucos para validação manual de mestre Corel (**Fases 02 a 11**), e aplicar as correções de protocolo/CAM do **LaserSoft na última fase (Fase 12)**.

| Fase | Foco Principal (Entrega Testável) | Especificação & Roteiro de Teste |
|---|---|---|
| **Fase 01** | **Canvas Puro Corel + `Pick Tool` + `Zoom/Pan` + Guias/Snap + `"—"`** (`ToolManager`, `StartDragDistance`, `F2`/`F3`/`F4`/`Space`, RMB-Marquee, Grupos `0..9`, `SnapKind::Edge`) | **[fases/fase-01-canvas-e-pick-corel.md](./fases/fase-01-canvas-e-pick-corel.md)** |
| **Fase 02** | **`Forma / Nós (F10)`** (Laço `Alt+arrasto`, `SnapToJoin`, Espelho simétrico `eCenterLine`, Alinhar/Distribuir nós, `AutoReduce`, 4 cantos por delta + `Fillet`/`Chamfer`/`Scallop`) | **[fases/fase-02-forma-e-nos-f10.md](./fases/fase-02-forma-e-nos-f10.md)** |
| **Fase 03** | **Curvas:** `Bezier (B)` (`C`/`S`/`Alt`), **`Pen Tool`** (preview tangente + `AutoAddDel` + `Esc` commit), `Freehand (F5)` (*Suavidade* + *backtrack* + `Tab`) e `Linha (L)` | **[fases/fase-03-curvas-bezier-pen-freehand.md](./fases/fase-03-curvas-bezier-pen-freehand.md)** |
| **Fase 04** | **Primitivas Core:** `Retângulo (F6/3Pt)`, `Elipse (F7/3Pt)` (**alça azul Arco/Setor dentro vs fora**), `Polígono`, `Estrela` e **`Estrela Complexa (Y)`** | **[fases/fase-04-primitivas-core.md](./fases/fase-04-primitivas-core.md)** |
| **Fase 05** | **Primitivas Especiais:** **`BSpline Tool`** (ponta aberta, RMB move CVs, `V`/`Backspace`/`Space`), `Espiral (A)` (expansão contínua), `Papel Gráfico (G)`, `Formas Comuns`, `Impacto` | **[fases/fase-05-bspline-espiral-grade.md](./fases/fase-05-bspline-espiral-grade.md)** |
| **Fase 06** | **`Texto (F8)` Vivo:** digitação *inline* no canvas, caixa com *word-wrap*, edição por duplo clique no `Pick`, e **Texto em Curva** com *Tick Snap* e auto-flip | **[fases/fase-06-texto-e-texto-em-curva.md](./fases/fase-06-texto-e-texto-em-curva.md)** |
| **Fase 07** | **Correção & Inteligente:** **`Eraser Tool`** (cápsula fechada + `Shift+Tab`), **`Shape Recognition`** (14 formas + `Shift` apaga + nível `0..5`), **`Boundary`** e **`Roughen`** | **[fases/fase-07-borracha-reconhecimento-boundary.md](./fases/fase-07-borracha-reconhecimento-boundary.md)** |
| **Fase 08** | **Diagramação & Corte:** **`Connect Tool`** (4 modos ligados a âncoras), **`Crop Tool`** (aparar área), **`Callout Tool`**, `Table` editável por célula, `SmartDim (D)` e `Measure (M)` | **[fases/fase-08-conectores-crop-callout-tabelas.md](./fases/fase-08-conectores-crop-callout-tabelas.md)** |
| **Fase 09** | **Atributos & Conversões:** **`EyeDropper (C)`**, **Picote (`Perforation Cut`)** no contorno, **Hachura Vetorial (`Crosshatch`)** e **`ConvertTo+`** (*Contorno → Objeto*, *Vetor → Bitmap*) | **[fases/fase-09-eyedropper-picote-hachura-convert.md](./fases/fase-09-eyedropper-picote-hachura-convert.md)** |
| **Fase 10** | **Efeitos Vivos Não-Destrutivos:** `Contour`, `Symmetry`, `Blend [1..998]`, `Envelope/Perspective`, `Distortion (Push/Zipper/Twister)`, `VariableOutline` e `ArtisticMedia` | **[fases/fase-10-efeitos-vivos-e-midia-artistica.md](./fases/fase-10-efeitos-vivos-e-midia-artistica.md)** |
| **Fase 11** | **Bibliotecas & Relevo Bitmap:** `Symbol` sincronizado, `Styles`, `RasterTileBank (512×512)`, `Bevel` 2.5D *heightmap*, `DropShadow` e preparo raster (`PPCROP`/`PPMASK`) | **[fases/fase-11-simbolos-estilos-tiles-relevo.md](./fases/fase-11-simbolos-estilos-tiles-relevo.md)** |
| **Fase 12 (Última)** | **LaserSoft Completo:** polaridade Laser 2, UDP `1025/1026` + trailer 6B, escrita 14B, tags `WorkProcess`, `0xE8 0x01`, Raster CAM `0xC7`/`0xC8`, Backlash, Pequenos Círculos e UI Máquina | **[fases/fase-12-lasersoft-protocolo-cam-maquina.md](./fases/fase-12-lasersoft-protocolo-cam-maquina.md)** |

---

## 3. Critérios Obrigatórios de Aceite por Entrega

De acordo com [`AGENTS.md`](../../AGENTS.md) e [`.agents/rules/02-testing-and-regression.md`](../../.agents/rules/02-testing-and-regression.md), nenhuma fase é considerada concluída sem cumprir integralmente:

1. **Testes Unitários e de Regressão Novos em `bw-cad` / `bw-app` / `beeworks-native`:**
   - Todo algoritmo geométrico (`BSpline`, `Erase`, `ShapeRecognition`, `Roughen`, `Contour`, `Blend`, `SnapKind::Edge`, `TextOnPath`) deve possuir testes de precisão em `f64`, fechamento de contorno e casos de borda (curva degenerada, entidade vazia, índice fora dos limites) sem pânico.
   - Toda nova ferramenta com arrasto deve validar **exatamente 1 entrada no `CommandHistory`** por operação concluída e cancelamento limpo via `Esc` sem alterar o `Document`.
2. **Testes de Ouro Protegidos Intactos:**
   - Todos os testes existentes de `bw-protocol`, `bw-comm`, `bw-cad`, `bw-import`, `bw-cam`, `bw-app` e `beeworks-native` permanecem passando sem `#[ignore]` nem relaxamento de asserções.
3. **Invariante ZERO VERMELHO:**
   - Novos cursores, alças, HUDs e temas devem passar em `native_theme_strictly_obeys_zero_red_rule`, `palette_strictly_obeys_zero_red_rule` e `check:zero-red`.
4. **Portão Completo Offline + Build Release:**
   ```powershell
   powershell -ExecutionPolicy Bypass -File "D:\PROJETOS\22 - Laser Soft\beeworks\scripts\verify.ps1"
   cargo build --release -p beeworks-native
   ```
   Saída exigida: `ALL BEEWORKS VERIFICATION GATES PASSED.`, `0` erros e `0` warnings no `clippy --workspace --all-targets -- -D warnings`.
