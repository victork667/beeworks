# Entrega 2 — Editor de Nós Bézier (`F10`), Arredondamento Interativo e Ferramentas CorelDRAW

**Status:** Especificada / Pronta para implementação após Entrega 1  
**Objetivo:** Dotar o BeeWorks da capacidade real de edição sub-objeto do **CorelDRAW** — manipulação direta de nós Bézier cúbicos, alças tangentes, adição/remoção/quebra de nós, arredondamento interativo no canvas, caneta Bézier ponto-a-ponto e texto vetorial convertido para corte/gravação.

---

## 1. Modelo Matemático Existente a Estender (`bw-cad/src/geometry.rs`)

A estrutura canônica de `bw-cad` já armazena curvas cúbicas com o modelo exato de continuidade do CorelDRAW:

- `NodeType::Cusp`: alças `handle_in` e `handle_out` independentes (quina viva).
- `NodeType::Smooth`: `handle_in`, `pos` e `handle_out` colineares em sentidos opostos com comprimentos livres.
- `NodeType::Symmetrical`: `handle_in`, `pos` e `handle_out` colineares com comprimentos idênticos (`|handle_in - pos| == |handle_out - pos|`).

### Operações Sub-Caminho a Implementar em `crates/bw-cad/src/nodes.rs`

1. **Mover Nó e Alças (`move_node`, `move_handle`):**
   - Ao arrastar um nó (`idx`), desloca `pos`, `handle_in` e `handle_out` pelo mesmo `(dx, dy)`.
   - Ao arrastar `handle_in` ou `handle_out`, preserva automaticamente a regra geométrica do `NodeType` ativo (`set_handle_in` / `set_handle_out`).
2. **Inserir Nó na Curva (`insert_node_at(subpath_idx, seg_idx, t)`):**
   - Se segmento reto (`handle_out == None && next.handle_in == None`): interpolação linear `p(t) = a.lerp(b, t)`.
   - Se segmento cúbico: **subdivisão exata de De Casteljau** no parâmetro `t ∈ (0, 1)`, dividindo o segmento em duas cúbicas idênticas sem alterar a silhueta da curva em 0,000 mm!
3. **Excluir Nó(s) (`delete_nodes`) mantendo continuidade aproximada:**
   - Remove nós selecionados (impedindo polilinha com `< 2` nós em aberto ou `< 3` em fechado quando aplicável, ou ajustando handles adjacentes).
4. **Converter Segmento (`segment_to_line` / `segment_to_curve`):**
   - *Para Linha:* zera `a.handle_out = None` e `b.handle_in = None`.
   - *Para Curva:* inicializa `a.handle_out = a.pos.lerp(b.pos, 1/3)` e `b.handle_in = a.pos.lerp(b.pos, 2/3)`.
5. **Topologia de Contorno:**
   - `join_end_nodes(tol_mm)`: une nós terminais próximos ou aplica `closed = true`.
   - `break_curve_at_node(node_idx)`: abre um contorno fechado naquele nó ou divide um subcaminho aberto em dois.
   - `reverse_subpath(subpath_idx)`: inverte a ordem dos nós e troca `handle_in ↔ handle_out`.
   - `set_laser_start_node(subpath_idx, node_idx)`: rotaciona o vetor de nós (`nodes.rotate_left(node_idx)`) em subcaminhos fechados para definir exatamente onde o laser perfura a chapa.
6. **Arredondamento / Chanfro Interativo de Retângulo (`EntityMetadata`):**
   - Armazenar cantos parametrizáveis `corner_radii: Option<[f64; 4]>` (`TL, TR, BR, BL`) quando a forma for criada como Retângulo paramétrico até ser explicitamente convertida em curvas (`Ctrl+Q`), permitindo arraste direto dos 4 marcadores de canto no canvas no modo `F10`.

---

## 2. Ferramentas de Criação na Caixa Esquerda (`Toolbar.tsx`)

| Atalho | Ferramenta | Comportamento Interativo no Canvas |
| :--- | :--- | :--- |
| `F10` | **Forma (Shape / Nós)** | Seleciona múltiplos nós por clique ou caixa de seleção; exibe alças tangentes apenas nos nós ativos e nos segmentos adjacentes; duplo clique na aresta adiciona nó; duplo clique no nó remove nó. |
| `B` | **Caneta Bézier** | Clique simples cria nó `Cusp` reto; clique + arraste cria nó `Smooth` puxando alças simétricas em tempo real; passar o cursor sobre o 1º nó exibe marcador `#2DD4BF` indicando fechamento magnético do contorno; `Enter` finaliza aberto; `Esc` cancela. |
| `F5` | **Mão Livre / Polilinha** | Captura traço contínuo do mouse em mm, suaviza ruído de ponteiro via algoritmo **Ramer-Douglas-Peucker** (`ε = 0.25 mm`) com ajuste opcional para curvas cúbicas suaves. |
| `F6` | **Retângulo** | Mantém metadado de retângulo editável; no modo `F10` exibe 4 alças de raio nos vértices (`Shift` ajusta canto individual, padrão ajusta os 4 juntos). |
| `F7` | **Elipse / Torta / Arco** | Property Bar contextual adiciona modo `Elipse Completa`, `Setor (Torta)` e `Arco Aberto` com ângulos inicial/final em graus. |
| `Y` | **Polígono & Estrela** | Property Bar contextual adiciona seletor de lados (`3..24`), alternância `Polígono ↔ Estrela` e campo `Nitidez / Profundidade (%)`. |
| `F8` | **Texto Vetorial** | Clique no canvas abre editor inline de texto + seletor de fonte (`.ttf`/`.otf` do sistema ou fonte embarcada), tamanho em `mm`, espaçamento entre letras e conversão imediata para contornos `Path2D` via crate **`ttf-parser`** (100% offline em Rust, sem dependência de browser para vetorização). |

---

## 3. Property Bar Contextual para Nós (`F10`)

Quando `activeTool === "shape"` e existem nós selecionados, a `PropertyBar` alterna automaticamente para:
- Tipo de Nó: `[Cúspide] [Suave] [Simétrico]`
- Segmento: `[Para Linha] [Para Curva]`
- Topologia: `[+ Adicionar Nó] [- Excluir Nó] [Unir Nós] [Quebrar] [Fechar Curva] [Inverter Direção]`
- Laser CAM: `[Definir Início de Corte ★]` (marca o nó escolhido com seta direcional `#F5B800` no canvas).
- Campos numéricos diretos `X` e `Y (mm)` do nó ativo para posicionamento cirúrgico.

---

## 4. Novos Comandos IPC Tauri (`src-tauri`)

Todos empacotados em structs `#[derive(Deserialize)]`:
- `get_entity_nodes(entity_id: u64) -> EntityNodesDto` (retorna vértices `pos`, `handle_in`, `handle_out`, `node_type`, `closed` e `corner_radii`).
- `commit_node_edits(CommitNodeEditsReq)`: aplica posição de nós/alças, `NodeType`, inserção/remoção ou conversão Linha/Curva em lote com checkpoint único de Undo/Redo.
- `topology_node_op(NodeTopologyReq)`: `JoinEnds`, `BreakAtNode`, `CloseCurve`, `ReverseDirection`, `SetStartNode`.
- `add_bezier_path(AddBezierPathReq)` e `add_freehand_polyline(AddPolylineReq { points, simplify_tol_mm, closed, pen_index })`.
- `add_vector_text(AddVectorTextReq { text, font_family, height_mm, x, y, tracking_pct, pen_index })` usando `ttf-parser` no backend Rust.
- `convert_to_curves(ids: Vec<u64>)` (`Ctrl+Q` no CorelDRAW — fixa retângulos/textos paramétricos como `Path2D` puro).

---

## 5. Plano de Testes Obrigatórios (Anti-Regressão)

Todos os testes abaixo deverão rodar 100% offline em `bw-cad` e `beeworks-desktop` antes do fechamento da Entrega 2:
1. **`de_casteljau_split_preserves_curve_geometry`:** valida que inserir nó em `t = 0.5` numa cúbica mantém erro geométrico `< 1e-6 mm` em todos os `t`.
2. **`node_continuity_constraints_enforced`:** verifica preservação de colinearidade (`Smooth`) e igualdade de módulo (`Symmetrical`) após mover `handle_in`/`handle_out`.
3. **`node_topology_join_break_reverse_and_start_rotation`:** valida abertura, fechamento, inversão de sentido e rotação do ponto inicial de corte sem alterar os vértices.
4. **`rdp_polyline_simplification_reduces_noise`:** garante redução de pontos redundantes em traço livre mantendo erro perpendicular `<= tol_mm`.
5. **`ttf_text_vectorizes_to_valid_closed_paths`:** converte string em curvas `Path2D` com fonte embutida offline validando bounding box positivo e `is_all_closed()` compatível com `WorkMode::Engrave`.
6. **`desktop_state_node_edit_and_undo_roundtrip`:** testa edição de nó e `Ctrl+Z` restaurando geometria original no `AppState`.
