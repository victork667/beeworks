# Fase 08 — Diagramação, Corte & Medição (`Connect`, `Crop`, `Callout`, `Table`, `Measure M` & `SmartDim D`)

> **Pré-requisito:** Fase 07 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Entregar as ferramentas de ligação dinâmica, recorte de área, balões técnicos de anotação e refinamento completo de Tabelas e Cotas.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/document.rs`, `nodes.rs` & `ops.rs` | Editar | `EntitySourceMeta::{Connector, Callout, Table}`, propagação automática de conectores e callouts ao transformar/mover objetos vinculados, `crop_path_to_rect`. |
| `beeworks/crates/bw-app/src/state.rs` | Editar | `add_connector`, `add_callout`, `crop_selection_or_doc`, edição de texto em células de `TableMeta`. |
| `beeworks/apps/beeworks-native/src/ui_state.rs`, `toolbar.rs`, `icons.rs` | Editar | Adicionar `ToolKind::Connect`, `ToolKind::Crop`, `ToolKind::Callout` nos respectivos *flyouts*. |
| `beeworks/apps/beeworks-native/src/tools/diagramming.rs` | Criar | Implementar `ConnectTool`, `CropTool`, `CalloutTool`, upgrade de `TableTool`, `SmartDim` e `Measure`. |

---

## 2. Funcionalidades Entregues para Teste

### 2.1 **`Connect Tool` (Conectores Dinâmicos)**
- 4 modos de roteamento (`re_corel::ConnectCore`): **Linha Reta**, **Ângulo Reto (Ortogonal)** com `RouteDistance` e `RightAngleRoundness`, **Curva B-Spline** e **Curva Bézier**.
- Anexa início e fim a âncoras magnéticas de objetos (`AnchorReference` geométrica ou âncora de usuário).
- **Teste de ouro:** mover `Objeto A` ou `Objeto B` com o `PickTool` recalcula o conector ligado em tempo real!

### 2.2 **`Crop Tool` (Cortar / Aparar Área)**
- Arrastar define retângulo de recorte com 8 alças de ajuste no canvas.
- **`Enter` ou duplo clique no centro da caixa:** classifica os objetos alvo/documento em 3 grupos (`Fora` → remove; `Dentro` → mantém; `Cruzando` → executa recorte booleano vetorial `crop_path_to_rect` ou recorte de bitmap), mantendo 1 passo único de `Undo`.

### 2.3 **`Callout Tool` (Legenda / Chamada Técnica)** & **`Table Tool`**
- **`Callout`:** 1º clique ancora líder no objeto alvo; 2º clique define caixa de legenda editável (`TextModelMeta`) com recuo automático, ponta/seta opcional e vínculo ao objeto.
- **`Table`:** clicar numa célula após criar a grade abre edição direta de texto na célula, além de permitir arrastar divisórias de coluna/linha mantendo zero linhas duplicadas para laser!

### 2.4 Refino `SmartDim` (`D`) & `Measure` (`M`)
- `SmartDim` (`D`): suporte visual explícito para cotas **Horizontais**, **Verticais**, **Alinhadas (Inclinadas)** e **Ângulo/Diâmetro**, mantendo arrasto da linha de extensão e duplo clique para expressão (`fx`).

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `connect_recalculates_path_when_target_entity_moves`, `crop_removes_outside_entities_and_trims_intersecting_paths`, `callout_leader_anchors_to_target_bbox`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Ligar duas caixas com **`Connect`** (modo Ângulo Reto), depois arrastar uma das caixas no `Pick` e ver o fio ortogonal acompanhar sozinho!
  2. Desenhar várias formas espalhadas, abrir **`Crop`**, cercar só a metade de um projeto e dar **`Enter`** vendo a peça cortada limpa na borda!
  3. Inserir um **`Callout`** apontando para um furo e editar o texto dentro de uma **`Table`**.
