# Ferramentas — Visão Geral

Este é o índice das 66 ferramentas do produto, agrupadas por família e por pasta.
Cada ferramenta é um **plugin** carregado por manifesto (ver `00-como-o-canvas-funciona.md`,
seção 6, e a nota técnica `../notes/04-ferramentas-plugin.md`).

## Como toda ferramenta funciona (modelo comum)

```
┌─ UI/DLL de ferramenta ────────┐   exporta só a fábrica de componente
│  <Tool>.dll                   │   (botão, ícone, atalho)
└───────────┬───────────────────┘
            ▼
┌─ Núcleo da ferramenta ────────┐   é aqui que a lógica mora
│  <Tool>Core.dll               │
│   ├─ W<Tool>DataSource        │   lê/escreve valores
│   ├─ W<Tool>ObjectPolicy      │   o que pode ser editado
│   ├─ W<Tool>SelectionPolicy   │   como a seleção afeta a edição
│   └─ W<Tool>PrefsWrapper      │   padrão do usuário
└───────────┬───────────────────┘
            ▼
┌─ Serviços injetados ──────────┐
│  documento, vista, árvore,    │
│  transação (undo), zoom,      │
│  status, modificadores,       │
│  restrição (snap), mouse      │
└───────────────────────────────┘
```

**Regra de ouro:** a ferramenta é uma **máquina de estados** que recebe contexto
injetado. Ela não guarda estado global nem conhece o documento — só os serviços.

### Cada parâmetro tem quatro símbolos

Para toda opção do usuário existem:

```
Get<Param>          valor atual
Get<Param>Enable    se está habilitada
Get<Param>MinValue  mínimo permitido
Get<Param>MaxValue  máximo permitido
```

A validação mora na **DataSource**, não na interface. É por isso que a mesma
ferramenta aparece em painel lateral, diálogo e menu de contexto sem duplicar regra.

### Fluxo de edição de propriedade

```
seleção muda
    ├─ SelectionPolicy valida se o campo se aplica
    ├─ DataSource.ReadFirst/ReadNext monta os valores comuns
usuário edita
    ├─ SetData + SetDataDirty + MarkAllDataAsChanged
    └─ ValidateData → MergeChangedData → ApplyChanges
                    (acumula em lote: 1 undo cobre a edição inteira)
```

## As 8 famílias

| Família | Ferramentas | Arquivo |
|---|---|---|
| **Seleção e visão** | Pick, Zoom/Pan | `01-selecao-e-visao.md` |
| **Formas geométricas** | Ellipse, 3-Pt Ellipse, Rectangle, 3-Pt Rect, Polygon, Spiral, Graph Paper, Line, BSpline, Connect | `02-formas-geometricas.md` |
| **Curvas e nós** | Bezier, FreeHand, Pen, Sketcher, Node Edit, Smudge, Eraser, Shape Recognition, Boundary | `03-curvas-e-nos.md` |
| **Pintura artística** | Painter, Artistic Media, Variable Outline | `04-pintura-artistica.md` |
| **Preenchimento e contorno** | Fill, Mesh Fill, Outline, Transparency, Eyedropper | `05-preenchimento-e-contorno.md` |
| **Efeitos** | Drop Shadow, Extrude, Envelope/Perspective, Contour, Blend, Bevel, Distortion, Symmetry, Live Shape | `06-efeitos.md` |
| **Objetos e texto** | Text, Table, Symbol, Styles, Convert To, Crop | `07-objetos-e-texto.md` |
| **Navegação e infra** | Zoom/Pan (detalhe), Img Toolbox, infraestrutura | `08-navegacao-e-infra.md` |

## Tabela mestra (66 componentes do manifesto)

Nome do componente e hosts que o carregam (quem usa a ferramenta):

| Componente | Hosts |
|---|---|
| ArtisticMediaTool | editor vetorial, web |
| BezierTool | editor vetorial |
| BlendTool | editor vetorial, conversor, web |
| ContourTool | editor vetorial |
| ConvertToTool | editor vetorial |
| CropTool | editor vetorial |
| DistortionTool | editor vetorial |
| DropShadowTool | editor vetorial |
| EllipseTool | editor vetorial |
| EnvPerspTool | editor vetorial |
| EraserTool | editor vetorial |
| ExtrudeTool | editor vetorial |
| EyeDropperTool | editor vetorial |
| FillTool | editor vetorial |
| FreeHandTool | editor vetorial |
| GraphPaperTool | editor vetorial |
| LiveShapeTool | editor vetorial |
| MeshFillTool | editor vetorial |
| NodeEditTool | editor vetorial |
| ObjectProperties | editor vetorial |
| OutlineTool | editor vetorial |
| PainterTool | editor vetorial, web |
| PenTool | editor vetorial |
| PickTool | editor vetorial |
| PolygonTool | editor vetorial |
| RectangleTool | editor vetorial |
| DrwRoughenTool | editor vetorial |
| ShapeRecognitionTool | editor vetorial |
| SketcherTool | editor vetorial |
| SmudgeTool | editor vetorial |
| StylesTool | editor vetorial |
| SymbolTool | editor vetorial |
| SymmetryTool | editor vetorial |
| SpiralTool | editor vetorial (exclusivo) |
| TextTool | editor vetorial |
| ThreePtEllipseTool | editor vetorial |
| ThreePtRectTool | editor vetorial |
| TransparencyTool | editor vetorial |
| VariableOutlineTool | editor vetorial |
| ZoomPanTool | editor vetorial |
| TableTool | editor vetorial |
| BoundaryTool | editor vetorial |
| BSplineTool | editor vetorial |
| ConnectTool | editor vetorial |
| LineTool | editor vetorial |
| BevelTool | editor vetorial |
| MacroManager | editor, foto |
| PdfCompare | editor, foto, web |
| CrlFX | editor, foto |
| VstaIntegration | editor, foto |
| VbaIntegration | editor, foto |
| CircleTool | designer (exclusivo) |
| Import3D | designer (exclusivo) |
| PPBRUSH / PPCROP / PPEYEDROP | foto |
| PPFILL / PPMASK / PPNODE | foto |
| PPSHAPE / PPTEXT / PPTRANS | foto |
| PPZOOM / PPWEB | foto |
| PPPrepAndStretch | foto |
| PluginBaseToolCore | editor, web |

**Leitura:** a mesma ferramenta roda em produtos diferentes porque recebe o host
injetado. "Spiral" e "Connect" existem só no editor vetorial; "Circle" só no designer;
a família "PP*" é do editor de imagem.

## Como descobrir o comportamento de uma ferramenta específica

1. Veja a família dela neste índice.
2. Abra o arquivo correspondente.
3. Procure o nome da ferramenta na seção da família.

Se a ferramenta não estiver descrita em detalhe, ela pertence ao grupo das que só
exportam a fábrica de UI — o comportamento é o mesmo da família.
