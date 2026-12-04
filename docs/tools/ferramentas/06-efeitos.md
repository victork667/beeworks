# Ferramentas de Efeitos — Superfície e Mecânica

## Modelo comum a todos os efeitos

```
Objeto original (geometria intacta)
    │
    ├─ Efeito adicionado
    │   ├─ AddEffectsToTree(objeto, efeito)
    │   ├─ CreateTreeItem → cria o nó do efeito na árvore
    │   └─ ApplyEffect → aplica a transformação

    ├─ Parâmetros:
    │   ├─ serializáveis (Deserialize → lê, ConvertStyleToVersion → compatibilidade)
    │   └─ visíveis (ChangeVisibility → toggle)

    ├─ Remoção:
    │   └─ DeleteEffect / DeleteSelectedEffects → volta ao original

    └─ Edição:
        ├─ DoesSupportImageType() → se aceita imagem como entrada
        ├─ GetApplyOrDeleteEffect() → comando toggle
        └─ DrawLite() → preview mais rápido
```

**Regra:** nenhum efeito destrói o original. O objeto guarda uma lista de receitas
aplicadas em ordem.

---

## Drop Shadow Tool

### Superfície

- Aplica sombra projetada ao objeto
- Parâmetros: deslocamento (X,Y), suavidade (feather), direção da suavização,
  opacidade, modo de composição (multiply, screen…)
- Alça azul: arrastar reposiciona a sombra em relação ao objeto

### Mecânica — 111 símbolos de comportamento

```
DropShadowTool(111 symbols)

1. Aplicação:
   ├─ GetDropShadowROP() → operação de composição
   │   ├─ multiply → sombra escurece
   │   ├─ screen → clareia
   │   └─ normal → alfa simples
   │
   ├─ GetFeather() → raio de desfoque
   │                  (quanto maior, mais suave a borda)
   ├─ GetFeatherDirection() → direção:
   │   ├─ inward  → desfoque para dentro
   │   ├─ outward → desfoque para fora
   │   └─ average → desfoque nos dois lados
   │
   ├─ GetFade() → taxa de fade (a sombra se esvai com a distância)
   │
   └─ GetDropShadowParams() → parâmetros completos

2. Gestão:
   ├─ GetDropShadowToolEnable() → habilitado?
   ├─ GetClearEnable() → botão "limpar sombra" habilitado?
   ├─ GetCopyEnable() → botão "copiar sombra" habilitado?
   └─ GetCurrentOperation() → operação corrente (move, edita, cria)

3. Composição:
   objeto              sombra (máscara com feather + deslocamento)
   └─ composição: sombra_executada = blur(objeto, feather)
                  posição = objeto.pos + deslocamento
                  cor = preto/definida * opacidade
                  resultado = compõe por baixo do objeto
```

### Alça de sombra

A alça azul que você arrasta não move o objeto — move o **deslocamento da sombra**.
Quando você solta, `GetDropShadowParams` é atualizado com a nova posição.

---

## Extrude Tool

### Superfície

- Aplica profundidade 3D à forma 2D: extrusão, bisel frontal/traseiro, rotação
- Painel: profundidade, cor das faces, iluminação, bisel

### Mecânica — 95 símbolos

```
ExtrudeTool(95 symbols)

1. Sistema de propriedades dinâmico:
   ├─ GetDispatchMap() → mapa de dispatch (que propriedade tem que tipo)
   ├─ GetFloatProperty(nome) → float
   ├─ GetDWordProperty(nome) → dword
   ├─ Get3FloatProperty(nome) → (x,y,z)
   ├─ Get3WordProperty(nome) → 3 shorts
   ├─ Get8FloatProperty(nome) → 8 floats (matriz 2×4?)
   └─ GetTextProperty(nome) → string

   O mapa de dispatch liga a propriedade (ex: "profundidade") ao tipo e ao getter.
   Isso é um sistema genérico — permite adicionar propriedades sem recompilar.

2. Renderização:
   ├─ GetRenderedImage() → imagem renderizada da extrusão
   │   (rasteriza o volume 3D num bitmap temporário)
   ├─ GetTempFileResource() → recurso de arquivo temporário
   │   (a imagem renderizada pode ir para disco se for grande)
   └─ GetpptRtnCenter() → centro de rotação
```

### Como extrusão é renderizada (pipeline)

```
1. Geometria 2D é extrudada → volume 3D (prisma com profundidade D)
2. Volume é girado (se usuário rotacionou)
3. Volume é rasterizado → bitmap 2D
4. Bitmap é composto no lugar do objeto original
```

**A extrusão não gera malha 3D editável.** Gera um bitmap.
É por isso que `GetRenderedImage` e `GetTempFileResource` existem: a imagem
renderizada pode ser grande e ir para arquivo temporário.

---

## Envelope / Perspective Tool (EnvPersp)

### Superfície

- Caixa com 8 alças nas bordas do objeto
- Arrastar uma alça deforma o objeto

### Mecânica — a mais barata do sistema

```
EnvPerspTool (2 símbolos de núcleo)

A deformação é puramente matricial:
    ├─ GetMatrix() → matriz de transformação { a, b, c, d, tx, ty }
    └─ GetPerspWork() → parâmetro de perspectiva
```

A matriz é aplicada na renderização. A geometria do objeto não é alterada.
É por isso que "desfazer envelope" é instantâneo: a matriz some e o objeto volta.

---

## Contour Tool

### Superfície

- Gera contornos concêntricos para dentro/fora do objeto
- Parâmetros: número de passos, distância entre contornos, cor da borda

### Mecânica

```
ContourTool(16 symbols)

1. GetProperty → propriedade do contorno (nome genérico)
2. O núcleo do contorno não está na ferramenta, está na geometria:
   └─ WContourData → dados do contorno
   └─ GetContourPath() → gera os N contornos
```

### Geração de contornos

```
Para cada passo i = 1..N:
    distância = i * passo
    curva_i = deslocar(original, para_dentro_ou_fora, distância)
    └─ operação: move cada nó perpendicularmente à curva
    └─ canto: estende ou corta conforme o ângulo
```

---

## Blend Tool

### Superfície

- Selecione dois objetos, aplique blend
- Parâmetros: número de passos, aceleração de forma/cor, rotação, alinhamento a caminho
- Resultado: grupo de N formas intermediárias

### Mecânica — 188 símbolos de comportamento (a mais complexa)

```
BlendToolCore(188 symbols)

1. Tipo do blend:
   ├─ GetActiveBlendType() / GetBlendType() → tipo (simples, ao longo de caminho)
   ├─ GetBlendOnPath() → está num caminho?
   └─ GetBlendGroupObject() → resultado é agrupado?

2. Cor:
   ├─ GetActiveBlendColorType() / GetBlendColorType() → RGB, CMYK, etc
   ├─ GetColorAcceleration() → aceleração da cor (não linear)
   └─ GetColorAccelerationEnable() → habilitada?

3. Rotação:
   ├─ GetActiveBlendRotationAxis() / GetBlendRotationAxis() → eixo
   └─ GetActiveNumOfRotation() → quantas rotações completas entre A e B

4. Espaçamento:
   ├─ GetDistanceEnable() → espaçamento fixo entre passos?
   └─ GetAccelerateSize() / GetAccelerateSizeChecked() → aceleração de tamanho

5. Gestão:
   ├─ GetBlendSelected() → o blend está ativo/vivo?
   ├─ GetBlendClearEnable() → limpar blend?
   ├─ GetBlendCopyEnable() → copiar blend?
   └─ GetBlendClearEnable() → habilitado para limpar?

6. Policies:
   ├─ GetActiveBlendType() → tipo selecionado na UI
   └─ WBlendObjectPolicy → o que pode ser editado
   └─ WBlendSelectionPolicy → validação de seleção
   └─ WBlendPreferencePolicy → padrões
```

### O que é interpolação vivo

`BlendSelected` e `BlendGroupObject` revelam que o blend é **vivo**:
se o objeto A ou B mudar (cor, posição, forma), o blend se recalcula sozinho.

```
Blend vivo:
    ├─ guarda referências aos objetos A e B
    ├─ registra callback de mudança
    └─ quando A ou B mudam, recalcula os passos do blend
```

### Algoritmo do blend

```
Dados:
    objeto_A, objeto_B
    N passos
    aceleração_cor = f(t)
    aceleração_forma = g(t)

Para i = 1..N:
    t = i / (N+1)
    pos_i = lerp(pos_A, pos_B, g(t))
    cor_i = lerp(cor_A, cor_B, f(t))
    forma_i = interpola_nós(nós_A, nós_B, t)
        ├─ precisa que nós_A e nós_B tenham a mesma contagem
        └─ se não: normaliza inserindo nós extras

Resultado: objeto_grupo com N objetos interpolados
```

**Problema conhecido:** se A e B têm contagens de nós diferentes, o blend precisa
inserir nós extras para igualar — isso muda a forma visível de A e B mesmo sem
editar os originais.

---

## Bevel Tool

### Superfície

- Aplica bisel (chanfro 3D) nas bordas do objeto
- Parâmetros: profundidade, ângulo, suavidade

### Mecânica

```
BevelToolCore(9 symbols)

O bisel usa o sistema de relevo (heightmap + luz):
    ├─ GetBevelData() → dados do bisel
    ├─ bevel_profile → perfil da borda (arredondado, chanfrado, etc)
    ├─ mapa de altura: borda do objeto + perfil
    └─ iluminação: CEmap::compute_normals + CEmap::emap_compute_lighting
```

**Lição:** bisel não é geometria nova. É o mesmo pipeline de heightmap que a
tinta usa. O efeito "3D" é na verdade **relevo por iluminação**, não malha real.

---

## Distortion Tool

### Superfície

- Arrasta a borda do objeto para distorcer
- Tipos: push/pull (empurra/puxa), zipper (zíper/ondulação), twister (torção)
- Parâmetros: amplitude, ângulo, centro, adicionar presets

### Mecânica — 112 símbolos de comportamento

```
DistortionTool(112 symbols)

1. Tipo:
   ├─ GetActiveDistortionType() → push, pull, zipper, twister
   └─ GetCurrentOperation() → operação atual

2. Campo de deslocamento:
   ├─ GetAmplitude() → intensidade
   │   GetAmplitudeMinValue() / MaxValue() → limites
   ├─ GetAngle() → ângulo principal
   │   GetAngleDirection() → direção (sentido horário/anti-horário)
   │   GetAdditionalDegrees() → graus extras
   ├─ GetCenterPt() → centro do efeito
   │   GetCenterDistortionEnable() → centro móvel habilitado?
   │   GetCalcCentreOfSelection() → calcula centro a partir da seleção
   │   GetCentreUseFlag() → flag

3. Presets:
   ├─ GetAddNew() → adicionar preset
   ├─ GetAddNewEnable() → habilitado?
   ├─ GetAddPresetEnable() → aplicar preset existente?
```

### Como cada tipo funciona

```
Padrão de distorção:
    posição_final = posição_original + deslocamento

Push:  deslocamento = amplitude * (direção_do_centro_para_ponto)
Pull:  deslocamento = amplitude * (direção_do_ponto_para_centro)
       └─ ambos: intensidade decai com a distância (falloff)

Zipper: deslocamento = amplitude * sin(frequência * ângulo_ao_redor_do_centro + fase)
        └─ forma de onda senoidal ao redor do contorno

Twister: deslocamento = ângulo_torção * distância_do_centro
         └─ rotação proporcional à distância
```

---

## Symmetry Tool

### Superfície

- Escolha um eixo de simetria
- Desenhe de um lado, o outro lado replica espelhado em tempo real

### Mecânica

```
SymmetryToolCore(4 symbols)

Simetria é replicação com transformação matricial:
    1. Define eixo de simetria (parâmetro do objeto)
    2. Para cada traço/ponto adicionado de um lado:
       └─ replica do outro lado com matriz de reflexão
    3. As réplicas são objetos filhos do objeto de simetria
```

**Nota:** simetria não é um pincel. É um **modo de criação** que, se você já tem
transformação matricial e pattern, é só configuração.

---

## Live Shape Tool

### Superfície

- Formas que mantêm parâmetros editáveis depois de criadas
- Cantos arredondados, ângulos ajustáveis sem virar curva

### Mecânica

```
LiveShapeToolCore(1 símbolo) — a mais enxuta de todas.

O estado editável vive no dado do objeto:
    ├─ a forma guarda parâmetros (raio de canto, ângulos)
    ├─ a geometria deriva-se dos parâmetros
    └─ editar parâmetro → geometria é recalculada
```

A ferramenta é mínima porque a lógica de "viver editável" está no **tipo de dado
do objeto**, não na ferramenta.

---

## Tabela: custo de cada efeito

| Efeito | Símbolos | O que diz o número |
|---|---|---|
| Envelope | 2 | operação mais barata (matriz) |
| Symmetry | 4 | transformação + pattern |
| Bevel | 9 | usa heightmap existente |
| Contour | 16 | núcleo na geometria |
| Transparency | 20 | propriedade de composição |
| Live Shape | 1 | estado no objeto |
| **Blend** | **188** | **a mais complexa: interpolação viva** |
| Drop Shadow | 111 | muitas opções de suavização |
| Distortion | 112 | 3 tipos com parâmetros |
| Extrude | 95 | propriedades dinâmicas |