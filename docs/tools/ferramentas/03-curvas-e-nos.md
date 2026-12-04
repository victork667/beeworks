# Ferramentas de Curvas e Nós — Superfície e Mecânica

## Node Edit Tool — a mais reveladora

174 símbolos de comportamento provam que o Node Edit **não é uma ferramenta simples
de "mover ponto"**. É uma máquina de estados com sub-estados, rastreamento de cursor,
espelhamento, alinhamento, snap entre nós e timer de clique duplo.

### Superfície

- Clique em nó: seleciona
- Arrastar nó: move
- Clique em segmento: seleciona o segmento
- Clique-duplo em segmento: adiciona nó no ponto clicado
- Clique em nó + Del: remove nó
- Arrastar alça de controle: muda a tangente
- Arrastar na tela vazia: seleção retangular de nós
- Shift+clique: toggle de seleção de nó
- Teclas de seta: nudge do nó selecionado
- Painel: converter nó para suave/assimétrico/cúspide, converter segmento reto/curvo

### Mecânica — estados da ferramenta

```
OCIOSO
  │
  ├─ mouseMove      → atualiza hot tracking (GetHotTrackedNodeHalfSizeDP)
  │                    se sobre nó: GetIdleCursor
  │
  ├─ mouseDown em nó → MUDEI_DE_SELECAO
  │
  ├─ mouseDown em segmento → clicou no segmento, não no nó
  │      └─ IsSegmentSelectedOnCurve → true
  │
  ├─ mouseDown em área vazia → INICIANDO_SELECAO_RETANGULAR
  │                            └─ MarqueeSelection() / IrrMarqueeSelection()
  │
  ├─ duplo-clique em segmento → ADICIONA_NO
  │      └─ AddNewSpnode()
  │
  └─ mouseDown em alça → AJUSTANDO_ALCA

ARRATANDO_NO
  │
  ├─ BeginMoving()
  │
  ├─ mouseMove (repetido):
  │   ├─ Move(delta_x, delta_y)
  │   ├─ CreateTransientCurve() — cria uma curva temporária (rascunho)
  │   ├─ GetTransientMovingCurvePenStyle() — estilo visual próprio
  │   ├─ UpdateFeedback() — feedback visual em tempo real
  │   ├─ TrackMouseLocation() — monitora posição
  │   ├─ UpdateHitNodeIndex() — qual nó está sob o cursor
  │   ├─ ConstrainMouse() — restrição (Shift = 15°)
  │   ├─ SnapToJoin() — snap se perto de outro nó
  │   ├─ SetSnapToJoinWhileMoving() — contínuo
  │   └─ IsOverEnabledNode() — true = pode snap
  │
  ├─ KeyDown:
  │   ├─ Ctrl = restrição ativada
  │   └─ setas = OnNudgeKeyDown → MoveBy() (um pixel por key)
  │
  └─ mouseUp:
      ├─ EndMoving()
      ├─ EndMovingAndDrawing()
      ├─ PrepareToTransaction() — prepara undo
      ├─ MoveNode(final_x, final_y) — aplica ao nó real
      ├─ ClearTransientCurves() — limpa curvas temporárias
      └─ UpdateAllSPNODETransientCurve() — sincroniza
```

### Sub-máquinas

**Seleção retangular (marquee):**

```
MarqueeSelection() / IrrMarqueeSelection()
    ├─ AreEnabledNodesInRect → verifica
    ├─ SelectAllNodes() ou toggle individual
    └─ OnNodeSelectionChanged()

IrrMarquee:
    ├─ modo irregular (polígono), não necessariamente retângulo
    └─ SelectSPNODETransientCurveSegment()
```

**Espelhamento (simetria durante edição):**

```
PrepareForMirror() → antes de mover
    ├─ CreateMirrorNodeListFromSelection()
    ├─ ToggleMirrorHor() / ToggleMirrorVer()
    ├─ MatchNodeForMirroring() — emparelha nós espelho
    └─ DeleteMirrorNodeList() — ao finalizar
```

**Conversão de tipo de nó:**

```
OnNodeEditCommand() → despacha:
    ├─ CRVEnableNodeEditCommand() → valida se o comando pode ser executado
    ├─ ChangeEnabledNodeContType(nó, novo_tipo)
    │   ├─ suave: alças simétricas
    │   ├─ assimétrico: alças independentes
    │   └─ cúspide: ângulo quebrado
    └─ ChangeEnabledNodeSegmentType(segmento, reto/curvo)
```

**Nudge (setas):**

```
OnNudgeKeyDown()
    ├─ GetNode() → nó atual
    ├─ EnableMove() → valida
    ├─ MoveBy(dx, dy) → desloca
    └─ GetTransactionMgr → undo
```

### Rastreamento de estado

174 símbolos, e 40 são consultas de estado:

| Consulta | O que verifica |
|---|---|
| `IsValid` | se a ferramenta está em estado operacional |
| `IsMoving` | se está arrastando nó |
| `IsMoveOccured` | se houve movimento (diferencia clique de arrasto) |
| `IsMoveEnabled` | se o nó permite ser movido |
| `IsBusy` | se há operação pendente |
| `IsOperationPending` | se fila de comandos não está vazia |
| `IsTrackingOccured` | se o mouse foi rastreado |
| `IsOverEnabledNode` | se cursor está sobre nó habilitado |
| `IsSegmentSelectedOnCurve` | se segmento está selecionado |
| `IsHandleHit` | se clicou na alça de controle |
| `IsMultiSelMode` | se há múltiplos nós selecionados |
| `IsAlignmentOnlyOperation` | se é só alinhamento (não move) |
| `IsDistributionOnlyOperation` | se é só distribuição |
| `WasCancelled` | se operação foi cancelada |
| `WasMoved` | se houve movimento na operação |
| `IsTheSameKindOfObject` | se objetos selecionados são do mesmo tipo |

### Estrutura de curva temporária

A ferramenta cria uma **curva fantasma** durante o arrasto:

```
CreateTransientCurve() → copia geometria selecionada
UpdateSPNODETransientCurve() → atualiza posição a cada mouseMove
SelectSPNODETransientCurveSegment() → qual segmento da cópia está ativo

Quando solta:
    ClearTransientCurves() → descarta cópia
    UpdateAllSPNODETransientCurve() → atualiza a real
```

Isso é o que permite arrasto com **feedback visual sem modificar o modelo a cada
mouseMove**.

### Navegação nó ↔ segmento

```
GetNodeIndexFromSegmentIndex(segmento) → retorna o nó à esquerda do segmento
GetSegmentIndexFromNodeIndex(nó)       → retorna o segmento à direita do nó

NumSelectedNodes() → quantos
GetTheNearerPt()   → ponto mais próximo (escolhe alvo)
GetNextToDig()     → próximo a escavar (iteração em curva)
ChooseAnArcNode()  → qual nó do arco (quando segmento é curvo)
```

### Sincronia com o modelo

```
PrepareCurveToInit()        → antes de entrar na ferramenta
PrepareCurveToExit()        → antes de sair
InitializeNODEEDITToolCoreCallbacks() → registra callbacks
ShutdownNODEEDITToolCoreCallbacks()   → desregistra
LogCurveEdit()              → logging de depuração
OnUndoRedo()                → após undo, re-sincroniza
```

### Operações em lote (alinhamento, distribuição, suavização)

```
AlignNodes() / AlignNodesToPixel() / AlignNodesToPosition()
CalculateAllignmentPositionWithingBBox() → posição alinhada dentro da caixa

DistributeNodes()
    ├─ distribui nós selecionados uniformemente
    └─ IsDistributionOnlyOperation() → não move, só espaça

AutoReduceNodes()
    ├─ remove nós desnecessários (colineares, próximos)
    └─ Smooth() — suaviza excesso de nós

ReverseSubpaths() → inverte direção dos segmentos (afeta blend e contorno)
```

### Timer de clique duplo

```
StartSecondClickTimer() → inicia contagem
OnSecondClickTimer()    → estoura (não foi duplo)
ClearSecondClickTimer() → cancela (foi duplo)
```

Implementação típica:

```
nó ← mouseDown → timer 500ms
    ├─ se 2º clique dentro do timer → duplo-clique (ação diferenciada)
    └─ se timer expirar → ação de clique único
```

---

## Bezier / FreeHand / Pen Tool

### Superfície

| Ação | Bezier | FreeHand | Pen |
|---|---|---|---|
| Clique | adiciona ponto com alças iguais | — | adiciona ponto com preview da reta |
| Clique-arrasto | adiciona ponto + define alças | traço contínuo | adiciona ponto, define alças **antes** de soltar |
| Arrastar | — | desenho livre | — |
| Enter / clique no 1º ponto | fecha curva | — | fecha curva |
| Esc | finaliza aberta | — | finaliza aberta |
| Painel | — | suavidade da conversão | — |

### Mecânica — compartilham o mesmo núcleo

BezierFreeHandToolCore (86 símbolos) é o motor que as três usam. A diferença é o
**modo de entrada** (ponto a ponto, contínuo, ou com preview de segmento).

```
Bezier / FreeHand / Pen (modo de entrada)
    │
    └─ BezierFreeHandToolCore
        ├─ AutoReduceNodes (suavização do traço bruto)
        │   ├─ Remove nós colineares
        │   ├─ Suaviza tremor
        │   └─ Limita densidade (evita 1000 nós num traço de 10cm)
        │
        └─ gera CNodeCurve → insere no documento via SetNodes
```

O FreeHand em modo "desenho livre" acumula muitos pontos e depois passa pelo
`AutoReduceNodes` para converter em curvas suaves.

---

## Smudge Tool

### Superfície

Arrastar sobre pixels existentes: empurra, borra, arrasta.
Age sobre **raster**, não sobre geometria.

### Mecânica

A ferramenta de UI (SmudgeTool, 1 export) é a porta. O algoritmo de smudge
pertence ao **pipeline de pintura**: deslocamento de cor baseado em direção do
mouse.

```
mouseMove:
    para cada ponto entre posição anterior e atual:
        amostra pixel destino
        amostra pixel fonte (deslocado contra direção)
        mistura = lerp(pixel_fonte, pixel_destino, força)
        escreve pixel_destino
```

Single-thread porque a operação é sequencial (pixel B depende do estado de B após
A ser borrado).

---

## Eraser Tool

### Superfície

Arrastar sobre objetos/curvas/pixels: remove.
Pode apagar vetor (remove segmento) ou raster (pinta com 0 opacidade).

### Mecânica

```
EraserToolCore(3 símbolos):
    ├─ modo vetor: divide curva no ponto de contato
    └─ modo raster: aplica opacidade=0 na área do pincel
```

Quando está em modo raster, o Eraser é um **pincel de opacidade zero**:
não executa simulação alguma — só compõe com opacidade 0 na área de contato.

---

## Shape Recognition Tool

### Superfície

Desenhe um traço (círculo imperfeito, retângulo torto, triângulo, linha) e a
ferramenta converte na figura regular correspondente.

### Mecânica

```
traço → simplifica → compara com formas de referência → gera perfeita

1. Simplifica: AutoReduceNodes (remove tremor)
2. Classifica:
   ├─ pontos = 1-2? → linha
   ├─ fechado + 3-8 vértices? → polígono
   ├─ fechado + eixos ≈ iguais? → círculo
   └─ fechado + eixos ≠? → elipse
3. Ajusta: projeta nós sobre a forma ideal
4. Converte: aplica SetNodes() da ferramenta correspondente
```

---

## Boundary Tool

### Superfície

Selecione objetos sobrepostos → Boundary cria um novo objeto com o **contorno
externo** da forma combinada.

### Mecânica

```
BoundaryTool(37 símbolos)
    │
    ├─ GetEligibleNodes() → objetos que podem participar (precisa ser fechado)
    ├─ GetCreatedNode() → nó resultado (o novo contorno)
    ├─ GetPointOutside() → ponto de referência para saber qual lado fechar
    └─ GetUndoRedoRepeatString() → "Boundary" no histórico
```

O contorno não é uma operação booleana de união entre objetos. É a **borda externa
da área ocupada** por todos eles.

---

## DrwRoughenTool

### Superfície

Selecione um objeto → aplique rugosidade (frequência, amplitude). O contorno
fica irregular — "efeito mão livre".

### Mecânica

Opera sobre a **geometria**, não sobre o raster:

```
1. Amostra nós do contorno em intervalos
2. Desloca cada nó perpendicularmente à curva
   ├─ amplitude: intensidade
   └─ frequência: quantas ondulações por unidade de comprimento
3. Aplica via ChangeEnabledNodeContType nos nós originais
```

---

## Tabela: o que cada ferramenta modifica

| Ferramenta | Modifica | Tipo de dado |
|---|---|---|
| Node Edit | posição/tipo de nós | geometria (nós + alças) |
| Bezier / FreeHand / Pen | criação de curva | geometria (curva aberta/fechada) |
| Smudge | pixel | raster da camada |
| Eraser | remoção de segmento / pixel | geometria ou raster |
| Shape Recognition | conversão de traço | geometria (figura regular) |
| Boundary | criação de contorno | geometria (curva fechada) |
| DrwRoughen | irregularidade de contorno | geometria (nós deslocados) |