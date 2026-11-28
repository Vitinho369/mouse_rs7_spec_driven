# Ambiente de Engenharia Reversa e Análise do REA (`T005` / `T006`)

**Data**: 2026-11-27 | **Alvo investigado**: `C:\Program Files (x86)\mouse RS7 1.2\` | **Ferramenta**: `rea-agents` (`morluto/rea` `v6.10.1`)

---

## 1. Análise do Repositório REA (`T005` — Concluída)

Foram inspecionados a documentação e o código-fonte de [morluto/rea](https://github.com/morluto/rea) (`rea-agents@6.10.1`, licença MIT) bem como os módulos locais baixados em cache (`scripts/lib/runtime-admission.mjs`).

### 1.1 Módulos Examinados e Capacidades Reais

| Módulo / Arquivo no REA | Capacidade Real Observada | Aplicabilidade ao Driver RS7 |
|---|---|---|
| `src/desktop/DesktopApplicationSession.ts` (`inspect_desktop_application`) | Inspeção estática limitada de diretório de instalação desktop (sem executar o binário); classifica runtimes, arquivos de suporte e próximos passos. | Triagem inicial de `C:\Program Files (x86)\mouse RS7 1.2\` (`T007`). |
| `src/dotnet/ManagedStaticProvider.ts` | Inspeção estática de assemblies `.NET` (metadados, CIL, strings e P/Invoke) sem dependências externas. | **Não aplicável aos binários atuais**: `DeviceDriver.exe` e `YJXUI.dll` não possuem cabeçalho CLR (`clr_rva = 0x0`). |
| `src/ghidra/GhidraClient.ts` + `docs/providers/windows-ghidra-p0.md` | Ponte read-only (27 operações) com Ghidra headless (`ReaGhidraBridge.java`) suportando PE nativo x86 (32 bits) e x64 no Windows (`windows-ghidra-p0`). | **Provedor primário necessário** para análise estática de `DeviceDriver.exe` e `YJXUI.dll` (`T008`, `T009`). |
| `src/frida/FridaInstrumentationManager.ts` + `src/frida/FridaMessageCapture.ts` | Descoberta de processos, attach/spawn e carregamento de scripts JS via dependência opcional `frida@17.23.2`. | Interceptação dinâmica de chamadas `HID.DLL` / `SETUPAPI.dll` durante ações na UI original (`T010`). |
| `src/captures/TsharkCaptureProvider.ts` + `src/pcap/` | Leitura paginada e filtrada de arquivos `.pcapng` gravados externamente via `tshark` / `capinfos`. | Análise offline de capturas USBPcap / BLE após gravação externa (`T010`–`T012`). |
| `scripts/lib/runtime-admission.mjs` | Bloqueia execução antes de carregar módulos nativos caso `Node.js` não atenda `engines.node` (`^22.23.4 \|\| ^24.22.1 \|\| >=26.12.1`). | Impediu execução local no host atual (`Node.js 24.18.0`). |

### 1.2 Limitações e Lacunas Operacionais Confirmadas do REA

1. **Bloqueio estrito de versão do Node.js**: `rea-agents@6.10.1` recusa iniciar em `Node.js 24.18.0` (`REA requires Node.js 22.x (>=22.23.4), 24.x (>=24.22.1), 26.12.1+; this process runs Node.js 24.18.0`).
2. **Sem captura ao vivo de USB/HID ou BLE**: O REA não captura tráfego de barramento em tempo real; apenas lê `.pcapng` já gravados por ferramentas externas (`USBPcap` + `Wireshark` / `tshark`, `usbmon`, `btmon`).
3. **Suporte Windows ao Ghidra (`windows-ghidra-p0`) é experimental e somente leitura**: Exige instalação externa de Ghidra e JDK 64-bit, recusa projetos `.gpr` existentes (`REA_GHIDRA_PROJECT_PATH`), restringe caminhos temporários com prefixo `.` e não permite anotações interativas persistentes no banco do Ghidra.
4. **Frida é opcional e invasivo**: Scripts Frida rodam no processo-alvo; o REA não correlaciona automaticamente traces arbitrários do Frida com análise estática (`correlate_static_and_runtime`).
5. **Orçamentos de entrega MCP/CLI**: Saídas limitadas por padrão (`REA_AGENT_RESULT_BUDGET_BYTES = 32 KiB`, `REA_PRODUCER_OUTPUT_BYTES = 4 MiB`), exigindo paginação via `inspect_analysis_view`.
6. **Proibição em runtime**: O REA permanece estritamente uma ferramenta de investigação em tempo de desenvolvimento, sem qualquer vínculo com os crates Rust ou frontend da aplicação.

---

## 2. Checklist de Prontidão do Ambiente (`T006` — Bloqueada / Parcial)

Verificação executada no host Windows em `2026-11-27`:

| Requisito de Ambiente | Estado Observado | Evidência / Caminho | Ação Necessária para Desbloqueio |
|---|---|---|---|
| **Node.js compatível com REA** (`^22.23.4` / `>=24.22.1` / `>=26.12.1`) | **BLOQUEADO** | `C:\Program Files\nodejs\node.exe` (`v24.18.0`); `rea doctor --json` falhou com exit code 1 | Atualizar Node.js para `>= 24.22.1` (ou `22.23.4+`) sem contornar `runtime-admission.mjs`. |
| **Pacote REA (`rea-agents`)** | **Instalado em cache** | `%LOCALAPPDATA%\npm-cache\_npx\af752b90495482d7\node_modules\rea-agents` (`v6.10.1`) | Re-executar `npx rea-agents doctor --json` após atualizar Node.js. |
| **Java 64-bit (Ghidra)** | **Presente (JRE)** | `java version "21.0.11" 2026-04-21 LTS` (64-Bit Server VM) | Confirmar JDK 64-bit completo (`javac`/headers) exigido pelo Ghidra. |
| **Ghidra (`GHIDRA_INSTALL_DIR`)** | **Ausente** | `ghidraRun` não encontrado no PATH nem em `C:\tools`, `Program Files`, `LOCALAPPDATA` | Instalar Ghidra compatível (ex.: 12.x) e definir `GHIDRA_INSTALL_DIR`. |
| **USBPcap** | **Presente** | `C:\Program Files\USBPcap\USBPcapCMD.exe` encontrado | Pronto para gravação `.pcapng` USB. |
| **Wireshark / `tshark` / `capinfos`** | **Ausente** | `tshark` e `capinfos` não encontrados | Instalar Wireshark (incluindo `tshark` e `capinfos` no PATH) para habilitar `TsharkCaptureProvider` e inspeção `.pcapng`. |
| **Frida (`frida`)** | **Ausente** | `frida` não encontrado no ambiente | Instalar bindings `frida` (`17.23.2` ou Python/CLI) para instrumentação de `DeviceDriver.exe` em `T010`. |
| **`hidapitester`** | **Ausente** | `hidapitester` não encontrado | Instalar `hidapitester` para validação experimental fora do driver original (`T014`). |
| **Hardware RS7 físico** | **Não verificado nesta etapa** | Aguardando validação presencial nos modos USB, 2.4 GHz e BLE | Conectar em bancada apenas nas tarefas `T010`–`T014`. |

---

## 3. Evidências Preliminares Observadas na Pasta do Driver Original

Mesmo antes da execução do `rea doctor --json`, a inspeção direta (somente leitura) dos arquivos em `C:\Program Files (x86)\mouse RS7 1.2\` estabeleceu os fatos iniciais abaixo para orientar `T006`–`T009`:

### 3.1 Classificação de Evidências Coletadas

| Achado | Classificação | Fonte Direta Observada |
|---|---|---|
| `DeviceDriver.exe` (1.558.528 bytes) e `YJXUI.dll` (1.079.808 bytes) são binários **PE nativos x86 (32 bits)** (`machine=0x014c`, `pe32+=False`, `clr_rva=0x0`), acompanhados de `mfc140u.dll`, `msvcp140.dll` e `vcruntime140.dll` | **Comprovada** | Inspeção de cabeçalho PE dos arquivos locais |
| `DeviceDriver.exe` importa diretamente `HID.DLL`, `SETUPAPI.dll` e `YJXUI.dll`; **não** possui importações estáticas de APIs Bluetooth (`BluetoothAPIs.dll` / WinRT) na IAT | **Comprovada** | Tabela de importações PE de `DeviceDriver.exe` |
| `config.xml` define `mouse RS7 Software` v`1.2.2` com dois modos HID explicitamente configurados: `mode value="0" desc="USB" vid="A8A4" pid="2255" hid_interface="VID_A8A4&PID_2255&MI_02"` e `mode value="1" desc="2.4G TYPE-A" vid="A8A5" pid="2255" hid_interface="VID_A8A5&PID_2255&MI_02"`, sem entrada para Bluetooth | **Comprovada** (na configuração do driver) | `C:\Program Files (x86)\mouse RS7 1.2\config.xml` |
| Strings de UI em `language\1033.lan` referenciam `USB`, `2.4GHz`, `Bluetooth`, `Key 1`..`Key 7`, `Scroll Up`, `Scroll Down`, `Left Button Configuration Locked`, `Only 32 macros can be created at most`, `Only 200 events can be recorded at most`, `LOD (Low: 1mm, High: 2mm)`, `Ripple Control`, `Angle Snap`, `Motion Sync`, `E-Sports Mode`, `SleepTime` e `Restore Factory Settings` | **Comprovada** (strings de UI) | `C:\Program Files (x86)\mouse RS7 1.2\language\1033.lan` |
| Que os modos USB `A8A4:2255 MI_02` e 2.4G `A8A5:2255 MI_02` funcionam efetivamente no hardware RS7 físico atual ou que BLE `2717:32B0` existe no firmware | **Hipótese** | `config.xml` (USB/2.4G) + especificação prévia (BLE) — requer captura real em `T010`–`T012` |
| Opcodes, Report IDs, tamanho dos relatórios HID, algoritmo/posição do checksum, schema XML de perfis exportados e valores padrão reais de DPI/botões no firmware | **Desconhecida** | Pendente de `T008`–`T014` |
| Comportamento do dispositivo em ambiente offline | **Simulada** | Coberto exclusivamente por `crates/rs7-simulator` (`T022`) |
