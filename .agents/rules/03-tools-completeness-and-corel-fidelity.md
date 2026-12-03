---
trigger: always_on
---
# Regras de Qualidade, Completude das Ferramentas e Fidelidade CorelDRAW

## 1. Proibição Absoluta de Ferramentas "Enxutas" ou Incompletas
- É **estritamente proibido** entregar ferramentas resumidas, versões mínimas, *stubs*, botões decorativos ou implementações parciais sob a desculpa de "completar depois".
- Cada ferramenta adicionada ou refatorada no BeeWorks deve ser **completa, bem desenvolvida e fiel à ergonomia clássica do CorelDRAW**, tomando como referência conceitual [`docs/tools/`](../../docs/tools/INDEX.md), [`docs/implementacao-canvas-tools/`](../../docs/implementacao-canvas-tools/README.md) e as especificações verificadas de `re_software/re_corel` (sempre em reescrita *clean-room* em Rust, **nunca** copiando código proprietário).

## 2. Checklist Obrigatório de Completude (Os 7 Pilares por Ferramenta)
Nenhuma ferramenta pode ser dada como concluída sem cumprir integralmente os 7 itens abaixo:
1. **Máquina de Estados Completa (`Idle → Hover → Drag/Active → Commit/Cancel`):**
   - Limiar anti-arrasto acidental (`StartDragDistance`), cursores contextuais dinâmicos, cancelamento limpo via `Esc` (ou finalização segura quando o padrão da ferramenta exigir, como `Pen`) e suporte a `SaveExitAndReturnState` / `AutoPan`.
2. **Modificadores, Mouse e Atalhos Corel Completos:**
   - Todos os modificadores aplicáveis (`Shift`, `Ctrl`, `Alt`, botão direito em voo durante *marquee* ou arrasto, `Space`, `Numpad +`, `Tab`, `Backspace`, duplo clique contextual) e atalho de teclado próprio registrados no `ToolManager`.
3. **Performance 60 FPS e Undo Atômico:**
   - Prévia congelada/transitória durante `mouseMove` usando `FlattenCacheEntry` / geometria fantasma (sem mutar `Document` quadro a quadro), com **exatamente 1 checkpoint** no `CommandHistory` ao confirmar.
4. **Manipulação Direta no Canvas + Snap Magnético + HUD:**
   - Além dos campos numéricos, toda ferramenta que possua alças visuais no Corel (pivô, 4 cantos, alça azul de arco/setor, pontos de controle CVs, nós de largura, extensão de cota, eixo de simetria/contorno) deve oferecer manipulação direta no canvas com `AnchorManager` (`Snap`) e HUD flutuante ao lado do cursor.
5. **`PropertyBar` & `ToolDataSource` / `PartialDataSource` Completos:**
   - Todos os parâmetros esperados da ferramenta acessíveis na Barra de Propriedades, com validação de limites mínimos/máximos, suporte a edição posterior paramétrica quando aplicável (até `Ctrl+Q`) e exibição de **`"—"`** quando seleções múltiplas tiverem valores divergentes.
6. **Arquitetura Modular & Identidade Visual ZERO VERMELHO:**
   - Cada família/ferramenta deve viver modularizada em `beeworks-native/src/tools/` (evitando inflar `canvas.rs`), seguindo estritamente a paleta escura oficial (**ZERO tons de vermelho**: `#F5B800`, `#FFD038`, `#38BDF8`, `#2DD4BF`, `#F59E0B`).
7. **Segurança para Laser (`bw-cam`) & Verificação Obrigatória:**
   - Geometria vetorial gerada sem linhas duplicadas nem contornos acidentalmente abertos quando fecháveis; testes unitários offline cobrindo fluxo nominal e casos de borda; [`verify.ps1`](../../beeworks/scripts/verify.ps1) aprovado com 0 erros/warnings e `beeworks-native.exe` compilado em `release`.

## 3. Disciplina de Execução por Fases (`Fase 01` → `Fase 12`)
- Seguir a ordem definida em [`docs/implementacao-canvas-tools/04-plano-de-fases-e-criterios-de-aceite.md`](../../docs/implementacao-canvas-tools/04-plano-de-fases-e-criterios-de-aceite.md):
  1. **`Fase 01` primeiro:** deixar Canvas + `Zoom/Pan` + `Pick Tool` + Réguas/Guias/Snap idênticos ao CorelDRAW.
  2. **`Fases 02–11` incrementais:** implementar um pequeno grupo de ferramentas **100% completas** por vez, gerar `beeworks-native.exe` em release e aguardar o teste prático e aprovação do usuário antes de iniciar a fase seguinte.
  3. **`Fase 12` por último:** correções de protocolo `PhSoft`, compilador `WorkProcess`, CAM Raster/Backlash/Pequenos Círculos e UI de máquina do `LaserSoft`.
- **Nunca pular fases, nunca misturar escopo de fases futuras sem terminar a atual** e manter `re_software/`, `LaserSoft-V7.22.20/` e `id-visual/` estritamente **somente leitura**.
