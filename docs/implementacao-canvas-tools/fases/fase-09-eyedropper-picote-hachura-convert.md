# Fase 09 — Atributos, Picote, Hachura Vetorial & Conversões (`EyeDropper`, `Outline`, `Fill`, `ConvertTo+`)

> **Pré-requisito:** Fase 08 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Entregar **`EyeDropper (C)`**, **Contorno Tracejado / Picote de Dobra (`Perforation Cut`)**, **Preenchimento com Hachura Vetorial (`Crosshatch`)** e completar **`ConvertTo`** (`Contorno → Objeto` + `Vetor → Bitmap`), respeitando 100% a regra **ZERO VERMELHO**.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/document.rs`, `nodes.rs`, `ops.rs` | Editar | `OutlineStyle` (`width_mm`, `cut_dash_mm`, `cut_gap_mm`, `join_style`, `arrow_start/end`), `HatchFill` (`angle_deg`, `step_mm`, `cross`, `margin_mm`), `generate_hatch_lines`, `outline_to_closed_object`. |
| `beeworks/crates/bw-cam/src/toolpath.rs` | Editar | Compilar `OutlineStyle::perforation` (cortes `[cut_mm, gap_mm]` com laser ligado/desligado) e incluir linhas de `HatchFill` em camada `Engrave`. |
| `beeworks/crates/bw-app/src/state.rs` | Editar | `set_outline_style`, `set_hatch_fill`, `outline_to_object`, `rasterize_selection`. |
| `beeworks/apps/beeworks-native/src/tools/attributes.rs` & `ui/bars.rs` | Criar/Editar | `EyeDropperTool` (`1x1/3x3/5x5` + distinção Borda vs Preenchimento), controles de Picote/Tracejado, Hachura e botões `Contorno → Objeto` / `Vetor → Bitmap`. |

---

## 2. Funcionalidades Entregues para Teste

1. **`EyeDropper Tool` (`C` — Conta-Gotas de Atributos):**
   - Modo **Objeto**: **1º clique** identifica se clicou na **borda (`Outline`)** ou **interior (`Fill`)** e captura `(camada, cor Zero-Red, estilo de picote, hachura)`; **2º clique** aplica no destino (`Shift` mantém ferramenta armada para aplicar em vários objetos seguidos).
   - Modo **Cor / Amostragem (`1×1 / 3×3 / 5×5`)**: amostra pixels de um bitmap na mesa convertendo para a camada mais próxima da paleta oficial Zero-Red (`nearest_palette_pen`).
2. **`Outline` (Contorno Técnico & Picote para Dobra):**
   - Espessura visual, estilo de canto (`Miter` / `Round` / `Bevel`), pontas de seta opcionais e **Picote (`Perforation Cut`)** com passo configurável `[corte_mm, espaço_mm]` (visível no canvas e simulado passo-a-passo no Simulador CAM `S`).
3. **`Fill` (Paleta Zero-Red & Hachura Vetorial `Crosshatch`):**
   - Clique esquerdo na paleta vertical = define camada/preenchimento; clique direito = alterna contorno; novo painel **`Hachura Vetorial`** (`Ângulo`, `Passo mm`, `Cruzado 90°`) criando gravação vetorial instantânea dentro da forma.
4. **`ConvertTo Tool` Completo:**
   - **Contorno → Objeto (`Ctrl+Shift+Q`):** converte espessura/picote em silhueta fechada cortável!
   - **Vetor → Bitmap:** rasteriza a seleção em `150 / 300 / 600 DPI` (8-bit grayscale / 1-bit) direto na mesa como `RasterEntity`.

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `generate_hatch_lines_stays_inside_concave_and_holed_polygon`, `outline_to_object_produces_closed_cuttable_loops`, `perforation_cut_splits_segments_with_laser_off_gaps`, `eyedropper_distinguishes_outline_vs_fill_hit`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Configurar **Picote** em uma linha de dobra de caixa MDF (`3 mm corta / 2 mm pula`) e apertar `S` para ver a simulação do laser ligando e desligando no picote!
  2. Aplicar **Hachura Cruzada** em um logotipo para gravação vetorial rápida.
  3. Usar o **`Conta-Gotas (C)`** clicando na borda/interior de uma peça pronta para clonar o estilo/camada em outras peças.
  4. Testar **Converter Contorno em Objeto** e **Converter Vetor em Bitmap**.
