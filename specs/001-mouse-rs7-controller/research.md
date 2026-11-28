# Research & Reverse Engineering Strategy: Mouse RS7 Controller

**Feature**: `001-mouse-rs7-controller` | **Date**: 2026-11-26 | **Constitution**: `v1.0.0`

## 1. Análise do Repositório REA (`morluto/rea`)

Antes de definir a estratégia de engenharia reversa do driver proprietário do Mouse RS7, foram examinados a documentação (`README.md`, `docs/reference/supported-targets.md`, `docs/reference/mcp-contracts.md`, `docs/reference/rea-limit-inventory.md`, `docs/guides/runtime/frida-instrumentation.md`, `docs/guides/data/packet-captures.md`, `docs/desktop-applications.md`, `docs/providers/windows-ghidra-p0.md`) e o código-fonte (`package.json` v6.10.1, árvore `src/`) de [morluto/rea](https://github.com/morluto/rea).

### 1.1 Arquitetura, Funcionalidades e Módulos Relevantes do REA

O REA (`rea-agents` v6.10.1, licença MIT, Node.js `>=22.23.4` / `24.22.1+` / `26.12.1+`) atua como **servidor MCP e CLI local** que orquestra provedores estáticos e dinâmicos e retorna registros estruturados (`Evidence`) com proveniência, digests SHA-256 e limitações explícitas:

| Capacidade no REA | Módulos / Arquivos no Repositório | Aplicação à Engenharia Reversa do Driver RS7 |
|---|---|---|
| **Identificação de stack desktop** | `src/desktop/DesktopApplicationSession.ts` (`inspect_desktop_application`) | Descobrir rapidamente se o utilitário original do RS7 é binário nativo Win32/C++, aplicação .NET (WPF/WinForms) ou Electron/JS antes de escolher o provedor profundo. |
| **Inspeção estática .NET (sem deps externas)** | `src/dotnet/ManagedStaticProvider.ts`, `ManagedMemberInstructionDecoder.ts`, `ManagedNativeBoundaryInspector.ts`, `ManagedUserStrings.ts` | Caso o driver original seja .NET, extrai tipos, instruções CIL, strings de usuário (comandos, nomes XML, mensagens) e fronteiras P/Invoke (`hid.dll`, `setupapi.dll`, WinRT BLE) sem executar o binário. |
| **Análise nativa com Ghidra / IDA / Hopper / Kuna** | `src/ghidra/GhidraClient.ts`, `bridge/ghidra/ReaGhidraBridge.java`, `native/windows/src/*` (`rea-windows-x64.node`) | Caso o driver seja PE nativo (C/C++/Delphi), fornece listagem de procedimentos, pseudocódigo, strings, importações (`peImports`) e referências cruzadas para localizar rotinas de montagem de pacotes HID e cálculo de checksum. |
| **Análise JavaScript / Electron** | `src/electron/`, `scripts/electron-active-hook.cjs` | Caso o driver use Electron/Node (`node-hid`, addon `.node`), extrai arquivos ASAR, módulos, rotas IPC e fronteiras com addons nativos. |
| **Instrumentação dinâmica via Frida** | `src/frida/FridaInstrumentationManager.ts`, `FridaMessageCapture.ts` (`frida@17.23.2` opcional) | Permite anexar (`start_frida_session`) ou iniciar pausado (`spawn`) o driver original em execução e carregar scripts (`load_frida_script`) para interceptar chamadas de envio/recepção (`HidD_SetFeature`, `HidD_GetFeature`, `HidD_SetOutputReport`, `WriteFile`, `ReadFile`, `WinUsb_*` ou APIs BLE) com correlação direta à ação clicada na UI. |
| **Análise de capturas de pacotes gravadas** | `src/captures/TsharkCaptureProvider.ts`, `parsePacketOutput.ts`, `src/pcap/` | Permite filtrar e extrair campos de arquivos `.pcapng` gravados externamente (ex.: capturas USBPcap ou HCI/BLE) usando `tshark` local, paginando resultados por quadro. |

### 1.2 Dependências e Limitações Identificadas no REA

1. **Não captura tráfego USB/HID/BLE ao vivo por conta própria**: O módulo `src/captures/TsharkCaptureProvider.ts` apenas lê arquivos gravados e exige `tshark` / `capinfos` instalados externamente pelo operador. O REA não substitui um sniffer de barramento USB (USBPcap / `usbmon`) ou sniffer BLE.
2. **Suporte Windows para Ghidra em estágio P0 experimental (`windows-ghidra-p0`)**: Exige Ghidra + JDK 64 bits instalados manualmente; oferece apenas 27 operações read-only; recusa abrir projetos Ghidra `.gpr` existentes (`REA_GHIDRA_PROJECT_PATH`); possui restrições com diretórios temporários contendo segmentos iniciados por `.` e políticas como Smart App Control.
3. **Frida é dependência opcional e não-passiva**: `frida@17.23.2` é `optionalDependencies` no `package.json`; nos documentos do REA, o verificador real automatizado cobre Linux (embora funcione localmente onde os bindings Frida e permissões do SO estejam disponíveis). Scripts Frida alteram execução em tempo real e `correlate_static_and_runtime` não ingere traces arbitrários do Frida automaticamente.
4. **Restrições de orçamento e paginação (`rea-limit-inventory.md`)**: Respostas MCP têm limite padrão de `32 KiB` (`REA_AGENT_RESULT_BUDGET_BYTES`) e saída de captura de `4 MiB` (`REA_PRODUCER_OUTPUT_BYTES`), exigindo uso de `detail: "summary"` + `inspect_analysis_view` para evitar explosão de contexto.
5. **Ofuscação e empacotamento**: Binários empacotados/ofuscados (UPX, VMProtect, NativeAOT com seções removidas) degradam o pseudocódigo retornado pelos provedores nativos.
6. **Dependência estritamente de tempo de investigação**: O REA (`Node.js` + ferramentas externas) **não** fará parte da aplicação final Mouse RS7 Controller. Todo conhecimento extraído será formalizado em documentos de evidência e implementado em Rust puro.

---

## 2. Estratégia de Engenharia Reversa do Protocolo RS7

### 2.1 Fluxo de Investigação em Fases

1. **Fase A — Triagem Estática da Instalação do Driver Original (`DeviceDriver.exe` e `YJXUI.dll`)**:
   - Executar `inspect_desktop_application` (REA) no diretório do utilitário original do fabricante contendo **`DeviceDriver.exe`** (camada de serviço/comunicação USB-HID/driver) e **`YJXUI.dll`** (camada de interface desktop, controles de DPI/botões/macros e persistência XML) para identificar seus runtimes (`.NET`, `PE nativo`, `Electron` ou híbrido), DLLs auxiliares e templates XML de perfil.
   - Se `.NET`: usar `src/dotnet/` via REA sobre `DeviceDriver.exe` e `YJXUI.dll` para mapear classes de dispositivo, enums de comandos, formatos XML de perfil, layout de interface e chamadas P/Invoke (`hid.dll`, `setupapi.dll`, `Windows.Devices.Bluetooth`).
   - Se Electron/JS: inspecionar ASAR, preload scripts e bindings nativos (`node-hid`, FFI).
   - Se PE nativo: inspecionar imports (`peImports`) e analisar funções-alvo no Ghidra via REA para encontrar buffers de saída, tamanhos de report HID (ex.: 64 bytes, Report IDs), loops de checksum, mapeamento de botões/DPI padrão e handlers de eventos de bateria/DPI/macro.
2. **Fase B — Captura Dinâmica Correlacionada (UI em `YJXUI.dll` → Pacote em `DeviceDriver.exe`)**:
   - Usar **Frida via REA** (`start_frida_session` + `load_frida_script`) sobre o processo de `DeviceDriver.exe` (e chamadas oriundas de `YJXUI.dll`) para hookar APIs de transporte HID/USB no Windows (`HidD_SetFeature`, `HidD_GetFeature`, `HidD_SetOutputReport`, `WriteFile`, `ReadFile`, `DeviceIoControl` / `IOCTL_HID_*`).
   - Em paralelo, capturar tráfego USB completo com **USBPcap + Wireshark** (ou `usbmon` no Linux) para obter a verdade de nível de barramento (incluindo descritores HID, `wValue`/`wIndex`, endpoints interrupt IN/OUT, Feature Reports vs Output Reports).
   - Executar **ações isoladas e unitárias na UI original** (`YJXUI.dll`) — alterar DPI, Polling Rate, LOD/sensor, Debounce, botões 1–8, macros, restauração de fábrica e exportar um perfil XML — registrando timestamp + hex dump + resposta recebida.
3. **Fase C — Diferenciação de Modos (USB vs 2.4 GHz vs Bluetooth LE)**:
   - Repetir os testes controlados com o RS7 conectado em três cenários isolados:
     1. Cabo USB direto (`VID:PID` observado no prompt de clarificação como `A8A4:2255` — **classificado como Hipótese até validação em hardware/captura**).
     2. Dongle 2.4 GHz (`A8A5:2255` — **Hipótese até validação**).
     3. Bluetooth LE (`2717:32B0` — **Hipótese até validação**).
   - Mapear descritores HID (`Usage Page`, `Usage`, `Report ID`, tamanho dos relatórios) em USB e 2.4 GHz, e enumerar serviços/características GATT (`Read`, `Write`, `WriteWithoutResponse`, `Notify`) no BLE (ex.: Battery Service `0x180F` vs serviços proprietários).
4. **Fase D — Análise de Checksum, Subcomandos e Notificações**:
   - Comparar pares `(comando enviado, bytes alterados)` para inferir cabeçalho, `Report ID`, código de comando, subcomando/endereço, comprimento, payload e posição/algoritmo do checksum (ex.: soma módulo 256, complemento de 2, XOR, CRC-8/CRC-16).
   - Validar a fórmula de checksum contra **100% dos pacotes capturados** (comandos e notificações assíncronas de bateria/carregamento).

### 2.2 Ferramentas Complementares ao REA

| Lacuna do REA | Ferramenta Complementar | Objetivo |
|---|---|---|
| Captura ao vivo de USB/HID | **Wireshark + USBPcap** (Windows) / **`usbmon` + Wireshark** (Linux) / **PacketLogger** (macOS) | Capturar todos os pacotes reais no barramento USB (USB `A8A4:2255` e Dongle `A8A5:2255`) em `.pcapng` (posteriormente consultável pelo `TsharkCaptureProvider` do REA). |
| Captura e inspeção de BLE GATT | **nRF Connect Desktop / Bluetooth LE Explorer** (Windows), **`btmon` + `bluetoothctl` / `gatttool`** (Linux), **PacketLogger** (macOS) | Enumerar serviços/características GATT, testar assinaturas de `Notify` e confirmar se o modo BLE expõe apenas HID/Battery padrão ou canal de configuração proprietário. |
| Inspeção de descritores HID | **`hidapitester`** / **HID Descriptor Tool** / `lsusb -v` / `/sys/kernel/debug/hid/*/rdesc` | Extrair Report Descriptors exatos (Feature vs Output vs Input Reports, Usage Pages vendor-defined `0xFF00..0xFFFF`). |
| Monitoramento rápido de APIs Win32 | **API Monitor** / **Process Monitor** | Alternativa leve quando o alvo tiver proteção contra Frida ou quando for preciso auditar gravações de XML/arquivos locais do driver original. |
| Análise interativa profunda de binários | **Ghidra GUI / x64dbg** | Complementar o `windows-ghidra-p0` (somente leitura) caso seja necessário renomear variáveis iterativamente, depurar anti-hook ou salvar projetos `.gpr`. |

### 2.3 Taxonomia de Evidências (Regra da Constituição IX)

Todos os artefatos de protocolo registrados durante a investigação DEVEM carregar um status explícito:
- **`Proven` (Comprovado experimentalmente)**: Observado em captura real (`USBPcap`/`btmon`/Frida) com entrada conhecida na UI original, resposta reproduzível no hardware RS7 e fórmula de checksum validada.
- **`Simulated` (Simulado)**: Comportamento modelado no `SimulationModule` para testes offline ou demonstração enquanto não há acesso físico ou antes da confirmação em determinado transporte.
- **`Hypothesis` / `Unverified` (Hipótese / Desconhecido)**: Inferido de pistas preliminares (ex.: VID/PIDs citados antes de captura própria, opcodes parciais, comandos específicos em 2.4 GHz ou BLE). Na aplicação final, itens `Unverified` são expostos explicitamente como **Não Implementado**.

---

## 3. Pesquisa da Stack Tecnológica (Rust + Tauri 2.0)

### 3.1 Decisões Técnicas e Alternativas Avaliadas

| Área | Decisão Escolhida | Racional | Alternativas Consideradas |
|---|---|---|---|
| **Shell Desktop** | **Tauri 2.0** (Rust backend + Webview frontend) | Já estabelecido no escopo; binário leve, IPC tipado (`tauri::command` + `AppHandle::emit`), suporte nativo a Windows (WebView2), Linux (WebKitGTK) e macOS (WKWebView). | Electron (maior consumo de RAM e dependência Node/native addons por SO); egui/iced (desvio da stack web solicitada e maior esforço para fidelidade ao layout desktop). |
| **Comunicação HID (USB & 2.4 GHz)** | Crate **`hidapi`** (Rust wrapper sobre hidapi C) com worker dedicado / `spawn_blocking` | Suporte maduro em Windows, Linux (`hidraw`/`libusb`) e macOS (`IOHIDManager`), permite abrir interfaces por `VID/PID`, `usage_page`, `usage` e enviar `write` (Output Report) e `send_feature_report` / `get_feature_report`. **Contingência (`R1`)**: se houver restrição de acesso exclusivo em alguma coleção HID no Windows/macOS, alternar entre `send_feature_report` e `write` (Output Report) ou isolar abertura exclusiva por coleção dentro do `HidAdapter` sem alterar `DeviceTransport`. | `rusb`/`nusb` (exigem libusb/WinUSB e frequentemente conflitam com drivers HID do sistema operacional no Windows/macOS, onde `hidapi` funciona sem substituir o driver do mouse). |
| **Comunicação BLE GATT** | Crate **`btleplug`** (async Tokio) | Principal biblioteca multiplataforma Rust para BLE (WinRT no Windows, BlueZ D-Bus no Linux, CoreBluetooth no macOS), suportando descoberta, leitura/escrita GATT e notificações (`notifications()`). **Contingência (`R1`)**: se `btleplug` apresentar bugs específicos de cache GATT no WinRT ou pareamento no BlueZ, substituir apenas o backend do `BleAdapter` (ex.: `windows` WinRT crate / `bluer` no Linux) atrás do mesmo trait `DeviceTransport`, mantendo `ConnectedReadOnly` caso o BLE do RS7 não exponha canal proprietário. | Implementações nativas separadas por SO (WinRT + bluez + objc2) elevariam drasticamente custo de manutenção; `btleplug` fica isolado atrás do `DeviceTransport` trait caso ajustes por SO sejam necessários. |
| **Assincronismo e Não-Bloqueio** | **Tokio** (runtime gerenciado pelo Tauri 2.0) + canal dedicado para I/O HID síncrono | `btleplug` é nativamente `async` (Tokio); `hidapi` possui chamadas bloqueantes de leitura/escrita e deve rodar em thread dedicada ou `tokio::task::spawn_blocking` para nunca travar o event loop ou a UI (RNF02). | Polling síncrono no thread principal do Tauri (travaria IPC e renderização Webview). |
| **Serialização XML & JSON** | **`serde` + `serde_json` + `quick-xml`** (com feature `serialize`) | Tipagem forte em Rust, suporte direto a schemas XML do driver original (atributos, tags aninhadas, mapeamento fiel) e JSON canônico para perfis modernos, permitindo testes unitários determinísticos de round-trip. | `roxmltree` (somente leitura, exigiria outro crate para exportação XML); construção manual via strings (propensa a erros de escaping e quebra de integridade — viola Princípio VIII). |
| **Frontend Web** | **TypeScript + HTML/CSS modular** (sem emojis, layout desktop fiel ao driver original; framework leve como Vite + React ou Svelte/Vanilla TS — detalhe de UI isolado no pacote `frontend/`) | Separa apresentação da lógica em Rust; TypeScript garante tipagem espelhada aos contratos IPC do Tauri; CSS desktop permite replicar o layout clássico do driver sem depender de ícones emoji. | Código JS sem tipagem (maior risco de dessincronização com structs Rust do Tauri). |

### 3.2 Considerações Multiplataforma (Windows, Linux, macOS)

- **Windows**: `hidapi` acessa interfaces HID sem exigir WinUSB; múltiplas coleções HID de um mesmo mouse/dongle exigem filtragem por `usage_page` e `usage` (a ser confirmado na Fase A/B do REA). `btleplug` usa WinRT.
- **Linux**: Acesso a `/dev/hidraw*` exige regras **udev** (`SUBSYSTEM=="hidraw", ATTRS{idVendor}=="...", MODE="0660", TAG+="uaccess"`) para operação sem root; a aplicação deve detectar erro de permissão (`EACCES`) e orientar o usuário claramente sem crash. `btleplug` depende de **BlueZ** ativo via D-Bus.
- **macOS**: `hidapi` usa `IOHIDManager`; o macOS pode exigir permissão de **Input Monitoring** (Monitoramento de Entrada) para leitura/escrita em determinados relatórios HID e permissão de **Bluetooth** (`NSBluetoothAlwaysUsageDescription` no `Info.plist`) para `btleplug`. A interface deve informar falta de permissão graciosamente.

---

## 4. Decisões Estabelecidas vs. Decisões Dependentes de Investigação / Hipóteses

Esta tabela separa explicitamente o que já foi confirmado no planejamento e no `/speckit-clarify` (`Session 2026-11-27`) daquilo que permanece **hipótese** ou **desconhecido** até evidência da engenharia reversa sobre `DeviceDriver.exe`, `YJXUI.dll` e capturas em hardware:

| Tópico | Status | Decisão / Estado Atual | Dependência para Fechamento |
|---|---|---|---|
| **Stack base (Tauri 2.0, Rust, Web, HID, BLE, XML, JSON)** | **Estabelecida** | Definida no `/speckit-plan` e alinhada à Constituição `v1.0.0`. | — |
| **Arquitetura desacoplada (`src-tauri` como composition root + `rs7-simulator` separado)** | **Estabelecida** | `rs7-app`, `rs7-domain`, `rs7-protocol`, `rs7-config` e `rs7-transport` sem dependência de `hidapi`/`btleplug`; REA restrito à investigação. | — |
| **Faixas base de domínio (DPI 50–26.000 passo 50 até 6 estágios, Polling 125–8000 Hz, Debounce 0–20 ms, 8 botões, até 32 macros)** | **Estabelecida** | Definidas em `spec.md` (`FR-005` a `FR-010`). | — |
| **Prioridade multi-transporte e BLE `ConnectedReadOnly`** | **Estabelecida (`/speckit-clarify`)** | Prioridade automática `USB > 2.4 GHz > BLE` com seletor manual na UI; BLE sem canal proprietário opera em `ConnectedReadOnly` com escrita bloqueada e aviso explícito. | Verificação GATT real do BLE na Fase C. |
| **Telemetria de bateria (estado inicial, polling e filtro)** | **Estabelecida (`/speckit-clarify`)** | Estado inicial `WaitingInitialReading` (`"--%"`), polling assíncrono não bloqueante (provisório `5–10 s`) e filtro de estabilidade justificado por quedas transitórias de tensão sob carga/rajadas RF (ex.: `100% <-> 80%`). | Confirmação do formato de notificação/consulta de bateria na Fase D. |
| **Botão "Aplicar", sincronização não destrutiva, XML legado e visual sem emojis** | **Estabelecida (`/speckit-clarify`)** | Envio via botão **"Aplicar"** com indicador de pendência; sincronização inicial sem sobrescrever silenciosamente local nem hardware; compatibilidade XML com driver original; interface desktop sem emojis consistente com `YJXUI.dll`. | Extração de layout e schema XML real de `YJXUI.dll` na Fase A. |
| **Critérios `SC-001` (< 5 s) e `SC-010` (restauração de fábrica)** | **Estabelecida (`/speckit-clarify`)** | Meta `< 5 s` no `SC-001` mantida com teste automatizado; `SC-010` incluído e condicionado à confirmação do comando em hardware real. | Confirmação do comando de reset na Fase D. |
| **VID/PIDs (`USB A8A4:2255`, `2.4 GHz A8A5:2255`, `BLE 2717:32B0`) e interfaces/usage pages** | **Hipótese (Não confirmada)** | Tratados estritamente como hipóteses iniciais até confirmação empírica em captura USB/HID/BLE. | Captura real no SO + `hidapitester` / `USBPcap` / `btmon`. |
| **Valores padrão dos 6 estágios de DPI e mapeamento físico dos botões 7 e 8** | **Hipótese (Não confirmada)** | **Não considerados confirmados**: devem ser validados por análise de `DeviceDriver.exe`/`YJXUI.dll` e capturas reais. | Fase A/B sobre `DeviceDriver.exe` e `YJXUI.dll` + hardware real. |
| **Estrutura binária do protocolo (Report ID, opcodes, checksum), níveis discretos de LOD e limites de hardware de macros** | **Depende de investigação (Desconhecido)** | Totalmente dependente da engenharia reversa com REA + sniffers; permanece `Unimplemented` até comprovação. | Fases A–D da estratégia com REA. |
| **Diferenças reais de comandos entre USB, 2.4 GHz e BLE** | **Depende de investigação (Desconhecido)** | Suporte heterogêneo por padrão; recursos não comprovados em um modo ficam `Unimplemented`. | Fase C em hardware real nos 3 transportes. |
