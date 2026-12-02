# Entrega 3 — Esboço Paramétrico & Cotas Inteligentes (SolidWorks / Autodesk Fusion)

**Status:** Especificada / Planejada  
**Objetivo:** Incorporar ao BeeWorks um sistema real de **Esboço Paramétrico 2D e Cotas Dirigidas (*Smart Dimensions*)** inspirado no SolidWorks e Autodesk Fusion — permitindo projetar peças técnicas, encaixes com compensação automática de espessura de chapa e furações concêntricas diretamente no software de laser.

---

## 1. Fluxo do Motor Paramétrico (`bw-cad/src/sketch.rs`)

```mermaid
flowchart LR
    Sketch["Elementos de Esboço (Pontos, Linhas, Círculos, Arcos)"] --> Vars["Variáveis Globais (espessura = 3.0mm)"]
    Sketch --> Cons["Restrições Geométricas + Cotas Inteligentes"]
    Vars -->|Avalia Expressões| Cons
    Cons --> Solver["Solver Levenberg-Marquardt 2D (f64)"]
    Solver -->|Calcula DOF & Atualiza Posições| Sync["Gera Path2D Canônico"]
    Sync -->|Filtra Construção = false| CAM["Motor CAM (bw-cam) Corta/Grava Apenas Geometria Real"]
```

---

## 2. Modelo de Dados do Esboço (`crates/bw-cad/src/sketch.rs`)

Cada entidade paramétrica vinculada a um esboço armazena identificadores estáveis de primitiva e não depende de ordem frágil de array:

- **`SketchPoint`:** `{ id: u64, x: f64, y: f64, fixed: bool }` (variáveis do vetor de estado `q = [x₀, y₀, x₁, y₁, ...]`).
- **`SketchEntity`:**
  - `Line { id, p1: PointId, p2: PointId, construction: bool }`
  - `Circle { id, center: PointId, radius: f64, construction: bool }`
  - `Arc { id, center: PointId, start: PointId, end: PointId, construction: bool }`
- **`SketchVariable`:** `{ name: String, value_mm: f64, description: Option<String> }` (ex.: `espessura = 3.0`, `kerf_encaixe = 0.15`).
- **`Constraint` (Restrições Geométricas e Cotas Dirigidas):**
  - Geométricas: `Coincident(p1, p2)`, `Horizontal(line)`, `Vertical(line)`, `Parallel(l1, l2)`, `Perpendicular(l1, l2)`, `Concentric(c1, c2)`, `Tangent(line, circle)`, `EqualLength(l1, l2)`, `EqualRadius(c1, c2)`, `Midpoint(pt, line)`, `Symmetric(p1, p2, axis_line)`, `Fixed(pt)`.
  - Cotas Dirigidas (*Smart Dimensions*):
    - `DistanceXY { p1, p2, axis: X | Y | Aligned, target_expr: String, value_mm: f64, reference_only: bool }`
    - `RadiusOrDiameter { circle, is_diameter: bool, target_expr: String, value_mm: f64, reference_only: bool }`
    - `Angle { l1, l2, target_expr: String, value_deg: f64, reference_only: bool }`

---

## 3. Motor Matemático: Equações Residuais e Solver Levenberg-Marquardt

Cada restrição `k` define um erro escalar diferenciável `r_k(q) = 0`:

| Restrição | Equação Residual `r(q) = 0` |
| :--- | :--- |
| Coincidente | `x₁ - x₂ = 0`, `y₁ - y₂ = 0` |
| Horizontal | `y₂ - y₁ = 0` |
| Vertical | `x₂ - x₁ = 0` |
| Paralela | `(x₂ - x₁)(y₄ - y₃) - (y₂ - y₁)(x₄ - x₃) = 0` |
| Perpendicular | `(x₂ - x₁)(x₄ - x₃) + (y₂ - y₁)(y₄ - y₃) = 0` |
| Distância Alinhada `d` | `sqrt((x₂ - x₁)² + (y₂ - y₁)²) - d = 0` |
| Tangente (linha e círculo) | `(dist_reta_centro(center, l) - radius) = 0` |
| Ângulo `θ` entre linhas | `sin(ang(l₁, l₂) - θ) = 0` |
| Ponto Médio | `x_p - (x₁ + x₂)/2 = 0`, `y_p - (y₁ + y₂)/2 = 0` |
| Simetria por eixo | `p₁ + p₂` sobre eixo e `(p₂ - p₁) · dir(eixo) = 0` |

### Algoritmo de Resolução (`solve_sketch`)
1. Monta matriz Jacobiana `J` (diferenças finitas centradas ou derivadas analíticas para convergência quadrática).
2. Calcula passo amortecido `(Jᵀ J + λ I) Δq = -Jᵀ r` (eliminando instabilidades quando restrições quase redundantes ocorrem).
3. Itera até `max(|r_k|) < 1e-6 mm` (máximo `60` iterações; tempo típico `< 1 ms` para esboços de até 200 primitivas).
4. **Cálculo de Graus de Liberdade (DOF):** `DOF = num_variáveis - rank(J)` (SVD/QR de `J`) determina o estado do esboço:
   - `DOF > 0` (**Sub-definido**): geometria pode ser arrastada para validar movimento; cor `#38BDF8` (Azul Preview).
   - `DOF == 0` e `max(|r|) < 1e-5` (**Totalmente Definido**): travado com precisão; cor `#2DD4BF` (Teal Pronto).
   - Sistema inconsistente (`max(|r|) > 1e-3` após solver) (**Sobre-definido / Conflito**): destacado em `#F59E0B` (Âmbar Industrial — **zero vermelho**), sugerindo converter a última cota para *Cota de Referência*.

---

## 4. UX no Canvas: Cota Inteligente (`D`) e Construção (`X`)

1. **Ferramenta Cota Inteligente (Tecla `D`):**
   - 1 clique em segmento -> cria cota de comprimento alinhada/H/V conforme posição do cursor ao arrastar o texto da cota.
   - 1 clique em círculo/arco -> cria cota `Ø` ou `R`.
   - 2 cliques (2 pontos, 2 linhas paralelas ou 2 linhas angulares) -> cria distância X/Y/alinhada ou ângulo `°`.
   - **Duplo clique no rótulo numérico no canvas:** abre input inline que aceita fórmulas simples (ex.: `100 / 2`, `espessura + 0.1`, `3 * 12.5`) e recalcula imediatamente o desenho no solver Rust.
2. **Geometria de Construção (Tecla `X`):**
   - Alterna linhas/círculos selecionados para linha traço-ponto `#A3A8B3`.
   - Nunca aparece nas camadas de corte/gravação e é **explicitamente filtrada** antes do `check_document` e `generate_toolpath` no `bw-cam`.
3. **Auto-Inferência ao Desenhar (estilo SolidWorks/Fusion):**
   - Enquanto desenha linha ou retângulo, exibe glifos discretos `[H]`, `[V]`, `[⊥]`, `[◎]` perto do cursor e grava a restrição se o usuário clicar com o glifo ativo.
4. **Tabela de Variáveis Globais (Modal / Docker):**
   - Permite criar parâmetros reutilizáveis (ex.: `mdf = 3.0`, `kerf_slot = 0.15`) e atualizar toda uma caixa com encaixes macho-fêmea editando apenas 1 célula.

---

## 5. Contratos IPC e Integração com CAM

- `create_or_open_sketch`, `add_sketch_constraint`, `add_smart_dimension`, `edit_dimension_expression(dim_id, expr)`, `toggle_construction(entity_ids)`, `upsert_sketch_variable(name, value_mm)`, `solve_and_sync_sketch`.
- Ao sincronizar o esboço, apenas entidades com `construction == false` são convertidas para `Path2D` reais no `Document`, garantindo compatibilidade 100% transparente com o `bw-cam` e exportação SVG/DXF.

---

## 6. Testes Obrigatórios da Entrega 3

1. **`solver_converges_rectangle_with_constraints_and_dimensions`:** 4 pontos + H/V + coincidentes + cota `W=120`, `H=60` convergem com erro `< 1e-6 mm` e `DOF == 0` (relativo à âncora fixa).
2. **`solver_detects_overconstrained_conflict_without_panic`:** adicionar cota conflitante reporta estado `OverConstrained` sem corromper o desenho.
3. **`variable_expression_updates_dependent_dimensions`:** alterar `espessura` de `3.0` para `6.0` recalcula largura de rasgo `espessura - 0.15` de `2.85 mm` para `5.85 mm`.
4. **`construction_geometry_is_excluded_from_cam_toolpath`:** verificar que uma linha de construção dentro de um esboço fechado não gera segmentos em `generate_toolpath` nem disparo de `OpenContourInEngrave`.
5. **`concentric_and_equal_constraints_synchronize_holes`:** alterar diâmetro de um furo propaga o mesmo raio e centro alinhado para os demais furos vinculados.
