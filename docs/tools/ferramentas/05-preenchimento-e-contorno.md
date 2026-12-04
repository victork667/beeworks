# Ferramentas de Preenchimento e Contorno — Superfície e Mecânica

## Fill Tool

### Superfície

- Clique num objeto fechado: preenche com a cor/estilo ativo
- Painel: cor sólida, gradiente linear, gradiente radial, padrão, textura, hachura
- Alça gradiente: arrastar reposiciona os pontos de parada
- Paleta de cores: clique aplica cor ao preenchimento ativo
- Seletor de cor: HSV/RGB/CMYK com código de cor

### Mecânica

Fill ToolCore (288 símbolos de comportamento) é o sistema mais rico em parâmetros.
O fluxo de aplicação é:

```
1. Usuário escolhe estilo/parâmetro no painel
   ├─ WFillSelectionPolicy → valida se a seleção aceita aquele preenchimento
   │
2. GetDataContext() → contexto de dados (qual objeto, qual view)
3. GetCategory() → categoria do preenchimento (sólido, gradiente, etc)
4. GetActiveColorContext() → contexto de cor ativo (monitor calibrado?)
5. GetActiveStyleSheet() → folha de estilo ativa

6. Usuário ajusta parâmetros:
   ├─ cor: GetFillBitmapAndColor() → lê cor/bitmap atuais
   ├─ gradiente: paradas de cor + ângulo + centro
   └─ hachura: GetHatchSpacing() → espaçamento da trama

7. GetColorPickerCommandMap() → dispara o comando apropriado para o tipo
   ├─ cor sólida → comando "aplicar cor"
   ├─ gradiente → comando "aplicar gradiente"
   └─ textura → comando "aplicar textura"
```

O `GetColorPickerCommandMap` prova que cada clique na paleta **não escreve direto
no objeto**. Ele ativa um comando que decide o que fazer baseado no contexto:

```
clique na cor vermelha:
  ├─ se ferramenta Fill ativa → preenche selecionados com vermelho
  ├─ se ferramenta Outline ativa → aplica contorno vermelho
  └─ se caixa de diálogo de preenchimento aberta → altera cor do gradiente
```

### O que 288 símbolos significam

Muitos símbolos vêm do fato de Fill Tool tratar **5 tipos diferentes de
preenchimento** (sólido, gradiente linear, gradiente radial, padrão, textura,
hachura), cada um com parâmetros de usuário extensos.

Para o desenvolvedor: sólido é trivial. Gradiente é 2+ paradas de cor.
Textura é bitmap repetido via coordenadas UV. Hachura é geometria de linha
paralela. **Cada um tem DataSource, Policy e PrefsWrapper separados.**

---

## Mesh Fill Tool

### Superfície

- Clique para adicionar pontos de cor à malha dentro do objeto
- Arrastar um ponto movimenta a cor com ele
- Cores interpolam suavemente entre pontos
- Pode adicionar/remover pontos, mudar cor individual

### Mecânica — como a malha funciona

133 símbolos no MeshFillToolCore:

```
1. Cria: UDI_MESHOBJECTDATA → estrutura de dados da malha
         CreateMesh() → inicializa grade de vértices

2. Estrutura:
   ├─ grade N×M de vértices (u, v)
   │   ├─ cada vértice: posição (x,y) + cor (r,g,b,a)
   │   └─ GetNonGridNodeUVs() → vértices fora da grade regular
   │                              significa que a malha é deformável
   ├─ UDI_POLYCURVE → curva que envolve a malha (contorno do objeto)
   ├─ GetTransformedMesh() → malha com transformação aplicada
   └─ AssignData() → atribui dados a um vértice

3. Edição:
   ├─ SetNodes() → reaplica nós na geometria
   ├─ GetAllNodesColors() → todas as cores (para serializar)
   ├─ GetEnabledNodesColors() → cores dos vértices habilitados
   ├─ GetEnabledNodesOpacity() → opacidade deles
   └─ ApplyChanges() → atualiza visual

4. Renderização:
   ├─ interpolação bilinear entre 4 vértices vizinhos
   └─ cores flutuam suavemente sem linhas visíveis entre patches
```

### Gradiente normal vs. malha

```
Gradiente linear:
  2+ paradas
  cor(px) = interpolação unidimensional ao longo de um eixo
  escala: global

Malha:
  N×M vértices
  cor(px) = interpolação bidimensional (4 vizinhos)
  escala: local (cada região da malha tem cor independente)
```

A malha é o que permite luz localizada: um rosto pode ter bochecha rosada e
testa clara sem afetar o resto.

---

## Outline Tool

### Superfície

- Espessura: slider + valor numérico
- Tipo de linha: sólida, tracejada, pontilhada, com espaçamento ajustável
- Setas: esquerda, direita, dupla, catálogo de estilos
- Canto: reto, arredondado, chanfrado
- Alça de canto: arrastar ajusta o arredondamento do traço

### Mecânica — 165 símbolos de comportamento

O Outline é o **segundo maior sistema de propriedades**:

```
Seleciona objeto → abre painel Outline:

1. GetOutlineHandle() → alça visual do contorno (para arrasto)
2. GetOutlineFlyoutPresetList() → lista de presets (0,1pt, 2pt, 0,5mm, etc)
   GetOutlineFlyoutPreset() → preset ativo
3. GetPatternWidth() → espessura atual (não ambígua)
   GetPatternWidthBlank() → "—" se seleção mista
   GetPatternWidthEnable() → true se campo habilitado
   GetPatternWidthMaxValue() / MinValue() → limites

4. GetLinePatternType() → tipo (sólida, tracejada…)
   GetLinePatternTypeBlank() → "—" se misto
   GetLinePatternEnable() → habilitado?
   GetActiveLinePatternType() → ativo

5. GetPatternLength() → comprimento do padrão (espaço entre traços)
   GetPatternLengthMaxValue() / MinValue() → limites
   GetPatternLengthAmbiguous() → "—" se misto

6. GetPatternStyle() → estilo de canto (reto, redondo, chanfrado)

7. Setas:
   GetArrowDefined() → há seta?
   GetArrowLeft() / GetArrowRight() → seta de cada ponta
   GetArrowDouble() / GetArrowDoubleList() → dupla
   GetArrowheadTooltip() → descrição no hover
   GetArrowDoubleAmbiguous() / GetArrowLeftAmbiguous() → misto

8. GetItemsFamilyState() → estado da família (seta + linha combinados)
   GetGeneratedUniqueItem() → item criado pelo contorno

9. Aplica via comando:
   GetColorPickerCommandMap() → dispara aplicação da cor ao contorno
```

### Como a seta é aplicada

```
Não é "desenho colado na ponta".
A seta é uma propriedade do contorno:
    ┌─ GetArrowLeft() = "Arrow13"
    │  Armazena o nome do estilo, não a geometria da seta.
    │
    └─ Quando renderiza:
       └─ COUTL_OutlineShape() com parâmetro de seta
         └─ geometria da seta é desenhada como extensão do caminho
```

**Consequência:** se você move a curva, a seta acompanha (não fica flutuando).

---

## Transparency Tool

### Superfície

- Opacidade uniforme: slider
- Gradiente de transparência: linear/radial, como preenchimento
- Padrão de transparência: bitmap/textura como máscara

### Mecânica

20 símbolos (= ferramenta mais simples do sistema).

```
Transparência é um dado de composição, não de geometria:
    ┌─ GetFillType() → uniforme, gradiente, textura
    ├─ valor: 0.0 (invisível) a 1.0 (opaco)
    └─ composição: cada tile combina com o debaixo usando:
       alpha_destino = alpha_fonte * alpha_transparencia + alpha_destino * (1 - alpha_transparencia)
```

---

## Eyedropper Tool

### Superfície

- Clique num pixel da tela: copia a cor daquele ponto
- Clique num objeto: copia o preenchimento + contorno + efeitos
- Depois da captura: clique noutro objeto para aplicar

### Mecânica

```
EyedropperToolCore(11 símbolos)

1º clique (captura):
    ├─ lê pixel na posição (método do canvas)
    ├─ guarda cor / estilo capturado
    └─ estado = CAPTURADO

2º clique (aplicação):
    ├─ verifica se objeto clicado aceita preenchimento
    ├─ aplica valor capturado no objeto
    └─ estado = OCIOSO (ou CAPTURADO de novo, se Shift ativo)
```