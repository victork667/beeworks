# Fase 12 (Última) — LaserSoft Completo (`PhSoft`, `WorkProcess` CAM, `CalData` Raster, Backlash & Hardware Real)

> **Pré-requisito:** Fases 01 a 11 (todo o Canvas e Ferramentas estilo Corel) aprovadas nos seus testes pessoais no `beeworks-native.exe`.
> **Fonte *clean-room*:** Auditoria de [`re_software/re_lasersoft/`](../../../re_software/re_lasersoft) (`WorkProcess`, `Comm`, `CommDl`, `Network`, `ParamMgr`, `ParamDl`, `CalData`, `MidData`, `MovingBox`, `BezierProcess`, `SingleLine`, `PHSoft`).
> **Objetivo:** Fechar a paridade binária e funcional com a controladora **LC-980S / PhSoft** tanto na geração de corte/gravação CAM quanto no envio USB/UDP e painéis de máquina, mantendo intactos todos os testes de ouro da `COM5`.

---

## 1. Subfase 12.1 — Correções Críticas no Compilador CAM (`bw-cam`) & Protocolo (`bw-protocol`/`bw-comm`)

1. **BUG CRÍTICO — Polaridade Invertida do Laser 2 (`0xCA 0x01 0x16/0x17`) em [`compiler.rs`](../../../beeworks/crates/bw-cam/src/compiler.rs):**
   - `WorkProcess`: Laser 2 **desabilitado → `0xCA 0x01 0x17`**; **habilitado → `0xCA 0x01 0x16`**.
2. **Âncora Real do Trabalho (`JobOriginMode`):**
   - Mapear âncoras `0..=8` para `0xD8 {0x11, 0x12, 0x10, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18}` + `0xD8 0x00` (em vez de travar em `0xD8 0x12`).
3. **Tags `0xE7` / `0xD6` & Regra `0xCA 0x02` (`pen_index + 0x40`):**
   - `0xE7 0x06`: acrescentar 2 bytes `0x00, 0x00` ao final; `0xE7 0x18`: remover os `[0x00, 0x00]` espúrios no final.
   - `0xE7 0x17` + `5B(0)` antes de mudança de camada; somar `+ 0x40` (`% 0x7F`) em `0xCA 0x02` **somente na primeira camada ativa**; preencher passo de feeding (`0xE7 0x20` + `0xD6`) e modo array real (`count_x`, `count_y`).
   - Velocidade `< 1 µm/s` → `[0xC9, 0x00, 0x00]`; `WorkPower >= CornerPower` com `[0xC6/0xC5, 0x00, 0x00, 0x00]` quando `< 0.01`; `WorkMode 0x03` (`EngraveThenCut`); furação/dwell `Hole`/`CenterHole` com `[0xC6, 0x10, 5B_dwell]` (`>= 10 ms`) no lugar de segmento `0xA8` de `0.05 mm`.
4. **Perfil UDP PhSoft (`Network.dll` + `ParamDl.dll`):**
   - Manter testes loopback `Checksum16Header` (Ruida) intactos e adicionar **`FramingMode::PhSoftUdpRaw`**: portas **`1025` (`0x401`) / `1026` (`0x402`)**, `SO_RCVTIMEO = 3000 ms`, datagramas brutos + **trailer 6B `[seq_be32, chunk_len_be16]`** (padding `0x00` se ímpar) + **ACK 6B** por chunk.
   - Nome no `ParamDl_DownDocS` até `64` bytes + silhueta real do job no preview `0xE8 0x02`.
5. **Registradores, Escrita 14B, Slots `0xE8 0x01` & Jog `0xDD 0x00` / `0xD8 0x54`:**
   - Suporte configurável em `encode_write_register_14b` (`ParamMgr_WriteParams`: `[0xDA, 0x01, hi7, lo7, 5B_val, 5B_val]`) preservando os vetores ouro 9B da `COM5`.
   - Catalogar `0x018A..=0x01A7`, `0x0205`, `0x0209`, blocos dos 4 eixos `0x0020..0x0057`.
   - Listagem real de documentos internos consultando `0x0205` + slots `[0xE8, 0x01, hi7(slot), lo7(slot)]` (37 bytes).
   - Comandos `JogContinuous` (`0xDD 0x00`), parada ao soltar (`0xD8 0x54`), `Datum` (`0x5E`), `Format` (`0xE8 0x00`), `RunBox`/`ClipBox`/`Start`/`Pause`/`Stop`.

---

## 2. Subfase 12.2 — Gravação Raster (`CalData`), Backlash, Pequenos Círculos, Rotativo & UI Máquina

1. **Gravação Raster Real (`doc.rasters` → `PH_CalculateSweepMg`):**
   - `bw-cam` processa `doc.rasters` com varredura unidirecional/bidirecional, rampa de entrada/saída, *run-length* e potência dinâmica 8bpp `[0..255]` escalada por **`* 64` (`0x40`, cap `0x3FFF`)** via `0xC7`/`0xC8` (Laser 1) e `0xCC`/`0xCD` (Laser 2).
2. **Compensação de Backlash (`RevlenLib`) & Pequenos Círculos (`LimitspeedLib`):**
   - Interpolar `BacklashEntry` pela velocidade da camada deslocando linhas bidirecionais (`esq→dir` subtrai, `dir→esq` soma).
   - Separar contornos fechados com `max(dx, dy) < diameter` e `segments >= 7` aplicando o limite de velocidade/potência da tabela `SmallCircleSpeedLimit`.
3. **Extensão de Canto / Selagem (`Corner Overcut`), Eixo Rotativo & Fontes `.SHX`:**
   - Recuar/estender início e fim em ângulos agudos quando habilitado; escala rotativa Y; parser single-line `.shx` (`SingleLine.dll`) em `bw-cad/src/text.rs`.
4. **UI Completa em `beeworks-native` (`modals.rs` & `right_dock.rs`):**
   - Modal `LayerEdit`: expor **Laser 1 + Laser 2**, potências trabalho/canto dos dois tubos, **`Laser On Delay (ms)` / `Laser Off Delay (ms)`** e dwell de perfuração.
   - `MachineSetup` & Dock: edição real de tabelas **Backlash (`RevlenLib`)**, **Pequenos Círculos (`LimitspeedLib`)**, eixos `0x0020..0x0057`, gravação direta de calibração nos registradores (`write_register_verified`), arquivos internos da placa (`0xE8 0x01` / `Format`), `AirBlow`, `Focus`, e jog contínuo ao segurar/soltar botões.

---

## 3. Testes Offline + Guia de Teste Pessoal (Simulador & Máquina Física com Confirmação)

- **Testes automatizados:** `laser2_enable_polarity_matches_workprocess`, `job_origin_anchors_emit_correct_0xd8_codes_for_all_9_positions`, `pen_index_adds_0x40_only_on_first_active_layer_and_0xe717_on_change`, `hole_dwell_emits_0xc610_and_zero_speed_emits_c90000`, `phsoft_udp_chunk_trailer_6b_and_ack_validation`, `write_register_14b_matches_param_mgr_layout`, `raster_sweep_emits_scaled_0xc7_0xc8_power_and_backlash_shifts_bidir_lines`, `small_circle_speed_limit_caps_velocity_for_7plus_seg_loops`, todos os vetores ouro `COM5`, e `verify.ps1`.
- **O que você vai testar pessoalmente ao final desta fase:**
  1. Configurar camada com **Laser 1 + Laser 2**, delays On/Off, picote e hachura/raster de uma imagem e simular o CAM (`S`) vendo velocidade reduzida nos furos pequenos e varredura raster real.
  2. Exportar `.RD` / `PhSoft` offline e conferir memória interna, jog contínuo e calibração no setup de máquina (com guarda de segurança antes de qualquer movimento real na `COM5` / UDP `1025`).
