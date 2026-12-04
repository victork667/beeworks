# Como o Canvas Funciona

> Guia de referência para desenvolvimento próprio. Linguagem de conceito, sem código
> do produto. Baseado em análise estática dos binários (ver `INDEX.md`).

## 1. A ideia central em uma frase

O canvas é uma **grade de ladrilhos de ~1 MiB**, onde cada ladrilho carrega o próprio
estado (válido, sujo, constante, úmido, desfeito) e o sistema só recalcula ladrilhos
que realmente mudaram.

Tudo o mais — zoom, ferramentas, camadas, simulação de tinta — é consequência dessa
decisão.

## 2. O modelo de dados: banco de imagem em grade

```
Documento (vetorial)                  Superfície (raster)
┌─────────────────────┐               ┌─────────────────────────┐
│ Página              │               │ Banco de imagem          │
│  └─ Camada          │               │  ├─ grade X × Y de tiles │
│      └─ Objeto      │               │  └─ cada tile: 1 MiB     │
│          └─ Nó      │               └─────────────────────────┘
└─────────────────────┘
```

### Hierarquia de objeto (vetorial)

Construtores reais revelam três famílias:

| Família | Papel |
|---|---|
| `WPage` → `WLayer` | organização do documento |
| `WStructuralNode` | nós que **organizam** (grupo, símbolo, offset, placeholder) |
| `WObjectNode` | nós que **são** geometria (curva, bitmap, polígono simétrico) |

Ponto crucial: **objeto não é uma forma com nome**. Uma elipse criada pelo usuário
vira uma coleção de **nós de curva** imediatamente. É por isso que depois de criada
ela pode ser editada ponto por ponto — o formato primitivo não sobrevive à criação,
só a geometria.

### Grade de raster

| Conceito | Comportamento |
|---|---|
| Tamanho do ladrilho | ~1 MiB (~512×512 RGBA) + 120 bytes de controle |
| Quantidade de ladrilhos | dimensionada pela RAM física, piso de 8 tiles |
| Orçamento de memória | fração da RAM, piso de 16 MiB |
| Overflow | ladrilho vai para arquivo temporário (spill) |
| Leitura | I/O sobreposto, fila de 25 operações, drena após 11 pedentes |

**Por que importa:** você não desenha "a imagem". Você desenha num tile. Por isso
um traço numa área pequena de um documento A0 não custa o mesmo que um traço que
atravessa a página inteira.

## 3. Estado por ladrilho (o truque principal)

Cada ladrilho sabe:

| Flag | Significado | Ganho |
|---|---|---|
| `IsConstant` | ladrilho inteiro é uma cor só | guarda **um escalar**, não bitmap |
| `IsAliased` | ladrilho aponta para um original | copy-on-write |
| `IsCacheDirty` | precisa recalcular | evita trabalho repetido |
| `IsUndone` | desfeito | desfazer **por tile**, não global |
| `IsTileWet` | tem tinta úmida | simulação só onde há líquido |
| `IsTileTouched` | recebeu traço | evita simular tile intocado |
| `IsTileFlowed` | já escoou | encerra o cálculo do tile |
| `DiskAddr` | está em disco | RAM liberada |

**Regra prática:** 90% do desempenho vem de pular tiles. Área vazia é constant,
não bitmap; tile não tocado não simula; tile já escoado não recalcula.

## 4. Pipeline de render (vetorial)

```
1. Modelo entrega nós (coordenadas lógicas)
        │
2. Transformação lógica → tela
        │   GetLogicalPoints  vs  GetDisplayPoints
        ▼
3. Rasterização de contorno no device context
        │   RenderOutline, RenderVariableOutline
        ▼
4. Rasterizador compartilhado (biblioteca 2D)
        │
5. Composição no buffer do viewport
        │   ScenePainter: cursor, frames, área suja
        ▼
6. Apresentação
```

Duas ideias importantes:

- **O documento nunca é desenhado "já transformado".** Existe uma camada que traduz
  coordenada. Por isso zoom não altera o modelo.
- **O pintor de viewport não conhece o documento.** Ele recebe superfície e desenha.
  É o modelo que chama o pintor — nunca o contrário.

## 5. Pipeline de pintura (raster com tinta)

```
1. Entrada ponto a ponto (first_point → next_point × N → draw_end)
        │
2. Semente pseudoaleatória define a textura (reproduzível)
        │
3. Simulação por ladrilho (Lattice-Boltzmann)
        │   água / óleo / pigmento, modelos D2Q5 e D2Q9
        ├─ só tiles úmidos e tocados
        └─ tabelas pré-calculadas: viscosidade, absorção, grão, pigmento
        │
4. Difusão pós-camada (sangramento da borda molhada)
        │
5. Camada temporária de aquarela
        │
6. Composição por profundidade
        │   add / subtract / replace / buddy_add
        ▼
7. Secagem (dry) → funde na camada destino
```

### Por que "profundidade" e não "alfa"

Camadas de tinta **não se empilham por transparência simples**. Elas se combinam por
espessura: empastar soma, raspar subtrai. É o que faz tinta parecer ter massa.

## 6. O relevo (volume da tinta)

Existe um **mapa de altura paralelo ao mapa de cor**:

```
mapa de altura ──► normais ──► fontes de luz ──► iluminação por pixel ──► cor final
```

Detalhes que definem a qualidade:

| Aspecto | Escolha |
|---|---|
| Precisão na iluminação | 16 bits por canal, ponto fixo Q12 (1.0 = 4096) |
| Precisão na composição | 32 bits empacotado (4×8) |
| Variantes de código | escalar, SIMD genérico, AVX2 |
| Seleção da variante | **ponteiro de função trocado em runtime** |

**Lição de arquitetura:** trocar função em runtime em vez de `#ifdef` dá um binário
só para todas as CPUs, e mantém o laço quente sem desvio.

## 7. Concorrência: paralelo onde é numérico

| Trabalho | Estratégia | Por quê |
|---|---|---|
| Simulação de tinta | paralela por tile | independência entre tiles |
| Leitura/escrita de tiles | I/O sobreposto, fila curta | não bloquear a interface |
| Separação de canais | single-thread | determinismo de ordem |
| Arrasto de objeto | hierarquia congelada | evita recálculo por pixel de mouse |

## 8. Três caminhos de custo separados

Uma das decisões de projeto mais visíveis:

| Caminho | O que faz | Como evita custo |
|---|---|---|
| Preview | mostra antecipação do traço | caminho de cor separado, mais barato |
| Arrasto | move objeto selecionado | hierarquia congelada durante o drag |
| Resultado final | simulação completa | só no fim do traço |

Ou seja: **preview não é o resultado final desenhado mais rápido — é outro caminho
de código.**

## 9. Ordem de leitura recomendada

1. Modelo de documento e árvore de nós
2. Grade de ladrilhos e flags de estado
3. Pipeline vetorial (nós → pixels)
4. Pipeline de pintura (tinta → profundidade → secagem)
5. Relevo (altura → luz)
6. Ferramentas como plugins (pasta `ferramentas/`)

## 10. Erros comuns ao reimplementar

| Erro | Por que falha |
|---|---|
| Desenhar "a imagem inteira" a cada evento | custo cresce com a área total, não com a mudança |
| Guardar objeto primitivo (elipse) em vez de nós | impede edição ponto a ponto |
| Compilar variantes SIMD com `#ifdef` | obriga builds separados por CPU |
| Usar float no laço de cor | banda de memória e conversão por pixel |
| Empilhar camadas só com alfa | perde o efeito de espessura da tinta |
| Simular tinta em tile não tocado | desperdício dominante |
| Assumir que preview = render rápido | são caminhos diferentes por projeto |
| Pintor de viewport conhecendo o documento | cria ciclo e impede reuso |
