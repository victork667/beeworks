---
trigger: always_on
---
# Contexto Técnico e Invariantes do BeeWorks

## 1. Idioma, Ambiente e Escopo
- Responda em **português do Brasil**, de forma técnica e direta, com links clicáveis `file:///` nos caminhos citados.
- Siga a regra global do usuário: antes de cada comando/lote de comandos ou edições em ferramenta, informe em uma frase curta o que vai fazer e por quê; após resultados relevantes, resuma em uma frase curta o resultado.
- No Windows PowerShell, garanta `%USERPROFILE%\.cargo\bin` no `PATH` quando necessário (`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"`).
- As pastas `LaserSoft-V7.22.20/` e `id-visual/` são **somente leitura** e não devem ser alteradas.

## 2. Contrato de Hardware e Protocolo (Validado em USB COM5)
- **Hardware USB de referência (`COM5`)**: `FTDI FT232R` (`VID_0403`, `PID_6001`, serial `A6035R7KA`), baud `921600 8N1`, `DTR = 1`, `RTS = 1`.
- **Framing por transporte**:
  - USB Serial FTDI usa `FramingMode::RawStream` (sem cabeçalho Checksum16).
  - UDP usa `FramingMode::Checksum16Header` (2 bytes de checksum + payload codificado; portas padrão `local = 40200`, `device = 50200`).
  - Nunca misture `FramingMode::Checksum16Header` no canal serial FTDI nem remova o checksum do UDP.
- **Ofuscação `WireProfile::PhSoft34`**:
  - `encode(b) = (swap_bit3_bit4(b) ^ 0x34).wrapping_add(2)`
  - `decode(b) = swap_bit3_bit4(b.wrapping_sub(2) ^ 0x34)`
  - Vetor ouro capturado na `COM5`: `TX raw [DA 00 04 00]` ↔ `wire [F0 36 32 36]`; `RX wire [F0 37 32 36 36 36 24 36 36]` ↔ `raw [DA 01 04 00 00 00 0E 00 00]` (`Reg 0x0200 = 0x00038000`).
- **Identidade da placa e escalas**:
  - `ReadCode_CardInfo`: registradores `0x0183` (`0x39363838`) + `0x0184` (`0x00003639`) formam `machine_key: "968869"`.
  - Escala de coordenadas/telemetria: `1000.0` (`µm / 1000.0 = mm`).
  - Limite de chunk em pacotes de upload: `1024` bytes.
- **Segurança em Hardware Físico**:
  - Leitura (`Scan`, `Probe`, `Info`, `Telemetry`, `DumpParams`) é sempre somente leitura.
  - Escrita de registradores deve passar por `write_register_verified` respeitando registradores somente leitura e lendo de volta para confirmação.
  - Nunca execute comandos que movam eixos ou disparem o laser sem solicitação e confirmação explícita do usuário.

## 3. Regras de CAD, CAM e Identidade Visual
- **ZERO VERMELHO (Regra Absoluta de Identidade Visual)**: é proibido usar tons de vermelho em qualquer paleta de camadas, tokens de UI, alertas ou tema do BeeWorks. Paleta escura oficial: fundos `#0D0E10` / `#15171B` / `#1E2127` / `#2A2E37`, textos `#F4F5F7` / `#C6CBD4` / `#A3A8B3`, acentos âmbar/dourado `#F5B800` / `#FFD038` / `#C99500` / `#2E260C` e auxiliares `#38BDF8` / `#2DD4BF` / `#F59E0B`.
- **Direção de *Kerf Offset* no `bw-cad` (`cavalier_contours 0.6`)**: em polilinhas fechadas CCW (`area() >= 0.0`), `delta_mm > 0` expande para fora (`parallel_offset(-delta_mm)`) e `delta_mm < 0` contrai para dentro.
- **Hierarquia CAM (`bw-cam`)**: a otimização `2-Opt` deve operar estritamente particionada dentro de `(layer_order, Reverse(nesting_depth))`, garantindo que furos internos sejam sempre cortados antes dos contornos externos mesmo após otimização de trajetória.
- **Formatos externos no `bw-import`**: ferramentas opcionais ausentes (`gs`/`gswin64c`, `inkscape`, `soffice`) devem retornar erro tipado `ExternalToolMissing` sem pânico ou travamento.
