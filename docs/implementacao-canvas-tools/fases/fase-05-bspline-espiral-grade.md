# Fase 05 — Primitivas Especiais (`BSpline`, `Espiral A`, `Papel Gráfico G`, `Formas Comuns` & `Impacto`)

> **Pré-requisito:** Fase 04 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Adicionar a ferramenta **`BSpline`**, além de refinar ao padrão Corel as ferramentas de **`Espiral` (`A`)**, **`Papel Gráfico` (`G`)**, **`Formas Comuns`** e **`Impacto`**.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/nodes.rs` & `document.rs` | Editar | `bspline_control_pts_to_path2d`, `EntitySourceMeta::BSpline { control_points, closed, clamped_ends }`, fator contínuo de expansão em `create_spiral`. |
| `beeworks/crates/bw-app/src/state.rs` | Editar | `add_bspline`, `update_bspline_cvs`, extensão pelas extremidades de B-Spline aberta. |
| `beeworks/apps/beeworks-native/src/ui_state.rs`, `toolbar.rs`, `icons.rs` | Editar | Adicionar `ToolKind::BSpline` no flyout de curvas com ícone dedicado. |
| `beeworks/apps/beeworks-native/src/tools/bspline.rs` & `shapes_core.rs` | Criar/Editar | Máquina de estados completa da `BSplineTool` + slider de expansão contínua da Espiral na `PropertyBar`. |

---

## 2. Funcionalidades Entregues para Teste

### 2.1 **`BSpline Tool` (Nova — Curvas Suaves por Pontos de Controle)**
- **Diferença para `Bezier`:** cliques criam **Pontos de Controle (CVs)** ligados por polígono tracejado azul `#38BDF8`, e a curva suave passa tangenciando o polígono (sem passar pelos nós internos).
- **Regras exatas do `re_corel`:**
  - Mínimo **`2` CVs** para curva aberta; mínimo **`3` CVs** + proximidade no 1º ponto para fechar (`Space` fecha se próximo ou adiciona CV).
  - **`V`:** alterna CV *clamped* vs *floating* (ancora na curva ou flutua).
  - **`Backspace`:** remove o último CV lançado em voo.
  - **Segurar Botão Direito + mover durante a criação:** translada todos os CVs já lançados da curva antes de soltar!
  - **`Enter`:** finaliza aberta; **`Esc`:** cancela criação.
  - **Extensão pelas pontas (`IdleSubState`):** clicar exatamente sobre o 1º ou último CV de uma B-Spline aberta selecionada continua adicionando pontos sem criar um objeto novo.
  - **Edição posterior (`BSplineEditState` / `F10`):** mover os CVs recalcula a curva suave em tempo real, com **`Tab`** ciclando CVs e **`Numpad +/-`** adicionando/removendo CV até `Ctrl+Q`.

### 2.2 Refinos de `Espiral` (`A`), `Papel Gráfico` (`G`), `Formas Comuns` & `Impacto`
- **`Espiral` (`A`):** além de Simétrica vs Logarítmica, adicionar slider contínuo **`Fator de Expansão` (`1..100`)** ativo no modo Logarítmica (`EnableExpansion`).
- **`Papel Gráfico` (`G`):** `Ctrl` cria grade quadrada, `Shift` pelo centro; zero linhas duplicadas para corte laser limpo (`create_grid_lines_no_duplicates`).
- **`Formas Comuns` & `Impacto`:** glifos editáveis com alça vermelha? Não — **alça amarela/ciano (regra ZERO VERMELHO!)** e ajuste paramétrico de raios/miolo.

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `bspline_clamped_passes_through_endpoints_and_remains_c2_smooth`, `bspline_extension_from_start_and_end_preserves_order`, `spiral_expansion_factor_changes_radial_growth`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Desenhar uma **`BSpline`**: notar os CVs fora da curva, testar **`Backspace`**, **`V`**, segurar **botão direito para deslocar os CVs em voo**, fechar com **`Space`**, e continuar uma B-Spline aberta clicando na ponta.
  2. Editar os CVs de uma B-Spline no `F10` (`Tab`, `Numpad +/-`) e depois converter com `Ctrl+Q`.
  3. Testar a **Espiral Logarítmica** variando o novo controle contínuo de expansão e **Papel Gráfico (`G`)**.
