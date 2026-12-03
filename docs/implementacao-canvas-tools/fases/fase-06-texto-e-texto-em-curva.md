# Fase 06 — `Text Tool` (`F8`) Editável Inline, Texto em Caixa & Texto em Curva (`FitToPath`)

> **Pré-requisito:** Fase 05 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Transformar o **`Texto (F8)`** em um editor vivo no estilo CorelDRAW — digitação direta no canvas, caixa de texto com quebra de linha, duplo clique via `Pick` para editar, ajuste de kerning/espaçamento, e **Texto em Curva** completo com *Tick Snapping*.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/document.rs` | Editar | `EntitySourceMeta::Text(TextModelMeta { content, font_family, height_mm, tracking_pct, line_height_mult, flow: TextFlowMode })`. |
| `beeworks/crates/bw-cad/src/text.rs` | Editar | `layout_text_box` (quebra automática por largura + alinhamento Esq/Centro/Dir) e `vectorize_text_on_path` (comprimento acumulado de arco + tangente + offset normal + auto-flip). |
| `beeworks/crates/bw-app/src/state.rs` | Editar | `upsert_text_entity`, `fit_text_to_path`, propagação automática ao editar nós da curva guia no `F10`. |
| `beeworks/apps/beeworks-native/src/tools/text_tool.rs` | Criar | Edição inline direta no canvas (`EditingText`), caixa de parágrafo ao arrastar, alças de espaçamento e arrasto interativo em curva com `TickSnappingSpacing`. |
| `beeworks/apps/beeworks-native/src/ui/bars.rs` | Editar | Barra contextual de Texto (`Fonte`, `Tamanho`, `Alinhamento`, `Espaçamento`, `Ajustar ao Caminho`, `Offset`, `Inverter`, `Converter em Curvas Ctrl+Q`). |

---

## 2. Funcionalidades Entregues para Teste

1. **Texto Artístico vs Texto de Parágrafo (Caixa):**
   - **Clique simples no canvas (`F8`):** posiciona cursor piscante no ponto clicado e permite digitar diretamente na mesa (`Enter` quebra linha).
   - **Arrasto no canvas (`F8`):** cria caixa delimitadora azul pontilhada (`ParagraphBox`) com quebra de linha automática (*word-wrap*) e redimensionamento pelas alças sem distorcer as letras.
   - **Duplo clique pelo `PickTool` em texto existente:** volta para edição inline sem perder fonte/conteúdo!
   - **Converter em Curvas (`Ctrl+Q`):** congela o `Path2D` definitivo mantendo a compatibilidade 100% para corte/gravação e edição de nós no `F10`.
2. **Texto em Curva (`FitToPath` — Regras `re_corel`):**
   - Selecionar **1 Texto Artístico + 1 Curva** → comando **`Ajustar Texto ao Caminho`** (ou com `F8`/menu contextual clicar na borda da curva). Texto de parágrafo só permite curva aberta (`DoesCurveContainClosedSubpaths`).
   - Arrastar o texto ao longo do caminho:
     - **Snap interativo (`WTextOnPathSnapTool`):** em curvas abertas encaixa nas pontas e meios (`0.5`); em curvas fechadas encaixa nos 4 pontos cardeais e envolve o deslocamento horizontal em loop.
     - **Tick Snapping:** trava opcional de distância vertical da curva em múltiplos de `TickSnappingSpacing` (`mm`).
     - **Auto-flip:** ao cruzar lados da curva, mantém leitura correta ou reflete conforme `Orientation` / `Espelhar`.
     - Ao editar os nós da curva guia no `F10`, o texto acoplado acompanha em tempo real!
3. **Throttling de Performance (`WLiveDragText`):**
   - Limite de `50` textos no arrasto/preview ao vivo pesado para garantir 60 FPS fluidos no viewport.

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `text_inline_edit_keeps_model_editable_until_convert_to_curves`, `paragraph_box_wraps_lines_within_width`, `vectorize_text_on_path_rotates_glyphs_along_circle_tangents`, `editing_guide_curve_recomputes_fitted_text`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Clicar na mesa com `F8` e digitar direto no canvas; depois dar duplo clique com `Pick` para corrigir o texto.
  2. Arrastar uma caixa de texto de parágrafo com `F8` e testar quebra automática de linhas + alinhamento.
  3. Desenhar um círculo ou onda Bézier, escrever um texto e usar **Ajustar Texto ao Caminho**, deslizando sobre a curva, testando **Tick Snap** e editando a curva no `F10` vendo o texto acompanhar!
