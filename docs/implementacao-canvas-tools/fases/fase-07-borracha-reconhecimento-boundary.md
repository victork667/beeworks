# Fase 07 — Ferramentas de Correção & Desenho Inteligente (`Eraser`, `Shape Recognition`, `Boundary` & `Roughen`)

> **Pré-requisito:** Fase 06 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Introduzir as 4 ferramentas de limpeza, extração e estilização de vetores (`EraserTool`, `ShapeRecognitionTool`, `BoundaryTool` e `DrwRoughenTool`) respeitando todas as regras de contorno fechado para corte laser.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/nodes.rs` | Editar | `erase_path_circle` (cápsula booleana + `AutoReduce` + fechamento seguro), `recognize_freehand_shape` (classificador `14` formas), `roughen_path`. |
| `beeworks/crates/bw-app/src/state.rs` | Editar | `erase_entities_along_stroke`, `add_recognized_shape`, `roughen_selection`. |
| `beeworks/apps/beeworks-native/src/ui_state.rs`, `toolbar.rs`, `icons.rs` | Editar | Adicionar `ToolKind::Eraser`, `ToolKind::ShapeRecognition`, `ToolKind::Boundary`, `ToolKind::Roughen` nos *flyouts* corretos (Faca/Borracha, Curvas, Forma). |
| `beeworks/apps/beeworks-native/src/tools/correction.rs` | Criar | Implementar as 4 ferramentas com preview transitório e `PropertyBar` dedicada. |

---

## 2. Funcionalidades Entregues para Teste

### 2.1 **`Eraser Tool` (Borracha Vetorial Segura para Laser)**
- **Modos & Atalhos (`re_corel`):**
  - Ponta **Redonda** ou **Quadrada**, `Espessura/Raio (mm)`, toggle **`Auto-fechar caminhos`** (ligado por padrão para não gerar fendas abertas no corte laser!) e **`Reduzir Nós` (`EraserAutoReduce`)**.
  - **Auto-seleção:** se nada estiver selecionado, clicar num objeto seleciona e já apaga (`Alt` ou tecla **`M`** bloqueiam troca de seleção).
  - **`Shift` + clique:** cria corte reto de borracha entre dois pontos; **`Tab`** fixa o vértice e encadeia uma **polilinha reta de borracha**!
  - **Ajuste rápido de raio:** segurando `Shift+arrasto vertical` ou campo na barra antes do traço.

### 2.2 **`Shape Recognition Tool` (Desenho Inteligente — `RecoShapeFactory`)**
- Captura até `10.000` pontos; segurar **`Shift`** no meio do rabisco apaga de volta o final do traço; após soltar o mouse (`DrawingAssistanceDelay` ~`200 ms`), reconhece automaticamente em **14 classes**:
  - Linha, Círculo, Elipse, Triângulo (Equilátero/Isósceles/Genérico), Quadrado, Retângulo, Paralelogramo, Losango, Trapézio, Seta e V.
- Controles na barra: **`Nível de Reconhecimento (0..5)`** e **`Nível de Suavidade (0..5)`** (em `>= 3` ativa alinhamento e simetria automáticos da forma reconhecida).

### 2.3 **`Boundary Tool` (Limite Direto)** & **`DrwRoughen Tool` (Áspero/Serrilhado)**
- **`Boundary Tool`:** atalho/botão de ferramenta no flyout e contextual ao selecionar múltiplas peças sobrepostas — gera contorno externo único limpo filtrando peças vazias e reduzindo nós em excesso.
- **`DrwRoughen Tool`:** ajusta **Frequência** e **Amplitude (`mm`)**; arrastar na borda de uma forma cria contorno irregular em preview instantâneo e converte automaticamente primitivos/grupos em curvas ao confirmar (`1 Undo`).

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `eraser_vector_closes_hollow_capsule_without_open_paths`, `shape_recognizer_classifies_hand_circle_rect_triangle_and_line`, `roughen_preserves_closed_subpath_count`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Passar a **Borracha (`Eraser`)** sobre um quadrado ou círculo e confirmar no `F10` que o corte fechou limpo sem pontas soltas (`Auto-fechar`). Testar **`Shift+Tab`** fazendo borracha reta em L.
  2. Rabiscar um círculo torto, um triângulo e um retângulo com **`Shape Recognition`** e ver virarem formas perfeitas automaticamente!
  3. Selecionar letras/peças sobrepostas e clicar em **`Boundary`** para gerar a silhueta externa pronta para recorte; aplicar **`Roughen`** numa borda.
