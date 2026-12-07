# Protocol Support Matrix (`docs/protocol-support-matrix.md`)

**Feature**: `001-mouse-rs7-controller` | **Last Updated**: 2026-12-07

Esta tabela consolida o nível de suporte exposto pela aplicação (`Proven`, `Simulated` ou `Unimplemented`) conforme os princípios da Constituição IV e IX. Recursos sem evidência física permanecem explicitamente bloqueados (`UNIMPLEMENTED_IN_MODE`).

| Funcionalidade | Simulador (`sim://`) | 2.4 GHz (`A8A5:2255`) | USB (`A8A4:2255`) | BLE (`btleplug`) | Observações de Implementação |
|---|---|---|---|---|---|
| Identificação e Descoberta | `Simulated` | `Proven` | `Unimplemented` | `ConnectedReadOnly` | `rs7-adapter-hid` filtra `A8A5:2255` (`usage_page >= 0xFF00`); `rs7-adapter-ble` opera somente em `ConnectedReadOnly`. |
| Telemetria de Bateria (`--%` inicial + histerese) | `Simulated` | `Proven` (`0x30`, `0xFA/0xD0`) | `Unimplemented` | `Unimplemented` | Polling assíncrono não bloqueante (`5 s`) + filtro `StabilityWindow` (`crates/rs7-domain/src/battery.rs`). |
| Leitura de Configuração | `Simulated` | `Proven` (`0x0E`) | `Unimplemented` | `Unimplemented` | Reconciliação inicial não destrutiva (`SyncStatus`). |
| DPI (1–6 estágios, 50–26.000 passo 50, RGB) | `Simulated` | `Proven` (`0x0F`) | `Unimplemented` | `Unimplemented` | Validação de domínio estrita antes da codificação. |
| Polling Rate (`125..=1000 Hz`) | `Simulated` | `Proven` (`0x23`) | `Unimplemented` | `Unimplemented` | Taxas `2000`, `4000`, `8000 Hz` retornam `UnimplementedInMode` no modo 2.4 GHz real. |
| Sensor (LOD, Motion Sync, Angle Snap, Ripple) | `Simulated` | `Unimplemented` | `Unimplemented` | `Unimplemented` | Bloqueado em hardware real até validação em bancada. |
| Debounce (`0..=20 ms`) | `Simulated` | `Unimplemented` | `Unimplemented` | `Unimplemented` | Bloqueado em hardware real até validação em bancada. |
| Mapeamento de 8 Botões (`PrimaryButtonProtected`) | `Simulated` | `Proven` (`0x08`/`0x09`) | `Unimplemented` | `Unimplemented` | `MacroRef` bloqueado em hardware real; proteção do clique principal garantida no domínio e na UI. |
| Banco Local de Macros (até 32) | `Simulated` (local + dispatch) | Local apenas (`MacroStorage`/`MacroExecution` `Unimplemented`) | Local apenas | Local apenas | Limite estrito de 32 macros com eventos e atrasos em ms; envio em hardware real bloqueado. |
| Exportação / Importação JSON Canônico | Completo | Completo | Completo | Completo | `CanonicalJsonCodec` + `LocalProfileRepository` atômico. |
| Exportação / Importação XML Legado (`YJXUI.dll`) | `Unimplemented` | `Unimplemented` | `Unimplemented` | `Unimplemented` | `LegacyXmlCodec` valida sintaxe via `quick-xml`, rejeitando import/export sem schema real da `YJXUI.dll`. |
| Restauração de Fábrica (`SC-010`) | `Simulated` (com confirmação) | `Unimplemented` | `Unimplemented` | `Unimplemented` | Requer confirmação explícita; bloqueado em hardware real. |
| Inspetor de Pacotes & Checksum | `Simulated` | `Proven` | `Unimplemented` | `Unimplemented` | Exibe direção, transporte, hex bruto, status de checksum e origem (`RealHardware` vs `Simulated`). |
