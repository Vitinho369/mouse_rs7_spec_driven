# Data Model: Mouse RS7 Controller

**Feature**: `001-mouse-rs7-controller` | **Date**: 2026-11-26

Este documento define o modelo lógico de domínio, regras de validação, invariantes e máquinas de estado para o backend em Rust, mantendo independência total de bibliotecas de hardware (`hidapi`, `btleplug`) e de detalhes de UI.

---

## 1. Entidades de Domínio e Atributos

### 1.1 `ConnectionMode` & `DeviceDescriptor`
Representa um dispositivo RS7 detectado pelo `DeviceManager`.

| Campo | Tipo Lógico | Regras / Observações |
|---|---|---|
| `device_id` | `String` | Identificador estável da instância conectada (caminho HID ou endereço BLE). |
| `mode` | `enum ConnectionMode { UsbWired, Wireless24Ghz, BluetoothLe }` | Modo físico reconhecido pelo adaptador. |
| `vendor_id` | `u16` | Hipótese inicial a confirmar em RE: `0xA8A4` (USB), `0xA8A5` (2.4G), `0x2717` (BLE). |
| `product_id` | `u16` | Hipótese inicial a confirmar em RE: `0x2255` (USB/2.4G), `0x32B0` (BLE). |
| `product_name` | `String` | Nome reportado pelo descritor USB/HID/GATT. |
| `firmware_version` | `Option<String>` | Preenchido apenas se o protocolo possuir comando comprovado de consulta de versão. |
| `capabilities` | `TransportCapabilities` | Matriz explícita por funcionalidade (`Proven`, `Simulated`, `Unimplemented`). |

### 1.2 `FeatureSupport` & `TransportCapabilities`
Garante cumprimento estrito do Princípio IX da Constituição (não inventar comandos).

```text
enum SupportLevel {
    Proven,         // Comprovado em captura real no transporte ativo
    Simulated,      // Ativo apenas no SimulationModule (offline/testes)
    Unimplemented,  // Desconhecido ou não suportado no transporte ativo
}
```

Atributos de `TransportCapabilities` (cada um mapeado para `SupportLevel`):
- `battery_telemetry`
- `read_device_config`
- `dpi_stages`
- `polling_rate`
- `sensor_settings` (LOD, Motion Sync, Angle Snap, Ripple Control)
- `debounce`
- `button_mapping`
- `macro_storage` / `macro_execution`
- `factory_reset`

### 1.3 `BatteryState`
Representa a telemetria de energia e o filtro anti-ruído.

| Campo | Tipo Lógico | Regras / Invariantes |
|---|---|---|
| `status` | `enum BatteryReadStatus { WaitingInitialReading, Valid, Unavailable, Unsupported }` | Estado inicial antes da primeira leitura válida é `WaitingInitialReading`. |
| `percentage` | `Option<u8>` | `0..=100` quando `Valid`; `None` quando `WaitingInitialReading`/`Unsupported`. |
| `is_charging` | `Option<bool>` | Indicador de carregamento quando suportado pelo pacote. |
| `raw_percentage` | `Option<u8>` | Último valor bruto recebido (para diagnóstico/inspetor). |
| `updated_at_ms` | `Option<u64>` | Timestamp da última leitura aceita. |
| `stability_window` | interno ao filtro | Filtro anti-ruído com histerese/janela de confirmação consecutiva (justificado por quedas transitórias de tensão sob carga/rajadas RF, como `100% <-> 80%`), exigindo amostras consistentes antes de alterar o valor exibido (exceto transição explícita de carregamento); consulta periódica provisória de `5–10 s` quando polling ativo for necessário. |

### 1.4 `DpiStage` & `DpiConfiguration`
Representa até 6 estágios de sensibilidade do mouse.

| Campo | Tipo Lógico | Regras / Invariantes |
|---|---|---|
| `stages` | `Vec<DpiStage>` | Mínimo 1, máximo 6 estágios. |
| `active_stage_index` | `u8` | `0 <= active_stage_index < stages.len()`. |
| `DpiStage.index` | `u8` | `1..=6`. |
| `DpiStage.dpi` | `u16` | `50..=26000` e `dpi % 50 == 0`. |
| `DpiStage.color_rgb` | `RgbColor { r: u8, g: u8, b: u8 }` | Cor indicadora do estágio (serializável em hex `#RRGGBB` no JSON e formato compatível no XML). |
| `DpiStage.enabled` | `bool` | Pelo menos 1 estágio deve permanecer habilitado. |

*Nota de investigação*: Eventuais valores padrão de fábrica dos 6 estágios de DPI **não são assumidos** como especificação confirmada; devem ser obtidos exclusivamente durante a engenharia reversa do driver original / hardware RS7.

### 1.5 `PerformanceSettings` (Polling Rate, Sensor, Debounce)

| Campo | Tipo Lógico | Regras / Invariantes |
|---|---|---|
| `polling_rate_hz` | `enum PollingRate { Hz125, Hz250, Hz500, Hz1000, Hz2000, Hz4000, Hz8000 }` | Apenas os 7 valores especificados; taxas >1000 Hz dependem de suporte no transporte ativo (ex.: BLE tipicamente limitado; USB/2.4G a confirmar na RE). |
| `lod` | `enum LodLevel { Low, Medium, High, Unknown(u8) }` | Mapeado apenas aos valores comprovados no protocolo; variantes não mapeadas explicitadas como não suportadas. |
| `motion_sync` | `bool` | Habilita/desabilita Motion Sync. |
| `angle_snap` | `bool` | Habilita/desabilita Angle Snap. |
| `ripple_control` | `bool` | Habilita/desabilita Ripple Control. |
| `debounce_ms` | `u8` | `0..=20` ms. |

### 1.6 `ButtonMapping` (8 Botões Físicos)

| Campo | Tipo Lógico | Regras / Invariantes |
|---|---|---|
| `slots` | `[ButtonSlot; 8]` | Botões físicos `1..=8`. O mapeamento físico exato de cada índice (incluindo eventual atribuição dos botões 7 e 8) **não é considerado confirmado** até validação na engenharia reversa (`DeviceDriver.exe`/`YJXUI.dll` e captura real). |
| `ButtonSlot.physical_id` | `u8` | `1..=8`, único na lista. |
| `ButtonSlot.action` | `enum ButtonAction` | `PrimaryClick`, `SecondaryClick`, `MiddleClick`, `Forward`, `Back`, `ScrollUp`, `ScrollDown`, `DpiCycle`, `DpiUp`, `DpiDown`, `KeyCombo(...)`, `Media(...)`, `MacroRef { macro_id }`, `Disabled`. |

**Invariante Crítica (RF07 — Proteção do Botão Principal)**:
- Na lista de 8 botões, `count(slot where slot.action == ButtonAction::PrimaryClick) >= 1`.
- Qualquer tentativa de alterar o último botão configurado com `PrimaryClick` para outra ação (ou `Disabled`) DEVE retornar erro de validação de domínio (`DomainError::PrimaryButtonProtected`) antes de persistir ou gerar pacote.

### 1.7 `MacroDefinition` & `MacroEvent`

| Campo | Tipo Lógico | Regras / Invariantes |
|---|---|---|
| `id` | `String` / `u8` | Identificador único; máximo de **32 macros** no `MacroBank`. |
| `name` | `String` | Não vazio após trim; comprimento limitado (ex.: `1..=64` caracteres). |
| `repeat_mode` | `enum MacroRepeatMode { Once, Count(u16), WhileHeld, Toggle }` | Suporte efetivo em hardware vs execução local sujeito à tabela de capacidades da RE. |
| `events` | `Vec<MacroEvent>` | Lista ordenada de eventos; não vazia ao salvar/executar macro ativa. |
| `MacroEvent.kind` | `enum MacroEventKind { KeyDown(KeyCode), KeyUp(KeyCode), MouseDown(MouseButton), MouseUp(MouseButton) }` | Código de tecla/botão compatível com tabelas HID Usage ID (a mapear com XML original na RE). |
| `MacroEvent.delay_ms` | `u32` | Intervalo de execução em milissegundos (`>= 0`, limitado ao máximo suportado pelo protocolo/UI). |

### 1.8 `DeviceProfile` (Persistência & Intercâmbio XML / JSON)

| Campo | Tipo Lógico | Regras / Invariantes |
|---|---|---|
| `schema_version` | `String` | Versão do formato interno JSON; no XML preserva compatibilidade com tags/atributos do driver original. |
| `profile_name` | `String` | Nome legível do perfil. |
| `dpi` | `DpiConfiguration` | Validado integralmente antes da aplicação. |
| `performance` | `PerformanceSettings` | Validado integralmente antes da aplicação. |
| `buttons` | `ButtonMapping` | Validado quanto à proteção do botão principal. |
| `macros` | `Vec<MacroDefinition>` | Máximo 32 macros; referências `MacroRef` em `buttons` devem existir em `macros` (ou gerar aviso explícito na importação). |
| `source_origin` | `enum ProfileOrigin { HardwareRead, LocalSaved, ImportedXml, ImportedJson, FactoryDefault }` | Indica a origem atual dos dados exibidos na UI. |

### 1.9 `PacketInspectionEntry` (RF11)

| Campo | Tipo Lógico | Regras / Observações |
|---|---|---|
| `seq_id` | `u64` | Número sequencial monotônico na sessão. |
| `timestamp_ms` | `u64` | Instante do envio ou recepção. |
| `direction` | `enum PacketDirection { Outbound, Inbound }` | Saída (host → mouse) ou Entrada (mouse → host). |
| `transport` | `ConnectionMode` | Modo de transporte associado (ou `Simulated`). |
| `command_code` | `Option<u8>` / `String` | Identificador do comando interpretado (ou `"Unknown"`). |
| `raw_bytes` | `Vec<u8>` | Payload bruto completo do relatório/pacote. |
| `checksum_status` | `enum ChecksumStatus { Valid, Invalid { expected: u16, actual: u16 }, NotApplicable }` | Resultado explícito da validação de checksum. |
| `execution_mode` | `enum ExecutionOrigin { RealHardware, Simulated }` | Distingue tráfego real de simulação. |
| `summary` | `String` | Descrição legível sem expor falhas não tratadas. |

---

## 2. Máquinas de Estado Principais

### 2.1 Ciclo de Vida da Conexão (`DeviceConnectionState`)

```text
[Disconnected]
   │ (device detected: USB > 2.4G > BLE)
   ▼
[Connecting / Probing]
   ├── (handshake/descriptor OK, write interface present) ──► [ConnectedControllable]
   ├── (connected without control interface, e.g. BLE HID-only) ──► [ConnectedReadOnly]
   └── (open/permission/timeout failure) ──► [ErrorPreservingConfig] ──► [Disconnected]
```

- Em **qualquer** transição para `Disconnected` ou `ErrorPreservingConfig`, o `DeviceProfile` corrente permanece intacto em memória e no armazenamento local (RNF03 / Princípio VI e VIII).

### 2.2 Sincronização de Estado (Memória do Hardware vs Perfil Local)

```text
enum SyncStatus {
    LocalOnly,               // Nenhum dispositivo conectado na sessão
    InSync,                  // Perfil local coincide com a leitura do dispositivo
    Diverged,                // Divergência detectada; usuário escolhe Manter Local ou Carregar Hardware
    UnverifiedHardwareState, // Modo/protocolo sem leitura comprovada; nunca sobrescreve local nem flash
}
```

```text
[App Startup] ──► Load local profile (or defaults) as SessionState (SyncStatus = LocalOnly)
                       │
                       ▼ (on Device Connected)
          Has Proven `read_device_config`?
             ├── Yes ──► Read hardware config ──► Compare with local profile
             │             ├── Equal ──► SyncStatus = InSync
             │             └── Different ──► SyncStatus = Diverged (user chooses: Keep Local or Load Hardware)
             └── No  ──► SyncStatus = UnverifiedHardwareState (never silently overwrites local or hardware)
```

---

## 3. Estratégia de Mapeamento XML (Compatibilidade com Driver Original)

Para cumprir o requisito de preservar compatibilidade com o XML do driver original (item 4 do `/speckit-plan`):
1. Durante a Fase A/B da engenharia reversa (com REA), capturar arquivos XML reais exportados pelo driver do RS7 para obter o schema exato (nomes de elementos, atributos, codificação de teclas/macros e formato de cores).
2. Implementar no `ConfigurationManager` um **Adaptador Dual de Serialização**:
   - **`LegacyXmlCodec`** (`quick-xml`): lê e grava exatamente o schema XML do driver original, preservando campos ainda não usados ou metadados desconhecidos quando possível, e validando todas as faixas ao converter para `DeviceProfile`.
   - **`CanonicalJsonCodec`** (`serde_json`): persiste o `DeviceProfile` completo com versão explícita de schema para uso moderno e backups locais.
3. Antes da conclusão da Fase A da RE, o `LegacyXmlCodec` será definido apenas como contrato/interface com schema provisório marcado como `Unverified` até que um XML real do driver original seja analisado.
