# Ferramentas de Formas Geométricas — Superfície e Mecânica

Toda forma vira geometria. O "tipo" não sobrevive à criação: a ferramenta produz
nós de curva que depois são editáveis ponto a ponto.

## Ellipse Tool

### Superfície

- Clique-arrasto: define elipse canto a canto
- Ctrl+arrasto: elipse a partir do centro
- Shift+arrasto: círculo perfeito (proporção 1:1)
- Ctrl+Shift: círculo a partir do centro
- Painel de propriedades: EllipseType (elipse/arco/pizza), StartingAngle, EndingAngle, Clockwise
- Alça azul no contorno após criar: arrastar ajusta ângulo inicial/final
- Tipo pode ser alterado depois (elipse → arco → pizza sem perder geometria)

### Mecânica — ciclo completo

```
1. MouseDown
   │
   ├─ GetMousePt() → ponto base
   ├─ IsModifierActive → Ctrl? centro / Shift? círculo
   └─ estado = "definindo retângulo da elipse"
   │
2. MouseMove (repetido)
   │
   ├─ calcula caixa delimitadora (canto a canto ou centro + raio)
   ├─ DC → desenha moldura (não cria geometria ainda)
   └─ continue
   │
3. MouseUp
   │
   ├─ parâmetros finais: x, y, w, h, tipo
   ├─ WEllipseDataSource: SetStartingAngle(0.0), SetEndingAngle(360.0)
   │
   ├─ WEllipseObjectPolicy::CreatePolicy() → obtém a política
   │
   ├─ AutoCreateInstance() → dispara criação do objeto no modelo
   │   └─ WObjectNode + CNodeCurve são criados
   │
   ├─ SetNodes(nodeHandle, params) → converte parâmetros em nós de curva
   │   ├─ normaliza ângulos
   │   ├─ gera 4 nós de curva (um por quadrante)
   │   │   ├─ nó 0: (x+w, y+h/2)   alça: tangente do quadrante
   │   │   ├─ nó 1: (x+w/2, y)     alça: tangente do quadrante
   │   │   ├─ nó 2: (x, y+h/2)     alça: tangente do quadrante
   │   │   └─ nó 3: (x+w/2, y+h)   alça: tangente do quadrante
   │   └─ se tipo = arco → remove segmentos
   │   └─ se tipo = pizza → adiciona ponto central + fecha
   │
   ├─ ValidateData() → verifica ângulos válidos
   │
   └─ SaveRestoreSelection + GetTransactionMgr → undo
   │
4. Edição posterior (painel de propriedades)
   │
   ├─ WEllipseDataSource::ReadFirst() / ReadNext()
   │   ├─ lê parâmetros atuais do objeto selecionado
   │   └─ se seleção mista → GetEllipseTypeBlank() = "indeterminado"
   │
   ├─ Usuário altera StartingAngle
   │   └─ SetStartingAngle(45.0)
   │
   ├─ WEllipseDataSource::MarkAllDataAsChanged()
   │
   ├─ SetDataDirty() → objeto marcado como sujo
   │
   ├─ ValidateData() → valida: 0 ≤ angle ≤ 360, min < max
   │
   ├─ MergeChangedData() → combina alterações (se várias no mesmo passo)
   │
   ├─ ApplyChanges() → aplica na geometria:
   │   ├─ modifica coordenadas dos nós existentes (não recria)
   │   └─ se tipo mudou (elipse→arco): adiciona/remove segmentos
   │
   └─ GetTransactionMgr → undo registra estado anterior
```

### Sinais de estado (o que cada flag significa no fluxo)

| Símbolo | Quando | O que acontece |
|---|---|---|
| `ReadFirst` | início de edição | posiciona cursor no primeiro objeto selecionado |
| `ReadNext` | seleção múltipla | avança para o próximo objeto |
| `GetDataSource` | qualquer operação | obtém a fonte ativa do contexto |
| `SetDataSourcePolicy` | troca de ferramenta | injeta política de dados |
| `SetData` | após edição | grava valor no campo da DataSource |
| `SetDataDirty` | após SetData | marca que há alteração pendente |
| `MarkAllDataAsChanged` | confirmação | sinaliza que todos os campos foram revisados |
| `GetChangedDataFlags` | antes de aplicar | consulta o que exatamente mudou |
| `MergeChangedData` | aplicação | consolida alterações em um único passo de undo |
| `ApplyChanges` | final | efetivamente modifica o objeto |
| `ValidateData` | antes de Merge | checa limites (GetMin/MaxStartingEndingAngle) |
| `GetEllipseTypeBlank` | seleção mista | valor "vazio" para campo ambíguo |
| `OnNewOrCloseDocument` | criação/fechamento | carrega/salva preferências |
| `SavePrefs` | fechamento | persiste preferências |
| `On<X>ApplyAsDefault` | clique em "como padrão" | salva valor atual como padrão |
| `AutoCreateInstance` | mouseUp | fábrica do objeto |
| `CreateDataSourceInstance` | primeiro uso | cria fonte de dados |
| `FillDataSourceMap` | inicialização | preenche mapa de bind de campos |
| `InitEventMap` | inicialização | associa eventos da UI aos handlers |
| `PostConstruct` | após construção | inicialização tardia |
| `IsValidSelectionForEllipseProp` | abertura do painel | true = habilitar, false = desabilitar |

### Momento exato de cada transição

```
AutoCreateInstance()
    │
    ▼
CreateDataSourceInstance()
    │
    ▼
SetStartingAngle(0)
SetEndingAngle(360)
SetEllipseType(0)        // elipse completa
SetClockwiseChecked(false)
    │
    ▼
SetNodes(object, x, y, w, h)  // gera 4 nós
    │
    ▼
ValidateData()                // angulos OK
    │
    ▼
MarkAllDataAsChanged()
    ▼
ApplyChanges()                // insere nós no documento
```

### Alças de edição após criação

A alça azul no arco não é um comando "editar elipse". Ela aciona:

```
arrasta alça → SetStartingAngle(ângulo calculado da posição do mouse)
             → MarkAllDataAsChanged + MergeChangedData + ApplyChanges
             → geometria recalculada sem sair do modo Pick
```

### Como a elipse vira geometria

```
Elipse(largura=100, altura=50, centro_x=200, centro_y=150)
    │
    ▼
Nó 0: ponto (250, 150), alça direita (0, -20), alça esquerda (0, 20)
Nó 1: ponto (200, 100), alça direita (25, 0), alça esquerda (-25, 0)
Nó 2: ponto (150, 150), alça direita (0, 20), alça esquerda (0, -20)
Nó 3: ponto (200, 200), alça direita (-25, 0), alça esquerda (25, 0)
```

**Por que 4 nós?** Uma elipse é uma curva Bézier cúbica fechada. Quatro nós de Bézier
com alças corretas aproximam um círculo/elipse perfeitamente. A constante de
aproximação é a tangente: 4/3 * tan(π/8) ≈ 0,5523 do raio.

### Quando a elipse vira arco

```
1. SetEllipseType → arco
2. SetStartingAngle(30), SetEndingAngle(150)
3. ApplyChanges
   ├─ mantém os 4 nós originais
   ├─ quebra a curva no ângulo 30° e 150°
   ├─ adiciona nós de extremidade nos ângulos quebrados
   └─ remove os segmentos entre 150° e 30°
```

A geometria não é refeita do zero — os nós são reposicionados. É por isso que
"mudar de elipse para arco" é instantâneo.

### Tabela de continuidade entre tipo e geometria

| Tipo | Nós | Segmentos | Abertos |
|---|---|---|---|
| Elipse | 4 | 4 (fechado) | nenhum |
| Arco | 4 + 2 extremos | 2 (abertos) | 2 |
| Pizza | 4 + 2 extremos + 1 centro | 3 + 2 raios | 1 (o arco externo fechado) |

---

## Rectangle Tool

### Superfície

- Clique-arrasto: define retângulo canto a canto
- Ctrl+arrasto: a partir do centro
- Shift+arrasto: quadrado perfeito
- Arrastar canto de dentro do retângulo para fora: arredonda o canto
- Cada canto tem raio independente (ou trava juntos com `CornersLocked`)
- Depois de criado, as alças de canto continuam editáveis

### Mecânica — parâmetro por canto

Diferente da elipse, o retângulo opera com **quatro parâmetros de canto
independentes**:

```
CornersLocked = true:
    Increment = IncrementLL = IncrementLR = IncrementUL = IncrementUR

CornersLocked = false:
    IncrementLL: canto inferior esquerdo
    IncrementLR: canto inferior direito
    IncrementUL: canto superior esquerdo
    IncrementUR: canto superior direito
```

### Mecânica — geração dos nós

```
Retângulo(x=100, y=50, w=200, h=150, raio=cada canto tem raio R)
    │
    ▼
Para cada canto:
    ├─ segmento reto até o início do arredondamento
    ├─ nó com alça Bézier simulando o arco de R
    └─ 1 nó por canto + 1 nó extra para ponto de início → 8 nós no total
    (se raio=0: 4 nós, cantos retos)
```

### Alças de canto

`DisplayUnitsLL/LR/UL/UR` são as **unidades de exibição** de cada canto no painel
(mesmo valor em milímetros, polegadas, etc).

`GetCornerTypeAmbiguous` = true quando o valor no painel mostra "—" (seleção
heterogênea com cantos diferentes).

---

## Polygon Tool

### Superfície

- Clique-arrasto: define o polígono
- Painel: número de pontos (3-500), tipo de polígono, estrela complexa
- Estrela complexa: parâmetros adicionais de profundidade e ângulo

### Mecânica

```
PolygonToolCore(83 símbolos)
    │
    ├─ GetNumPoints(i) → número lido da seleção (pode ser "—")
    ├─ GetNumPointsMinValue(), GetNumPointsMaxValue() → limites
    ├─ GetComplexStarType() → tipo da estrela
    ├─ GetComplexStarCache() → cache da geometria (evita recalcular a cada pixel)
    └─ GetPolygonCache() → cache da geometria regular (não estrela)
```

**A existência de `*Cache` é um padrão importante** — polígonos com muitos pontos
têm geometria cara de recalcular, então a ferramenta cacheia.

### Geração dos nós

```
Polígono regular (N pontos, raio R, centro C):
    Para i = 0..N-1:
        ângulo = 360/N * i - 90° (topo)
        nó.i = C + (R * cos(ângulo), R * sin(ângulo))
    Fecha: nó.N-1 → nó.0

Estrela (N pontas, raio externo R_ext, raio interno R_int):
    Para i = 0..N*2-1:
        ângulo = 360/(N*2) * i
        raio = (i % 2 == 0) ? R_ext : R_int
        nó.i = C + (raio * cos(ângulo), raio * sin(ângulo))
```

---

## Spiral Tool

**Exclusiva do editor vetorial.**

### Superfície

- Clique-arrasto: define o centro e o raio máximo
- Painel: número de rotações (revolutions), fator de expansão (exp factor), tipo da espiral

### Mecânica

```
SpiralToolCore(38 símbolos)
    │
    ├─ GetNumRevolutionsMinValue(), GetNumRevolutionsMaxValue()
    ├─ GetExpFactorMinValue(), GetExpFactorMaxValue()
    └─ GetActiveSpiralType()
```

**Parâmetro chave: fator de expansão**

- `ExpFactor = 1.0`: espiral arquimediana (distância constante entre voltas)
- `ExpFactor > 1.0`: espiral logarítmica (voltas se afastam)
- `ExpFactor < 1.0`: espiral se aproxima (raramente usada)

### Geração dos nós

```
Espiral (revoluções=R, expansão=E, raio máximo=Rmax):
    total_ângulo = R * 2π
    num_segmentos = R * 30 (30 segmentos por volta, empiricamente suave)
    para t = 0..num_segmentos:
        frac = t / num_segmentos
        raio_atual = Rmax * min(1, E^frac)   // se E=1, constante
        ângulo = total_ângulo * frac
        nó(t) = centro + (raio_atual * cos(ângulo), raio_atual * sin(ângulo))
    Fim: espiral aberta (não fecha)
```

---

## Graph Paper Tool

### Superfície

- Clique-arrasto: define a área do grid
- Painel: número de colunas, número de linhas
- Cria um grupo de N×M retângulos

### Mecânica

```
GraphPaperToolCore(25 símbolos)
    │
    ├─ Gera N×M nós de retângulo
    ├─ Cada retângulo é geometria separada (não textura)
    └─ Resultado: um grupo (WGroupNode) com N×M objetos
```

A ferramenta gera **N × M objetos reais**, não uma textura de grid.
É por isso que você pode selecionar uma célula individual.

---

## Line Tool

### Superfície

- Clique em ponto A, clique em ponto B: linha reta
- Vários cliques: linha poligonal
- Enter / clique em A: fecha
- Esc: deixa aberta

### Mecânica

Cada segmento é um **par de nós Bézier**: início e fim, com alças.

---

## BSpline Tool

### Superfície

- Cliques definem pontos de controle
- Diferente de Bezier: a curva **não passa** pelos pontos de controle
- Enter ou clique no primeiro: fecha
- Esc: deixa aberta

### Mecânica — diferença crucial para Bezier

```
Bezier:
    nó passa pelo ponto clicado
    alça define a tangente naquele nó

B-Spline:
    nó é "atraído" pela sequência de pontos de controle
    N pontos de controle geram ≤ N-3 segmentos
    curva suave mesmo com poucos pontos
```

A B-Spline gera mais nós no final (conversão implícita para Bézier), mas a edição
original é por pontos de controle, não por nós.

---

## Connect Tool

**Exclusiva do editor vetorial.**

### Superfície

- Clique em objeto A, clique em objeto B: conector entre eles
- Conector é um objeto vivo (reattachável)

### Mecânica

```
ConnectTool(1 export de UI)
    │
    ├─ GetEligibleNodes() → quais objetos podem ser conectados
    ├─ GetCreatedNode() → nó do conector que foi criado
    ├─ GetPointOutside() → ponto de referência (fora do objeto)
    └─ GetUndoRedoRepeatString() → nome no histórico
```

O conector é um **objeto de curva** que mantém referência aos dois nós de ancoragem.
Quando um objeto move, o conector recalcula o caminho.

---

## Três-Point Ellipse e Three-Point Rectangle

### Superfície

Diferente da versão canto-a-canto:

```
1º arrasto: define a linha de base (um dos diâmetros)
      x---x
2º arrasto: define a largura/perpendicular
      x---x
          |
          x
```

A Three-Point Rectangle permite retângulos **inclinados**.
A Three-Point Ellipse permite elipses **rotacionadas**.

### Mecânica

Ambas usam o mesmo núcleo da ferramenta correspondente, mas com **modo de criação
diferente**:

```
2-arrastos calibram posição (centro, largura, altura, ângulo)
depois:
    chamam o mesmo SetNodes() da ferramenta base
    com centro, largura, altura e rotação derivados dos arrastos
```

---

## Tabela comparativa de mecânica

| Ferramenta | Quantos arrastos para criar | O que determina o fim | Geração de nós |
|---|---|---|---|
| Ellipse | 1 | mouseUp | 4 nós + tangentes |
| 3Pt Ellipse | 2 | 2º mouseUp | mesma Ellipse |
| Rectangle | 1 | mouseUp | 4-8 nós (canto reto ou arredondado) |
| 3Pt Rect | 2 | 2º mouseUp | mesmo Rectangle |
| Polygon | 1 | mouseUp | N nós regulares/estrela |
| Spiral | 1 | mouseUp | ~30 nós por volta |
| Graph Paper | 1 | mouseUp | N×M retângulos individuais |
| Line | N cliques | Enter/Esc | N segmentos Bézier |
| BSpline | N cliques | Enter/Esc | pontos controle → implícito Bézier |
| Connect | 2 cliques | 2º clique | 1 curva de conector |
