# Tasks: Mouse RS7 Controller

**Input**: Design documents from `specs/001-mouse-rs7-controller/`
**Prerequisites**: [plan.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/plan.md), [spec.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/spec.md), [research.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/research.md), [data-model.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/data-model.md), [rust-traits.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/contracts/rust-traits.md), [tauri-ipc-contract.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/contracts/tauri-ipc-contract.md), [quickstart.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/quickstart.md)

**Constitution**: [constitution.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/.specify/memory/constitution.md) (`v1.0.0`)

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Pode executar em paralelo (arquivos distintos, sem dependência de tarefa incompleta).
- **[Story]**: História de usuário atendida (`[US1]` a `[US6]` nas fases de história; ausente nas fases de Preparação, Engenharia Reversa, Fundação e Finalização).
- **Rastreabilidade**: Cada tarefa inclui requisitos (`FR-xxx`, `SC-xxx`, `Constituição`), dependências explícitas (`Dep:`) e critério de conclusão verificável (`Critério:`).
- **Regra de Bloqueio**: Nenhuma tarefa pode implementar opcodes, bytes de protocolo, defaults de fábrica de DPI/botões 7–8, níveis de LOD ou schema XML legado não comprovados antes das evidências da **Fase 2 (Engenharia Reversa)**.

---

## Phase 1: Preparação do Projeto (Setup & Infraestrutura)

**Purpose**: Inicializar o workspace Rust multi-crate, o composition root Tauri 2.0, o frontend Web e a esteira de verificação multiplataforma sem dependências de hardware.

- [X] T001 Criar estrutura do Cargo workspace na raiz (`Cargo.toml`, `crates/rs7-domain/Cargo.toml`, `crates/rs7-protocol/Cargo.toml`, `crates/rs7-config/Cargo.toml`, `crates/rs7-transport/Cargo.toml`, `crates/rs7-simulator/Cargo.toml`, `crates/rs7-adapter-hid/Cargo.toml`, `crates/rs7-adapter-ble/Cargo.toml`, `crates/rs7-app/Cargo.toml`) impondo isolamento em tempo de compilação conforme [plan.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/plan.md) — Req: Constituição II, III, VII | Dep: Nenhuma | Critério: `cargo metadata --no-deps` valida grafo acíclico e garante ausência total de `hidapi`/`btleplug` em `rs7-domain`, `rs7-protocol`, `rs7-config`, `rs7-transport` e `rs7-app`.
- [X] T002 [P] Inicializar composition root Tauri 2.0 em `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json` com runtime Tokio, dependências dos adaptadores (`rs7-adapter-hid`, `rs7-adapter-ble`, `rs7-simulator`) e permissões multiplataforma — Req: FR-001, Constituição I, II | Dep: T001 | Critério: `cargo check -p rs7-tauri` conclui sem erros de configuração.
- [X] T003 [P] Inicializar projeto frontend Web em TypeScript (`frontend/package.json`, `frontend/tsconfig.json`, `frontend/index.html`, `frontend/src/main.ts`) e configurar tema desktop sem emojis consistente com o driver original — Req: FR-001, FR-019, SC-009 | Dep: T001 | Critério: `npm run build` em `frontend/` gera bundle válido sem erros TypeScript.
- [X] T004 [P] Configurar ferramentas de lint, formatação e workflow CI multiplataforma (`.github/workflows/ci.yml`, `rustfmt.toml`, `clippy.toml`) para Windows, Linux e macOS — Req: FR-001, Constituição I, X | Dep: T001 | Critério: `cargo fmt --check` e `cargo clippy --workspace --all-targets` executam com saída zero.

**Checkpoint**: Workspace estruturado com isolamento de dependências e verificável em Windows, Linux e macOS.

---

## Phase 2: Engenharia Reversa com REA (`DeviceDriver.exe`, `YJXUI.dll` e Capturas)

**Purpose**: Investigar o driver original com apoio do REA (`morluto/rea`) e ferramentas complementares, validando experimentalmente pacotes, checksum, notificações, defaults reais de DPI/botões e formato XML antes da codificação do protocolo real.

**⚠️ BLOQUEIO CRÍTICO**: Tarefas de codificação real de bytes em `rs7-protocol`, binding real em `rs7-adapter-hid` e schema legado em `LegacyXmlCodec` dependem diretamente das evidências produzidas nesta fase. O simulador e o núcleo offline NÃO ficam bloqueados por esta fase.

- [X] T005 Examinar documentação e módulos relevantes do repositório REA (`morluto/rea`, `src/desktop/`, `src/dotnet/`, `src/ghidra/`, `src/frida/`, `src/captures/TsharkCaptureProvider.ts`) registrando versões, limites e lacunas operacionais em `docs/re/rea-environment.md` — Req: Research §1 | Dep: Nenhuma | Critério: documento lista comandos CLI/MCP, dependências obrigatórias (Node.js, JDK/Ghidra, Frida, tshark) e restrições confirmadas.
- [X] T006 Preparar ambiente isolado de investigação (REA CLI/MCP, Ghidra + JDK 64-bit se PE nativo, Frida, Wireshark + USBPcap/`usbmon`, `btmon`/nRF Connect e `hidapitester`) e registrar checklist de prontidão em `docs/re/rea-environment.md` — Req: Research §1–2, Quickstart §1 | Dep: T005 | Critério: `rea doctor --json` e ferramentas de captura de barramento operam sem erros no ambiente de análise.
- [X] T007 Executar triagem estática com REA (`inspect_desktop_application`) sobre o diretório do utilitário original contendo `DeviceDriver.exe` e `YJXUI.dll` documentando runtimes (`.NET`, PE nativo ou híbrido), imports e arquivos XML de perfil em `docs/re/static-triage.md` — Req: FR-011, FR-014, Research §2.1 | Dep: T006 | Critério: `docs/re/static-triage.md` identifica o tipo de binário de `DeviceDriver.exe` e `YJXUI.dll`, DLLs auxiliares e templates XML encontrados.
- [X] T008 Analisar estaticamente `DeviceDriver.exe` via provedores adequados do REA (`src/dotnet/` ou `src/ghidra/`) mapeando chamadas HID/USB/BLE (`HidD_*`, `WriteFile`, `ReadFile`, GATT), buffers de relatório, funções candidatas de checksum e valores padrão de fábrica em `docs/re/static-devicedriver.md` — Req: FR-005, FR-009, FR-014, FR-016 | Dep: T007 | Critério: funções/métodos de envio, leitura e cálculo de checksum localizados com evidências e endereços/nomes documentados.
- [X] T009 [P] Analisar estaticamente `YJXUI.dll` via REA mapeando controles da UI original, layout desktop, estágios padrão de DPI, atribuição física dos botões 1–8 (incluindo 7 e 8), opções de LOD/macros e serialização XML em `docs/re/static-yjxui.md` — Req: FR-005..FR-011, FR-019 | Dep: T007 | Critério: mapeamento de ações de UI para chamadas a `DeviceDriver.exe`, layout de referência e schema preliminar de arquivos XML exportados documentado.
- [ ] T010 Capturar tráfego dinâmico correlacionado executando ações unitárias na UI original (`YJXUI.dll`) com Frida (via REA sobre `DeviceDriver.exe`/`YJXUI.dll`) e USBPcap/Wireshark para modo USB com cabo (`A8A4:2255` hipotético), salvando traces e resumo em `docs/re/captures-usb.md` — Req: FR-002..FR-012, FR-014 | Dep: T008, T009 | Critério: capturas gravadas cobrem identificação, bateria/carregamento, DPI, polling rate, sensor, debounce, 8 botões, macros e reset de fábrica (ou ausência explícita de algum comando).
- [ ] T011 [P] Capturar descritores HID, VID/PIDs reais e tráfego no modo wireless 2.4 GHz via dongle (`A8A5:2255` hipotético) usando USBPcap/`usbmon` + `hidapitester` + `TsharkCaptureProvider` (REA), registrando diferenças em `docs/re/captures-24g.md` — Req: FR-002, FR-016 | Dep: T006, T010 | Critério: Report Descriptors e pares comando/resposta de 2.4 GHz comparados item a item contra o modo USB. *(Status: captura 2.4 GHz em `docs/re/captures-24g.md` concluída para descritor, versão, bateria, `0x0E`, `0x0F` e `0x23`; comparação contra USB aguarda `T010` com hardware `A8A4:2255`.)*
- [ ] T012 [P] Inspecionar serviços/características GATT, UUIDs e notificações no modo Bluetooth LE (`2717:32B0` hipotético) via `btmon`/nRF Connect/Bluetooth LE Explorer documentando capacidades reais vs. ausência de canal proprietário em `docs/re/captures-ble.md` — Req: FR-002, FR-003, FR-015, FR-016 | Dep: T006 | Critério: tabela GATT completa comprova quais serviços/notificações existem e se há ou não canal de escrita/telemetria no modo BLE. *(Adiado no plano reduzido aprovado.)*
- [ ] T013 Analisar campos binários, Report IDs, opcodes, subcomandos, parâmetros, respostas/notificações assíncronas e algoritmo/posição de checksum a partir das capturas reais, validando a fórmula em 100% dos pacotes capturados em `docs/re/protocol-spec.md` — Req: FR-013, FR-014, SC-007 | Dep: T010, T011, T012 | Critério: script ou tabela de verificação confirma 100% de correspondência do checksum em todos os pacotes capturados sem exceções inexplicadas.
- [ ] T014 Validar experimentalmente em hardware RS7 real (envio controlado fora do driver original via `hidapitester`/ferramenta de bancada) cada comando inferido, padrões de DPI/botões 7–8, níveis discretos de LOD, limites de macro, comando de reset de fábrica e amostras XML reais em `docs/re/protocol-evidence-matrix.md` — Req: FR-005, FR-007, FR-009, FR-010, FR-012, FR-015, FR-016, SC-010, Constituição IX | Dep: T013 | Critério: nenhum comando ou default entra como `Proven` sem reprodução no hardware real; pontos não confirmados permanecem `Hypothesis` ou `Unknown`. *(Status: `docs/re/protocol-evidence-matrix.md` criado e validado para o subconjunto prioritário 2.4 GHz; comandos de botões/macros/reset/USB/BLE permanecem não comprovados.)*

**Checkpoint**: Evidências de protocolo, diferenças USB/2.4 GHz/BLE, checksum, defaults reais e schema XML documentados com classificação rigorosa.

---

## Phase 3: Arquitetura, Contratos, Domínio Base e Simulador (Foundational)

**Purpose**: Implementar contratos (`traits`), erros tipados, entidades compartilhadas, protocolo abstrato + camada simulada e contratos IPC para desbloquear todas as histórias de usuário em paralelo.

**⚠️ CRITICAL**: Nenhuma tarefa das Fases 4 a 9 (Histórias de Usuário) pode iniciar antes da conclusão das tarefas base desta fase (`T015`–`T019`, `T020`, `T022`–`T024`). Apenas `T021` (protocolo real RS7) aguarda `T014`.

- [X] T015 Definir erros tipados (`TransportError`, `DomainError`) e identificadores base (`ConnectionMode`, `FeatureId`, `SupportLevel`, `ExecutionOrigin`) em `crates/rs7-domain/src/error.rs` e `crates/rs7-domain/src/types.rs` conforme [rust-traits.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/contracts/rust-traits.md) — Req: FR-015..FR-017, Constituição IV, VI, IX | Dep: T001 | Critério: `cargo test -p rs7-domain` valida mapeamento determinístico de variantes de erro sem `panic!`.
- [X] T016 [P] Implementar `DeviceDescriptor` (`device_id`, `mode`, `vendor_id`, `product_id`, `product_name`, `firmware_version`, `capabilities`) e `TransportCapabilities` (`battery_telemetry`, `read_device_config`, `dpi_stages`, `polling_rate`, `sensor_settings`, `debounce`, `button_mapping`, `macro_storage`, `macro_execution`, `factory_reset`) em `crates/rs7-domain/src/device.rs` citando `data-model.md` (`DeviceDescriptor.*`, `TransportCapabilities.*`) — Req: FR-002, FR-015, FR-016 | Dep: T015 | Critério: testes unitários em `crates/rs7-domain/tests/device_capabilities.rs` comprovam inicialização padrão segura como `Unimplemented`.
- [X] T017 [P] Implementar traits puros de comunicação (`DeviceTransport`, `NotificationReceiver`, `DeviceManagerPort`, `PacketInspectorSink`) em `crates/rs7-transport/src/traits.rs` conforme [rust-traits.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/contracts/rust-traits.md) — Req: FR-013, FR-018, Constituição III | Dep: T015, T016 | Critério: `cargo check -p rs7-transport` compila sem dependências de `rs7-protocol`, `hidapi` ou `btleplug`.
- [X] T018 [P] Implementar traits de protocolo (`ChecksumStrategy`, `ProtocolCodec`, `EncodedFrame`, `DecodedPacket`, `ProtocolCommand`) em `crates/rs7-protocol/src/traits.rs` e tabela de capacidades em `crates/rs7-protocol/src/capabilities.rs` — Req: FR-014, FR-016, FR-018, Constituição IV, IX | Dep: T015, T016 | Critério: testes em `crates/rs7-protocol/tests/capabilities_guard.rs` garantem que comandos `Unimplemented` falham antes da serialização.
- [X] T019 [P] Implementar traits de persistência e macros (`ProfileCodec`, `ProfileRepository`, `MacroManagerPort`, `ProfileFormat`) em `crates/rs7-config/src/traits.rs` conforme [rust-traits.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/contracts/rust-traits.md) — Req: FR-010, FR-011, Constituição VIII | Dep: T015 | Critério: `cargo check -p rs7-config` compila isolado de I/O de hardware.
- [X] T020 Implementar contrato de framing abstrato e codec/checksum simulado para testes offline (`SimulatedProtocolCodec`, sem opcodes proprietários) em `crates/rs7-protocol/src/sim_codec.rs` — Req: FR-014, FR-015, FR-018, Constituição V | Dep: T018 | Critério: `cargo test -p rs7-protocol` valida serialização, detecção de checksum inválido (1 bit alterado) e bloqueio de `Unimplemented` em modo `Simulated`.
- [X] T021 Implementar codec e checksum reais do Mouse RS7 (`Rs7ProtocolCodec`, `Rs7ChecksumStrategy`) em `crates/rs7-protocol/src/rs7_codec.rs` e `crates/rs7-protocol/src/rs7_checksum.rs` exclusivamente a partir dos achados `Proven` de `docs/re/protocol-evidence-matrix.md` — Req: FR-014, FR-016, FR-018 | Dep: T014, T018 | Critério: `cargo test -p rs7-protocol` valida cálculo de checksum e framing contra 100% dos vetores reais capturados. *(Escopo 2.4 GHz comprovado: `0x03`, `0x30`, `0xFA/0xD0`, `0x0E`, `0x0F` e `0x23`; recursos não verificados retornam `UnimplementedProtocolFeature`.)*
- [X] T022 Implementar `SimulatedDeviceTransport` no crate dedicado `crates/rs7-simulator/src/lib.rs` (com injeção de falhas `Timeout`, `Disconnected`, `InvalidChecksum`, oscilações de bateria e modo BLE `ConnectedReadOnly`) — Req: FR-015, FR-017, FR-018, RNF04 | Dep: T017, T020 | Critério: `cargo test -p rs7-simulator` verifica envio, resposta simulada e retorno seguro de falhas injetadas sem crash.
- [X] T023 [P] Definir schemas DTO completos (campos/tipos explícitos de todos os commands e events) em `specs/001-mouse-rs7-controller/contracts/tauri-ipc-contract.md` e implementar envelope IPC (`ApiResponse<T>`, `ApiErrorDto`) em `crates/rs7-app/src/ipc.rs` — Req: FR-017, FR-019, Constituição VI | Dep: T015 | Critério: testes de serialização JSON validam todos os códigos de erro recuperáveis (`UNIMPLEMENTED_IN_MODE`, `CHECKSUM_MISMATCH`, `COMMUNICATION_TIMEOUT`, `PERMISSION_DENIED`, `VALIDATION_ERROR`).
- [X] T024 [P] Implementar estrutura base de estado da aplicação (`AppState`), coordenador (`ApplicationService`) e host Tauri em `crates/rs7-app/src/service.rs` e `src-tauri/src/lib.rs` — Req: FR-017, FR-019, Constituição II | Dep: T017, T019, T023 | Critério: `cargo check -p rs7-app -p rs7-tauri` compila sem acoplamento direto com `hidapi`/`btleplug` em `rs7-app`.

**Checkpoint**: Contratos, simulador desacoplado (`T020`+`T022`) e infraestrutura IPC prontos para desbloquear desenvolvimento offline paralelo; `T021` integra vetores reais após `T014`.

---

## Phase 4: User Story 1 — Identificação do Dispositivo, Conexão HID/BLE e Bateria (Priority: P1) 🎯 MVP

**Goal**: Identificar o mouse RS7 em USB, 2.4 GHz ou BLE, gerenciar prioridade (`USB > 2.4 GHz > BLE`) com seletor manual e modo `ConnectedReadOnly`, e monitorar bateria/carregamento de forma assíncrona, estável e resiliente em `< 5 s`.

**Independent Test**: Executar testes offline de `HidAdapter`/`BleAdapter` mockados + `SimulatedDeviceTransport` verificando descoberta em `< 5 s` (`SC-001`), prioridade de conexão, modo `ConnectedReadOnly`, filtragem de oscilações de bateria, preservação de estado em desconexões e exibição na UI sem travamentos.

### Tests for User Story 1

- [X] T025 [P] [US1] Criar testes unitários de `BatteryState` (`status`, `percentage`, `is_charging`, `raw_percentage`, `updated_at_ms`, `stability_window` de `data-model.md`) cobrindo estado inicial `WaitingInitialReading` (`"--%"`), janela de estabilidade contra oscilações `100% <-> 80%` e transição de carregamento em `crates/rs7-domain/tests/battery_tests.rs` — Req: FR-003, SC-008 | Dep: T016 | Critério: `cargo test -p rs7-domain --test battery_tests` aprova todos os cenários de ruído e transição de carregamento.
- [X] T026 [P] [US1] Criar testes de decodificação de identificação e notificações de bateria/carregamento (modo simulado offline + vetores reais pós-`T021`) em `crates/rs7-protocol/tests/battery_protocol_tests.rs` — Req: FR-002, FR-003, FR-014, FR-018 | Dep: T020 | Critério: `cargo test -p rs7-protocol --test battery_protocol_tests` rejeita notificações com checksum inválido e interpreta pacotes válidos.
- [X] T027 [P] [US1] Criar teste de integração de ciclo de vida da conexão, prioridade multi-transporte (`USB > 2.4G > BLE`), seletor manual, fallback `ConnectedReadOnly`, desconexão abrupta e latência inicial `< 5 s` (`SC-001`) com simulador em `crates/rs7-app/tests/connection_lifecycle.rs` — Req: FR-002, FR-004, FR-017, SC-001, SC-002 | Dep: T022, T024 | Critério: `cargo test -p rs7-app --test connection_lifecycle` comprova identificação `< 5 s`, zero panics e preservação de configurações após timeout/desconexão.

### Implementation for User Story 1

- [X] T028 [P] [US1] Implementar `BatteryState` e filtro de estabilidade tecnicamente justificado (`BatteryState.status`, `BatteryState.percentage`, `BatteryState.is_charging`, `BatteryState.raw_percentage`, `BatteryState.updated_at_ms`, `BatteryState.stability_window` de `data-model.md`) em `crates/rs7-domain/src/battery.rs` — Req: FR-003, Constituição V | Dep: T025 | Critério: T025 passa 100% com justificativa documentada em rustdoc.
- [X] T029 [P] [US1] Implementar decodificadores reais de identificação e notificações de bateria comprovados no `Rs7ProtocolCodec` em `crates/rs7-protocol/src/rs7_codec.rs` — Req: FR-002, FR-003, FR-014 | Dep: T014, T021, T026 | Critério: T026 e `rs7_protocol_tests.rs` passam contra vetores reais; modos sem suporte comprovado permanecem `Unimplemented`. *(Status: decodificadores `0x30` e `0xFA/0xD0` implementados e validados em `crates/rs7-protocol/src/rs7_codec.rs` + `rs7_protocol_tests.rs`.)*
- [X] T030 [P] [US1] Implementar núcleo de `HidAdapter` (`impl DeviceTransport`) encapsulando `hidapi` com worker `spawn_blocking`/canal não bloqueante e tradução de erros de permissão (`udev` Linux / Input Monitoring macOS) para `TransportError::PermissionDenied` em `crates/rs7-adapter-hid/src/lib.rs` — Req: FR-001, FR-004, FR-017, Constituição I, III | Dep: T017 | Critério: `cargo test -p rs7-adapter-hid` valida fila assíncrona e mapeamento de erros de permissão sem hardware físico.
- [ ] T031 [US1] Implementar binding de `VID:PID`, seleção de coleção HID (`usage_page`/`usage`) e envio Feature/Output Report reais do RS7 em `crates/rs7-adapter-hid/src/rs7_hid.rs` — Req: FR-002, FR-014, FR-016 | Dep: T014, T030 | Critério: testes unitários em `crates/rs7-adapter-hid` validam filtragem exata de descritores RS7 conforme `docs/re/captures-usb.md` e `docs/re/captures-24g.md`. *(Status: descoberta e testes offline do receptor 2.4 GHz `A8A5:2255` concluídos em `rs7_hid.rs`; USB `A8A4:2255` pendente por ausência de captura USB `T010`.)*
- [X] T032 [P] [US1] Implementar `BleAdapter` (`impl DeviceTransport`) encapsulando `btleplug` (descoberta GATT, notificações quando disponíveis e exposição de `ConnectedReadOnly` / `Unimplemented` quando sem canal proprietário) em `crates/rs7-adapter-ble/src/lib.rs` — Req: FR-001, FR-002, FR-015..FR-017, Constituição I, III | Dep: T012, T017 | Critério: `cargo test -p rs7-adapter-ble` valida descoberta/estado `ConnectedReadOnly` e erros recuperáveis de Bluetooth sem panics. *(Implementado em `ConnectedReadOnly` estrito com escrita bloqueada até validação GATT real em `T012`.)*
- [ ] T033 [US1] Validar comportamento e contingências de acesso exclusivo HID (`SendFeatureReport` vs `SetOutputReport`) e compatibilidade `btleplug` (WinRT/BlueZ/CoreBluetooth) nos 3 SOs registrando ajustes nos adaptadores em `docs/re/transport-os-notes.md` — Req: FR-001, Research §3.1–3.2 | Dep: T030, T032 | Critério: notas de compatibilidade e eventuais fallbacks por SO documentados sem alterar `DeviceTransport`.
- [X] T034 [US1] Implementar `DeviceManager` (`DeviceManagerPort`) em `crates/rs7-app/src/device_manager.rs` consumindo apenas `Arc<dyn DeviceTransport>` (zero dependência de `hidapi`/`btleplug`), com prioridade `USB > 2.4 GHz > BLE`, seletor manual, reconciliação inicial não destrutiva e polling assíncrono provisório de `5–10 s` — Req: FR-002..FR-004, FR-017, RNF02, RNF03, Constituição II, III | Dep: T017, T028, T020 | Critério: T027 passa 100% em modo simulado e `DeviceManager` aceita tanto `SimulatedDeviceTransport` quanto adaptadores reais injetados.
- [X] T035 [US1] Implementar composição de adaptadores reais/simulado no composition root `src-tauri/src/lib.rs`, commands Tauri (`scan_devices`, `connect_device`, `disconnect_device`, `get_session_state`) em `src-tauri/src/commands/device.rs` e emissão de eventos (`device://connection-changed`, `device://battery-updated`, `app://notification`) — Req: FR-002..FR-004, FR-017, Constituição II, III | Dep: T022, T023, T029, T031, T032, T034 | Critério: `cargo test -p rs7-tauri` valida serialização DTO e injeção de transportes sem vazar `hidapi`/`btleplug` para `rs7-app`. *(Composição real HID 2.4 GHz + `SimulationRegistry` e roteamento dual `Rs7ProtocolCodec`/`SimulatedProtocolCodec` concluídos; BLE adiado conforme escopo aprovado.)*
- [X] T036 [US1] Implementar cliente IPC (`frontend/src/services/ipc.ts`) e painel de Status do Dispositivo, Seletor Manual de Transporte/Simulador e Indicador de Bateria (`"--%"` inicial, estado `ConnectedReadOnly`, sem emojis) em `frontend/src/components/DeviceStatusPanel.ts` — Req: FR-002, FR-003, FR-015, FR-019 | Dep: T035 | Critério: UI atualiza bateria/conexão via eventos sem travar e exibe avisos claros de falha/permissão.

**Checkpoint**: MVP funcional — `src-tauri` injeta transportes desacoplados, usuário conecta/simula o RS7 em `< 5 s`, vê modo ativo, matriz de capacidades e bateria estabilizada em tempo real.

---

## Phase 5: User Story 2 — Configuração de Desempenho: DPI, Polling Rate, Sensor e Debounce (Priority: P1)

**Goal**: Permitir validar, configurar e enviar via botão explícito **"Aplicar"** (com indicador de alterações pendentes) estágios de DPI (até 6, 50–26.000 passo 50, cores RGB), Polling Rate (125–8.000 Hz), parâmetros do sensor (LOD, Motion Sync, Angle Snap, Ripple Control) e Debounce (0–20 ms), sem assumir defaults de DPI não comprovados.

**Independent Test**: Testar validações de faixa no domínio, codificação/checksum no protocolo, aplicação via `SimulatedDeviceTransport` (e rejeição quando `Unimplemented` em dado transporte) e controles na UI com validação preventiva e botão "Aplicar".

### Tests for User Story 2

- [X] T037 [P] [US2] Criar testes unitários de `DpiConfiguration`, `DpiStage` e `PerformanceSettings` (`data-model.md §1.4–1.5`) cobrindo limites `50..=26000`, múltiplos de 50, 1–6 estágios, polling `125..=8000 Hz` e debounce `0..=20 ms` em `crates/rs7-domain/tests/performance_tests.rs` — Req: FR-005..FR-008, SC-003 | Dep: T016 | Critério: `cargo test -p rs7-domain --test performance_tests` valida 100% de aceitação/rejeição das faixas.
- [X] T038 [P] [US2] Criar testes de codificação/decodificação e checksum para comandos de DPI, cores RGB, Polling Rate, sensor e Debounce (simulado offline + vetores reais pós-`T021`) em `crates/rs7-protocol/tests/performance_protocol_tests.rs` — Req: FR-005..FR-008, FR-014, FR-016 | Dep: T020 | Critério: `cargo test -p rs7-protocol --test performance_protocol_tests` comprova validação de checksum e bloqueia subcomandos não comprovados.
- [X] T039 [P] [US2] Criar teste de integração de aplicação de desempenho (sucesso em simulador, preservação em falha de envio, bloqueio em modo `Unimplemented`) em `crates/rs7-app/tests/performance_integration.rs` — Req: FR-005..FR-008, FR-016, FR-017 | Dep: T022, T034 | Critério: `cargo test -p rs7-app --test performance_integration` passa integralmente.

### Implementation for User Story 2

- [X] T040 [P] [US2] Implementar `DpiConfiguration` (`stages`, `active_stage_index`), `DpiStage` (`index`, `dpi`, `color_rgb`, `enabled`) e `PerformanceSettings` (`polling_rate_hz`, `lod`, `motion_sync`, `angle_snap`, `ripple_control`, `debounce_ms`) em `crates/rs7-domain/src/performance.rs` citando `data-model.md` (`DpiConfiguration.*`, `DpiStage.*`, `PerformanceSettings.*`) — Req: FR-005..FR-008 | Dep: T037 | Critério: T037 passa 100% sem hardcodear defaults de DPI não comprovados como regra de hardware.
- [ ] T041 [US2] Implementar codificação/decodificação real de comandos de DPI, Polling Rate, sensor (incluindo opções discretas de LOD validadas) e Debounce em `crates/rs7-protocol/src/performance.rs` usando apenas opcodes `Proven` de `docs/re/protocol-evidence-matrix.md` — Req: FR-005..FR-008, FR-014, FR-016 | Dep: T014, T021, T038, T040 | Critério: T038 passa contra vetores reais; parâmetros sem evidência permanecem `Unimplemented`. *(Status: DPI `0x0F`/`0x0E` e Polling Rate `125–1000 Hz` `0x23` implementados em `rs7_codec.rs` e validados no hardware `A8A5:2255`; LOD/Sensor/Debounce permanecem `Unimplemented`.)*
- [X] T042 [US2] Adicionar casos de uso `apply_dpi_config` e `apply_performance_config` em `crates/rs7-app/src/service.rs` e expor commands Tauri correspondentes em `src-tauri/src/commands/performance.rs` conforme contrato DTO — Req: FR-005..FR-008, FR-017 | Dep: T023, T034, T039, T040 | Critério: T039 passa 100%.
- [X] T043 [US2] Implementar tela de Desempenho (estágios DPI 1–6 carregando defaults validados na RE de `docs/re/protocol-evidence-matrix.md` ou leitura do perfil, seletor RGB, Polling Rate, LOD, Motion Sync, Angle Snap, Ripple Control, Debounce, indicador de alterações pendentes e botão **"Aplicar"** sem emojis) em `frontend/src/components/PerformancePanel.ts` — Req: FR-005..FR-008, FR-015, FR-019 | Dep: T036, T042 | Critério: controles fora de faixa são bloqueados preventivamente, alterações só são enviadas no clique de "Aplicar" e recursos `Unimplemented` são sinalizados.

**Checkpoint**: Configuração completa de desempenho funcional e testável independentemente.

---

## Phase 6: User Story 3 — Mapeamento dos Oito Botões com Proteção do Botão Principal (Priority: P2)

**Goal**: Permitir personalizar os 8 botões físicos do Mouse RS7 garantindo que pelo menos um botão permaneça atribuído ao clique principal (`PrimaryClick`), usando mapeamento físico validado pela engenharia reversa sem assumir previamente botões 7 e 8.

**Independent Test**: Testar validação da invariante `PrimaryClick >= 1`, geração de pacote de mapeamento (simulado e `Proven`) e bloqueio protetivo na interface gráfica.

### Tests for User Story 3

- [X] T044 [P] [US3] Criar testes unitários de `ButtonMapping` e `ButtonSlot` (`slots`, `physical_id`, `action` de `data-model.md`) validando os 8 slots e o bloqueio `DomainError::PrimaryButtonProtected` em `crates/rs7-domain/tests/button_mapping_tests.rs` — Req: FR-009, SC-004 | Dep: T016 | Critério: `cargo test -p rs7-domain --test button_mapping_tests` bloqueia 100% das tentativas de remover o último `PrimaryClick`.
- [X] T045 [P] [US3] Criar testes de protocolo para mapeamento de botões e integração com simulador em `crates/rs7-protocol/tests/button_protocol_tests.rs` e `crates/rs7-app/tests/button_integration.rs` — Req: FR-009, FR-014, FR-016 | Dep: T020, T022, T034 | Critério: testes passam em modo simulado e contra vetores reais pós-`T021`, bloqueando ações/botões não suportados.

### Implementation for User Story 3

- [X] T046 [P] [US3] Implementar `ButtonMapping` (`slots`), `ButtonSlot` (`physical_id`, `action`) e `ButtonAction` em `crates/rs7-domain/src/buttons.rs` citando `data-model.md` (`ButtonMapping.*`, `ButtonSlot.*`) — Req: FR-009 | Dep: T044 | Critério: T044 passa 100%.
- [X] T047 [US3] Implementar codificação/decodificação real de mapeamento de botões (incluindo índices reais dos botões 1–8 confirmados em `DeviceDriver.exe`/`YJXUI.dll`) em `crates/rs7-protocol/src/rs7_buttons.rs` conforme `docs/re/protocol-evidence-matrix.md` — Req: FR-009, FR-014, FR-016 | Dep: T014, T021, T045, T046 | Critério: testes de protocolo em T045 e bancada `hardware_hil` passam contra hardware real. *(Status: leitura `0x08` e escrita `0x09` com códigos reais `0x20`/`0x21` validadas ao vivo no hardware `A8A5:2255` `MI_02` com persistência em releitura; modo USB e `MacroRef` seguem `Unimplemented`.)*
- [X] T048 [US3] Adicionar caso de uso e command Tauri `apply_button_mappings` em `crates/rs7-app/src/service.rs` e `src-tauri/src/commands/buttons.rs` conforme contrato DTO — Req: FR-009, FR-017 | Dep: T023, T034, T045, T046 | Critério: integração em T045 passa 100%.
- [X] T049 [US3] Implementar painel de Mapeamento de Botões 1–8 (exibindo posições físicas reais validadas em `docs/re/static-yjxui.md` / `docs/re/protocol-evidence-matrix.md`, botão **"Aplicar"** com estado pendente e alerta de proteção do clique principal sem emojis) em `frontend/src/components/ButtonsPanel.ts` — Req: FR-009, FR-015, FR-019 | Dep: T036, T048 | Critério: usuário personaliza botões secundários e recebe bloqueio explicativo ao tentar remover o último clique principal.

**Checkpoint**: Personalização de botões com invariante de segurança completa e testável isoladamente.

---

## Phase 7: User Story 4 — Gerenciamento e Execução de Macros (Priority: P2)

**Goal**: Permitir criar, editar, excluir e executar até 32 macros com eventos e intervalos em milissegundos, respeitando limites de hardware comprovados na RE vs. simulação.

**Independent Test**: Testar criação/edição/exclusão até o teto estrito de 32 macros, preservação de intervalos em ms, gravação/execução em simulador e interface do editor de macros.

### Tests for User Story 4

- [X] T050 [P] [US4] Criar testes unitários de `MacroDefinition` (`id`, `name`, `repeat_mode`, `events`) e `MacroEvent` (`kind`, `delay_ms`) cobrindo limite máximo de 32 macros (`MacroLimitExceeded`) em `crates/rs7-domain/tests/macro_tests.rs` — Req: FR-010, SC-005 | Dep: T016 | Critério: `cargo test -p rs7-domain --test macro_tests` rejeita a 33ª macro e nomes/sequências inválidos.
- [X] T051 [P] [US4] Criar testes de protocolo e integração de macros (armazenamento/execução via simulador e sinalização explícita quando `Unimplemented`) em `crates/rs7-protocol/tests/macro_protocol_tests.rs` e `crates/rs7-app/tests/macro_integration.rs` — Req: FR-010, FR-014..FR-016 | Dep: T020, T022, T034 | Critério: testes passam 100% respeitando a matriz de capacidades.

### Implementation for User Story 4

- [X] T052 [P] [US4] Implementar `MacroDefinition` (`id`, `name`, `repeat_mode`, `events`), `MacroEvent` (`kind`, `delay_ms`) e `MacroBank` em `crates/rs7-domain/src/macros.rs` citando `data-model.md` (`MacroDefinition.*`, `MacroEvent.*`) — Req: FR-010 | Dep: T050 | Critério: T050 passa 100%.
- [ ] T053 [US4] Implementar codificação/decodificação real de pacotes de macro (respeitando limites reais de eventos/atrasos comprovados na RE) em `crates/rs7-protocol/src/macros.rs` condicionada aos achados `Proven` de `docs/re/protocol-evidence-matrix.md` — Req: FR-010, FR-014, FR-016 | Dep: T014, T021, T051, T052 | Critério: testes de protocolo em T051 passam contra vetores reais.
- [X] T054 [US4] Implementar `MacroManager` (`MacroManagerPort`) em `crates/rs7-app/src/macro_manager.rs` e commands Tauri (`list_macros`, `save_macro`, `delete_macro`, `execute_macro`) em `src-tauri/src/commands/macros.rs` conforme contrato DTO — Req: FR-010, FR-015, FR-017 | Dep: T023, T034, T051, T052 | Critério: integração em T051 passa 100%.
- [X] T055 [US4] Implementar painel Editor e Executor de Macros (até 32 registros, lista ordenada de eventos/delays, indicador real vs. simulado/não implementado, sem emojis) em `frontend/src/components/MacrosPanel.ts` — Req: FR-010, FR-015, FR-019 | Dep: T036, T054 | Critério: UI impede criar >32 macros e preserva eventos/intervalos na edição.

**Checkpoint**: Banco de 32 macros gerenciável e verificável isoladamente.

---

## Phase 8: User Story 5 — Perfis XML/JSON e Restauração de Fábrica (Priority: P2)

**Goal**: Garantir exportação e importação íntegras de perfis completos em XML (compatível com o formato do driver original extraído de `YJXUI.dll`) e JSON canônico, sincronização inicial não destrutiva e restauração de fábrica (`SC-010`).

**Independent Test**: Executar round-trip XML/JSON com todos os campos do `DeviceProfile`, validar rejeição não destrutiva de arquivos corrompidos/fora de faixa, verificar reconciliação `SyncStatus` sem sobrescrita silenciosa e acionar restauração de fábrica com confirmação.

### Tests for User Story 5

- [X] T056 [P] [US5] Criar testes de round-trip e validação negativa (XML/JSON malformado, DPI inválido, >32 macros, remoção de botão principal, referências órfãs) em `crates/rs7-config/tests/profile_codec_tests.rs` — Req: FR-011, SC-006, Constituição VIII | Dep: T019 | Critério: `cargo test -p rs7-config --test profile_codec_tests` confirma 100% de fidelidade em perfis válidos JSON e rejeição sem alterar perfil vigente em inválidos. *(Status: round-trip JSON completo e validação sintática XML implementados; round-trip XML legado aguarda schema de `YJXUI.dll` em `T060`.)*
- [X] T057 [P] [US5] Criar teste de integração de importação/exportação, reconciliação `SyncStatus` sem sobrescrever local/hardware silenciosamente e `restore_factory_defaults` (`SC-010`) com simulador em `crates/rs7-app/tests/profile_integration.rs` — Req: FR-011, FR-012, FR-017, SC-010 | Dep: T022, T034 | Critério: `cargo test -p rs7-app --test profile_integration` confirma preservação em erro e comportamento `SC-010` (sucesso quando suportado / bloqueio quando `Unimplemented`).

### Implementation for User Story 5

- [X] T058 [P] [US5] Implementar `DeviceProfile` (`schema_version`, `profile_name`, `dpi`, `performance`, `buttons`, `macros`, `source_origin`), `SyncStatus` (`LocalOnly`, `InSync`, `Diverged`, `UnverifiedHardwareState`) e validador completo em `crates/rs7-domain/src/profile.rs` citando `data-model.md` (`DeviceProfile.*`, `SyncStatus`) — Req: FR-011, FR-012 | Dep: T040, T046, T052 | Critério: validação integral do perfil cobre todas as invariantes de domínio.
- [X] T059 [P] [US5] Implementar `CanonicalJsonCodec` (`serde_json`) e `LocalProfileRepository` (gravação atômica em diretório de configuração do usuário por SO) em `crates/rs7-config/src/json_codec.rs` e `crates/rs7-config/src/repository.rs` — Req: FR-001, FR-011, Constituição VIII | Dep: T056, T058 | Critério: testes JSON em T056 passam 100%.
- [ ] T060 [US5] Implementar `LegacyXmlCodec` (`quick-xml`) compatível com o formato XML real do driver original mapeado em `docs/re/static-yjxui.md` e `docs/re/protocol-evidence-matrix.md` em `crates/rs7-config/src/xml_codec.rs` — Req: FR-011, Plan §4 | Dep: T009, T014, T056, T058 | Critério: testes XML em T056 passam 100% contra amostras XML reais do driver original. *(Status: contrato `LegacyXmlCodec` com validação sintática via `quick-xml` criado em `xml_codec.rs`; serialização/importação seguem explicitamente bloqueadas como não verificadas até obtenção de amostra XML real de `YJXUI.dll`.)*
- [ ] T061 [US5] Implementar comando real de restauração de fábrica (condicionado a evidência `Proven`, bloqueado como `Unimplemented` caso contrário) em `crates/rs7-protocol/src/factory_reset.rs`, casos de uso em `crates/rs7-app/src/service.rs` e commands Tauri (`export_profile`, `import_profile`, `restore_factory_defaults`) em `src-tauri/src/commands/profile.rs` conforme contrato DTO — Req: FR-011, FR-012, FR-016, SC-010 | Dep: T014, T021, T023, T057, T059, T060 | Critério: T057 passa 100%.
- [X] T062 [US5] Implementar painel de Perfis (Importar/Exportar XML e JSON, diálogo de reconciliação `SyncStatus` sem sobrescrita automática e confirmação de Restauração de Fábrica, sem emojis) em `frontend/src/components/ProfilesPanel.ts` — Req: FR-011, FR-012, FR-019, SC-010 | Dep: T036, T061 | Critério: falhas de importação exibem mensagem clara mantendo configuração anterior intacta.

**Checkpoint**: Persistência XML/JSON compatível, sincronização segura e restauração de fábrica validadas sem perda de dados.

---

## Phase 9: User Story 6 — Inspeção de Comunicação e Transparência do Protocolo (Priority: P3)

**Goal**: Exibir em tempo real comandos, payloads brutos, resultados de validação de checksum e origem (hardware real vs. simulação) para auditoria e diagnóstico.

**Independent Test**: Enviar/receber pacotes reais ou simulados (incluindo um pacote com checksum corrompido) e verificar o registro completo no `PacketInspector` e na tela do Inspetor.

### Tests for User Story 6

- [X] T063 [P] [US6] Criar testes unitários de `PacketInspectionEntry` (`seq_id`, `timestamp_ms`, `direction`, `transport`, `command_code`, `raw_bytes`, `checksum_status`, `execution_mode`, `summary` de `data-model.md`) e buffer circular em `crates/rs7-app/tests/inspector_tests.rs` — Req: FR-013, FR-015, SC-007 | Dep: T017 | Critério: `cargo test -p rs7-app --test inspector_tests` valida registro de `Valid`, `Invalid { expected, actual }`, `RealHardware` e `Simulated`.

### Implementation for User Story 6

- [X] T064 [P] [US6] Implementar `PacketInspectionEntry` (`PacketInspectionEntry.seq_id`, `PacketInspectionEntry.timestamp_ms`, `PacketInspectionEntry.direction`, `PacketInspectionEntry.transport`, `PacketInspectionEntry.command_code`, `PacketInspectionEntry.raw_bytes`, `PacketInspectionEntry.checksum_status`, `PacketInspectionEntry.execution_mode`, `PacketInspectionEntry.summary` conforme `data-model.md`) e `PacketInspector` (`impl PacketInspectorSink`) em `crates/rs7-app/src/inspector.rs` — Req: FR-013, FR-015 | Dep: T063 | Critério: T063 passa 100%.
- [X] T065 [US6] Integrar gravação automática de entrada/saída no `DeviceManager::dispatch` e loop de notificações, expondo commands (`get_packet_log`, `clear_packet_log`) e evento `protocol://packet-logged` em `crates/rs7-app/src/device_manager.rs` e `src-tauri/src/commands/inspector.rs` conforme contrato DTO — Req: FR-013, FR-014 | Dep: T023, T034, T064 | Critério: todo pacote trafegado ou rejeitado por checksum gera evento correspondente sem bloquear I/O.
- [X] T066 [US6] Implementar painel Inspetor de Comunicação (tabela de pacotes com filtro por direção/status de checksum/origem real vs. simulado e visualização hexadecimal, sem emojis) em `frontend/src/components/InspectorPanel.ts` — Req: FR-013, FR-015, FR-019 | Dep: T036, T065 | Critério: pacotes inválidos são destacados visualmente e origem simulada vs. real fica explícita.

**Checkpoint**: Todas as 6 Histórias de Usuário (`US1`–`US6`) implementadas e testáveis offline com simulador.

---

## Phase 10: Validação Física, Multiplataforma e Finalização (Polish & Cross-Cutting Concerns)

**Purpose**: Executar validação no dispositivo físico RS7 (com medição de latência `< 5 s` e confirmação de `SC-010`), validar empacotamento/permissões em Windows, Linux e macOS, auditar conformidade visual/constitucional e finalizar documentação.

- [X] T067 [P] Criar e executar testes automatizados do frontend Web (contrato de DTOs IPC, validação preventiva de formulários, indicador de pendência do botão "Aplicar", ausência estrita de emojis na UI e rótulos `Proven`/`Simulated`/`Unimplemented`) em `frontend/tests/ui_contracts.test.ts` — Req: FR-015, FR-019, SC-009 | Dep: T036, T043, T049, T055, T062, T066 | Critério: `npm test` em `frontend/` passa 100% e verificação AST/regex garante zero emojis na UI.
- [ ] T068 [P] Criar suíte de testes de bancada para hardware físico (`#[ignore = "requires physical RS7 hardware"]`) cobrindo latência `< 5 s` (`SC-001`), bateria, DPI, polling, sensor, debounce, 8 botões, macros, reset (`SC-010`) e checksum em USB, 2.4 GHz e BLE em `crates/rs7-app/tests/hardware_hil.rs` — Req: FR-002..FR-016, SC-001, SC-010, Plan §Testes Camada 7 | Dep: T014, T021, T031, T035, T042, T048, T054, T061, T065 | Critério: execução controlada com RS7 físico confirma comportamento real e promove apenas comandos validados para `Proven`. *(Status: `crates/rs7-app/tests/hardware_hil.rs` recuperado e compilado com `#[ignore]`; execução ao vivo aguarda dispositivo físico RS7 nesta bancada.)*
- [ ] T069 Validar compatibilidade e empacotamento multiplataforma (`cargo test --workspace` + `cargo tauri build`) em Windows, Linux (incluindo regras `udev` em `packaging/linux/99-mouse-rs7.rules` e verificação BlueZ) e macOS (incluindo `Info.plist` com `NSBluetoothAlwaysUsageDescription` e guia Input Monitoring) — Req: FR-001, SC-009, Constituição I | Dep: T033, T067 | Critério: builds e suítes offline passam nos 3 sistemas operacionais; instaladores executam em modo simulado e reportam permissões faltantes graciosamente. *(Status: `packaging/linux/99-mouse-rs7.rules` criado e suíte offline aprovada no Windows; builds nativos Linux/macOS aguardam execução em CI/runners dedicados.)*
- [X] T070 [P] Atualizar documentação pública (`README.md`, `rustdoc` dos traits e módulos públicos, guia de permissões SO e matriz final `Proven` / `Simulated` / `Unimplemented` em `docs/protocol-support-matrix.md`) — Req: FR-015, FR-016, Constituição VII, IX | Dep: T068, T069 | Critério: `cargo doc --workspace --no-deps` gera documentação sem warnings e matriz final reflete exclusivamente evidências verificadas.
- [ ] T071 Executar validação final de ponta a ponta conforme [quickstart.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/quickstart.md) e auditoria de conformidade constitucional (zero `hidapi`/`btleplug` em `rs7-app`/`rs7-domain`/`rs7-protocol`/`rs7-config`, zero dependência de REA no runtime, zero crashes em falhas injetadas) — Req: Constituição I–X, SC-001..SC-010 | Dep: T067, T069, T070 | Critério: 100% dos checks offline em CI e checklist final aprovados sem desvios.

---

## Dependencies & Execution Order

### Phase Dependencies (Grafo de Dependências)

```text
Phase 1 (Setup: T001-T004)
   │
   ├──► Phase 2 (Engenharia Reversa REA: T005-T014) ──[BLOQUEIA T021, T029, T031, T041, T047, T053, T060, T061]──┐
   │                                                                                                            ▼
   └──► Phase 3 (Fundação Offline: T015-T020, T022-T024) ◄───[T021 entra após T014]─────────────────────────────┘
           │
           ├──► Phase 4 [US1 - P1 MVP]: Conexão HID/BLE & Bateria (T025-T036)
           │       │
           │       ├──► Phase 5 [US2 - P1]: DPI, Polling, Sensor & Debounce (T037-T043)
           │       ├──► Phase 6 [US3 - P2]: Mapeamento 8 Botões (T044-T049)
           │       ├──► Phase 7 [US4 - P2]: Macros até 32 (T050-T055)
           │       ├──► Phase 8 [US5 - P2]: Perfis XML/JSON & Reset (T056-T062)
           │       └──► Phase 9 [US6 - P3]: Inspetor de Comunicação (T063-T066)
           │
           └──► Phase 10 (Validação Física HIL, Multiplataforma & Finalização: T067-T071)
```

### Bloqueios Explícitos por Engenharia Reversa

- `T021` (`Rs7ProtocolCodec` e `Rs7ChecksumStrategy`) **bloqueada por** `T014` (validação experimental de checksum/estrutura).
- `T029`, `T031`, `T041`, `T047`, `T053`, `T061` (decodificadores/codificadores reais e binding HID RS7) **bloqueadas por** `T014` (`docs/re/protocol-evidence-matrix.md`) e `T021`.
- `T032` (`BleAdapter`) **bloqueada por** `T012` (`docs/re/captures-ble.md`).
- `T060` (`LegacyXmlCodec`) **bloqueada por** `T009` (`YJXUI.dll` XML mapping) e `T014` (amostras XML reais validadas).
- **Trilha Offline Paralela Desbloqueada**: `T020` (`SimulatedProtocolCodec`) + `T022` (`SimulatedDeviceTransport` em `rs7-simulator`) permitem implementar e testar domínio, JSON, `DeviceManager`, IPC, Inspetor e toda a UI das fases `US1`–`US6` em paralelo enquanto a Fase 2 ocorre.

### Parallel Opportunities per Story

- **Phase 2 (RE)**: `T008` (`DeviceDriver.exe`) e `T009` (`YJXUI.dll`) correm em paralelo após `T007`; `T011` (2.4 GHz) e `T012` (BLE) correm em paralelo com/após `T010` (USB).
- **Phase 3 (Foundational)**: `T016`–`T019` (traits/tipos), `T020` (simulado), `T023`–`T024` (IPC/app base) rodam sem bloquear por `T014`.
- **Phase 4 (`US1`)**: `T025`–`T027` (testes), `T028` (`BatteryState`), `T030` (`HidAdapter` base) e `T032` (`BleAdapter`) avançam em paralelo por crates distintos.
- **Phases 5–9 (`US2`–`US6`)**: Uma vez concluída a fundação de `US1` (`T034`–`T036`), domínio, persistência JSON, inspetor e telas das histórias `US2`–`US6` podem progredir em paralelo por desenvolvedores distintos.

---

## Parallel Example: User Story 1 (`US1` - MVP)

```text
# Rodada paralela 1 (Testes US1 offline com simulador):
T025: crates/rs7-domain/tests/battery_tests.rs
T026: crates/rs7-protocol/tests/battery_protocol_tests.rs
T027: crates/rs7-app/tests/connection_lifecycle.rs

# Rodada paralela 2 (Implementação desacoplada por crate):
T028: crates/rs7-domain/src/battery.rs
T030: crates/rs7-adapter-hid/src/lib.rs
T032: crates/rs7-adapter-ble/src/lib.rs
```

---

## Implementation Strategy

### MVP First (Phase 1 + Phase 2 + Phase 3 + User Story 1)
1. Concluir **Phase 1 (Setup)** e **Phase 2 (Engenharia Reversa com REA sobre `DeviceDriver.exe` e `YJXUI.dll`)** em paralelo com o núcleo simulado da **Phase 3**.
2. Validar offline **Phase 3 (`T020`+`T022`)** e entregar **Phase 4 (`US1` — Conexão HID/BLE injetada via `src-tauri` & Bateria `< 5 s`)** como MVP funcional.

### Incremental Delivery
1. `MVP` (`US1`): Descoberta de dispositivo, prioridade de transporte, bateria assíncrona estável sem travar UI.
2. `Incremento Desempenho` (`US2`): DPI (até 6 estágios), Polling Rate, sensor, Debounce e botão "Aplicar".
3. `Incremento Personalização & Backup` (`US3` + `US4` + `US5`): 8 botões com proteção do clique principal, 32 macros, perfis XML/JSON e restauração de fábrica (`SC-010`).
4. `Incremento Diagnóstico & Multiplataforma` (`US6` + `Phase 10`): Inspetor de pacotes/checksum, suíte `#[ignore]` em hardware físico e validação cruzada Windows/Linux/macOS.
