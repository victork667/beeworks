# Navegação e Infraestrutura — Superfície e Mecânica

## Zoom / Pan Tool — detalhamento completo

Duas DLLs distintas: `ZoomPanTool` (UI + gerenciador de vistas, 80 símbolos)
e `ZoomPanToolCore` (mecânica de zoom e pan, 18 símbolos).

### Superfície

**Modo Zoom:**
- Clique esquerdo: zoom in (centro da tela ou no ponto clicado)
- Clique direito / Shift+clique: zoom out
- Arrastar retângulo: zoom na área selecionada
- Scroll: zoom in/out progressivo no cursor
- Teclas: +/− para zoom, Ctrl+1 para 100%, Ctrl+0 para ajustar à janela

**Modo Pan:**
- Botão do meio / Ctrl+botão esquerdo: arrasta o viewport
- Tecla Espaço (toggle): entra/sai do modo pan momentâneo

**Gerenciador de vistas:**
- Painel lateral com lista de vistas salvas
- Adicionar vista atual: salva posição + escala + nome
- Renomear, deletar, selecionar da lista

### Mecânica — Zoom

```
18 símbolos no ZoomPanToolCore revelam a máquina de estados do zoom:

OCIOSO
    │
    ├─ OnMouseMove:
    │   └─ ZOOZoomOnMouseMove → atualiza cursor (lupa com + ou -)
    │
    ├─ OnLButtonDown:
    │   ├─ ZOOZoomOnLButtonDown
    │   ├─ salva posição inicial
    │   └─ estado = DEFININDO_ZOOM_RECT
    │       └─ se não arrastar (mouseUp rápido):
    │           └─ zoom in no ponto (centro * escala)
    │
    ├─ OnMouseMove (em DEFININDO_ZOOM_RECT):
    │   ├─ desenha retângulo de seleção (moldura)
    │   └─ calcula área
    │
    ├─ OnLButtonUp:
    │   ├─ ZOOZoomOnReturnState → calcula nova escala
    │   ├─ escala = (largura_viewport / largura_retângulo) * escala_atual
    │   ├─ zoomManager.setScale(escala)
    │   └─ recalcula matriz de transformação
    │
    ├─ OnRButtonDown:
    │   ├─ ZOOZoomContextMenu → menu: zoom in, zoom out, 100%, ajustar
    │   └─ ZOOZoomOnRButtonDown → zoom out
    │
    ├─ OnKeyChange:
    │   ├─ ZOOZoomOnKeyChange → +/−, Ctrl+1, Ctrl+0
    │   └─ zoomManager step
    │
    ├─ OnTimer:
    │   └─ (pan continua se scroll ativo)
    │
    └─ OnEnter / OnExit:
        ├─ ZOOZoomOnInitState → configura cursor, guarda estado anterior
        ├─ ZOOZoomOnExitState → restaura cursor
        └─ ZOOSetInitStateCursor → define cursor (lupa)
```

### Mecânica — Pan

```
8 símbolos de pan:

OCIOSO
    ├─ OnMouseMove:
    │   └─ ZOOPanOnMouseMove → se botão do meio pressionado → PAN
    │
    ├─ ZOOAutoPan → pan automático (borda da tela, ou ao aproximar borda)
    │
    ├─ ZOOBeginPan:
    │   ├─ salva posição inicial do mouse
    │   ├─ grava viewport atual
    │   └─ estado = PANNING
    │
    ├─ ZOOPanOnMouseMove (em PANNING):
    │   ├─ calcula delta = mouse_atual - mouse_inicial
    │   ├─ viewport.pos = viewport_inicial.pos - delta
    │   └─ marca todos os tiles visíveis como "sujos para render"
    │
    ├─ ZOOPanOnTimer:
    │   └─ continua pan enquanto botão pressionado (dribla lag de evento)
    │
    ├─ ZOOPanEnd:
    │   ├─ finaliza posição
    │   └─ ZOOPanOnExitState → restaura cursor
    │
    ├─ ZOOWillItPan → consulta se o pan é possível (não no limite do doc)
    │
    └─ OnEnter:
        └─ ZOOPanOnInitState → configura cursor (mão)
```

### Cálculo de zoom

```
CalculateZoomPercentage() → retorna a porcentagem de zoom atual

    escala = viewport_width / document_width * 100%

    └─ armazenada no ZoomManager, consultável por
       qualquer ferramenta via GetZoomManager()
```

**Nunca altera a geometria do documento.** Só a matriz de transformação.

### Gerenciador de vistas (ZoomPanTool, 80 símbolos)

```
Gerenciador de vistas é parte da ferramenta, não serviço separado:

AddBookMark / AddNewBookMark / AddCurrentViewToBookmark
    ├─ salva: { nome, escala, posição X, posição Y } no bookmark
    ├─ GetViewMgrListSelected → vista atualmente selecionada
    ├─ GetViewNameEdit → nome em edição (renomear)
    └─ GetViewMgrColumnsHeader → cabeçalho da lista

GetEnableViewMgrList → lista habilitada?
GetEnableAddCurrentView → botão "+" ativo?
GetEnableDeleteCurrentView → botão "−" ativo?
GetEnableRenameViewItemMenu → renomear no menu?
ViewItemMenu → renomear no menu?

GetView → vista atual
GetSwitchViewsOnly → modo "só trocar vista" (sem editar)
GetViewListEditing → lista em modo de edição

OnAddCurrentView / OnDeleteCurrentView → handlers de botão
OnAddCurrentViewToBookmark → bookmark

GetViewMgrItems / GetViewMgrNameEditor → itens da lista / editor de nome

HasAttributesCountByVal → contagem de atributos na vista?
```

Cada vista guarda aproximadamente 20 bytes: dois doubles (X, Y) + um float (escala) + string (nome).

### Cache de zoom — como a renderização se beneficia

```
1. Zoom muda
2. zoomManager.notifyScaleChanged()
3. ScenePainter (WindowPainter) recebe notificação
4. Panorama = recalcula quais tiles estão visíveis na nova escala
5. Tiles fora da viewport: não são tocados
6. Tiles dentro: marcados como sujos se o zoom revelou detalhe novo
7. ITextureManager → carrega tiles do disco se necessário
```

---

## Mecanismo de extensão — detalhamento da fábrica

### O contrato completo (BaseToolCore, 2067 símbolos)

BaseToolCore é a infraestrutura compartilhada entre **todas** as ferramentas.
Seus métodos de leitura/escrita de propriedade mostram o que cada ferramenta
herda:

```
_ReadFillAndOutline()    → ler preenchimento e contorno de um objeto
_WriteFillAndOutline()   → escrever preenchimento e contorno
_ReadFont()             → ler fonte
_ReadFontInfo()         → ler informação detalhada da fonte
_ReadKernInfo()         → ler kerning
_ReadBullet()           → ler marcador de lista
_ReadColumns()          → ler colunas
_ReadDropCap()          → capitular
_ReadHyphenate()        → hifenização
_ReadIndents()          → indentação
_ReadTabs()             → tabulação
_ReadUnderlines()       → sublinhado
_ReadSpacing()          → espaçamento
_ReadAlignment()        → alinhamento
_ReadMisc()             → miscelânea
_ReadRenderAttr()       → atributos de renderização
_ReadLangID()           → idioma
```

**Leitura:** estas funções pertencem à BaseToolCore porque **toda** ferramenta pode
precisar ler propriedades de texto de um objeto selecionado (para mostrar no
painel de status, para validação, etc) — mesmo que não seja a ferramenta de texto.

### Configuração de atalhos

```
SetupShortcutKeyTable(Guid da ferramenta)
    ├─ Registra teclas específicas da ferramenta atual
    │   ├─ "V" → PickTool
    │   ├─ "F6" → EllipseTool
    │   ├─ "F8" → RectangleTool
    │   └─ etc
    └─ Usa guids: permite múltiplas ferramentas coexistirem sem conflito

SetupDefaultShortcutKeyTable()
    ├─ Tabela padrão do sistema (fallback)
    └─ Quando a ferramenta não tem atalhos próprios, usa esta

GetModifierKeyManager() → retorna o gerenciador de modificadores
IsModifierActive(Guid) → consulta se um modificador específico está ativo no momento
```

### Menu de contexto

```
ShowContextMenu(docComponent, viewComponent, point, guid, show)
    ├─ docComponent → componente do documento (contexto)
    ├─ viewComponent → componente da vista (viewport)
    ├─ point → posição do clique
    ├─ guid → GUID do que deve mostrar
    └─ show → true/false (mostrar ou esconder?)
```

Cada ferramenta pode definir seu próprio menu de contexto. O guid identifica
qual ferramenta deve responder.

### Snap — o que cada símbolo do PluginBaseToolCore revela

```
SetActiveConstraint(IConstraint*)
    ├─ Injeta a restrição ativa
    ├─ A ferramenta passa a consultar esta constraint para snap
    └─ ResetConstraints() → limpa a restrição ativa (volta ao padrão)

IConstraint interface:
    Constrain(position) → devolve posição ajustada com snap
    ├─ AnchorManager → orquestra constraints
    │   ├─ FindClosestAnchor(ponto) → devolve o ponto âncora mais próximo
    │   └─ gerencia: AutoAnchor, EdgeAnchor, NodeAnchor, ObjectAnchor, UserAnchor, BBoxAnchor
    └─ Cada tipo de âncora é uma implementação de IConstraint
```

### Estado de profundidade congelada

```
DeepFreezeHierarchy:
    └─ antes de arrastar: congela a árvore

SaveExitAndReturnState:
    └─ antes de trocar de ferramenta: salva o estado atual
    └─ ao voltar: restaura o estado salvo

Thaw:
    └─ depois de arrastar: descongela a árvore, recalcula
```

Todas as ferramentas têm acesso a estes mecanismos via BaseToolCore, sem precisar
implementar nada.

### Tabela de serviços da BaseToolCore

| Serviço | Quantos usam | O que fornece |
|---|---|---|
| GetApp() | todas | raiz da aplicação |
| GetActiveDoc() | todas | documento atual |
| GetActiveView() | todas | viewport atual |
| GetTransactionMgr() | todas | undo/redo |
| GetTreeManager() | todas | árvore de objetos |
| GetZoomManager() | todas | escala/zoom |
| GetMousePt() | todas | posição do mouse |
| GetModifierKeyManager() | todas | estado dos modificadores |
| GetAppPrefs() | muitas | preferências do usuário |
| GetComponentManager() | infra | descobrir outros plugins |
| GetCoreComponentManager() | infra | plugins de núcleo |
| GetStateMachine() | necessita | máquina de estados da ferramenta |
| GetStatusManager() | default | barra de status |
| IsPenTabletInUse() | pintura | caneta ativa |
| DeepFreezeHierarchy/Thaw | arrasto | performance |
---
