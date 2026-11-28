# Contracts: Rust Core Traits & Module Boundaries

**Feature**: `001-mouse-rs7-controller` | **Date**: 2026-11-26

Este contrato define as interfaces (traits em Rust) e tipos de fronteira entre as camadas do backend. Nenhuma camada de domínio (`domain`, `protocol`, `config`, `macros`, `application`) pode importar diretamente `hidapi`, `btleplug` ou tipos de janela/webview do Tauri.

> **Nota de escopo**: As assinaturas abaixo especificam contratos arquiteturais para a fase de implementação, não constituem código de produção compilável neste estágio de planejamento.

---

## 1. Erros Tipados e Matriz de Capacidades

```rust
pub enum TransportError {
    NotConnected,
    DeviceNotFound,
    PermissionDenied { os_hint: String },
    UnsupportedInMode { feature: FeatureId, mode: ConnectionMode },
    UnimplementedProtocolFeature { feature: FeatureId },
    Timeout { operation: String },
    IoFailure { detail: String },
    InvalidChecksum { expected: u16, actual: u16 },
    MalformedPacket { reason: String },
}

pub enum DomainError {
    InvalidDpiValue { value: u16 },
    InvalidDpiStageCount { count: usize },
    InvalidDebounce { ms: u8 },
    PrimaryButtonProtected,
    MacroLimitExceeded { max: usize },
    MacroNotFound { macro_id: String },
    ProfileValidationFailed { reasons: Vec<String> },
    SerializationError { format: String, detail: String },
}
```

---

## 2. Communication Layer (`DeviceTransport` / `HidTransport` / `BleTransport`)

```rust
#[async_trait]
pub trait DeviceTransport: Send + Sync {
    fn descriptor(&self) -> &DeviceDescriptor;
    fn capabilities(&self) -> &TransportCapabilities;

    async fn open(&mut self) -> Result<(), TransportError>;
    async fn close(&mut self) -> Result<(), TransportError>;
    fn is_open(&self) -> bool;

    /// Envia quadro já serializado e validado pelo ProtocolCodec.
    async fn send_packet(&self, frame: &[u8]) -> Result<(), TransportError>;

    /// Envia pacote e aguarda resposta correlacionada dentro de um timeout.
    async fn transceive(
        &self,
        frame: &[u8],
        timeout_ms: u64,
    ) -> Result<Vec<u8>, TransportError>;

    /// Assina fluxo assíncrono de pacotes de entrada / notificações (ex.: bateria).
    fn subscribe_notifications(&self) -> NotificationReceiver;
}
```

### Especializações Internas dos Adaptadores (Ocultas do Domínio)
- **`HidAdapter`** (`impl DeviceTransport`): encapsula `hidapi::HidApi` e `hidapi::HidDevice` atrás de worker dedicado (`spawn_blocking` / thread de leitura não bloqueante), traduzindo chamadas `write`, `read_timeout`, `send_feature_report` e `get_feature_report` para `UsbWired` e `Wireless24Ghz`.
- **`BleAdapter`** (`impl DeviceTransport`): encapsula `btleplug::api::{Manager, Peripheral, Characteristic}`, realizando descoberta, conexão GATT, descoberta de serviços/características e `notifications()` sem expor tipos `btleplug` fora do adaptador.
- **`SimulatedDeviceTransport`** (`impl DeviceTransport`): emula um Mouse RS7 em memória, valida checksums com o `ProtocolCodec`, responde comandos suportados, injeta notificações de bateria (incluindo cenários de ruído/oscilação) e permite simular falhas (`Timeout`, `Disconnected`, `InvalidChecksum`).

---

## 3. Protocol Module (`ProtocolCodec` & `ChecksumStrategy`)

Módulo 100% puro, síncrono, determinístico e livre de I/O (Princípios IV e V).

```rust
pub trait ChecksumStrategy: Send + Sync {
    fn compute(&self, payload_without_checksum: &[u8]) -> u16;
    fn verify(&self, full_packet: &[u8]) -> Result<(), TransportError>;
}

pub trait ProtocolCodec: Send + Sync {
    /// Identifica nível de suporte real/simulado/não-implementado por comando e modo.
    fn support_for(&self, mode: ConnectionMode, feature: FeatureId) -> SupportLevel;

    /// Serializa comando de domínio em bytes completos com checksum válido.
    fn encode_command(
        &self,
        mode: ConnectionMode,
        command: ProtocolCommand,
    ) -> Result<EncodedFrame, TransportError>;

    /// Valida checksum e interpreta resposta ou notificação assíncrona.
    fn decode_packet(
        &self,
        mode: ConnectionMode,
        raw_bytes: &[u8],
    ) -> Result<DecodedPacket, TransportError>;
}
```

**Regras contratuais obrigatórias**:
1. `encode_command` DEVE rejeitar qualquer comando cujo `SupportLevel` seja `Unimplemented` no `ConnectionMode` alvo antes de gerar bytes.
2. `decode_packet` DEVE executar verificação de checksum antes de interpretar qualquer campo de payload.
3. Todo pacote codificado ou decodificado DEVE poder ser observado pelo `PacketInspector` (RF11).

---

## 4. Device Manager (`DeviceManagerPort`)

```rust
#[async_trait]
pub trait DeviceManagerPort: Send + Sync {
    /// Varre dispositivos USB, 2.4 GHz, BLE ou Simulador sem bloquear a UI.
    async fn scan_devices(&self) -> Result<Vec<DeviceDescriptor>, TransportError>;

    /// Seleciona dispositivo ativo segundo prioridade (USB > 2.4G > BLE) ou escolha manual.
    async fn connect(&self, device_id: Option<&str>) -> Result<DeviceSnapshot, TransportError>;

    async fn disconnect(&self) -> Result<(), TransportError>;
    fn current_snapshot(&self) -> DeviceSnapshot;

    /// Executa comando com garantia de checksum e registro no inspetor.
    async fn dispatch(&self, command: ProtocolCommand) -> Result<CommandOutcome, TransportError>;
}
```

---

## 5. Configuration & Macro Managers

```rust
pub trait ProfileCodec: Send + Sync {
    fn format(&self) -> ProfileFormat; // XmlLegacy | JsonCanonical
    fn serialize(&self, profile: &DeviceProfile) -> Result<String, DomainError>;
    fn deserialize(&self, input: &str) -> Result<DeviceProfile, DomainError>;
}

pub trait ProfileRepository: Send + Sync {
    fn load_active(&self) -> Result<Option<DeviceProfile>, DomainError>;
    fn save_active(&self, profile: &DeviceProfile) -> Result<(), DomainError>;
}

pub trait MacroManagerPort: Send + Sync {
    fn list_macros(&self) -> &[MacroDefinition];
    fn upsert_macro(&mut self, macro_def: MacroDefinition) -> Result<(), DomainError>;
    fn delete_macro(&mut self, macro_id: &str) -> Result<(), DomainError>;
    fn validate_limit(&self) -> Result<(), DomainError>; // Max 32 macros
}
```

---

## 6. Packet Inspector (`PacketInspectorSink`)

```rust
pub trait PacketInspectorSink: Send + Sync {
    fn record(&self, entry: PacketInspectionEntry);
    fn list_recent(&self, limit: usize) -> Vec<PacketInspectionEntry>;
    fn clear(&self);
}
```
