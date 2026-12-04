# Ferramentas de Seleção e Visão — Superfície e Mecânica

## Pick Tool (ferramenta de seleção)

### Superfície (o que o usuário vê e faz)

- Clique em objeto: seleciona
- Arrastar objeto: move
- Arrastar alça: redimensiona
- Arrastar em área vazia: seleção retangular (janela ou contato)
- Clique-duplo em texto: entra em edição de texto
- Shift+clique: adiciona à seleção
- Ctrl+arrastar alça: redimensiona a partir do centro
- Tecla Del: remove selecionados

### Mecânica (como executa, provado por símbolos)

```
Evento de mouse
    │
    ▼
IDrawStateMachine (máquina de estados da ferramenta)
    │
    ├─ mouseDown ──► testar hit contra objetos (WNodeHandle)
    │                └─ acertou? → seleciona / modo arrasto
    │                └─ área vazia? → inicia seleção retangular
    │
    ├─ mouseMove ──► modo arrasto:
    │                ├─ DeepFreezeHierarchy (congela árvore)
    │                ├─ ajusta transformação (GetTransformationMatrix)
    │                └─ DisplayNode em modo rascunho
    │
    ├─ mouseUp ────► DeepFreezeHierarchy::Thaw (descongela)
    │                ├─ SaveRestoreSelection (prepara undo)
    │                ├─ ajuste final da transformação
    │                └─ GetTransactionMgr → undo step
    │
    └─ duplo-click ──► testar tipo:
                      ├─ texto → delega a TextToolCore
                      └─ outro → modo edição de nó
```

**Sequência de chamadas reais (por ordem de símbolos):**

```
1. SaveRestoreSelection           → snapshot da seleção atual (para undo)
2. IsModifierActive / IsPenTabletInUse → consulta estado
3. GetMousePt                     → coordenada do evento
4. EnableNodesInRect/InPolygon   → quais objetos a área selecionou
5. AddToSelection / GetFirstSelected → ativos e navegação
6. GetTransformationMatrix       → matriz de transformação
7. DeepFreezeHierarchy → Thaw    → congela/descongela
8. SetActiveConstraint           → snap ativo durante arrasto
9. ShowContextMenu               → menu se botão direito
10. HandlePluginDuplicate        → se Ctrl+C → Ctrl+V
```

### Regras de estado (ISP)

| Condição | O que muda |
|---|---|
| Mouse sobre objeto | cursor muda (GetIdleCursor) |
| Modificador ativo | Shift = toggle, Ctrl = centro |
| Mesa digitalizadora ativa | IsPenTabletInUse = true → pressão consultável |
| Seleção vazia | alguns comandos desabilitados (EnableNodeEditCommand) |
| Objeto étipo texto | clique-duplo redireciona |

### Estruturas envolvidas

```
WNodeHandle (alça lógica do objeto)
    ├─ WPage / WLayer / WNormalObject / WGroupNode / WStructuralNode
    └─ métodos: GetNode, DisplayNode, GetTransformationMatrix, GetLimitsForNode

IConstraint (interface de snap)
    ├─ AutoAnchor / EdgeAnchor / NodeAnchorBase / ObjectAnchor / UserAnchor / BBoxAnchor
    └─ AnchorManager gerencia o conjunto ativo

IDrawStateMachine
    └─ SaveExitAndReturnState (salva estado ao trocar de ferramenta)

WDeviceNToOverprintDisplay, CDrawRipDisplay, CFilterDisplay, CLensDisplay
    └─ displays especializados: cada um sabe se desenhar ou não
```

### Caminho de render durante arrasto

```
1. DeepFreezeHierarchy     → "congela" a árvore (sem recálculo de layout)
2. DisplayLocationCallback → onde o objeto estará (rascunho)
3. moldura/cursor atualizado a cada mouseMove sem recalcular modelo
4. Thaw                   → descongela e recalcula só o que mudou
```

### Por que é rápida

- **Não redesenha os objetos.** Desenha só as alças e moldura.
- **Não recalcula modelo.** A transformação é aplicada na hora da render, não no modelo.
- **I/O de tiles nunca bloqueia** porque a ferramenta só mexe em nós, não em raster.

---

## Zoom / Pan Tool

### Superfície

- Scroll: zoom in/out no cursor
- Clique: zoom in (centro)
- Shift+clique: zoom out
- Arrastar área: zoom na região selecionada
- Arrastar (botão do meio/pan): desloca viewport
- Gerenciador de vistas: salva, renomeia, deleta vistas

### Mecânica

```
Evento
    │
    ▼
zoomManager.getScale() → elasticScale (nunca altera documento)
    │
    ├─ zoom: ajusta transformação lógica → tela
    ├─ pan:  desloca viewport
    └─ vista salva: guarda (posição, escala) → não guarda conteúdo
```

**Nunca, em momento algum, o zoom altera a geometria do documento.** A matriz de
transformação é reaplicada a cada render.

### Gerenciador de vistas

```
GetEnableViewMgrList          → lista de vistas salvas
GetEnableAddCurrentView       → adiciona vista atual
GetEnableDeleteCurrentView    → exclui
GetEnableRenameViewItemMenu   → renomear
GetEditListInitialFocus       → foco do campo ao abrir
GetEnablePopUpMenu            → menu de contexto
```

Cada vista guarda: `{ posiçãoX, posiçãoY, escala, nome }` — aproximadamente 20 bytes.

### Sincronia com tile

Ao mudar zoom, o ScenePainter marca como sujos **os tiles que ficaram visíveis**.
Tiles fora da viewport não são tocados — é por isso que zoom out não trava mesmo em
documento enorme.