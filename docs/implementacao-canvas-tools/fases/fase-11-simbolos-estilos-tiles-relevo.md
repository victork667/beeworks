# Fase 11 — Símbolos, Estilos, `RasterTileBank` & Gravação 2.5D/Relevo (`Symbol`, `Styles`, `Bevel`, `DropShadow`, `RasterStudio`)

> **Pré-requisito:** Fase 10 aprovada nos seus testes no `beeworks-native.exe`.
> **Objetivo:** Fechar o ecossistema Corel no BeeWorks com **Símbolos sincronizados**, **Folhas de Estilo**, o motor de **ladrilhos raster (`512×512` / `~1 MiB` com Undo por tile)** e geração de **mapas de altura 2.5D (`Bevel` / `DropShadow`)** + preparo rápido de imagens para gravação laser.

---

## 1. Escopo Exato de Arquivos

| Arquivo | Ação | O que muda |
|---|---|---|
| `beeworks/crates/bw-cad/src/raster_tiles.rs` | Criar | `RasterTileBank` (`512×512` RGBA, `Constant`/`Aliased` CoW/`Spilled`, Undo granular por tile) + filtros locais (`gaussian_blur`, `spot_heal`, recorte, máscara de fundo). |
| `beeworks/crates/bw-cad/src/effects.rs` | Editar | `generate_bevel_heightmap` (SDF interno em tons de cinza `0..255` p/ gravação 3D) e `generate_drop_shadow_raster`. |
| `beeworks/crates/bw-cad/src/document.rs` | Editar | `Document::symbols: BTreeMap<u64, SymbolDef>` + `Document::styles: Vec<StyleSheet>`. |
| `beeworks/crates/bw-app/src/state.rs` | Editar | Comandos de Símbolos, Estilos, máscara/recorte raster por tile e geração de relevo 2.5D. |
| `beeworks/apps/beeworks-native/src/ui/right_dock.rs` & `tools/` | Editar | Abas/painéis de **Biblioteca de Símbolos**, **Estilos Laser** e ferramentas seletivas sobre bitmap (`PPCROP`, `PPMASK`, `Blur/Spot`, `Bevel`, `DropShadow`). |

---

## 2. Funcionalidades Entregues para Teste

1. **`Symbol Tool` (Símbolos Sincronizados):**
   - Criar Símbolo a partir de peças selecionadas → instanciar várias cópias na chapa (*nesting* manual ou matriz).
   - Entrar em **Editar Símbolo**, ajustar um encaixe/furo no `F10` → sair e ver **todas as instâncias da chapa atualizarem juntas** (`Ctrl+K` desvincula instância).
2. **`Styles Tool` (Estilos de Camada/Objeto Laser):**
   - Salvar receita nomeada (*ex.: "MDF 3mm Corte"*, *"Acrílico Picote"*, *"Gravação Cruzada"*) e aplicar em lote em vários objetos. Alterar o estilo atualiza todos os vinculados.
3. **`RasterTileBank` & `RasterStudio` (Ladrilhos de ~1 MiB):**
   - Recorte de bitmap (`Crop` / `PPCROP`), **Borracha/Máscara de Fundo (`PPMASK`)** para limpar áreas antes do *dither*, **Desfoque/Correção de Manchas (`CrlImgToolbox`)**, com *Undo* rápido gastando memória só nos ladrilhos de `512×512` realmente tocados.
4. **Relevo 2.5D (`Bevel Heightmap` & `DropShadow Raster`):**
   - Converter formas vetoriais em **mapa de altura em escala de cinza (`0..255`)** com perfil chanfrado/arredondado pronto para gravação profunda em relevo 2.5D (e sombra projetada suave raster).

---

## 3. Testes Offline + Guia de Teste Pessoal (`beeworks-native.exe`)

- **Testes automatizados:** `symbol_edit_propagates_to_all_instances_with_single_undo`, `raster_tile_bank_constant_and_cow_undo`, `bevel_heightmap_produces_monotonic_depth_gradient`, `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Criar um **Símbolo** de suporte/chaveiro, espalhar 10 cópias na mesa, editar só 1 definição e conferir todas as 10 atualizadas.
  2. Aplicar um **Estilo** em peças variadas e ajustar velocidade/picote pelo estilo.
  3. Abrir uma imagem grande, passar a borracha de máscara / crop raster rapidamente sem engasgos, e gerar um **Bevel 2.5D** em um texto para ver a prévia em relevo.
