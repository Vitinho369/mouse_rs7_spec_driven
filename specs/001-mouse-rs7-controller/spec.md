# Feature Specification: Mouse RS7 Controller

**Feature Branch**: `001-mouse-rs7-controller`

**Created**: 2026-11-26

**Status**: Draft

**Input**: User description: "Aplicação desktop multiplataforma (Windows, Linux e macOS) para configurar e monitorar o mouse RS7, substituindo as funcionalidades essenciais do utilitário proprietário original, incluindo identificação do dispositivo e modo de conexão (USB, 2.4 GHz, BLE), monitoramento de bateria, configuração de DPI (até 6 estágios, 50-26.000 em passos de 50 e cores), Polling Rate (125-8000 Hz), sensor (LOD, Motion Sync, Angle Snap, Ripple Control), Debounce (0-20 ms), mapeamento de 8 botões com proteção do botão principal, até 32 macros, importação/exportação XML e JSON, restauração de fábrica, inspeção de comunicação/checksum, execução não bloqueante, resiliência de comunicação, testabilidade sem hardware físico e distinção explícita entre funcionalidades reais, simuladas e não verificadas."

## Clarifications

### Session 2026-11-27

- Q: Qual a prioridade quando múltiplos modos de conexão estão ativos e qual o comportamento quando o BLE não expõe canal proprietário de controle? → A: Prioridade automática `USB > 2.4 GHz > Bluetooth LE` com seletor manual na interface; quando o BLE não oferecer canal proprietário de escrita/telemetria, operar em modo `ConnectedReadOnly` (somente leitura/edição local com escrita bloqueada e aviso explícito).
- Q: Como inicializar, consultar e estabilizar a telemetria de bateria? → A: Estado inicial `WaitingInitialReading` (`"--%"`), consulta assíncrona não bloqueante (intervalo provisório inicial de 5–10 segundos) e filtro de estabilidade tecnicamente justificado para suprimir oscilações transitórias de tensão (como `100% <-> 80%`).
- Q: Os valores padrão sugeridos de DPI, o mapeamento físico dos botões 7–8 e a política de envio devem ser considerados confirmados? → A: Não; valores padrão de DPI e mapeamento físico dos botões 7 e 8 são hipóteses dependentes de validação na engenharia reversa. O envio de alterações utiliza botão explícito **"Aplicar"** com indicador de alterações pendentes.
- Q: Como tratar sincronização inicial, formato XML legado e diretriz visual? → A: Sincronizar sem sobrescrever silenciosamente as configurações locais (nem a memória do dispositivo); preservar compatibilidade com o formato XML do driver original; adotar interface desktop sem emojis e consistente com o layout do driver original.
- Q: Como validar restauração de fábrica (`SC-010`), latência de identificação (`SC-001`), LOD e limites de macro? → A: Incluir `SC-010` condicionado à confirmação do comando de restauração no hardware; manter limite `< 5 s` no `SC-001` com teste automatizado; condicionar valores discretos de LOD e limites adicionais de macros às evidências da engenharia reversa.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Identificação do Dispositivo e Monitoramento de Bateria (Priority: P1)

Como proprietário de um mouse RS7, quero conectar meu mouse em computador Windows, Linux ou macOS para que a aplicação identifique automaticamente o dispositivo, informe o modo de conexão ativo (USB, wireless 2.4 GHz ou Bluetooth BLE) e exiba em tempo real o percentual de bateria e o estado de carregamento sem travar a interface.

**Why this priority**: Sem identificar o dispositivo, seu modo de conexão e seu estado básico de energia, o usuário não consegue saber se o mouse está pronto para uso nem quais capacidades estão disponíveis na conexão ativa. É a base de valor mínimo viável.

**Independent Test**: Pode ser testado de forma independente conectando um mouse RS7 (ou reproduzindo mensagens de identificação e notificações de bateria em modo offline) em qualquer modo suportado e verificando a exibição correta do dispositivo, modo de conexão, percentual de bateria, indicador de carregamento e resposta contínua da interface mesmo durante atualizações ou desconexões.

**Acceptance Scenarios**:

1. **Given** que o mouse RS7 está conectado via USB, receptor 2.4 GHz ou Bluetooth BLE, **When** o usuário abre a aplicação ou atualiza a detecção de dispositivos, **Then** o sistema identifica o mouse RS7, exibe o modo de conexão ativo e informa claramente quais funcionalidades são reais/suportadas, simuladas ou ainda não verificadas para aquele modo.
2. **Given** que o dispositivo está conectado e emitindo notificações de bateria, **When** o nível de carga muda ou o cabo de carregamento é conectado/desconectado, **Then** o sistema atualiza o percentual de bateria (0% a 100%) e o indicador de carregamento sem bloquear a interação com a interface.
3. **Given** que o mouse é desconectado abruptamente ou ocorre falha de leitura, **When** a aplicação tenta se comunicar com o dispositivo, **Then** o sistema exibe um aviso claro de erro ou desconexão, preserva as configurações carregadas na tela e permanece estável sem encerrar inesperadamente.

---

### User Story 2 - Configuração de Desempenho do Sensor e Resposta (Priority: P1)

Como usuário do mouse RS7, quero configurar estágios de DPI com cores indicadoras, taxa de polling, parâmetros do sensor e tempo de debounce, aplicando essas alterações ao dispositivo para adaptar a precisão e a responsividade do mouse ao meu uso.

**Why this priority**: Ajustar DPI, polling rate, debounce e parâmetros do sensor é o propósito central de um utilitário de controle de mouse de alto desempenho, substituindo diretamente o uso cotidiano do software original do fabricante.

**Independent Test**: Pode ser testado independentemente modificando estágios de DPI (valores e cores), polling rate, parâmetros do sensor e debounce, confirmando que as validações de faixa são aplicadas, os comandos compatíveis são montados com checksum válido e o estado configurado é refletido na interface (ou sinalizado como não implementado quando o modo de conexão não suportar determinado comando).

**Acceptance Scenarios**:

1. **Given** que o mouse está conectado em um modo que suporta configuração de DPI, **When** o usuário configura de 1 a 6 estágios com valores entre 50 e 26.000 DPI (em múltiplos de 50) e define a cor indicadora de cada estágio, **Then** o sistema valida os limites e incrementos, gera e envia os pacotes correspondentes com checksum válido e confirma a aplicação.
2. **Given** que o usuário tenta informar um valor de DPI fora do intervalo de 50 a 26.000 ou que não seja múltiplo de 50, **When** tenta confirmar a configuração, **Then** o sistema impede o envio inválido e orienta o usuário sobre os valores aceitos.
3. **Given** que o usuário deseja ajustar a taxa de atualização e o tempo de resposta de clique, **When** seleciona uma taxa de Polling Rate entre 125, 250, 500, 1.000, 2.000, 4.000 ou 8.000 Hz e um valor de Debounce entre 0 e 20 ms, **Then** o sistema envia os comandos válidos suportados pelo modo de conexão ativo ou informa explicitamente se a opção não é suportada/verificada naquele modo.
4. **Given** que o usuário acessa as configurações avançadas do sensor, **When** altera LOD, Motion Sync, Angle Snap ou Ripple Control, **Then** o sistema aplica cada opção suportada pelo protocolo verificado do modo ativo e identifica claramente eventuais controles simulados ou não implementados.

---

### User Story 3 - Personalização dos Oito Botões com Proteção do Botão Principal (Priority: P2)

Como usuário do mouse RS7, quero remapear as funções dos oito botões físicos do mouse de acordo com meu fluxo de trabalho ou jogos, garantindo que eu nunca fique impossibilitado de realizar o clique principal por acidente.

**Why this priority**: O remapeamento de botões amplia significativamente a utilidade do mouse, mas depende da comunicação base já estabelecida (P1), tornando-se o próximo incremento prioritário de valor.

**Independent Test**: Pode ser testado de forma independente selecionando cada um dos oito botões físicos, atribuindo ações válidas e tentando remover ou substituir a única atribuição de clique principal para confirmar o bloqueio protetivo.

**Acceptance Scenarios**:

1. **Given** que o mouse RS7 possui oito botões físicos listados na interface, **When** o usuário seleciona um botão secundário (por exemplo, botão lateral ou botão de DPI) e atribui uma nova ação suportada (clique, tecla, atalho, multimídia, ajuste de DPI, macro ou desativado), **Then** o sistema valida e aplica o novo mapeamento ao dispositivo.
2. **Given** que apenas um botão está configurado como clique principal (botão esquerdo padrão), **When** o usuário tenta reatribuir ou desativar esse botão sem antes designar outro botão como clique principal, **Then** o sistema bloqueia a operação e exibe uma explicação clara sobre a proteção do botão principal.

---

### User Story 4 - Gerenciamento e Execução de Macros (Priority: P2)

Como usuário avançado do mouse RS7, quero criar, editar, excluir e executar até 32 macros compostas por sequências de eventos e intervalos de tempo, podendo associá-las ou acioná-las de forma previsível.

**Why this priority**: Macros são um recurso essencial esperado em utilitários de mouse configuráveis, agregando automação personalizada sobre a camada de configuração já funcional.

**Independent Test**: Pode ser testado de forma independente criando, editando, ordenando eventos/intervalos, executando e excluindo macros dentro do limite de 32 registros, verificando a persistência e os limites de capacidade sem depender das demais telas de sensor.

**Acceptance Scenarios**:

1. **Given** que o usuário possui menos de 32 macros cadastradas, **When** cria uma nova macro registrando eventos de entrada e intervalos de execução em milissegundos e salva, **Then** a macro passa a constar na lista com seus eventos e intervalos preservados.
2. **Given** que o usuário já atingiu o limite de 32 macros cadastradas, **When** tenta criar uma 33ª macro, **Then** o sistema impede a criação além do limite e informa que o máximo de 32 macros foi atingido.
3. **Given** que existe uma macro cadastrada, **When** o usuário a edita, executa ou exclui, **Then** as alterações ou a remoção são aplicadas corretamente e a execução reproduz a sequência registrada ou informa explicitamente caso o envio/execução em hardware não seja suportado no modo de conexão atual.

---

### User Story 5 - Gerenciamento de Perfis (XML/JSON) e Restauração de Fábrica (Priority: P2)

Como usuário do mouse RS7, quero exportar minhas configurações em formatos XML e JSON, importá-las novamente quando necessário e poder restaurar o mouse para os padrões de fábrica para manter backups confiáveis e recuperar o dispositivo rapidamente.

**Why this priority**: Permite salvaguardar todo o esforço de personalização do usuário (DPI, botões, macros e sensor) e oferece um mecanismo seguro de recuperação para o estado original.

**Independent Test**: Pode ser testado de forma independente exportando uma configuração completa para XML e JSON, modificando parâmetros na sessão, importando os arquivos gerados e verificando preservação integral dos dados, além de testar a rejeição segura de arquivos corrompidos e o acionamento da restauração de fábrica com confirmação.

**Acceptance Scenarios**:

1. **Given** que o usuário configurou DPI, cores, polling rate, sensor, debounce, botões e macros, **When** exporta o perfil em XML ou em JSON, **Then** o sistema gera um arquivo válido contendo integralmente todas as configurações configuradas.
2. **Given** que o usuário possui um arquivo de perfil válido em XML ou JSON, **When** realiza a importação desse arquivo, **Then** o sistema valida sua estrutura e valores, restaura fielmente todos os parâmetros preservando os dados e aplica ou prepara a aplicação ao dispositivo sem perdas silenciosas.
3. **Given** que o usuário tenta importar um arquivo XML ou JSON malformado, incompleto ou com valores fora dos limites permitidos, **When** solicita a importação, **Then** o sistema rejeita o arquivo com mensagem explicativa e mantém intactas as configurações atuais da sessão e do mouse.
4. **Given** que o usuário deseja retornar o dispositivo às definições originais, **When** aciona a restauração de fábrica e confirma a ação, **Then** o sistema solicita a restauração ao protocolo suportado (ou informa explicitamente se não verificada no modo atual) e atualiza a exibição com os valores padrão.

---

### User Story 6 - Inspeção de Comunicação e Transparência do Protocolo (Priority: P3)

Como usuário técnico ou responsável por validar o funcionamento do Mouse RS7 Controller, quero inspecionar os pacotes de comunicação enviados e recebidos — visualizando comando, payload e resultado da validação de checksum — bem como validar o comportamento do protocolo sem mouse conectado.

**Why this priority**: Garante transparência, diagnóstico de falhas e auditabilidade do protocolo proprietário sem comprometer o fluxo principal dos usuários finais.

**Independent Test**: Pode ser testado de forma independente enviando ou simulando trocas de pacotes e verificando que cada registro no inspetor exibe direção/comando, payload completo, resultado da validação de checksum e distinção clara entre comunicação real, simulada e não implementada.

**Acceptance Scenarios**:

1. **Given** que o painel/visão de inspeção de comunicação está acessível, **When** pacotes são enviados ao mouse ou recebidos dele (ou processados em modo simulado/offline), **Then** o inspetor registra cada pacote exibindo o identificador do comando, os bytes/conteúdo do payload e o resultado da verificação de checksum (válido ou inválido).
2. **Given** que uma resposta recebida ou analisada possui checksum incorreto ou estrutura incompatível, **When** o sistema processa esse pacote, **Then** o inspetor sinaliza a falha de validação de checksum e o sistema descarta o pacote com segurança sem encerrar a aplicação.
3. **Given** que o usuário tenta acionar uma funcionalidade ainda não verificada ou não suportada pelo modo de conexão em uso, **When** a operação é avaliada, **Then** o sistema identifica explicitamente o recurso como não implementado ou simulado, sem enviar comandos inventados ao dispositivo.

### Edge Cases

- O que acontece quando o mouse alterna entre modos de conexão (ex.: de cabo USB para receptor 2.4 GHz ou Bluetooth BLE) com a aplicação aberta? O sistema deve detectar a mudança de estado, atualizar as capacidades disponíveis por modo e informar falhas transitórias sem crash.
- O que acontece quando múltiplos dispositivos USB/HID/BLE estão conectados no computador, mas nenhum é o Mouse RS7 (ou há mais de um dispositivo compatível)? O sistema deve filtrar e identificar exclusivamente o Mouse RS7 compatível e informar claramente quando nenhum RS7 estiver conectado.
- O que acontece se um valor de configuração recebido do dispositivo ou lido de um arquivo estiver fora das faixas esperadas (ex.: DPI não múltiplo de 50, debounce > 20 ms, polling rate desconhecido ou mais de 32 macros)? O sistema deve rejeitar valores inválidos na importação com preservação do estado anterior e tratar respostas inesperadas com segurança, sem falhar a aplicação.
- O que acontece quando o cabo de carregamento é conectado enquanto o mouse opera em modo sem fio? A aplicação deve refletir o estado de carregamento e o nível de bateria sem travar a interface.
- O que acontece quando o usuário solicita uma operação que só foi comprovada em USB enquanto o mouse está conectado via BLE (ou vice-versa)? O sistema não deve inventar comandos; deve bloquear ou sinalizar explicitamente a operação como não implementada/não verificada para aquele modo de conexão.
- O que acontece se o dispositivo recusar ou não responder a um comando dentro do tempo limite? A aplicação deve reportar a falha de comunicação de maneira compreensível e manter intactas as configurações anteriores do usuário.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema DEVE ser executável nos sistemas operacionais Windows, Linux e macOS, mantendo paridade nas funcionalidades essenciais de configuração, monitoramento e gerenciamento de perfis.
- **FR-002**: O sistema DEVE identificar automaticamente o mouse RS7 conectado, reconhecer o modo de conexão ativo entre USB, wireless 2.4 GHz e Bluetooth BLE, aplicar prioridade automática `USB > 2.4 GHz > Bluetooth BLE` quando múltiplos transportes coexistirem (com seletor manual disponível na interface) e operar o modo BLE em estado somente leitura/edição local (`ConnectedReadOnly`) caso não exponha canal proprietário de escrita ou telemetria.
- **FR-003**: O sistema DEVE iniciar a telemetria de energia em estado `WaitingInitialReading` (`"--%"`) antes da primeira leitura válida, exibir o percentual atual de bateria e indicar carregamento quando suportado, aplicando um filtro de estabilidade tecnicamente justificado (histerese/confirmação consecutiva) para suprimir oscilações transitórias de tensão.
- **FR-004**: O sistema DEVE atualizar continuamente as informações de bateria e estado de conexão de forma assíncrona e não bloqueante (adotando intervalo provisório de 5–10 segundos quando polling ativo for necessário), mantendo a interface gráfica responsiva durante toda a operação.
- **FR-005**: O sistema DEVE permitir configurar de 1 a 6 estágios de DPI, restringindo os valores ao intervalo de 50 a 26.000 DPI em incrementos de 50, além de permitir personalizar a cor indicadora associada a cada estágio; eventuais valores padrão de fábrica devem ser obtidos por validação na engenharia reversa e não assumidos previamente.
- **FR-006**: O sistema DEVE permitir selecionar o Polling Rate exclusivamente entre as taxas de 125, 250, 500, 1.000, 2.000, 4.000 e 8.000 Hz (respeitando as taxas suportadas pelo modo de conexão ativo).
- **FR-007**: O sistema DEVE permitir visualizar e configurar os parâmetros do sensor: LOD (Lift-Off Distance), Motion Sync, Angle Snap e Ripple Control, com opções discretas condicionadas às evidências comprovadas do protocolo proprietário.
- **FR-008**: O sistema DEVE permitir configurar o tempo de Debounce no intervalo de 0 a 20 milissegundos.
- **FR-009**: O sistema DEVE permitir personalizar o mapeamento dos oito botões físicos do mouse RS7, impedindo que o dispositivo fique sem um botão atribuído ao clique principal; a atribuição física padrão de fábrica de cada botão (incluindo os botões 7 e 8) deve ser validada na engenharia reversa sem suposição prévia.
- **FR-010**: O sistema DEVE permitir criar, editar, excluir e executar até 32 macros, registrando cada sequência de eventos e seus respectivos intervalos de execução (com eventuais limites adicionais de hardware condicionados às evidências da engenharia reversa).
- **FR-011**: O sistema DEVE permitir exportar e importar perfis completos de configuração nos formatos XML (preservando compatibilidade com o formato XML do driver original após validação do schema na engenharia reversa) e JSON, validando esquema e faixas de valores para preservar integralmente os dados e impedir corrupção ou perda silenciosa em caso de arquivo inválido.
- **FR-012**: O sistema DEVE permitir restaurar as configurações originais de fábrica do dispositivo mediante confirmação explícita do usuário (ou sinalizar explicitamente como não implementado se o comando ainda não estiver comprovado no modo ativo).
- **FR-013**: O sistema DEVE disponibilizar uma visão de inspeção de comunicação exibindo, para os pacotes trafegados ou processados, comando, payload e resultado da validação de checksum.
- **FR-014**: Todo pacote enviado ao dispositivo DEVE obedecer à estrutura do protocolo proprietário do RS7 e incluir checksum calculado e validado; todo pacote recebido DEVE passar por validação de checksum antes de ser aceito pela aplicação.
- **FR-015**: O sistema DEVE distinguir explicitamente na experiência do usuário e nos registros operacionais quais funcionalidades são comprovadas por comunicação real no modo de conexão ativo, quais operam de modo simulado e quais ainda não foram verificadas ou implementadas.
- **FR-016**: O sistema NÃO DEVE inventar ou inferir comandos não verificados do protocolo proprietário nem assumir equivalência automática entre USB, 2.4 GHz e BLE; comandos ou comportamentos desconhecidos DEVEM ser tratados e informados explicitamente como não implementados.
- **FR-017**: Falhas de comunicação (desconexão, timeout, erro de leitura/escrita, permissão negada pelo sistema operacional ou resposta com checksum inválido) DEVEM ser informadas claramente ao usuário, preservando suas configurações em memória/perfil e sem provocar encerramento inesperado da aplicação.
- **FR-018**: Todas as operações de montagem, serialização, desserialização, validação de checksum e interpretação de pacotes do protocolo DEVEM ser verificáveis de forma isolada, sem exigir a conexão física com o mouse RS7.
- **FR-019**: A interface gráfica DEVE organizar as configurações de dispositivo, desempenho, botões, macros, perfis e inspeção em layout desktop consistente com o driver original, estritamente sem emojis, adotando envio explícito via botão **"Aplicar"** com indicador de alterações pendentes e sincronização inicial sem sobrescrever silenciosamente as configurações locais nem a memória do dispositivo.

### Key Entities *(include if feature involves data)*

- **Dispositivo RS7 e Sessão de Conexão**: Representa o mouse identificado, seu modo de conexão ativo (USB, wireless 2.4 GHz ou Bluetooth BLE), estado de disponibilidade e matriz de suporte de comandos (comprovado, simulado ou não implementado).
- **Estado de Bateria**: Representa o nível percentual de carga (0–100%), o indicador booleano de carregamento ativo e o carimbo de atualização.
- **Configuração de Desempenho**: Agrupa os estágios de DPI (1 a 6 estágios, valor de 50 a 26.000 em passos de 50, cor indicadora RGB e estágio ativo), Polling Rate (125–8.000 Hz), Debounce (0–20 ms) e parâmetros do sensor (LOD, Motion Sync, Angle Snap, Ripple Control).
- **Mapeamento de Botões**: Associa cada um dos 8 botões físicos identificados à sua ação atribuída, garantindo a invariante de proteção do botão principal.
- **Macro e Evento de Macro**: Representa uma sequência nomeada (até o limite de 32 macros) composta por eventos ordenados (ação e tipo de entrada) e seus intervalos de atraso em milissegundos.
- **Perfil de Configuração**: Conjunto autocontido e serializável (XML e JSON) das configurações de desempenho, mapeamento de botões e macros do usuário, com metadados de integridade/validação.
- **Registro de Pacote de Protocolo**: Representa uma mensagem trocada ou avaliada para inspeção, contendo direção (envio/recepção), comando, payload bruto, status do checksum (válido/inválido) e contexto de execução (real ou simulado).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: O usuário consegue identificar o mouse RS7 conectado, seu modo de conexão (USB, 2.4 GHz ou BLE) e visualizar percentual de bateria e estado de carregamento em menos de 5 segundos após a conexão ou abertura da aplicação.
- **SC-002**: 100% das atualizações de bateria e verificações de conexão ocorrem sem congelamento perceptível da interface gráfica, mantendo a interação do usuário responsiva durante leitura contínua e desconexões.
- **SC-003**: O usuário consegue configurar até 6 estágios de DPI (entre 50 e 26.000 em passos de 50, com cor personalizada), Polling Rate (125 a 8.000 Hz), Debounce (0 a 20 ms) e parâmetros do sensor, com 100% de rejeição preventiva para valores fora das faixas válidas.
- **SC-004**: O usuário consegue personalizar todos os 8 botões físicos e 100% das tentativas de remover a última atribuição de clique principal são bloqueadas com orientação clara ao usuário.
- **SC-005**: O usuário consegue criar, editar, executar e excluir até 32 macros com eventos e intervalos preservados, e 100% das tentativas de ultrapassar 32 macros são bloqueadas de forma informativa.
- **SC-006**: Perfis exportados em XML e JSON são reimportados com 100% de fidelidade para todos os campos válidos (zero perda ou alteração silenciosa de parâmetros) e 100% dos arquivos inválidos são rejeitados preservando a configuração vigente.
- **SC-007**: 100% dos pacotes exibidos no inspetor de comunicação apresentam comando, payload e resultado explícito da validação de checksum, rejeitando integralmente pacotes com checksum inválido.
- **SC-008**: 100% das operações de montagem, serialização, desserialização, cálculo/validação de checksum e interpretação de notificações (incluindo bateria) podem ser verificadas em ambiente offline sem mouse físico conectado, e nenhuma falha de comunicação simulada ou real provoca encerramento inesperado da aplicação.
- **SC-009**: A aplicação executa e disponibiliza seus fluxos essenciais de forma consistente nos três sistemas operacionais alvo: Windows, Linux e macOS, mantendo interface desktop estritamente livre de emojis.
- **SC-010**: Quando o comando de restauração de fábrica estiver comprovado em hardware para o modo de conexão ativo, 100% das restaurações confirmadas pelo usuário retornam o dispositivo e o perfil exibido aos padrões de fábrica sem perda de estabilidade; nos modos sem comprovação em hardware, a operação é bloqueada com indicação explícita de não implementada.

## Assumptions

- A proteção do botão principal (RF07) impede que o usuário deixe o mouse sem nenhum botão atribuído à função de clique esquerdo/principal; o remapeamento do botão físico 1 só é permitido caso outro botão já esteja mapeado como clique principal.
- Os parâmetros do sensor (LOD, Motion Sync, Angle Snap e Ripple Control) utilizam os valores discretos ou booleanos confirmados pela engenharia reversa do protocolo do Mouse RS7; opções não comprovadas em um determinado modo de conexão são apresentadas como não suportadas ou não implementadas.
- Os formatos XML e JSON de perfis (RF09) representam o mesmo modelo lógico de configuração para permitir intercâmbio equivalente entre importação e exportação em ambos os formatos.
- A restauração de fábrica (RF10) exige confirmação explícita do usuário antes de sobrescrever as definições atuais do dispositivo e da sessão.
- A execução e gravação de macros (RF08) respeitam a capacidade comprovada do protocolo no modo de conexão ativo, diferenciando execução/armazenamento em dispositivo (quando suportado pelo protocolo real) de simulação local quando aplicável.
- Funcionalidades ou modos de conexão cujo protocolo real ainda não tenha sido completamente comprovado (por exemplo, diferenças entre USB, receptor 2.4 GHz e BLE) permanecem claramente rotuladas na aplicação como simuladas ou não implementadas até que haja evidência de comunicação real.
