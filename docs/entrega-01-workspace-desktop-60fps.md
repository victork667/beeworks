# Entrega 1 — Workspace Desktop Profissional (CorelDRAW + LaserSoft) & Canvas 60 FPS

**Status:** Concluída, verificada e publicada (`3e1fe17`)  
**Escopo:** Reestruturação completa da aplicação desktop `beeworks-desktop` (Tauri v2 + React + TypeScript + `bw-cad`/`bw-cam`/`bw-comm`/`bw-import`) para eliminar aparência web, adotar o fluxo de janela técnica do CorelDRAW + LaserSoft e oferecer manipulação direta a 60+ FPS no `<canvas>`.

---

## 1. Arquitetura Visual e Ergonomia do Shell

O layout ocupa `100vw × 100vh` sem rolagem externa (`grid-template-rows: 26px 34px 40px 1fr 24px`) aplicando a proporção cromática **85 / 10 / 5** (`#0D0E10` obsidiana, `#15171B` grafite, `#1E2127` elevado, `#2A2E37` borda, `#F5B800` ouro e zero vermelho):

| Faixa / Região | Componente | Responsabilidade |
| :--- | :--- | :--- |
| **Menu Bar (`26 px`)** | `MenuBar.tsx` | Menus suspensos nativos (`Arquivo`, `Editar`, `Exibir`, `Objeto`, `Processo/CAM`, `Máquina`, `Ajuda`) com atalhos listados à direita. |
| **Barra Padrão (`34 px`)** | `StandardBar.tsx` | Ações de arquivo, Undo/Redo, Copiar/Colar/Duplicar, seletor de Zoom (`25%..400%`, `F4`, Seleção), toggles de Réguas/Grade/Guias e dropdown **Alinhar a** (Snap Magnético). |
| **Property Bar (`40 px`)** | `PropertyBar.tsx` | **Sem seleção:** largura/altura da mesa, unidade (`mm`/`cm`), passo de Nudge, deslocamento de `Ctrl+D` e passo da grade. **Com seleção:** grade **9-pontos (`3×3`)**, `X`, `Y`, `L`, `A` com cadeado de proporção, Ângulo (°), Espelhar H/V, Raio de Cantos (`mm`), `Agrupar/Desagrupar/Combinar/Separar`, Alinhamentos (`P/L/C/R/T/E/B`), Booleanas (`Soldar/Aparar/Interseção`) e Offset (`±0.15 mm`). |
| **Toolbox Esquerda (`46 px`)** | `Toolbar.tsx` | Ferramentas verticais `20×20` (`stroke 1.5 px`) com barra indicadora `#F5B800` de `3×24 px`: `Selecionar (V)`, `Forma/Nós (F10)`, `Zoom (Z)`, `Pan (H)`, `Linha (L)`, `Retângulo (F6)`, `Elipse (F7)`, `Polígono (Y)` e `Simular CAM (S)`. |
| **Centro (`1fr`)** | `DocumentTabs.tsx` + `VectorCanvas.tsx` | Abas de múltiplos documentos (`+` / fechar `×`) acima de um `<canvas>` HiDPI 60 FPS com réguas, linhas-guia e player CAM flutuante. |
| **Dock Direita (`312 px`)** | `RightDock.tsx` + Modais | Tabela de `Camadas` estilo LaserSoft (`Cor | Modo | Vel. | Pot. | Saída ✓` + `Subir/Descer/Editar`) e bloco `Controle da Máquina` logo abaixo com busca USB FTDI, leitura de telemetria, compilação `PhSoft34`, defeitos, cruz `X/Y/Z` (travada em modo seguro offline) e `Parada de Segurança (Esc)`. |
| **Borda Direita (`26 px`)** | `VerticalPalette.tsx` | Paleta vertical fixa das 16 cores BeeWorks (zero vermelho) para atribuição instantânea de camada aos objetos selecionados. |
| **Status Bar (`24 px`)** | `StatusBar.tsx` | Resumo do objeto selecionado (`Nome · L × A mm`), posição do cursor em tempo real, estado do Snap, Zoom % e status da controladora. |

---

## 2. Motor Interativo do Canvas (60 FPS Locais + Commit Atômico Rust)

Para evitar latência de IPC durante o arraste, todas as transformações geométricas interativas rodam localmente no `<canvas>` e sincronizam um único comando atômico no backend Rust ao soltar o mouse (`onMouseUp`):

1. **Modo 1 (1º Clique — Redimensionamento):** 8 alças quadradas `#F5B800`. Pressionar `Ctrl` ou manter o cadeado de proporção trava a razão `L/A` nos cantos; no `mouseUp` chama `set_selection_bounds`.
2. **Modo 2 (2º Clique na Seleção — Rotação e Inclinação/Skew):**
   - Alterna automaticamente as alças dos cantos para anéis de rotação (`Ctrl` trava a cada `15°`) e as bordas para diamantes de *skew* (até `±45°`), exibindo o **pivô central arrastável (`⊕`)**.
   - Ao soltar, invoca `transform_selection` usando `Transform2D::rotate_deg_around` ou `Transform2D::skew_around` no núcleo `bw-cad`.
3. **Réguas e Linhas-Guia:** Réguas de `24 px` no topo e à esquerda com ticks maiores/menores. Arrastar a partir da régua cria guias `#38BDF8`; clique direito sobre uma guia permite removê-la.
4. **Snap Magnético Visual:** Detecção em tempo real (`computeSnapPoint`) por prioridade: `Origem / Centro Mesa`, `Centro`, `Borda` (linhas dinâmicas de alinhamento com objetos vizinhos), `Nó`, `Ponto Médio`, `Guia` e `Grade`.

---

## 3. Extensões Implementadas no Backend Rust

### 3.1 `bw-cad` (`crates/bw-cad/src/geometry.rs`)
- Adicionado `Transform2D::skew_around(skew_x_rad: f64, skew_y_rad: f64, pivot: Point2) -> Self` usando a matriz afim `[1.0, tan(sy), tan(sx), 1.0, 0.0, 0.0]` transladada pelo pivô.

### 3.2 `beeworks-desktop` (`src-tauri/src/state.rs` e `commands.rs`)
`AppState` passou a gerenciar `tabs: Vec<DocumentTab>` (`doc`, `history`, `cam_plan`, `dirty`), `active_tab_id` e `clipboard: Vec<Entity>`, expondo os seguintes grupos de comandos Tauri:

- **Abas e Mesa:** `get_workspace`, `create_tab`, `switch_tab`, `close_tab`, `new_document`, `set_bed_size`.
- **Criação e Edição:** `add_rectangle`, `add_ellipse`, `add_polygon`, `add_line`, `delete_entities`, `copy_selection`, `paste_clipboard`, `duplicate_selection`, `group_selection`, `ungroup_selection`, `combine_selection`, `break_apart_selection`.
- **Transformações Precisas:** `transform_selection` (translação, escala, rotação por pivô, *skew*), `set_selection_bounds` (âncora 9-pontos `Anchor9Dto` + `keep_aspect`), `mirror_selection`, `apply_corner_radius`, `align_selection`, `boolean_selection`, `offset_selection`.
- **Camadas e I/O:** `assign_layer`, `update_layer_params`, `move_layer_order`, `toggle_layer_output`, `set_entity_flags`, `undo_action`, `redo_action`, `import_bytes_doc`, `import_file_doc`, `export_svg_string`.
- **CAM & Hardware (Somente Leitura):** `run_cam_plan`, `auto_fix_geometry`, `compile_current_job`, `scan_serial_ports`, `probe_hardware`, `calc_pulse_calibration`, `calc_rotary_calibration`.

---

## 4. Atalhos de Teclado Disponíveis

| Atalho | Ação |
| :--- | :--- |
| `V` / `F10` / `Z` / `H` | Ferramenta Seleção / Forma (Nós) / Zoom / Pan |
| `F6` / `F7` / `Y` / `L` / `S` | Retângulo / Elipse / Polígono / Linha / Simular CAM |
| `Ctrl+N` / `Ctrl+I` / `Ctrl+E` | Nova Aba / Importar / Exportar SVG |
| `Ctrl+Z` / `Ctrl+Y` | Desfazer / Refazer |
| `Ctrl+C` / `Ctrl+V` / `Ctrl+D` / `+` | Copiar / Colar / Duplicar com passo / Duplicar no mesmo lugar |
| `Ctrl+G` / `Ctrl+U` / `Ctrl+L` / `Ctrl+K` | Agrupar / Desagrupar / Combinar / Separar |
| `P` / `L` / `R` / `T` / `B` / `C` / `E` | Centralizar na Mesa e Alinhamentos CorelDRAW (com seleção) |
| `F4` / `Shift+F2` | Enquadrar Mesa / Enquadrar Seleção |
| `Setas` (+ `Shift`) / `Del` / `Esc` | Nudge em mm (`5×` com Shift) / Excluir / Parada Segura |

---

## 5. Verificação Registrada

Validado via `scripts/verify.ps1` e `cargo build -p beeworks-desktop`:
- `check:zero-red`: `0` violações de vermelho em `src/`.
- `tsc --noEmit && vite build`: `46 modules transformed`, `0` erros.
- `cargo test --workspace`: **51 testes aprovados** (`beeworks-desktop`: 10, `bw-cad`: 6, `bw-cam`: 7, `bw-comm`: 9, `bw-import`: 7, `bw-protocol`: 12).
- `cargo clippy --workspace --all-targets -- -D warnings`: `0` warnings.
- Binário Windows gerado: `target\debug\beeworks-desktop.exe` (`25.611.776` bytes).
