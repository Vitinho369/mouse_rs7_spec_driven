# Implementation Plan: Mouse RS7 Controller

**Branch**: `001-mouse-rs7-controller` | **Date**: 2026-11-26 | **Spec**: [spec.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/spec.md)

**Input**: Feature specification from [spec.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/spec.md) e Constituição do projeto em [constitution.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/.specify/memory/constitution.md) (`v1.0.0`).

> **Escopo desta entrega**: Este documento e seus artefatos associados (`research.md`, `data-model.md`, `contracts/*`, `quickstart.md`) definem exclusivamente o planejamento técnico e arquitetural. Nenhum código de produção foi implementado nesta etapa.

## Summary

Construir uma aplicação desktop multiplataforma (**Windows, Linux e macOS**) com **Tauri 2.0**, backend em **Rust** e **Frontend Web** tipado (layout desktop fiel ao utilitário original e sem emojis) para configurar e monitorar o mouse **RS7** via **HID** (USB e wireless 2.4 GHz) e **BLE GATT**, com importação/exportação em **XML** (compatível com o formato do driver original) e **JSON**.

O núcleo da arquitetura isola regras de domínio e protocolo proprietário atrás de `traits` Rust, garantindo validação obrigatória de checksum, execução assíncrona sem bloqueio de UI, resiliência sem crashes diante de falhas de hardware, testabilidade integral via **Simulation Module** sem mouse conectado e distinção rigorosa entre funcionalidades **comprovadas em hardware**, **simuladas** e **não implementadas/não verificadas**. Toda descoberta de protocolo será conduzida previamente com o toolkit **REA** (`morluto/rea`) e ferramentas complementares de captura, sem introduzir dependência do REA no produto final.

## Technical Context

**Language/Version**: Rust (stable, Edition 2021/2024) no backend e core; TypeScript + HTML/CSS no frontend web.

**Primary Dependencies**:
- **Shell & IPC**: Tauri 2.0 (`tauri`, runtime assíncrono `tokio`).
- **HID (USB / 2.4 GHz)**: `hidapi` (isolado no módulo `HidAdapter`).
- **BLE GATT**: `btleplug` (isolado no módulo `BleAdapter`).
- **Serialização**: `serde`, `serde_json`, `quick-xml` (com feature `serialize`).
- **Engenharia Reversa (apenas tempo de investigação)**: `rea-agents` (`morluto/rea` v6.10.1), Ghidra + JDK 64-bit, Frida, Wireshark/USBPcap/`usbmon`/`tshark`, `btmon`/nRF Connect.

**Storage**: Arquivos locais de perfil do usuário e backups exportados em **XML** (compatível com o driver original) e **JSON** (esquema canônico).

**Testing**: `cargo test` (unitários puros, propriedades/round-trip, integração com `SimulatedDeviceTransport`), testes de UI/contrato IPC e suíte manual/hardware marcada como `#[ignore]` para validação física nos 3 transportes.

**Target Platform**: Desktop multiplataforma — Windows 10/11 (x64), Linux (x64/ARM64 com `hidraw`/udev e BlueZ) e macOS (Intel/Apple Silicon com IOKit/CoreBluetooth).

**Project Type**: Aplicação desktop multiplataforma (workspace Rust modular + frontend web embarcado no Tauri 2.0).

**Performance Goals**: Atualização contínua e não bloqueante de bateria e status de conexão (`RNF02`), identificação inicial em até `< 5 s` (`SC-001`), UI responsiva a 60 fps mesmo durante timeouts/desconexões de I/O.

**Constraints**: Zero dependências de `hidapi`/`btleplug` na lógica de negócio e UI; zero comandos inventados (`Princípio IX`); zero crashes por falhas de comunicação (`Princípio VI`); compatibilidade com XML do driver original; REA proibido como dependência de runtime.

**Scale/Scope**: 1 dispositivo ativo por sessão (selecionável entre múltiplos transportes detectados), até 6 estágios de DPI (50–26.000, passo 50), 7 taxas de polling (125–8.000 Hz), 8 botões físicos com proteção do clique principal, até 32 macros e inspetor contínuo de pacotes.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Princípio | Critério de Verificação no Plano | Status |
|---|---|---|
| **I. Arquitetura Multiplataforma** | Tauri 2.0 + `hidapi` + `btleplug` suportam Windows, Linux e macOS; particularidades de SO (udev, permissões macOS, coleções HID Windows) isoladas nos adaptadores. | **PASS** |
| **II. Separação de Responsabilidades** | Frontend Web ↔ IPC (`Application Layer`) ↔ Domínio (`Configuration`/`Macro`) ↔ `Protocol` ↔ `Communication Layer` (`DeviceTransport`). | **PASS** |
| **III. Abstração de Hardware** | `DeviceTransport` (trait) encapsula `HidAdapter`, `BleAdapter` e `SimulatedDeviceTransport`; crates de domínio e UI não importam `hidapi` nem `btleplug`. | **PASS** |
| **IV. Segurança de Comunicação** | `ProtocolCodec` valida limites antes de serializar e aplica `ChecksumStrategy` na entrada e na saída; pacotes inválidos são rejeitados antes de atingir hardware ou estado. | **PASS** |
| **V. Testabilidade** | `rs7-protocol`, `rs7-domain` e `rs7-config` são puros e determinísticos; `SimulatedDeviceTransport` permite integração completa via `cargo test` sem hardware físico. | **PASS** |
| **VI. Confiabilidade** | Erros tipados (`TransportError`, `DomainError`) propagados como envelopes IPC recuperáveis; nenhuma chamada de I/O usa `unwrap()`/`expect()` e o perfil ativo é preservado. | **PASS** |
| **VII. Manutenibilidade** | Workspace Rust organizado por responsabilidades coesas, traits extensíveis, documentação pública e registro explícito de evidências de RE. | **PASS** |
| **VIII. Integridade das Configurações** | Importação XML/JSON valida sintaxe, esquema e faixas de domínio em buffer antes de substituir o `DeviceProfile` ativo; falhas mantêm o estado anterior intacto. | **PASS** |
| **IX. Compatibilidade de Protocolo** | Matriz `TransportCapabilities` marca cada recurso por modo como `Proven`, `Simulated` ou `Unimplemented`; recursos desconhecidos são bloqueados e sinalizados na UI. | **PASS** |
| **X. Qualidade e Testes Automatizados** | Plano de testes em camadas cobrindo protocolo, checksum, serialização, regras de domínio, simulação de falhas, integração e validação física controlada. | **PASS** |

*Reavaliação pós-Phase 1*: Todos os artefatos (`research.md`, `data-model.md`, `contracts/rust-traits.md`, `contracts/tauri-ipc-contract.md`, `quickstart.md`) preservam integralmente os 10 gates sem violações na tabela de Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/001-mouse-rs7-controller/
├── plan.md                        # Este plano técnico
├── research.md                    # Análise do REA, estratégia RE, stack e decisões
├── data-model.md                  # Entidades de domínio, invariantes e máquinas de estado
├── quickstart.md                  # Guia de validação offline, multiplataforma e hardware
└── contracts/
    ├── rust-traits.md             # Traits e contratos de fronteira entre módulos Rust
    └── tauri-ipc-contract.md      # Contrato de commands e events entre Rust e Web Frontend

docs/
├── re/                            # Evidências de RE (DeviceDriver.exe, YJXUI.dll, capturas USB/2.4G/BLE)
└── protocol-support-matrix.md     # Matriz final Proven / Simulated / Unimplemented

packaging/
└── linux/
    └── 99-mouse-rs7.rules         # Regras udev para acesso hidraw sem root
```

### Source Code (repository root)

```text
crates/
├── rs7-domain/                    # Entidades, validações (DPI, 8 botões, 32 macros), filtro de bateria
├── rs7-protocol/                  # ProtocolCodec, ChecksumStrategy, matriz Proven/Simulated/Unimplemented
├── rs7-config/                    # ConfigurationManager: LegacyXmlCodec (quick-xml) + CanonicalJsonCodec
├── rs7-transport/                 # Traits puros DeviceTransport/PacketInspectorSink (sem hidapi/btleplug/protocol)
├── rs7-simulator/                 # SimulatedDeviceTransport desacoplado para testes offline e injeção de falhas
├── rs7-adapter-hid/               # HidAdapter (hidapi) para USB & 2.4 GHz + diagnósticos por SO
├── rs7-adapter-ble/               # BleAdapter (btleplug) para BLE GATT + fallback ConnectedReadOnly
└── rs7-app/                       # Application Layer, DeviceManager (injeta dyn DeviceTransport), MacroManager, Inspector

src-tauri/                         # Composition root Tauri 2.0: instancia HidAdapter/BleAdapter/Simulator, commands/events
└── tests/                         # Testes de integração da camada Tauri IPC

frontend/                          # Frontend Web (TypeScript + HTML/CSS desktop fiel, sem emojis)
├── src/
│   ├── components/                # Painéis: Dispositivo/Bateria, DPI/Sensor, Botões, Macros, Perfis, Inspetor
│   ├── services/                  # Cliente tipado do contrato Tauri IPC (invoke + listen)
│   └── state/                     # Estado reativo sincronizado com snapshots e eventos do backend
└── tests/                         # Testes de contrato de UI e renderização sem emojis
```

**Structure Decision**: Adotar um **Cargo Workspace multi-crate + `src-tauri/` (composition root) + `frontend/`**. Somente `src-tauri` instancia e conecta `rs7-adapter-hid`, `rs7-adapter-ble` e `rs7-simulator`, injetando `Arc<dyn DeviceTransport>` em `rs7-app`. Dessa forma, `rs7-domain`, `rs7-protocol`, `rs7-config`, `rs7-transport` e `rs7-app` **não possuem** dependência direta de `hidapi`, `btleplug` ou `tauri`, impondo o desacoplamento em tempo de compilação.

---

## Arquitetura Geral, Tecnológica e Fluxos (Diagramas)

### 1. Diagrama da Arquitetura Geral

```mermaid
flowchart TB
    User["Usuário (Desktop Windows / Linux / macOS)"] --> Frontend["Frontend Web (UI Tauri WebView)"]
    Frontend <-->|"Tauri IPC (Commands / Events)"| AppLayer["Application Layer (Fachada & Orquestração)"]

    subgraph Core["Núcleo Independente de Hardware"]
        AppLayer --> ConfigMgr["Configuration Manager (XML / JSON)"]
        AppLayer --> MacroMgr["Macro Manager (até 32 macros)"]
        AppLayer --> DevMgr["Device Manager (Prioridade & Ciclo de Vida)"]
        AppLayer --> Inspector["Packet Inspector (Log RF11)"]
        DevMgr --> Protocol["Protocol Module (Codec, Checksum, Capacidades)"]
    end

    DevMgr --> CommTrait["Communication Layer (Trait DeviceTransport)"]

    subgraph Transports["Adaptadores e Simulação"]
        CommTrait --> HidAdapter["HID Adapter (USB & 2.4 GHz)"]
        CommTrait --> BleAdapter["BLE Adapter (Bluetooth LE GATT)"]
        CommTrait --> SimModule["Simulation Module (Offline / Testes)"]
    end

    HidAdapter --> OS_HID["Driver HID do SO"]
    BleAdapter --> OS_BLE["Stack BLE do SO"]
```

### 2. Diagrama da Arquitetura Tecnológica

```mermaid
flowchart LR
    subgraph UI["Frontend Web (WebView2 / WebKitGTK / WKWebView)"]
        TS["TypeScript + CSS Desktop (sem emojis)"]
        IPC_Client["Tauri invoke / listen"]
        TS --> IPC_Client
    end

    subgraph TauriHost["Tauri 2.0 Composition Root (Rust + Tokio)"]
        IPC_Server["tauri::command + AppHandle::emit"]
        AppCore["rs7-app + rs7-domain + rs7-protocol"]
        Serial["rs7-config (quick-xml + serde_json)"]
        IPC_Client <--> IPC_Server
        IPC_Server --> AppCore
        AppCore --> Serial
    end

    subgraph HardwareIO["Camada de I/O Injetada pelo Composition Root"]
        HID["rs7-adapter-hid (hidapi + spawn_blocking)"]
        BLE["rs7-adapter-ble (btleplug async)"]
        SIM["rs7-simulator (SimulatedDeviceTransport)"]
        IPC_Server --> HID
        IPC_Server --> BLE
        IPC_Server --> SIM
    end

    HID --> WinHID["Windows HID / Linux hidraw / macOS IOHIDManager"]
    BLE --> WinBLE["WinRT BLE / Linux BlueZ / macOS CoreBluetooth"]
```

### 3. Diagrama de Módulos e Responsabilidades (Dependências Estritas)

```mermaid
flowchart TB
    Tauri["src-tauri (Composition Root Tauri 2.0)"] --> App["rs7-app (Application Layer, DeviceManager, MacroManager, Inspector)"]
    Tauri --> AdpHid["rs7-adapter-hid (hidapi)"]
    Tauri --> AdpBle["rs7-adapter-ble (btleplug)"]
    Tauri --> Sim["rs7-simulator (SimulatedDeviceTransport)"]

    App --> Domain["rs7-domain (Entidades, Invariantes, Filtro Bateria)"]
    App --> Config["rs7-config (XmlLegacy + JsonCanonical)"]
    App --> Protocol["rs7-protocol (Codec + Checksum + Matriz Suporte)"]
    App --> Transport["rs7-transport (Traits puros DeviceTransport / Inspector)"]

    Config --> Domain
    Protocol --> Domain
    Transport --> Domain
    Sim --> Transport
    Sim --> Protocol
    AdpHid --> Transport
    AdpBle --> Transport
```

### 4. Diagrama do Fluxo de Comunicação (Envio Seguro, Notificação Assíncrona e Inspetor)

```mermaid
sequenceDiagram
    participant UI as Frontend Web
    participant App as Application Layer
    participant DM as Device Manager
    participant Proto as Protocol Module
    participant Tr as DeviceTransport (HID/BLE/Sim)
    participant Insp as Packet Inspector

    Note over UI,Tr: Fluxo 1: Envio de Configuração com Validação e Checksum
    UI->>App: invoke("apply_dpi_config", dto)
    App->>App: Validar faixas em rs7-domain (50..26000, passo 50)
    App->>DM: dispatch(SetDpiStages)
    DM->>Proto: encode_command(mode, SetDpiStages)
    alt Comando Unimplemented no modo atual
        Proto-->>DM: Err(UnimplementedProtocolFeature)
        DM-->>App: Erro recuperável (sem tocar hardware)
        App-->>UI: { ok: false, error: UNIMPLEMENTED_IN_MODE }
    else Comando Proven ou Simulated
        Proto-->>DM: EncodedFrame (com checksum calculado)
        DM->>Insp: record(Outbound, raw_bytes, Valid)
        Insp-->>UI: emit("protocol://packet-logged")
        DM->>Tr: transceive(frame, timeout_ms)
        alt Falha / Timeout / Desconexão
            Tr-->>DM: Err(Timeout | IoFailure)
            DM-->>App: Preservar perfil local + reportar erro
            App-->>UI: { ok: false, error: COMMUNICATION_TIMEOUT }
        else Resposta Recebida
            Tr-->>DM: raw_response
            DM->>Proto: decode_packet(mode, raw_response)
            Proto->>Proto: Verificar checksum obrigatório
            DM->>Insp: record(Inbound, raw_response, Valid/Invalid)
            Insp-->>UI: emit("protocol://packet-logged")
            DM-->>App: Ok(CommandOutcome)
            App-->>UI: { ok: true, data: outcome }
        end
    end

    Note over DM,UI: Fluxo 2: Notificação Assíncrona de Bateria (Não Bloqueante)
    Tr-->>DM: PacketNotification (bateria/carregamento)
    DM->>Proto: decode_packet(mode, bytes)
    DM->>Insp: record(Inbound, bytes, Valid)
    DM->>App: Atualizar BatteryState (filtro anti-ruído)
    App-->>UI: emit("device://battery-updated")
```

---

## Avaliação dos Componentes Propostos e Ajustes Arquiteturais

| Componente Proposto | Avaliação | Ajuste Arquitetural Recomendado |
|---|---|---|
| **Application Layer** | **Necessário** | Manter como **fachada fina** (`rs7-app`), apenas traduzindo DTOs do Tauri IPC para casos de uso de domínio, emitindo eventos e coordenando chamadas. Evitar que acumule lógica de protocolo ou parsing XML. |
| **Device Manager** | **Necessário** | Centraliza descoberta multi-transporte via trait `DeviceTransport` (injetado por `src-tauri`, sem acoplamento a `hidapi`/`btleplug`), política de prioridade (`USB > 2.4 GHz > BLE`), reconciliação não destrutiva de estado ao conectar e loop assíncrono de bateria. |
| **Communication Layer** | **Necessário** | Materializada no crate `rs7-transport` contendo apenas traits puros (`DeviceTransport`, `PacketInspectorSink`) sem depender de `rs7-protocol`, `hidapi` ou `btleplug`. |
| **HID Adapter** | **Necessário** | `rs7-adapter-hid` encapsula `hidapi` com worker dedicado (`spawn_blocking`/canal) e trata especificidades de OS (seleção de `usage_page`/`usage` no Windows, diagnóstico de `udev` no Linux, Input Monitoring no macOS), ligado no composition root `src-tauri`. |
| **BLE Adapter** | **Necessário** | `rs7-adapter-ble` encapsula `btleplug` (async), ligado no composition root `src-tauri`. Caso a investigação com REA comprove que o modo BLE expõe apenas HID padrão sem canal de configuração proprietário, expõe estado `ConnectedReadOnly` e capacidades `Unimplemented`. |
| **Protocol Module** | **Necessário** | Crate puro `rs7-protocol` (sem I/O, sem async obrigatório), responsável por `ProtocolCodec`, `ChecksumStrategy` e tabela de capacidades por modo (`Proven`/`Simulated`/`Unimplemented`). |
| **Configuration Manager** | **Necessário** | Crate `rs7-config` com dois codecs explícitos (`LegacyXmlCodec` compatível com o driver original + `CanonicalJsonCodec`), validação atômica pré-aplicação e repositório local de perfis. |
| **Macro Manager** | **Necessário** | Integrado ao domínio/aplicação (`rs7-domain` + `rs7-app`): impõe limite de 32 macros, valida eventos/delays e distingue execução/gravação em hardware (quando comprovada) de simulação. |
| **Simulation Module** | **Necessário** | Isolado no crate dedicado `rs7-simulator` (`SimulatedDeviceTransport` implementando `DeviceTransport`), evitando código especial nos serviços e evitando dependência `rs7-transport -> rs7-protocol`; permite injetar ruído de bateria, timeouts, desconexões e checksums inválidos. |
| **Frontend** | **Necessário** | SPA desktop em TypeScript sem emojis, alinhada visualmente ao driver original, consumindo exclusivamente `contracts/tauri-ipc-contract.md` e desabilitando/rotulando controles não implementados conforme `TransportCapabilities`. |
| **+ Packet Inspector (Ajuste)** | **Adicionado** | Embora não listado entre os 10 nomes iniciais, o **RF11** exige inspeção de comandos, payloads e status de checksum em tempo real. Foi formalizado como `PacketInspectorSink` observado diretamente no `DeviceManager` / `Protocol Module`. |

---

## Plano de Implementação do Protocolo em Rust e Cobertura das Funcionalidades

### Estratégia de Implementação do Protocolo (`rs7-protocol`)

1. **Separação em Submódulos**:
   - `capabilities`: tabela estática por `(ConnectionMode, FeatureId) -> SupportLevel` (`Proven`, `Simulated`, `Unimplemented`), atualizada exclusivamente quando houver evidência da engenharia reversa.
   - `checksum`: implementações isoladas de `ChecksumStrategy` (somente ativadas para pacotes/formatos comprovados na Fase D da RE).
   - `codec`: funções puras `encode_command` e `decode_packet` com testes determinísticos baseados em vetores hexadecimais reais capturados pelo REA/USBPcap.
   - `commands`: enum tipado de comandos do RS7; comandos ainda não descobertos não recebem opcodes chutados — retornam `TransportError::UnimplementedProtocolFeature`.
2. **Cobertura das Funcionalidades (RF01–RF11)**:
   - **RF01 / RF02 (Conexão & Bateria)**: Descoberta contínua/sob demanda por transporte; leitura não bloqueante de notificações ou polling espaçado provisório de `5–10 s` em `tokio::time::interval`; filtro de estabilidade em `rs7-domain` (justificado contra quedas transitórias de tensão sob carga/RF como `100% <-> 80%`) e estado explícito `WaitingInitialReading` antes do primeiro pacote válido.
   - **RF03–RF06 (DPI, Polling Rate, Sensor, Debounce)**: Validação estrita em `rs7-domain` (`50..=26000` passo 50 até 6 estágios com cores RGB; 7 opções de polling; parâmetros LOD/Motion Sync/Angle Snap/Ripple Control condicionados à RE; debounce `0..=20 ms`), transmissão explícita via botão **"Aplicar"** com indicador de alterações pendentes.
   - **RF07 (8 Botões)**: Slots `1..=8` com invariante `PrimaryClick >= 1`; atribuição física padrão dos botões (incluindo 7–8) condicionada à comprovação na RE.
   - **RF08 (32 Macros)**: Banco de até 32 macros com eventos e intervalos em ms; gravação em dispositivo ou execução conforme suporte real verificado por transporte.
   - **RF09 / RF10 (Perfis XML/JSON & Restauração de Fábrica)**: Codecs XML (compatível com o driver original) e JSON com validação completa pré-aplicação; restauração com confirmação explícita (condicionada à confirmação do comando no hardware).
   - **RF11 (Inspetor de Comunicação)**: Buffer circular em memória + stream de eventos `protocol://packet-logged` mostrando direção, modo, comando, payload hex, resultado do checksum e origem (`RealHardware` vs `Simulated`).

---

## Estratégia de Testes e Validação

Detalhes executáveis estão documentados em [quickstart.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/quickstart.md).

| Camada de Teste | Escopo | Requer Hardware? | Diferenciação de Status |
|---|---|---|---|
| **1. Unitários de Protocolo e Checksum** (`rs7-protocol`) | Vetores hexadecimais reais da RE, cálculo/verificação de checksum, bit-flip detection, rejeição de `Unimplemented`. | Não | Valida lógica exata de bytes contra vetores comprovados. |
| **2. Envio e Interpretação de Pacotes** (`rs7-protocol` + `rs7-transport`) | `encode_command` -> `SimulatedDeviceTransport` -> `decode_packet` incluindo notificações de bateria. | Não | Marcado como `Simulated` no `PacketInspector`. |
| **3. Serialização XML e JSON** (`rs7-config`) | Round-trip de `DeviceProfile` em XML legado e JSON canônico; arquivos corrompidos/inválidos preservando estado. | Não | Valida integridade semântica independente de hardware. |
| **4. Regras de Negócio** (`rs7-domain`) | DPI (50–26k passo 50, máx 6), Polling, Debounce (0–20 ms), proteção do botão principal, máx 32 macros, histerese de bateria. | Não | 100% determinístico em `cargo test`. |
| **5. Integração entre Módulos** (`rs7-app`) | Fluxo completo `Application Layer -> DeviceManager -> Protocol -> Simulator -> Inspector -> Config`, injetando timeouts e desconexões. | Não | Verifica resiliência sem crashes e preservação de estado. |
| **6. Simulação de Hardware** (`SimulatedDeviceTransport`) | Emula cenários USB, 2.4 GHz, BLE read-only, saltos de bateria e falhas de checksum para validação de UI e backend. | Não | Explicitamente rotulado como `Simulated`. |
| **7. Dispositivo Físico (HIL / Bancada)** | Suíte `#[ignore]` executada com RS7 real em USB, 2.4 GHz e BLE, comparando respostas reais com capturas da RE. | **Sim** | Único critério que promove recurso de `Unverified`/`Simulated` para `Proven`. |
| **8. Multiplataforma** | CI matrix Windows + Linux + macOS executando testes offline e builds Tauri 2.0, mais checklist manual de permissões (udev / Input Monitoring / BlueZ). | Parcial (build/offline em CI; hardware por SO) | Garante compilação e execução consistente nos 3 SOs. |

---

## Riscos Técnicos, Dependências e Ambiguidades Pendentes

### Riscos e Dependências Técnicas

1. **Dependência crítica da Engenharia Reversa (Bloqueante para `Proven`)**: Nenhum comando real do protocolo deve ser codificado antes da captura real com REA + USBPcap/Frida/btmon. *Mitigação*: Construir primeiro o núcleo, contratos, domínio, persistência JSON e simulador (Incrementos 1–3) enquanto a Fase A–D da RE ocorre no Incremento 0.
2. **Assimetria entre USB, 2.4 GHz e BLE**: O modo BLE (`2717:32B0` hipotético) pode não expor características GATT de escrita proprietária ou telemetria de bateria compatível. *Mitigação*: Matriz `TransportCapabilities` por modo + estado `ConnectedReadOnly` na UI.
3. **Diferenças de permissões HID/BLE entre OS**: Linux exige regras `udev` para `/dev/hidraw*` e daemon `BlueZ`; macOS exige permissões de Input Monitoring/Bluetooth; Windows expõe múltiplas coleções HID para o mesmo VID:PID. *Mitigação*: Isolar seleção de coleção HID e tradução de erros de permissão (`TransportError::PermissionDenied`) nos adaptadores.
4. **Schema XML legado desconhecido até a RE**: O formato XML do driver original só será 100% conhecido após analisar amostras reais do utilitário original. *Mitigação*: Manter `LegacyXmlCodec` atrás do trait `ProfileCodec` e cobrir o formato canônico JSON desde o início.
5. **Limitações operacionais do REA**: Suporte Windows ao Ghidra (`windows-ghidra-p0`) é experimental e exige JDK/Ghidra externos; REA não faz sniffing USB ao vivo. *Mitigação*: Combinar REA com USBPcap/Wireshark, `btmon`/nRF Connect e `hidapitester`.

### Decisões de `/speckit-clarify` Consolidadas vs. Hipóteses Dependentes de Investigação

As decisões de UX/produto foram consolidadas em [spec.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/spec.md) (`Session 2026-11-27`) e [research.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/research.md) (§4). Permanecem estritamente dependentes da engenharia reversa (sem assumir como confirmadas):
- Valores padrão dos 6 estágios de DPI e mapeamento físico dos botões 7 e 8 (`DeviceDriver.exe` / `YJXUI.dll` + hardware real).
- VID/PIDs exatos (`A8A4:2255`, `A8A5:2255`, `2717:32B0`), estrutura binária do protocolo, checksum, níveis discretos de LOD, limites de hardware para macros e comando de restauração de fábrica.

---

## Plano de Desenvolvimento em Incrementos

| Incremento | Foco | Dependências | Entregáveis / Critério de Conclusão |
|---|---|---|---|
| **Inc. 0 — Investigação com REA** | Engenharia reversa sobre `DeviceDriver.exe` e `YJXUI.dll` (estática + Frida + USBPcap/`usbmon`/`btmon`) e coleta de XML real. | Binários `DeviceDriver.exe`/`YJXUI.dll` + RS7 físico (ou capturas). | Dossiê `docs/re/*` com opcodes, Report IDs, checksum, DPI padrão, botões 1–8, schema XML real e matriz `Proven` vs `Hypothesis` vs `Unknown`. |
| **Inc. 1 — Workspace, Contratos e Domínio** | Estrutura multi-crate (`src-tauri` como composition root), `contracts/rust-traits.md`, `rs7-domain` (DPI, 8 botões, 32 macros, filtro bateria). | Nenhuma de hardware. | `cargo test -p rs7-domain` passando 100% com validações e invariantes. |
| **Inc. 2 — Simulador e Protocolo** | `rs7-simulator` desacoplado + contrato/framing abstrato em `rs7-protocol`; camada real (`ChecksumStrategy`/opcodes RS7) habilitada após `Inc. 0`. | `Inc. 1` (para modo simulado); `Inc. 0` (para opcodes reais). | `cargo test -p rs7-protocol -p rs7-simulator` validando simulação offline e vetores capturados. |
| **Inc. 3 — Persistência XML/JSON e Managers** | `rs7-config` (`CanonicalJsonCodec` imediato + `LegacyXmlCodec` pós-`Inc. 0`), `MacroManager` e `PacketInspector`. | `Inc. 1` (JSON); `Inc. 0` (schema XML legado). | Round-trip XML/JSON e testes de integridade/rejeição não destrutiva passando. |
| **Inc. 4 — Adaptadores HID/BLE e Device Manager** | `rs7-adapter-hid` (`hidapi`), `rs7-adapter-ble` (`btleplug` com `ConnectedReadOnly`), `DeviceManager` via `dyn DeviceTransport` e loop assíncrono `< 5 s`. | `Inc. 1` e `Inc. 2` (simulador); `Inc. 0` (descritores reais). | Testes de integração com simulador + compilação nos 3 SOs + leitura/escrita básica isolada em hardware. |
| **Inc. 5 — Tauri 2.0 Composition Root, IPC e Frontend Web** | `src-tauri` (injetando HID/BLE/Simulator em `rs7-app`) + UI Web (layout desktop fiel ao `YJXUI.dll` sem emojis, botão "Aplicar", perfis, macros, inspetor). | `Inc. 2`, `Inc. 3` e `Inc. 4`. | Aplicação Tauri funcional end-to-end em modo simulado com todos os painéis e eventos IPC validados. |
| **Inc. 6 — Validação Física e Multiplataforma** | Testes em hardware real (USB, 2.4 GHz, BLE), verificação de permissões/empacotamento em Windows, Linux e macOS. | Inc. 0 a 5 concluídos. | Matriz final publicada distinguindo claramente recursos `Proven`, `Simulated` e `Unimplemented`. |

## Complexity Tracking

> Nenhuma violação da Constituição foi necessária; todas as separações em crates reforçam diretamente os Princípios II, III, V e IX.

| Violation | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| Nenhum desvio constitucional | — | — |
