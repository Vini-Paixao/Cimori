# Pacote 4: acabamento, Neon, comandos agendados e atividades ao vivo

Data: 30/11/2026. Projeto: Cimori (`Vini-Paixao/Cimori`, branch `feat/pack4` a partir de `public/main`,
depois do merge do #9). Fonte: Mac Island & Dock 3.4.0 (`mac-island-dock.wh.cpp`, readme "What's new in
3.4" e o código citado em cada item).

## Por que

A Cimori segue o Mac Island no Windows: cada pacote traz o que o 3.2–3.4 tem e a Cimori não. Este
fecha os detalhes de acabamento (relógio, Prateleira, bolhas, uso do PC) e três recursos maiores que o
Marcus quer: o tema Neon, comandos que rodam sozinhos num horário e os avisos do sistema no formato de
atividade ao vivo do iPhone.

## Metas

1. **Bolhas saindo da linha** (MI 3.4, #7520): com a ilha minimizada, os avisos de Caps Lock, Num Lock
   e idioma do teclado crescem da linha, no formato dela, em vez de abrir o banner inteiro.
2. **Dia da semana por extenso** (MI 3.4, #7562), com a largura do nome mais longo, para a pílula não
   mudar de largura de um dia para o outro.
3. **Botão Compartilhar na Prateleira** (MI 3.2, #7133): abre a janela de compartilhar do Windows
   (Compartilhamento por proximidade, Vínculo com o Celular, Quick Share) com os arquivos da Prateleira.
   Fica ao lado do QR, que continua.
4. **CPU, GPU e RAM na pílula**, com a temperatura da CPU quando o Windows informa uma de verdade.
5. **Tema Neon** (MI 3.3/3.4): cinco paletas ou uma cor sua, fundo preto puro para OLED e neon animado.
6. **Comandos agendados** (MI 3.2): uma linha de comando roda sozinha num horário e dias, e um aviso diz
   se deu certo.
7. **Atividades ao vivo** (MI 3.2, #7134): os avisos do sistema numa pílula larga, com o ícone num
   círculo colorido à esquerda, título e texto no meio e o valor à direita. Inclui quatro avisos novos:
   carregador, bateria fraca do PC, Não Perturbe e troca de área de trabalho virtual.

## Fora do escopo

- **Faísca** (o bichinho do MI): a IA da Cimori já ocupa esse lugar.
- **O painel "Seus comandos"** do MI (atalhos com ícone e botão na pílula): só os agendados entram.
- Os gráficos de CPU/GPU/RAM que o MI abre num clique.
- A temperatura da GPU: o Windows não informa sem o driver do fabricante.
- No Neon: as suas cores de fundo, texto e ícone por baixo do neon; a fonte Bahnschrift; o menu de
  energia em estilo de menu de pausa.
- Nas atividades ao vivo: as notificações dos apps no layout compacto (`islandActivityNotices`) e os
  cartões ao passar o mouse (`islandActivityCards`).
- O botão Compartilhar em cada arquivo da Prateleira (só o botão geral).
- A ilha escondida como relógio: a Cimori não tem esse modo, então as bolhas saem só da linha.

## O que seria um fracasso

- A pílula mudando de largura sozinha: a cada dia, a cada leitura de CPU (12% para 100%) ou a cada
  temperatura que aparece e some.
- Gastar CPU parado: o neon animado redesenhando painéis abertos, ou a leitura de uso do PC rodando com
  o item desligado.
- Um comando agendado rodando duas vezes no mesmo minuto (por exemplo, ao reiniciar a Cimori nesse
  minuto) ou rodando atrasado depois do PC acordar.
- Um aviso de Não Perturbe a cada vez que o Windows liga o modo sozinho para um jogo em tela cheia.
- Uma temperatura fixa e falsa (como 17° o tempo todo, que algumas placas-mãe informam; corrigido no MI
  3.4, #7685).

## Restrições

- **Nenhuma dependência nova.** Tudo sai do crate `windows`, que já usamos, ligando os recursos que
  faltarem (`Win32_System_Performance` para o PDH, `ApplicationModel_DataTransfer`, `Storage` e os de
  interop para o Compartilhar, `Win32_System_Power` se faltar).
- O desenho é por CPU (`tiny_skia`): animação contínua custa processador. Só a pílula fechada, a linha e
  os banners podem animar.
- Textos em `locales/en-US.toml` e `locales/pt-BR.toml`, como o resto. Cada opção segue o padrão de
  `crates/isle-core/src/prefs.rs` (`switch!`, `slider!`, `PrefKind::Choice`, etc.), com nome, descrição e
  palavras de busca.
- Opções novas desligadas por padrão, como no MI. A exceção é o dia da semana, que continua abreviado
  por padrão.
- Fluxo de entrega: um branch, um PR. Releases saem sozinhos no merge, então nada de tag ou release
  manual. Revisão única no fim, e o Marcus valida ao vivo.

## Abordagens consideradas

- **A. Um branch, um PR, entregas em partes (escolhida pelo Marcus).** Um build instalado para teste a
  cada bloco pronto, do menor para o maior: (1) dia por extenso + bolhas + Compartilhar; (2) CPU/GPU/RAM;
  (3) atividades ao vivo + os quatro avisos; (4) comandos agendados; (5) Neon. Um release só, no fim.
- B. Dois PRs (itens 14–17 primeiro, o resto depois): entrega antes, mas cada merge publica sozinho, e
  sairiam dois releases e dois ciclos de revisão.
- C. Sessões em paralelo, uma por item: descartada. Neon, atividades e bolhas mexem no mesmo desenho da
  pílula e no mesmo `src/app.rs`.

## O que foi decidido, item por item

### 1. Bolhas saindo da linha

Hoje `App::quick_banner` (`src/app.rs`) transforma a pílula num `PillMode::AlertBanner` do tamanho do
banner, tanto aberta quanto minimizada. Fica assim:

- Pílula **aberta** (`CompactBar`): nada muda.
- Pílula **minimizada** (`Minimized`): o aviso de Caps, Num ou idioma vira uma bolha pequena. Ela cresce
  a partir da linha (mesma posição, cantos e cor da linha), com a largura do texto ("Caps Lock · Ativado"),
  fica 2 s e volta para a linha. Depois a ilha continua minimizada.
- Continua valendo a chave `ui.lock_bubbles`; não há opção nova.
- Os outros avisos rápidos (volume, fone conectado) continuam como estão.

### 2. Dia da semana por extenso

- Opção nova `clock_weekday_full` (aba Barra, cartão do relógio, logo abaixo de "Dia da semana"),
  desligada por padrão, ativa só com `clock_weekday` ligado.
- `crates/isle-core/src/clock.rs`: `date_text` usa `date.weekdays` (já existe nos dois idiomas) em vez de
  `date.weekdays_short`.
  - pt-BR: a pílula mostra só a primeira palavra ("Segunda", não "Segunda-feira"), como o MI faz com o
    nome curto do relógio. Isso é decisão minha, para a pílula não ficar enorme.
  - A capitalização segue o resto da data no idioma: o abreviado em pt-BR é minúsculo ("sáb"), então o
    por extenso também ("sábado").
- **Largura fixa:** o item do relógio reserva a largura que a data teria com o nome de dia mais largo
  (medido no texto, com a fonte da pílula), no idioma e com as opções de data em uso. A largura é
  recalculada quando o idioma ou as opções de data mudam. O texto fica centralizado (ou alinhado como
  hoje) dentro dessa largura. *(Decisão minha: só o idioma atual, não os dois.)*

### 3. Compartilhar na Prateleira

- Um botão "Compartilhar" na barra de baixo da Prateleira (`crates/isle-render/src/phase8_view.rs`, ao
  lado de "Compartilhar por QR"), visível quando a Prateleira tem arquivos.
- O clique abre a janela de compartilhar do Windows sobre a ilha (`IDataTransferManagerInterop::
  ShowShareUIForWindow` com a janela da ilha). No `DataRequested`, entram todos os arquivos da
  Prateleira como `StorageItems`, com um título ("N arquivos da Cimori").
- Arquivo que sumiu do disco fica de fora. Sem nenhum arquivo válido, o botão não abre nada.
- Sem opção para ligar ou desligar: acompanha o módulo da Prateleira, como o QR (`shelf_qr`).

### 4. CPU, GPU e RAM na pílula

- Novo `BarItem::Stats` (chip "Uso do PC" em `bar_items`, aba Barra), fora da lista por padrão.
- Leitura num thread próprio, a cada 2 s, só enquanto o item estiver na pílula:
  - CPU: `GetSystemTimes` (diferença entre leituras).
  - RAM: `GlobalMemoryStatusEx` (`dwMemoryLoad`).
  - GPU: PDH, contador `\GPU Engine(*engtype_3D)\Utilization Percentage`, somado por processo e limitado a
    100, como o MI (por volta da linha 78458).
  - Temperatura: PDH `\Thermal Zone Information(*)\Temperature` (kelvin para °C, a mais alta). Só aparece
    depois de mudar entre leituras: uma zona que informa sempre o mesmo valor nunca aparece (MI 3.4,
    #7685). Depois que mudou uma vez, continua aparecendo.
- Na pílula: `CPU 12%  GPU 30%  RAM 48%`, e `54°` no fim quando há temperatura (na unidade de temperatura
  já configurada para o clima). Contador que falha (sem GPU, PDH indisponível) some do texto; se tudo
  falhar, o item não aparece.
- **Largura fixa:** cada número reserva a largura de "100%", e a temperatura reserva a sua desde que
  apareceu.
- O clique no item abre o Gerenciador de Tarefas (decisão minha, para o clique fazer alguma coisa útil
  sem os gráficos).

### 5. Tema Neon

Hoje a aparência é a cor de destaque (`accent_rgb`) e a cor de fundo (`background_rgb`), com o resto
fixo em `crates/isle-render/src/theme.rs`. Entram as opções abaixo (aba Aparência, cartão novo "Neon"):

- `neon` (chave, desligada): liga o tema.
- `neon_palette` (escolha): Pôr do sol, Miami, Synthwave, Tóxico, Inferno ou Sua cor. "Sua cor" usa a cor
  de destaque. As cores de cada paleta vêm do MI (`kVicePalettes`, por volta da linha 3791: início, meio e
  fim da linha de neon, mais a cor dos ícones; "Sua cor" segue o `VicePaletteOf`). A partir da paleta
  saem a borda e o brilho em gradiente, o destaque (que passa a ser a cor do meio, como no MI) e os
  ícones da pílula.
- `neon_oled` (chave): fundo preto puro (0,0,0) na pílula, nos banners e nos painéis.
- `neon_animated` (chave, desligada), mais `neon_speed` e `neon_strength` (deslizantes 0–100%, padrão
  50%): o gradiente corre ao longo da borda e o brilho pulsa como neon de verdade.
  - Anima a ~30 quadros por segundo **só** com a pílula fechada, a linha ou um banner na tela.
  - Com um painel aberto, a borda fica parada.
  - Com a ilha escondida ou num app em tela cheia, não desenha nada.
- Sem neon, a aparência é exatamente a de hoje.
- *(Decisão minha)* Com o Neon ligado, o fundo é sempre opaco: o vidro líquido (`liquid_glass`) fica
  desligado enquanto o Neon estiver ligado, e o cartão do vidro mostra isso. Sem OLED, o fundo é a cor de
  fundo escolhida (`background_rgb`); com OLED, é preto puro. O neon é só a borda, o brilho e as cores
  de destaque e de ícone por cima desse fundo.

### 6. Comandos agendados

- Lista nova `scheduled_commands` em `IsleConfig`. Cada item tem:
  - id;
  - nome;
  - linha de comando;
  - horário (HH:MM);
  - dias: todo dia, dias úteis, fim de semana, dias escolhidos (seg–dom) ou uma vez;
  - ligado ou desligado.
- **Onde se edita:** aba Foco das Configurações, cartão novo "Comandos agendados".
  - Cada comando é uma linha: nome, horário, dias, chave de ligado e botão de remover.
  - "Adicionar" abre um formulário no próprio cartão: nome e comando como texto; horário em HH:MM; dias
    como os chips seg–dom, mais atalhos para "todo dia", "dias úteis", "fim de semana" e "uma vez".
  - A janela de Configurações ainda não tem lista editável, então esse é um tipo de campo novo
    (`PrefKind`). É a maior peça de interface do pacote.
- **Quando roda:** uma vez por minuto, só na ilha principal e só com algum comando ligado. Roda o que
  bate com o minuto atual e o dia da semana.
  - Só o minuto atual conta: um horário que passou com o PC dormindo ou com a Cimori fechada não roda
    depois.
  - O último minuto rodado fica salvo, para reiniciar a Cimori no mesmo minuto não rodar de novo.
  - O comando de "uma vez" se desliga depois de rodar.
  - `ponytail:` os minutos pulados pelo horário de verão não rodam. O Brasil não tem horário de verão
    hoje; se precisar, o MI tem `CommandMinutesDue`.
- **Como roda:** `cmd /c <linha>`, sem janela (`CREATE_NO_WINDOW`), num thread, com limite de 10 minutos.
  - O aviso (um `alert`) traz o nome do comando e "Deu certo" quando o código de saída é 0.
  - Quando falha, traz "Falhou (código N)" e a primeira linha da saída de erro.
  - O MI abre um terminal com a saída quando falha; aqui não, para não abrir janelas.
  - O aviso respeita o Não Perturbe, como os outros alertas.

### 7. Atividades ao vivo e os quatro avisos novos

- Opção `live_activities` (aba Notificações, cartão "banners"), desligada por padrão.
- **Layout:** com ela ligada, os avisos do sistema aparecem numa pílula larga, mais baixa que o banner
  de notificação.
  - À esquerda, o ícone num círculo da cor do tipo.
  - No meio, título e texto numa linha.
  - À direita, o valor: a porcentagem com um anel ou uma bateria pequena, como o `NoticePercent` do MI,
    ou "Ativado"/"Desativado".
  - Os avisos de sistema são volume, Caps/Num/idioma com a ilha aberta, fone conectado ou com bateria
    fraca, mouse com bateria fraca e os quatro novos. Agenda, timer, lembrete, música e notificações de
    app continuam no banner de hoje.
  - Com a opção desligada, os avisos de sistema também continuam como hoje.
  - O aviso precisa saber o seu tipo (ícone, cor e valor), então `AlertBanner` ganha um campo opcional de
    tipo ou o aviso passa a levar essa informação. A forma fica com o construtor.
- **Os quatro avisos novos** valem com ou sem o layout, como os do MI (linhas por volta de 160240–160640):
  - **Carregador:** ao ligar o carregador, "Carregando · 80%". Só em PC com bateria
    (`GetSystemPowerStatus`), lido a cada 30 s ou no `WM_POWERBROADCAST`.
  - **Bateria fraca do PC:** usa `isle_core::battery::low_level`, que já existe com os níveis 20, 10 e 5%,
    uma vez por nível até o carregador ser ligado.
  - **Não Perturbe:** "Ativado"/"Desativado" quando o usuário muda o Não Perturbe do Windows. O estado vem
    do WNF (`NtQueryWnfStateData`, estado `0x0D83063EA3BF1C75`, como o `IsDoNotDisturbOn` do MI). Para
    saber se foi o usuário, o aviso usa o perfil escolhido (`IQuietHoursSettings::get_UserSelectedProfile`,
    como o `DoNotDisturbChosen` do MI), e assim o modo automático dos jogos não gera aviso.
    - Junto, `state.dnd_active` passa a seguir **só o Não Perturbe que o usuário liga** (o perfil
      escolhido, não o estado bruto do WNF). O modo automático do Windows para jogos e tela cheia não
      conta. Hoje `dnd_active` nunca é ligado fora dos testes; com a mudança, alertas e banners da
      Cimori esperam enquanto o usuário tiver o modo ligado. **Decidido pelo Marcus.**
    - O próprio aviso de Não Perturbe ("Ativado") sempre aparece, mesmo com o modo ligado.
    - O `dnd_flag` do servidor de hooks da IA não muda: os pedidos de permissão continuam chegando na
      ilha. *(Decisão minha.)*
  - **Área de trabalho:** ao trocar de área de trabalho virtual, o nome dela, ou "Área de trabalho N" se
    não tiver nome. Lido do registro (`HKCU\...\Explorer\VirtualDesktops`: `CurrentVirtualDesktop` e
    `VirtualDesktopIDs`; o nome em `Desktops\{GUID}\Name`). A troca é detectada pelo ID, não pelo
    número. Também aparece com a ilha minimizada, como no MI.
  - Os quatro ficam ligados por padrão: são avisos de sistema que o MI também mostra. Cada um tem a sua
    chave no cartão "banners", para quem não quiser. **Decisão minha.**
  - O primeiro estado lido ao abrir a Cimori só é guardado; aviso, só nas mudanças seguintes.
  - *(Decisão minha)* Os avisos passageiros (volume, teclas, fone conectado, carregador, Não Perturbe e
    área de trabalho) não entram na fila de `alerts`: se a ilha estiver ocupada (painel aberto, outro
    banner, Não Perturbe), eles somem, como o `quick_banner` de hoje. Bateria fraca (fone, mouse e PC)
    continua na fila, porque não pode se perder. Assim, depois de um tempo em Não Perturbe, chegam no
    máximo esses avisos de bateria, além dos de agenda, timer, lembretes e comandos agendados.

## Testes que ficam

Um teste curto por regra com lógica, em `isle-core` sempre que der:

- largura do dia por extenso: o mais largo é o escolhido, nos dois idiomas;
- minuto e dia de um comando agendado, incluindo "uma vez" e o reinício no mesmo minuto;
- o filtro da temperatura fixa;
- a derivação das cores do Neon a partir da paleta;
- a detecção de troca de área de trabalho pelo ID;
- os avisos de carregador e bateria (o primeiro estado é só guardado).

O resto (desenho do neon, a bolha, o Compartilhar) o Marcus valida ao vivo.

## O que fica com o construtor

- A forma exata do campo de lista nas Configurações, desde que caiba no padrão visual dos outros cartões.
- Os tamanhos, raios e tempos de animação da bolha e da pílula larga (referência: o MI).
- Como o tipo do aviso é levado até o desenho (campo novo no `AlertBanner` ou estrutura própria).
- Onde ficam os módulos novos em `isle-platform-win` (por exemplo `stats.rs`, `share.rs`, `desktops.rs`,
  `quiet.rs`).
- Os glifos dos ícones dos avisos novos, dentro dos pacotes de ícones que já existem.
