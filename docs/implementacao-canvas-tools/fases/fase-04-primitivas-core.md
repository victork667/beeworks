# Fase 04 — Primitivas Core (`Retângulo F6 / 3Pt`, `Elipse F7 / 3Pt + Alça Azul de Arco/Setor`, `Polígono & Estrela Complexa Y`)

> **Pré-requisito:** Fase 03 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Entregar as primitivas fundamentais com todas as interações Corel — destaque principal para a **alça azul interativa de Arco/Setor diretamente na elipse**, **Estrela Complexa**, modificadores `Ctrl`/`Shift` e conversão sob demanda.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/document.rs` & `nodes.rs` | Editar | `EntitySourceMeta::{EllipseArc, PolygonStar}`, `create_complex_star` (`>= 5` pontas, `sharpness 1..=99` + cache). |
| `beeworks/crates/bw-app/src/state.rs` | Editar | `update_ellipse_arc_params`, `update_polygon_star_params`, limpeza de `source_meta` no `convert_to_curves` (`Ctrl+Q`). |
| `beeworks/apps/beeworks-native/src/tools/shapes_core.rs` | Criar | `RectTool`, `Rect3PtTool`, `EllipseTool` (com `EllipseArcHandle`), `Ellipse3PtTool`, `PolygonStarTool`. |
| `beeworks/apps/beeworks-native/src/ui/bars.rs` | Editar | Seletor **Polígono / Estrela / Estrela Complexa** (`5..=200` pontas, nitidez `1..=99`), e ação de duplo clique na ferramenta selecionando formas equivalentes quando aplicável. |

---

## 2. Funcionalidades Entregues para Teste

### 2.1 `Retângulo` (`F6`) & `Retângulo de 3 Pontos`
- Arrasto normal canto a canto; **`Ctrl` = quadrado perfeito**; **`Shift` = a partir do centro**; **`Ctrl+Shift` = quadrado pelo centro**.
- **`3 Pontos`:** 1º arrasto define base e inclinação (`Ctrl` trava `15°`); 2º movimento define altura perpendicular exata.

### 2.2 `Elipse` (`F7`), `Elipse de 3 Pontos` & **Alça Azul de Arco/Setor**
- **`Ctrl` = círculo perfeito**; **`Shift` = a partir do centro**.
- **Comportamento assinatura do Corel (`CrazyArcPieEditingBehaviour`):**
  - Elipses criadas com `F7` preservam `EllipseMeta` (`start_deg`, `end_deg`, `mode`, padrão `0°..270°` ao entrar em Arco/Setor).
  - Ao selecionar a elipse (no `Pick` ou `F10`), aparecem as **alças azuis (`#38BDF8`) no contorno**:
    - Arrastar a alça **por fora** da elipse transforma instantaneamente em **Arco aberto**;
    - Arrastar a alça **por dentro** da elipse transforma instantaneamente em **Setor / Pizza fechado**;
    - Segurar **`Ctrl`** trava o ângulo de `15°` em `15°`;
    - Ao clicar em **Elipse Completa** na Barra de Propriedades ou `Ctrl+Q`, volta a elipse ou converte em curvas puras sem recriar o objeto.

### 2.3 `Polígono` (`Y`), `Estrela` & **`Estrela Complexa`**
- Alternância na barra: **Polígono (`3..=200` lados)** ↔ **Estrela (`3..=200` pontas)** ↔ **Estrela Complexa (mín. `5` pontas, `sharpness 1..=99`)**.
- Alterar número de lados/nitidez com um polígono/estrela paramétrico selecionado atualiza o objeto selecionado **ao vivo** (até converter com `Ctrl+Q`).

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `ellipse_arc_and_pie_handle_preserve_center_and_radii`, `complex_star_enforces_min_5_points_and_sharpness_bounds`, `polygon_meta_updates_live_and_clears_on_convert_to_curves`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Criar círculos/quadrados usando `Ctrl`, `Shift` e `Ctrl+Shift` + `3 Pontos` inclinado.
  2. Pegar uma **Elipse**, puxar a **alça azul pelo lado de fora** (vira **Arco**) e depois cruzar com o mouse **para dentro** (vira **Pizza/Setor**), testando `Ctrl` 15° e alternando Elipse/Setor/Arco na barra.
  3. Criar **Polígono**, **Estrela** e **Estrela Complexa** ajustando lados e nitidez depois de criado.
