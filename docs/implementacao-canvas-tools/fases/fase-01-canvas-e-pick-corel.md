# Fase 01 — Canvas Puro Idêntico ao CorelDRAW (`Pick Tool`, `Zoom/Pan`, Réguas, Guias, Snap & `ToolManager`)

> **Ordem:** **Primeira fase a executar.**
> **Objetivo:** Entregar a base estrutural em `tools/` e deixar a sensação de **viewport, zoom, pan, réguas, guias, snap e `Pick Tool`** idêntica ao fluxo clássico do **CorelDRAW**, com `beeworks-native.exe` pronto para o seu teste prático antes de avançar para os refinos das próximas ferramentas.

---

## 1. Arquitetura & Arquivos Afetados

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/snap.rs` | Editar | Adicionar `SnapKind::Edge` (via `Path2D::nearest_segment`) e `enable_edges` em `SnapConfig`. |
| `beeworks/apps/beeworks-native/src/tools/mod.rs` | Criar | `CanvasTool`, `ToolContext`, `ToolManager`, `PropValue<T>` (`"—"` em seleção mista), pilha `SaveExitAndReturnState`. |
| `beeworks/apps/beeworks-native/src/tools/pick.rs` | Criar | Máquina de estados completa da `Pick Tool`. |
| `beeworks/apps/beeworks-native/src/tools/nav.rs` | Criar | `ZoomTool`, `PanTool`, `ZOOAutoPan`, `ViewBookmark`. |
| `beeworks/apps/beeworks-native/src/tools/node_edit.rs` & `legacy_tools.rs` | Criar | Migrar ferramentas atuais de `canvas.rs` sem regressão enquanto recebem polimento nas fases 02–11. |
| `beeworks/apps/beeworks-native/src/ui_state.rs` | Editar | `FlattenCacheEntry::bbox_mm`, `selection_groups: [Vec<u64>; 10]` (Grupos `0..9`), `last_non_pick_tool: ToolKind`. |
| `beeworks/apps/beeworks-native/src/ui/canvas.rs` & `bars.rs` & `app.rs` | Editar | Viewport Culling por `BBox2`, delegação ao `ToolManager`, marcador `"—"` na `PropertyBar` e atalhos Corel. |

---

## 2. Comportamento Exato Corel para Validar nesta Fase

### 2.1 Câmera, Zoom & Pan (`01-selecao-e-visao.md` + `08-navegacao-e-infra.md` + `re_corel`)
- **Barra de Espaço (`Space`) no Canvas (fluxo Corel):**
  - Quando não está no meio de um arrasto nem digitando texto: `Space` alterna rapidamente **`Pick Tool` ↔ última ferramenta de desenho usada** (`last_non_pick_tool`).
  - Se estiver no meio de uma curva (`Bezier`) sem querer perder pontos: segurar `Space` ou usar botão do meio faz **Pan**; soltar retorna ao ponto exato (`SaveExitAndReturnState`).
- **Pan (`H` ou Botão do Meio):** arrastar move a vista instantaneamente em 60 FPS sem redesenhar o documento.
- **Auto-Pan nas bordas (`ZOOAutoPan`):** arrastando seleção ou marquee até `< 12 px` da borda do viewport desloca a câmera suavemente na direção do mouse.
- **Zoom (`Z`):**
  - Scroll no cursor (zoom centrado no ponteiro).
  - Clique esquerdo = zoom in no ponto; **Clique direito ou `Shift+clique` = zoom out**.
  - Arrastar retângulo = zoom exato na caixa selecionada.
  - **`F2`** (zoom único rápido — entra na Lupa, dá 1 zoom/caixa e volta automaticamente para a ferramenta anterior!), **`F3`** (zoom out 2×), **`F4`** (ajustar página/objetos na tela), **`Shift+F2`** (zoom na seleção), **`Ctrl+1`** (`100%` real).
  - Menu **Vistas Salvas** (`ViewBookmark` no dropdown de zoom).

### 2.2 `Pick Tool` (`V` — Idêntica ao CorelDRAW)
- **Deadzone `StartDragDistance` (`4 px` padrão; `8 px` no Zoom):** clique rápido com micro-tremor não move objeto acidentalmente.
- **2 Estágios no Clique:**
  - 1º clique seleciona → **8 alças pretas/ouro de escala + `X` central**.
  - 2º clique em objeto já selecionado → **4 alças de rotação nos cantos + 4 alças de inclinação (`Skew`) nos meios + pivô `⌖` arrastável** (com snap magnético no centro, cantos e outros objetos).
  - `Ctrl` durante rotação trava ângulo de **`15°`** em `15°`; `Ctrl` durante resize espelha/escala pelo centro (`Shift` = escala proporcional `keep_aspect`).
- **Seleção & Marquee (`CStateMarquee`):**
  - Arrasto em área vazia = janela de seleção normal (engloba objetos inteiros); **`Alt + arrasto`** = seleção por **cruzamento** (borda tracejada ciano `#38BDF8` — basta tocar qualquer parte do objeto).
  - **Segurar Botão Direito durante Marquee:** permite mover o próprio retângulo de seleção em voo antes de soltar (comum no Corel para enquadrar uma peça!).
  - **`Tab` / `Shift+Tab`:** cicla seleção objeto a objeto na ordem de empilhamento; `Alt+clique` seleciona objetos atrás de outros (*dig-through*).
  - **Duplicação em voo:** arrastar + **clique único com Botão Direito** (ou apertar **`Space`** / **`Numpad +`**) mantém o original e solta cópia no destino (exibindo fantasma + cursor `+`). **`Ctrl+D`** duplica com último deslocamento; `Enter` / modal aplica deslocamento rápido.
- **Grupos de Seleção `0..9` (`PickToolCore`):** `Ctrl+Shift+0..9` (ou menu/barra rápida) grava seleção corrente no slot `0..9`; `Alt+0..9` recupera imediatamente a seleção salva (evitando conflito com `Ctrl+0` ajustar página).
- **Prévia Congelada + 1 Undo:** durante qualquer arrasto/escala/rotação/skew, o documento não é mutado (`FlattenCacheEntry` + `Transform2D`); 1 único snapshot `Undo` no `mouseUp`.

### 2.3 Réguas, Guias, Snap & `PropertyBar` `"—"`
- **Réguas:** arrastar da régua superior/esquerda cria guia H/V; duplo clique ou `Del` sobre guia em hover remove.
- **Snap (`Alt+Z`):** `BedOrigin`, `Node`, `Midpoint`, `BBoxCorner`, `BBoxCenter`, **`Edge` (segmento próximo em `bw-cad/src/snap.rs`)**, `Guides`, `Grid`, mais linhas guia dinâmicas de alinhamento com objetos vizinhos.
- **`PropertyBar` Inteligente (`PartialDataSource`):** selecionar múltiplos objetos com atributos divergentes (ex.: cantos ou camadas distintas) mostra **`"—"`** no campo divergente ao invés de exibir valor enganoso do primeiro objeto.

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `snap_edge_hits_nearest_point_on_line_and_cubic_bezier`, `save_exit_and_return_restores_previous_tool_on_space_release`, `partial_data_source_marks_mixed_selection_as_ambiguous`, `selection_groups_0_to_9_store_and_recall_existing_ids`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Dar zoom no scroll, usar `F2`, `F3`, `F4`, `Shift+F2`, pan com botão do meio e `Barra de Espaço` alternando `Pick ↔ ferramenta`.
  2. Testar 1º e 2º clique no objeto (escala vs rotação/skew + pivô arrastável + `Ctrl` 15°).
  3. Testar janela de seleção normal, `Alt+arrasto` cruzamento e **botão direito durante Marquee** para reposicionar a seleção.
  4. Arrastar um objeto e apertar botão direito (ou `Numpad +` / `Space`) para duplicar em voo.
  5. Testar `Tab` ciclando peças, `Alt+clique` pegando objeto atrás e `"—"` na barra ao selecionar peças com cantos diferentes.
