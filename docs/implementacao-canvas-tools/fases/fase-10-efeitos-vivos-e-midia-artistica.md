# Fase 10 — Efeitos Paramétricos Não-Destrutivos (`Contour`, `Symmetry`, `Blend`, `Envelope`, `Distortion`, `VariableOutline` & `ArtisticMedia`)

> **Pré-requisito:** Fase 09 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Implementar a pilha reversível **`Entity::effects: Vec<EffectRecipe>`** — igual ao CorelDRAW: você edita o objeto original ou altera parâmetros dos efeitos a qualquer momento, remove sem estragar a geometria, ou aplica **`Separar Ctrl+K`** quando quiser peças soltas para o corte.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/effects.rs` | Criar | `EffectRecipe`, `evaluate_effect_stack`, avaliadores exatos de `Contour`, `Symmetry`, `Blend`, `Envelope3x3`, `Distortion`, `VariableOutline`, `ArtisticMedia`. |
| `beeworks/crates/bw-cad/src/document.rs` & `ops.rs` | Editar | `Entity::base_path: Option<Path2D>`, `Entity::effects: Vec<EffectRecipe>`, `recompute_effective_path`, `clear_effects`, `bake_and_break_effects`. |
| `beeworks/crates/bw-app/src/state.rs` | Editar | `add_or_update_effect`, `remove_effect`, `clear_all_effects`, propagação de `Blend` ao mover objeto A ou B. |
| `beeworks/apps/beeworks-native/src/tools/effects_ui.rs` & `ui/bars.rs` | Criar/Editar | Alças interativas azuis/ouro no canvas + ferramentas no flyout de Efeitos e Mídia Artística. |

---

## 2. Sub-blocos Entregues (em ordem dentro desta Fase)

1. **`Contour Tool` (Contorno Vivo):**
   - Passos concêntricos internos/externos (`steps`, `step_mm`), `MiterLimit`, `CornerType` e `LinkAcceleration`. Curvas abertas bloqueiam dentro/fora com segurança. Alça azul interativa ajusta distância no arrasto; editar o original atualiza os anéis ao vivo; `Limpar Efeito` restaura o `base_path` exato.
2. **`Symmetry Tool` (Simetria / Mandala Viva):**
   - Eixos configuráveis (`1..=24`), espelho axial + rotação radial e toggle `FuseObjects`. Editar ou desenhar dentro do objeto base replica em todos os eixos ao vivo!
3. **`Blend Tool` (Mistura Viva A ↔ B):**
   - Modos exclusivos `Nº de Passos` vs `Espaçamento` (clamped estritamente em **`1..=998`** conforme `re_corel::GetSpatialStepCount`), aceleração de forma e rotação progressiva. Mover ou alterar `A` ou `B` recalcula os passos intermediários automaticamente.
4. **`Envelope / Perspective` & `Distortion Tool`:**
   - **Envelope 4×4 / Perspectiva (`3×3`):** caixa deformável reversível preservando nós originais no `base_path`.
   - **Distorção (`Push/Pull`, `Zipper [0..100]`, `Twister [-3599°..+3599°]` com `0..9` rotações):** arrasto direto a partir do centro no canvas com alça azul de amplitude.
5. **`VariableOutline` & `ArtisticMedia`:**
   - `VariableOutline`: adicionar nós de largura `(t, w)` ao longo da curva, restringidos ao intervalo `[min_t, max_t]` entre vizinhos (`Shift` alterna simétrico vs 1 lado), gerando contorno fechado para corte/gravação.
   - `ArtisticMedia`: modos **Caligráfico** (`NibAngle`) e **`Sprayer`** ao longo de caminho.

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `contour_effect_removal_restores_exact_base_path`, `symmetry_radial_4_axes_produces_expected_mirrored_quadrants`, `blend_clamps_spatial_steps_1_to_998_and_updates_live`, `distortion_zipper_and_twister_respect_corel_bounds`, `variable_outline_clamps_t_between_neighbors`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Aplicar **`Contorno`** numa estrela, mover uma ponta da estrela no `F10` e ver todos os anéis concêntricos acompanharem, depois clicar em **Limpar Contorno** ou **Separar (`Ctrl+K`)**.
  2. Testar **`Simetria`** desenhando uma mandala com 6/8 eixos ao vivo.
  3. Ligar dois objetos com **`Blend`** e arrastar um deles vendo as peças intermediárias recalcularem em tempo real.
  4. Deformar texto ou logo com **`Envelope`**, **`Push/Pull`**, **`Zipper`** e **`Twister`**, além de traços caligráficos em **`ArtisticMedia`**.
