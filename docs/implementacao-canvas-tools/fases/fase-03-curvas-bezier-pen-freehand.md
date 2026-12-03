# Fase 03 — Desenho de Curvas (`Bezier`, `Pen`, `Freehand` & `Linha 2 Pontos`)

> **Pré-requisito:** Fase 02 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Unificar `Bezier`, **`Pen` (Caneta com preview ao vivo)**, `Freehand` e `Linha` sob o mesmo núcleo fluido `BezierFreehandCore` com todos os atalhos e fluidez do CorelDRAW.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/nodes.rs` | Editar | Suporte a `auto_reduce_polyline_to_cubic_beziers` com parâmetro de suavidade e *backtrack erase* em polilinha. |
| `beeworks/apps/beeworks-native/src/ui_state.rs` & `ui/toolbar.rs` & `ui/icons.rs` | Editar | Adicionar **`ToolKind::Pen`** no *flyout* de `Bezier` (`B`), mais `freehand_smooth_mm` em `ToolCreationSettings`. |
| `beeworks/apps/beeworks-native/src/tools/curves.rs` | Criar | Implementar `BezierTool`, `PenTool`, `FreehandTool` e `LineTool` compartilhando `BezierFreehandCore`. |
| `beeworks/apps/beeworks-native/src/ui/bars.rs` | Editar | Controles na `PropertyBar`: suavidade `Freehand (0.15..2.5 mm)`, fechamento automático, e `AutoAddDel` na `Pen`. |

---

## 2. Funcionalidades Entregues para Teste

### 2.1 `Bezier` (`B`)
- Clique simples = nó `Cusp` (segmento reto); clique + arrasto = nó `Smooth` puxando tangentes simétricas.
- **Atalhos em voo durante desenho (validados no `re_corel`):**
  - **`C`:** força o próximo nó como *Cúspide* (quebra ângulo).
  - **`S`:** alterna entre *Suave* e *Simétrico*.
  - **`Alt` durante o arrasto da alça:** quebra simetria na hora apenas para o segmento seguinte!
  - Clicar no 1º nó fecha (`#2DD4BF`); `Enter` finaliza aberta; `Backspace` remove último nó; `Esc` cancela.

### 2.2 **`PenTool` (Nova no Flyout)**
- Sempre desenha em `#38BDF8` o **preview contínuo do próximo segmento/curva** até o cursor antes mesmo de você clicar.
- Modo **`AutoAddDel`** na Barra de Propriedades: ao passar sobre segmento já traçado adiciona nó; sobre nó existente remove nó.
- **`Ctrl+Alt+drag`** sobre o caminho duplica; **`Esc`** finaliza o caminho aberto preservando os nós já lançados (sem jogar fora seu trabalho!).

### 2.3 `Freehand` (`F5`) & `Linha 2 Pontos` (`L`)
- **`Freehand` (`F5`):**
  - Slider **Suavidade (`AutoReduce`)** na `PropertyBar` (`0.15..2.5 mm`), convertendo o traço bruto em Béziers limpas com poucos nós.
  - **Apagar voltando sobre o próprio traço:** durante o traço, segurar `Shift` voltando pelo caminho apaga os pontos finais (*backtrack erase*).
  - **`Tab` durante traço:** marca um vértice reto intermediário dentro do desenho livre!
  - Finalizar próximo do início fecha automaticamente (`auto-close`) respeitando `GetPickRect`.
- **`Linha 2 Pontos` (`L`):** 1º clique → arrasto/2º clique com trava angular de `15°` no `Ctrl` e HUD de comprimento + ângulo.

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `bezier_cusp_and_smooth_shortcuts_produce_valid_handles`, `freehand_auto_reduce_reduces_node_count_within_tolerance`, `freehand_backtrack_trims_trailing_points`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. No **`Bezier (B)`**: clicar e arrastar curva, segurar **`Alt`** no meio do arrasto para quebrar canto, usar `C` e `S` e fechar no 1º ponto.
  2. Na nova **`Caneta (Pen)`**: observar a linha/curva de prévia acompanhar o mouse antes do clique, ajustar alças antes de soltar, clicar na linha para inserir nó (`AutoAddDel`) e apertar `Esc` mantendo a curva aberta.
  3. Na **`Mão Livre (F5)`**: ajustar o slider de **Suavidade**, rabiscar com `Shift` voltando para corrigir parte do traço e apertar `Tab` para alternar segmento reto.
