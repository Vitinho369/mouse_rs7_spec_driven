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

## 2. Checklist de Prontidão do Ambiente (`T006` — Concluída)

Verificação e validação final executadas no host Windows em `2026-11-28`:

| Requisito de Ambiente | Estado Observado | Versão / Caminho Verificado | Evidência / Observações |
|---|---|---|---|
| **Node.js & npm** | **PRONTO** | `node v26.13.1` (`C:\Program Files\nodejs\node.exe`), `npm 11.20.0` | Atende `>= 26.12.1` exigido por `rea-agents@6.10.1`. |
| **Java (`JAVA_HOME`)** | **PRONTO (`JDK 25+` 64-bit)** | `JDK 25.0.5.1` (`C:\Program Files\Java\jdk-25.0.5.1`, 64-Bit Server VM) | `java -version` (`25.0.5.1 2026-11-17 LTS`), `javac 25.0.5.1` e `USER JAVA_HOME` apontando para `C:\Program Files\Java\jdk-25.0.5.1`. |
| **Ghidra (`GHIDRA_INSTALL_DIR`)** | **PRONTO** | `Ghidra 12.2` (`C:\Users\georg\tools\ghidra_12.2_PUBLIC`) | `USER GHIDRA_INSTALL_DIR` configurado; `analyzeHeadless.bat` exibe usage completo e `decompile.exe` (`pe x86_64`) validado pelo REA. |
| **REA CLI (`rea-agents`)** | **PRONTO** | `rea 6.10.1` (`C:\Users\georg\AppData\Roaming\npm\rea.cmd`) | `rea doctor --target "C:\Program Files (x86)\mouse RS7 1.2\DeviceDriver.exe" --provider ghidra --json` retornou **`"healthy": true`** (`exit code 0`). |
| **Frida (Node + Python CLI)** | **PRONTO** | `frida 17.23.2` (`C:\Users\georg\AppData\Roaming\Python\Python312\Scripts\frida.exe` + `node_modules\frida\build\frida_binding.node`) | `frida --version` -> `17.23.2`; `rea list-frida-devices --json` retornou `exit code 0` (`local`, `socket`, `barebone`). |
| **Wireshark / `tshark` / `capinfos` / `dumpcap`** | **PRONTO** | `4.6.10` (`C:\Users\georg\tools\wireshark\Wireshark\`) | `tshark -v`, `capinfos -v`, `dumpcap -v` e `rea inspect-pcap-client --json` (`verified`, `exit code 0`). |
| **USBPcap** | **PRONTO** | `C:\Program Files\USBPcap\USBPcapCMD.exe` | `USBPcapCMD.exe -h` executado com `exit code 0`. |
| **`hidapitester`** | **PRONTO** | `hidapitester v0.7` (`C:\Users\georg\tools\bin\hidapitester.exe`) | `hidapitester --list` funcional no host (observado `A8A5/2255: YJX-CHIP - USB Receiver`). |
| **Ferramentas auxiliares PE nativas x86** | **DISPONÍVEL** | `C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Tools\MSVC\14.51.36231\bin\Hostx64\x86\dumpbin.exe` | Complementar ao Ghidra 12.2 (`analyzeHeadless` + `decompile.exe`). |
| **Ferramenta BLE (`T012`) / MCP opcional** | **Nota operacional** | `btmon` (Linux) / Bluetooth LE Explorer / nRF Connect (Windows) | Inspeção GATT BLE será acionada especificamente em `T012`; registro MCP (`rea setup --client antigravity`) é opcional quando o uso for via CLI `rea`. |

### 2.1 Evidência Final do Diagnóstico (`2026-11-28`)

1. **Comando executado (com variáveis de ambiente do escopo `User` atualizadas)**:
   `rea doctor --target "C:\Program Files (x86)\mouse RS7 1.2\DeviceDriver.exe" --provider ghidra --json`
2. **Código de saída**: `0` (`"healthy": true`).
3. **Todos os 12 `scope_checks` aprovados (`"ok": true`, `"classification": "healthy"`)**:
   - `node`: `26.13.1`
   - `target`: `C:\Program Files (x86)\mouse RS7 1.2\DeviceDriver.exe`
   - `ghidra`: `C:\Users\georg\tools\ghidra_12.2_PUBLIC`
   - `ghidra-platform`: `win32`
   - `ghidra-architecture`: `x64`
   - `ghidra-installation`: `C:\Users\georg\tools\ghidra_12.2_PUBLIC\Ghidra\application.properties`
   - `ghidra-version`: `12.2`
   - `ghidra-headless`: `C:\Users\georg\tools\ghidra_12.2_PUBLIC\support\analyzeHeadless.bat`
   - `ghidra-native_decompiler`: `decompile.exe reports pe x86_64, which matches win32/x64`
   - `ghidra-java`: `25.0.5.1; 64-bit; JDK; C:\Program Files\Java\jdk-25.0.5.1; accepted a 64-bit full JDK 25 or newer`
   - `ghidra-native_authority`: `Verified Windows native Job Object, private DACL, and reparse-safe handle controls; local NTFS/ReFS only.`
   - `ghidra-temp_directory`: `REA created and deleted a file under the Ghidra session root C:\Users\georg\AppData\Local\Temp`
4. **Nota sobre herança de ambiente na sessão atual**: Processos pai do Antigravity iniciados antes da instalação mantêm em memória o snapshot anterior (`JAVA_HOME=jdk-21.0.11`, `GHIDRA_INSTALL_DIR` vazio) até o reinício da IDE; enquanto isso, novas sessões de terminal ou comandos recarregando `[Environment]::GetEnvironmentVariable(..., 'User')` já utilizam integralmente `JDK 25.0.5.1`, `Ghidra 12.2` e o `PATH` completo.
5. **Estado de `T006`**: **Concluída** em [tasks.md](file:///c:/Users/georg/OneDrive/Documentos/Engenharia%20de%20Software/mouse_rs7_spec_driven/specs/001-mouse-rs7-controller/tasks.md). Desbloqueadas para início imediato: **`T007`**, **`T012`** e (após `T010`) **`T011`**. Nenhuma tarefa `T007`–`T014` foi iniciada nesta execução.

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
