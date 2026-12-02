# Entrega 5 — CAM Visual Integrado, Ordem de Corte no Canvas, Simulador & Preview Raster

**Status:** Especificada / Planejada  
**Objetivo:** Expor todo o poder do motor `bw-cam` e `bw-import` visualmente sobre o canvas de trabalho — tornando transparente a ordem de corte, defeitos geométricos, compensação de *kerf*, *lead-in/out*, tempo/orçamento detalhado e o resultado real do *dithering* raster antes de enviar qualquer job para a máquina.

---

## 1. Pipeline Visual CAM no Canvas (`VectorCanvas.tsx`)

```mermaid
flowchart TD
    Doc["Documento + Parâmetros de Camada"] --> Check["check_document (bw-cam)"]
    Check -->|Highlight Ambar #F59E0B| CanvasDef["Pins Visuais de Defeitos + Fix 1 Clique"]
    Check --> Plan["generate_toolpath (In-to-Out + 2-Opt + Kerf + Lead)"]
    Plan --> Overlay1["Badges Numerados (1, 2, 3...) + Setas de Direção"]
    Plan --> Overlay2["Trajeto Real: Cut (#F5B800), Engrave (#60A5FA), Lead (#2DD4BF), Rapid (#38BDF8)"]
    Plan --> Player["Player Simulação (1x / 5x / 20x) + Retículo Cabeçote + Cronômetro"]
```

### Camadas de Visualização Sobrepostas no Canvas
1. **Ordem de Corte Numerada (`1, 2, 3...`):**
   - Círculo compacto em `#2E260C` com borda e número em `#FFD038` posicionado exatamente no ponto de entrada (`LeadIn` ou vértice inicial) de cada contorno.
   - Permite auditar visualmente que furos internos (`1, 2, ...`) sempre precedem o contorno externo (`N`), conforme garantido por `(layer_order, Reverse(nesting_depth))`.
2. **Setas de Direção e Ponto de Entrada:**
   - Pequena seta vetorial ao longo de cada segmento indicando sentido horário/anti-horário do corte e segmento de `overlap_mm`.
3. **Preview real de *Kerf* e *Lead-in/out*:**
   - Quando `kerf_mm != 0`, o contorno deslocado calculado por `cavalier_contours` é desenhado em linha fina diferenciada junto ao vetor nominal, mostrando visualmente a espessura do feixe compensada.
   - Segmentos de entrada/saída aparecem em `#2DD4BF` (Teal Pronto) dentro do lado de sucata (interior para furos, exterior para peças).
4. **Destaque Visual de Defeitos Geométricos (`check.rs`):**
   - Ícones `#F59E0B` (âmbar — zero vermelho) diretamente sobre as entidades afetadas:
     - `OpenContourInEngrave` (exibe marcador nas extremidades abertas)
     - `SelfIntersecting` (marca o ponto de cruzamento)
     - `NearDuplicateContour` / `ZeroLengthContour` (oferece botão **Auto-Corrigir** contextual direto na barra do defeito)
     - `OutOfBed` (sombreado âmbar na porção fora da mesa)

---

## 2. Player de Simulação Avançado e Painel de Produção

- **Controles de Velocidade:** `1×` (tempo real aproximado), `5×`, `20×` e barra de progresso interativa (`0%..100%`) acompanhada de `tempo decorrido / tempo total estimado (mm:ss)`.
- **Métricas Detalhadas por Camada e Total:**
  - Tempo de corte, tempo de gravação, tempo de deslocamento rápido (`Rapid`), quantidade de saltos (`rapid_jump_count`) e ganho de economia proporcionado pelo `2-Opt` vs ordem original (`% redução em deslocamento vazio`).
  - Orçamento instantâneo: Custo Máquina (`R$/h`) + Custo Material (`R$/m²` pela área do *bounding box* ou aproveitamento) + Margem opcional configurável.

---

## 3. Preview Raster em Alta Fidelidade (`bw-import/src/raster.rs`)

Quando o documento contém `RasterEntity` (imagens `.PNG`, `.JPG`, `.BMP`, `.TIFF`, `.WEBP` importadas):
1. Aplicar e visualizar em tempo real no canvas os parâmetros de `RasterPipeline`:
   - `brightness` (`-1.0..+1.0`), `contrast` (`0.2..3.0`), `invert` (negativo para gravação em vidro/ardósia/anodizado), `dot_size_mm` e algoritmo (`Threshold`, `FloydSteinberg`, `Atkinson`).
2. Renderizar os pixels binarizados como `ImageBitmap` nítido escalado corretamente em milímetros sobre a mesa, evitando borrão bilinear quando ampliado (`ctx.imageSmoothingEnabled = false`).
3. Integrar o comando `update_raster_pipeline` em `src-tauri` gerando preview e scanlines raster compatíveis com `EngraveDirection`.

---

## 4. Plano de Testes Obrigatórios da Entrega 5

1. **`cam_plan_returns_ordered_contour_entry_markers`:** confirma numeração sequencial `1..N` coerente com *In-to-Out* (furos sempre com índice menor que o contorno pai).
2. **`raster_pipeline_update_applies_invert_and_dither_deterministically`:** valida atualização de `brightness`/`contrast`/`invert`/`Atkinson` em `AppState` produzindo buffer binarizado `{0, 255}` sem erro e respeitando `Undo/Redo`.
3. **`two_opt_savings_metric_is_non_negative`:** assegura cálculo determinístico de economia de viagem rápida `>= 0%`.
4. **`overlay_dto_never_exposes_red_colors`:** garante que toda cor sugerida pela UI/CAM passa pelo verificador `check:zero-red`.
