# Ferramentas de Pintura Artística — Superfície e Mecânica

## Painter Tool

### Superfície — o que o usuário vê e faz

- Escolhe pincel na galeria, ajusta raio, opacidade, cor
- Clique-arrasto: pinta na tela
- Pressão da caneta: varia raio e opacidade dinamicamente
- Preview do traço aparece antes de soltar o mouse

### Mecânica

A Painter Tool (11 símbolos na UI) é a **porta de entrada do motor de pintura**.
Ela não implementa simulação — só coordena.

```
PainterTool (11 símbolos)

├─ GetInstance()           → singleton da ferramenta
├─ GetCommandName()        → nome do comando (para atalho/undo)
├─ GetProgressString()     → string de progresso (traço longo)
├─ SetProgressString()     → atualiza
├─ IsInitialized()         → motor já carregado?
├─ Prepare()               → prepara motor antes do primeiro traço
├─ ReloadOnce()            → recarrega motor (após instalar pincel)
├─ Update()                → atualiza estado após alteração externa
```

### Ciclo completo de um traço

O traço não é um bitmap que o pincel "aplica". É um **fluxo ponto a ponto**
processado pelo motor de pintura:

```
1. PREPARAÇÃO (antes do primeiro traço da sessão)
   ├─ sceneEngine::PreInitBrushStroke()
   ├─ aloca buffers de scanline
   └─ carrega biblioteca de pincéis do disco
       ├─ GetBrushLibraryPaths() → mapa de nome → caminho
       ├─ GetBrushLibraryData() → dados da biblioteca
       ├─ GetCachedBrushesPath() → cache em disco
       └─ GetIppBrushPackNames() → pacotes de pincéis

2. MOUSE DOWN (primeiro ponto do traço)
   ├─ set_new_brush_seed(aleatório) → semente da textura
   │   └─ sem isto, "refazer traço" daria textura diferente
   │
   ├─ SetBrush(handle) → seleciona pincel
   ├─ SetBrushColor(cor) → define cor
   ├─ SetBrushRadius(raio) → define raio
   ├─ SetBrushOpacity(opacidade) → define opacidade
   │
   ├─ BrushEngine_brush_init() → aloca buffers de traço
   ├─ allocate_brush_buffers() → aloca buffers intermediários
   ├─ build_brush() → constrói o pincel a partir dos dados carregados
   │
   ├─ BrushEngine_brush_first_point(x, y, pressão, inclinação)
   │   └─ primeiro ponto: define o início, inicializa o traço
   │
   └─ estado = EM_TRAÇO

3. MOUSE MOVE (N pontos consecutivos, ~60/s)
   └─ Para cada ponto:
       ├─ brush_color_change_if_needed()
       ├─ brush_fpu() → prepara estado de ponto flutuante (precisão)
       ├─ BrushEngine_brush_next_point(x, y, pressão, inclinação)
       │   ├─ acumula o ponto no buffer de scanline
       │   └─ SendScanlineToBuffer(y) → envia linha pro motor
       └─ RunStrokePreviews() → preview barato (se ativo)
           └─ brush_color_change_for_preview() → caminho de preview

4. MOUSE UP (final do traço)
   ├─ BrushEngine_brush_draw_end() → encerra coleta de pontos
   ├─ RunBrushStroke() → processa todo o buffer acumulado
   │   ├─ simulação LBM nos tiles tocados (ver nota 11)
   │   ├─ GetScanlineFromBuffer(y) → lê resultado de cada linha
   │   └─ composição por profundidade (add, subtract, replace)
   │
   ├─ FinishScanlineTransfer() → transfere scanlines para superfície
   ├─ ReleaseBuffer() → libera buffer intermediário
   │
   └─ Finalize() → encerra sessão de pincel
       └─ ApplyWetPaint() → funde na camada

5. TROCA DE FERRAMENTA (antes de sair)
   ├─ BrushEngine_brush_terminate() → força encerramento se pendente
   └─ AllDry() / DryMarker() → seca tudo e cimenta
```

### Biblioteca de pincéis — como os dados são carregados

```
Pincéis são dados externos, não código:

GetBrushLibraryPaths()
    └─ retorna: unordered_map<string, string>
        { "Pincéis Básicos" → "C:\...\Brushes\Basics", ... }

GetBrushLibraryPath()
    └─ retorna o caminho de uma biblioteca específica

GetBrushLibraryData()
    └─ retorna: vetor de BrushDataKeyValues
    └─ metadados da biblioteca (nome, autor, thumbnail)

GetBrushFileRelativePaths()
    └─ caminhos dos arquivos de pincel dentro de cada biblioteca

GetCachedBrushesPath()
    └─ caminho do cache em disco (evita recarregar sempre)

UpdateBrushXMLCache()
    └─ atualiza o cache XML dos pincéis
    └─ XML → provavelmente metadados como nome, tag, categoria

IsMissingBrush()
    └─ testa se um pincel referenciado não existe
    └─ GetUnavailableBrushIconPath() → ícone de "pincel faltando"

BrushPacksUpdated()
    └─ notifica que um pacote foi instalado/removido
```

### Por que preview não é traço barato, é caminho diferente

```
Traço real:                         Preview:
  RunBrushStroke()                    RunStrokePreviews()
  ├─ simula LBM                      ├─ só acumula scanlines
  ├─ composição no tile              └─ não compõe na superfície
  └─ secagem

  brush_color_change()               brush_color_change_for_preview()
  ├─ recalcula cor                   ├─ recalcula cor mais barato
  └─ re-aplica buffer                └─ não re-aplica (só no próximo preview)
```

---

## Variable Outline Tool

### Superfície

- Ajusta espessura do contorno em **pontos específicos** do caminho
- Clique no caminho para adicionar um ponto de largura variável
- Arrasta a alça de largura para cima/baixo para engrossar/afinar naquele ponto

### Mecânica

```
VariableOutlineTool (2 símbolos)

├─ LogCopyVariableOutlineProperties()
    └─ registra a cópia de propriedades de contorno variável

O algoritmo real está no motor de geometria:
    CGERenderVariableOutline(dc, curva, larguras[])
        ├─ larguras[] = array de { distância_do_início, largura }
        ├─ entre pontos definidos: interpola linearmente
        └─ renderiza contorno expandido

    CGEGetVariableWidthsAtDistance(curva, distância)
        └─ lê a largura na posição distância do início da curva
        └─ usado pela alça: arrasta → muda a largura naquela distância

    COUTL_OutlineShapeEx(curva, larguras[]) → gera a geometria expandida
```

---

## Artistic Media Tool

### Superfície

- Galeria de pincéis artísticos: Preset, Brush, Sprayer, Calligraphic
- Arrasto cria forma com espessura variável ao longo do caminho
- A forma gerada é **editável** (ao contrário do traço do Painter)

### Mecânica — diferença fundamental para o Painter

| Painter | Artistic Media |
|---|---|
| gera raster (pixels na camada) | gera geometria (curva + perfil) |
| traço não é editável depois | traço é curvas editáveis |
| usa LBM para simular fluido | usa largura variável + perfil |
| resultado final na rasterização | resultado final na árvore de nós |

### Símbolos da Artistic Media (25)

```
├─ GetInstance()              → singleton
├─ GetCommandName()           → nome do comando
├─ Prepare()                  → preparação
├─ ReloadOnce()               → recarregar configuração
├─ Update()                   → atualizar estado
├─ instance()                 → singleton (estilo C)

LNKRebuildNMediaPreset()
    └─ reconstrói preset de mídia artística (após editar parâmetros)

NMMCreateNaturalMediaFileMappingManager()
    └─ gerencia arquivos de mapeamento de mídia natural
NMMCreateNaturalMediaManager()
    └─ gerencia o sistema de mídia natural como um todo
NMMCreateObjectSprayTool()
    └─ cria ferramenta de spray (objetos espalhados ao longo do caminho)

OPMGetSelPropNMedia()
OPMSetSelPropNMedia()
OPMIsValidSelectionForNMedia()
    └─ propriedades da mídia artística na seleção

TPMGetPropNMedia()
TPMSetPropNMedia()
    └─ propriedades da mídia artística (tool property manager)
```

### Os 4 modos

O `NMMCreateObjectSprayTool` confirma o modo spray como ferramenta separada
criada pelo gerenciador. Os outros três modos são:

1. **Preset** (stroke): caminho Bézier com perfil de largura fixo
2. **Brush** (cerdas): caminho + textura repetida ao longo
3. **Calligraphic**: largura variável conforme ângulo do traço
4. **Sprayer**: objetos aleatórios ao longo do caminho (`NMMCreateObjectSprayTool`)

---

## Prompt ToolCore — ferramenta de manipulação interativa

46 símbolos. Não é "prompt de IA" como o nome sugere — é uma **ferramenta de
manipulação de caminho/crop com alças visuais**.

### Superfície provada pelos símbolos

- Seleciona um retângulo/caminho na tela
- Move (MovePath), redimensiona (ScalePath, SetWidth, SetHeight), rotaciona (Rotate)
- Alças de rotação e redimensionamento visíveis (UpdateRotationHandles, ToggleVisibleHandles)
- Ajuste fino: GetNumberOfPoints, GetPathPoint, GetPoints
- BBox calculada (GetBBox, GetTargetBBox)
- Crop force refresh (ForceCropPathRefresh)
- Hit test: SelectionHitTest → clicou em quê?

### Mecânica

```
PromptToolCore (35 símbolos de comportamento)

UI:
├─ OnClick()           → clique
├─ OnLButtonUp()       → soltou botão
├─ OnMouseMove()       → mouseMove
├─ UpdateCursor()      → cursor muda conforme hover
├─ Show()              → mostra/oculta ferramenta
├─ ToggleMode()        → alterna modo (move/roda/escala)
├─ ToggleVisibleHandles() → mostra/esconde alças

Estado:
├─ IsActive()          → ferramenta ativa?
├─ GetPosition() / SetPosition() → posição
├─ GetRotation() / SetRotation() / Rotate() → rotação
├─ GetWidth() / SetWidth() → largura
├─ GetHeight() / SetHeight() → altura
├─ GetScaleRefPoint() → ponto de referência para escala

Caminho:
├─ GetNumberOfPoints() → quantos pontos
├─ GetPathPoint(i)     → ponto i do caminho
├─ GetPoints()         → todos os pontos
├─ GetUnTransformedRectPath() → retângulo sem transformação aplicada
├─ MovePath(delta)     → move caminho inteiro
├─ ScalePath(fator)    → escala caminho (proporcional)
├─ GetBBox()           → bounding box
├─ GetTargetBBox()     → bounding box alvo (crop)
├─ SelectionHitTest(ponto) → o ponto clicou no quê?
├─ GetObjectLocation() → localização do objeto

Alças:
├─ UpdateHandles()              → atualiza posição visual das alças
├─ UpdateRotationHandle()       → atualiza alça de rotação
├─ UpdateRotationHandles()      → atualiza todas as alças de rotação

Crop:
├─ ForceCropPathRefresh()       → força recálculo do caminho de crop
├─ GetChangedDataFlags()        → o que mudou
├─ GetNodeType()                → tipo de nó
└─ m_kRectPathPointsNumber      → constante: número de pontos do retângulo do caminho
```

**Leitura:** esta ferramenta opera sobre **caminhos de crop/recorte**.
Move, escala, rotaciona e mostra alças para o usuário ajustar.
A presença de `GetUnTransformedRectPath` indica que o retângulo original é
mantido separado da transformação — não se perde a forma ao escalar/rotacionar.

---

## CrlImgToolbox — toolbox de imagem

### Símbolos

```
ITBGaussianBlur()    → desfoque gaussiano
ITBSpotFilter()      → filtro de correção de manchas
ITBInitializeDefaultClientServices() → inicialização
```

**Leitura:** toolbax com ferramentas de filtro de imagem — desfoque e correção
de manchas (spot healing?). É um módulo pequeno de efeitos de imagem.