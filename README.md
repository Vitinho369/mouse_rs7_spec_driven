# Mouse RS7 Controller

Aplicação desktop multiplataforma (**Windows, Linux e macOS**) construída com **Tauri 2.0**, backend modular em **Rust** e **Frontend Web em TypeScript** para monitoramento e configuração do Mouse RS7, desenvolvida sob **Spec-Driven Development (SDD)**.

## Arquitetura do Workspace

- `crates/rs7-domain`: Entidades de domínio (`DeviceProfile`, `DpiConfiguration`, `PerformanceSettings`, `ButtonMapping` com proteção `PrimaryButtonProtected`, `MacroBank` até 32 macros, `BatteryState` com `StabilityWindow`), erros tipados e matriz `TransportCapabilities`.
- `crates/rs7-protocol`: Contratos `ProtocolCodec` / `ChecksumStrategy`, `ProtocolCapabilityMatrix`, codec simulado (`SimulatedProtocolCodec`) e codec real 2.4 GHz (`Rs7ProtocolCodec`, `Rs7ChecksumStrategy`, `rs7_buttons`).
- `crates/rs7-config`: `CanonicalJsonCodec`, `LocalProfileRepository` (gravação atômica) e `LegacyXmlCodec` (contrato sintático via `quick-xml` aguardando schema XML da `YJXUI.dll`).
- `crates/rs7-transport`: Traits puros (`DeviceTransport`, `DeviceManagerPort`, `PacketInspectorSink`) sem acoplamento a `hidapi` ou `btleplug`.
- `crates/rs7-simulator`: `SimulatedDeviceTransport` offline com injeção de falhas (`Timeout`, `Disconnected`, `InvalidChecksumResponse`, `IoFailure`) e modo BLE `ConnectedReadOnly`.
- `crates/rs7-adapter-hid`: Adaptador HID (`hidapi` com `spawn_blocking`) e filtro de coleções vendor-defined para `A8A5:2255`.
- `crates/rs7-adapter-ble`: Adaptador BLE (`btleplug`) operando estritamente em `ConnectedReadOnly` até validação GATT proprietária.
- `crates/rs7-app`: Camada de aplicação (`ApplicationService`, `DeviceManager`, `MacroManager`, `PacketInspector`, mapeadores DTO/IPC).
- `src-tauri`: Composition root Tauri 2.0 que instancia os adaptadores reais/simulado, expõe os `tauri::command` e emite eventos para a interface Web.
- `frontend`: SPA TypeScript desktop (estritamente sem emojis, envio explícito via botão **Aplicar** e transparência `Proven` / `Simulated` / `Unimplemented`).

## Validação Offline (Sem Hardware Físico)

### Backend Rust
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
```

### Frontend TypeScript
```bash
cd frontend
npm test
npm run build
```

### Testes de Bancada em Hardware Físico (HIL)
```bash
cargo test -p rs7-app --test hardware_hil -- --ignored --nocapture
```

## Permissões por Sistema Operacional

- **Linux**: Instale a regra udev [99-mouse-rs7.rules](packaging/linux/99-mouse-rs7.rules) em `/etc/udev/rules.d/` e recarregue com `sudo udevadm control --reload-rules && sudo udevadm trigger`. Para BLE, mantenha o serviço `bluetoothd` (BlueZ) ativo.
- **macOS**: Conceda permissão de **Input Monitoring** (Monitoramento de Entrada) para acesso HID e **Bluetooth** nas Preferências do Sistema.
- **Windows**: Feche softwares concorrentes do fabricante que mantenham abertura exclusiva da coleção HID `MI_02`.

## Matriz de Suporte

Consulte [docs/protocol-support-matrix.md](docs/protocol-support-matrix.md) e [docs/re/protocol-evidence-matrix.md](docs/re/protocol-evidence-matrix.md) para a lista completa de recursos `Proven`, `Simulated` e `Unimplemented`.
