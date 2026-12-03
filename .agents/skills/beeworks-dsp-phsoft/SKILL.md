---
name: beeworks-dsp-phsoft
description: >-
  Use when editing, debugging, or verifying BeeWorks DSP controller protocol,
  USB FTDI/UDP transport, PhSoft34 encoding, or WorkProcess/LC-980S CAM compilation
  in bw-protocol, bw-comm, bw-cam/src/compiler.rs, or desktop device dispatch.
---

# BeeWorks DSP & PhSoft34 Protocol (`LC-980S`)

Runbook for safe hardware communication and byte-exact `.ud` / `PhSoft34` stream compilation in BeeWorks.

## Transport & Framing Invariants

1. **USB Serial (`COM5` validated)**: `FTDI FT232R` (`VID_0403`, `PID_6001`, `921600 8N1`, `DTR=1`, `RTS=1`) MUST use `FramingMode::RawStream` (no 16-bit checksum header).
2. **UDP Network**: MUST use `FramingMode::Checksum16Header` (2-byte checksum + encoded payload; default ports `local = 40200`, `device = 50200`).
3. **Packet limit & units**: Split payloads at `<= 1024` wire bytes (`DEFAULT_CHUNK_SIZE`). Coordinates and speeds scale at `1000.0` (`µm / 1000.0 = mm` or `µm/s`).
4. **PhSoft34 codec**:
   - `encode(b) = (swap_bit3_bit4(b) ^ 0x34).wrapping_add(2)`
   - `decode(b) = swap_bit3_bit4(b.wrapping_sub(2) ^ 0x34)`
   - Keep `CardInfo` decoding (`0x0183` + `0x0184` -> `"968869"`) and live `COM5` vector tests passing.

## Validated `LC-980S` Stream Contract (`laser02.ud`)

When modifying `beeworks/crates/bw-cam/src/compiler.rs`, verify every emitted opcode against the hardware-verified `LC-980S` layout:

- **Job Header**:
  - `D8 12 D8 00`
  - `E7 06 (0, 0)` -> `E7 10 (0)` -> `E7 09 (origin_x_um, origin_y_um)` -> `E7 03 (min_x, min_y)` -> `E7 07 (max_x, max_y)` -> `E7 11 (0)`
  - `E7 04 (1, 1, width_um, height_um)` -> `E7 12..14 = 1`, `E7 15..16 = 0` -> `E7 18 (0, 0)` + `00 00`
- **Layer Preamble** (do **not** emit `E7 17` before layer 0 or standard layer switches):
  - `CA 01 <mode>`: **`0x00` = `Cut`**, `0x01` = `Engrave`/`EngraveThenCut`, `0x02` = `Hole`, `0x04` = `CenterHole`.
  - Laser enables: `CA 01 14/15` (Laser 1), `CA 01 16` (Laser 2 pin active when enabled or 0% power `C5 00 00 00`).
  - Pen & auxiliary: `CA 02 ((pen_index + 0x40) % 0x7F)`, `CA 01 10`, `CA 01 12/13` (air blow).
  - Speed/power/delays: `C9 02 <speed_um_s>`, `C6 01` / `C6 02` (14-bit corner/work power), `C5`, `C6 12/13`.
- **Motion & End**:
  - Jump `0x88..0x8B` and Cut `0xA8..0xAB` (relative 14-bit for `|dx|, |dy| <= 0x1FFF`; do not emit per-segment `C7..CD` overrides in vector `Cut`).
  - Layer boundary `E7 00`; end of job `E7 00 D7`.

## Safety Boundaries (Strict)

- **Never** send axis movement, laser pulse, box run, or cut jobs to physical hardware without explicit user confirmation.
- Read-only telemetry (`Scan`, `Probe`, `Info`, `Telemetry`, `DumpParams`) must remain non-mutating; register writes must go through `write_register_verified`.
- **Never** modify `LaserSoft-V7.22.20/` or `id-visual/`.

## Verification Checklist

1. Run offline unit/contract tests in `bw-protocol`, `bw-comm` (`MockTransport` + UDP `127.0.0.1:0` loopback), and `bw-cam` (no `#[ignore]`).
2. Run full gate:
   `powershell -ExecutionPolicy Bypass -File "D:\PROJETOS\22 - Laser Soft\beeworks\scripts\verify.ps1"`
