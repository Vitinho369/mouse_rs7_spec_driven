# Quickstart & Validation Guide: Mouse RS7 Controller

**Feature**: `001-mouse-rs7-controller` | **Date**: 2026-11-26

Este guia descreve os cenários de validação necessários para comprovar ponta a ponta que o projeto respeita a Constituição (`v1.0.0`), a Especificação e os contratos planejados — separando validação **offline/simulada** da validação **com hardware físico**.

---

## 1. Pré-requisitos por Fase

### Fase A — Investigação / Engenharia Reversa (Apenas Desenvolvimento)
- Node.js `>=22.23.4` (ou `24.22.1+`) para executar `rea-agents` (`morluto/rea`).
- Provedores externos opcionais conforme o runtime do driver original:
  - `.NET` / `Electron`: nativos do REA (sem dependências externas).
  - `PE Nativo`: Ghidra + JDK 64-bit (`REA_ANALYSIS_PROVIDER=ghidra`).
  - `Captura de Pacotes`: Wireshark + USBPcap (Windows) / `usbmon` + `tshark` (Linux) / PacketLogger (macOS) + `btmon`/nRF Connect para BLE.
  - `Instrumentação Dinâmica`: Frida (`frida@17.23.2` via REA).

### Fase B — Build e Validação da Aplicação (Rust + Tauri 2.0)
- Toolchain Rust estável + `cargo`.
- Pré-requisitos Tauri 2.0 do sistema operacional:
  - **Windows**: WebView2 + MSVC Build Tools.
  - **Linux**: `libwebkit2gtk-4.1-dev`, `libudev-dev`, `libdbus-1-dev` (para `hidapi` e `btleplug`/BlueZ) e regras `udev` para acesso `hidraw` sem root.
  - **macOS**: Xcode Command Line Tools + permissões de Bluetooth e Input Monitoring para testes físicos.

---

## 2. Cenários de Validação Offline (Sem Hardware Físico)

Todos estes cenários DEVEM executar em CI (Windows, Linux e macOS) sem mouse RS7 conectado:

1. **Validação Unitária de Protocolo e Checksum**:
   - Comando alvo na implementação: `cargo test -p rs7-protocol`
   - Verifica: codificação de comandos comprovados, rejeição explícita de comandos `Unimplemented`, cálculo e detecção de checksum inválido (1 bit alterado no payload deve falhar).
2. **Validação de Regras de Domínio e Segurança**:
   - Comando alvo: `cargo test -p rs7-domain`
   - Verifica: faixas de DPI (`50..=26000` passo 50, máx. 6 estágios), Polling Rate (`125..=8000` Hz), Debounce (`0..=20` ms), proteção do botão principal (bloqueio ao tentar remover último `PrimaryClick`), limite estrito de 32 macros e filtro de estabilidade/histerese da bateria.
3. **Validação de Serialização e Integridade XML/JSON**:
   - Comando alvo: `cargo test -p rs7-config`
   - Verifica: round-trip `DeviceProfile -> XML -> DeviceProfile` e `DeviceProfile -> JSON -> DeviceProfile` com preservação de 100% dos campos, além de rejeição não-destrutiva de XML/JSON malformado ou fora de faixa.
4. **Validação de Integração com Simulador e Resiliência a Falhas**:
   - Comando alvo: `cargo test -p rs7-app --test integration_simulator`
   - Verifica: ciclo completo `Application Layer -> ProtocolCodec -> SimulatedDeviceTransport -> PacketInspector`, simulação de desconexão abrupta, timeout e checksum corrompido confirmando **zero panics/crashes** e preservação do perfil ativo.

---

## 3. Cenários de Validação Multiplataforma e UI (Tauri)

1. **Build de Verificação nos 3 Sistemas Operacionais**:
   - `cargo tauri build --debug` (ou `cargo check --workspace` + build frontend) em Windows, Linux e macOS.
2. **Teste de Modo Simulado na UI**:
   - Iniciar a aplicação em modo simulador, verificar ausência de emojis na interface, layout organizado nas seções (Dispositivo/Bateria, Desempenho, Botões, Macros, Perfis, Inspetor de Pacotes) e verificar que pacotes simulados aparecem rotulados como `Simulated` no inspetor.

---

## 4. Cenários de Validação com Hardware Físico (RS7 Real)

Estes testes são executados manualmente ou em bancada dedicada (`#[ignore = "requires physical RS7 hardware"]`) e atualizam a matriz de capacidades de `Unverified` para `Proven`:

1. **Modo USB (`A8A4:2255` a confirmar)**: conectar via cabo, validar leitura do descritor HID, bateria/carregamento, aplicação de DPI/Polling/Debounce/Botões/Macros e inspeção dos checksums reais.
2. **Modo 2.4 GHz (`A8A5:2255` a confirmar)**: conectar via dongle, testar desconexão/reconexão, atualização de bateria sem travar UI e comparar comandos suportados vs USB.
3. **Modo Bluetooth LE (`2717:32B0` a confirmar)**: parear via BLE, verificar serviços/características GATT expostos; confirmar que funcionalidades sem canal de controle comprovado exibem explicitamente status **Não Implementado / Somente Leitura** sem enviar pacotes inválidos.
