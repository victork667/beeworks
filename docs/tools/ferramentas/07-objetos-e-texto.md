# Objetos e Texto — Superfície e Mecânica

## Text Tool — o motor de texto

### Superfície

- Clique: insere ponto de inserção (texto de linha única)
- Arrastar: cria caixa de texto (com quebra de linha automática)
- Clique em texto existente: entra em modo de edição
- Painel: fonte, tamanho, cor, alinhamento, espaçamento, tabulação
- Texto em curva: selecione o texto + caminho → alinha ao caminho
- Texto distorcido por arrasto: espaçamento entre caracteres deformável
- Colunas: texto fluindo de uma caixa para outra

### Mecânica — 75 símbolos de comportamento

```
TextToolCore(75 symbols)

1. Criação:
   clique → GetDCForDrawing() → define ponto de inserção
   arrasto → cria caixa de texto (wrap: IsWrapCompartment() = true)

2. Edição de texto:
   OnDragStart_Init() → estado inicial
   OnDragStart_IteratePageObjs() → vasculha objetos da página
   OnDragStart_IterateSelectedObjs() → vasculha seleção
   OnDragStart_Finalize() → conclui preparação
   OnDragMove() → processa arrasto
   OnDragEnd() → finaliza

3. Distorção de texto durante arrasto:
   IsDraggingDistortObj() → detecta modo distorção
   OnDragDistortObj() → aplica distorção
   OnDragDistortComplete() → finaliza
   OnDragDistortTextSpacing() → espaçamento entre caracteres
   IsSeparatedFromSelection() → texto separado da seleção?

4. Alinhamento a caminho:
   GetFitToPathAPI() → API de texto em curva
   GetFitTextData() → dados de ajuste (curva + parâmetros)

5. Arrasto de nó dentro do texto:
   OnDragNodeEditObj() → arrastando nó de caractere
   OnDragNodeEditComplete() → finalizado

6. Rascunho:
   IsDrawingToTransientBitmap() → desenha num bitmap temporário
                        (evita renderizar no documento durante arrasto)
```

### Arquitetura do motor de texto

```
┌─ Conteúdo (string + formatação) ──────────────┐
│   "Olá, mundo!", fonte=Arial, tamanho=12pt     │
├─ Contexto de fluxo ────────────────────────────┤
│   caixa de 100×50mm, quebra de linha, colunas  │
│   caminho (se texto em curva)                   │
├─ Motor de layout ──────────────────────────────┤
│   calcula posição de cada caractere             │
│   trata: kerning, ligaduras, hyphenation        │
├─ Rasterização (temporário) ────────────────────┤
│   DC: desenha caracteres no device context      │
└─ Geometria resultante ─────────────────────────┘
```

**A geometria é derivada, nunca fonte.** Se você guarda só a geometria,
não consegue mais editar o texto como texto.

### Texto em curva — sincronia

```
1. Texto + curva selecionados
2. GetFitToPathAPI → associa texto ao caminho
3. TextToolCore trata:
   ├─ layout ao longo da curva (posição por caractere)
   └─ rotação do caractere conforme tangente da curva
4. Se a curva é editada (pela ferramenta de nó):
   └─ textTool recebe notificação e recalcula layout
```

---

## Table Tool

### Superfície

- Arrastar para criar grade N×M
- Clique em célula para editar texto
- Arrastar borda de linha/coluna para redimensionar
- Mesclar células

### Mecânica

```
TableTool (791 KB de DLL — maior código de UI)

Arquitetura:
    ├─ tabela é container estrutural
    │   └─ cada célula é uma caixa de texto (TextTool)
    ├─ bordas: propriedade por célula, não global
    ├─ células mescladas: uma célula ocupa várias posições
    └─ fluxo:
        criar tabela → gerar N linhas × M colunas cada com caixa de texto vazia
        editar célula → redireciona para TextTool naquela caixa
```

---

## Symbol Tool

### Superfície

- Cria símbolo a partir de objeto(s) selecionado(s)
- Arrasta instância do símbolo de um painel de biblioteca
- Editar símbolo → todas as instâncias atualizam

### Mecânica

```
SymbolTool(4 symbols)

Modelo:
    ├─ definição: guardada fora da página (biblioteca)
    ├─ instância: WSymbolNode na página
    │   └─ guarda: posição, escala, rotação (não guarda geometria)
    ├─ editar definição → WLinkGroup: grupo ligado que atualiza
    └─ duplicar instância → HandlePluginDuplicate()
```

**Regra:** se você guarda cópia, é agrupamento, não símbolo.
Símbolo de verdade guarda referência, não duplicata.

---

## Styles Tool

### Superfície

- Painel de estilos: lista de estilos nomeados
- Aplicar estilo: seleciona objeto, clica no estilo
- Criar/editar estilo: define cor, contorno, efeitos como um conjunto

### Mecânica

```
StylesTool(1 símbolo de UI)

    ├─ estilo = conjunto nomeado de propriedades
    │   ├─ cor de preenchimento
    │   ├─ cor/espessura de contorno
    │   ├─ fonte
    │   └─ efeitos
    ├─ aplicar: substitui as propriedades do objeto pelas do estilo
    ├─ herança: estilo pode herdar de outro (mudar o pai muda o filho)
    └─ atualização: se estilo muda, notifica todos os objetos que o usam
```

**Nota:** `GetActiveStyleSheet()` no FillTool e OutlineTool indica que o estilo
ativo é **estado do documento**, compartilhado entre ferramentas.

---

## Convert To Tool

### Superfície

- Seleciona objeto → converte para bitmap (resolução, perfil de cor)
- Texto → curvas (não dá mais para editar o texto)
- Contorno → objeto (separado do preenchimento)
- Curva → outro tipo de curva (arredondar nós, etc)

### Mecânica — operações destrutivas

```
ConvertToTool(56 symbols)

1. Parâmetros de conversão:
   ├─ GetColorMode() / GetColorModeList() → RGB, CMYK, escala de cinza, mono
   ├─ GetAntialias() / GetAntialiasEnabled() → suavização
   ├─ GetApplyICCProfile() / GetApplyICCProfileEnabled() → perfil de cor
   ├─ GetBitmapSizeText() → tamanho em pixels do bitmap resultante
   └─ GetDefaultSetup() → configuração padrão

2. Gestão:
   ├─ GetCancelEnabled() → operação cancelável (converter texto→curva pode ser lento)
   ├─ GetDataSource() fonte de dados
   └─ GetDataSourceName() nome da fonte
```

**Lição:** `CancelEnabled` revela que a conversão não é instantânea — vibrar para
bitmap em alta resolução é caro.

### Por que é destrutiva

```
Texto → curvas:
    ├─ perde a string, a fonte, a formatação
    └─ resultado: geometria que parece o texto
    └─ uma vez convertido, não volta a ser editável

Vetor → bitmap:
    ├─ perde a edição ponto a ponto
    └─ resultado: bitmap na camada raster

Contorno → objeto:
    ├─ separa a borda do conteúdo
    └─ passa a ser editável como objeto independente
```

---

## Crop Tool

### Superfície

- Arrastar para definir região de corte
- Enter: aplica o corte (remove tudo fora da região)
- Esc: cancela

### Mecânica

```
CropTool(1 símbolo de UI)

Corte = operação de documento, não de objeto:
    1. Usuário define retângulo
    2. Executa:
       ├─ recalcula origem do documento
       ├─ tiles fora da região são descartados
       └─ objetos com centro fora da região são removidos
    3. Sistema de coordenadas recalculado
```

**Cuidado:** cortar afeta o sistema de coordenadas de todo o documento.
Tiles em disco precisam ser reindexados.

---

## Callout Tool

### Superfície

- Cria box de chamada com texto + linha de líder conectando a um objeto
- Caixa de texto editável, líder com snap ao objeto alvo

### Mecânica

```
CalloutToolCore(64 symbols)

Estrutura do callout:
    ├─ GetCalloutData() → dados do callout
    ├─ GetCalloutText() → texto do balão
    ├─ GetCalloutBox() → caixa (retângulo) do balão
    ├─ GetCalloutLeader() → linha que conecta ao alvo
    ├─ GetTargetAnchor() → âncora no objeto alvo
    ├─ GetNodes() → nós da curva do líder
    ├─ GetAllNodes() → todos os nós (incluindo da caixa)
    └─ GetLinkGroup() → grupo ligado (texto + caixa + líder)
    GetTextJustification() → justificação do texto
    GetDataBindingFields() → campos de bind de dados
    GetSelectedCallouts() → callouts selecionados
```

O callout é um **grupo de três elementos**: caixa, texto, líder.
O líder tem snap ao nó alvo (`GetTargetAnchor`).