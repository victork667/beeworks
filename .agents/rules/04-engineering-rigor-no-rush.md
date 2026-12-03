---
trigger: always_on
---
# Regras de Rigor Arquitetural, Profundidade e Zero Pressa

## 1. Qualidade Acima de Velocidade ("Nada Feito Pelas Coxas")
- **Não existe pressa para encerrar uma fase.** É estritamente proibido acelerar entregas sacrificando arquitetura, acabamento visual, precisão geométrica ou tratamento de casos de borda.
- Se uma fase exigir refatoração estrutural cuidadosa antes de adicionar código novo, faça a refatoração primeiro com calma e método — **jamais empilhe *gambiarras*, remendos rápidos ou código duplicado**.

## 2. Desenho Estruturado Antes da Implementação
- Antes de escrever código em qualquer fase (`01` → `12`):
  1. Revisar por completo o caderno da fase em [`docs/implementacao-canvas-tools/fases/`](../../docs/implementacao-canvas-tools/README.md) e as referências aplicáveis em `docs/tools/` e `re_software/` (sempre *clean-room* em Rust).
  2. Projetar previamente tipos, traits, assinaturas, invariantes numéricas (`f64`), estados e fluxo de Undo atômico mantendo fronteiras limpas entre `bw-cad` (geometria pura), `bw-cam` (CAM/protocolo), `bw-app` (casos de uso/histórico) e `beeworks-native/src/tools/` (canvas/UI).
  3. Manter funções pequenas, coesas e bem documentadas, com `docstrings` nos novos módulos/tipos públicos e sem lógica duplicada.

## 3. Robustez, Precisão e Zero Dívida Técnica Oculta
- **Zero pânicos no caminho do usuário:** proibido introduzir `.unwrap()` ou `.expect()` sobre entradas de mouse, parâmetros de UI, seleções vazias, índices de nós ou arquivos importados; validar e tratar casos degenerados explicitamente (segmentos de comprimento zero, contornos abertos, seleções mistas, valores limite).
- **Zero atalhos invisíveis:** proibido deixar `TODO`s estruturais não tratados, controles de UI falsos sem efeito real, ou suprimir/relaxar avisos de compilador e Clippy.
- **Acabamento visual e ergonômico:** cada interação deve cuidar de cursores contextuais, snap magnético, alças precisas, feedback numérico ao vivo (HUD), consistência de atalhos e respeito absoluto à paleta **ZERO VERMELHO**.

## 4. Revisão Crítica Antes de Liberar Cada Fase para Teste
- Antes de compilar o executável para o teste prático do usuário:
  1. Reavaliar o diff completo buscando duplicação, acoplamento excessivo, casos de borda descobertos e aderência 100% à ergonomia esperada.
  2. Garantir testes unitários e de regressão bem pensados (nominal + borda/erro) em todas as crates tocadas.
  3. Aprovar integralmente [`verify.ps1`](../../beeworks/scripts/verify.ps1) com 0 erros/warnings e gerar `beeworks-native.exe` em `release` sem pressa, pronto para uso real.
