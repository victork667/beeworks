# Documentação de Arquitetura — Guia de Desenvolvimento

Material para quem vai **implementar algo com o mesmo desenho de arquitetura**.
Linguagem de conceito e de projeto. Sem código do produto.

## Comece por aqui

| Ordem | Arquivo | Assunto |
|---|---|---|
| 1 | [`00-como-o-canvas-funciona.md`](00-como-o-canvas-funciona.md) | modelo de grade, estados por tile, pipelines, relevo, erros comuns |
| 2 | [`ferramentas/00-indice.md`](ferramentas/00-indice.md) | como uma ferramenta funciona + tabela das 66 |
| 3 | Arquivo da família da ferramenta que te interessa | detalhe de cada uma |

## As quatro ideias que sustentam o sistema

### 1. Grade de ladrilhos com estado próprio
Cada tile de ~1 MiB sabe se está sujo, constante, aliado, úmido ou desfeito.
O sistema só recalcula o que mudou. **Maior ganho de desempenho do projeto.**

### 2. Forma é geometria, não primitivo
Criar uma elipse gera nós de curva imediatamente. Por isso ela pode ser editada
ponto a ponto. Nunca guarde o "tipo" como fonte de verdade.

### 3. Ferramenta é plugin com contexto injetado
Não há estado global. A ferramenta recebe documento, vista, transação, zoom e status.
O mesmo código roda em produtos diferentes.

### 4. Efeito guarda receita, não destrói original
Sombra, blend, envelope e distorção guardam parâmetros reexecutáveis. Remover é
desfazer a receita, não reconstruir o objeto.

## Mapa das pastas

```
docs/
├─ 00-como-o-canvas-funciona.md      ← comece aqui
└─ ferramentas/
   ├─ 00-indice.md                   ← tabela das 66 + modelo comum
   ├─ 01-selecao-e-visao.md          Pick, Zoom/Pan
   ├─ 02-formas-geometricas.md       Ellipse, Rect, Polygon, Spiral, Graph Paper…
   ├─ 03-curvas-e-nos.md             Bezier, FreeHand, Pen, Node Edit, Eraser…
   ├─ 04-pintura-artistica.md        Painter, Artistic Media, Variable Outline
   ├─ 05-preenchimento-e-contorno.md Fill, Mesh Fill, Outline, Transparency
   ├─ 06-efeitos.md                  Shadow, Extrude, Envelope, Blend, Bevel…
   ├─ 07-objetos-e-texto.md          Text, Table, Symbol, Styles, Convert To, Crop
   └─ 08-navegacao-e-infra.md        Zoom/Pan em detalhe, fábrica, serviços

notes/                                ← notas técnicas originais (mais densas)
```

## Navegação rápida por pergunta

| Sua pergunta | Vá para |
|---|---|
| "Como faço o desenho não travar ao arrastar?" | `00-como-o-canvas-funciona.md` §3 e §8 |
| "Como simulo tinta úmida?" | `00-...` §5 e `ferramentas/04-pintura-artistica.md` |
| "Como a tinta ganha volume?" | `00-...` §6 (heightmap + luz) |
| "Por que formas viram curvas?" | `ferramentas/02-formas-geometricas.md` |
| "Como implemento desfazer?" | `00-...` §3 flag `IsUndone` por tile |
| "Como adiciono uma ferramenta?" | `ferramentas/00-indice.md` + `08-navegacao-e-infra.md` |
| "Como funciona o snap?" | `ferramentas/08-navegacao-e-infra.md` (restrição como objeto) |
| "Como faço um gradiente local?" | `ferramentas/05-preenchimento-e-contorno.md` (malha) |
| "Como removo um efeito sem estragar o objeto?" | `ferramentas/06-efeitos.md` |
| "Como zoom sem perder precisão?" | `ferramentas/08-navegacao-e-infra.md` |

## Regras de nomenclatura destes arquivos

Estes arquivos usam **apelidos genéricos** para os módulos. O mapeamento entre apelido
e arquivo real fica apenas em `../notes/00-glossario-modulos.md`, para manter este
material independente de produto.

## O que ainda não está documentado

Estas lacunas são reais, não esquecimento:

| Lacuna | Por quê |
|---|---|
| Tamanho exato do tile (512×512 é inferência) | só o total de ~1 MiB é provado |
| Número de estados de cada máquina de estados | exigiria descompilação da ferramenta |
| Significado de cada bit de `FilterCapability` | não mapeado no binário |
| Formato dos blocos persistidos pela camada RIFF | não decompilado ainda |

O código-fonte do produto é fechado; tudo aqui vem de símbolos exportados, imports e
descompilação estática. Quando uma afirmação é inferência, está marcada como tal.
