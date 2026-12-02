# Entrega 6 — Controladora Física (`COM5` USB / UDP), Parâmetros de Fábrica & Instalador Windows

**Status:** Especificada / Planejada  
**Objetivo:** Concluir a integração segura de produção com a controladora física (validada na porta USB `COM5`), oferecer gestão completa de parâmetros de fábrica e calibração no desktop, e gerar o pacote instalador Windows (`.exe` / `.msi`) pronto para uso em oficina.

---

## 1. Contrato de Hardware e Comunicação (Invariante Validada em Bancada `COM5`)

| Parâmetro | Canal USB Serial (`FtdiSerialTransport`) | Canal Ethernet (`UdpNetworkTransport`) |
| :--- | :--- | :--- |
| **Chip / Portas** | `FTDI FT232R` (`VID_0403`, `PID_6001` / `6010` / `6015`) | Local `40200` ↔ Controladora `50200` |
| **Configuração** | `921600 8N1`, `DTR = 1`, `RTS = 1` | Buffer RX máx. `8192` bytes, `retry` configurável |
| **Framing** | `FramingMode::RawStream` (sem cabeçalho Checksum16) | `FramingMode::Checksum16Header` (2B big-endian + payload) |
| **Perfil de Fio** | `WireProfile::PhSoft34` (`encode(b) = (swap_bit3_bit4(b) ^ 0x34).wrapping_add(2)`) | `WireProfile::PhSoft34` |
| **Chunk Máximo** | `<= 1024` bytes por pacote de upload | `<= 1024` bytes por pacote de upload |
| **Escala / Identidade** | `µm / 1000.0 = mm` · `CardInfo` (`0x0183`+`0x0184` = `968869`) | Idêntico (`ParamMgr.dll`) |

---

## 2. Máquina de Estados Segura de Produção

```mermaid
stateDiagram-v2
    [*] --> Desconectada
    Desconectada --> MonitorandoSomenteLeitura : "Conectar (USB/UDP)"
    MonitorandoSomenteLeitura --> ProntaComHardware : "CardInfo + Telemetry OK"
    ProntaComHardware --> EnquadrandoRunBox : "Run Box (Confirmado)"
    EnquadrandoRunBox --> ProntaComHardware : "Concluido ou Esc"
    ProntaComHardware --> EnviandoJobPhSoft34 : "Download (Chunks <= 1024B)"
    EnviandoJobPhSoft34 --> CortandoEmExecucao : "Iniciar (Confirmacao Explicita)"
    CortandoEmExecucao --> Pausada : "Pausar"
    Pausada --> CortandoEmExecucao : "Continuar"
    CortandoEmExecucao --> ParadaSegura : "Parada Esc (0xD8 Stop)"
    Pausada --> ParadaSegura : "Parada Esc (0xD8 Stop)"
    ParadaSegura --> MonitorandoSomenteLeitura : "Reset Alarme / Leitura"
```

### Trava de Segurança Obrigatória
1. **Monitoramento Somente Leitura Contínuo:** thread dedicada faz polling periódico (`250–500 ms` configurável) apenas de `GetDeviceStatus` (`0x0200`) e `Telemetry` (`head_x_mm`, `head_y_mm`, `origin`, `work_area`), emitindo eventos Tauri para atualizar o retículo do cabeçote real ao vivo sobre o canvas.
2. **Confirmação Explícita Antes de Movimento ou Disparo:** comandos `Jog`, `Datum`, `RunBox`, `ClipBox`, `Download`, `Start` exigem flag explícita `confirmed_by_operator: true` e máquina em estado `ProntaComHardware` — nunca executam automaticamente ao conectar.
3. **Escrita Protegida de Registradores:** toda alteração de fábrica/usuário passa obrigatoriamente por `LaserSession::write_register_verified`, bloqueando registradores somente leitura e lendo de volta o registrador para confirmar persistência na placa.

---

## 3. Janela de Parâmetros da Controladora, Backup e Diff

Substituirá o modal inicial simplificado por um diálogo completo espelhando todas as regras do `LaserSoft`:
- **Aba Identidade & Status:** `machine_key` (`968869`), `board_tag`, `status_flags`, coordenadas vivas em `mm` e histórico `WireTap` (hex raw/wire somente diagnóstico).
- **Aba Parâmetros de Eixo & Fábrica (`FactoryConfig` / `AxisCalibration`):** passo `µm/pulso`, aceleração, velocidade máxima, homing/limites `ActiveLow`/`ActiveHigh`, proteções IO (`Tampa`, `Exaustor`, `Sensor de Água/Chiller`).
- **Aba Backup & Comparação (Diff):** botão `Salvar Backup JSON` (`capture_snapshot` com todos os 6 `RegisterGroup`s) e comparador visual `Antes × Depois` destacando exclusivamente registradores modificados antes de restaurar/gravar.
- **Aba Calibração Guiada:** calculadoras integradas de Passo Linear (`µm/pulso`) e Eixo Rotativo (`pulses_per_round` + `µm`) com botão `Gravar na Controladora` protegido por `write_register_verified`.

---

## 4. Gerenciador de Memória Interna e Empacotamento Windows

- **Gestão de Documentos na Controladora:** listar arquivos salvos na memória interna (`ListDocuments`), selecionar para iniciar, excluir ou formatar (exigindo confirmação dupla).
- **Empacotamento Tauri Bundler (`src-tauri/tauri.conf.json`):**
  - Ativar `"bundle": { "active": true, "targets": ["nsis", "msi"] }` com `icon.ico` gerado a partir de `id-visual/logo.jpg`, metadata em português e WebView2 bootstrapper automático.
  - Compilar instalador final com `npm run tauri build` gerando `BeeWorks_0.1.0_x64-setup.exe` e `BeeWorks_0.1.0_x64_en-US.msi`.

---

## 5. Checklist de Homologação (Offline + Bancada)

1. **Testes Automatizados Offline (`MockTransport` + Loopback UDP):**
   - Upload completo fatiado (`<= 1024 B/pacote`) validando barra de progresso e ACK byte-a-byte sem porta COM real.
   - Bloqueio garantido de escrita em registradores somente leitura e recusa de comando `Start`/`Jog` quando `confirmed_by_operator == false`.
   - Polling de telemetria trata desconexão abrupta do cabo USB sem travar a UI React nem causar `panic`.
2. **Validação em Bancada com Controladora `COM5` (somente após autorização do usuário):**
   - Confirmar leitura `CardInfo` (`968869`) e posição `X/Y` ao vivo.
   - Testar `Run Box` em velocidade reduzida e `Parada de Segurança (Esc)`.
