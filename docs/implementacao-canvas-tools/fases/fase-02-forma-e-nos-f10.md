# Fase 02 — Ferramenta Forma / Nós (`F10`) & Polimento Cirúrgico de Curvas

> **Pré-requisito:** Fase 01 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Deixar a ferramenta **`Forma (F10)`** com comportamento cirúrgico equivalente ao `NodeEditToolCore` do Corel: laço irregular, `SnapToJoin`, espelhamento simétrico, suavização automática (`AutoReduceNodes`), alinhamento/distribuição de nós e cantos estilo Corel.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/nodes.rs` | Editar | `align_nodes`, `distribute_nodes`, `auto_reduce_bezier_nodes` (preservando arcos cúbicos), `mirror_paired_nodes`, `rectangle_with_4_radii_styled` (`Fillet`, `Chamfer`, `Scallop`). |
| `beeworks/crates/bw-app/src/state.rs` | Editar | `apply_node_batch_ops` (`Align`, `Distribute`, `AutoReduce`, `MirrorMove`), `set_corner_style_and_radii`, hooks de `NodeTopologyOp`. |
| `beeworks/apps/beeworks-native/src/tools/node_edit.rs` | Editar | Completar máquina de estados `F10` (laço `Alt+arrasto`, `GetDoubleClickTime`, `SnapToJoin`, `ElasticMode`, espelho `eCenterLine`). |
| `beeworks/apps/beeworks-native/src/ui/bars.rs` | Editar | Controles na `PropertyBar` do `F10`: espelho H/V, alinhar/distribuir nós, slider `Reduzir/Suavizar Nós`, `Inverter Direção`, `Elastic Mode`, estilos de canto (`Fillet`/`Chamfer`/`Scallop`). |

---

## 2. Funcionalidades Entregues para Teste

1. **Seleção & Laço (`IrrMarqueeSelection`):**
   - Clique/Shift+clique em nós, *marquee* retangular normal e **`Alt + arrasto` em laço irregular livre** para cercar exatamente nós em curvas complexas.
   - Segundo clique rápido (dentro do `double_click_time` do sistema) em nó deleta; clique duplo em segmento insere nó no ponto exato (`t`); `Ctrl+A` seleciona todos os nós da curva ativa.
2. **`SnapToJoin` Automático (Crítico para Laser):**
   - Quando exatamente **1 nó terminal aberto** está selecionado e arrastado até `<= snap_radius` da outra extremidade aberta, mostra anel destaque `#2DD4BF` e ao soltar fecha/une automaticamente (`join_end_nodes`).
3. **Espelhamento Simétrico (`eCenterLine` — `None / Ver / Hor / Ambos`):**
   - Toggles na `PropertyBar` do `F10` que emparelham nós opostos da seleção pelo eixo central da `BBox2`: mover/editar um nó de um lado reflete automaticamente no lado simétrico.
4. **Operações em Lote na Barra `F10`:**
   - **Alinhar Nós** (`Hor`/`Ver`), **Distribuir Nós** uniformemente, **Inverter Subcaminho** (muda sentido da seta de corte CAM), **Reduzir/Suavizar Nós** (`AutoReduce` com slider de tolerância mantendo silhueta Bézier) e **Modo Elástico (`ElasticMode`)** proporcional nos nós selecionados.
5. **Cantos de Retângulo (`OffsetAllRoundnesses` por Delta + Estilo):**
   - Sem `Ctrl` move os 4 cantos pelo delta (`novo - antigo`) respeitando clamp individual de cada aresta; com **`Ctrl`** edita apenas 1 canto. Alternância direta entre **Arredondado (`Fillet`)**, **Chanfrado (`Chamfer`)** e **Vieira/Recortado (`Scallop`)**.

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `node_align_distribute_and_auto_reduce_preserve_shape`, `node_mirror_moves_paired_opposite_nodes`, `snap_to_join_closes_single_open_endpoint`, `corner_styles_fillet_chamfer_scallop_produce_valid_closed_loops`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Selecionar nós com caixa normal e depois com **`Alt+arrasto` (laço livre)** em volta de nós específicos.
  2. Duplo clique na aresta para criar nó exato no ponto clicado; mover alças (`Cúspide` / `Suave` / `Simétrico`); puxar uma ponta aberta até encostar na outra e ver fechar sozinho (`#2DD4BF`).
  3. Ligar **Espelho H/V** no `F10` e arrastar um lado de uma peça simétrica vendo o outro lado acompanhar ao vivo.
  4. Alinhar nós e testar o slider **Reduzir Nós** numa curva densa.
  5. Testar cantos de retângulo em `F10` (`Fillet`, `Chamfer`, `Scallop`, travado vs `Ctrl` canto único).
