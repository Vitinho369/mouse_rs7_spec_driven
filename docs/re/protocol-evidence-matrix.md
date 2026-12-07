# Protocol Evidence Matrix: Mouse RS7 (`T014`)

**Last Updated**: 2026-12-07 | **Constitution**: `v1.0.0` (Principle IX)

> [!NOTE]
> **Rastreabilidade de Recuperação**: Os arquivos originais de captura/engenharia reversa (`docs/re/static-*.md`, `docs/re/captures-24g.md`) citados em `tasks.md` não estavam versionados no histórico Git anterior ao commit `918ee07`. Esta matriz registra estritamente o subconjunto de protocolo recuperado dos testes de integração e contratos versionados do projeto (`performance_integration.rs`, `service.rs`, `device_manager.rs`, `rea-environment.md`), mantendo todo o restante explicitamente como `Unverified` / `Unimplemented`.

## 1. Status por Transporte e Recurso

| Recurso (`FeatureId`) | USB (`A8A4:2255`) | 2.4 GHz (`A8A5:2255`) | BLE (`2717:32B0`) | Simulador (`sim://`) | Evidência / Observações |
|---|---|---|---|---|---|
| `BatteryTelemetry` | `Unimplemented` | `Proven` (`0x30`, `0xFA/0xD0`) | `Unimplemented` | `Simulated` | `0x30` ecoa checksum no byte `[3]` com `len=0x0A` em `[4]`, nível em `[8]` e carga em `[9]`; notificação assíncrona `0xAA 0xFA` subcomando `0xD0` em `[8]` e nível em `[9]`. |
| `ReadDeviceConfig` | `Unimplemented` | `Proven` (`0x0E`) | `Unimplemented` | `Simulated` | Bloco de 46 bytes (`0x2E`) em `rsp[9..55]` com estágios DPI LE, cores RGB, polling rate e flag de direção do scroll no byte `[39]` (`0x00` normal / `0x01` invertido). |
| `DpiStages` | `Unimplemented` | `Proven` (`0x0F`) | `Unimplemented` | `Simulated` | Escrita do bloco de 46 bytes (`1..=6` estágios, `50..=26000` passo `50`) em `frame[10..56]`. |
| `PollingRate` | `Unimplemented` | `Proven` (`0x23`: `125..=1000 Hz`) | `Unimplemented` | `Simulated` | Códigos `1=125 Hz`, `2=250 Hz`, `3=500 Hz`, `4=1000 Hz`; `2000/4000/8000 Hz` permanecem `Unimplemented`. |
| `SensorSettings` | `Unimplemented` | `Unimplemented` | `Unimplemented` | `Simulated` | LOD, Motion Sync, Angle Snap e Ripple Control aguardam captura/validação física dedicada. |
| `Debounce` | `Unimplemented` | `Unimplemented` | `Unimplemented` | `Simulated` | Byte observado no bloco `0x0E`, porém comando dedicado de escrita permanece sem validação isolada. |
| `ButtonMapping` | `Unimplemented` | `Proven` (`0x08`/`0x09`, exceto `MacroRef`) | `Unimplemented` | `Simulated` | Bloco de 32 bytes (`8 × 4 B` slots) em `rsp[8..40]` / `frame[9..41]`; ações reais observadas ao vivo em `0x08`/`0x09`: `0x20` (cliques `0x01`/`0x02`/`0x04`/`0x08`/`0x10`) e `0x21` (`0x55` DPI Cycle, `0x38 01` ScrollUp, `0x38 FF` ScrollDown); `MacroRef` segue `Unimplemented`. |
| `MacroStorage` | `Unimplemented` | `Unimplemented` | `Unimplemented` | `Simulated` | Gerenciamento local até 32 macros funcional; gravação em memória do mouse aguarda RE (`T053`). |
| `MacroExecution` | `Unimplemented` | `Unimplemented` | `Unimplemented` | `Simulated` | Execução em hardware aguarda RE (`T053`). |
| `FactoryReset` | `Unimplemented` | `Unimplemented` | `Unimplemented` | `Simulated` | Bloqueado como `UnimplementedInMode` em hardware real até comprovação (`SC-010`). |

## 2. Checksum e Framing (`A8A5:2255`)

- **Outbound (`65` bytes)**: `[0x00 (Report ID), 0x55, cmd, 0xA5, cksum, ...]` onde `cksum = sum(frame[5..65]) mod 256`.
- **Inbound (`64` bytes)**: `[0xAA, cmd, mode_byte, cksum, len, ...]` onde `cksum = sum(rsp[4..64]) mod 256` (exceção do dongle para `0x30`, que ecoa `frame[4]` em `rsp[3]` com `rsp[4] = 0x0A`).
- **Coleção HID**: `VID=0xA8A5`, `PID=0x2255`, `usage_page=0xFF01`, `usage=0x0010`, interface `MI_02`.

## 3. Itens Pendentes de Hardware / Engenharia Reversa

1. Captura dinâmica USB com cabo (`A8A4:2255`) (`T010`).
2. Inspeção GATT completa em modo Bluetooth LE (`T012`).
3. Comandos de LOD, Motion Sync, Angle Snap, Ripple Control e Debounce (`T041`).
4. Formato binário de gravação/execução de macros no hardware e `MacroRef` em botões (`T053`).
5. Comando real de restauração de fábrica (`T061` / `SC-010`).
6. Amostras reais do formato XML exportado por `YJXUI.dll` (`T009` / `T060`).
