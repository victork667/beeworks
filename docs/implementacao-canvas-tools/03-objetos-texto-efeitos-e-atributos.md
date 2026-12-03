# 03 — Objetos, Texto, Efeitos Não-Destrutivos e Atributos CAD/CAM

> Base conceitual: [`04-pintura-artistica.md`](../tools/ferramentas/04-pintura-artistica.md), [`05-preenchimento-e-contorno.md`](../tools/ferramentas/05-preenchimento-e-contorno.md), [`06-efeitos.md`](../tools/ferramentas/06-efeitos.md) e [`07-objetos-e-texto.md`](../tools/ferramentas/07-objetos-e-texto.md).

---

## 1. Objetos e Texto (`07-objetos-e-texto.md`)

### 1.1 `TextTool` (`F8`) — Texto Editável & Texto em Curva (`[Parcial → Fase B]`)
- **Situação atual:** [`vectorize_text`](../../beeworks/crates/bw-cad/src/text.rs) converte imediatamente texto em `Path2D` (nós de curvas de fonte TrueType do sistema), perdendo a string editável logo após criar.
- **Arquitetura Alvo (`Geometria Derivada, Fonte como Verdade`):**
  ```rust
  // [PROPOSTO] bw-cad/src/document.rs
  pub enum TextFlowMode {
      ArtisticPoint { anchor: Point2 },
      ParagraphBox { rect: BBox2, wrap: bool, align: TextAlign },
      FitToPath { target_entity_id: u64, offset_mm: f64, side_flip: bool },
  }

  pub struct TextModelMeta {
      pub content: String,
      pub font_family: String,
      pub height_mm: f64,
      pub tracking_pct: f64,
      pub line_height_mult: f64,
      pub flow: TextFlowMode,
  }
  ```
  - **Edição inline no canvas:** clique simples no modo `F8` posiciona cursor piscante (`|`) diretamente no canvas e digita em tempo real regenerando `Path2D` a cada tecla; arrastar cria caixa com quebra de linha (`ParagraphBox`); duplo clique pelo `PickTool` reabre o texto para edição.
  - **Texto em Curva (`GetFitToPathAPI`):** selecionar `Text` + `Path2D` ativa comando **"Ajustar Texto ao Caminho"**. Cada glifo é posicionado pelo comprimento acumulado de arco $s_i$ sobre `Path2D` e rotacionado pelo vetor tangente unitário da curva; ao editar nós da curva guia no `F10`, o texto se realinha automaticamente.
  - **Conversão explícita (`Ctrl+Q`):** remove `TextModelMeta`, preservando os nós `Path2D` definitivos para manipulação livre no `F10` ou corte.

### 1.2 `TableTool`, `SymbolTool`, `StylesTool`, `ConvertToTool`, `CropTool`, `CalloutTool`

| Ferramenta | Gap a Implementar (`[PROPOSTO]`) | Comportamento Específico Laser |
|---|---|---|
| **`TableTool`** | Promover `TableGrid` para `TableMeta { cols, rows, col_widths, row_heights, cells, merged }`: bordas deduplicadas (`create_grid_lines_no_duplicates`) + células de texto editáveis + arrasto de divisórias internas. | Nunca duplica linhas adjacentes no corte. |
| **`SymbolTool`** | `Document::symbols: BTreeMap<u64, SymbolDef>` + `EntitySourceMeta::SymbolInstance { def_id, transform }`. Editar uma definição propaga atualização para todas as instâncias na mesa. | Essencial para encaixes repetidos e peças em lote (*nesting* editável). |
| **`StylesTool`** | `Document::styles: Vec<StyleSheet>` ligando cor Zero-Red, `WorkMode` (`Cut`/`Engrave`), largura visual e padrão tracejado/hachura. Alterar um estilo atualiza todos os objetos vinculados. | Padroniza receitas por material (ex.: *MDF 3mm Corte*, *Acrílico 5mm Gravação*). |
| **`ConvertToTool`** | Completar os 3 fluxos além do já existente `convert_to_curves` (`Ctrl+Q`): <br/>1) **Contorno → Objeto** (`OutlineToObject`): expande espessura e tracejado em `Path2D` fechado para corte;<br/>2) **Vetor → Bitmap** (`RasterizeSelection` com seletor de DPI 150–1000 DPI, grayscale/1-bit);<br/>3) **Reverter Efeitos → Curvas (`BakeEffects`)**. | Permite transformar traços grossos/picotes em caminhos cortáveis ou arte mista em bitmap p/ gravação. |
| **`CropTool`** | Define retângulo interativo no canvas com alças de ajuste + Enter/duplo clique: remove segmentos externos ao retângulo usando corte poligonal/booleanas em vetores e descarte de área fora da caixa em `RasterEntity`. | Limpa sobras fora de área útil da chapa sem destruir o projeto antes da confirmação. |
| **`CalloutTool`** | Entidade composta vinculada (`CalloutMeta`): caixa + `TextModelMeta` + polilinha líder com seta opcional cujo vértice final usa âncora magnética no objeto alvo (`Connect` / `BBoxAnchor`). | Útil em gabaritos técnicos de produção, etiquetas de montagem e instruções de chapa (`IsConstruction` ou camada de gravação). |

---

## 2. Pilha de Efeitos Não-Destrutivos (`06-efeitos.md`) `[PROPOSTO · Fase D]`

Nenhuma dessas ferramentas deve destruir o `Path2D` original enquanto estiver viva. Modelo proposto:

```rust
// [PROPOSTO] bw-cad/src/effects.rs
pub enum EffectRecipe {
    Contour { inward: bool, steps: usize, step_mm: f64 },
    Symmetry { axes: usize, center: Point2, mirror_per_axis: bool },
    Envelope { grid_4x4_pts: [Point2; 16] }, // Deformação bilinear/Bézier 3x3
    Distortion { kind: DistortionKind, center: Point2, amplitude_mm: f64, freq: f64, angle_deg: f64 },
    Blend { partner_entity_id: u64, steps: usize, spacing_accel: f64, loop_rot_deg: f64 },
    DropShadowRaster { dx_mm: f64, dy_mm: f64, feather_mm: f64, opacity: f32 },
    BevelHeightmap { depth_mm: f64, angle_deg: f64, profile: BevelProfile },
}
```

### Detalhamento por Efeito
1. **`ContourTool` (Prioridade Alta — Corte/Kerf/Borda):**
   - Evolui o atual `offset_copies` para receita viva: gera $N$ anéis internos ou externos espaçados de `step_mm` usando `offset_path` (`cavalier_contours`). Ao editar o objeto original, os contornos acompanham instantaneamente; botão **"Separar Contorno"** (`Ctrl+K`) converte os anéis em entidades independentes.
2. **`SymmetryTool` (Prioridade Alta — Mandalas & Peças Simétricas):**
   - Modo espelho em eixo arbitrário ou rotação caleidoscópica ($K$ eixos). Desenhar ou editar nós em uma fatia projeta cópias pela matriz de reflexão/rotação $M_k$ em tempo real.
3. **`Envelope / Perspective` (`EnvPerspTool`):**
   - Caixa com 8 alças + 4 alças de perspectiva livre. Calcula deformação de grade cúbica ou homografia $3\times 3$ sobre a cópia tesselada/nós Bézier sem alterar os nós fonte armazenados no histórico.
4. **`DistortionTool`:**
   - **Push/Pull:** deslocamento radial proporcional à distância do centro com falloff suave.
   - **Zipper (Serrilhado/Onda):** modulação senoidal/triangular perpendicular ao contorno por frequência e amplitude.
   - **Twister (Torção):** rotação $\theta(r) = \omega \cdot r$ proporcional à distância $r$ ao centro.
5. **`BlendTool`:**
   - Mantém vínculo vivo entre `Entity A` e `Entity B`. Equaliza contagem de subcaminhos/nós por reamostragem paramétrica de arco antes de interpolar $(x_i, y_i)$ e alças entre $A$ e $B$ em $N$ passos intermediários.
6. **`BevelTool` / `DropShadowTool` / `ExtrudeTool` (Aplicação Gravação 3D Laser):**
   - `Bevel` e `DropShadow` operam gerando **mapa de altura / tons de cinza (`RasterEntity`)**: perfeitos para **gravação em relevo 2.5D** em madeira, MDF, acrílico e couro com potência modulada pelo nível de cinza (`0..255`).

---

## 3. Atributos, Preenchimento, Contorno e Pintura (`04` e `05`)

Como a controladora DSP **LC-980S / PhSoft34** distingue estritamente operações de **Corte (`Cut`)** e **Gravação (`Engrave`)**, os conceitos de preenchimento e contorno de `05-preenchimento-e-contorno.md` ganham semântica direta de fabricação no BeeWorks:

| Conceito de UI (`docs/tools`) | Semântica no BeeWorks Laser | Implementação Alvo (`[PROPOSTO]`) |
|---|---|---|
| **`OutlineTool` — Tipo Tracejado / Picote** | **Corte Pontilhado / Vinco Dobrável (*Perforation Cut*)** | Permitir definir padrão `[cut_mm, gap_mm]` por entidade/camada; `bw-cam` compila com desligamento real do laser nos intervalos `gap_mm` (além da visualização tracejada em tela!). |
| **`OutlineTool` — Espessura & Cantos** | Pré-visualização técnica + expansão opcional p/ contorno duplo | Slider de espessura visual + estilo de junção (*Miter*, *Round*, *Bevel*) e pontas/setas para diagramas (`Callout`/`Connect`). |
| **`FillTool` — Cor Sólida (Zero-Red)** | Prévia visual + vinculação rápida com camada/paleta | Clique esquerdo na paleta vertical (`palette.rs`) define cor/camada de saída; clique direito define cor/modo de contorno. **Validar sempre contra regra Zero-Red.** |
| **`FillTool` — Hachura Vetorial (`Crosshatch`)** | **Gravação Vetorial Rápida por Traço** (alternativa ao scanline completo de bitmap) | Gerar padrão paramétrico de hachuras (`ângulo`, `passo mm`, `unidirecional/cruzada`) recortado internamente pela região par-ímpar da curva (`Path2D`). |
| **`VariableOutlineTool` & `ArtisticMediaTool`** | Traços caligráficos / sprays convertidos em contornos fechados graváveis | `VariableOutline`: array de pares `(distância_t, largura_mm)` com alças de arrasto ao longo da curva, expandido em contorno esquerdo+direito fechado. `ArtisticMediaTool`: modos `Caligráfico` (ângulo fixo de pena) e `Sprayer` (distribuição de `SymbolDef` ao longo do caminho). |
| **`EyeDropperTool` (`C`)** | Copiar propriedades completas entre peças | 1º clique captura `(layer_id, outline_style, fill_hatch, raster_dither/pixel_luma)`; 2º clique aplica no objeto alvo (`Shift` mantém ferramenta ativa para aplicar em lote). |
| **`PainterTool` / `SmudgeTool` / `CrlImgToolbox` (`PP*`)** | Retoque localizado de imagem antes da gravação raster | Implementados apenas quando o usuário edita um `RasterEntity` sobre [`RasterTileBank`](./01-motor-canvas-e-infra.md#3-banco-de-ladrilhos-raster-rastertilebank) (desfoque gaussiano, ajuste de brilho/contraste local, borracha/máscara para limpar fundo antes do *dither* em `bw-cam`). |

---

## 4. Regras Visuais (ZERO VERMELHO) Aplicadas às Novas Ferramentas

Todas as novas alças, cursores, overlays e painéis descritos acima devem obedecer estritamente aos tokens em [`theme.rs`](../../beeworks/apps/beeworks-native/src/theme.rs):
- **Alça ativa / selecionada / pivô:** `GOLD_PRIMARY` (`#F5B800`) ou `GOLD_HOVER` (`#FFD038`).
- **Curva transitória / guia de tangente / alça de arco / janela `BSpline` / borracha:** `STATE_PREVIEW` (`#38BDF8` azul ciano).
- **Snap confirmado / junção fechada pronta para corte / cota definida:** `STATE_READY` (`#2DD4BF` verde teal).
- **Conflito / caminho aberto para corte / contorno inválido:** `STATE_ALERT` (`#F59E0B` âmbar).
- **Proibição absoluta:** nenhum `#FF0000`, `#EF4444` ou qualquer RGB com `r > 170 && g < 80 && b < 80`.
