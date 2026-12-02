# Entrega 4 — Dockers Corel (`Objetos`, `Alinhar e Distribuir`), Modelagem Avançada, Medição e Arquivo `.bwk`

**Status:** Especificada / Planejada  
**Objetivo:** Completar os painéis encaixáveis (*Dockers*) laterais clássicos do CorelDRAW, ferramentas de produção em lote (Matriz/Array, Modelagem booleana estendida), ferramenta de medição precisa com snap e persistência completa de projeto no formato nativo `.bwk` + exportação `.DXF`/`.SVG`.

---

## 1. Dockers Encaixáveis (`RightDock` com Aba de Docker ou Painel Retrátil)

Seguindo a lateral direita da interface CorelDRAW (faixa de ícones verticais para alternar entre o inspetor LaserSoft e os dockers CAD sem empilhar janelas soltas):

1. **Docker `Objetos` (Gerenciador de Objetos / Árvore):**
   - Árvore hierárquica: `Mesa (Documento) -> Camadas (C00..C15) -> Grupos -> Entidades / Rasters / Esboços`.
   - Controles por linha: clique seleciona no canvas; ícone de **Olho** (visibilidade); ícone de **Cadeado** (impede movimento/edição acidental); duplo clique no nome renomeia; arrastar linha muda a entidade de camada ou grupo.
2. **Docker `Alinhar e Distribuir`:**
   - **Alinhar:** Esquerda (`L`), Centro Horizontal (`C`), Direita (`R`), Topo (`T`), Centro Vertical (`E`), Base (`B`).
   - **Alinhar relativo a:** `Objetos Selecionados`, `Borda da Mesa`, `Centro da Mesa`, `Grade`.
   - **Distribuir uniformemente:** Distribuir Centros H/V, Distribuir Espaçamento Horizontal/Vertical igual entre bordas, e Distribuir dentro da seleção ou por toda a mesa.

---

## 2. Modelagem Avançada, Matriz/Array e Ferramenta Medição (`M`)

### 2.1 Operações Booleanas Estendidas (`bw-cad/src/ops.rs`)
Além de `Weld`, `Trim`, `Intersect` e `Xor` já existentes em `bw-cad`:
- **`FrontMinusBack`:** mantém o objeto superior recortado pelo inferior.
- **`BackMinusFront`:** mantém o objeto inferior recortado pelo superior.
- **`AutoBoundary` (Limite Automático):** gera um contorno externo único envolvendo múltiplos objetos sem destruir os originais (ideal para criar borda de recorte em torno de adesivos/peças).

### 2.2 Matriz / Array em Lote (`array_clone` em `bw-cad` e Modal Dedicado)
Aproveita e expõe na UI a função `bw_cad::array_clone` + extensão circular:
- **Grade Retangular:** `Colunas (X)`, `Linhas (Y)`, `Espaçamento X/Y (mm)`, `Deslocamento Alternado / Tijolo (dislocation_x_mm, dislocation_y_mm)` e preview fantasma em tempo real no canvas antes de confirmar.
- **Matriz Circular (em torno de pivô):** `Quantidade de cópias`, `Raio`, `Ângulo Total (ex.: 360°)` e opção `Rotacionar cópias junto ao centro`.

### 2.3 Contorno / Kerf Interativo (`bw-cad::offset_path`)
- Permite gerar múltiplas cópias concêntricas (`Passo mm` × `Quantidade`) para **Dentro** ou para **Fora** usando `cavalier_contours 0.6` sem alterar o objeto original (ou substituindo quando solicitado).

### 2.4 Ferramenta Medição (`M`)
- Utiliza o **Snap Magnético** (`Nó`, `Centro`, `Ponto Médio`, `Borda`, `Guia`) para capturar 2 pontos `P1` e `P2` e exibir cota temporária flutuante com:
  - Distância euclidiana total `L (mm)`
  - Componentes `ΔX (mm)` e `ΔY (mm)`
  - Ângulo em graus `θ (°)`

---

## 3. Persistência Nativa `.bwk` (JSON Versionado) e Exportação `.DXF`/`.SVG`

### 3.1 Esquema do Arquivo `.bwk` (`schema_version = 1`)
Formato UTF-8 estruturado (extensível sem quebrar projetos antigos):

```json
{
  "schema_version": 1,
  "app_version": "0.1.0",
  "saved_at": "2026-12-01T21:00:00Z",
  "document": { "...": "bw_cad::Document completo (Bézier exato, layers, LayerParams, rasters)" },
  "guides": [{ "id": "g1", "axis": "x", "pos_mm": 120.0 }],
  "sketches": { "...": "Esboços paramétricos, restrições, cotas e variáveis da Entrega 3" },
  "cam_preferences": {
    "inside_first": true,
    "algorithm": "TwoOpt",
    "kerf_mm": 0.2,
    "lead_kind": "Line"
  }
}
```

### 3.2 Exportação `.DXF` e `.SVG`
- **Exportador DXF (`crates/bw-import/src/export_dxf.rs` ou `bw-cad`):** exporta `POLYLINE` / `LWPOLYLINE` fechadas e abertas em milímetros (`$INSUNITS = 4`) mapeando camadas BeeWorks sem perda de escala.
- **Exportador SVG:** aprimoramento de `export_svg_string` preservando grupos `<g id="...">`, camadas e curvas cúbicas `C` nativas em vez de apenas polilinhas achatadas.

---

## 4. Plano de Testes Obrigatórios da Entrega 4

1. **`distribute_spacing_equalizes_gaps_between_entities`:** distribui 3 retângulos garantindo diferença de vãos `< 1e-4 mm`.
2. **`circular_array_places_copies_on_exact_radius`:** verifica distância radial uniforme e rotação incremental de `360 / N` graus.
3. **`bwk_roundtrip_preserves_bezier_layers_guides_and_sketches`:** salva documento completo em `.bwk`, recarrega e compara integralmente nós Bézier, parâmetros de camada, guias e variáveis.
4. **`dxf_export_and_reimport_roundtrip_preserves_dimensions_in_mm`:** exporta retângulo `150 × 80 mm` para DXF e reimporta via `bw-import`, validando dimensões `150.000 × 80.000 mm`.
