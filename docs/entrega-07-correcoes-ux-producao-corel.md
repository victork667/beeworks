# Entrega 7 — Correções Críticas de Produção, UX Desktop Nativa, Fluxo CorelDRAW & Exportação Multiformatos

**Status:** Concluída e Verificada (Fases 7A, 7B, 7C e 7D)  
**Objetivo:** Corrigir todas as inconsistências operacionais, visuais e de produção identificadas na primeira versão instalável (`v0.1.0`), alinhando o fluxo de corte a laser com a operação real do `LaserSoft V7.22.20`, eliminando comportamentos típicos de navegador no shell WebView2, entregando diálogos nativos do Windows Explorer com configurações avançadas estilo CorelDRAW e refinando a barra de ferramentas com menus *flyout* e novas primitivas vetoriais.

---

## 1. Visão Geral & Mapa de Causas-Raiz

A auditoria sobre os testes práticos e capturas de tela comparativas (`BeeWorks v0.1.0` × `LaserSoft V7.22.20` × `CorelDRAW`) identificou **8 frentes de correção e evolução**:

| # | Problema / Melhoria Solicitada | Causa-Raiz Atual no Código | Escopo da Solução |
| :--- | :--- | :--- | :--- |
| **1** | **Barra de rolagem horizontal estilo navegador** abaixo da barra de propriedades | [app.css#L307-L316](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/styles/app.css#L307-L316) usa `overflow-x: auto; white-space: nowrap` sem estilização nem agrupamento responsivo em [PropertyBar.tsx](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/components/PropertyBar.tsx) | Remover scrollbar horizontal da `PropertyBar`, adicionar menu de estouro `»` estilo desktop, compactar grupos secundários e estilizar scrollbars escuras discretas apenas onde há rolagem real |
| **2** | **Fluxo `Download` & `Machine Control`** incompleto frente ao LaserSoft | [RightDock.tsx](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/components/RightDock.tsx) exibe apenas *Compilar PhSoft34 / Iniciar / Enquadrar*; o envio (`download`) ficou escondido na aba 4 do `MachineModal` e `machine_execute_guarded` em [state.rs](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src-tauri/src/state.rs) ainda não despacha pacotes no canal real `COM5`/UDP | Reestruturar `Controle da Máquina` fiel ao LaserSoft com split-button **Download ▾**, **Parâmetros**, **Iniciar / Pausar / Parar**, **Run Box / Clip Box / Luz**, **Jog + Passo**, barra de progresso e transmissão real via `LaserSession` |
| **3** | **Camada azul fantasma** na lista sem existir desenho azul no canvas | [Document::ensure_layer_for_pen](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cad/src/document.rs) cria camadas que permanecem em `doc.layers` mesmo após exclusão ou troca de cor dos objetos | Persistir presets por caneta (`layer_presets`) e executar `prune_empty_layers()` sempre que entidades forem criadas, removidas, editadas ou reatribuídas |
| **4** | **Origem de corte no canto da mesa `(0,0)`** em vez do canto superior esquerdo do objeto | `OptimizeConfig::default().start_origin = Point2::new(0.0, 0.0)` em [optimize.rs#L45](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/optimize.rs#L45) e coordenadas absolutas em [compiler.rs#L67-L100](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-cam/src/compiler.rs#L67-L100) | Introduzir `JobOriginMode::TopLeftOfJob` como padrão obrigatório, relativizar toolpath e binário `PhSoft34` à `job_origin` (`active_bbox.min_x, active_bbox.min_y`) e desenhar o marcador permanente de origem no canvas (ZERO vermelho) |
| **5** | **`Salvar` / `Salvar Como` sem tela do Explorer** | [App.tsx#L328-L346](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/App.tsx#L328-L346) usa `<a download>` HTML, gravando direto em `Downloads/` sem diálogo nem vínculo de caminho | Integrar `tauri-plugin-dialog`, adicionar `file_path` em `DocumentTab`, comandos `save_project_bw_to_path` / `load_project_bw_from_path`, atalhos `Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+O` e confirmação ao fechar aba suja |
| **6** | **Ausência de Tela de Início** estilo CorelDRAW com arquivos recentes | [App.tsx](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/App.tsx) abre direto um documento demo único sem aba `Início` nem histórico recente | Criar aba fixa `Início` em `DocumentTabs`, componente `WelcomeView` (Começar, Área de Trabalho, Modelos Laser, Atalhos), miniaturas SVG e persistência em `%APPDATA%/com.beeworks.lasercam/recent_files.json` |
| **7** | **Exportação/Importação sem Explorer + diálogo por formato** e faltando `.EPS`, `.AI`, rasters e `.RD` | [ExportModal.tsx](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/components/ExportModal.tsx) e [bw-import](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/crates/bw-import/src/export.rs) cobrem apenas `SVG`, `DXF`, `PLT`, `PDF` via `<a download>`, sem `.eps`/`.ai`/raster nativos nem diálogo pós-seleção | Implementar fluxo Corel em 2 passos (Explorer nativo para escolher pasta + formato → modal específico `Geral` / `Avançadas` para o formato), exportadores nativos `EPS`, `AI`, `PNG/JPG/BMP/WEBP`, `RD`, e parser vetorial EPS nativo |
| **8** | **Refinamento de ferramentas CorelDRAW** & menus *flyout* | [Toolbar.tsx](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/components/Toolbar.tsx) possui apenas 1 nível plano de botões sem `3 pontos`, `Espiral`, `Formas comuns`, `Impacto`, `Papel gráfico` nem `Tabela` | Introduzir `ToolFlyout` na `Toolbar` e implementar geometrias precisas em `bw-cad` (sem linhas duplicadas no corte a laser) + enumeração de fontes do Windows para `Texto` |

---

## 2. Invariantes Protegidas (Obrigatórias na Implementação)

1. **ZERO VERMELHO Absoluto:** proibida qualquer cor com `r > 170 && g < 80 && b < 80` em marcadores de origem, botões de parada, alertas ou abas (validado por `npm run check:zero-red` e `palette_strictly_obeys_zero_red_rule`). O marcador de origem no canvas substitui o quadrado vermelho do `LaserSoft` por **ouro brilhante `#FFD038` com núcleo `#0D0E10` e contorno `#2DD4BF`**.
2. **Contrato de Hardware `COM5` / UDP:** USB Serial FTDI (`VID_0403`, `921600 8N1 DTR=1 RTS=1`) usa exclusivamente `FramingMode::RawStream`; UDP (`40200`/`50200`) usa `FramingMode::Checksum16Header`; `PhSoft34` e limite de `1024` bytes por chunk permanecem inalterados.
3. **Segurança Física:** leitura é sempre passiva; `Download`, `Start`, `RunBox`, `ClipBox`, `Jog`, `Datum`, `Light/Pulse` e escrita de registradores passam por confirmação explícita do operador quando atuam sobre hardware real; `Stop` / `Parada de Segurança (Esc)` nunca podem ser bloqueados.
4. **Pastas Protegidas:** `LaserSoft-V7.22.20/` e `id-visual/` continuam estritamente somente leitura.
5. **100% Offline e Determinístico:** todo parser/exportador e todo fluxo de comunicação devem operar em testes automatizados offline (`MockTransport` / loopback UDP) sem exigir `COM5`, rede externa, Ghostscript ou Inkscape.

---

## 3. Especificação Detalhada por Pilar

### Pilar 1 — Layout Desktop Nativo & Remoção de Scrollbars de Navegador

#### Diagnóstico
Em [app.css#L307-L316](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/styles/app.css#L307-L316), `.property-bar` declara `overflow-x: auto; white-space: nowrap;`. Quando há entidades selecionadas (ou no modo `F10`/`Esboço`), a largura combinada dos controles excede `1366 px`/`1400 px`, fazendo o WebView2 exibir uma barra de rolagem horizontal clara típica de página web, além de cortar o último controle (`Construção`).

#### Especificação da Solução
1. **`PropertyBar` sem rolagem horizontal (`src/components/PropertyBar.tsx` + `src/styles/app.css`):**
   - Alterar `.property-bar` para `overflow: hidden; white-space: nowrap; position: relative;`.
   - Agrupar controles secundários que só aparecem em contextos específicos em botões compactos com popover:
     - **`Restrições ▾`** (em vez de 4 botões separados `Concêntrico`, `= Igual`, `H`, `V` fixos lado a lado em seleções gerais).
     - **`Cantos ▾`**: input numérico único (`mm`) com ícone de cadeado para alternar edição uniforme × 4 cantos individuais sob demanda.
     - **`Alinhar & Modelar ▾`** quando `selectedIds.length >= 2`, mantendo acesso direto pelos atalhos (`P`, `L`, `R`, `T`, `B`, `C`, `E`) e pelo docker `Alinhar`.
   - Implementar cálculo de overflow via `ResizeObserver` nos grupos da `PropertyBar`: qualquer bloco além da largura disponível do container é movido automaticamente para um **botão de estouro `»` (Overflow Popover)** fixo na extremidade direita da barra, mantendo a interface limpa em qualquer resolução (`>= 1100 px`).
2. **Estilização Global de Scrollbars Escuras (apenas para listas verticais):**
   - Aplicar regras WebKit/Chromium em `app.css` (`::-webkit-scrollbar` com `width: 6px; height: 6px;`, track `#0D0E10`, thumb `#2A2E37` e hover `#F5B800`) **exclusivamente** sobre áreas roláveis intencionais (`.docker-scroll`, `.layer-table-wrap`, `.wire-log`, `.modal-dialog`), garantindo `overflow: hidden` no `body`, `#root`, `.desktop-shell` e `.property-bar`.

---

### Pilar 2 — Painel `Controle da Máquina` Fiel ao Fluxo LaserSoft & Download Real para Controladora

#### Diagnóstico
No estado atual ([RightDock.tsx#L635-L805](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/components/RightDock.tsx#L635-L805)), o painel lateral expõe `Simular CAM`, `Compilar PhSoft34`, `Iniciar`, `Enquadrar` e `Defeitos (N)`, mas não possui o fluxo operacional direto do `LaserSoft` (`Parameters`, **Download ▾**, `Start`, `Pause/Continue`, `Stop`, `Run Box`, `Clip Box`, `Light`, `Jog XY/Z + Datum`). Para cortar na máquina, o usuário hoje precisa abrir outro modal e caçar a aba 4.

#### Especificação da Interface (`RightDock.tsx`)
Reorganizar a seção inferior da aba `Laser` com identidade escura BeeWorks (**ZERO VERMELHO**):

1. **Barra de Conexão & Estado:**
   - Linha 1: `[Buscar USB]` + seletor `[USB: COM5 (FTDI) | UDP: 192.168.1.100 | SIM-OFFLINE]` + botão `[Conectar / Desconectar]` + `[...]` (abre `MachineModal`).
   - Badge de estado ao vivo no cabeçalho: `Offline` · `Pronta (968869)` · `Enviando 42%` · `Cortando` · `Pausada`.
2. **Linha Principal de Produção (`Parâmetros` + Split-Button `Download ▾`):**
   - **`[Parâmetros]`:** abre diretamente a aba `Parâmetros & Fábrica` do `MachineModal`.
   - **`[⬇ Download ▾]` (botão primário ouro `#F5B800`):**
     - **Clique no corpo (`Download`):**
       1. Verifica conexão ativa (se `Disconnected`, tenta leitura automática na porta selecionada ou instrui conectar).
       2. Valida geometria (`blocking_error_count == 0` ou confirmação se houver alertas).
       3. Compila o job atual em `PhSoft34` com coordenadas **relativas à origem do objeto** (Pilar 4).
       4. Abre popover rápido com o nome do arquivo na memória da placa (máx. 32 bytes ASCII, preenchido a partir do nome da aba) e envia em pacotes `<= 1024 B` via `LaserSession::download_document`, exibindo barra de progresso em tempo real (`chunks_sent / total_chunks`).
     - **Clique na seta `▾`:**
       - `Download para Controladora (COM5 / UDP)`
       - `Download + Iniciar Imediatamente` (exige confirmação dupla explícita)
       - `Exportar Arquivo de Máquina (.RD)` (abre Explorer nativo)
       - `Abrir Memória Interna da Placa`
3. **Grade de Execução e Enquadramento (3 colunas × 2 linhas, idêntica em fluxo ao LaserSoft):**
   - Linha 1: **`[Iniciar]`** | **`[Pausar / Continuar]`** | **`[Parar]`** *(Parar sempre habilitado e sem modal de confirmação)*.
   - Linha 2: **`[Run Box]`** *(enquadra retângulo de trabalho na placa; também ajusta zoom se offline)* | **`[Clip Box]`** *(recorte/teste de área mínima)* | **`[Luz / Pulso]`** *(disparo de pulso momentâneo configurável em ms com confirmação)*.
4. **Bloco Jog Manual + Passo:**
   - Seletor discreto de passo de jog: `1 mm` | `5 mm` | `10 mm` | `50 mm` + checkbox `"Confirmar antes de cada Jog"` (ativo por padrão em hardware físico).
   - Cruz XY (`Y+`, `X-`, `Datum`, `X+`, `Y-`) e coluna Z (`Z+`, `Datum Z`, `Z-`).
5. **Rodapé de Diagnóstico CAM + Segurança:**
   - Linha compacta `[Simular CAM]` + `[Defeitos (N)]` + cartões `Tempo / Custo` e `Área Laser`.
   - Faixa fixa inferior **`Parada de Segurança (Esc)`** em âmbar/ouro de alto contraste.

#### Especificação Backend (`state.rs`, `commands.rs`, `bw-comm`)
```mermaid
sequenceDiagram
    participant UI as RightDock / Download
    participant Tauri as AppState (state.rs)
    participant CAM as bw-cam (compile_to_phsoft)
    participant Comm as LaserSession (bw-comm)
    participant HW as Controladora COM5 / UDP

    UI->>Tauri: machine_download_current_job(doc_name, confirmed=true)
    Tauri->>CAM: build_cam_plan + relativizar por job_origin + compile_to_phsoft
    CAM-->>Tauri: CompiledJob (chunks <= 1024 B)
    Tauri->>Comm: session.download_document(doc_name, raw_bytes, cancel_flag, on_progress)
    loop Cada chunk <= 1024 bytes
        Comm->>HW: TX framed PhSoft34
        HW-->>Comm: RX ACK
        Comm-->>Tauri: TransferProgress(chunks_sent, total_chunks)
        Tauri-->>UI: emit("machine:transfer-progress")
    end
    Tauri-->>UI: MachineStatusDto + Toast("Arquivo enviado para a máquina")
```

- Estender `machine_execute_guarded` para despachar em hardware real (`FtdiSerialTransport` ou `UdpNetworkTransport`) quando `simulate_mode == false`:
  - `"download"` → `LaserSession::download_document` + registro `DocumentControl { op: Select, filename }` para deixar o arquivo recém-enviado selecionado para corte.
  - `"start"` / `"pause"` / `"continue"` / `"stop"` / `"run_box"` / `"clip_box"` / `"pulse"` / `"jog"` / `"datum"` → `DeviceCommand::Realtime(...)` com `AtomicBool` de cancelamento compartilhado para que `"stop"` interrompa até mesmo uma transferência em andamento.
- Manter execução determinística em `MockTransport` quando `simulate_offline == true` para testes unitários offline.

---

### Pilar 3 — Eliminação de Camadas Fantasmas (Tabela `Camadas` Sempre Sincronizada)

#### Diagnóstico
Na imagem enviada pelo usuário, havia apenas objetos nas camadas `Ouro` (`C00`) e `Laranja`, porém a tabela `Camadas (Ordem de Corte)` continuava listando a camada `C01` (azul) sem nenhum desenho usando essa cor. Isso acontece porque `Document::ensure_layer_for_pen` adiciona `Layer` em `doc.layers`, mas operações de exclusão (`delete_entities`), troca de cor (`assign_layer`) e booleanas nunca removem camadas que ficaram com `0` entidades/rasters.

#### Especificação da Solução (`bw-cad/src/document.rs` e `state.rs`)
1. **Memória de Presets (`layer_presets`):**
   - Adicionar `#[serde(default)] pub layer_presets: BTreeMap<u8, LayerParams>` em `Document`.
   - Sempre que `update_layer_params` ou `toggle_layer_output` alterar uma camada, atualizar também `doc.layer_presets.insert(layer.params.pen_index, layer.params.clone())`.
   - Quando `ensure_layer_for_pen(pen)` precisar criar uma nova entrada em `doc.layers`, consultar primeiro `doc.layer_presets.get(&pen)` para restaurar automaticamente velocidade, potência, modo e `is_output` previamente configurados pelo usuário.
2. **Poda Automática `Document::prune_empty_layers(&mut self)`:**
   - Manter em `doc.layers` **somente** camadas cujo `id` é referenciado por pelo menos 1 entidade em `doc.entities` ou 1 raster em `doc.rasters`.
   - Invocar `doc.prune_empty_layers()` automaticamente ao final de:
     - `new_document` / `create_tab` (documento vazio inicia com `layers = []` na tabela até o primeiro objeto ser criado ou importado);
     - `delete_entities`, `assign_layer`, `boolean_selection`, `combine_selection`, `auto_fix_geometry`;
     - `load_project_bw_from_path`, `import_bytes_doc`, `import_file_doc`;
     - `undo` e `redo` (para garantir consistência após desfazer criações).
3. **Seleção Ativa de Cor na Paleta Lateral (`VerticalPalette`):**
   - A `VerticalPalette` à direita permanece mostrando todas as cores disponíveis para atribuição/desenho, enquanto a tabela `Camadas (Ordem de Corte)` exibe exatamente e somente as cores ativas presentes no projeto.
   - Se `selectedLayerId` apontar para uma camada podada após uma exclusão, `App.tsx` seleciona automaticamente `snap.layers[0]?.id` (ou mantém `activePen`).

---

### Pilar 4 — Origem de Corte Sempre no Canto Superior Esquerdo do Objeto (Não da Mesa)

#### Diagnóstico
Conforme mostrado nos prints comparativos (`LaserSoft` marca o quadrado de origem exatamente no vértice superior esquerdo do retângulo desenhado; o `BeeWorks` traça uma linha azul de viagem rápida partindo do canto superior esquerdo `(0, 0)` da mesa até o objeto):
- Em [optimize.rs#L45](file:///D:/PROJETOS/22 - Laser Soft/beeworks/crates/bw-cam/src/optimize.rs#L45), `OptimizeConfig::default()` fixa `start_origin = Point2::new(0.0, 0.0)`.
- Em [compiler.rs#L67-L100](file:///D:/PROJETOS/22 - Laser Soft/beeworks/crates/bw-cam/src/compiler.rs#L67-L100), os bytes `PhSoft34` gravam coordenadas absolutas da mesa (`min_x..max_x`), fazendo a máquina física sair procurando a posição absoluta da mesa em vez de cortar a partir do ponto zero que o operador posicionou com as setas da máquina.

#### Especificação Matemática e Visual

1. **Enum `JobOriginMode` em `bw-cam/src/optimize.rs`:**
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
   #[serde(rename_all = "snake_case")]
   pub enum JobOriginMode {
       #[default]
       TopLeftOfJob,
       TopCenterOfJob,
       TopRightOfJob,
       MidLeftOfJob,
       CenterOfJob,
       MidRightOfJob,
       BottomLeftOfJob,
       BottomCenterOfJob,
       BottomRightOfJob,
       AbsoluteBed,
   }
   ```
   - Adicionar `#[serde(default)] pub origin_mode: JobOriginMode` em `OptimizeConfig` (padrão **`TopLeftOfJob`**).
   - Adicionar `#[serde(default)] pub job_origin: Option<Point2>` em `ToolpathProgram`.

2. **Cálculo Determinístico de `job_origin`:**
   - Calcular `output_bbox`: união das bboxes de todas as entidades visíveis (`!is_construction`) pertencentes a camadas com `is_output == true` (+ rasters em camadas ativas).
   - Calcular `work_bbox`: união das bboxes de todas as entidades visíveis (`!is_construction`), incluindo camadas com `is_output == false` (regra de enquadramento do LaserSoft).
   - Base de referência `ref_bb = output_bbox.or(work_bbox)`:
     - Se `origin_mode == AbsoluteBed`: `job_origin = Point2::new(0.0, 0.0)`.
     - Se `origin_mode == TopLeftOfJob` (**padrão**): `job_origin = Point2::new(ref_bb.min_x, ref_bb.min_y)`.
     - Para os demais 8 pontos âncora (`TopCenterOfJob`, `CenterOfJob`, `BottomRightOfJob`, etc.): calcular interpolando `(min_x, max_x)` e `(min_y, max_y)` de `ref_bb`.
   - Em `generate_toolpath`:
     - Inicializar `current_pos = job_origin` antes do loop de ordenação `NearestNeighbor` / `2-Opt`! Assim, o algoritmo escolhe o primeiro contorno/furo mais próximo da origem superior esquerda do trabalho, sem deslocamento falso desde `(0, 0)` da mesa.

3. **Relativização na Compilação `PhSoft34` (`bw-cam/src/compiler.rs`):**
   - Ao compilar `ToolpathProgram`:
     - `let origin = program.job_origin.unwrap_or_else(|| Point2::new(0.0, 0.0));`
     - Todos os pontos de corte, gravação, rápido e `work_bbox` enviados ao comando `0xE7 0x03/0x07` e aos movimentos são subtraídos por `origin`:
       $$x_{\text{wire}} = \text{round}((x_{\text{mm}} - \text{origin}_x) \times 1000.0), \quad y_{\text{wire}} = \text{round}((y_{\text{mm}} - \text{origin}_y) \times 1000.0)$$
     - Com `TopLeftOfJob`, o canto superior esquerdo do trabalho passa a ser `(0.000, 0.000) mm` para a controladora — exatamente onde o operador posicionou a cabeça do laser e apertou `Origin`.

4. **Marcador Permanente no Canvas (`VectorCanvas.tsx`) e Seletor de 9 Pontos:**
   - Sempre que `active_bbox` existir no documento (mesmo fora do modo de simulação), desenhar no ponto `job_origin` um **marcador quadrado técnico de Origem de Corte** (`9×9 px`, preenchimento `#FFD038`, borda `#0D0E10` + contorno externo `#2DD4BF` — **100% livre de vermelho**), espelhando o ponto verde/vermelho do `LaserSoft` no canto superior esquerdo do desenho.
   - Expor controle compacto de `Origem do Corte (9 pontos / Absoluto)` no `RightDock` (aba `Laser`) e no `MachineModal` com `TopLeftOfJob` travado como padrão inicial.

---

### Pilar 5 — Diálogos Nativos do Windows Explorer para `Abrir`, `Salvar` e `Salvar Como` (`.bw`)

#### Diagnóstico
Hoje, [handleSaveBw em App.tsx#L328-L346](file:///D:/PROJETOS/22%20-%20Laser%20Soft/beeworks/apps/beeworks-desktop/src/App.tsx#L328-L346) codifica o `.bw` em `Blob` e clica em um `<a download>` invisível. No WebView2 do Windows, isso grava silenciosamente em `C:\Users\<usuario>\Downloads\Projeto.bw` sem abrir a janela do Explorer para escolher a pasta, sem memorizar o caminho salvo e sem sobrescrever no `Ctrl+S` seguinte.

#### Especificação Técnica
1. **Dependência e Permissões Tauri v2:**
   - Rust (`src-tauri/Cargo.toml`): `tauri-plugin-dialog = "2"`.
   - Frontend (`package.json`): `"@tauri-apps/plugin-dialog": "^2.2.0"`.
   - `src-tauri/src/lib.rs`: registrar `.plugin(tauri_plugin_dialog::init())`.
   - `src-tauri/capabilities/default.json`: adicionar `"dialog:default"`.
2. **Estado de Caminho por Aba (`state.rs`):**
   - Adicionar `pub file_path: Option<String>` em `DocumentTab` e `#[serde(default)] pub doc_file_path: Option<String>` + `pub doc_dirty: bool` em `WorkspaceSnapshot`.
   - Novos comandos Tauri em `commands.rs`:
     - `save_project_bw_to_path(path: String, req: SaveProjectBwReq) -> Result<WorkspaceSnapshot, String>`: serializa `.bw` v1, escreve em `<path>.tmp` e executa `std::fs::rename` atômico para `<path>`, atualiza `tab.file_path`, `tab.doc.name` (a partir do `file_stem`), `tab.dirty = false` e registra no histórico de recentes.
     - `load_project_bw_from_path(path: String) -> Result<LoadedProjectDto, String>`: lê bytes do disco, valida e restaura guia/unidades/grid/nudge/cam_config/camadas, vincula `tab.file_path = Some(path)`, `dirty = false`, gera miniatura e atualiza lista de recentes.
3. **Comportamento dos Atalhos e Menus (`App.tsx`, `MenuBar.tsx`, `StandardBar.tsx`):**
   - **`Salvar (Ctrl+S)`:** se `snap.doc_file_path` já existe → salva direto em disco via `save_project_bw_to_path` sem abrir diálogo, exibindo toast `"Projeto salvo em <pasta/arquivo.bw>"`; se `null` → dispara `Salvar Como`.
   - **`Salvar Como... (Ctrl+Shift+S)`:** abre `await save({ title: "Salvar projeto BeeWorks", defaultPath: suggestedName + ".bw", filters: [{ name: "Projeto BeeWorks (*.bw)", extensions: ["bw"] }] })` e chama `save_project_bw_to_path`. *(Mantendo fallback `<a download>` apenas quando `!isTauriRuntime()`).*
   - **`Abrir... (Ctrl+O)`:** abre `await open({ title: "Abrir arquivo ou projeto BeeWorks", multiple: false, filters: [...] })`. Se `.bw`, chama `load_project_bw_from_path`; se for vetor/imagem (`.svg`, `.dxf`, `.eps`, `.ai`, etc.), importa em nova aba ou aba atual conforme escolha.
   - **Proteção ao fechar aba modificada:** se `tab.dirty == true` ao clicar `×`, usar `confirm(...)` nativo de Tauri (`"Deseja salvar as alterações em <nome> antes de fechar?"` com opções `Salvar`, `Descartar`, `Cancelar`).

---

### Pilar 6 — Tela de Início (`Tela de Boas-Vindas`) Estilo CorelDRAW com Arquivos Recentes

#### Diagnóstico
Com base no print enviado do `CorelDRAW — Tela de boas-vindas`, o usuário deseja uma guia inicial permanente no aplicativo com acesso rápido a **Novo documento**, **grade visual de arquivos recentes (com miniatura, nome e tamanho em KB/MB)**, abertura de arquivo e modelos prontos.

#### Especificação de UI e Persistência
1. **Aba Fixa `Início` em `DocumentTabs.tsx`:**
   - Renderizar como primeira aba fixa à esquerda um botão `🏠 Início` (sem botão `×` de fechar), mantendo `activeTabId` ou estado `showWelcomeTab: boolean`.
   - Clicar em `+ Novo documento...`, abrir um arquivo recente ou abrir/criar uma aba muda automaticamente para a aba do projeto, podendo voltar para `Início` a qualquer momento clicando no ícone da casa.
2. **Layout Dark BeeWorks da `WelcomeView.tsx` (100% ZERO VERMELHO):**
   - **Coluna Esquerda (Navegação):**
     - `Começar` (ativa por padrão)
     - `Área de Trabalho` (presets rápidos de mesa: `1300×900 mm` Industrial, `900×600 mm` Oficina, `600×400 mm` Compacta, `400×400 mm` Galvo/Mini, ou dimensões personalizadas)
     - `Modelos Laser` (4 templates gerados via `bw-cad`: *Caixa com Encaixes 3mm*, *Chaveiro Circular + Furo*, *Cartela Matriz Teste Corte/Gravação*, *Placa Técnica com Cotas*)
     - `Atalhos & Novidades` (guia rápido Corel + Fusion + LaserSoft)
     - Card de estado da controladora no rodapé esquerdo (`Hardware: COM5 / Simulador Offline` — espelhando o card informativo lateral do print do Corel).
   - **Área Principal (`Começar`):**
     - Grade responsiva de cards (`168 × 140 px`, fundo `#15171B`, borda `#2A2E37`, hover `#F5B800`):
       - **Card `+ Novo documento...`** com sinal `+` grande em ouro `#F5B800` (abre diálogo rápido de Nome + Tamanho da Mesa ou cria direto com padrão).
       - **Cards de Arquivos Recentes** exibindo:
         - Miniatura vetorial SVG (`preview_svg` gerada em dark mode sobre fundo `#0D0E10`, ou thumbnail raster para arquivos importados);
         - Nome do arquivo truncado com ellipsis (`tooltip` com caminho completo);
         - Tamanho formatado (`432 KB`, `1.48 MB`) + dimensões da mesa (`1300×900 mm`).
         - Ícone discreto de fixar (`📌`) e menu de contexto (botão direito: `Abrir`, `Abrir pasta no Explorer`, `Fixar / Desafixar`, `Remover da lista`).
     - Barra inferior com 2 botões principais idênticos em disposição ao print do Corel:
       - **`[Abrir documento...]`** (Explorer nativo `Ctrl+O`)
       - **`[Novo baseado em modelo...]`** (abre diretamente a seção `Modelos Laser`)
3. **Persistência Offline em Disco (`state.rs`):**
   - Armazenar em `%APPDATA%/com.beeworks.lasercam/recent_files.json` (máx. 24 registros ordenados por `pinned DESC, last_opened_unix DESC`):
     ```rust
     pub struct RecentFileEntry {
         pub path: String,
         pub name: String,
         pub format: String,
         pub file_size_bytes: u64,
         pub modified_unix: u64,
         pub last_opened_unix: u64,
         pub bed_width_mm: f64,
         pub bed_height_mm: f64,
         pub pinned: bool,
         pub thumbnail_svg: String,
     }
     ```
   - Comandos Tauri: `list_recent_files()`, `open_recent_file(path)`, `toggle_pin_recent_file(path)`, `remove_recent_file(path)`, `reveal_in_explorer(path)`.

---

### Pilar 7 — Exportação e Importação Multiformatos em Fluxo de 2 Passos Estilo CorelDRAW

#### Diagnóstico
Conforme os 5 prints enviados pelo usuário (`Exportar` com janela do Explorer + dropdown rico de formatos → seleção de `EPS - Encapsulated PostScript (*.eps;*.dcs)` → abertura da janela dedicada `Exportar EPS` com abas `Geral` e `Avançadas`):
1. O [ExportModal.tsx](file:///D:/PROJETOS/22 - Laser Soft/beeworks/apps/beeworks-desktop/src/components/ExportModal.tsx) atual oferece apenas `SVG`, `DXF`, `PLT`, `PDF`, não abre o Explorer para escolher destino/tipo e não possui janela de configurações avançadas por formato.
2. Faltam exportadores de **`EPS`**, **`AI`**, imagens raster (**`PNG`**, **`JPG`**, **`BMP`**, **`WEBP`**) e arquivo de máquina (**`RD`**).
3. Na importação, arquivos `.eps` e `.ai` (não-PDF) dependem apenas de Ghostscript externo (`ExternalToolMissing`), falhando se o usuário não tiver Ghostscript instalado na oficina mesmo para desenhos vetoriais simples.

#### Fluxo Obrigatório de Exportação em 2 Passos

```mermaid
sequenceDiagram
    participant U as Operador
    participant E as Windows Explorer (plugin-dialog)
    participant M as Modal de Opções do Formato
    participant B as bw-import / bw-cam (Rust)

    U->>E: Ctrl+E ou Arquivo -> Exportar...
    Note over E: Lista de formatos:<br/>SVG, DXF, EPS, AI, PLT, PDF,<br/>PNG, JPG, BMP, WEBP, RD (PhSoft34)
    U->>E: Escolhe pasta, nome e extensão (ex: peca.eps)
    alt checkbox "Não mostrar caixa de diálogo" desmarcado
        E->>M: Abre "Exportar [FORMATO]" (Abas Geral / Avançadas)
        U->>M: Ajusta opções (ex: Somente selecionados, Curvas, PS Nível 2/3, DPI) e clica OK
    end
    M->>B: export_document_to_path(path, format, ExportSettingsDto)
    B-->>U: Grava arquivo no disco + Toast com caminho e tamanho
```

#### Novos Exportadores e Importadores Nativos (`bw-import`)

1. **Estruturas Comuns em `bw-import/src/export.rs`:**
   - Ampliar `ExportFormat`: `Svg`, `Dxf`, `Plt`, `Pdf`, `Eps`, `Ai`, `Png`, `Jpeg`, `Bmp`, `Webp`, `Rd`.
   - Ampliar `ExportOptions`:
     - `only_output_layers: bool`
     - `only_selected_ids: Option<Vec<u64>>` (*Apenas selecionados*)
     - `bounds_mode: ExportBoundsMode` (`Objects` — caixa delimitadora justa dos objetos | `Page` — caixa da mesa inteira)
     - `bleed_mm: f64` (sangramento configurável, padrão `0.0 mm`)
     - `text_as_curves: bool` (padrão `true` no BeeWorks pois todo texto já é vetorizado)
     - `decimal_precision: u8` (`2..6`, padrão `4`)

2. **Exportador `.EPS` Nativo (`bw-import/src/eps.rs` ou `export.rs`):**
   - Gera cabeçalho padrão `%!PS-Adobe-3.0 EPSF-3.0`, `%%Creator: BeeWorks`, `%%BoundingBox` (inteiros PostScript em pt: $1\text{ mm} = 72 / 25.4\text{ pt}$) e `%%HiResBoundingBox`.
   - Opções específicas (`EpsExportOptions` mapeadas direto dos prints do CorelDRAW):
     - **Aba `Geral`:**
       - *Gerenciamento de cores / Saída:* `Nativo (Paleta BeeWorks)` | `RGB` | `Escala de cinza`
       - *Compatibilidade PostScript:* `PostScript Nível 2` | `PostScript Nível 3`
       - *Exportar texto como:* `Curvas` (padrão) | `Texto`
       - *Visualizar imagem (Preview TIFF/WMF):* `Nenhum` (padrão limpo) | `Embutir Raster`
     - **Aba `Avançadas`:**
       - *Autor / Metadado* (`%%For`)
       - *Caixa delimitadora:* `Objetos` | `Página` + *Limite de sangramento (mm)* + *Números de ponto flutuante* (precisão flutuante para evitar degraus em arcos pequenos no LaserSoft/Corel!)
       - *Compressão de bitmap (caso haja rasters)*: qualidade JPEG configurável `1..100`
       - *Cobertura:* `Preservar configurações do documento` / `Marcas de corte`
   - Traçado vetorial puro com operadores `moveto`, `lineto` e **`curveto` cúbico** nativo direto de `SubPath`/`BezierNode` (zero poligonização serrilhada!).

3. **Exportador `.AI` Nativo (`Adobe Illustrator PDF-Compatible`):**
   - Reaproveita o pipeline `lopdf` / PDF v1.5 com streams Bézier cúbicos (`m`, `l`, `c`, `h`, `S`), grupos por camada (`C00`, `C01`...) e extensão `.ai`, garantindo abertura nativa sem perda no Illustrator, CorelDRAW e LaserSoft.

4. **Exportadores Raster (`PNG`, `JPG`, `BMP`, `WEBP` via `tiny-skia` / rasterizador em `bw-import`):**
   - Renderiza as entidades selecionadas/visíveis para buffer RGBA com anti-aliasing opcional, resolução configurável (`96`, `150`, `300`, `600 DPI`), fundo transparente (no `PNG`/`WEBP`) ou fundo sólido configurável (`#FFFFFF` / `#0D0E10`), qualidade JPEG (`60..100`) e recorte por `Objetos` vs `Página`.

5. **Exportador `.RD` (`PhSoft34` Compilado):**
   - Compila o documento com as configurações CAM atuais (já relativizado à `job_origin`) e grava o arquivo pronto para cópia via pendrive direto para a controladora.

6. **Importação `.EPS` / `.AI` Sem Dependência Obrigatória de Ghostscript:**
   - Adicionar `bw-import/src/eps.rs`: parser PostScript/EPS vetorial puro para arquivos EPS de desenho CAD/ilustração (`%%BoundingBox`, `m`/`moveto`, `l`/`lineto`, `c`/`curveto`, `v`, `y`, `h`/`closepath`, `S`/`s`/`f`/`B`, matrizes `cm`, `translate`, `scale`, `rotate`, `setrgbcolor`, `setcmykcolor`, `setgray`).
   - Se o arquivo `.eps` contiver operadores complexos não-vetoriais (ex.: `image`, fontes Type1 complexas, loops PostScript avançados), o `import_file` recorre automaticamente ao Ghostscript (`external.rs`), e só retorna `ExternalToolMissing` caso esse EPS complexo realmente exija Ghostscript ausente.
   - No `open(...)` de importação em `App.tsx`, usar filtros estruturados no Windows Explorer:
     - `Todos os arquivos suportados (*.bw;*.svg;*.dxf;*.eps;*.ai;*.pdf;*.plt;*.png;*.jpg;*.jpeg;*.bmp;*.tif;*.tiff;*.webp;*.cdr)`
     - Filtros individuais por categoria.

---

### Pilar 8 — Flyout Menus na Barra de Ferramentas & Ferramentas Avançadas CorelDRAW

#### Diagnóstico
Nos 4 prints dos menus *flyout* do CorelDRAW enviados pelo usuário, as ferramentas são agrupadas de forma limpa para não poluir a barra vertical esquerda, revelando sub-ferramentas ao clicar no triângulo do canto inferior direito ou segurar o botão:
- Grupo Retângulo: `Retângulo (F6)` · `Retângulo de 3 pontos`
- Grupo Elipse: `Elipse (F7)` · `Elipse de 3 pontos`
- Grupo Polígono / Formas: `Polígono (Y)` · `Estrela` · `Espiral (A)` · `Formas comuns` · `Ferramenta de impacto` · `Papel gráfico (G)`
- Grupo Texto: `Texto (F8)` · `Tabela`

*(Nota de conflito de atalho evitado: no CorelDRAW, `D` abre Papel gráfico; no BeeWorks, **`D` já está reservado para `Cota Inteligente (Fusion)`**, portanto `Papel gráfico` recebe o atalho **`G`**, mantendo `D` intacto).*

#### Especificação da UI (`Toolbar.tsx`)
- Criar componente interno `ToolFlyoutGroup` na `Toolbar.tsx`:
  - Botão de `32×32 px` com pequeno triângulo dourado/cinza no canto inferior direito (`5×5 px`).
  - Clique simples ativa a última ferramenta usada do grupo; **clique direto no triângulo**, **botão direito** ou **pressão longa (`260 ms`)** abre o menu *flyout* lateral (fundo `#15171B`, borda `#2A2E37`, ativo `#2E260C` + `#F5B800`, rótulo + atalho à direita).

#### Especificação Geométrica & Interativa das Novas Ferramentas (`bw-cad` + `VectorCanvas.tsx` + `PropertyBar.tsx`)

| Ferramenta | Atalho | Interação em Tela (`VectorCanvas`) | Construção Geométrica (`bw-cad`) | Controles na `PropertyBar` |
| :--- | :--- | :--- | :--- | :--- |
| **Retângulo de 3 pontos** | *(flyout `F6`)* | **Passo 1:** arraste define segmento base inclinado $P_1 \to P_2$ (ângulo $\theta$). **Passo 2:** mover o mouse define altura perpendicular $h$ e clique fixa $P_3$. | `Path2D::rect_3_points(p1, p2, height)` gera polilinha fechada de 4 vértices rotacionada em $\theta$ preservando cantos exatos e permitindo fillet posterior. | Comprimento base, Altura, Ângulo ($\theta$), Raios de canto. |
| **Elipse de 3 pontos** | *(flyout `F7`)* | **Passo 1:** arraste define diâmetro principal $P_1 \to P_2$. **Passo 2:** mover define semi-eixo perpendicular $b$ até clique final. | `Path2D::ellipse_3_points(p1, p2, half_minor)` gera **4 arcos Bézier cúbicos** exatos ($k \approx 0.5522847498$) transformados pelo ângulo $\theta$ — zero serrilhado no laser. | Raio/Diâmetro 1 e 2, Ângulo ($\theta$), Modo Elipse/Setor/Arco. |
| **Espiral** | `A` | Clique+arraste define caixa/raio máximo a partir do centro (ou canto, com `Shift` centrado e `Ctrl` 1:1). | `Path2D::spiral(cx, cy, max_r, revolutions, is_logarithmic, expansion)` aproxima cada quarto de volta por Bézier cúbico contínuo ($C^1$). | Revoluções (`1..50`), Tipo (`Simétrica` / `Logarítmica`), Expansão (`1..100`), Direção (CW/CCW). |
| **Formas Comuns** | *(flyout `Y`)* | Clique+arraste cria a forma escolhida dentro da bounding box (`Ctrl` = 1:1). | `Path2D::common_shape(kind, x, y, w, h, param)` com catálogo pronto para corte laser: `SlotOblongo`, `Seta`, `Coracao`, `HexagonoColmeia`, `EstrelaSelo`, `BandeiraRibbon`, `BalaoDialogo`, `EngrenagemSimples`, `CruzTecnica`. | Seletor visual de forma + parâmetro de ajuste (ex.: largura da ponta/dente). |
| **Papel Gráfico (Grade)** | `G` | Clique+arraste define área total da grade `cols × rows`. | `build_graph_paper_paths(x, y, w, h, cols, rows, dedup_shared_edges)` — **regra crítica para laser:** por padrão, gera linhas horizontais contínuas + linhas verticais contínuas (sem sobrepor arestas internas), evitando que o feixe passe duas vezes e queime o material! | Colunas (`1..50`), Linhas (`1..50`), toggle `Deduplicar linhas internas (Corte Laser)`. |
| **Ferramenta de Impacto** | *(flyout `Y`)* | Clique+arraste define raio/extensão do efeito de impacto gráfico. | `build_impact_paths(cx, cy, radius, style, count, inner_ratio)` gera padrão **Radial** (raios angulares com largura variável) ou **Paralelo** (linhas de impacto). | Estilo (`Radial` / `Paralelo`), Raios (`4..120`), Raio interno %, Semente/Variação. |
| **Tabela** | *(flyout `F8`)* | Arraste define largura × altura totais da tabela e cria grupo vetorial de grade + textos de célula editáveis. | `build_table_group(x, y, w, h, rows, cols)` gera bordas externas + divisórias internas **sem linhas duplicadas** + entidades de texto centradas por célula. | Linhas (`1..30`), Colunas (`1..20`), editar texto da célula selecionada. |
| **Texto (`F8`) Refinado** | `F8` | Clique posiciona cursor de texto; digitação atualiza curvas vetoriais em tempo real. | `bw-cad`: adicionar `list_system_fonts()` varrendo `%WINDIR%\Fonts` via `ttf-parser` (já dependência do workspace) com cache em memória; manter fallback `BeeWorks Vetorial`. Contornos com buracos (letras `O`, `A`, `B`, `8`) mantêm orientação consistente para que o `In-to-Out` corte o miolo antes do contorno externo! | Seletor de Fonte do Sistema Windows (com busca), Altura (mm), Espaçamento (%), Alinhamento (`Esq/Cen/Dir`), Converter em Curvas (`Ctrl+Q`). |

---

## 4. Plano de Implementação Fatiado (Fases 7A a 7D)

Para manter todas as entregas verificáveis, fáceis de testar offline e seguras para regressão, a execução seguirá 4 fases sequenciais, encerrando cada fase com o portão completo `verify.ps1`:

| Fase | Escopo | Principais Arquivos Impactados | Critério de Pronto (Verificação) |
| :--- | :--- | :--- | :--- |
| **7A — Produção Laser & UI Limpa** | Remoção scrollbar da `PropertyBar` + overflow `»`; Poda de camadas fantasmas (`layer_presets` + `prune_empty_layers`); `JobOriginMode::TopLeftOfJob` no `bw-cam` + relativização `PhSoft34` + marcador de origem no canvas (ZERO vermelho); Painel `Controle da Máquina` LaserSoft com `Download` real (`COM5`/UDP) + `Run Box` / `Clip Box` / `Pause` / `Stop` / `Jog` | `bw-cad/src/document.rs`, `bw-cam/src/{optimize,compiler,lib}.rs`, `src-tauri/src/{state,commands}.rs`, `src/styles/app.css`, `src/components/{PropertyBar,RightDock,VectorCanvas}.tsx` | Testes unitários: `prune_empty_layers`, `job_origin_top_left_relativizes_phsoft34`, `machine_download_chunks_1024`; `check:zero-red` = 0; `verify.ps1` verde. |
| **7B — Diálogos Nativos & Tela de Início** | `tauri-plugin-dialog` (`Abrir`, `Salvar`, `Salvar Como` nativos, alerta de aba suja); aba fixa `Início` (`WelcomeView.tsx`) com recentes + miniaturas SVG em `%APPDATA%` + presets de mesa + modelos laser | `src-tauri/{Cargo.toml,capabilities/default.json,src/{lib,state,commands}.rs}}`, `package.json`, `src/components/{DocumentTabs,WelcomeView}.tsx`, `src/App.tsx` | Teste unitário de roundtrip `save_project_bw_to_path` / `load_project_bw_from_path` em tempdir e gestão `recent_files.json`; `verify.ps1` verde. |
| **7C — Fluxo Export/Import 2 Passos** | Exportadores nativos `EPS`, `AI`, `PNG/JPG/BMP/WEBP`, `RD`; parser EPS vetorial puro (`bw-import/src/eps.rs`); fluxo Explorer nativo + modal dinâmico `ExportFormatOptionsModal` (`Geral` / `Avançadas`) | `bw-import/src/{lib,export,eps}.rs`, `src-tauri/src/{state,commands}.rs`, `src/components/ExportFormatOptionsModal.tsx`, `src/App.tsx` | Testes unitários offline de roundtrip `EPS` (curveto Bézier + HiResBoundingBox), `AI`, `PNG` e `RD` relativo à origem; `verify.ps1` verde. |
| **7D — Flyouts & Ferramentas CorelDRAW** | `ToolFlyout` na `Toolbar`; `Retângulo 3 pontos`, `Elipse 3 pontos`, `Espiral`, `Formas Comuns`, `Papel Gráfico` (sem linhas duplicadas), `Impacto`, `Tabela` e fontes `.ttf/.otf` do Windows no `Texto (F8)` | `bw-cad/src/{shapes,text,lib}.rs`, `src-tauri/src/{state,commands}.rs`, `src/components/{Toolbar,VectorCanvas,PropertyBar}.tsx` | Testes geométricos em `bw-cad` (3-point rect/ellipse, espiral Bézier suave, zero duplicatas no papel gráfico/tabela, `list_system_fonts`); build final `npm run tauri build` + `verify.ps1` verde. |

---

## 5. Checklist de Homologação Final (Offline + Bancada)

1. **Testes Automatizados Offline (`verify.ps1`):**
   - `npm run check:zero-red` (`0` tokens vermelhos em `src/`).
   - `cargo test --workspace` sem `#[ignore]` cobrindo todas as novas regras das Fases 7A–7D e mantendo 100% dos testes de ouro da `COM5` (`968869`, `PhSoft34`, `1024 B`).
   - `cargo clippy --workspace --all-targets -- -D warnings` com `0` warnings.
2. **Checklist Manual Pós-Instalação (Windows `.exe`/`.msi`):**
   - Abrir em `1366×768` e `1920×1080` e confirmar ausência total de barra de rolagem estilo navegador abaixo da barra de propriedades.
   - Criar desenho apenas na camada ouro (`C00`) e confirmar que nenhuma camada azul fantasma aparece em `Camadas`.
   - Confirmar marcador dourado/ciano de `ORIGEM` no canto superior esquerdo do desenho, gerar `.rd` / rodar `Simular CAM` e conferir ausência de salto desde `(0,0)` da mesa.
   - Testar `Ctrl+S` (primeira vez abre Explorer; segunda sobrescreve direto), `Ctrl+Shift+S`, aba `Início` com card recente atualizado, `Ctrl+E` abrindo Explorer -> escolhendo `.eps` -> abrindo configurações `Geral`/`Avançadas` -> gravando arquivo válido.
   - Em bancada com `COM5` conectado e autorização do operador: testar `Buscar USB` → `Run Box` → `Download` → `Iniciar` / `Parar`.
